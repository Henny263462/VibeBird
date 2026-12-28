use super::{Console, keys};
use gpui::{Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, Window, size};
use std::ops::Range;

impl Console {
    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let held = stroke.modifiers;
        if !self.is_live() {
            if stroke.key == "enter" {
                if !crate::hub::hub(cx).update(cx, |hub, cx| hub.wake(cx)) {
                    self.knock(window, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if event.prefer_character_input {
            return;
        }
        let taken = match stroke.key.as_str() {
            "tab" if held.control => return,
            "w" if held.control && held.shift => return,
            "c" if held.control && (held.shift || self.screen.selected().is_some()) => {
                self.copy(cx);
                true
            }
            "v" if held.control => {
                self.paste(cx);
                true
            }
            "f" if held.control && held.shift => {
                self.look_for(window, cx);
                true
            }
            "+" | "=" if held.control => {
                self.zoom(Some(1.), cx);
                true
            }
            "-" if held.control => {
                self.zoom(Some(-1.), cx);
                true
            }
            "0" if held.control => {
                self.zoom(None, cx);
                true
            }
            "insert" if held.shift => {
                self.paste(cx);
                true
            }
            "pageup" if held.shift => {
                self.screen.scroll(self.screen.size.rows as i32 - 1);
                true
            }
            "pagedown" if held.shift => {
                self.screen.scroll(1 - self.screen.size.rows as i32);
                true
            }
            _ => match keys::bytes(stroke, self.screen.mode()) {
                Some(data) => {
                    self.write(data);
                    true
                }
                None => false,
            },
        };
        if taken {
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn write(&mut self, data: Vec<u8>) {
        self.screen.term.selection = None;
        self.screen.go_bottom();
        self.send(data);
    }

    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.screen.selected() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.screen.term.selection = None;
    }

    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let data = self.screen.paste(&text);
            self.write(data);
        }
    }
}

impl EntityInputHandler for Console {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: 0..0, reversed: false })
    }

    fn set_selected_text_range(&mut self, _: Range<usize>, _: &mut Window, _: &mut Context<Self>) {}

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_live() && !text.is_empty() {
            self.write(text.as_bytes().to_vec());
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) {}

    fn bounds_for_range(&mut self, _: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let cursor = self.screen.term.grid().cursor.point;
        let corner = gpui::point(bounds.origin.x + self.cell * cursor.column.0 as f32, bounds.origin.y + self.row * cursor.line.0 as f32);
        Some(Bounds::new(corner, size(self.cell, self.row)))
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}
