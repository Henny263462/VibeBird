use vibebird_speech::{fill, say};
use super::half::{Half, Step};
use super::text;
use crate::hub::hub;
use gpui::{Context, Entity, Subscription, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState};

pub(super) struct Edit {
    pub old: Option<String>,
    pub input: Entity<InputState>,
    _watch: Subscription,
}

impl Half {
    pub(super) fn look_for(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search = match self.search.take() {
            Some(_) => {
                window.focus(&self.focus, cx);
                None
            }
            None => {
                let input = cx.new(|cx| crate::language::input("In diesem Ordner suchen", window, cx));
                input.update(cx, |input, cx| input.focus(window, cx));
                let watch = cx.subscribe_in(&input, window, |half, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => half.arrange(cx),
                    InputEvent::PressEnter { .. } if !half.shown.is_empty() => {
                        window.focus(&half.focus, cx);
                        half.step(0, false, cx);
                    }
                    _ => {}
                });
                Some((input, watch))
            }
        };
        self.arrange(cx);
    }

    pub(super) fn start_edit(&mut self, old: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let text = old.clone().unwrap_or_else(|| say("Neuer Ordner").into());
        let folder = self.entries.iter().any(|entry| entry.folder && Some(&entry.name) == old.as_ref());
        let stem = text.rfind('.').filter(|at| *at > 0 && old.is_some() && !folder).unwrap_or(text.len());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_selected_range(0..stem, cx);
        });
        let watch = cx.subscribe(&input, |half, _, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } => half.finish_edit(cx),
            InputEvent::Blur => {
                half.edit = None;
                cx.notify();
            }
            _ => {}
        });
        self.edit = Some(Edit { old, input, _watch: watch });
        cx.notify();
    }

    fn finish_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(edit), Some(place)) = (self.edit.take(), self.place.clone()) else { return };
        let name = edit.input.read(cx).value().trim().to_string();
        cx.notify();
        if edit.old.as_deref() == Some(name.as_str()) {
            return;
        }
        if !text::is_valid(&name) {
            self.problem = Some(say("Dieser Name geht nicht.").into());
            return;
        }
        let taken = self.entries.iter().any(|entry| entry.name == name);
        if taken {
            self.problem = Some(fill("{} gibt es hier schon.", &[&name]));
            return;
        }
        let target = place.join(&self.folder, &name);
        let source = edit.old.map(|old| place.join(&self.folder, &old));
        let working = hub(cx).read(cx).runtime.spawn(async move {
            match source {
                Some(source) => place.rename(&source, &target).await,
                None => place.make_folder(&target).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let worked = working.await;
            let _ = this.update(cx, |half, cx| match worked {
                Ok(Ok(())) => {
                    half.want = Some(name);
                    half.refresh(cx);
                }
                Ok(Err(error)) => half.fail(&error.to_string(), cx),
                Err(error) => half.fail(&error.to_string(), cx),
            });
        })
        .detach();
    }

    pub(super) fn start_route(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text::path(&self.folder)));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let watch = cx.subscribe_in(&input, window, |half, input, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                let here = half.place.as_ref().is_none_or(|place| place.is_here());
                let folder = text::typed(&input.read(cx).value(), here);
                half.route = None;
                window.focus(&half.focus, cx);
                half.visit(folder, Step::New, cx);
            }
            InputEvent::Blur => {
                half.route = None;
                cx.notify();
            }
            _ => {}
        });
        self.route = Some((input, watch));
        cx.notify();
    }
}
