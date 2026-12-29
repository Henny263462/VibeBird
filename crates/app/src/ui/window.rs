use super::devices::{Devices, Kind, Open};
use super::login::Login;
use super::start::{Menu, Start};
use super::tabs::Tab;
use crate::device::Target;
use crate::hub::{Hub, Phase, hub};
use crate::renew::News;
use crate::theme::{self, FONT, colors};
use gpui::{Context, Entity, KeyDownEvent, Subscription, Window, div, prelude::*, px};

pub struct Main {
    login: Entity<Login>,
    devices: Entity<Devices>,
    start: Entity<Start>,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: Option<usize>,
    pub(super) signed_in: bool,
    pub(super) menu: Menu,
    rounds: u64,
    offered: News,
    _watch: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let login = cx.new(|cx| Login::new(window, cx));
        let devices = cx.new(|cx| Devices::new(window, cx));
        let start = cx.new(|cx| Start::new(window, cx));
        let hub = hub(cx);
        let watch = vec![
            cx.subscribe_in(&devices, window, |main, _, Open(target, kind): &Open, window, cx| main.open(target.clone(), *kind, window, cx)),
            cx.subscribe_in(&start, window, |main, _, Open(target, kind): &Open, window, cx| main.open(target.clone(), *kind, window, cx)),
            cx.observe_in(&hub, window, Self::follow),
            cx.observe_window_appearance(window, |_, window, cx| {
                let look = crate::hub::hub(cx).read(cx).saved.look;
                theme::apply(look, window, cx);
            }),
        ];
        let (signed_in, rounds) = (hub.read(cx).is_home(), hub.read(cx).rounds);
        let menu = Menu::default();
        Self { login, devices, start, tabs: Vec::new(), active: None, signed_in, menu, rounds, offered: News::default(), _watch: watch }
    }

    fn follow(&mut self, hub: Entity<Hub>, window: &mut Window, cx: &mut Context<Self>) {
        let now = hub.read(cx);
        let (signed_in, off, rounds) = (now.is_home(), now.phase == Phase::Off, now.rounds);
        if self.offered != now.news || self.signed_in != signed_in || !now.saved.legacy {
            self.offered = now.news.clone();
            cx.notify();
        }
        self.signed_in = signed_in;
        if !signed_in {
            self.tabs.clear();
            self.active = None;
        } else if off {
            self.tabs.iter().for_each(|tab| tab.part(cx));
        }
        if std::mem::replace(&mut self.rounds, rounds) != rounds {
            self.tabs.iter().for_each(|tab| tab.renew(window, cx));
        }
    }

    pub fn open(&mut self, target: Target, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.tabs.iter().position(|tab| tab.shows(&target, kind, cx));
        let index = open.unwrap_or_else(|| {
            self.tabs.push(Tab::new(target, kind, window, cx));
            self.tabs.len() - 1
        });
        self.show(Some(index), window, cx);
    }

    pub fn show(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.active != index
            && let Some(old) = self.active.and_then(|index| self.tabs.get(index))
        {
            old.leave(cx);
        }
        self.active = index;
        if let Some(tab) = index.and_then(|index| self.tabs.get(index)) {
            tab.focus(window, cx);
        }
        cx.notify();
    }

    pub fn close(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.remove(index).finish(cx);
        let next = match self.active {
            Some(active) if active > index => Some(active - 1),
            Some(active) if active == index => index.checked_sub(1),
            other => other,
        };
        self.show(next, window, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = event.keystroke.modifiers;
        if !held.control || !self.signed_in {
            return;
        }
        let places = self.tabs.len() + 1;
        let now = self.active.map_or(0, |index| index + 1);
        match event.keystroke.key.as_str() {
            "tab" => {
                let next = if held.shift { (now + places - 1) % places } else { (now + 1) % places };
                self.show(next.checked_sub(1), window, cx);
            }
            "w" if held.shift => {
                if let Some(index) = self.active {
                    self.close(index, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let full = window.is_fullscreen() && self.active.and_then(|index| self.tabs.get(index)).is_some_and(|tab| tab.fills(cx));
        let content = match self.active.and_then(|index| self.tabs.get(index)) {
            _ if !self.signed_in => self.login.clone().into_any_element(),
            Some(tab) => tab.view(),
            None if !hub(cx).read(cx).saved.legacy => self.start.clone().into_any_element(),
            None => self.devices.clone().into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .on_key_down(cx.listener(Self::key))
            .when(!full, |page| page.child(self.header(window, cx)))
            .child(div().flex_1().min_h_0().child(content))
            .children(self.menu(&c, cx))
    }
}
