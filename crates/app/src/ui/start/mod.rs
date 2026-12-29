mod detail;
mod power;
mod rest;

pub use power::{Cover, Menu};

use vibebird_speech::{fill, say};
use super::devices::{Kind, Open};
use super::widgets::{icon, quiet_button};
use crate::device::{Item, now};
use crate::hub::{Hub, Phase, hub};
use crate::send::Things;
use crate::theme::{Colors, MONO, colors};
use gpui::{AnyElement, ClickEvent, Context, Div, Entity, EventEmitter, ExternalPaths, FontWeight, Rgba, Subscription, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputEvent, InputState};

pub struct Start {
    hub: Entity<Hub>,
    chosen: Option<String>,
    copied: bool,
    more: bool,
    sure: Option<vibebird_remote::Deed>,
    search: Entity<InputState>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Open> for Start {}

pub fn mark(item: &Item, c: &Colors) -> (&'static str, Rgba) {
    let words = format!("{} {}", item.met.system, item.target.name).to_lowercase();
    let has = |names: &[&str]| names.iter().any(|name| words.contains(name));
    let known = !item.met.system.is_empty();
    match () {
        () if known && has(&["windows"]) => ("win", rgb(0x4cb0f5)),
        () if known && has(&["ubuntu"]) => ("ubuntu", rgb(0xf0703f)),
        () if known && has(&["debian"]) => ("debian", rgb(0xe0446f)),
        () if known => ("linux", c.text),
        () if has(&["iphone", "ipad", "macbook", "imac"]) => ("apple", c.text),
        () if has(&["android", "pixel", "galaxy"]) => ("android", rgb(0x5fbf6c)),
        () => (item.target.icon(), c.mid),
    }
}

pub fn first(item: &Item) -> Option<Kind> {
    let usable = item.online && !item.target.is_phone();
    usable.then_some(if item.target.desktop { Kind::Screen } else { Kind::Terminal })
}

fn ago(last: u64) -> String {
    match now().saturating_sub(last) {
        _ if last == 0 => String::new(),
        0..3600 => say("Gerade eben").into(),
        3600..86400 => fill("Vor {} h", &[&(now().saturating_sub(last) / 3600)]),
        86400..172_800 => say("Gestern").into(),
        passed => fill("Vor {} Tagen", &[&(passed / 86400)]),
    }
}

impl Start {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let search = cx.new(|cx| crate::language::input("Nach Name oder IP suchen", window, cx));
        let watch = vec![
            cx.observe(&hub, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |start, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    start.chosen = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let found = start.current(cx);
                    if let Some((item, kind)) = found.and_then(|item| first(&item).map(|kind| (item, kind))) {
                        cx.emit(Open(item.target, kind));
                    }
                }
                _ => {}
            }),
        ];
        Self { hub, chosen: None, copied: false, more: false, sure: None, search, _watch: watch }
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Item> {
        let hub = self.hub.read(cx);
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        let fits = |item: &&Item| item.target.name.to_lowercase().contains(&wanted) || item.target.address.contains(&wanted);
        let mut items: Vec<Item> = hub.items.iter().filter(fits).cloned().collect();
        if hub.phase != Phase::Ready {
            items.iter_mut().for_each(|item| (item.online, item.linked) = (false, false));
        }
        let used = |item: &Item| hub.saved.recent.iter().position(|address| *address == item.target.address).unwrap_or(usize::MAX);
        items.sort_by_key(|item| (!item.online, used(item)));
        items
    }

    fn current(&self, cx: &Context<Self>) -> Option<Item> {
        let shown = self.shown(cx);
        let chosen = self.chosen.as_ref().and_then(|address| shown.iter().find(|item| item.target.address == *address));
        chosen.or(shown.first()).cloned()
    }

    fn row(&self, index: usize, item: &Item, chosen: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let hover = c.hover;
        let (symbol, color) = mark(item, &c);
        let (address, target, kind) = (item.target.address.clone(), item.target.clone(), first(item));
        let way = match (item.online, item.linked, item.relayed) {
            (false, ..) => ago(item.met.last),
            (_, false, _) => String::new(),
            (.., true) => say("Umweg").into(),
            _ => say("Direkt").into(),
        };
        div()
            .id(("start-device", index))
            .flex()
            .items_center()
            .gap(px(15.))
            .h(px(54.))
            .mx(px(7.))
            .px(px(14.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(chosen, |row| row.bg(c.hover))
            .when(!chosen, |row| row.hover(move |style| style.bg(hover.alpha(0.5))))
            .when(!item.online, |row| row.opacity(0.55))
            .when(item.takes_post(), |row| {
                let target = item.target.clone();
                row.drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(c.soft)).on_drop(cx.listener(move |start, paths: &ExternalPaths, _, cx| {
                    start.chosen = Some(target.address.clone());
                    start.hub.update(cx, |hub, cx| hub.send(&target, Things::Files(paths.paths().to_vec()), cx));
                    cx.notify();
                }))
            })
            .child(icon(symbol, 19., color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(px(18.))
                    .child(div().truncate().child(item.target.name.clone()))
                    .child(div().text_size(px(12.)).font_family(MONO).text_color(c.low).child(address.clone())),
            )
            .child(div().text_size(px(13.)).text_color(c.low).child(way))
            .when(item.linked, |row| row.child(div().min_w(px(54.)).text_right().text_size(px(13.)).text_color(c.ok).child(item.state())))
            .on_click(cx.listener(move |start, event: &ClickEvent, _, cx| {
                start.chosen = Some(address.clone());
                (start.copied, start.more, start.sure) = (false, false, None);
                if let (2, Some(kind)) = (event.click_count(), kind) {
                    cx.emit(Open(target.clone(), kind));
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn note(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let hub = self.hub.read(cx);
        let returns = hub.returns_in();
        let text = match (&hub.phase, returns) {
            (Phase::Ready, _) => return None,
            (Phase::Off, Some(left)) => {
                fill("Getrennt. Gerade hat jemand auf diesen PC zugegriffen, deshalb verbindet er sich in {} s wieder.", &[&left])
            }
            (Phase::Off, None) => hub.problem.clone().unwrap_or_else(|| say("Getrennt. Deine Geräte sind gerade nicht erreichbar.").into()),
            _ => say("Einen Moment …").into(),
        };
        let off = hub.phase == Phase::Off;
        let small = |id: &'static str, label: &'static str| quiet_button(id, label, c).h(px(32.)).px(px(12.)).text_size(px(13.));
        let stay = small("stay-off", say("Getrennt bleiben")).on_click(cx.listener(|start, _, _, cx| start.hub.update(cx, |hub, cx| hub.stay_off(cx))));
        let join = small("join", say("Verbinden")).on_click(cx.listener(|start, _, _, cx| start.hub.update(cx, |hub, cx| hub.power(true, cx))));
        let row = div().flex_none().flex().items_center().gap(px(10.)).px(px(20.)).py(px(10.)).bg(c.soft).text_size(px(13.));
        Some(
            row.child(div().flex_1().min_w_0().text_color(c.accent).child(text))
                .when(returns.is_some(), |row| row.child(stay))
                .when(off, |row| row.child(join)),
        )
    }

    fn list(&self, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let shown = self.shown(cx);
        let current = self.current(cx).map(|item| item.target.address);
        let online = shown.iter().filter(|item| item.online).count();
        let nothing = shown.is_empty().then(|| match self.hub.read(cx).items.is_empty() {
            true if self.hub.read(cx).phase != Phase::Ready => say("Sobald du verbunden bist, stehen hier deine Geräte."),
            true => say("In deinem NetBird ist noch kein anderes Gerät."),
            false => say("Kein Gerät gefunden."),
        });
        let head = |label: &'static str, count: usize| {
            div().flex().gap(px(8.)).px(px(21.)).pt(px(10.)).pb(px(5.)).text_size(px(12.5)).text_color(c.low).child(label).child(count.to_string())
        };
        let mut rows = Vec::new();
        for (index, item) in shown.iter().enumerate() {
            if index == 0 && online > 0 {
                rows.push(head(say("Online"), online).into_any_element());
            }
            if index == online {
                rows.push(head(say("Offline"), shown.len() - online).into_any_element());
            }
            rows.push(self.row(index, item, current.as_ref() == Some(&item.target.address), cx));
        }
        div()
            .flex_1()
            .min_w_0()
            .mt(px(6.))
            .mr(px(16.))
            .mb(px(16.))
            .flex()
            .flex_col()
            .bg(c.panel)
            .border_1()
            .border_color(c.line)
            .rounded(px(12.))
            .overflow_hidden()
            .child(
                div()
                    .h(px(48.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(19.))
                    .border_b_1()
                    .border_color(c.line)
                    .child(icon("search", 16., c.low))
                    .child(Input::new(&self.search).appearance(false).bordered(false).focus_bordered(false)),
            )
            .children(self.note(&c, cx))
            .child(
                div()
                    .id("start-devices")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(px(8.))
                    .children(nothing.map(|text| div().p(px(22.)).text_color(c.low).child(text)))
                    .children(rows),
            )
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().font_weight(FontWeight::NORMAL).child(self.detail(cx)).child(self.list(cx))
    }
}
