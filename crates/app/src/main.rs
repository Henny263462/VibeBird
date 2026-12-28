#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod connect;
mod device;
mod files;
mod hub;
mod reach;
mod saved;
mod secrets;
mod system;
mod terminal;
mod theme;
mod tray;
mod ui;

use gpui::{App, AppContext, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;
use hub::{Hub, hub};
use std::path::PathBuf;
use tray::Call;
use ui::window::Main;
use vibebird_link::NetBird;

fn library() -> PathBuf {
    match std::env::var_os("VIBEBIRD_NET") {
        Some(path) => path.into(),
        None => std::env::current_exe().unwrap_or_default().with_file_name("vibebird_net.dll"),
    }
}

fn show(cx: &mut App) {
    if let Some(window) = cx.windows().first() {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        return;
    }
    let bounds = Bounds::centered(None, size(px(1060.), px(680.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(820.), px(560.))),
        titlebar: Some(TitlebarOptions { title: Some("VibeBird".into()), appears_transparent: true, traffic_light_position: None }),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let look = hub(cx).read(cx).saved.look;
        theme::apply(look, window, cx);
        let main = cx.new(|cx| Main::new(window, cx));
        cx.new(|cx| Root::new(main, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}

fn main() {
    let (calls, called) = tokio::sync::mpsc::unbounded_channel();
    let bell = calls.clone();
    let ring = move || {
        let _ = bell.send(Call::Show);
    };
    if !system::only_once(ring) {
        return;
    }
    let hidden = std::env::args().any(|argument| argument == system::HIDDEN);
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    let handle = runtime.handle().clone();
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        assets::load_fonts(cx);
        cx.set_quit_mode(QuitMode::Explicit);
        Hub::install(NetBird::load(library()).map_err(|error| error.to_string()), handle, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() && !hub(cx).read(cx).saved.reachable {
                cx.quit();
            }
        })
        .detach();
        std::mem::forget(tray::install(calls));
        listen(called, cx);
        if !hidden || !hub(cx).read(cx).saved.signed_in {
            show(cx);
        }
    });
}

fn listen(mut called: tokio::sync::mpsc::UnboundedReceiver<Call>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Some(call) = called.recv().await {
            cx.update(|cx| match call {
                Call::Show => show(cx),
                Call::Quit => cx.quit(),
            });
        }
    })
    .detach();
}
