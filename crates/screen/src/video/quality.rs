use std::time::Instant;

const BEST: f32 = 20.;
const WORST: f32 = 51.;
const LARGEST: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Key,
    Moving,
    Still,
}

pub struct Quality {
    moving: f32,
    still: f32,
    weight: f32,
    whole: f32,
    debt: f32,
    most: f32,
    beat: f32,
    last: Option<Instant>,
    used: (f32, Kind),
}

fn heavy(bits: f32, step: f32) -> f32 {
    bits * (step / 6.).exp2()
}

fn fitting(weight: f32, bits: f32) -> f32 {
    6. * (weight / bits.max(1.)).max(1e-6).log2()
}

impl Quality {
    pub fn new(pixels: u32) -> Self {
        let whole = pixels as f32 * 12.;
        Self { moving: 32., still: 32., weight: whole / 6., whole, debt: 0., most: f32::MAX, beat: 1. / 60., last: None, used: (32., Kind::Key) }
    }

    pub fn choose(&mut self, kilobits: u32, kind: Kind, now: Instant) -> u32 {
        let speed = kilobits as f32 * 1000.;
        let gap = self.last.replace(now).map_or(1. / 60., |last| now.duration_since(last).as_secs_f32());
        self.debt = (self.debt - speed * gap).max(0.);
        if kind == Kind::Moving {
            self.beat = self.beat * 0.8 + gap.clamp(1. / 240., 1. / 15.) * 0.2;
        }
        self.most = speed / 2.;
        let share = speed * self.beat;
        let least = fitting(self.whole, speed * LARGEST).clamp(BEST, WORST);
        let step = match kind {
            Kind::Key => least,
            Kind::Moving => {
                let room = (share - self.debt * 0.15).max(share * 0.3);
                let wanted = fitting(self.weight, room).max(least);
                self.moving = wanted.clamp(self.moving - 2., self.moving + 14.).clamp(BEST, WORST);
                self.still = self.moving;
                self.moving
            }
            Kind::Still => {
                if self.debt < share {
                    self.still = (self.still - 2.).max(BEST);
                }
                self.still
            }
        };
        self.used = (step.round(), kind);
        step.round() as u32
    }

    pub fn learn(&mut self, bytes: usize) {
        let bits = (bytes * 8) as f32;
        self.debt = (self.debt + bits).min(self.most);
        let (step, kind) = self.used;
        let weight = heavy(bits, step);
        match kind {
            Kind::Key => {
                self.whole = weight;
                self.still = step;
            }
            Kind::Moving if weight > self.weight => self.weight = weight,
            Kind::Moving => self.weight = self.weight * 0.9 + weight * 0.1,
            Kind::Still => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn film(quality: &mut Quality, from: Instant, kilobits: u32, seconds: u32, weight: f32) -> (Instant, f32) {
        let (mut all, mut now) = (0., from);
        for _ in 0..seconds * 60 {
            now += Duration::from_micros(16_667);
            let step = quality.choose(kilobits, Kind::Moving, now);
            let bits = weight / (step as f32 / 6.).exp2();
            quality.learn((bits / 8.) as usize);
            all += bits;
        }
        (now, all / seconds as f32 / 1000.)
    }

    #[test]
    fn it_follows_the_road_down_and_up_again() {
        let (mut quality, start) = (Quality::new(2_000_000), Instant::now());
        let weight = 5_000_000.;
        let (now, _) = film(&mut quality, start, 12_000, 2, weight);
        let (now, low) = film(&mut quality, now, 1_500, 2, weight);
        assert!((1_000. ..2_000.).contains(&low), "{low}");
        let (_, high) = film(&mut quality, now, 12_000, 2, weight);
        assert!((9_000. ..13_500.).contains(&high), "{high}");
    }

    #[test]
    fn a_still_picture_becomes_sharp() {
        let (mut quality, start) = (Quality::new(2_000_000), Instant::now());
        let (mut now, _) = film(&mut quality, start, 1_500, 2, 5_000_000.);
        let mut step = 51;
        for _ in 0..20 {
            now += Duration::from_millis(40);
            step = quality.choose(1_500, Kind::Still, now);
            quality.learn(2_000);
        }
        assert!(step <= 24, "{step}");
    }
}
