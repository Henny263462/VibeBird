use super::half::Half;
use super::text;
use crate::hub::hub;
use gpui::{Context, Entity, Subscription, Window, prelude::*};
use gpui_component::input::{InputEvent, InputState};
use std::collections::BTreeSet;

pub(super) struct Edit {
    pub old: Option<String>,
    pub input: Entity<InputState>,
    _watch: Subscription,
}

impl Half {
    pub(super) fn look_for(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search = match self.search.take() {
            Some(_) => None,
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("In diesem Ordner suchen"));
                input.update(cx, |input, cx| input.focus(window, cx));
                let watch = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
                Some((input, watch))
            }
        };
        cx.notify();
    }

    pub(super) fn start_edit(&mut self, old: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let text = old.clone().unwrap_or_else(|| "Neuer Ordner".into());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        input.update(cx, |input, cx| input.focus(window, cx));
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
            self.problem = Some("Dieser Name geht nicht.".into());
            return;
        }
        let taken = self.entries.iter().any(|entry| entry.name == name);
        if taken {
            self.problem = Some(format!("{name} gibt es hier schon."));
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
                    half.chosen = BTreeSet::from([name]);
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
        input.update(cx, |input, cx| input.focus(window, cx));
        let watch = cx.subscribe(&input, |half, input, event: &InputEvent, cx| match event {
            InputEvent::PressEnter { .. } => {
                let here = half.place.as_ref().is_none_or(|place| place.is_here());
                let folder = text::typed(&input.read(cx).value(), here);
                half.route = None;
                half.visit(folder, cx);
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
