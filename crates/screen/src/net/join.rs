use super::packet::{Head, PIECE};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const CALM: Duration = Duration::from_millis(3);

pub struct Whole {
    pub frame: u32,
    pub key: bool,
    pub stamp: u32,
    pub data: Vec<u8>,
}

struct Partial {
    head: Option<Head>,
    pieces: Vec<Option<Vec<u8>>>,
    have: usize,
    since: Instant,
    asked: Option<Instant>,
    done: Option<Vec<u8>>,
    lost: u32,
}

impl Partial {
    fn new(now: Instant) -> Self {
        Self { head: None, pieces: Vec::new(), have: 0, since: now, asked: None, done: None, lost: 0 }
    }

    fn put(&mut self, head: Head, body: &[u8]) {
        if self.head.is_none() {
            self.head = Some(head);
            self.pieces = vec![None; usize::from(head.pieces) + usize::from(head.spare)];
        }
        let Some(place) = self.pieces.get_mut(usize::from(head.index)) else { return };
        if place.is_some() || self.done.is_some() || body.len() > PIECE {
            return;
        }
        let mut piece = body.to_vec();
        piece.resize(PIECE, 0);
        *place = Some(piece);
        self.have += 1;
        if self.have >= usize::from(head.pieces) {
            self.done = self.join(&head);
        }
    }

    fn join(&mut self, head: &Head) -> Option<Vec<u8>> {
        let count = usize::from(head.pieces);
        let (first, extra) = self.pieces.split_at(count);
        let lost = first.iter().any(Option::is_none);
        if lost {
            let known = |pieces: &[Option<Vec<u8>>]| -> Vec<(usize, Vec<u8>)> {
                pieces.iter().enumerate().filter_map(|(index, piece)| Some((index, piece.clone()?))).collect()
            };
            let restored = reed_solomon_simd::decode(count, usize::from(head.spare), known(first), known(extra)).ok()?;
            self.lost += if self.asked.is_none() { restored.len() as u32 } else { 0 };
            for (index, piece) in restored {
                self.pieces[index] = Some(piece);
            }
        }
        let mut data: Vec<u8> = self.pieces.iter_mut().take(count).flat_map(|piece| piece.take().unwrap_or_default()).collect();
        data.truncate(head.length as usize);
        Some(data)
    }

    fn missing(&self) -> Vec<u16> {
        let count = self.head.map_or(0, |head| usize::from(head.pieces));
        self.pieces.iter().take(count).enumerate().filter(|(_, piece)| piece.is_none()).map(|(index, _)| index as u16).collect()
    }
}

#[derive(Default)]
pub struct Join {
    frames: BTreeMap<u32, Partial>,
    next: u32,
    newest: u32,
    need_key: bool,
    pub lost: u32,
    pub expected: u32,
}

pub enum Need {
    Pieces(u32, Vec<u16>),
    Fresh,
}

impl Join {
    pub fn new() -> Self {
        Self { need_key: true, ..Default::default() }
    }

    pub fn put(&mut self, head: Head, body: &[u8], now: Instant) {
        if head.frame < self.next || head.pieces == 0 {
            return;
        }
        self.reach(head.frame, now);
        self.frames.entry(head.frame).or_insert_with(|| Partial::new(now)).put(head, body);
    }

    pub fn reach(&mut self, frame: u32, now: Instant) {
        if frame <= self.newest {
            return;
        }
        if !self.need_key {
            for skipped in (self.newest + 1).max(self.next)..frame {
                self.frames.entry(skipped).or_insert_with(|| Partial::new(now));
            }
            self.frames.entry(frame).or_insert_with(|| Partial::new(now));
        }
        self.newest = frame;
    }

    pub fn take(&mut self) -> Option<Whole> {
        let key = self.frames.iter().rev().find(|(_, partial)| partial.done.is_some() && partial.head.is_some_and(|head| head.key));
        if let Some((&frame, _)) = key
            && (self.need_key || frame > self.next)
        {
            self.frames = self.frames.split_off(&frame);
            self.next = frame;
            self.need_key = false;
        }
        if self.need_key {
            return None;
        }
        let ready = self.frames.get(&self.next)?.done.is_some();
        if !ready {
            return None;
        }
        let partial = self.frames.remove(&self.next)?;
        let (head, data) = (partial.head?, partial.done?);
        self.expected += u32::from(head.pieces) + u32::from(head.spare);
        self.lost += partial.lost;
        self.next = head.frame + 1;
        Some(Whole { frame: head.frame, key: head.key, stamp: head.stamp, data })
    }

    pub fn needs(&mut self, trip: Duration, now: Instant) -> Vec<Need> {
        if self.need_key {
            self.frames.retain(|_, partial| partial.since + Duration::from_secs(1) > now);
            return Vec::new();
        }
        let patience = (trip * 3).max(Duration::from_millis(150));
        let again = trip + trip / 4 + Duration::from_millis(6);
        let mut needs = Vec::new();
        for (&frame, partial) in &mut self.frames {
            if partial.done.is_some() {
                continue;
            }
            if now.duration_since(partial.since) > patience {
                self.need_key = true;
                return vec![Need::Fresh];
            }
            let settled = frame < self.newest && now.duration_since(partial.since) > CALM || now.duration_since(partial.since) > CALM * 5;
            if settled && partial.asked.is_none_or(|asked| now.duration_since(asked) > again) {
                let missing = partial.missing();
                if partial.asked.replace(now).is_none() {
                    partial.lost += missing.len().max(1) as u32;
                }
                needs.push(Need::Pieces(frame, missing));
            }
        }
        needs
    }

    pub fn is_blind(&self) -> bool {
        self.need_key
    }

    pub fn lose(&mut self) {
        self.need_key = true;
    }
}
