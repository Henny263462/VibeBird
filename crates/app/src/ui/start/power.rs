use vibebird_speech::say;
use crate::account::exit_label;
use crate::hub::{Phase, hub};
use crate::theme::{Colors, MONO};
use crate::ui::widgets::{dot, icon, main_button, quiet_button, switch};
use crate::ui::window::Main;
use gpui::{
    AnyElement, App, Bounds, Context, Div, FontWeight, Global, Pixels, SharedString, Stateful, Window, canvas, deferred, div, prelude::*, px,
};
use std::time::{Duration, Instant};
use vibebird_link::Profile;

pub struct Cover(pub Pixels);

impl Global for Cover {}

#[derive(Default)]
pub struct Menu {
    pub open: bool,
    sure: bool,
    closed: Option<Instant>,
    profiles: Vec<Profile>,
}

impl Main {
    pub(in crate::ui) fn pill(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let phase = &hub(cx).read(cx).phase;
        let label = match phase {
            Phase::Ready => say("Verbunden"),
            Phase::Off => say("Getrennt"),
            _ => say("Verbinde …"),
        };
        let hover = c.hover;
        div()
            .id("power-pill")
            .h(px(30.))
            .px(px(11.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .text_size(px(13.))
            .cursor_pointer()
            .when(self.menu.open, |pill| pill.bg(c.hover))
            .hover(move |style| style.bg(hover))
            .child(dot(*phase == Phase::Ready, c))
            .child(label)
            .child(icon("down", 14., c.low))
            .on_click(cx.listener(|main, _, _, cx| {
                let just_closed = main.menu.closed.is_some_and(|closed| closed.elapsed() < Duration::from_millis(300));
                if !just_closed {
                    main.open_menu(cx);
                }
            }))
    }

    fn open_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = Menu { open: true, profiles: std::mem::take(&mut self.menu.profiles), ..Default::default() };
        cx.notify();
        let asking = hub(cx).read(cx).profiles();
        cx.spawn(async move |this, cx| {
            let found = asking.await.unwrap_or_default();
            let _ = this.update(cx, |main, cx| {
                main.menu.profiles = found;
                cx.notify();
            });
        })
        .detach();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu.open = false;
        self.menu.sure = false;
        self.menu.closed = Some(Instant::now());
        cx.set_global(Cover(px(0.)));
        cx.notify();
    }

    fn turn(&mut self, on: bool, cx: &mut Context<Self>) {
        let busy = self.tabs.iter().any(|tab| tab.is_live(cx)) || hub(cx).read(cx).has_guests();
        if !on && busy && !self.menu.sure {
            self.menu.sure = true;
            cx.notify();
            return;
        }
        self.menu.sure = false;
        hub(cx).update(cx, |hub, cx| hub.power(on, cx));
    }

    pub(in crate::ui) fn menu(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.menu.open {
            return None;
        }
        let here = hub(cx);
        let hub = here.read(cx);
        let on = hub.phase == Phase::Ready;
        let own = if hub.own_address.is_empty() { String::new() } else { format!("{}, {}", hub.own_name, hub.own_address) };
        let exits = if on { hub.exits.clone() } else { Vec::new() };
        let guests = hub.has_guests();
        let direct = exits.iter().all(|exit| !exit.selected);
        let ways = std::iter::once((None, say("Direkt").to_string(), direct))
            .chain(exits.iter().map(|exit| (Some(exit.id.clone()), exit_label(&exit.id).to_string(), exit.selected)));
        let ways: Vec<_> = ways
            .map(|(id, label, chosen)| {
                option("way", label, chosen, c).on_click(cx.listener(move |_, _, _, cx| {
                    let id = id.clone();
                    crate::hub::hub(cx).update(cx, |hub, cx| hub.choose_exit(id, cx));
                }))
            })
            .collect();
        let profiles: Vec<_> = self
            .menu
            .profiles
            .iter()
            .map(|profile| {
                let id = profile.id.clone();
                let name = if id == "default" { say("Standard").into() } else { profile.name.clone() };
                option("profile", name, profile.active, c).on_click(cx.listener(move |main, _, _, cx| {
                    let id = id.clone();
                    crate::hub::hub(cx).update(cx, |hub, cx| hub.choose_profile(id, cx));
                    main.close_menu(cx);
                }))
            })
            .collect();
        let card = div()
            .id("power-menu")
            .occlude()
            .absolute()
            .top(px(44.))
            .right(px(150.))
            .w(px(290.))
            .py(px(6.))
            .rounded(px(12.))
            .bg(c.panel)
            .border_1()
            .border_color(c.track)
            .shadow_lg()
            .text_size(px(13.5))
            .on_mouse_down_out(cx.listener(|main, _, _, cx| main.close_menu(cx)))
            .child(canvas(|_, _, _| (), cover).absolute().size_full())
            .child(
                div()
                    .px(px(16.))
                    .py(px(9.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .line_height(px(18.))
                            .child(div().font_weight(FontWeight::MEDIUM).child("NetBird"))
                            .child(div().text_size(px(12.)).font_family(MONO).text_color(c.low).child(own)),
                    )
                    .child(switch("power-switch", on, c).on_click(cx.listener(move |main, _, _, cx| main.turn(!on, cx)))),
            )
            .when(self.menu.sure, |card| card.child(self.doubt(guests, c, cx)))
            .when(!exits.is_empty(), |card| card.child(head(say("Internet über"), c)).children(ways))
            .when(self.menu.profiles.len() > 1, |card| card.child(head(say("Profil"), c)).children(profiles))
            .child(div().mt(px(6.)).pt(px(6.)).border_t_1().border_color(c.line).child(option("all", say("Alle Einstellungen"), false, c).on_click(
                cx.listener(|main, _, _, cx| {
                    main.close_menu(cx);
                    crate::windows::settings(cx);
                }),
            )));
        Some(deferred(card).with_priority(2).into_any_element())
    }

    fn doubt(&self, guests: bool, c: &Colors, cx: &mut Context<Self>) -> Div {
        let text = match guests {
            true => say("Gerade greift jemand auf diesen PC zu. Nach einer Minute verbindet er sich von selbst wieder."),
            false => say("Offene Verbindungen brechen dabei ab. Sie kommen wieder, sobald du dich verbindest."),
        };
        let small = |button: Stateful<Div>| button.h(px(32.)).px(px(13.)).text_size(px(13.));
        div().mx(px(8.)).mb(px(6.)).p(px(10.)).rounded(px(8.)).bg(c.soft).text_size(px(13.)).line_height(px(18.)).child(text).child(
            div()
                .mt(px(10.))
                .flex()
                .gap(px(8.))
                .child(small(main_button("part", say("Trennen"), c)).on_click(cx.listener(|main, _, _, cx| main.turn(false, cx))))
                .child(small(quiet_button("stay", say("Abbrechen"), c)).on_click(cx.listener(|main, _, _, cx| {
                    main.menu.sure = false;
                    cx.notify();
                }))),
        )
    }
}

fn cover(bounds: Bounds<Pixels>, (): (), window: &mut Window, cx: &mut App) {
    let bottom = bounds.bottom() + px(8.);
    if cx.try_global::<Cover>().is_none_or(|cover| cover.0 != bottom) {
        cx.set_global(Cover(bottom));
        window.refresh();
    }
}

fn head(label: &'static str, c: &Colors) -> Div {
    div().mt(px(6.)).pt(px(10.)).pb(px(3.)).px(px(16.)).border_t_1().border_color(c.line).text_size(px(12.)).text_color(c.low).child(label)
}

fn option(kind: &'static str, label: impl Into<SharedString>, on: bool, c: &Colors) -> Stateful<Div> {
    let (label, hover) = (label.into(), c.hover);
    div()
        .id(SharedString::from(format!("{kind}-{label}")))
        .h(px(34.))
        .mx(px(6.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_between()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(label)
        .when(on, |row| row.child(icon("check", 15., c.main)))
}
