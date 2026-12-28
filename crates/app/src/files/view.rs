use super::half::{Dragged, Ghost, Half};
use super::text;
use crate::theme::{Colors, colors};
use crate::ui::widgets::{icon, small_icon};
use gpui::{AnyElement, App, Context, Div, ExternalPaths, FontWeight, SharedString, Stateful, Window, div, prelude::*, px, uniform_list};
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

impl Half {
    fn head(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let single = self.chosen.iter().next().filter(|_| self.chosen.len() == 1).cloned();
        div()
            .h(px(50.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(18.))
            .pr(px(10.))
            .border_b_1()
            .border_color(c.line)
            .text_size(px(13.5))
            .child(icon(self.symbol, 16., c.mid))
            .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(self.title.clone()))
            .child(match self.search.as_ref().or(self.route.as_ref()) {
                Some((input, _)) => {
                    div().flex_1().min_w_0().child(Input::new(input).appearance(false).bordered(false).focus_bordered(false)).into_any_element()
                }
                None => div()
                    .id("path")
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_color(c.mid)
                    .cursor_text()
                    .child(text::path(&self.folder))
                    .on_click(cx.listener(|half, _, window, cx| half.start_route(window, cx)))
                    .into_any_element(),
            })
            .when(!self.chosen.is_empty(), |head| {
                head.child(small_icon("send", if self.symbol == "home" { "send" } else { "back" }, c).on_click(cx.listener(|half, _, _, cx| half.send(cx))))
            })
            .children(single.map(|name| {
                small_icon("rename", "pen", c).on_click(cx.listener(move |half, _, window, cx| half.start_edit(Some(name.clone()), window, cx)))
            }))
            .child(small_icon("new", "newfolder", c).on_click(cx.listener(|half, _, window, cx| half.start_edit(None, window, cx))))
            .child(small_icon("look", "search", c).on_click(cx.listener(|half, _, window, cx| half.look_for(window, cx))))
            .child(small_icon("up", "up", c).on_click(cx.listener(|half, _, _, cx| half.up(cx))))
    }

    fn rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let shown = self.shown(cx);
        range.filter_map(|index| shown.get(index).cloned().map(|entry| div().w_full().child(self.row(index, entry, cx)))).collect()
    }

    fn row(&self, index: usize, entry: Entry, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = colors(cx);
        let chosen = self.chosen.contains(&entry.name);
        let editing = self.edit.as_ref().filter(|edit| edit.old.as_deref() == Some(entry.name.as_str()));
        let name = match editing {
            Some(edit) => div().flex_1().child(Input::new(&edit.input).appearance(false).bordered(false)).into_any_element(),
            None => div().flex_1().min_w_0().truncate().child(entry.name.clone()).into_any_element(),
        };
        let symbol = if entry.folder { icon("folder", 17., c.accent) } else { icon("doc", 17., c.low) };
        let mut row = div()
            .id(("file", index))
            .h(px(38.))
            .mx(px(8.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(px(13.5))
            .when(chosen, |row| row.bg(c.soft))
            .when(!chosen, |row| row.hover(|style| style.bg(c.hover)))
            .child(symbol)
            .child(name)
            .when(!entry.folder, |row| row.child(div().flex_none().text_size(px(12.5)).text_color(c.low).child(text::bytes(entry.size))));
        if let Some(dragged) = self.dragged(&entry.name) {
            row = row.on_drag(dragged, |dragged: &Dragged, _, _, cx| {
                let label = match dragged.names.as_slice() {
                    [one] => one.clone(),
                    many => format!("{} Dateien", many.len()),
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
        row.on_click(cx.listener(move |half, event, window, cx| half.click(index, &entry, event, window, cx)))
    }

    fn list(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let count = self.shown(cx).len();
        if count == 0 {
            let text = match (self.loading, self.search.is_some()) {
                (true, _) => "Wird geladen …",
                (_, true) => "Nichts gefunden.",
                _ => "Dieser Ordner ist leer.",
            };
            return div().flex_1().p(px(20.)).text_size(px(13.5)).text_color(c.low).child(text).into_any_element();
        }
        uniform_list("files", count, cx.processor(Self::rows)).flex_1().min_h_0().py(px(8.)).into_any_element()
    }
}

impl Render for Half {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(self.head(&c, cx))
            .children(self.problem.clone().map(|problem| {
                div()
                    .id("problem")
                    .px(px(20.))
                    .py(px(10.))
                    .text_size(px(13.))
                    .text_color(c.danger)
                    .cursor_pointer()
                    .child(problem)
                    .on_click(cx.listener(|half, _, _, cx| {
                        half.problem = None;
                        cx.notify();
                    }))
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
    }
}
