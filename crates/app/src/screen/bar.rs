use vibebird_speech::{fill, number, say};
use super::{Screen, State};
use crate::theme::{Colors, MONO, colors};
use crate::ui::start::Cover;
use crate::ui::tabs::control;
use crate::ui::whirl::{stop, waiting};
use crate::ui::widgets::{choice, choices, icon, main_button, small_icon};
use crate::windows;
use gpui::{AnyElement, App, Bounds, Context, Div, FontWeight, Pixels, Window, WindowControlArea, canvas, div, prelude::*, px};
use vibebird_screen::words::Mode;

pub const HIGH: f32 = 46.;

impl Screen {
    fn picture(&self, full: bool) -> AnyElement {
        let frame = self.frame.clone();
        let hidden = if full && self.edge { px(HIGH) } else { px(0.) };
        let place = move |_, mut bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            let covered = cx.try_global::<Cover>().map_or(px(0.), |cover| cover.0 - bounds.top()).clamp(px(0.), bounds.size.height);
            bounds.origin.y += covered;
            bounds.size.height -= covered;
            frame.place(bounds, hidden + covered, window);
        };
        canvas(|bounds, _, _| bounds, place).size_full().into_any_element()
    }

    fn wait(&self, text: String, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        self.frame.hide();
        let again = stop(say("Jetzt neu verbinden"), c, cx.listener(|screen, _, window, cx| screen.renew(window, cx)));
        waiting(self.target.name.clone().into(), text, c).when(self.tries > 0, |page| page.child(again)).into_any_element()
    }

    fn message(&self, text: String, again: bool, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        self.frame.hide();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(18.))
            .child(icon(self.target.icon(), 34., c.main))
            .child(div().max_w(px(460.)).text_center().text_color(c.mid).child(text))
            .when(again, |page| {
                let renew = cx.listener(|screen, _, window, cx| screen.renew(window, cx));
                page.child(main_button("again", say("Jetzt neu verbinden"), c).on_click(renew))
            })
            .into_any_element()
    }

    fn bar(&self, window: &Window, c: &Colors, cx: &mut Context<Self>) -> Div {
        let full = window.is_fullscreen();
        let wish = self.view.wish;
        let modes = [(Mode::Work, say("Arbeit")), (Mode::Game, say("Gaming"))]
            .map(|(mode, label)| choice(label, wish.mode == mode, c).on_click(cx.listener(move |screen, _, _, cx| screen.play(mode, cx))));
        let live = self.is_live();
        let many = self.monitors.len() > 1;
        let numbers: Vec<_> = (0..self.monitors.len() as u32)
            .map(|index| {
                choice(format!("{}", index + 1), index == self.monitor, c).on_click(cx.listener(move |screen, _, _, cx| screen.switch(index, cx)))
            })
            .collect();
        let other = (0..self.monitors.len() as u32).find(|index| *index != self.monitor);
        div()
            .h(px(HIGH))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(14.))
            .when(!self.alone, |bar| bar.pr(px(10.)))
            .bg(c.bg)
            .border_b_1()
            .border_color(c.line)
            .when(self.alone || full, |bar| {
                let name = div().h_full().flex().items_center().gap(px(9.)).font_weight(FontWeight::MEDIUM);
                bar.child(name.window_control_area(WindowControlArea::Drag).child(icon("mon", 16., c.mid)).child(self.target.name.clone()))
            })
            .when(live && many, |bar| {
                bar.child(choices(c).children(numbers)).children(other.map(|other| {
                    small_icon("more", "newwindow", c)
                        .on_click(cx.listener(move |screen, _, _, cx| windows::screen(screen.target.clone(), other, cx)))
                }))
            })
            .when(live, |bar| bar.child(choices(c).children(modes)))
            .child(div().flex_1().h_full().when(self.alone, |space| space.window_control_area(WindowControlArea::Drag)))
            .when(live && self.view.stats, |bar| bar.child(div().text_size(px(12.)).font_family(MONO).text_color(c.mid).child(self.numbers())))
            .when(live, |bar| {
                bar.child(
                    small_icon("sound", if wish.sound { "sound" } else { "mute" }, c)
                        .on_click(cx.listener(|screen, _, _, cx| screen.change(|wish| wish.sound = !wish.sound, cx))),
                )
                .child(
                    small_icon("full", if full { "restore" } else { "full" }, c)
                        .on_click(cx.listener(|screen, _, window, cx| screen.full(window, cx))),
                )
                .child(small_icon("options", "gear", c).when(self.options, |button| button.bg(c.hover)).on_click(cx.listener(
                    |screen, _, _, cx| {
                        screen.options = !screen.options;
                        cx.notify();
                    },
                )))
            })
            .when(self.alone && !full, |bar| {
                bar.child(control("min", WindowControlArea::Min, c))
                    .child(control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, c))
                    .child(control("x", WindowControlArea::Close, c))
            })
    }

    fn numbers(&self) -> String {
        let stats = &self.stats;
        fill("{} ms · {} Bilder/s · {} Mbit/s", &[&number(stats.delay(), 0), &number(stats.frames, 0), &number(stats.megabits, 1)])
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let full = window.is_fullscreen();
        let content = match (&self.state, &self.trouble) {
            (State::Gate(gate, _), _) => gate.clone().into_any_element(),
            (State::Opening, _) => self.wait(say("Der Bildschirm wird geholt …").into(), &c, cx),
            (State::Lost(reason), _) if self.work.is_some() && self.tries > 0 && self.tries < super::TRIES => {
                self.wait(fill("{} Ich versuche es weiter …", &[&reason]), &c, cx)
            }
            (State::Lost(reason), _) => self.message(reason.clone(), true, &c, cx),
            (State::Live, Some(trouble)) => self.message(trouble.clone(), false, &c, cx),
            (State::Live, None) if self.about.is_empty() => self.wait(say("Der Bildschirm wird geholt …").into(), &c, cx),
            (State::Live, None) => self.picture(full),
        };
        let bar = if self.is_live() { !full || self.edge || self.options } else { self.alone || full };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(crate::theme::FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .when(bar, |page| page.child(self.bar(window, &c, cx)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(div().flex_1().min_w_0().h_full().child(content))
                    .when(self.options && self.is_live(), |row| row.child(self.side(&c, cx))),
            )
    }
}
