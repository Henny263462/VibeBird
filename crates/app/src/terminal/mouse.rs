use super::Console;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Side;
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use gpui::{Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, Window, px};

impl Console {
    pub(super) fn cell_at(&self, position: Point<Pixels>) -> (usize, usize, Side) {
        let inside = position - self.bounds.origin;
        let column = (inside.x / self.cell).max(0.);
        let row = (inside.y / self.row).max(0.) as usize;
        let side = if column.fract() < 0.5 { Side::Left } else { Side::Right };
        ((column as usize).min(self.screen.size.columns - 1), row.min(self.screen.size.rows - 1), side)
    }

    fn slide(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let part = ((position.y - self.bounds.origin.y) / self.bounds.size.height).clamp(0., 1.);
        let history = self.screen.term.history_size() as f32;
        let wanted = (history * (1. - part)).round() as i32;
        self.screen.scroll(wanted - self.screen.term.grid().display_offset() as i32);
        cx.notify();
    }

    fn reports(&self, held: Modifiers) -> bool {
        self.screen.mode().intersects(TermMode::MOUSE_MODE) && !held.shift
    }

    fn report(&self, code: u8, position: Point<Pixels>, held: Modifiers, pressed: bool) {
        let (column, row, _) = self.cell_at(position);
        let code = code + 8 * held.alt as u8 + 16 * held.control as u8;
        if self.screen.mode().contains(TermMode::SGR_MOUSE) {
            let end = if pressed { 'M' } else { 'm' };
            self.send(format!("\x1b[<{code};{};{}{end}", column + 1, row + 1).into_bytes());
        } else if column < 223 && row < 223 {
            let code = if pressed { code } else { 3 };
            self.send(vec![0x1b, b'[', b'M', 32 + code, 33 + column as u8, 33 + row as u8]);
        }
    }

    pub(super) fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if event.button == MouseButton::Left && event.position.x > self.bounds.right() + px(3.) {
            self.sliding = true;
            self.slide(event.position, cx);
            return;
        }
        if let Some(link) = Some(event).filter(|event| event.modifiers.control).and_then(|event| self.link_at(event.position)) {
            link.open(cx);
            return;
        }
        if self.reports(event.modifiers) {
            self.pressed = Some(event.button);
            self.report(number(event.button), event.position, event.modifiers, true);
            return;
        }
        match event.button {
            MouseButton::Left => {
                let (column, row, side) = self.cell_at(event.position);
                let kind = match event.click_count {
                    1 => SelectionType::Simple,
                    2 => SelectionType::Semantic,
                    _ => SelectionType::Lines,
                };
                self.screen.select(kind, self.screen.point(column, row), side);
                self.selecting = true;
            }
            MouseButton::Right if self.screen.selected().is_some() => self.copy(cx),
            MouseButton::Right => self.paste(cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.sliding && event.pressed_button == Some(MouseButton::Left) {
            self.slide(event.position, cx);
            return;
        }
        self.hover(event.position, event.modifiers, cx);
        if self.selecting && event.pressed_button == Some(MouseButton::Left) {
            let (column, row, side) = self.cell_at(event.position);
            self.screen.extend(self.screen.point(column, row), side);
            cx.notify();
        } else if self.reports(event.modifiers) {
            let mode = self.screen.mode();
            let code = match self.pressed {
                Some(button) if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) => number(button) + 32,
                None if mode.contains(TermMode::MOUSE_MOTION) => 35,
                _ => return,
            };
            let (column, row, _) = self.cell_at(event.position);
            if self.last_cell != (column, row) {
                self.last_cell = (column, row);
                self.report(code, event.position, event.modifiers, true);
            }
        }
    }

    pub(super) fn mouse_up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.selecting = false;
        self.sliding = false;
        if self.pressed.take().is_some() && self.reports(event.modifiers) {
            self.report(number(event.button), event.position, event.modifiers, false);
        }
        cx.notify();
    }

    pub(super) fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.modifiers.control {
            let up = event.delta.pixel_delta(self.row).y > px(0.);
            self.zoom(Some(if up { 1. } else { -1. }), cx);
            return;
        }
        self.turned += event.delta.pixel_delta(self.row).y / self.row;
        let lines = self.turned.trunc();
        self.turned -= lines;
        let lines = lines as i32;
        if lines == 0 {
            return;
        }
        let mode = self.screen.mode();
        if self.reports(event.modifiers) {
            for _ in 0..lines.abs() {
                self.report(if lines > 0 { 64 } else { 65 }, event.position, event.modifiers, true);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let start = if mode.contains(TermMode::APP_CURSOR) { "\x1bO" } else { "\x1b[" };
            let key = format!("{start}{}", if lines > 0 { 'A' } else { 'B' });
            self.send(key.repeat(lines.unsigned_abs() as usize).into_bytes());
        } else {
            self.screen.scroll(lines);
            cx.notify();
        }
    }
}

fn number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        _ => 0,
    }
}
