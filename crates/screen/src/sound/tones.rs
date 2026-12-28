use super::FRAME;
use super::opus::Unpacker;
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::Mutex;

const READY: usize = FRAME * 2 * 3;
const MOST: usize = FRAME * 2 * 10;

#[derive(Default)]
struct Queue {
    waiting: VecDeque<i16>,
    flowing: bool,
}

#[derive(Default)]
pub struct Tones(Mutex<Queue>);

impl Tones {
    pub fn put(&self, samples: Vec<i16>) {
        let waiting = &mut self.0.lock().unwrap().waiting;
        waiting.extend(samples);
        if waiting.len() > MOST {
            let extra = waiting.len() - READY;
            waiting.drain(..extra);
        }
    }

    pub fn fill(&self, length: usize) -> Vec<i16> {
        let mut queue = self.0.lock().unwrap();
        queue.flowing = if queue.flowing { !queue.waiting.is_empty() } else { queue.waiting.len() >= READY };
        let count = if queue.flowing { length.min(queue.waiting.len()) } else { 0 };
        let mut samples: Vec<i16> = queue.waiting.drain(..count).collect();
        samples.resize(length, 0);
        samples
    }
}

pub struct Ear {
    unpacker: Unpacker,
    next: Option<u32>,
}

impl Ear {
    pub fn new() -> Result<Self> {
        Ok(Self { unpacker: Unpacker::new()?, next: None })
    }

    pub fn hear(&mut self, number: u32, body: &[u8]) -> Vec<i16> {
        let mut samples = Vec::new();
        let Some((length, rest)) = body.split_first_chunk::<2>() else { return samples };
        let Some((now, before)) = rest.split_at_checked(usize::from(u16::from_le_bytes(*length))) else { return samples };
        let gap = self.next.map_or(0, |next| number.wrapping_sub(next));
        if gap > u32::MAX / 2 {
            return samples;
        }
        if (1..10).contains(&gap) {
            for _ in 1..gap {
                samples.extend(self.unpacker.unpack(None));
            }
            samples.extend(self.unpacker.unpack(Some(before).filter(|before| !before.is_empty())));
        }
        samples.extend(self.unpacker.unpack(Some(now)));
        self.next = Some(number.wrapping_add(1));
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::opus::Packer;

    #[test]
    fn sound_waits_for_a_reserve_and_bridges_gaps() {
        let tones = Tones::default();
        tones.put(vec![7; READY - 2]);
        assert_eq!(tones.fill(4), [0; 4]);
        tones.put(vec![7; 2]);
        assert_eq!(tones.fill(4), [7; 4]);
        assert_eq!(tones.fill(READY), [vec![7; READY - 4], vec![0; 4]].concat());
        assert_eq!(tones.fill(2), [0; 2]);
        tones.put(vec![1; MOST + 2]);
        assert_eq!(tones.fill(READY + 2)[READY - 1..], [1, 0, 0]);

        let body = Packer::new().unwrap().pack(&[100; FRAME * 2]);
        let packet = [&(body.len() as u16).to_le_bytes()[..], &body, &body].concat();
        let mut ear = Ear::new().unwrap();
        assert_eq!(ear.hear(5, &packet).len(), FRAME * 2);
        assert_eq!(ear.hear(8, &packet).len(), FRAME * 2 * 3);
        assert!(ear.hear(4, &packet).is_empty());
        assert!(ear.hear(9, &[9]).is_empty());
    }
}
