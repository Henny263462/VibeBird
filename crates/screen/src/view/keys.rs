use super::{Event, Shared};
use crate::host::press::MARK;
use crate::words::Act;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const FALSE_CONTROL: u32 = 0x21d;

struct Held {
    hook: HHOOK,
    shared: Arc<Shared>,
    control: bool,
    alt: bool,
    swallow: Option<u32>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

pub fn hold(shared: &Arc<Shared>) {
    release();
    let Ok(hook) = (unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(heard), None, 0) }) else { return };
    HELD.set(Some(Held { hook, shared: shared.clone(), control: false, alt: false, swallow: None }));
}

pub fn release() {
    if let Some(held) = HELD.take() {
        let _ = unsafe { UnhookWindowsHookEx(held.hook) };
        held.shared.act(Act::Release);
    }
}

fn code(key: &KBDLLHOOKSTRUCT) -> u16 {
    let scan = (key.scanCode & 0xff) as u16;
    let plain = [VK_RSHIFT, VK_NUMLOCK].iter().any(|plain| u32::from(plain.0) == key.vkCode);
    if key.flags.contains(LLKHF_EXTENDED) && !plain { scan | 0xe000 } else { scan }
}

impl Held {
    fn take(&mut self, key: &KBDLLHOOKSTRUCT, down: bool) -> bool {
        if key.scanCode == FALSE_CONTROL {
            return true;
        }
        let which = VIRTUAL_KEY(key.vkCode as u16);
        match which {
            VK_LCONTROL | VK_RCONTROL => self.control = down,
            VK_LMENU | VK_RMENU => self.alt = down,
            _ => {}
        }
        if !down && self.swallow == Some(key.vkCode) {
            self.swallow = None;
            return true;
        }
        if which == VK_RETURN && down && self.control && self.alt {
            self.swallow = Some(key.vkCode);
            self.shared.act(Act::Release);
            self.shared.event(Event::Full);
            return true;
        }
        let ours = match which {
            VK_LWIN | VK_RWIN => true,
            VK_TAB => self.alt,
            VK_ESCAPE => self.alt || self.control,
            _ => false,
        };
        if ours && down && !self.shared.grab_keys.load(Ordering::Relaxed) {
            return false;
        }
        if key.scanCode != 0 {
            self.shared.act(Act::Key { code: code(key), down });
        }
        true
    }
}

unsafe extern "system" fn heard(kind: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let key = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
    if kind == HC_ACTION as i32 && key.dwExtraInfo != MARK {
        let down = matches!(what.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let taken = HELD.with_borrow_mut(|held| held.as_mut().is_some_and(|held| held.take(key, down)));
        if taken {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, kind, what, about) }
}
