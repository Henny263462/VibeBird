use std::time::{Duration, Instant};
use vibebird_screen::video::codec;
use vibebird_screen::video::encoder::{Encoder, Plan};
use vibebird_screen::video::grab::{Grab, outputs};
use vibebird_screen::video::pick;
use vibebird_screen::video::quality::Kind;
use vibebird_screen::words::{Codec, Mode};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY};

const SIZE: (u32, u32) = (2560, 1440);

fn spot(x: i32, y: i32) -> f32 {
    let mixed = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
    ((mixed ^ mixed >> 16) & 0xffff) as f32 / 65535.
}

fn cloud(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let soft = |part: f32| part * part * (3. - 2. * part);
    let (right, down) = (soft(x - left), soft(y - top));
    let (left, top) = (left as i32, top as i32);
    let row = |y: i32| spot(left, y) * (1. - right) + spot(left + 1, y) * right;
    row(top) * (1. - down) + row(top + 1) * down
}

fn scenery(step: u32) -> Vec<u8> {
    let (width, height) = SIZE;
    let zoom = 1. - step as f32 * 0.006;
    let mut all = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (x, y) = ((x as f32 - 1280.) * zoom + 9000. + step as f32 * 3.3, (y as f32 - 720.) * zoom + 9000.);
            let light: f32 =
                [(400., 90.), (90., 60.), (22., 40.), (6., 22.), (2., 10.)].iter().map(|(wide, high)| cloud(x / wide, y / wide) * high).sum();
            let light = light.clamp(0., 255.) as u8;
            all.extend_from_slice(&[light, light.saturating_sub(15), light / 2, 255]);
        }
    }
    all
}

fn main() -> anyhow::Result<()> {
    codec::begin()?;
    let gpu = Grab::open(&outputs()[0])?.gpu.clone();
    let pictures: Vec<_> = (0..20)
        .map(|shift| {
            let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
            let picture = gpu.texture(SIZE, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, bind).unwrap();
            unsafe { gpu.context.UpdateSubresource(&picture, 0, None, scenery(shift).as_ptr().cast(), SIZE.0 * 4, 0) };
            picture
        })
        .collect();
    for choice in pick::encoders(&[Codec::H264, Codec::Hevc], gpu.luid) {
        if !choice.name.contains(&std::env::args().nth(1).unwrap_or_default()) {
            continue;
        }
        println!("\n{} {:?} hardware={}", choice.name, choice.codec, choice.hardware);
        let plan = Plan { size: SIZE, frames: 60, kilobits: 12_000, mode: Mode::Work, turned: DXGI_MODE_ROTATION_IDENTITY };
        let mut encoder = Encoder::open(&choice, &gpu, SIZE, &plan)?;
        let mut due = Instant::now();
        for goal in [12_000, 6_000, 1_500, 600, 3_000, 12_000, 24_000] {
            let (mut took, mut sizes) = (Duration::ZERO, Vec::new());
            for index in 0..76 {
                let index = index % 38;
                let begun = Instant::now();
                encoder.steer(goal, 60);
                let coded = encoder.encode(&pictures[if index < 20 { index } else { 38 - index }], Kind::Moving)?;
                took += begun.elapsed();
                sizes.push(coded.data.len() * 8 / 1000);
                due += Duration::from_micros(16_667);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            let part = |part: &[usize]| part.iter().sum::<usize>() * 60 / part.len();
            let (rates, most): (Vec<_>, _) = (sizes.chunks(19).map(part).collect(), sizes.iter().max().unwrap());
            println!("  Ziel {goal:6}  {:4.1} ms  je 19 Bilder {rates:?} kbit/s  größtes {most} kbit", took.as_secs_f32() * 1000. / 76.);
        }
    }
    Ok(())
}
