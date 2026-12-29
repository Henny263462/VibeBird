use super::Start;
use crate::device::Item;
use crate::terminal::is_open;
use crate::theme::{Colors, colors};
use crate::ui::devices::{Kind, Open};
use crate::ui::widgets::{icon, small_icon};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use vibebird_remote::{Deed, Running};
use vibebird_speech::{fill, say};

const DEEDS: [Deed; 4] = [Deed::Lock, Deed::Sleep, Deed::Restart, Deed::Off];
const MOST: usize = 4;

fn label(deed: Deed, sure: bool) -> &'static str {
    match (deed, sure) {
        (Deed::Lock, _) => say("Sperren"),
        (Deed::Sleep, _) => say("Energie sparen"),
        (Deed::Restart, false) => say("Neu starten"),
        (Deed::Restart, true) => say("Wirklich neu starten?"),
        (Deed::Off, false) => say("Herunterfahren"),
        (Deed::Off, true) => say("Wirklich herunterfahren?"),
    }
}

fn span(seconds: u64) -> String {
    match seconds {
        0..60 => say("Läuft seit eben").into(),
        60..3600 => fill("Läuft seit {} min", &[&(seconds / 60)]),
        3600..172_800 => fill("Läuft seit {} h", &[&(seconds / 3600)]),
        _ => fill("Läuft seit {} Tagen", &[&(seconds / 86400)]),
    }
}

fn title(running: &Running) -> String {
    let name = running.title.rsplit(['\\', '/']).next().unwrap_or_default().trim();
    if name.is_empty() || name.to_lowercase().ends_with(".exe") { say("Konsole").into() } else { name.into() }
}

pub(super) fn row(id: impl Into<SharedString>, symbol: &'static str, text: &'static str, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    div()
        .id(id.into())
        .h(px(38.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon(symbol, 17., c.mid))
        .child(div().flex_1().child(text))
}

impl Start {
    pub(super) fn can_rouse(item: &Item) -> bool {
        !item.online && !item.met.lans.is_empty()
    }

    pub(super) fn rouse(&self, item: &Item, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = colors(cx);
        let waking = self.hub.read(cx).cares.get(&item.target.address).is_some_and(|care| care.waking.is_some());
        let (target, hover) = (item.target.clone(), c.main_hover);
        div()
            .id("rouse")
            .h(px(38.))
            .mb(px(3.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .bg(c.main)
            .text_color(gpui::white())
            .font_weight(FontWeight::MEDIUM)
            .child(icon("power", 17., gpui::white()))
            .when(waking, |row| row.opacity(0.7).child(say("Wird eingeschaltet …")))
            .when(!waking, |row| {
                row.child(say("Einschalten")).cursor_pointer().hover(move |style| style.bg(hover)).on_click(cx.listener(move |start, _, _, cx| {
                    start.hub.update(cx, |hub, cx| hub.switch_on(&target, cx));
                }))
            })
    }

    pub(super) fn power(&self, item: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let c = colors(cx);
        let problem = self.hub.read(cx).cares.get(&item.target.address).and_then(|care| care.problem.clone());
        let usable = item.online && item.target.desktop && item.target.vibebird;
        if !usable && problem.is_none() {
            return None;
        }
        let head = row("power-more", "power", say("Ausschalten"), &c)
            .child(icon(if self.more { "above" } else { "down" }, 14., c.low))
            .on_click(cx.listener(|start, _, _, cx| {
                (start.more, start.sure) = (!start.more, None);
                cx.notify();
            }));
        let deeds = DEEDS.into_iter().map(|deed| {
            let (target, sure, hover) = (item.target.clone(), self.sure == Some(deed), c.hover);
            div()
                .id(SharedString::from(format!("{deed:?}")))
                .h(px(32.))
                .pl(px(43.))
                .pr(px(14.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(if sure { c.danger } else { c.mid })
                .hover(move |style| style.bg(hover))
                .child(label(deed, sure))
                .on_click(cx.listener(move |start, _, _, cx| {
                    if matches!(deed, Deed::Restart | Deed::Off) && !sure {
                        start.sure = Some(deed);
                        return cx.notify();
                    }
                    (start.more, start.sure) = (false, None);
                    start.hub.update(cx, |hub, cx| hub.act(&target, deed, cx));
                    cx.notify();
                }))
        });
        let deeds: Vec<_> = deeds.collect();
        Some(
            div()
                .mt(px(3.))
                .when(usable, |space| space.child(head))
                .when(usable && self.more, |space| space.children(deeds))
                .children(problem.map(|text| div().px(px(14.)).pt(px(6.)).text_size(px(12.5)).line_height(px(17.)).text_color(c.danger).child(text))),
        )
    }

    pub(super) fn running(&self, item: &Item, cx: &mut Context<Self>) -> Option<Div> {
        let c = colors(cx);
        let hub = self.hub.read(cx);
        let shells = hub.cares.get(&item.target.address).filter(|_| item.online)?.shells.clone();
        let rows: Vec<_> = shells.into_iter().filter(|running| !is_open(&running.id)).take(MOST).map(|running| self.shell(item, running, &c, cx)).collect();
        (!rows.is_empty()).then(|| div().mt(px(14.)).pt(px(8.)).border_t_1().border_color(c.line).children(rows))
    }

    fn shell(&self, item: &Item, running: Running, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (target, ending, id, gone, hover) = (item.target.clone(), item.target.clone(), running.id.clone(), running.id.clone(), c.hover);
        div()
            .id(SharedString::from(format!("shell-{id}")))
            .h(px(46.))
            .pl(px(14.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(icon("term", 17., if running.busy { c.ok } else { c.mid }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(17.))
                    .child(div().truncate().child(title(&running)))
                    .child(div().truncate().text_size(px(12.)).text_color(c.low).child(span(running.age))),
            )
            .child(small_icon(SharedString::from(format!("end-{id}")), "x", c).on_click(cx.listener(move |start, _, _, cx| {
                cx.stop_propagation();
                let gone = gone.clone();
                start.hub.update(cx, |hub, cx| hub.end_shell(&ending, gone, cx));
            })))
            .on_click(cx.listener(move |start, _, _, cx| {
                let id = id.clone();
                start.hub.update(cx, |hub, _| hub.resume = Some(id));
                cx.emit(Open(target.clone(), Kind::Terminal));
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consoles_get_a_plain_name() {
        let named = |title: &str| super::title(&Running { title: title.into(), ..Default::default() });
        assert_eq!(named(r"C:\Program Files\PowerShell\7\pwsh.exe"), "Konsole");
        assert_eq!(named("henny@home: ~/projekt"), "projekt");
        assert_eq!(named("cargo build"), "cargo build");
        assert_eq!(named(""), "Konsole");
    }
}
