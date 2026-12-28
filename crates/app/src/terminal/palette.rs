use crate::saved::Pen;
use crate::theme::Colors;
use alacritty_terminal::term::color::Colors as Overrides;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use gpui::{Hsla, Rgba, rgb};

pub struct Theme {
    pub name: &'static str,
    pub back: u32,
    pub front: u32,
    pub cursor: u32,
    pub mark: u32,
    pub colors: [u32; 16],
}

const DARK: Theme = Theme {
    name: "VibeBird",
    back: 0x121416,
    front: 0xd7dde1,
    cursor: 0xd9501c,
    mark: 0x6b3320,
    colors: [
        0x2b2f33, 0xff7b72, 0x31c48d, 0xe3b341, 0x76a9fa, 0xc58af9, 0x56d4dd, 0xd7dde1, 0x7c8994, 0xffa198, 0x5fe0ae, 0xf2cc60, 0xa4c8ff, 0xdab4ff,
        0x8ae9f0, 0xffffff,
    ],
};
const LIGHT: Theme = Theme {
    name: "VibeBird",
    back: 0xfcfcfc,
    front: 0x25292d,
    cursor: 0xd9501c,
    mark: 0xf7c9b5,
    colors: [
        0x25292d, 0xc81e1e, 0x057a55, 0x8a6100, 0x1a56db, 0x7e3af2, 0x0e7490, 0x6c6c6c, 0x5c5c5c, 0xe02424, 0x046c4e, 0x723b13, 0x1e429f, 0x6c2bd9,
        0x155e75, 0x25292d,
    ],
};
const MORE: [Theme; 7] = [
    Theme {
        name: "Tokyo Night",
        back: 0x1a1b26,
        front: 0xc0caf5,
        cursor: 0xc0caf5,
        mark: 0x33467c,
        colors: [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6, 0x565f89, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7,
            0xbb9af7, 0x7dcfff, 0xc0caf5,
        ],
    },
    Theme {
        name: "Catppuccin",
        back: 0x1e1e2e,
        front: 0xcdd6f4,
        cursor: 0xf5e0dc,
        mark: 0x4a4b63,
        colors: [
            0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de, 0x7f849c, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa,
            0xf5c2e7, 0x94e2d5, 0xa6adc8,
        ],
    },
    Theme {
        name: "Dracula",
        back: 0x282a36,
        front: 0xf8f8f2,
        cursor: 0xf8f8f2,
        mark: 0x4d5169,
        colors: [
            0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2, 0x7282b4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff,
            0xff92df, 0xa4ffff, 0xffffff,
        ],
    },
    Theme {
        name: "Gruvbox",
        back: 0x282828,
        front: 0xebdbb2,
        cursor: 0xebdbb2,
        mark: 0x5a524c,
        colors: [
            0x3c3836, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xd5c4a1, 0xa89984, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598,
            0xd3869b, 0x8ec07c, 0xfbf1c7,
        ],
    },
    Theme {
        name: "Nord",
        back: 0x2e3440,
        front: 0xd8dee9,
        cursor: 0xd8dee9,
        mark: 0x4f5b70,
        colors: [
            0x3b4252, 0xd5737d, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0, 0x7b88a1, 0xd5737d, 0xa3be8c, 0xebcb8b, 0x81a1c1,
            0xb48ead, 0x8fbcbb, 0xeceff4,
        ],
    },
    Theme {
        name: "Matrix",
        back: 0x050a06,
        front: 0x7cf29a,
        cursor: 0x3dff6e,
        mark: 0x14532d,
        colors: [
            0x12301b, 0xff6b6b, 0x3dff6e, 0xd4f06a, 0x4fd1c5, 0xa3e635, 0x5eead4, 0xb7f7c6, 0x4b8a5d, 0xff8f8f, 0x86ffa5, 0xe6ff8f, 0x81e6d9,
            0xc4f56b, 0x99f6e4, 0xe8ffee,
        ],
    },
    Theme {
        name: "Solarized Hell",
        back: 0xfdf6e3,
        front: 0x4c6068,
        cursor: 0xcb4b16,
        mark: 0xe2dbc3,
        colors: [
            0x073642, 0xdc322f, 0x687500, 0x946f00, 0x1f76b5, 0xc02f79, 0x1f7d76, 0x657b83, 0x657b83, 0xcb4b16, 0x586e75, 0x657b83, 0x5f737a,
            0x6c71c4, 0x4c6068, 0x002b36,
        ],
    },
];

impl Theme {
    pub fn dims(&self, part: f32) -> Hsla {
        Hsla::from(rgb(self.front)).opacity(part)
    }
}

pub fn all(c: &Colors) -> impl Iterator<Item = &'static Theme> + use<> {
    std::iter::once(if c.dark { &DARK } else { &LIGHT }).chain(&MORE)
}

pub fn theme(pen: &Pen, c: &Colors) -> &'static Theme {
    all(c).nth(pen.palette).unwrap_or(&DARK)
}

pub fn color(color: Color, overrides: &Overrides, theme: &Theme) -> Hsla {
    let index = match color {
        Color::Spec(spec) => return solid(spec),
        Color::Indexed(index) => index as usize,
        Color::Named(named) => named as usize,
    };
    if let Some(own) = overrides[index] {
        return solid(own);
    }
    match index {
        0..16 => rgb(theme.colors[index]).into(),
        16..232 => {
            let step = |value: usize| if value == 0 { 0 } else { 55 + 40 * value as u32 };
            let cube = index - 16;
            rgb(step(cube / 36) << 16 | step(cube / 6 % 6) << 8 | step(cube % 6)).into()
        }
        232..256 => rgb((8 + 10 * (index as u32 - 232)) * 0x010101).into(),
        _ => match color {
            Color::Named(NamedColor::Background) => rgb(theme.back).into(),
            Color::Named(NamedColor::Cursor) => rgb(theme.cursor).into(),
            Color::Named(NamedColor::DimForeground) => theme.dims(0.65),
            Color::Named(named) if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&index) => {
                Hsla::from(rgb(theme.colors[named as usize - NamedColor::DimBlack as usize])).opacity(0.65)
            }
            _ => rgb(theme.front).into(),
        },
    }
}

pub fn answer(index: usize, overrides: &Overrides, theme: &Theme) -> Rgb {
    let found = match index {
        0..=255 => color(Color::Indexed(index as u8), overrides, theme),
        257 => color(Color::Named(NamedColor::Background), overrides, theme),
        258 => color(Color::Named(NamedColor::Cursor), overrides, theme),
        _ => color(Color::Named(NamedColor::Foreground), overrides, theme),
    };
    let found = Rgba::from(found);
    let part = |value: f32| (value * 255.).round() as u8;
    Rgb { r: part(found.r), g: part(found.g), b: part(found.b) }
}

fn solid(color: Rgb) -> Hsla {
    rgb((color.r as u32) << 16 | (color.g as u32) << 8 | color.b as u32).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(color: u32) -> f32 {
        let part = |shift: u32| {
            let value = (color >> shift & 0xff) as f32 / 255.;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    }

    fn contrast(one: u32, two: u32) -> f32 {
        let (one, two) = (light(one), light(two));
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }

    #[test]
    fn every_theme_is_readable() {
        for theme in [&DARK, &LIGHT].into_iter().chain(&MORE) {
            assert!(contrast(theme.front, theme.back) > 4.5, "{}", theme.name);
            assert!(contrast(theme.front, theme.mark) > 3., "{} mark", theme.name);
            let weak: Vec<_> = (1..15).filter(|index| contrast(theme.colors[*index], theme.back) < 2.6).collect();
            assert!(weak.is_empty(), "{} {weak:?}", theme.name);
        }
    }
}
