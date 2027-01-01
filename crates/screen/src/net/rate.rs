use super::packet::Report;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const START: f32 = 12_000.;
const LEAST: f32 = 800.;
const BREATH: Duration = Duration::from_millis(400);
const WINDOW: Duration = Duration::from_millis(500);
const CROWDED: u16 = 25;
const ROOMY: u16 = 15;
const JAMMED: u16 = 100;

pub struct Rate {
    now: f32,
    most: f32,
    loss: f32,
    edge: f32,
    calmed: Option<Instant>,
    sent: VecDeque<(Instant, usize)>,
    heard: VecDeque<(Instant, f32, f32)>,
}

impl Rate {
    pub fn new(most: u32) -> Self {
        let most = most as f32;
        Self { now: START.min(most), most, loss: 0., edge: 0., calmed: None, sent: VecDeque::new(), heard: VecDeque::new() }
    }

    pub fn limit(&mut self, most: u32) {
        self.most = most as f32;
        self.now = self.now.min(self.most);
    }

    pub fn sent(&mut self, bytes: usize, now: Instant) {
        self.sent.push_back((now, bytes));
        self.sent.retain(|(at, _)| now.duration_since(*at) < WINDOW);
    }

    fn sending(&self, now: Instant) -> f32 {
        let bytes: usize = self.sent.iter().filter(|(at, _)| now.duration_since(*at) < WINDOW).map(|(_, bytes)| bytes).sum();
        (bytes * 8) as f32 / WINDOW.as_millis() as f32
    }

    pub fn has_room(&self, now: Instant) -> bool {
        self.sending(now) < self.now * 1.1
    }

    fn arriving(&self) -> f32 {
        let all: Vec<f32> = self.heard.iter().map(|(_, kilobits, _)| *kilobits).collect();
        all.windows(8).map(|few| few.iter().sum::<f32>() / 8.).fold(0., f32::max)
    }

    fn losing(&self) -> f32 {
        let (all, lost) = self.heard.iter().fold((0., 0.), |(all, lost), (_, kilobits, loss)| (all + kilobits, lost + kilobits * loss));
        if all > 0. { lost / all } else { 0. }
    }

    pub fn hear(&mut self, report: &Report, now: Instant) {
        self.heard.push_back((now, report.kilobits as f32, f32::from(report.loss) / 1000.));
        self.heard.retain(|(at, ..)| now.duration_since(*at) < WINDOW * 2);
        let loss = self.losing();
        self.loss = if loss > self.loss { loss } else { self.loss * 0.97 };
        let busy = self.sending(now) > self.now * 0.4;
        if busy && (report.queue > CROWDED || loss > 0.1) {
            let jammed = report.queue > JAMMED;
            let breath = if jammed { BREATH * 2 } else { BREATH };
            if self.calmed.is_none_or(|calmed| now.duration_since(calmed) > breath) {
                self.calmed = Some(now);
                let through = self.arriving();
                self.edge = through.min(self.now);
                let through = through * if jammed { 0.6 } else { 0.85 };
                self.now = through.clamp(self.now * 0.3, self.now * 0.9).max(LEAST).min(self.most);
            }
        } else if report.queue < ROOMY && loss < 0.03 {
            let calm = self.calmed.map_or(60., |calmed| now.duration_since(calmed).as_secs_f32());
            let careful = 0.001 * (1. + calm * calm / 4.);
            let faster = match busy {
                true if self.now < self.edge * 0.8 => 1.02,
                true => 1. + careful.min(0.03),
                false if self.now < START => 1.01,
                false => 1.,
            };
            self.now = (self.now * faster).min(self.most);
        }
    }

    pub fn kilobits(&self) -> u32 {
        (self.now / (1. + self.spare())) as u32
    }

    pub fn spare(&self) -> f32 {
        if self.loss < 0.001 { 0. } else { (self.loss * 2.5).clamp(0.03, 0.35) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(rate: &mut Rate, from: Instant, seconds: u64, share: f32, report: Report) -> Instant {
        for step in 0..seconds * 20 {
            let now = from + Duration::from_millis(step * 50);
            rate.sent((rate.now * share * 50. / 8.) as usize, now);
            rate.hear(&Report { kilobits: (rate.now * share) as u32, ..report }, now);
        }
        from + Duration::from_secs(seconds)
    }

    #[test]
    fn a_quiet_screen_is_never_to_blame() {
        let mut rate = Rate::new(40_000);
        play(&mut rate, Instant::now(), 20, 0.05, Report { queue: 90, ..Default::default() });
        assert_eq!(rate.kilobits(), 12_000);
    }

    #[test]
    fn it_climbs_back_even_when_little_happens() {
        let mut rate = Rate::new(40_000);
        let later = play(&mut rate, Instant::now(), 20, 1., Report { queue: 200, ..Default::default() });
        assert!(rate.kilobits() < 1_000);
        play(&mut rate, later, 25, 0.02, Report::default());
        assert!(rate.kilobits() > 8_000);
    }

    #[test]
    fn a_single_lost_packet_does_not_slow_it_down() {
        let (mut rate, begun) = (Rate::new(40_000), Instant::now());
        for step in 0..200u64 {
            let now = begun + Duration::from_millis(step * 50);
            rate.sent(75_000, now);
            rate.hear(&Report { kilobits: 12_000, loss: if step % 20 == 0 { 400 } else { 0 }, ..Default::default() }, now);
        }
        assert!(rate.kilobits() >= 11_000);
    }
}
