use vibebird_speech::{fill, say};
use super::half::{Dragged, Ghost, Half};
use super::{kind, text};
use crate::theme::{Colors, colors};
use crate::ui::widgets::icon;
use gpui::{
    AnyElement, App, Context, Div, ExternalPaths, MouseButton, MouseDownEvent, NavigationDirection, SharedString, Stateful, Window, div, prelude::*,
    px, uniform_list,
};
use gpui_component::input::Input;
use std::ops::Range;
use vibebird_remote::Entry;

pub fn ghost(label: SharedString, cx: &App) -> Div {
    let c = colors(cx);
    div()
        .px(px(12.))
        .py(px(7.))
        .rounded(px(8.))
        .bg(c.main)
        .text_color(gpui::white())
        .text_size(px(13.))
        .font_family(crate::theme::FONT)
        .shadow_lg()
        .child(label)
}

fn has_dates(window: &Window) -> bool {
    window.viewport_size().width > px(860.)
}

impl Half {
    fn rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let (shown, dates) = (self.shown.clone(), has_dates(window));
        range.filter_map(|index| shown.get(index).cloned().map(|entry| div().w_full().child(self.row(index, entry, dates, cx)))).collect()
    }

    fn row(&self, index: usize, entry: Entry, dates: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = colors(cx);
        let chosen = self.chosen.contains(&entry.name);
        let editing = self.edit.as_ref().filter(|edit| edit.old.as_deref() == Some(entry.name.as_str()));
        let name = match editing {
            Some(edit) => div().flex_1().child(Input::new(&edit.input).appearance(false).bordered(false)).into_any_element(),
            None => div().flex_1().min_w_0().truncate().child(entry.name.clone()).into_any_element(),
        };
        let (symbol, color) = kind::symbol(&entry, &c);
        let small = || div().flex_none().text_size(px(12.5)).text_color(c.low);
        let mut row = div()
            .id(("file", index))
            .h(px(34.))
            .mx(px(8.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(7.))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(entry.hidden, |row| row.opacity(0.6))
            .text_size(px(13.5))
            .when(chosen, |row| row.bg(c.soft))
            .when(!chosen, |row| row.hover(|style| style.bg(c.hover)))
            .child(icon(symbol, 17., color))
            .child(name)
            .when(dates, |row| row.child(small().w(px(82.)).child(kind::date(entry.changed))))
            .child(small().w(px(62.)).text_right().when(!entry.folder, |size| size.child(text::bytes(entry.size))));
        if let Some(dragged) = self.dragged(&entry.name) {
            row = row.on_drag(dragged, |dragged: &Dragged, _, _, cx| {
                let label = match dragged.names.as_slice() {
                    [one] => one.clone(),
                    many => fill("{} Dateien", &[&many.len()]),
                };
                cx.new(|_| Ghost(label.into()))
            });
        }
        if entry.folder {
            let (inside, outside) = (entry.name.clone(), entry.name.clone());
            row = row
                .drag_over::<Dragged>(move |style, _, _, _| style.border_color(c.main))
                .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(c.main))
                .on_drop(cx.listener(move |half, dragged: &Dragged, _, cx| {
                    cx.stop_propagation();
                    half.drop_here(dragged, Some(&inside), cx);
                }))
                .on_drop(cx.listener(move |half, paths: &ExternalPaths, _, cx| {
                    cx.stop_propagation();
                    half.drop_outside(paths, Some(&outside), cx);
                }));
        }
        let clicked = entry.clone();
        row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |half, event: &MouseDownEvent, window, cx| half.right_click(Some((index, &clicked)), event, window, cx)),
        )
        .on_click(cx.listener(move |half, event, window, cx| half.click(index, &entry, event, window, cx)))
    }

    fn list(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let count = self.shown.len();
        if count == 0 {
            let text = match (self.loading, self.search.is_some()) {
                (true, _) => say("Wird geladen …"),
                (_, true) => say("Nichts gefunden."),
                _ => say("Dieser Ordner ist leer."),
            };
            return div().flex_1().p(px(20.)).text_size(px(13.5)).text_color(c.low).child(text).into_any_element();
        }
        uniform_list("files", count, cx.processor(Self::rows)).track_scroll(&self.scroll).flex_1().min_h_0().py(px(8.)).into_any_element()
    }
}

impl Render for Half {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let creating = self.edit.as_ref().filter(|edit| edit.old.is_none()).map(|edit| edit.input.clone());
        div()
            .id("half")
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .drag_over::<Dragged>(move |style, _, _, _| style.bg(c.soft))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(c.soft))
            .on_drop(cx.listener(|half, dragged: &Dragged, _, cx| half.drop_here(dragged, None, cx)))
            .on_drop(cx.listener(|half, paths: &ExternalPaths, _, cx| half.drop_outside(paths, None, cx)))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(|half, _, _, cx| half.go_back(cx)))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), cx.listener(|half, _, _, cx| half.go_forth(cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|half, event: &MouseDownEvent, window, cx| half.right_click(None, event, window, cx)))
            .child(self.head(&c, cx))
            .child(self.path(&c, window, cx))
            .child(self.heads(has_dates(window), &c, cx))
            .children(self.problem.clone().map(|problem| {
                div().id("problem").px(px(20.)).py(px(10.)).text_size(px(13.)).text_color(c.danger).cursor_pointer().child(problem).on_click(
                    cx.listener(|half, _, _, cx| {
                        half.problem = None;
                        cx.notify();
                    }),
                )
            }))
            .children(creating.map(|input| {
                div()
                    .h(px(38.))
                    .mt(px(8.))
                    .mx(px(8.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .bg(c.soft)
                    .child(icon("folder", 17., c.accent))
                    .child(Input::new(&input).appearance(false).bordered(false))
            }))
            .child(self.list(&c, cx))
            .child(self.foot(&c, cx))
            .children(self.menu(&c, cx))
    }
}
