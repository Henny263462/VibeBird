use super::edit::Edit;
use super::text;
use crate::hub::hub;
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, KeyDownEvent, Render, SharedString, Subscription, Window, prelude::*,
};
use gpui_component::input::InputState;
use std::collections::BTreeSet;
use vibebird_remote::{Entry, Place};

#[derive(Clone)]
pub struct Dragged {
    pub place: Place,
    pub folder: String,
    pub names: Vec<String>,
}

pub enum Dropped {
    Files { dragged: Dragged, folder: String },
    Outside { paths: Vec<std::path::PathBuf>, folder: String },
    Send(Dragged),
}

pub struct Half {
    pub(super) title: SharedString,
    pub(super) symbol: &'static str,
    pub place: Option<Place>,
    pub folder: String,
    pub(super) entries: Vec<Entry>,
    pub(super) chosen: BTreeSet<String>,
    anchor: usize,
    pub(super) loading: bool,
    pub(super) problem: Option<String>,
    pub(super) search: Option<(Entity<InputState>, Subscription)>,
    pub(super) edit: Option<Edit>,
    pub(super) route: Option<(Entity<InputState>, Subscription)>,
    pub(super) focus: FocusHandle,
    visit: u64,
}

impl EventEmitter<Dropped> for Half {}

impl Half {
    pub fn new(title: impl Into<SharedString>, symbol: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            title: title.into(),
            symbol,
            place: None,
            folder: String::new(),
            entries: Vec::new(),
            chosen: BTreeSet::new(),
            anchor: 0,
            loading: true,
            problem: None,
            search: None,
            edit: None,
            route: None,
            focus: cx.focus_handle(),
            visit: 0,
        }
    }

    pub fn settle(&mut self, place: Place, cx: &mut Context<Self>) {
        self.place = Some(place.clone());
        let asking = hub(cx).read(cx).runtime.spawn(async move { place.start().await });
        cx.spawn(async move |this, cx| {
            let start = asking.await;
            let _ = this.update(cx, |half, cx| match start {
                Ok(Ok(folder)) => half.visit(folder, cx),
                Ok(Err(error)) => half.fail(&error.to_string(), cx),
                Err(error) => half.fail(&error.to_string(), cx),
            });
        })
        .detach();
    }

    pub(super) fn fail(&mut self, problem: &str, cx: &mut Context<Self>) {
        self.loading = false;
        self.problem = Some(problem.to_string());
        cx.notify();
    }

    pub fn visit(&mut self, folder: String, cx: &mut Context<Self>) {
        let Some(place) = self.place.clone() else { return };
        self.visit += 1;
        let visit = self.visit;
        self.loading = true;
        let wanted = folder.clone();
        let asking = hub(cx).read(cx).runtime.spawn(async move { place.list(&wanted).await });
        cx.spawn(async move |this, cx| {
            let listed = asking.await;
            let _ = this.update(cx, |half, cx| {
                if half.visit != visit {
                    return;
                }
                half.loading = false;
                match listed {
                    Ok(Ok(entries)) => {
                        if half.folder != folder {
                            half.chosen.clear();
                            half.search = None;
                            half.anchor = 0;
                        }
                        half.folder = folder;
                        half.chosen.retain(|name| entries.iter().any(|entry| entry.name == *name));
                        half.entries = entries;
                        half.problem = None;
                    }
                    Ok(Err(error)) => half.problem = Some(format!("{} lässt sich nicht öffnen: {error}", text::path(&folder))),
                    Err(error) => half.problem = Some(error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.visit(self.folder.clone(), cx);
    }

    pub(super) fn up(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.place.as_ref().and_then(|place| place.parent(&self.folder)) {
            self.visit(parent, cx);
        }
    }

    pub(super) fn shown(&self, cx: &Context<Self>) -> Vec<Entry> {
        let wanted = self.search.as_ref().map(|(input, _)| input.read(cx).value().trim().to_lowercase()).unwrap_or_default();
        self.entries.iter().filter(|entry| entry.name.to_lowercase().contains(&wanted)).cloned().collect()
    }

    pub(super) fn click(&mut self, index: usize, entry: &Entry, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let held = event.modifiers();
        if event.click_count() == 2 && entry.folder {
            self.enter(entry, cx);
            return;
        }
        if held.shift {
            let (from, to) = (self.anchor.min(index), self.anchor.max(index));
            self.chosen = self.shown(cx).into_iter().skip(from).take(to - from + 1).map(|entry| entry.name).collect();
        } else if held.control {
            if !self.chosen.remove(&entry.name) {
                self.chosen.insert(entry.name.clone());
            }
            self.anchor = index;
        } else {
            self.chosen = BTreeSet::from([entry.name.clone()]);
            self.anchor = index;
        }
        cx.notify();
    }

    fn enter(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        if let Some(place) = &self.place {
            self.visit(place.join(&self.folder, &entry.name), cx);
        }
    }

    pub(super) fn dragged(&self, name: &str) -> Option<Dragged> {
        let names = if self.chosen.contains(name) { self.chosen.iter().cloned().collect() } else { vec![name.to_string()] };
        Some(Dragged { place: self.place.clone()?, folder: self.folder.clone(), names })
    }

    pub(super) fn send(&mut self, cx: &mut Context<Self>) {
        let first = self.chosen.iter().next().cloned();
        if let Some(dragged) = first.and_then(|name| self.dragged(&name)) {
            cx.emit(Dropped::Send(dragged));
        }
    }

    pub(super) fn drop_here(&mut self, dragged: &Dragged, into: Option<&str>, cx: &mut Context<Self>) {
        if let Some(folder) = self.inside(into) {
            cx.emit(Dropped::Files { dragged: dragged.clone(), folder });
        }
    }

    pub(super) fn drop_outside(&mut self, paths: &ExternalPaths, into: Option<&str>, cx: &mut Context<Self>) {
        if let Some(folder) = self.inside(into) {
            cx.emit(Dropped::Outside { paths: paths.paths().to_vec(), folder });
        }
    }

    fn inside(&self, into: Option<&str>) -> Option<String> {
        let place = self.place.as_ref()?;
        Some(into.map_or(self.folder.clone(), |name| place.join(&self.folder, name)))
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let single = self.chosen.iter().next().filter(|_| self.chosen.len() == 1).cloned();
        match (event.keystroke.key.as_str(), single) {
            ("enter", Some(name)) => {
                if let Some(entry) = self.entries.iter().find(|entry| entry.name == name && entry.folder).cloned() {
                    self.enter(&entry, cx);
                }
            }
            ("f2", Some(name)) => self.start_edit(Some(name), window, cx),
            ("f5", _) => self.refresh(cx),
            ("backspace", _) => self.up(cx),
            ("a", _) if event.keystroke.modifiers.control => self.chosen = self.shown(cx).into_iter().map(|entry| entry.name).collect(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

pub struct Ghost(pub SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::view::ghost(self.0.clone(), cx)
    }
}
