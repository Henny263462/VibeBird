use super::half::{Half, Step};
use crate::hub::hub;
use gpui::{ClipboardItem, Context, KeyDownEvent, Window};
use std::time::{Duration, Instant};

const PAGE: usize = 12;
const PAUSE: Duration = Duration::from_millis(900);

impl Half {
    pub(super) fn up(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.place.as_ref().and_then(|place| place.parent(&self.folder)) {
            self.want = super::text::crumbs(&self.folder, false).pop().map(|(name, _)| name);
            self.visit(parent, Step::New, cx);
        }
    }

    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.back.last().cloned() {
            self.visit(folder, Step::Back, cx);
        }
    }

    pub(super) fn go_forth(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.forth.last().cloned() {
            self.visit(folder, Step::Forth, cx);
        }
    }

    pub(super) fn show_hidden(&mut self, cx: &mut Context<Self>) {
        hub(cx).update(cx, |hub, _| {
            hub.saved.hidden_files = !hub.saved.hidden_files;
            hub.saved.store();
        });
        self.arrange(cx);
    }

    pub(super) fn copy_path(&mut self, cx: &mut Context<Self>) {
        let names: Vec<_> = self.picked().into_iter().map(|entry| Some(entry.name)).collect();
        let names = if names.is_empty() { vec![None] } else { names };
        let paths: Vec<_> = names.iter().filter_map(|name| self.inside(name.as_deref())).map(|path| super::text::path(&path)).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(paths.join("\n")));
    }

    fn jump(&mut self, letter: &str, cx: &mut Context<Self>) {
        let (word, when) = &mut self.typed;
        if when.elapsed() > PAUSE {
            word.clear();
        }
        *when = Instant::now();
        let again = word.as_str() == letter;
        if !again {
            word.push_str(letter);
        }
        let (word, count) = (word.clone(), self.shown.len());
        let first = self.cursor + usize::from(again || word.chars().count() == 1);
        let found = (0..count).map(|step| (first + step) % count).find(|index| self.shown[*index].name.to_lowercase().starts_with(&word));
        if let Some(index) = found {
            self.step(index, false, cx);
        }
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let held = event.keystroke.modifiers;
        let single = self.picked().into_iter().next().filter(|_| self.chosen.len() == 1);
        let (extend, last) = (held.shift, self.shown.len().saturating_sub(1));
        let place = if self.chosen.is_empty() { None } else { Some(self.cursor) };
        match (event.keystroke.key.as_str(), single) {
            ("left", _) if held.alt => self.go_back(cx),
            ("right", _) if held.alt => self.go_forth(cx),
            ("up", _) if held.alt => self.up(cx),
            ("up", _) => self.step(place.map_or(last, |at| at.saturating_sub(1)), extend, cx),
            ("down", _) => self.step(place.map_or(0, |at| at + 1), extend, cx),
            ("pageup", _) => self.step(self.cursor.saturating_sub(PAGE), extend, cx),
            ("pagedown", _) => self.step(self.cursor + PAGE, extend, cx),
            ("home", _) => self.step(0, extend, cx),
            ("end", _) => self.step(last, extend, cx),
            ("enter", _) if !self.doubt.is_empty() => self.remove(cx),
            ("enter", Some(entry)) => self.open(&entry, cx),
            ("f2", Some(entry)) => self.start_edit(Some(entry.name), window, cx),
            ("delete", _) => self.doubt = self.picked(),
            ("escape", _) => {
                self.chosen.clear();
                self.doubt.clear();
                self.menu = None;
                self.search = None;
                self.arrange(cx);
            }
            ("f5", _) => self.refresh(cx),
            ("backspace", _) => self.up(cx),
            ("a", _) if held.control => self.chosen = self.shown.iter().map(|entry| entry.name.clone()).collect(),
            ("c", _) if held.control && held.shift => self.copy_path(cx),
            ("f", _) if held.control => self.look_for(window, cx),
            ("h", _) if held.control => self.show_hidden(cx),
            ("l", _) if held.control => self.start_route(window, cx),
            ("n", _) if held.control && held.shift => self.start_edit(None, window, cx),
            (key, _) if !held.control && !held.alt && key.chars().count() == 1 => self.jump(&key.to_lowercase(), cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
