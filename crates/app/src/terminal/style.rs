use vibebird_speech::say;
use super::{Console, palette, palette::Theme};
use crate::hub::hub;
use crate::saved::Pen;
use crate::theme::{Colors, MONO};
use crate::ui::widgets::{choice, choices, icon, small_icon};
use gpui::{AnyElement, Context, Div, Pixels, Stateful, div, prelude::*, px, rgb};

const SMALL: f32 = 8.;
const LARGE: f32 = 30.;

pub fn text(pen: &Pen) -> Pixels {
    px(pen.size.clamp(SMALL, LARGE))
}

pub fn row(pen: &Pen) -> Pixels {
    (text(pen) * if pen.airy { 1.5 } else { 1.25 }).round()
}

impl Console {
    pub(super) fn restyle(&mut self, change: impl FnOnce(&mut Pen), cx: &mut Context<Self>) {
        hub(cx).update(cx, |hub, _| {
            change(&mut hub.saved.pen);
            hub.saved.store();
        });
        cx.refresh_windows();
        cx.notify();
    }

    pub(super) fn zoom(&mut self, step: Option<f32>, cx: &mut Context<Self>) {
        let normal = Pen::default().size;
        self.restyle(|pen| pen.size = step.map_or(normal, |step| (pen.size + step).clamp(SMALL, LARGE)), cx);
    }

    fn sample(&self, index: usize, theme: &'static Theme, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.hover;
        let dots = [1, 3, 2, 6, 4, 5].map(|color| div().size(px(6.)).rounded_full().bg(rgb(theme.colors[color])));
        div()
            .id(theme.name)
            .h(px(36.))
            .mx(px(6.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(11.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(
                div()
                    .w(px(84.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .rounded(px(5.))
                    .bg(rgb(theme.back))
                    .border_1()
                    .border_color(c.track)
                    .child(div().mr(px(2.)).font_family(MONO).text_size(px(11.)).text_color(rgb(theme.front)).child("$"))
                    .children(dots),
            )
            .child(div().flex_1().child(vibebird_speech::say(theme.name)))
            .when(self.pen.palette == index, |row| row.child(icon("check", 15., c.main)))
            .on_click(cx.listener(move |console, _, _, cx| console.restyle(|pen| pen.palette = index, cx)))
    }

    pub(super) fn styles(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.styling {
            return None;
        }
        let (airy, bar) = (self.pen.airy, self.pen.bar);
        let line = |label: &'static str| div().h(px(40.)).px(px(14.)).flex().items_center().justify_between().child(label);
        let spacing = [(say("Eng"), false), (say("Luftig"), true)].map(|(label, value)| {
            choice(label, airy == value, c).on_click(cx.listener(move |console, _, _, cx| console.restyle(|pen| pen.airy = value, cx)))
        });
        let cursor = [(say("Block"), false), (say("Strich"), true)].map(|(label, value)| {
            choice(label, bar == value, c).on_click(cx.listener(move |console, _, _, cx| console.restyle(|pen| pen.bar = value, cx)))
        });
        let size = div()
            .flex()
            .items_center()
            .child(small_icon("smaller", "min", c).on_click(cx.listener(|console, _, _, cx| console.zoom(Some(-1.), cx))))
            .child(div().w(px(40.)).text_center().child(format!("{}", self.pen.size).replace('.', ",")))
            .child(small_icon("larger", "plus", c).on_click(cx.listener(|console, _, _, cx| console.zoom(Some(1.), cx))));
        let samples: Vec<_> = palette::all(c).enumerate().map(|(index, theme)| self.sample(index, theme, c, cx)).collect();
        let card = div()
            .id("styles")
            .occlude()
            .absolute()
            .bottom(px(8.))
            .right(px(22.))
            .w(px(270.))
            .py(px(6.))
            .rounded(px(12.))
            .bg(c.panel)
            .border_1()
            .border_color(c.track)
            .shadow_lg()
            .text_size(px(13.))
            .on_mouse_down_out(cx.listener(|console, _, _, cx| {
                console.styling = false;
                console.styled = Some(std::time::Instant::now());
                cx.notify();
            }))
            .children(samples)
            .child(div().my(px(6.)).h(px(1.)).bg(c.line))
            .child(line(say("Schriftgröße")).child(size))
            .child(line(say("Zeilen")).child(choices(c).children(spacing)))
            .child(line(say("Cursor")).child(choices(c).children(cursor)));
        Some(card.into_any_element())
    }
}
