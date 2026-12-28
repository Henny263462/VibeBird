use super::canvas::area;
use super::cursor::Cursor;
use super::{Event, Shared, Viewer, keys};
use crate::words::Act;
use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Once};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, ClientToScreen, GetStockObject, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, ReleaseCapture, SetCapture, SetFocus};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("VibeBirdScreen");
const NEWS: u32 = WM_APP + 71;

struct State {
    shared: Arc<Shared>,
    cursor: RefCell<Option<Cursor>>,
    locked: Cell<bool>,
    buttons: Cell<u8>,
    last: Cell<(i32, i32)>,
    seat: Cell<Option<[i32; 5]>>,
    eager: Cell<bool>,
}

pub struct Pane {
    window: HWND,
    state: *mut State,
}

pub(super) fn poke(window: isize) {
    if window != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), NEWS, WPARAM(0), LPARAM(0)) };
    }
}

impl Pane {
    pub fn new(parent: isize, viewer: &Viewer) -> Option<Self> {
        static CLASS_MADE: Once = Once::new();
        let state = State {
            shared: viewer.shared.clone(),
            cursor: RefCell::default(),
            locked: Cell::default(),
            buttons: Cell::default(),
            last: Cell::new((-1, -1)),
            seat: Cell::default(),
            eager: Cell::new(true),
        };
        unsafe {
            let program: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            CLASS_MADE.call_once(|| {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(heard),
                    hInstance: program,
                    lpszClassName: CLASS,
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    ..Default::default()
                };
                RegisterClassW(&class);
            });
            let style = WS_CHILD | WS_CLIPSIBLINGS;
            let parent = HWND(parent as *mut _);
            let window = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, None, style, 0, 0, 8, 8, Some(parent), None, Some(program), None).ok()?;
            let state = Box::into_raw(Box::new(state));
            SetWindowLongPtrW(window, GWLP_USERDATA, state as isize);
            Some(Self { window, state })
        }
    }

    pub fn place(&self, left: i32, top: i32, width: i32, height: i32, hidden: u32) {
        let (width, height) = (width.max(8), height.max(8));
        let state = unsafe { &*self.state };
        let seat = Some([left, top, width, height, hidden as i32]);
        if state.seat.replace(seat) == seat {
            return;
        }
        let mut place = state.shared.place.lock().unwrap();
        (place.window, place.width, place.height, place.hidden) = (self.window.0 as isize, width as u32, height as u32, hidden);
        drop(place);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = unsafe { SetWindowPos(self.window, None, left, top, width, height, flags) };
        if state.eager.replace(false) {
            self.focus();
        }
    }

    pub fn hide(&self) {
        unsafe {
            (*self.state).seat.set(None);
            (*self.state).eager.set(false);
            if GetFocus() == self.window {
                let _ = SetFocus(GetParent(self.window).ok());
            }
            let _ = ShowWindow(self.window, SW_HIDE);
        }
    }

    pub fn focus(&self) {
        unsafe {
            if !IsWindowVisible(self.window).as_bool() {
                (*self.state).eager.set(true);
            } else if GetForegroundWindow() == GetAncestor(self.window, GA_ROOT) {
                let _ = SetFocus(Some(self.window));
            }
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        let state = unsafe { &*self.state };
        state.shared.place.lock().unwrap().window = 0;
        state.lock(self.window, false);
        unsafe {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.window);
            drop(Box::from_raw(self.state));
        }
        keys::release();
    }
}

impl State {
    fn moved(&self, x: i32, y: i32) {
        if self.locked.get() || self.last.replace((x, y)) == (x, y) {
            return;
        }
        let place = *self.shared.place.lock().unwrap();
        if y <= 1 {
            self.shared.event(Event::Edge(true));
        } else if place.hidden > 0 && y > 50 {
            self.shared.event(Event::Edge(false));
        }
        let whole = area(&super::Place { hidden: 0, height: place.height + place.hidden, ..place }).1;
        let part = |at: i32, from: i32, to: i32| ((at - from) as f32 / (to - from - 1).max(1) as f32).clamp(0., 1.) * 65535.;
        let y = y + place.hidden as i32;
        self.shared.act(Act::Move { x: part(x, whole.left, whole.right) as u16, y: part(y, whole.top, whole.bottom) as u16 });
    }

    fn button(&self, window: HWND, which: u8, down: bool) {
        let old = self.buttons.get();
        let now = if down { old | 1 << which } else { old & !(1 << which) };
        self.buttons.set(now);
        unsafe {
            if down {
                let _ = SetFocus(Some(window));
                SetCapture(window);
            } else if now == 0 {
                let _ = ReleaseCapture();
            }
        }
        self.shared.act(Act::Button { which, down });
    }

    fn news(&self, window: HWND) {
        let shape = self.shared.shape.lock().unwrap().take();
        if let Some(cursor) = shape.and_then(|shape| Cursor::new(&shape)) {
            let _old = self.cursor.replace(Some(cursor));
            self.point();
        }
        let focused = unsafe { GetFocus() } == window;
        self.lock(window, focused && self.shared.game.load(Ordering::Relaxed) && !self.shared.shown.load(Ordering::Relaxed));
    }

    fn point(&self) {
        let cursor = self.cursor.borrow();
        let own = cursor.as_ref().filter(|_| !self.shared.watch_only.load(Ordering::Relaxed)).map(|cursor| cursor.0);
        unsafe {
            let shown = if self.locked.get() { None } else { own.or_else(|| LoadCursorW(None, IDC_ARROW).ok()) };
            SetCursor(shown);
        }
    }

    fn lock(&self, window: HWND, on: bool) {
        if self.locked.replace(on) == on {
            return;
        }
        let flags = if on { RAWINPUTDEVICE_FLAGS(0) } else { RIDEV_REMOVE };
        let device = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: if on { window } else { HWND::default() } };
        unsafe {
            let _ = RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32);
            let (mut inside, mut corner) = (RECT::default(), POINT::default());
            let _ = GetClientRect(window, &mut inside);
            let _ = ClientToScreen(window, &mut corner);
            let area = RECT { left: corner.x, top: corner.y, right: corner.x + inside.right, bottom: corner.y + inside.bottom };
            let _ = ClipCursor(on.then_some(&raw const area));
        }
        self.point();
    }

    fn raw(&self, about: LPARAM) {
        let (mut data, mut length) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
        let handle = HRAWINPUT(about.0 as *mut _);
        let read = unsafe { GetRawInputData(handle, RID_INPUT, Some((&raw mut data).cast()), &mut length, size_of::<RAWINPUTHEADER>() as u32) };
        if read == u32::MAX || data.header.dwType != RIM_TYPEMOUSE.0 {
            return;
        }
        let mouse = unsafe { data.data.mouse };
        if mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 == 0 && (mouse.lLastX != 0 || mouse.lLastY != 0) {
            let small = |value: i32| value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            self.shared.act(Act::Nudge { x: small(mouse.lLastX), y: small(mouse.lLastY) });
        }
    }
}

fn high(value: usize) -> i16 {
    (value >> 16) as i16
}

unsafe extern "system" fn heard(window: HWND, what: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let state = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() };
    let Some(state) = state else { return unsafe { DefWindowProcW(window, what, first, second) } };
    let side = if high(first.0) == 1 { 3 } else { 4 };
    match what {
        WM_MOUSEMOVE => state.moved(second.0 as i16 as i32, i32::from(high(second.0 as usize))),
        WM_LBUTTONDOWN | WM_LBUTTONUP => state.button(window, 0, what == WM_LBUTTONDOWN),
        WM_RBUTTONDOWN | WM_RBUTTONUP => state.button(window, 1, what == WM_RBUTTONDOWN),
        WM_MBUTTONDOWN | WM_MBUTTONUP => state.button(window, 2, what == WM_MBUTTONDOWN),
        WM_XBUTTONDOWN | WM_XBUTTONUP => state.button(window, side, what == WM_XBUTTONDOWN),
        WM_MOUSEWHEEL => state.shared.act(Act::Wheel { x: 0, y: high(first.0) }),
        WM_MOUSEHWHEEL => state.shared.act(Act::Wheel { x: high(first.0), y: 0 }),
        WM_SETCURSOR => {
            state.point();
            return LRESULT(1);
        }
        WM_SETFOCUS => {
            keys::hold(&state.shared);
            state.news(window);
        }
        WM_KILLFOCUS => {
            keys::release();
            state.lock(window, false);
        }
        WM_INPUT => {
            state.raw(second);
            return unsafe { DefWindowProcW(window, what, first, second) };
        }
        NEWS => state.news(window),
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR => {}
        _ => return unsafe { DefWindowProcW(window, what, first, second) },
    }
    LRESULT(0)
}
