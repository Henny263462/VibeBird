use vibebird_speech::{fill, heard};
use super::edit::Edit;
use super::kind::{Sort, order};
use super::menu::Menu;
use super::text;
use crate::hub::hub;
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, Render, ScrollStrategy, SharedString, Subscription,
    UniformListScrollHandle, Window, prelude::*,
};
use gpui_component::input::InputState;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use vibebird_remote::{Entry, Place};

#[derive(Clone)]
pub struct Dragged {
    pub place: Place,
    pub folder: String,
    pub names: Vec<String>,
}

pub enum Dropped {
    Files { dragged: Dragged, folder: String },
    Outside { paths: Vec<PathBuf>, folder: String },
    Send(Dragged),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    New,
    Back,
    Forth,
    Stay,
}

pub struct Half {
    pub(super) title: SharedString,
    pub(super) symbol: &'static str,
    pub place: Option<Place>,
    pub folder: String,
    pub(super) entries: Vec<Entry>,
    pub(super) shown: Rc<Vec<Entry>>,
    pub(super) chosen: BTreeSet<String>,
    pub(super) cursor: usize,
    pub(super) anchor: usize,
    pub(super) loading: bool,
    pub(super) problem: Option<String>,
    pub(super) search: Option<(Entity<InputState>, Subscription)>,
    pub(super) edit: Option<Edit>,
    pub(super) route: Option<(Entity<InputState>, Subscription)>,
    pub(super) focus: FocusHandle,
    pub(super) back: Vec<String>,
    pub(super) forth: Vec<String>,
    pub(super) sort: Sort,
    pub(super) down: bool,
    pub(super) menu: Option<Menu>,
    pub(super) spots: Vec<(String, String)>,
    pub(super) doubt: Vec<Entry>,
    pub(super) typed: (String, Instant),
    pub(super) scroll: UniformListScrollHandle,
    pub(super) want: Option<String>,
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
            shown: Rc::default(),
            chosen: BTreeSet::new(),
            cursor: 0,
            anchor: 0,
            loading: true,
            problem: None,
            search: None,
            edit: None,
            route: None,
            focus: cx.focus_handle(),
            back: Vec::new(),
            forth: Vec::new(),
            sort: Sort::Name,
            down: false,
            menu: None,
            spots: Vec::new(),
            doubt: Vec::new(),
            typed: (String::new(), Instant::now()),
            scroll: UniformListScrollHandle::new(),
            want: None,
            visit: 0,
        }
    }

    pub fn settle(&mut self, place: Place, cx: &mut Context<Self>) {
        self.place = Some(place.clone());
        self.problem = None;
        let known = self.folder.clone();
        let runtime = hub(cx).read(cx).runtime.clone();
        let near = place.clone();
        let asking = runtime.spawn(async move { if known.is_empty() { place.start().await } else { Ok(known) } });
        cx.spawn(async move |this, cx| {
            let start = asking.await;
            let _ = this.update(cx, |half, cx| match start {
                Ok(Ok(folder)) => half.visit(folder, Step::Stay, cx),
                Ok(Err(error)) => half.fail(&error.to_string(), cx),
                Err(error) => half.fail(&error.to_string(), cx),
            });
            let spots = runtime.spawn(async move { near.spots().await }).await.unwrap_or_default();
            let _ = this.update(cx, |half, cx| {
                half.spots = spots;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn fail(&mut self, problem: &str, cx: &mut Context<Self>) {
        self.loading = false;
        self.problem = Some(heard(problem));
        cx.notify();
    }

    pub fn visit(&mut self, folder: String, step: Step, cx: &mut Context<Self>) {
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
                    Ok(Ok(entries)) => half.arrive(folder, entries, step, cx),
                    Ok(Err(error)) => half.problem = Some(fill("{} lässt sich nicht öffnen: {}", &[&text::path(&folder), &heard(&error.to_string())])),
                    Err(error) => half.problem = Some(heard(&error.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn arrive(&mut self, folder: String, entries: Vec<Entry>, step: Step, cx: &mut Context<Self>) {
        let moved = self.folder != folder;
        if moved {
            let old = std::mem::replace(&mut self.folder, folder);
            match step {
                Step::New => {
                    self.back.push(old);
                    self.forth.clear();
                }
                Step::Back => {
                    self.back.pop();
                    self.forth.push(old);
                }
                Step::Forth => {
                    self.forth.pop();
                    self.back.push(old);
                }
                Step::Stay => {}
            }
            self.chosen.clear();
            self.search = None;
            self.doubt.clear();
            (self.cursor, self.anchor) = (0, 0);
        }
        self.chosen.retain(|name| entries.iter().any(|entry| entry.name == *name));
        self.entries = entries;
        if step != Step::Stay {
            self.problem = None;
        }
        self.arrange(cx);
        let wanted = self.want.take().and_then(|name| self.shown.iter().position(|entry| entry.name == name));
        match wanted {
            Some(index) => self.step(index, false, cx),
            None if moved => self.scroll.scroll_to_item(0, ScrollStrategy::Top),
            None => {}
        }
    }

    pub(super) fn arrange(&mut self, cx: &mut Context<Self>) {
        let wanted = self.search.as_ref().map(|(input, _)| input.read(cx).value().trim().to_lowercase()).unwrap_or_default();
        let all = hub(cx).read(cx).saved.hidden_files;
        let fits = |entry: &&Entry| (all || !entry.hidden) && entry.name.to_lowercase().contains(&wanted);
        let mut shown: Vec<Entry> = self.entries.iter().filter(fits).cloned().collect();
        shown.sort_by(|left, right| order(left, right, self.sort, self.down));
        self.chosen.retain(|name| shown.iter().any(|entry| entry.name == *name));
        self.shown = Rc::new(shown);
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        self.visit(self.folder.clone(), Step::Stay, cx);
    }

    pub(super) fn click(&mut self, index: usize, entry: &Entry, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let held = event.modifiers();
        if event.click_count() == 2 {
            self.open(entry, cx);
            return;
        }
        if held.control {
            if !self.chosen.remove(&entry.name) {
                self.chosen.insert(entry.name.clone());
            }
            (self.cursor, self.anchor) = (index, index);
            cx.notify();
        } else {
            self.step(index, held.shift, cx);
        }
    }

    pub(super) fn step(&mut self, index: usize, extend: bool, cx: &mut Context<Self>) {
        self.cursor = index.min(self.shown.len().saturating_sub(1));
        if !extend {
            self.anchor = self.cursor;
        }
        let (from, to) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        self.chosen = self.shown.iter().skip(from).take(to - from + 1).map(|entry| entry.name.clone()).collect();
        self.scroll.scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub(super) fn open(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        let Some(place) = &self.place else { return };
        let path = place.join(&self.folder, &entry.name);
        match (entry.folder, place.is_here()) {
            (true, _) => self.visit(path, Step::New, cx),
            (_, true) => cx.open_with_system(path.as_ref()),
            _ => self.send(cx),
        }
    }

    pub(super) fn picked(&self) -> Vec<Entry> {
        self.shown.iter().filter(|entry| self.chosen.contains(&entry.name)).cloned().collect()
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

    pub(super) fn inside(&self, into: Option<&str>) -> Option<String> {
        let place = self.place.as_ref()?;
        Some(into.map_or(self.folder.clone(), |name| place.join(&self.folder, name)))
    }
}

pub struct Ghost(pub SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::view::ghost(self.0.clone(), cx)
    }
}
