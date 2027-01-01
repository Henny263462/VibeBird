use std::time::Instant;
use vibebird_screen::video::codec;
use vibebird_screen::video::convert::{Mill, Way, whole};
use vibebird_screen::video::decoder::Decoder;
use vibebird_screen::video::encoder::{Encoder, Plan};
use vibebird_screen::video::gpu::{Gpu, size};
use vibebird_screen::video::grab::{Grab, outputs};
use vibebird_screen::video::pick;
use vibebird_screen::video::quality::Kind;
use vibebird_screen::words::{Codec, Mode};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY};

fn read(gpu: &Gpu, picture: &ID3D11Texture2D) -> Vec<u8> {
    let (width, height) = size(picture);
    let staging = gpu.texture((width, height), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_STAGING, 0).unwrap();
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    let mut all = Vec::new();
    unsafe {
        gpu.context.CopyResource(&staging, picture);
        gpu.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map)).unwrap();
        for row in 0..height {
            all.extend_from_slice(std::slice::from_raw_parts(map.pData.cast::<u8>().add((row * map.RowPitch) as usize), width as usize * 4));
        }
        gpu.context.Unmap(&staging, 0);
    }
    all
}

fn main() -> anyhow::Result<()> {
    codec::begin()?;
    let _awake = vibebird_screen::host::awake::Awake::keep();
    std::thread::sleep(std::time::Duration::from_secs(3));
    let outputs = outputs();
    println!("{:#?}", outputs.iter().map(|output| &output.about).collect::<Vec<_>>());
    let mut grab = Grab::open(&outputs[0])?;
    for _ in 0..20 {
        if grab.next(100)?.picture {
            break;
        }
    }
    grab.free();
    let gpu = grab.gpu.clone();
    println!("lesbar: {:?}", pick::readable(&gpu));
    let screen = size(&grab.picture);
    let original = read(&gpu, &grab.picture);
    std::fs::write("original.raw", &original)?;
    let only = std::env::args().nth(1).unwrap_or_default();
    for choice in pick::encoders(&[Codec::H264, Codec::Hevc], gpu.luid) {
        if !choice.name.contains(&only) {
            continue;
        }
        println!("\n{} {:?} hardware={}", choice.name, choice.codec, choice.hardware);
        let plan = Plan { size: screen, frames: 60, kilobits: 20_000, mode: Mode::Work, turned: DXGI_MODE_ROTATION_IDENTITY };
        let mut encoder = match Encoder::open(&choice, &gpu, screen, &plan) {
            Ok(encoder) => encoder,
            Err(error) => {
                println!("  öffnen: {error:#}");
                continue;
            }
        };
        let far = Gpu::on(None)?;
        let mut decoder = Decoder::open(choice.codec, &far, screen)?;
        let mill = Mill::new(&far, screen, screen, Way::ToScreen, DXGI_MODE_ROTATION_IDENTITY)?;
        let shown = far.texture(screen, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32)?;
        let (mut encoding, mut decoding, mut sizes, mut held) = (Vec::new(), Vec::new(), Vec::new(), 0);
        for index in 0..60 {
            let begun = Instant::now();
            let coded = match encoder.encode(&grab.picture, if index == 30 { Kind::Key } else { Kind::Moving }) {
                Ok(coded) => coded,
                Err(error) => {
                    println!("  Bild {index}: {error:#}");
                    break;
                }
            };
            encoding.push(begun.elapsed().as_micros());
            sizes.push((coded.data.len(), coded.key));
            let begun = Instant::now();
            match decoder.decode(&coded.data)? {
                Some(picture) => mill.run((&picture.texture, picture.index), &shown, whole(screen), whole(screen))?,
                None => held += 1,
            }
            decoding.push(begun.elapsed().as_micros());
        }
        if encoding.is_empty() {
            continue;
        }
        let back = read(&far, &shown);
        let error: f64 = original
            .iter()
            .zip(&back)
            .enumerate()
            .filter(|(at, _)| at % 4 != 3)
            .map(|(_, pair)| pair)
            .map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2))
            .sum::<f64>()
            / back.len() as f64;
        std::fs::write("back.raw", &back)?;
        encoding.sort();
        decoding.sort();
        println!(
            "  encode median {} µs max {}, decode median {} µs max {}, zurückgehalten {held}",
            encoding[encoding.len() / 2],
            encoding[encoding.len() - 1],
            decoding[decoding.len() / 2],
            decoding[decoding.len() - 1]
        );
        println!("  Schlüsselbilder {:?}", sizes.iter().enumerate().filter(|(_, size)| size.1).collect::<Vec<_>>());
        println!("  Größen {:?}, PSNR {:.1} dB", sizes.iter().take(6).map(|size| size.0).collect::<Vec<_>>(), 10. * (65025. / error).log10());
    }
    Ok(())
}
