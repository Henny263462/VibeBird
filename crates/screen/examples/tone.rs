use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use vibebird_screen::sound::opus::{Packer, Unpacker};
use vibebird_screen::sound::play::Player;
use vibebird_screen::sound::record::Recorder;
use vibebird_screen::sound::{FRAME, RATE};

fn main() -> anyhow::Result<()> {
    let (mut player, mut packer) = (Player::new()?, Packer::new()?);
    let (sender, packets) = channel::<(Instant, Vec<u8>)>();
    let recorder = Recorder::new(move |packet| drop(sender.send((Instant::now(), packet.to_vec()))));
    recorder.switch(true);
    std::thread::sleep(Duration::from_millis(1000));
    let (begun, mut before) = (Instant::now(), Vec::new());
    for number in 0..200u32 {
        let tone = |at: usize| {
            let time = (number as usize * FRAME + at) as f32 / RATE as f32;
            (300. * (time * 440. * std::f32::consts::TAU).sin()) as i16
        };
        let samples: Vec<i16> = (0..FRAME).flat_map(|at| [tone(at); 2]).collect();
        let packed = packer.pack(&samples);
        if number % 20 != 19 {
            player.hear(number, &[&(packed.len() as u16).to_le_bytes()[..], &packed, &before].concat());
        }
        before = packed;
        std::thread::sleep((begun + Duration::from_millis(10) * (number + 1)).saturating_duration_since(Instant::now()));
    }
    std::thread::sleep(Duration::from_millis(400));
    let (mut unpacker, mut all, mut first) = (Unpacker::new()?, Vec::new(), None);
    for (when, packet) in packets.try_iter() {
        let body = &packet[5..];
        let length = usize::from(u16::from_le_bytes([body[0], body[1]]));
        let samples = unpacker.unpack(Some(&body[2..2 + length]));
        if first.is_none() && samples.iter().any(|sample| sample.abs() > 100) {
            first = Some(when - begun);
        }
        all.extend(samples.iter().step_by(2).copied());
    }
    let start = all.iter().position(|sample| sample.abs() > 100).unwrap_or(0);
    let heard = &all[start..(start + RATE as usize * 19 / 10).min(all.len())];
    let crossings = heard.windows(2).filter(|pair| pair[0] < 0 && pair[1] >= 0).count();
    let holes = heard.chunks(FRAME / 2).filter(|part| part.iter().all(|sample| sample.abs() < 30)).count();
    println!("erster Ton nach {first:?}, {:.0} Hz, {holes} Lücken von {}", crossings as f32 * RATE as f32 / heard.len() as f32, heard.len() / 240);
    Ok(())
}
