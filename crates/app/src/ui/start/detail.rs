use vibebird_speech::say;
use super::{Start, ago, first, mark};
use crate::device::Item;
use crate::files::bytes;
use crate::send::strip;
use crate::theme::{Colors, MONO, colors};
use crate::ui::devices::{Kind, Open};
use crate::ui::widgets::icon;
use gpui::{AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use std::time::Duration;

impl Start {
    pub(super) fn detail(&self, cx: &mut Context<Self>) -> Div {
        let side = div().w(px(296.)).flex_none().h_full().pt(px(12.)).pb(px(20.)).pl(px(22.)).pr(px(24.));
        match self.current(cx) {
            Some(item) => side.child(self.who(&item, cx)).child(self.actions(&item, cx)).children(self.power(&item, cx))
                .children(self.sendings(&item, cx))
                .children(self.running(&item, cx))
                .child(self.facts(&item, cx)),
            None => side,
        }
    }

    fn who(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let (symbol, color) = mark(item, &c);
        let system = match (item.met.system.as_str(), item.target.is_phone()) {
            ("", true) => say("Handy"),
            ("", false) => say("Unbekanntes System"),
            (system, _) => system,
        };
        div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div().size(px(48.)).flex_none().flex().items_center().justify_center().rounded(px(11.)).bg(c.hover).child(icon(symbol, 25., color)),
            )
            .child(
                div()
                    .min_w_0()
                    .child(div().truncate().text_size(px(18.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(item.target.name.clone()))
                    .child(div().text_size(px(13.)).line_height(px(18.)).text_color(c.mid).child(system.to_string())),
            )
    }

    fn actions(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let space = div().mt(px(18.)).flex().flex_col().gap(px(3.));
        if item.target.picks_up() {
            let hint = say("Das iPhone holt alles ab, sobald du dort VibeBird öffnest.");
            let hint = div().pt(px(7.)).text_size(px(13.)).text_color(c.mid).child(hint);
            return space.child(self.send(item, true, cx)).child(hint);
        }
        if item.target.is_phone() {
            return space.child(div().text_size(px(13.)).text_color(c.mid).child(say("Handys lassen sich von außen nicht öffnen.")));
        }
        let (main, rouses) = (first(item), Self::can_rouse(item));
        let space = if rouses { space.child(self.rouse(item, cx)) } else { space };
        let lead = if item.target.desktop { Kind::Screen } else { Kind::Terminal };
        let all = [(Kind::Screen, "mon", say("Bildschirm")), (Kind::Terminal, "term", say("Konsole")), (Kind::Files, "folder", say("Dateien"))];
        let shown = all.into_iter().filter(|(kind, ..)| item.target.desktop || *kind != Kind::Screen);
        space.children(shown.map(|(kind, symbol, label)| {
            let target = item.target.clone();
            let on = kind == lead && !rouses;
            let hover = if on { c.main_hover } else { c.hover };
            let color = if on { gpui::white() } else { c.text.into() };
            div()
                .id(label)
                .h(px(38.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(8.))
                .text_color(color)
                .when(on, |row| row.bg(c.main).font_weight(FontWeight::MEDIUM).mb(px(3.)))
                .when(main.is_none(), |row| row.opacity(0.45))
                .when(main.is_some(), |row| {
                    row.cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(Open(target.clone(), kind))))
                })
                .child(icon(symbol, 17., if on { gpui::white() } else { c.mid.into() }))
                .child(label)
        }))
        .when(item.target.vibebird, |space| space.child(self.send(item, false, cx)))
    }

    fn send(&self, item: &Item, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = colors(cx);
        let (target, ready) = (item.target.clone(), item.takes_post());
        let hover = if on { c.main_hover } else { c.hover };
        div()
            .id("send-here")
            .h(px(38.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .when(on, |row| row.bg(c.main).text_color(gpui::white()).font_weight(FontWeight::MEDIUM))
            .when(!ready, |row| row.opacity(0.45))
            .when(ready, |row| {
                row.cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_, _, cx| crate::windows::send(Some(target.clone()), None, cx))
            })
            .child(icon("plane", 17., if on { gpui::white() } else { c.mid.into() }))
            .child(say("Senden"))
    }

    fn sendings(&self, item: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let c = colors(cx);
        let sendings = &self.hub.read(cx).post.sendings;
        let mine: Vec<_> = sendings.iter().filter(|sending| sending.address == item.target.address).rev().take(3).map(|one| strip(one, &c)).collect();
        (!mine.is_empty()).then(|| div().mt(px(12.)).px(px(14.)).children(mine))
    }

    fn facts(&self, item: &Item, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let mut facts: Vec<(&'static str, String)> = Vec::new();
        if item.linked {
            facts.push((say("Verbindung"), if item.relayed { say("Umweg") } else { say("Direkt") }.into()));
            if item.latency >= 0.05 {
                facts.push((say("Antwortzeit"), item.state()));
            }
            facts.push((say("Empfangen"), bytes(item.received)));
            facts.push((say("Gesendet"), bytes(item.sent)));
        } else if item.met.last > 0 {
            facts.push((say("Zuletzt online"), ago(item.met.last)));
        }
        if !item.met.version.is_empty() {
            facts.push(("VibeBird", item.met.version.clone()));
        }
        div()
            .mt(px(18.))
            .pt(px(12.))
            .border_t_1()
            .border_color(c.line)
            .child(self.address(item, &c, cx))
            .children(facts.into_iter().map(|(label, text)| fact(label, &c).child(text)))
    }

    fn address(&self, item: &Item, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let address = item.target.address.clone();
        let (hover, copied) = (c.text, self.copied);
        fact(say("Adresse"), c)
            .child(
                div()
                    .id("copy-address")
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .text_color(c.text)
                    .hover(move |style| style.text_color(hover))
                    .when(!copied, |line| line.font_family(MONO).text_size(px(12.5)))
                    .child(SharedString::from(if copied { say("Kopiert").into() } else { address.clone() }))
                    .child(icon(if copied { "check" } else { "copy" }, 13., if copied { c.ok } else { c.low }))
                    .on_click(cx.listener(move |start, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                        start.copied = true;
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(1400)).await;
                            let _ = this.update(cx, |start, cx| {
                                start.copied = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            )
            .into_any_element()
    }
}

fn fact(label: &'static str, c: &Colors) -> Div {
    div().h(px(28.)).flex().items_center().justify_between().text_size(px(13.)).text_color(c.text).child(div().text_color(c.low).child(label))
}
