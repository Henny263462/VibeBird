use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, fill, point, px, size};

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const UP: u8 = 4;
const DOWN: u8 = 8;

fn arms(letter: char) -> Option<u8> {
    Some(match letter {
        '─' | '━' | '═' => LEFT | RIGHT,
        '│' | '┃' | '║' => UP | DOWN,
        '┌' | '┏' | '╔' | '╒' | '╓' | '╭' => RIGHT | DOWN,
        '┐' | '┓' | '╗' | '╕' | '╖' | '╮' => LEFT | DOWN,
        '└' | '┗' | '╚' | '╘' | '╙' | '╰' => RIGHT | UP,
        '┘' | '┛' | '╝' | '╛' | '╜' | '╯' => LEFT | UP,
        '├' | '┝' | '┠' | '┣' | '╠' | '╞' | '╟' => UP | DOWN | RIGHT,
        '┤' | '┥' | '┨' | '┫' | '╣' | '╡' | '╢' => UP | DOWN | LEFT,
        '┬' | '┯' | '┰' | '┳' | '╦' | '╤' | '╥' => LEFT | RIGHT | DOWN,
        '┴' | '┷' | '┸' | '┻' | '╩' | '╧' | '╨' => LEFT | RIGHT | UP,
        '┼' | '┿' | '╂' | '╋' | '╬' | '╪' | '╫' => LEFT | RIGHT | UP | DOWN,
        '╴' | '╸' => LEFT,
        '╵' | '╹' => UP,
        '╶' | '╺' => RIGHT,
        '╷' | '╻' => DOWN,
        _ => return None,
    })
}

fn block(letter: char) -> Option<(f32, f32, f32, f32)> {
    let code = letter as u32;
    Some(match code {
        0x2580 => (0., 0., 1., 0.5),
        0x2581..=0x2588 => {
            let part = (code - 0x2580) as f32 / 8.;
            (0., 1. - part, 1., 1.)
        }
        0x2589..=0x258f => (0., 0., (0x2590 - code) as f32 / 8., 1.),
        0x2590 => (0.5, 0., 1., 1.),
        0x2594 => (0., 0., 1., 0.125),
        0x2595 => (0.875, 0., 1., 1.),
        _ => return None,
    })
}

fn quarters(letter: char) -> Option<u8> {
    Some(match letter {
        '▖' => 4,
        '▗' => 8,
        '▘' => 1,
        '▙' => 13,
        '▚' => 9,
        '▛' => 7,
        '▜' => 11,
        '▝' => 2,
        '▞' => 6,
        '▟' => 14,
        _ => return None,
    })
}

fn shade(letter: char) -> Option<f32> {
    match letter {
        '░' => Some(0.25),
        '▒' => Some(0.5),
        '▓' => Some(0.75),
        _ => None,
    }
}

fn flag(letter: char) -> Option<&'static [(f32, f32)]> {
    Some(match letter {
        '\u{e0b0}' => &[(0., 0.), (1., 0.5), (0., 1.)],
        '\u{e0b2}' => &[(1., 0.), (0., 0.5), (1., 1.)],
        '\u{e0b8}' => &[(0., 0.), (1., 1.), (0., 1.)],
        '\u{e0ba}' => &[(1., 0.), (1., 1.), (0., 1.)],
        '\u{e0bc}' => &[(0., 0.), (1., 0.), (0., 1.)],
        '\u{e0be}' => &[(0., 0.), (1., 0.), (1., 1.)],
        _ => return None,
    })
}

fn stroke(letter: char) -> Option<&'static [(f32, f32)]> {
    Some(match letter {
        '\u{e0b1}' => &[(0., 0.), (1., 0.5), (0., 1.)],
        '\u{e0b3}' => &[(1., 0.), (0., 0.5), (1., 1.)],
        '╱' => &[(1., 0.), (0., 1.)],
        '╲' => &[(0., 0.), (1., 1.)],
        _ => return None,
    })
}

pub fn is_drawn(letter: char) -> bool {
    letter >= '\u{2500}'
        && (arms(letter).is_some()
            || block(letter).is_some()
            || quarters(letter).is_some()
            || shade(letter).is_some()
            || flag(letter).is_some()
            || stroke(letter).is_some())
}

fn slant(letter: char, cell: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let place = |(x, y): &(f32, f32)| point(cell.origin.x + cell.size.width * *x, cell.origin.y + cell.size.height * *y);
    let (corners, mut path) = match (flag(letter), stroke(letter)) {
        (Some(corners), _) => (corners, PathBuilder::fill()),
        (_, Some(corners)) => (corners, PathBuilder::stroke(px(1.))),
        _ => return,
    };
    path.move_to(place(&corners[0]));
    corners[1..].iter().for_each(|corner| path.line_to(place(corner)));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn round(letter: char, cell: Bounds<Pixels>, color: Hsla, window: &mut Window) -> bool {
    let (right, down) = match letter {
        '╭' => (true, true),
        '╮' => (false, true),
        '╰' => (true, false),
        '╯' => (false, false),
        _ => return false,
    };
    let (x, y) = ((cell.origin.x + cell.size.width / 2.).round() + px(0.5), (cell.origin.y + cell.size.height / 2.).round() + px(0.5));
    let bend = cell.size.width / 2.;
    let (side, end) = if right { (x + bend, cell.right()) } else { (x - bend, cell.left()) };
    let (turn, foot) = if down { (y + bend, cell.bottom()) } else { (y - bend, cell.top()) };
    let mut path = PathBuilder::stroke(px(1.));
    path.move_to(point(end, y));
    path.line_to(point(side, y));
    path.curve_to(point(x, turn), point(x, y));
    path.line_to(point(x, foot));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
    true
}

pub fn paint(letter: char, cell: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    if flag(letter).is_some() || stroke(letter).is_some() {
        return slant(letter, cell, color, window);
    }
    if round(letter, cell, color, window) {
        return;
    }
    let (left, top, width, height) = (cell.origin.x, cell.origin.y, cell.size.width, cell.size.height);
    let mut draw = |x0: Pixels, y0: Pixels, x1: Pixels, y1: Pixels| {
        let (x0, y0, x1, y1) = (x0.round(), y0.round(), x1.round(), y1.round());
        window.paint_quad(fill(Bounds::new(point(x0, y0), size(x1 - x0, y1 - y0)), color));
    };
    if let Some((x0, y0, x1, y1)) = block(letter) {
        draw(left + width * x0, top + height * y0, left + width * x1, top + height * y1);
        return;
    }
    if let Some(part) = shade(letter) {
        window.paint_quad(fill(cell, color.opacity(part)));
        return;
    }
    if let Some(quarters) = quarters(letter) {
        for index in (0..4).filter(|index| quarters >> index & 1 == 1) {
            let (x, y) = ((index % 2) as f32 / 2., (index / 2) as f32 / 2.);
            draw(left + width * x, top + height * y, left + width * (x + 0.5), top + height * (y + 0.5));
        }
        return;
    }
    let Some(arms) = arms(letter) else { return };
    let heavy = matches!(letter, '━' | '┃' | '┏' | '┓' | '┗' | '┛' | '┣' | '┫' | '┳' | '┻' | '╋');
    let thick = if heavy { px(2.) } else { px(1.) };
    let (x, y) = ((left + width / 2.).round(), (top + height / 2.).round());
    if arms & (LEFT | RIGHT) != 0 {
        let from = if arms & LEFT != 0 { left } else { x };
        let to = if arms & RIGHT != 0 { left + width } else { x + thick };
        draw(from, y, to, y + thick);
    }
    if arms & (UP | DOWN) != 0 {
        let from = if arms & UP != 0 { top } else { y };
        let to = if arms & DOWN != 0 { top + height } else { y + thick };
        draw(x, from, x + thick, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_blocks_are_drawn_but_letters_are_not() {
        assert!(is_drawn('│') && is_drawn('█') && is_drawn('╭'));
        assert!(is_drawn('░') && is_drawn('╱') && is_drawn('▞') && is_drawn('\u{e0b0}'));
        assert!(!is_drawn('a') && !is_drawn('▲') && !is_drawn('\u{e0a0}'));
        assert_eq!(block('▄'), Some((0., 0.5, 1., 1.)));
        assert_eq!(block('▌'), Some((0., 0., 0.5, 1.)));
    }
}
