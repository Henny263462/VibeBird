use crate::saved::Look;
use gpui::{App, Global, Rgba, Window, WindowAppearance, rgb, rgba};
use gpui_component::{Theme, ThemeMode};

pub const FONT: &str = "Inter Variable Text";
pub const MONO: &str = "JetBrains Mono";
pub const MAIN: u32 = 0xd9501c;

#[derive(Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub bg: Rgba,
    pub panel: Rgba,
    pub line: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub mid: Rgba,
    pub low: Rgba,
    pub ok: Rgba,
    pub track: Rgba,
    pub soft: Rgba,
    pub accent: Rgba,
    pub main: Rgba,
    pub main_hover: Rgba,
    pub danger: Rgba,
    pub term: Rgba,
    pub term_text: Rgba,
}

impl Global for Colors {}

impl Colors {
    fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x181a1d),
            panel: rgb(0x1f2124),
            line: rgb(0x2e3238),
            hover: rgb(0x2b2f33),
            text: rgb(0xf4f6f7),
            mid: rgb(0xa3adb5),
            low: rgb(0x7c8994),
            ok: rgb(0x31c48d),
            track: rgb(0x3f444b),
            soft: rgba(0xd9501c26),
            accent: rgb(0xff8a5c),
            main: rgb(MAIN),
            main_hover: rgb(0xe4622f),
            danger: rgb(0xff7b72),
            term: rgb(0x121416),
            term_text: rgb(0xd7dde1),
        }
    }

    fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xf3f3f3),
            panel: rgb(0xfcfcfc),
            line: rgb(0xe2e2e2),
            hover: rgb(0xe9e9e9),
            text: rgb(0x1a1a1a),
            mid: rgb(0x5c5c5c),
            low: rgb(0x6c6c6c),
            ok: rgb(0x057a55),
            track: rgb(0xc9c9c9),
            soft: rgba(0xd9501c1a),
            accent: rgb(0xc2410c),
            main: rgb(MAIN),
            main_hover: rgb(0xc24516),
            danger: rgb(0xc81e1e),
            term: rgb(0xfcfcfc),
            term_text: rgb(0x25292d),
        }
    }
}

pub fn colors(cx: &App) -> Colors {
    *cx.global::<Colors>()
}

pub fn apply(look: Look, window: &mut Window, cx: &mut App) {
    let dark = match look {
        Look::Dark => true,
        Look::Light => false,
        Look::System => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    let colors = if dark { Colors::dark() } else { Colors::light() };
    cx.set_global(colors);
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, Some(window), cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = FONT.into();
    theme.colors.foreground = colors.text.into();
    theme.colors.muted_foreground = colors.low.into();
    theme.colors.background = colors.panel.into();
    theme.colors.caret = colors.main.into();
    theme.colors.selection = colors.soft.into();
    theme.colors.ring = colors.main.into();
    window.refresh();
}
