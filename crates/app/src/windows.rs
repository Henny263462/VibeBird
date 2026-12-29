use vibebird_speech::say;
use crate::device::Target;
use crate::hub::hub;
use crate::screen::Screen;
use crate::send::{SendWindow, Things};
use crate::theme;
use crate::ui::settings::Settings;
use crate::ui::window::Main;
use gpui::{AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Global, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;

#[derive(Default)]
struct Open {
    main: Option<AnyWindowHandle>,
    settings: Option<AnyWindowHandle>,
    send: Option<(AnyWindowHandle, Entity<SendWindow>)>,
}

impl Global for Open {}

fn raise(handle: Option<AnyWindowHandle>, cx: &mut App) -> bool {
    handle.is_some_and(|window| window.update(cx, |_, window, _| window.activate_window()).is_ok())
}

pub fn open<V: Render>(
    title: &str,
    (wide, high): (f32, f32),
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
    done: impl FnOnce(AnyWindowHandle, &mut App) + 'static,
    cx: &mut App,
) {
    let bounds = Bounds::centered(None, size(px(wide), px(high)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(wide.min(720.)), px(high.min(500.)))),
        titlebar: Some(TitlebarOptions { title: Some(title.to_string().into()), appears_transparent: true, traffic_light_position: None }),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let look = hub(cx).read(cx).saved.look;
        theme::apply(look, window, cx);
        let view = cx.new(|cx| build(window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(handle) => cx.update(|cx| done(handle.into(), cx)),
        Err(error) => eprintln!("{error:#}"),
    })
    .detach();
}

pub fn main(cx: &mut App) {
    if !raise(cx.default_global::<Open>().main, cx) {
        open("VibeBird", (1060., 720.), Main::new, |handle, cx| cx.global_mut::<Open>().main = Some(handle), cx);
    }
}

pub fn screen(target: Target, monitor: u32, cx: &mut App) {
    let title = format!("VibeBird: {}", target.name);
    open(&title, (1280., 780.), move |window, cx| Screen::new(target, monitor, true, window, cx), |_, _| {}, cx);
}

pub fn settings(cx: &mut App) {
    if !raise(cx.default_global::<Open>().settings, cx) {
        open(say("VibeBird Einstellungen"), (900., 680.), Settings::new, |handle, cx| cx.global_mut::<Open>().settings = Some(handle), cx);
    }
}

pub fn send(target: Option<Target>, things: Option<Things>, cx: &mut App) {
    if let Some((handle, view)) = cx.default_global::<Open>().send.clone()
        && raise(Some(handle), cx)
    {
        view.update(cx, |window, cx| window.renew(target, things, cx));
        return;
    }
    let build = move |window: &mut Window, cx: &mut Context<SendWindow>| {
        let view = cx.entity();
        let handle = window.window_handle();
        cx.defer(move |cx| cx.default_global::<Open>().send = Some((handle, view)));
        SendWindow::new(target, things, window, cx)
    };
    open(say("VibeBird: Senden"), (430., 520.), build, |_, _| {}, cx);
}
