use super::press::Press;
use crate::words::{Act, Monitor};
use std::thread::{sleep, spawn};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const STEPS: i32 = 20;
const STRIDE: i32 = 5;

fn place(window: HWND) -> RECT {
    let mut place = RECT::default();
    unsafe { GetWindowRect(window, &mut place) }.unwrap();
    place
}

fn drag(x: i32, y: i32, aside: i32) {
    let metric = |index| unsafe { GetSystemMetrics(index) } as u32;
    let monitor = Monitor { width: metric(SM_CXSCREEN), height: metric(SM_CYSCREEN), ..Monitor::default() };
    let part = |pixel: i32, length: u32| (f64::from(pixel) / f64::from(length - 1) * 65535.).round() as u16;
    let mut press = Press::default();
    let mut act = |act, wait| {
        press.act(act, &monitor);
        sleep(Duration::from_millis(wait));
    };
    let spot = |x, y| Act::Move { x: part(x, monitor.width), y: part(y, monitor.height) };
    act(spot(x, y), 50);
    act(Act::Button { which: 0, down: true }, 0);
    act(Act::Button { which: 0, down: false }, 150);
    act(spot(x, y + aside), 0);
    act(Act::Button { which: 0, down: true }, 10);
    (1..=STEPS).for_each(|step| act(spot(x + step * STRIDE, y + aside), 10));
    act(Act::Button { which: 0, down: false }, 50);
}

fn run(window: HWND, aside: i32) -> (bool, i32) {
    let before = place(window);
    let hand = spawn(move || drag(before.left + 200, before.top + 12, aside));
    let mut message = MSG::default();
    while !hand.is_finished() || unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) }.as_bool() {
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        sleep(Duration::from_millis(2));
    }
    hand.join().unwrap();
    (unsafe { IsZoomed(window) }.as_bool(), place(window).left - before.left)
}

#[test]
#[ignore = "moves the mouse"]
fn a_tap_and_a_drag_move_the_window() {
    let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
    let window = unsafe { CreateWindowExW(WS_EX_TOPMOST, w!("EDIT"), w!(""), style, 60, 60, 500, 200, None, None, None, None) }.unwrap();
    let _ = unsafe { SetForegroundWindow(window) };
    assert_eq!(run(window, 5), (false, STEPS * STRIDE));
    sleep(Duration::from_millis(700));
    assert!(run(window, 0).0);
}
