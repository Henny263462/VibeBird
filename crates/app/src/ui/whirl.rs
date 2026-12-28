use super::widgets::quiet_button;
use crate::theme::{Colors, FONT};
use gpui::{AnyElement, App, Bounds, Canvas, ClickEvent, Div, FontWeight, SharedString, Window, canvas, div, fill, point, prelude::*, px, rgb, size};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::Instant;

const SIDE: usize = 19;
const STEP: u128 = 55;
const DARK: [u32; 5] = [0x2a201d, 0x5c2816, 0xa83e17, 0xf0692f, 0xffc9a8];
const LIGHT: [u32; 5] = [0xf3e3db, 0xf5c4ad, 0xef9468, 0xd9501c, 0x8f3410];

fn shade(column: usize, row: usize, step: u32) -> Option<usize> {
    let middle = (SIDE as f32 - 1.) / 2.;
    let (x, y) = (column as f32 - middle, row as f32 - middle);
    let far = x.hypot(y);
    if far > middle + 0.35 {
        return None;
    }
    if far < 1.1 {
        return Some(3 + (step / 4 % 2) as usize);
    }
    let turn = y.atan2(x) / TAU;
    let place = (2. * turn + far * 0.13 - step as f32 * 0.04).rem_euclid(1.);
    let level = match place {
        0.0..0.1 => 1,
        0.1..0.22 => 2,
        0.22..0.4 => 3,
        0.4..0.5 => 4,
        _ => 0,
    };
    let worn = usize::from(far > middle - 1.2) + usize::from(far > middle - 0.2);
    match (level, far > middle - 2.2) {
        (0, true) => None,
        (level, _) => Some(usize::saturating_sub(level, worn)),
    }
}

pub fn whirl(width: f32, dark: bool) -> Canvas<()> {
    static BEGUN: OnceLock<Instant> = OnceLock::new();
    let step = (BEGUN.get_or_init(Instant::now).elapsed().as_millis() / STEP) as u32;
    let colors = if dark { DARK } else { LIGHT };
    canvas(
        |_, window, _| window.request_animation_frame(),
        move |bounds, (), window, _| {
            let scale = window.scale_factor();
            let cell = px((f32::from(bounds.size.width) * scale / SIDE as f32).floor().max(1.) / scale);
            for (row, column) in (0..SIDE).flat_map(|row| (0..SIDE).map(move |column| (row, column))) {
                let Some(level) = shade(column, row, step) else { continue };
                let corner = point(bounds.origin.x + cell * column as f32, bounds.origin.y + cell * row as f32);
                window.paint_quad(fill(Bounds::new(corner, size(cell, cell)), rgb(colors[level])));
            }
        },
    )
    .size(px(width))
}

pub fn waiting(name: SharedString, text: impl Into<SharedString>, c: &Colors) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .pb(px(30.))
        .bg(c.bg)
        .font_family(FONT)
        .child(whirl(152., c.dark))
        .child(div().mt(px(26.)).text_size(px(18.)).line_height(px(24.)).font_weight(FontWeight::MEDIUM).text_color(c.text).child(name))
        .child(div().mt(px(4.)).max_w(px(460.)).text_center().text_color(c.mid).child(text.into()))
}

pub fn stop(label: &'static str, c: &Colors, done: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    quiet_button("stop-waiting", label, c).mt(px(20.)).h(px(36.)).on_click(done).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whirl_is_round_and_turns() {
        assert_eq!(shade(0, 0, 0), None);
        assert!(shade(SIDE / 2, SIDE / 2, 0).is_some());
        let picture = |step| (0..SIDE * SIDE).map(|cell| shade(cell % SIDE, cell / SIDE, step)).collect::<Vec<_>>();
        assert_ne!(picture(0), picture(1));
        assert_eq!(picture(0), picture(200));
        assert!(picture(7).iter().flatten().all(|level| *level < DARK.len()));
    }
}
