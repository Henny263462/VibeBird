use vibebird_speech::say;
use super::half::{Half, Step};
use super::kind::Sort;
use super::menu::Menu;
use super::text;
use crate::theme::Colors;
use crate::ui::widgets::{icon, small_icon};
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use gpui_component::input::Input;

const LETTER: f32 = 7.6;

impl Half {
    pub(super) fn head(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let left = self.symbol == "home";
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(20.))
            .pr(px(10.))
            .text_size(px(13.5))
            .child(icon(self.symbol, 16., c.mid))
            .child(div().ml(px(5.)).flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(self.title.clone()))
            .when(!self.chosen.is_empty(), |head| {
                let symbol = if left { "send" } else { "back" };
                head.child(small_icon("send", symbol, c).on_click(cx.listener(|half, _, _, cx| half.send(cx)))).child(
                    small_icon("delete", "trash", c).on_click(cx.listener(|half, _, _, cx| {
                        half.doubt = half.picked();
                        cx.notify();
                    })),
                )
            })
            .child(small_icon("new", "newfolder", c).on_click(cx.listener(|half, _, window, cx| half.start_edit(None, window, cx))))
            .child(small_icon("look", "search", c).on_click(cx.listener(|half, _, window, cx| half.look_for(window, cx))))
            .child(small_icon("refresh", "again", c).on_click(cx.listener(|half, _, _, cx| half.refresh(cx))))
    }

    pub(super) fn path(&self, c: &Colors, window: &Window, cx: &mut Context<Self>) -> Div {
        let faint = |button: Stateful<Div>, on: bool| button.when(!on, |button| button.opacity(0.35));
        let above = self.place.as_ref().and_then(|place| place.parent(&self.folder)).is_some();
        let content = match self.search.as_ref().or(self.route.as_ref()) {
            Some((input, _)) => {
                let symbol = if self.search.is_some() { "search" } else { "folder" };
                let line = div().flex_1().min_w_0().flex().items_center().pl(px(6.)).child(icon(symbol, 14., c.low));
                line.child(div().flex_1().min_w_0().child(Input::new(input).appearance(false).bordered(false).focus_bordered(false)))
                    .into_any_element()
            }
            None => self.crumbs(c, window, cx),
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(12.))
            .pr(px(12.))
            .pb(px(9.))
            .child(faint(small_icon("back", "left", c), !self.back.is_empty()).on_click(cx.listener(|half, _, _, cx| half.go_back(cx))))
            .child(faint(small_icon("forth", "right", c), !self.forth.is_empty()).on_click(cx.listener(|half, _, _, cx| half.go_forth(cx))))
            .child(faint(small_icon("up", "up", c), above).on_click(cx.listener(|half, _, _, cx| half.up(cx))))
            .child(
                div()
                    .ml(px(5.))
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .pl(px(4.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .bg(c.hover)
                    .overflow_hidden()
                    .child(small_icon("spots", "home", c).size(px(26.)).on_click(cx.listener(|half, event: &ClickEvent, _, cx| {
                        half.menu = (!half.spots.is_empty()).then(|| Menu::Spots(event.position()));
                        cx.notify();
                    })))
                    .child(content),
            )
    }

    fn crumbs(&self, c: &Colors, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let here = self.place.as_ref().is_none_or(|place| place.is_here());
        let all = text::crumbs(&self.folder, here);
        let room = ((f32::from(window.viewport_size().width) / 2. - 220.) / LETTER).max(12.) as usize;
        let mut left = room;
        let from = all.iter().rposition(|(name, _)| {
            let need = name.chars().count() + 3;
            let fits = left >= need;
            left = left.saturating_sub(need);
            !fits
        });
        let from = from.map_or(0, |index| (index + 1).min(all.len() - 1));
        let last = all.len() - 1;
        let hidden = from.checked_sub(1).map(|index| ("…".to_string(), all[index].1.clone(), false));
        let shown = all.into_iter().enumerate().skip(from).map(|(index, (name, folder))| (name, folder, index == last));
        let crumbs: Vec<_> = hidden
            .into_iter()
            .chain(shown)
            .enumerate()
            .map(|(index, (name, folder, last))| {
                let (light, hover) = (c.track, c.text);
                let crumb = div()
                    .id(("crumb", index))
                    .h(px(24.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .min_w_0()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(if last { c.text } else { c.mid })
                    .hover(move |style| style.bg(light).text_color(hover))
                    .child(div().truncate().child(SharedString::from(name)))
                    .on_click(cx.listener(move |half, _, window, cx| {
                        cx.stop_propagation();
                        window.focus(&half.focus, cx);
                        half.visit(folder.clone(), Step::New, cx);
                    }));
                div()
                    .flex()
                    .items_center()
                    .when(last, |part| part.min_w_0())
                    .when(!last, |part| part.flex_none())
                    .child(crumb)
                    .when(!last, |part| part.child(icon("right", 11., c.low)))
            })
            .collect();
        div()
            .id("path")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .text_size(px(13.))
            .cursor_text()
            .children(crumbs)
            .on_click(cx.listener(|half, _, window, cx| half.start_route(window, cx)))
            .into_any_element()
    }

    pub(super) fn heads(&self, dates: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let head = |label: &'static str, sort: Sort| {
            let (on, hover) = (self.sort == sort, c.text);
            div()
                .id(label)
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .hover(move |style| style.text_color(hover))
                .when(on, |head| head.text_color(c.mid))
                .child(label)
                .when(on, |head| head.child(icon(if self.down { "down" } else { "above" }, 11., c.mid)))
                .on_click(cx.listener(move |half, _, _, cx| {
                    half.down = if half.sort == sort { !half.down } else { sort != Sort::Name };
                    half.sort = sort;
                    half.arrange(cx);
                }))
        };
        div()
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(49.))
            .pr(px(21.))
            .border_b_1()
            .border_color(c.line)
            .text_size(px(12.))
            .text_color(c.low)
            .child(div().flex_1().min_w_0().flex().child(head(say("Name"), Sort::Name)))
            .when(dates, |row| row.child(div().w(px(82.)).flex_none().child(head(say("Geändert"), Sort::Changed))))
            .child(div().w(px(62.)).flex_none().flex().justify_end().child(head(say("Größe"), Sort::Size)))
    }
}
