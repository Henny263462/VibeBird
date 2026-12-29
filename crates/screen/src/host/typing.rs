use super::press::Press;
use crate::words::{Act, Monitor};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const CONTROL: u16 = 0x1d;

struct Field(HWND);

impl Field {
    fn new() -> Self {
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        let window = unsafe { CreateWindowExW(WS_EX_TOPMOST, w!("EDIT"), w!(""), style, 50, 50, 500, 200, None, None, None, None) }.unwrap();
        unsafe {
            let _ = SetForegroundWindow(window);
            let _ = SetFocus(Some(window));
        }
        Self(window)
    }

    fn settle(&self) {
        let end = Instant::now() + Duration::from_millis(500);
        let mut message = MSG::default();
        while Instant::now() < end {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn text(&self) -> String {
        self.settle();
        let mut letters = [0; 64];
        let length = unsafe { GetWindowTextW(self.0, &mut letters) };
        String::from_utf16_lossy(&letters[..length as usize])
    }
}

#[test]
#[ignore = "takes the focus and the clipboard"]
fn letters_and_shortcuts_arrive() {
    let field = Field::new();
    field.settle();
    assert_eq!(unsafe { GetForegroundWindow() }, field.0);
    let (mut press, monitor) = (Press::default(), Monitor::default());
    "Grün, ß@€ 🙂".chars().for_each(|letter| press.act(Act::Type(letter), &monitor));
    assert_eq!(field.text(), "Grün, ß@€ 🙂");
    let mut strike = |letter| {
        press.act(Act::Key { code: CONTROL, down: true }, &monitor);
        press.act(Act::Type(letter), &monitor);
        press.act(Act::Key { code: CONTROL, down: false }, &monitor);
    };
    unsafe { SendMessageW(field.0, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
    strike('x');
    assert_eq!(field.text(), "");
    strike('v');
    strike('v');
    assert_eq!(field.text(), "Grün, ß@€ 🙂Grün, ß@€ 🙂");
}
