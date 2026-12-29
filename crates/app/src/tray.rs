use vibebird_speech::{current, say};
use crate::account::exit_label;
use crate::hub::{Hub, Phase, hub};
use gpui::{App, Entity};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

const EXIT: &str = "exit:";

pub enum Call {
    Show,
    Send,
    Collect,
    Settings,
    Power,
    Exit(Option<String>),
    Quit,
}

#[derive(Clone, PartialEq, Default)]
struct Shown {
    language: &'static str,
    ready: bool,
    exits: Vec<(String, bool)>,
}

impl Shown {
    fn now(hub: &Hub) -> Self {
        let ready = hub.phase == Phase::Ready;
        let exits = hub.exits.iter().filter(|_| ready).map(|exit| (exit.id.clone(), exit.selected)).collect();
        Self { language: current().code(), ready, exits }
    }

    fn menu(&self) -> tray_icon::menu::Result<Menu> {
        let menu = Menu::new();
        menu.append(&MenuItem::with_id("show", say("VibeBird öffnen"), true, None))?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&CheckMenuItem::with_id("power", say("Verbunden"), true, self.ready, None))?;
        if !self.exits.is_empty() {
            let ways = Submenu::new(say("Internet über"), true);
            let direct = self.exits.iter().all(|(_, on)| !on);
            ways.append(&CheckMenuItem::with_id(EXIT, say("Direkt"), true, direct, None))?;
            for (id, on) in &self.exits {
                ways.append(&CheckMenuItem::with_id(format!("{EXIT}{id}"), exit_label(id), true, *on, None))?;
            }
            menu.append(&ways)?;
        }
        menu.append(&MenuItem::with_id("send", say("Etwas senden"), self.ready, None))?;
        menu.append(&MenuItem::with_id("settings", say("Einstellungen"), true, None))?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&MenuItem::with_id("quit", say("Beenden"), true, None))?;
        Ok(menu)
    }
}

fn read(id: &str) -> Call {
    match id {
        "quit" => Call::Quit,
        "power" => Call::Power,
        "send" => Call::Send,
        "settings" => Call::Settings,
        other => match other.strip_prefix(EXIT) {
            Some(exit) => Call::Exit(Some(exit.to_string()).filter(|exit| !exit.is_empty())),
            None => Call::Show,
        },
    }
}

fn build(calls: UnboundedSender<Call>, shown: &Shown) -> Option<TrayIcon> {
    let chosen = calls.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = chosen.send(read(event.id.as_ref()));
    })));
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(event, TrayIconEvent::Click { button: MouseButton::Left, .. }) {
            let _ = calls.send(Call::Show);
        }
    }));
    TrayIconBuilder::new()
        .with_menu(Box::new(shown.menu().ok()?))
        .with_menu_on_left_click(false)
        .with_tooltip("VibeBird")
        .with_icon(Icon::from_resource(1, None).ok()?)
        .build()
        .ok()
}

pub fn install(calls: UnboundedSender<Call>, cx: &mut App) {
    let hub = hub(cx);
    let first = Shown::now(hub.read(cx));
    let Some(icon) = build(calls, &first) else { return };
    let last = Rc::new(RefCell::new(first));
    cx.observe(&hub, move |hub: Entity<Hub>, cx| {
        let now = Shown::now(hub.read(cx));
        if *last.borrow() != now {
            if let Ok(menu) = now.menu() {
                icon.set_menu(Some(Box::new(menu)));
            }
            *last.borrow_mut() = now;
        }
    })
    .detach();
}
