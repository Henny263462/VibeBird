use super::desk::Desk;
use super::press::Press;
use crate::video::gpu::{Gpu, size};
use crate::video::grab::{Grab, outputs};
use crate::words::Act;
use anyhow::{Context, Result};
use std::path::Path;
use std::time::Duration;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub fn store(path: &Path, gpu: &Gpu, picture: &ID3D11Texture2D) -> Result<()> {
    let (width, height) = size(picture);
    let staging = gpu.texture((width, height), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_STAGING, 0)?;
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    let length = width * height * 4;
    let mut all = Vec::from(*b"BM");
    for number in [54 + length, 0, 54, 40, width, height.wrapping_neg(), 0x0020_0001, 0, length, 0, 0, 0, 0] {
        all.extend_from_slice(&number.to_le_bytes());
    }
    unsafe {
        gpu.context.CopyResource(&staging, picture);
        gpu.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        for row in 0..height {
            all.extend_from_slice(std::slice::from_raw_parts(map.pData.cast::<u8>().add((row * map.RowPitch) as usize), width as usize * 4));
        }
        gpu.context.Unmap(&staging, 0);
    }
    Ok(std::fs::write(path, all)?)
}

fn once(desk: &mut Desk, folder: &Path, number: u32) -> Result<String> {
    desk.follow();
    let all = outputs();
    let mut grab = Grab::open(all.first().context("kein Bildschirm")?)?;
    for _ in 0..10 {
        if grab.next(100)?.picture {
            break;
        }
    }
    store(&folder.join(format!("{number:02}-{}.bmp", desk.name())), &grab.gpu, &grab.picture)?;
    Ok(desk.name().into())
}

fn note(folder: &Path, told: &str) {
    let file = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("beweis.log"));
    let _ = file.and_then(|mut file| std::io::Write::write_all(&mut file, told.as_bytes()));
}

fn hand(folder: &Path) {
    let (mut desk, mut press) = (Desk::default(), Press::default());
    loop {
        std::thread::sleep(Duration::from_millis(200));
        if !desk.follow() || desk.name() != "Winlogon" {
            continue;
        }
        press.forget();
        std::thread::sleep(Duration::from_secs(5));
        let Some(monitor) = outputs().first().map(|output| output.about.clone()) else { continue };
        for word in std::fs::read_to_string(folder.join("tasten.txt")).unwrap_or_default().split_whitespace() {
            let codes: Vec<u16> = word.split('+').filter_map(|code| u16::from_str_radix(code, 16).ok()).collect();
            for (codes, down) in [(codes.clone(), true), (codes.into_iter().rev().collect(), false)] {
                codes.into_iter().for_each(|code| press.act(Act::Key { code, down }, &monitor));
            }
            note(folder, &format!("Taste {word}\n"));
            std::thread::sleep(Duration::from_millis(1200));
        }
    }
}

pub fn run(folder: &Path) {
    let own = folder.to_path_buf();
    std::thread::spawn(move || hand(&own));
    let mut desk = Desk::default();
    for number in 0..1000 {
        let told = match once(&mut desk, folder, number) {
            Ok(name) => format!("{number} {name}\n"),
            Err(error) => format!("{number} {} {error:#}\n", desk.name()),
        };
        note(folder, &told);
        std::thread::sleep(Duration::from_secs(1));
    }
}
