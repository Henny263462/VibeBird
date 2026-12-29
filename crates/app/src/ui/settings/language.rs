use super::Settings;
use super::parts::line;
use crate::language;
use crate::theme::{Colors, FONT};
use crate::ui::widgets::{icon, quiet_button};
use gpui::{ClickEvent, Context, Div, FontWeight, MouseDownEvent, Stateful, anchored, deferred, div, prelude::*, px};
use vibebird_speech::{Tongue, say};

impl Settings {
    pub(super) fn language(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let wish = &self.hub.read(cx).saved.language;
        let now = Tongue::from_code(wish).map_or(say("Wie Windows"), Tongue::name);
        let button = quiet_button("language", now, c)
            .h(px(36.))
            .px(px(13.))
            .gap(px(9.))
            .text_size(px(13.))
            .child(icon("down", 13., c.mid))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|settings, _: &ClickEvent, _, cx| {
                settings.choosing = !settings.choosing;
                cx.notify();
            }));
        let place = div().relative().flex_none().child(button).when(self.choosing, |place| {
            let card = anchored().snap_to_window_with_margin(px(8.)).child(self.tongues(c, cx));
            place.child(div().absolute().top(px(42.)).left_0().child(deferred(card).with_priority(1)))
        });
        line(say("Sprache"), "", place, c)
    }

    fn tongues(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let wish = self.hub.read(cx).saved.language.clone();
        let names = Tongue::ALL.map(|tongue| (tongue.code(), tongue.name()));
        let rows = std::iter::once(("", say("Wie Windows"))).chain(names).map(|(code, name)| {
            let (on, hover) = (wish == code, c.hover);
            div()
                .id(name)
                .h(px(33.))
                .mx(px(6.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .when(on, |row| row.font_weight(FontWeight::SEMIBOLD))
                .child(div().flex_1().child(name))
                .when(on, |row| row.child(icon("check", 14., c.accent)))
                .on_click(cx.listener(move |settings, _, window, cx| {
                    settings.choosing = false;
                    language::apply(code, cx);
                    window.set_window_title(say("VibeBird Einstellungen"));
                    settings.hub.update(cx, |hub, cx| {
                        hub.saved.language = code.to_string();
                        hub.saved.store();
                        cx.notify();
                    });
                    cx.refresh_windows();
                }))
        });
        div()
            .id("languages")
            .occlude()
            .w(px(190.))
            .py(px(6.))
            .rounded(px(11.))
            .bg(c.panel)
            .border_1()
            .border_color(c.track)
            .shadow_lg()
            .font_family(FONT)
            .text_size(px(13.))
            .text_color(c.text)
            .on_mouse_down_out(cx.listener(|settings, _: &MouseDownEvent, _, cx| {
                settings.choosing = false;
                cx.notify();
            }))
            .children(rows)
    }
}
