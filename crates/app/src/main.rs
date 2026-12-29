#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod assets;
mod care;
mod connect;
#[cfg(feature = "demo")]
mod demo;
mod device;
mod files;
mod hub;
mod language;
mod notice;
mod power;
mod reach;
mod renew;
mod saved;
mod scout;
mod screen;
mod secrets;
mod send;
mod system;
mod terminal;
mod theme;
mod tray;
mod ui;
mod windows;

use gpui::{App, QuitMode};
use hub::{Hub, Phase, hub};
use send::{Things, slip};
use tray::Call;
use vibebird_link::{Change, NetBird};

fn leave(cx: &mut App) {
    let hub = hub(cx);
    if !hub.read(cx).saved.drop_on_quit || hub.read(cx).phase != Phase::Ready {
        cx.quit();
        return;
    }
    let leaving = hub.read(cx).ask(|net| async move { net.down().await });
    cx.spawn(async move |cx| {
        let _ = leaving.await;
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn change(text: &str) -> bool {
    let Some(change) = Change::from_text(text) else { return false };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return false };
    runtime.block_on(async { NetBird::new().change(change).await }).is_ok()
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [first, text] = words.as_slice()
        && first == system::CHANGE
    {
        std::process::exit(if change(text) { 0 } else { 1 });
    }
    let (calls, called) = tokio::sync::mpsc::unbounded_channel();
    let bell = calls.clone();
    let sending = words.first().is_some_and(|word| word == slip::SEND);
    if sending {
        slip::leave(&words[1..]);
    }
    if system::is_running() {
        system::ring(if sending { slip::SEND } else { "" });
        return;
    }
    let post = calls.clone();
    system::listen("", move || drop(bell.send(Call::Show)));
    system::listen(slip::SEND, move || drop(post.send(Call::Collect)));
    let hidden = words.iter().any(|word| word == system::HIDDEN);
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    let handle = runtime.handle().clone();
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        cx.set_app_identity(notice::IDENTITY, "VibeBird");
        gpui_component::init(cx);
        assets::load_fonts(cx);
        send::install(cx);
        cx.set_quit_mode(QuitMode::Explicit);
        Hub::install(handle, cx);
        cx.on_window_closed(|cx, _| {
            let needed = hub(cx).read(cx).saved.reachable || hub(cx).read(cx).post.is_busy();
            if cx.windows().is_empty() && !needed {
                leave(cx);
            }
        })
        .detach();
        tray::install(calls, cx);
        listen(called, cx);
        if sending {
            collect(cx);
        } else if !hidden {
            windows::main(cx);
        }
    });
}

fn collect(cx: &mut App) {
    let paths = slip::collect();
    if !paths.is_empty() {
        windows::send(None, Some(Things::Files(paths)), cx);
    }
}

fn listen(mut called: tokio::sync::mpsc::UnboundedReceiver<Call>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Some(call) = called.recv().await {
            cx.update(|cx| match call {
                Call::Show => windows::main(cx),
                Call::Send => windows::send(None, None, cx),
                Call::Collect => collect(cx),
                Call::Settings => windows::settings(cx),
                Call::Exit(id) => hub(cx).update(cx, |hub, cx| hub.choose_exit(id, cx)),
                Call::Power => hub(cx).update(cx, |hub, cx| {
                    let on = hub.phase != Phase::Ready;
                    hub.power(on, cx);
                }),
                Call::Quit => leave(cx),
            });
        }
    })
    .detach();
}
