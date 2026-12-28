use crate::theme::Colors;
use alacritty_terminal::term::color::Colors as Overrides;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use gpui::{Hsla, Rgba, rgb};

const DARK: [u32; 16] = [
    0x2b2f33, 0xff7b72, 0x31c48d, 0xe3b341, 0x76a9fa, 0xc58af9, 0x56d4dd, 0xd7dde1, 0x7c8994, 0xffa198, 0x5fe0ae, 0xf2cc60, 0xa4c8ff, 0xdab4ff, 0x8ae9f0,
    0xffffff,
];
const LIGHT: [u32; 16] = [
    0x25292d, 0xc81e1e, 0x057a55, 0x8a6100, 0x1a56db, 0x7e3af2, 0x0e7490, 0x6c6c6c, 0x5c5c5c, 0xe02424, 0x046c4e, 0x723b13, 0x1e429f, 0x6c2bd9, 0x155e75,
    0x25292d,
];

pub fn color(color: Color, overrides: &Overrides, c: &Colors) -> Hsla {
    let index = match color {
        Color::Spec(spec) => return solid(spec),
        Color::Indexed(index) => index as usize,
        Color::Named(named) => named as usize,
    };
    if let Some(own) = overrides[index] {
        return solid(own);
    }
    let palette = if c.dark { &DARK } else { &LIGHT };
    match index {
        0..16 => rgb(palette[index]).into(),
        16..232 => {
            let step = |value: usize| if value == 0 { 0 } else { 55 + 40 * value as u32 };
            let cube = index - 16;
            rgb(step(cube / 36) << 16 | step(cube / 6 % 6) << 8 | step(cube % 6)).into()
        }
        232..256 => rgb((8 + 10 * (index as u32 - 232)) * 0x010101).into(),
        _ => match color {
            Color::Named(NamedColor::Background) => c.term.into(),
            Color::Named(NamedColor::Cursor) => c.main.into(),
            Color::Named(NamedColor::DimForeground) => c.low.into(),
            Color::Named(named) if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&index) => {
                let base = rgb(palette[named as usize - NamedColor::DimBlack as usize]);
                Hsla::from(base).opacity(0.65)
            }
            _ => c.term_text.into(),
        },
    }
}

pub fn answer(index: usize, overrides: &Overrides, c: &Colors) -> Rgb {
    let found = match index {
        0..=255 => color(Color::Indexed(index as u8), overrides, c),
        257 => color(Color::Named(NamedColor::Background), overrides, c),
        258 => color(Color::Named(NamedColor::Cursor), overrides, c),
        _ => color(Color::Named(NamedColor::Foreground), overrides, c),
    };
    let found = Rgba::from(found);
    let part = |value: f32| (value * 255.).round() as u8;
    Rgb { r: part(found.r), g: part(found.g), b: part(found.b) }
}

fn solid(color: Rgb) -> Hsla {
    rgb((color.r as u32) << 16 | (color.g as u32) << 8 | color.b as u32).into()
}
