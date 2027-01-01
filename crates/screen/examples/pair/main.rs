mod relay;

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};
use vibebird_screen::view::pane::Pane;
use vibebird_screen::view::{Event, Viewer, open};
use vibebird_screen::words::{Act, Mode, Wish};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

fn number(name: &str, other: u32) -> u32 {
    std::env::var(name).ok().and_then(|text| text.parse().ok()).unwrap_or(other)
}

fn touch(viewer: &Viewer) {
    let tap = |code: u16| [Act::Key { code, down: true }, Act::Key { code, down: false }];
    let place = |part: f32| (part * 65535.) as u16;
    let mut acts = vec![Act::Move { x: place(0.1), y: place(0.1) }, Act::Move { x: place(0.3906), y: place(0.463) }];
    acts.extend([Act::Button { which: 0, down: true }, Act::Button { which: 0, down: false }, Act::Wheel { x: 0, y: -240 }]);
    acts.extend(tap(0x1e));
    acts.push(Act::Key { code: 0xe038, down: true });
    acts.extend(tap(0x10));
    acts.extend([Act::Key { code: 0xe038, down: false }, Act::Key { code: 0x2a, down: true }]);
    acts.extend(tap(0x2c));
    acts.push(Act::Key { code: 0x2a, down: false });
    acts.extend(tap(0xe04b));
    for act in acts {
        viewer.act(act);
        std::thread::sleep(Duration::from_millis(15));
    }
    viewer.act(Act::Key { code: 0x20, down: true });
    std::thread::sleep(Duration::from_millis(60));
    viewer.act(Act::Release);
}

fn main() -> anyhow::Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let runtime = tokio::runtime::Runtime::new()?;
    let here = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let ((near, viewer_end), (host_end, far)) = (tokio::io::duplex(1 << 20), tokio::io::duplex(1 << 20));
    let (delay, loss) = (Duration::from_millis(number("DELAY", 0).into()), number("LOSS", 0));
    runtime.spawn(relay::run(viewer_end, host_end, delay, loss));
    runtime.spawn(async move { println!("Host: {:?}", vibebird_screen::host::serve(far, here, here).await) });
    let mode = if number("GAME", 0) == 1 { Mode::Game } else { Mode::Work };
    let wish = Wish { mode, sound: number("SOUND", 0) == 1, clipboard: false, frames: number("FRAMES", 60) as u16, ..Default::default() };
    let (viewer, mut events) = runtime.block_on(open(near, here, wish, 0))?;
    let begun = Instant::now();
    let shown = if number("HIDE", 0) == 0 { WS_VISIBLE } else { WINDOW_STYLE(0) };
    let style = WS_POPUP | shown | WS_CLIPCHILDREN;
    let window =
        unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("STATIC"), w!("pair"), style, 2020, 100, 1280, 720, None, None, None, None)? };
    let pane = Pane::new(window.0 as isize, &viewer).unwrap();
    if number("HIDE", 0) == 0 {
        pane.place(0, 0, 1280, 720, 0);
    }
    let mut touched = number("TOUCH", 0) == 0;
    while begun.elapsed() < Duration::from_secs(number("SECONDS", 8).into()) {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        if !touched && begun.elapsed() > Duration::from_secs(4) {
            touched = true;
            touch(&viewer);
        }
        while let Ok(event) = events.try_recv() {
            match event {
                Event::Stats(s) => println!(
                    "{:4.1}s {:5.1} Bilder {:6.2} Mbit Weg {:5.1} packen {:4.1} entpacken {:4.2} Stau {:4.1} Verlust {:4.1}%",
                    begun.elapsed().as_secs_f32(),
                    s.frames,
                    s.megabits,
                    s.trip,
                    s.encode,
                    s.decode,
                    s.queue,
                    s.loss
                ),
                other => println!("{:4.1}s {other:?}", begun.elapsed().as_secs_f32()),
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(pane);
    Ok(())
}
