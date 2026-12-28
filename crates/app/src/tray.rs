use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum Call {
    Show,
    Quit,
}

pub fn install(calls: UnboundedSender<Call>) -> Option<TrayIcon> {
    let (open, quit) = (MenuItem::new("VibeBird öffnen", true, None), MenuItem::new("Beenden", true, None));
    let menu = Menu::with_items(&[&open, &quit]).ok()?;
    let (quit, chosen) = (quit.id().clone(), calls.clone());
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = chosen.send(if event.id == quit { Call::Quit } else { Call::Show });
    })));
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(event, TrayIconEvent::Click { button: MouseButton::Left, .. }) {
            let _ = calls.send(Call::Show);
        }
    }));
    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("VibeBird")
        .with_icon(Icon::from_resource(1, None).ok()?)
        .build()
        .ok()
}
