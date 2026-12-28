use crate::words::{Act, Monitor};
use std::collections::BTreeSet;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

pub const MARK: usize = 0x5642;
const EXTENDED: u16 = 0xe000;
const SIDE_BUTTONS: [u32; 2] = [1, 2];

#[derive(Default)]
pub struct Press {
    keys: BTreeSet<u16>,
    buttons: BTreeSet<u8>,
}

impl Press {
    pub fn act(&mut self, act: Act, monitor: &Monitor) {
        match act {
            Act::Move { x, y } => go(x, y, monitor),
            Act::Nudge { x, y } => mouse(i32::from(x), i32::from(y), 0, MOUSEEVENTF_MOVE),
            Act::Button { which, down } => {
                if down {
                    self.buttons.insert(which);
                } else if !self.buttons.remove(&which) {
                    return;
                }
                button(which, down);
            }
            Act::Wheel { x, y } => {
                if y != 0 {
                    mouse(0, 0, i32::from(y), MOUSEEVENTF_WHEEL);
                }
                if x != 0 {
                    mouse(0, 0, i32::from(x), MOUSEEVENTF_HWHEEL);
                }
            }
            Act::Key { code, down } => {
                if down {
                    self.keys.insert(code);
                } else if !self.keys.remove(&code) {
                    return;
                }
                key(code, down);
            }
            Act::Release => self.release(),
            Act::Skip => {}
        }
    }

    pub fn forget(&mut self) {
        self.keys.clear();
        self.buttons.clear();
    }

    pub fn release(&mut self) {
        for code in std::mem::take(&mut self.keys) {
            key(code, false);
        }
        for which in std::mem::take(&mut self.buttons) {
            button(which, false);
        }
    }
}

impl Drop for Press {
    fn drop(&mut self) {
        self.release();
    }
}

fn send(input: INPUT) {
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) {
    let mi = MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: MARK };
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
}

fn go(x: u16, y: u16, monitor: &Monitor) {
    let metric = |index| unsafe { GetSystemMetrics(index) };
    let place = |part: u16, start: i32, length: u32, origin: i32, whole: i32| {
        let pixel = f64::from(start - origin) + f64::from(part) / 65535. * f64::from(length.saturating_sub(1));
        ((pixel + 0.5) * 65536. / f64::from(whole.max(1))) as i32
    };
    let across = place(x, monitor.left, monitor.width, metric(SM_XVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN));
    let down = place(y, monitor.top, monitor.height, metric(SM_YVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN));
    mouse(across, down, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK);
}

fn button(which: u8, down: bool) {
    let (press, lift, data) = match which {
        0 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        3 | 4 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, SIDE_BUTTONS[usize::from(which) - 3] as i32),
        _ => return,
    };
    mouse(0, 0, data, if down { press } else { lift });
}

fn key(code: u16, down: bool) {
    let mut flags = KEYEVENTF_SCANCODE;
    if code & EXTENDED == EXTENDED {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: code & 0xff, dwFlags: flags, time: 0, dwExtraInfo: MARK };
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
}
