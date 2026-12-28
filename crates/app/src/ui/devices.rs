use super::settings::Settings;
use super::widgets::{dot, icon};
use crate::device::{Item, Target};
use crate::hub::{Hub, hub};
use crate::theme::{Colors, MONO, colors};
use gpui::{AnyElement, ClickEvent, Context, Entity, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Terminal,
    Files,
}

pub struct Open(pub Target, pub Kind);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    All,
    Recent,
    Settings,
}

pub struct Devices {
    pub(super) hub: Entity<Hub>,
    pub(super) chosen: Option<String>,
    search: Entity<InputState>,
    settings: Entity<Settings>,
    page: Page,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Open> for Devices {}

impl Devices {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Nach Name oder IP suchen"));
        let settings = cx.new(|cx| Settings::new(cx));
        let watch = vec![
            cx.observe(&hub, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self { hub, chosen: None, search, settings, page: Page::All, _watch: watch }
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Item> {
        let hub = self.hub.read(cx);
        let wanted = self.search.read(cx).value().trim().to_lowercase();
        let fits = |item: &&Item| item.target.name.to_lowercase().contains(&wanted) || item.target.address.contains(&wanted);
        match self.page {
            Page::Recent => {
                let find = |address: &String| hub.items.iter().find(|item| item.target.address == *address);
                hub.saved.recent.iter().filter_map(find).filter(fits).cloned().collect()
            }
            _ => hub.items.iter().filter(fits).cloned().collect(),
        }
    }

    pub(super) fn current(&self, cx: &Context<Self>) -> Option<Item> {
        let items = &self.hub.read(cx).items;
        let chosen = self.chosen.as_ref().and_then(|address| items.iter().find(|item| item.target.address == *address));
        chosen.or_else(|| items.iter().find(|item| item.online)).or(items.first()).cloned()
    }

    fn tab(&self, page: Page, name: &'static str, label: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let on = self.page == page;
        let color = if on { c.accent } else { c.mid };
        div()
            .id(label)
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .border_b_2()
            .border_color(if on { c.main } else { gpui::transparent_black().into() })
            .cursor_pointer()
            .child(icon(name, 18., color))
            .child(label)
            .on_click(cx.listener(move |devices, _, _, cx| {
                devices.page = page;
                cx.notify();
            }))
            .into_any_element()
    }

    fn row(&self, index: usize, item: Item, chosen: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let (target, address) = (item.target.clone(), item.target.address.clone());
        let usable = item.online && !target.is_phone();
        div()
            .id(("device", index))
            .group("device")
            .flex()
            .items_center()
            .gap(px(14.))
            .mx(px(8.))
            .px(px(16.))
            .h(px(60.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(chosen, |row| row.bg(c.hover))
            .child(dot(item.online, &c))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).truncate().child(target.name.clone()))
                    .child(div().text_size(px(12.5)).font_family(MONO).text_color(c.mid).child(address.clone())),
            )
            .when(usable, |row| {
                row.child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .when(!chosen, |tools| tools.invisible().group_hover("device", |style| style.visible()))
                        .child(self.tool(index, "term", &target, Kind::Terminal, &c, cx))
                        .child(self.tool(index, "folder", &target, Kind::Files, &c, cx)),
                )
            })
            .child(div().text_size(px(13.)).text_color(if item.online { c.ok } else { c.low }).child(item.state()))
            .on_click(cx.listener(move |devices, event: &ClickEvent, _, cx| {
                devices.chosen = Some(address.clone());
                if event.click_count() == 2 && usable {
                    cx.emit(Open(target.clone(), Kind::Terminal));
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn tool(&self, index: usize, name: &'static str, target: &Target, kind: Kind, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (target, line) = (target.clone(), c.line);
        div()
            .id((SharedString::from(name), index))
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(c.panel)
            .hover(move |style| style.bg(line))
            .child(icon(name, 17., c.mid))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(Open(target.clone(), kind));
            }))
            .into_any_element()
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let current = self.current(cx).map(|item| item.target.address);
        let shown = self.shown(cx);
        let empty = match (shown.is_empty(), self.page, self.hub.read(cx).items.is_empty()) {
            (false, ..) => None,
            (_, _, true) => Some("In deinem NetBird ist noch kein anderes Gerät."),
            (_, Page::Recent, _) => Some("Hier stehen die Geräte, die du zuletzt geöffnet hast."),
            _ => Some("Kein Gerät gefunden."),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(54.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(20.))
                    .gap(px(4.))
                    .border_b_1()
                    .border_color(c.line)
                    .child(icon("search", 17., c.low))
                    .child(Input::new(&self.search).appearance(false).bordered(false).focus_bordered(false)),
            )
            .child(
                div()
                    .id("devices")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py(px(8.))
                    .children(empty.map(|text| div().p(px(24.)).text_color(c.low).child(text)))
                    .children(shown.into_iter().enumerate().map(|(index, item)| {
                        let chosen = current.as_ref() == Some(&item.target.address);
                        self.row(index, item, chosen, cx)
                    })),
            )
            .into_any_element()
    }
}

impl Render for Devices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let on = self.page == Page::Settings;
        let gear = div()
            .id("settings")
            .w(px(58.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .border_l_1()
            .border_color(c.line)
            .cursor_pointer()
            .child(icon("gear", 18., if on { c.accent } else { c.mid }))
            .on_click(cx.listener(|devices, _, _, cx| {
                devices.page = if devices.page == Page::Settings { Page::All } else { Page::Settings };
                cx.notify();
            }));
        let content = if on { self.settings.clone().into_any_element() } else { self.list(cx) };
        div().size_full().flex().child(self.preview(cx)).child(
            div()
                .flex_1()
                .min_w_0()
                .mt(px(8.))
                .mr(px(20.))
                .mb(px(20.))
                .flex()
                .flex_col()
                .bg(c.panel)
                .border_1()
                .border_color(c.line)
                .rounded(px(14.))
                .overflow_hidden()
                .child(
                    div()
                        .h(px(54.))
                        .flex_none()
                        .flex()
                        .border_b_1()
                        .border_color(c.line)
                        .child(self.tab(Page::All, "mon", "Geräte", cx))
                        .child(self.tab(Page::Recent, "clock", "Zuletzt", cx))
                        .child(gear),
                )
                .child(content),
        )
    }
}
