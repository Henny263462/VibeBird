use gpui::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::rc::Rc;
use vibebird_screen::view::Viewer;
use vibebird_screen::view::pane::Pane;

#[derive(Clone, Default)]
pub struct Frame(Option<Rc<Pane>>);

fn parent(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

impl Frame {
    pub fn attach(&mut self, viewer: &Viewer, window: &Window) {
        self.0 = parent(window).and_then(|parent| Pane::new(parent, viewer)).map(Rc::new);
    }

    pub fn detach(&mut self) {
        self.0 = None;
    }

    pub fn place(&self, bounds: Bounds<Pixels>, hidden: Pixels, window: &Window) {
        let Some(pane) = &self.0 else { return };
        let scale = window.scale_factor();
        let whole = |length: Pixels| (f32::from(length) * scale).round() as i32;
        let (left, top) = (whole(bounds.left()), whole(bounds.top()));
        pane.place(left, top, whole(bounds.right()) - left, whole(bounds.bottom()) - top, whole(hidden) as u32);
    }

    pub fn focus(&self) {
        if let Some(pane) = &self.0 {
            pane.focus();
        }
    }

    pub fn hide(&self) {
        if let Some(pane) = &self.0 {
            pane.hide();
        }
    }
}
