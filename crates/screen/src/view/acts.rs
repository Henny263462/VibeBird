use crate::net::packet;
use crate::words::Act;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MOST: usize = 400;

#[derive(Default)]
pub struct Acts {
    first: u32,
    waiting: VecDeque<Act>,
    sent: Option<Instant>,
}

impl Acts {
    pub fn push(&mut self, act: Act) -> Vec<u8> {
        if matches!(act, Act::Move { .. })
            && let Some(last @ Act::Move { .. }) = self.waiting.back_mut()
        {
            *last = Act::Skip;
        }
        self.waiting.push_back(act);
        if self.waiting.len() > MOST {
            self.waiting.pop_front();
            self.first += 1;
        }
        self.packet()
    }

    fn packet(&mut self) -> Vec<u8> {
        self.sent = Some(Instant::now());
        packet::acts(self.first, self.waiting.make_contiguous())
    }

    pub fn arrived(&mut self, done: u32) {
        while self.first < done && self.waiting.pop_front().is_some() {
            self.first += 1;
        }
    }

    pub fn again(&mut self, patience: Duration) -> Option<Vec<u8>> {
        let late = !self.waiting.is_empty() && self.sent.is_none_or(|sent| sent.elapsed() > patience);
        late.then(|| self.packet())
    }
}
