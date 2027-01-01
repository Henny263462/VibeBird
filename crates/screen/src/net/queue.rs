use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MEMORY: Duration = Duration::from_secs(10);
const RECENT: Duration = Duration::from_millis(200);
const FEWEST: usize = 4;

#[derive(Default)]
pub struct Queue(VecDeque<(Instant, i64)>);

impl Queue {
    pub fn add(&mut self, delay: i64, now: Instant) {
        self.0.push_back((now, delay));
        self.0.retain(|(at, _)| now.duration_since(*at) < MEMORY);
    }

    fn usual(&self) -> i64 {
        self.0.iter().map(|(_, delay)| *delay).min().unwrap_or(0)
    }

    fn recent(&self, now: Instant) -> Vec<i64> {
        let count = self.0.iter().rev().take_while(|(at, _)| now.duration_since(*at) < RECENT).count();
        self.0.iter().rev().take(count.max(FEWEST)).map(|(_, delay)| *delay).collect()
    }

    pub fn standing(&self, now: Instant) -> f32 {
        let least = self.recent(now).into_iter().min();
        least.map_or(0., |delay| (delay - self.usual()).max(0) as f32 / 10.)
    }

    pub fn felt(&self, now: Instant) -> f32 {
        let mut recent = self.recent(now);
        recent.sort_unstable();
        recent.get(recent.len() / 2).map_or(0., |delay| (delay - self.usual()).max(0) as f32 / 10.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_drift_on_a_still_screen() {
        let (begun, mut queue) = (Instant::now(), Queue::default());
        for second in 0..900 {
            let now = begun + Duration::from_secs(second);
            queue.add(second as i64, now);
            assert!(queue.standing(now) < 2.);
        }
    }

    #[test]
    fn a_shaky_road_is_not_a_queue() {
        let (begun, mut queue) = (Instant::now(), Queue::default());
        for frame in 0..1200u64 {
            let now = begun + Duration::from_millis(frame * 16);
            queue.add([0, 180, 90, 400, 40, 250, 130][frame as usize % 7], now);
            assert!(queue.standing(now) < 10.);
        }
        let later = begun + Duration::from_millis(1200 * 16);
        (0..15).for_each(|frame| queue.add(600, later + Duration::from_millis(frame * 16)));
        assert!(queue.standing(later + Duration::from_millis(240)) > 50.);
    }
}
