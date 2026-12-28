use super::packet::Report;
use std::time::{Duration, Instant};

const START: u32 = 12_000;
const LEAST: u32 = 600;
const BREATH: Duration = Duration::from_millis(250);

pub struct Rate {
    now: f32,
    most: f32,
    loss: f32,
    calmed: Instant,
}

impl Rate {
    pub fn new(most: u32) -> Self {
        Self { now: START.min(most) as f32, most: most as f32, loss: 0., calmed: Instant::now() }
    }

    pub fn limit(&mut self, most: u32) {
        self.most = most as f32;
        self.now = self.now.min(self.most);
    }

    pub fn hear(&mut self, report: &Report, now: Instant) {
        let loss = f32::from(report.loss) / 1000.;
        self.loss = if loss > self.loss { loss } else { self.loss * 0.97 };
        let busy = report.kilobits as f32 > self.now * 0.5;
        if report.queue > 30 || loss > 0.05 {
            if now.duration_since(self.calmed) > BREATH {
                self.calmed = now;
                self.now = (self.now * 0.8).max(LEAST as f32);
            }
        } else if report.queue < 10 && loss < 0.01 && busy {
            self.now = (self.now * 1.05).min(self.most);
        }
    }

    pub fn kilobits(&self) -> u32 {
        self.now as u32
    }

    pub fn spare(&self) -> f32 {
        if self.loss < 0.001 { 0. } else { (self.loss * 2.5).clamp(0.03, 0.35) }
    }
}
