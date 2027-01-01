use super::packet::{Head, PIECE};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const CALM: Duration = Duration::from_millis(3);
const SILENCE: Duration = Duration::from_millis(25);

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
    last: Instant,
    top: usize,
    asked: Option<Instant>,
    done: Option<Vec<u8>>,
    lost: u32,
}

impl Partial {
    fn new(now: Instant) -> Self {
        Self { head: None, pieces: Vec::new(), have: 0, since: now, last: now, top: 0, asked: None, done: None, lost: 0 }
    }

    fn put(&mut self, head: Head, body: &[u8], now: Instant) {
        self.last = now;
        self.top = self.top.max(usize::from(head.index));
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
            self.lost = self.lost.max(restored.len() as u32);
            for (index, piece) in restored {
                self.pieces[index] = Some(piece);
            }
        }
        let mut data: Vec<u8> = self.pieces.iter_mut().take(count).flat_map(|piece| piece.take().unwrap_or_default()).collect();
        data.truncate(head.length as usize);
        Some(data)
    }

    fn missing(&self, over: bool) -> Vec<u16> {
        let count = self.head.map_or(0, |head| usize::from(head.pieces));
        let count = if over { count } else { count.min(self.top) };
        self.pieces.iter().take(count).enumerate().filter(|(_, piece)| piece.is_none()).map(|(index, _)| index as u16).collect()
    }
}

fn tally<'a>(partials: impl Iterator<Item = &'a Partial>) -> (u32, u32) {
    partials.filter(|partial| partial.done.is_none()).fold((0, 0), |(came, lost), partial| {
        let missing = partial.head.map_or(1, |head| usize::from(head.pieces).saturating_sub(partial.have));
        (came + partial.have as u32, lost + missing as u32)
    })
}

#[derive(Default)]
pub struct Join {
    frames: BTreeMap<u32, Partial>,
    next: u32,
    newest: u32,
    seen: u32,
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
        self.seen = self.seen.max(head.frame);
        self.frames.entry(head.frame).or_insert_with(|| Partial::new(now)).put(head, body, now);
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

    fn drop(&mut self, gone: BTreeMap<u32, Partial>) {
        let (came, lost) = tally(gone.values());
        self.expected += came;
        self.lost += lost;
    }

    pub fn take(&mut self) -> Option<Whole> {
        let key = self.frames.iter().rev().find(|(_, partial)| partial.done.is_some() && partial.head.is_some_and(|head| head.key));
        if let Some((&frame, _)) = key
            && (self.need_key || frame > self.next)
        {
            let rest = self.frames.split_off(&frame);
            let gone = std::mem::replace(&mut self.frames, rest);
            self.drop(gone);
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
            let old = self.frames.extract_if(.., |_, partial| partial.since + Duration::from_secs(1) < now).collect();
            self.drop(old);
        }
        let patience = (trip * 3).max(Duration::from_millis(250));
        let again = trip + trip / 2 + Duration::from_millis(10);
        let mut needs = Vec::new();
        for (&frame, partial) in &mut self.frames {
            if partial.done.is_some() || self.need_key && partial.head.is_none_or(|head| !head.key) {
                continue;
            }
            let quiet = now.duration_since(partial.last);
            if quiet > patience && !self.need_key {
                self.need_key = true;
                return vec![Need::Fresh];
            }
            let passed = frame < self.seen && quiet > CALM;
            let over = passed || quiet > SILENCE + trip / 4;
            if partial.asked.is_some_and(|asked| now.duration_since(asked) <= again) {
                continue;
            }
            let missing = partial.missing(over);
            if missing.is_empty() && !(over && partial.head.is_none()) {
                continue;
            }
            if passed || !over {
                partial.lost = partial.lost.max(missing.len().max(1) as u32);
            }
            partial.asked = Some(now);
            needs.push(Need::Pieces(frame, missing));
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
