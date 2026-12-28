use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};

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

pub fn is_drawn(letter: char) -> bool {
    ('\u{2500}'..='\u{2595}').contains(&letter) && (arms(letter).is_some() || block(letter).is_some())
}

pub fn paint(letter: char, cell: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (left, top, width, height) = (cell.origin.x, cell.origin.y, cell.size.width, cell.size.height);
    let mut draw = |x0: Pixels, y0: Pixels, x1: Pixels, y1: Pixels| {
        let (x0, y0, x1, y1) = (x0.round(), y0.round(), x1.round(), y1.round());
        window.paint_quad(fill(Bounds::new(point(x0, y0), size(x1 - x0, y1 - y0)), color));
    };
    if let Some((x0, y0, x1, y1)) = block(letter) {
        draw(left + width * x0, top + height * y0, left + width * x1, top + height * y1);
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
        assert!(!is_drawn('a') && !is_drawn('░') && !is_drawn('╱'));
        assert_eq!(block('▄'), Some((0., 0.5, 1., 1.)));
        assert_eq!(block('▌'), Some((0., 0., 0.5, 1.)));
    }
}
