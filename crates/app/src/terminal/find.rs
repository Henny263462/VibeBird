use super::Console;
use super::screen::Screen;
use crate::theme::Colors;
use crate::ui::widgets::{icon, small_icon};
use alacritty_terminal::index::{Boundary, Direction, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::search::RegexSearch;
use gpui::{Context, Div, Entity, KeyDownEvent, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};

pub struct Find {
    input: Entity<InputState>,
    missing: bool,
    _watch: Subscription,
}

impl Screen {
    pub fn seek(&mut self, text: &str, older: bool, fresh: bool) -> bool {
        let safe: String = text
            .chars()
            .flat_map(|letter| ["\\"].into_iter().filter(move |_| letter.is_ascii_punctuation()).flat_map(str::chars).chain([letter]))
            .collect();
        let last = self.term.selection.take().and_then(|selection| selection.to_range(&self.term)).filter(|_| !fresh);
        let Ok(mut wanted) = RegexSearch::new(&safe) else { return false };
        if text.is_empty() {
            return true;
        }
        let (direction, side) = if older { (Direction::Left, Side::Left) } else { (Direction::Right, Side::Right) };
        let origin = match last {
            Some(range) if older => range.start.sub(&self.term, Boundary::None, 1),
            Some(range) => range.end.add(&self.term, Boundary::None, 1),
            None => self.term.grid().cursor.point,
        };
        let Some(found) = self.term.search_next(&mut wanted, origin, direction, side, None) else { return false };
        self.select(SelectionType::Simple, *found.start(), Side::Left);
        self.extend(*found.end(), Side::Right);
        self.term.scroll_to_point(*found.start());
        true
    }
}

impl Console {
    pub(super) fn look_for(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = match &self.find {
            Some(find) => find.input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("In der Konsole suchen"));
                let watch = cx.subscribe(&input, |console, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => console.seek(true, true, cx),
                    InputEvent::PressEnter { shift, .. } => console.seek(!shift, false, cx),
                    _ => {}
                });
                self.find = Some(Find { input: input.clone(), missing: false, _watch: watch });
                input
            }
        };
        input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn seek(&mut self, older: bool, fresh: bool, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        find.missing = !self.screen.seek(&find.input.read(cx).value(), older, fresh);
        cx.notify();
    }

    fn stop_looking(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn finder(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let find = self.find.as_ref()?;
        let bar = div()
            .absolute()
            .top(px(10.))
            .right(px(22.))
            .w(px(360.))
            .h(px(42.))
            .pl(px(13.))
            .pr(px(6.))
            .flex()
            .items_center()
            .occlude()
            .rounded(px(10.))
            .bg(c.panel)
            .border_1()
            .border_color(if find.missing { c.danger } else { c.track })
            .shadow_lg()
            .capture_key_down(cx.listener(|console, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    console.stop_looking(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(icon("search", 15., c.low))
            .child(div().flex_1().min_w_0().child(Input::new(&find.input).appearance(false).bordered(false).focus_bordered(false)))
            .child(small_icon("older", "above", c).on_click(cx.listener(|console, _, _, cx| console.seek(true, false, cx))))
            .child(small_icon("newer", "down", c).on_click(cx.listener(|console, _, _, cx| console.seek(false, false, cx))))
            .child(small_icon("stop-looking", "x", c).on_click(cx.listener(|console, _, window, cx| console.stop_looking(window, cx))));
        Some(bar)
    }
}

#[cfg(test)]
mod tests {
    use crate::terminal::screen::{Screen, Size};

    #[test]
    fn searching_goes_up_and_down_through_the_history() {
        let mut screen = Screen::new(Size { columns: 20, rows: 3 });
        screen.feed(b"Fehler 1\r\nnichts\r\nfehler 2 (a.b)\r\nc\r\nd\r\ne");
        assert!(screen.seek("fehler", true, true));
        let first = screen.term.selection.as_ref().and_then(|selection| selection.to_range(&screen.term)).unwrap();
        assert!(screen.seek("fehler", true, false));
        let second = screen.term.selection.as_ref().and_then(|selection| selection.to_range(&screen.term)).unwrap();
        assert!(second.start.line < first.start.line);
        assert_eq!(screen.selected().as_deref(), Some("Fehler"));
        assert!(screen.seek("(a.b)", true, true) && !screen.seek("(a+b)", true, true));
        assert!(screen.term.grid().display_offset() > 0);
    }
}
