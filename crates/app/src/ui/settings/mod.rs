mod access;
mod general;
mod help;
mod internet;
mod language;
mod network;
mod parts;
mod profiles;
mod safety;
mod work;

use vibebird_speech::say;
use super::widgets::{icon, main_button, problem};
use crate::hub::{Hub, hub};
use crate::language::input;
use crate::system;
use crate::theme::{Colors, FONT, colors};
use gpui::{AnyElement, Context, Div, Entity, FontWeight, Subscription, Window, WindowControlArea, div, prelude::*, px};
use gpui_component::input::InputState;
use vibebird_link::{Config, Network, Profile, Reported};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    General,
    Internet,
    Network,
    Safety,
    Access,
    Profiles,
    Help,
}

fn pages() -> [(Page, &'static str, &'static str); 7] {
    [
        (Page::General, "cog", say("Allgemein")),
        (Page::Internet, "globe", "Internet"),
        (Page::Network, "wire", say("Verbindung")),
        (Page::Safety, "shield", say("Sicherheit")),
        (Page::Access, "key", say("SSH und VNC")),
        (Page::Profiles, "user", say("Profile")),
        (Page::Help, "help", say("Hilfe und Info")),
    ]
}

pub(super) struct Fields {
    port: Entity<InputState>,
    mtu: Entity<InputState>,
    interface: Entity<InputState>,
    shared: Entity<InputState>,
    server: Entity<InputState>,
    seconds: Entity<InputState>,
    profile: Entity<InputState>,
}

pub struct Settings {
    hub: Entity<Hub>,
    page: Page,
    autostart: bool,
    leaving: bool,
    choosing: bool,
    config: Option<Config>,
    networks: Vec<Network>,
    profiles: Vec<Profile>,
    removing: Option<String>,
    fields: Fields,
    pending: bool,
    busy: bool,
    trouble: Option<String>,
    level: usize,
    report: Option<Reported>,
    _watch: Subscription,
}

impl Settings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let watch = cx.observe(&hub, |_, _, cx| cx.notify());
        let mut field = |hint: &'static str| cx.new(|cx| input(hint, window, cx));
        let fields = Fields {
            port: field("51820"),
            mtu: field("1280"),
            interface: field("wt0"),
            shared: field("Keiner"),
            server: field("https://…"),
            seconds: field("0"),
            profile: field("Name, z. B. Schule"),
        };
        let mut settings = Self {
            hub,
            page: Page::General,
            autostart: system::starts_with_windows(),
            leaving: false,
            choosing: false,
            config: None,
            networks: Vec::new(),
            profiles: Vec::new(),
            removing: None,
            fields,
            pending: false,
            busy: false,
            trouble: None,
            level: 1,
            report: None,
            _watch: watch,
        };
        settings.load(true, window, cx);
        settings
    }

    fn side(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let entries = pages().map(|(page, symbol, label)| {
            let on = self.page == page;
            let hover = c.hover;
            div()
                .id(label)
                .h(px(38.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(11.))
                .rounded(px(8.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on { c.text } else { c.mid })
                .when(on, |entry| entry.bg(c.hover))
                .hover(move |style| style.bg(hover))
                .cursor_pointer()
                .child(icon(symbol, 17., if on { c.accent } else { c.mid }))
                .child(label)
                .on_click(cx.listener(move |settings, _, window, cx| {
                    settings.page = page;
                    settings.trouble = None;
                    settings.load(false, window, cx);
                    cx.notify();
                }))
        });
        div().w(px(208.)).flex_none().px(px(12.)).flex().flex_col().gap(px(3.)).children(entries)
    }

    fn page(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        match (self.page, &self.config) {
            (Page::General, _) => self.general(c, cx),
            (Page::Internet, _) => self.internet(c, cx),
            (Page::Profiles, _) => self.profiles(c, cx),
            (Page::Help, _) => self.help(c, cx),
            (Page::Network, Some(config)) => self.network(config, c, cx),
            (Page::Safety, Some(config)) => self.safety(config, c, cx),
            (Page::Access, Some(config)) => self.access(config, c, cx),
            _ => div().py(px(24.)).text_color(c.mid).child(say("NetBird antwortet gerade nicht.")).into_any_element(),
        }
    }

    fn bar(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(28.))
            .py(px(12.))
            .border_t_1()
            .border_color(c.line)
            .child(
                div().flex_1().text_size(px(13.)).text_color(c.mid).child(say("Gilt, sobald NetBird sich neu verbindet. Das dauert ein paar Sekunden.")),
            )
            .child(
                main_button("again", if self.busy { say("Verbinde …") } else { say("Jetzt neu verbinden") }, c)
                    .h(px(36.))
                    .on_click(cx.listener(|settings, _, window, cx| settings.reconnect(window, cx))),
            )
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let label = pages().into_iter().find(|(page, ..)| *page == self.page).map_or("", |(.., label)| label);
        let content = self.page(&c, cx);
        let top = div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1().h_full().pl(px(24.)).flex().items_center().window_control_area(WindowControlArea::Drag).child(say("Einstellungen")))
            .child(super::tabs::control("min", WindowControlArea::Min, &c))
            .child(super::tabs::control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, &c))
            .child(super::tabs::control("x", WindowControlArea::Close, &c));
        let card = div()
            .flex_1()
            .min_w_0()
            .mr(px(14.))
            .mb(px(14.))
            .flex()
            .flex_col()
            .bg(c.panel)
            .border_1()
            .border_color(c.line)
            .rounded(px(14.))
            .overflow_hidden()
            .child(
                div()
                    .id(label)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(28.))
                    .py(px(20.))
                    .child(div().text_size(px(21.)).line_height(px(28.)).font_weight(FontWeight::SEMIBOLD).child(label))
                    .children(self.trouble.clone().map(|text| problem(text, &c).mt(px(8.))))
                    .child(content),
            )
            .when(self.pending, |card| card.child(self.bar(&c, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .child(top)
            .child(div().flex_1().min_h_0().flex().child(self.side(&c, cx)).child(card))
    }
}
