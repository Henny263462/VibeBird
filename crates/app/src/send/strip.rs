use super::{Sending, State};
use crate::files::bytes;
use crate::hub::hub;
use crate::theme::Colors;
use crate::ui::widgets::{icon, small_icon};
use gpui::{Div, SharedString, div, prelude::*, px, relative};
use std::sync::atomic::Ordering::Relaxed;
use vibebird_speech::{fill, say};

fn state(sending: &Sending) -> (String, f32) {
    let (done, total) = (sending.progress.done.load(Relaxed), sending.progress.total.load(Relaxed));
    match &sending.state {
        State::Running if total == 0 => (say("Wird vorbereitet …").into(), 0.),
        State::Running => (fill("{} von {}", &[&bytes(done), &bytes(total)]), (done as f32 / total as f32).min(1.)),
        State::Waiting => (say("Wartet aufs iPhone").into(), 0.),
        State::Done => (say("Gesendet").into(), 1.),
        State::Failed(reason) => (reason.clone(), 0.),
    }
}

pub fn strip(sending: &Sending, c: &Colors) -> Div {
    let (text, part) = state(sending);
    let (failed, done) = (matches!(sending.state, State::Failed(_)), sending.state == State::Done);
    let symbol = match sending.state {
        State::Done => icon("check", 15., c.ok),
        State::Waiting => icon("clock", 15., c.low),
        _ => icon("plane", 15., if failed { c.danger } else { c.accent }),
    };
    let id = sending.id.clone();
    div()
        .flex()
        .gap(px(11.))
        .py(px(8.))
        .text_size(px(12.5))
        .line_height(px(17.))
        .child(div().pt(px(1.)).child(symbol))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_color(c.text).child(sending.label.clone()))
                .child(div().text_color(if failed { c.danger } else { c.low }).child(text))
                .when(sending.state == State::Running, |body| {
                    body.child(
                        div().mt(px(6.)).h(px(3.)).rounded_full().bg(c.track).child(div().h_full().rounded_full().bg(c.main).w(relative(part))),
                    )
                }),
        )
        .when(!done, |row| {
            row.child(small_icon(SharedString::from(format!("drop-{}", sending.id)), "x", c).size(px(22.)).on_click(move |_, _, cx| {
                hub(cx).update(cx, |hub, cx| hub.forget(&id, cx));
            }))
        })
}
