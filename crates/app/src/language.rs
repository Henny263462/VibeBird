use gpui::{App, Context, Global, Window};
use gpui_component::input::InputState;
use vibebird_speech::{begin, current, say};

struct Spoken;

impl Global for Spoken {}

pub fn apply(wish: &str, cx: &mut App) {
    begin(wish);
    gpui_component::set_locale(current().code());
    cx.set_global(Spoken);
    if crate::renew::is_installed() {
        crate::system::name_entry(say("Mit VibeBird senden"));
    }
}

pub fn input(hint: &'static str, window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    cx.observe_global_in::<Spoken>(window, move |input, window, cx| input.set_placeholder(say(hint), window, cx)).detach();
    InputState::new(window, cx).placeholder(say(hint))
}
