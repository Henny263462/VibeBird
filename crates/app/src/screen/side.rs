use vibebird_speech::{fill, number, say};
use super::Screen;
use crate::theme::Colors;
use crate::ui::widgets::{choice, choices, quiet_button, switch};
use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px};
use vibebird_screen::words::{Act, Wish};

const TASKS: [(u16, bool); 6] = [(0x1d, true), (0x2a, true), (0x01, true), (0x01, false), (0x2a, false), (0x1d, false)];

fn row(label: &'static str, control: impl IntoElement) -> Div {
    div().flex().items_center().justify_between().min_h(px(42.)).child(div().font_weight(FontWeight::MEDIUM).child(label)).child(control)
}

fn head(text: &'static str, c: &Colors) -> Div {
    div().mt(px(16.)).mb(px(7.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(c.low).child(text)
}

impl Screen {
    fn pick<const N: usize>(&self, all: [(&'static str, u16); N], now: u16, set: fn(&mut Wish, u16), c: &Colors, cx: &mut Context<Self>) -> Div {
        choices(c).justify_between().children(all.map(|(label, value)| {
            choice(label, value == now, c).on_click(cx.listener(move |screen, _, _, cx| screen.change(|wish| set(wish, value), cx)))
        }))
    }

    pub(super) fn side(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let wish = self.view.wish;
        let frames = [("30", 30), ("60", 60), ("90", 90), ("120", 120), ("144", 144)];
        let rates = [("Auto", 0), ("5", 5), ("15", 15), ("40", 40), ("100", 100)];
        let sizes = [("100 %", 100), ("75 %", 75), ("50 %", 50)];
        let watch = self.view.watch;
        let grab = self.view.grab;
        div()
            .id("screen-options")
            .w(px(300.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .px(px(18.))
            .pb(px(18.))
            .bg(c.panel)
            .border_l_1()
            .border_color(c.line)
            .child(head(say("Bilder pro Sekunde"), c))
            .child(self.pick(frames, wish.frames, |wish, value| wish.frames = value, c, cx))
            .child(head(say("Datenmenge in Mbit/s"), c))
            .child(self.pick(rates, wish.megabits, |wish, value| wish.megabits = value, c, cx))
            .child(head(say("Auflösung"), c))
            .child(self.pick(sizes, wish.percent.into(), |wish, value| wish.percent = value as u8, c, cx))
            .child(head(say("Mitnehmen"), c))
            .child(row(
                say("Ton"),
                switch("sound-on", wish.sound, c).on_click(cx.listener(|screen, _, _, cx| screen.change(|wish| wish.sound = !wish.sound, cx))),
            ))
            .child(row(
                say("Zwischenablage"),
                switch("clip-on", wish.clipboard, c)
                    .on_click(cx.listener(|screen, _, _, cx| screen.change(|wish| wish.clipboard = !wish.clipboard, cx))),
            ))
            .child(row(
                say("Windows-Taste und Alt+Tab"),
                switch("grab-on", grab, c).on_click(cx.listener(move |screen, _, _, cx| {
                    screen.view.grab = !grab;
                    if let Some(viewer) = &screen.viewer {
                        viewer.grab_keys(!grab);
                    }
                    screen.remember(cx);
                })),
            ))
            .child(row(
                say("Nur zusehen"),
                switch("watch-on", watch, c).on_click(cx.listener(move |screen, _, _, cx| {
                    screen.view.watch = !watch;
                    if let Some(viewer) = &screen.viewer {
                        viewer.watch_only(!watch);
                    }
                    cx.notify();
                })),
            ))
            .child(head(say("Anzeige"), c))
            .child(row(
                say("Werte in der Leiste"),
                switch("stats-on", self.view.stats, c).on_click(cx.listener(|screen, _, _, cx| {
                    screen.view.stats = !screen.view.stats;
                    screen.remember(cx);
                })),
            ))
            .child(self.details(c))
            .child(quiet_button("tasks", say("Task-Manager öffnen"), c).mt(px(14.)).w_full().h(px(36.)).on_click(cx.listener(|screen, _, _, _| {
                if let Some(viewer) = &screen.viewer {
                    TASKS.iter().for_each(|(code, down)| viewer.act(Act::Key { code: *code, down: *down }));
                }
                screen.frame.focus();
            })))
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(12.5))
                    .text_color(c.low)
                    .child(say("Vollbild: Strg+Alt+Enter. Die Leiste kommt, wenn du mit der Maus ganz nach oben fährst.")),
            )
            .into_any_element()
    }

    fn details(&self, c: &Colors) -> Div {
        let stats = &self.stats;
        let lines = [
            self.about.clone(),
            fill("Weg hin und zurück {} ms", &[&number(stats.trip, 1)]),
            fill("Packen {} ms, entpacken {} ms", &[&number(stats.encode, 1), &number(stats.decode, 1)]),
            fill("Verlust {} %", &[&number(stats.loss, 1)]),
        ];
        div().text_size(px(12.5)).line_height(px(19.)).text_color(c.mid).children(lines)
    }
}
