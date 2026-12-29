use vibebird_speech::{fill, heard, say};
use super::half::Half;
use super::text;
use crate::hub::hub;
use crate::theme::Colors;
use crate::ui::widgets::{icon, main_button, quiet_button};
use gpui::{AnyElement, Context, Div, MouseDownEvent, Pixels, Point, SharedString, Stateful, Window, anchored, deferred, div, prelude::*, px};
use std::path::PathBuf;
use vibebird_remote::Entry;

pub enum Menu {
    Entries(Point<Pixels>),
    Spots(Point<Pixels>),
}

type Act = fn(&mut Half, &mut Window, &mut Context<Half>);

impl Half {
    pub(super) fn right_click(&mut self, entry: Option<(usize, &Entry)>, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        match entry {
            Some((index, entry)) if !self.chosen.contains(&entry.name) => self.step(index, false, cx),
            None => self.chosen.clear(),
            _ => {}
        }
        self.menu = Some(Menu::Entries(event.position));
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn menu(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (position, rows) = match self.menu.as_ref()? {
            Menu::Entries(position) => (*position, self.acts(c, cx)),
            Menu::Spots(position) => (*position, self.goals(c, cx)),
        };
        let card = div()
            .id("file-menu")
            .occlude()
            .w(px(286.))
            .py(px(6.))
            .rounded(px(11.))
            .bg(c.panel)
            .border_1()
            .border_color(c.track)
            .shadow_lg()
            .font_family(crate::theme::FONT)
            .text_size(px(13.))
            .text_color(c.text)
            .on_mouse_down_out(cx.listener(|half, _, _, cx| {
                half.menu = None;
                cx.notify();
            }))
            .children(rows);
        Some(deferred(anchored().position(position).snap_to_window_with_margin(px(8.)).child(card)).with_priority(1).into_any_element())
    }

    fn acts(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let picked = self.picked();
        let here = self.place.as_ref().is_some_and(|place| place.is_here());
        let single = (picked.len() == 1).then(|| &picked[0]);
        let mut rows = Vec::new();
        let mut add = |symbol: &str, label: &'static str, key: &'static str, act: Act| {
            let row = line(symbol, label, key, c).on_click(cx.listener(move |half, _, window, cx| {
                half.menu = None;
                act(half, window, cx);
                cx.notify();
            }));
            rows.push(row.into_any_element());
        };
        if let Some(entry) = single.filter(|entry| entry.folder || here) {
            add(if entry.folder { "folder" } else { "eye" }, say("Öffnen"), "Enter", |half, _, cx| {
                if let Some(entry) = half.picked().first() {
                    half.open(entry, cx);
                }
            });
        }
        if !picked.is_empty() {
            let send = if here { say("Auf das andere Gerät kopieren") } else { say("Auf dieses Gerät kopieren") };
            add(if here { "send" } else { "back" }, send, "", |half, _, cx| half.send(cx));
        }
        if here && !self.folder.is_empty() {
            add("app", say("Im Explorer zeigen"), "", |half, _, cx| {
                if let Some(path) = half.inside(half.chosen.iter().next().cloned().as_deref()) {
                    cx.reveal_path(path.as_ref());
                }
            });
        }
        add("copy", say("Pfad kopieren"), say("Strg+Umschalt+C"), |half, _, cx| half.copy_path(cx));
        if single.is_some() {
            add("pen", say("Umbenennen"), "F2", |half, window, cx| half.start_edit(half.chosen.iter().next().cloned(), window, cx));
        }
        if picked.is_empty() {
            add("newfolder", say("Neuer Ordner"), say("Strg+Umschalt+N"), |half, window, cx| half.start_edit(None, window, cx));
            add("again", say("Aktualisieren"), "F5", |half, _, cx| half.refresh(cx));
            let shown = hub(cx).read(cx).saved.hidden_files;
            add("eye", if shown { say("Verstecktes ausblenden") } else { say("Verstecktes zeigen") }, say("Strg+H"), |half, _, cx| half.show_hidden(cx));
        } else {
            add("trash", say("Löschen"), say("Entf"), |half, _, _| half.doubt = half.picked());
        }
        rows
    }

    fn goals(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let symbol = |label: &str| match label {
            "Benutzer" => "user",
            "Desktop" => "mon",
            "Bilder" => "picture",
            "Videos" => "film",
            "Downloads" => "down",
            "Ganzer Server" => "server",
            _ if label.ends_with(':') => "disk",
            _ => "folder",
        };
        let rows = self.spots.iter().map(|(label, folder)| {
            let folder = folder.clone();
            let row = line(symbol(label), heard(label), "", c).on_click(cx.listener(move |half, _, window, cx| {
                half.menu = None;
                window.focus(&half.focus, cx);
                half.visit(folder.clone(), super::half::Step::New, cx);
            }));
            row.into_any_element()
        });
        rows.collect()
    }

    pub(super) fn remove(&mut self, cx: &mut Context<Self>) {
        let doubt = std::mem::take(&mut self.doubt);
        let Some(place) = self.place.clone().filter(|_| !doubt.is_empty()) else { return };
        let folder = self.folder.clone();
        let working = hub(cx).read(cx).runtime.spawn(async move {
            let paths: Vec<String> = doubt.iter().map(|entry| place.join(&folder, &entry.name)).collect();
            if place.is_here() {
                let paths = paths.into_iter().map(PathBuf::from).collect::<Vec<_>>();
                let done = tokio::task::spawn_blocking(move || crate::system::recycle(&paths)).await.unwrap_or(false);
                return if done { Ok(()) } else { Err(say("Das ließ sich nicht löschen. Vielleicht ist noch etwas davon geöffnet.").to_string()) };
            }
            for (entry, path) in doubt.iter().zip(&paths) {
                place.drop_entry(path, entry.folder).await.map_err(|_| match entry.folder {
                    true => fill("{} ist nicht leer. Auf anderen Geräten löscht VibeBird nur leere Ordner.", &[&entry.name]),
                    false => fill("{} ließ sich nicht löschen.", &[&entry.name]),
                })?;
            }
            Ok(())
        });
        cx.spawn(async move |this, cx| {
            let worked = working.await;
            let _ = this.update(cx, |half, cx| {
                half.refresh(cx);
                if let Ok(Err(problem)) = worked {
                    half.problem = Some(problem);
                }
            });
        })
        .detach();
    }

    pub(super) fn foot(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let line = div().flex_none().flex().items_center().gap(px(14.)).px(px(20.)).border_t_1().border_color(c.line).text_size(px(12.5));
        if !self.doubt.is_empty() {
            let here = self.place.as_ref().is_some_and(|place| place.is_here());
            let what = match self.doubt.as_slice() {
                [one] => one.name.clone(),
                many => fill("{} Objekte", &[&many.len()]),
            };
            let text = if here { fill("{} in den Papierkorb legen?", &[&what]) } else { fill("{} endgültig löschen?", &[&what]) };
            let small = |button: Stateful<Div>| button.flex_none().h(px(32.)).px(px(13.)).text_size(px(13.));
            return line
                .h(px(50.))
                .bg(c.soft)
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).child(text))
                .child(small(quiet_button("keep", say("Abbrechen"), c)).on_click(cx.listener(|half, _, _, cx| {
                    half.doubt.clear();
                    cx.notify();
                })))
                .child(small(main_button("remove", say("Löschen"), c)).on_click(cx.listener(|half, _, _, cx| half.remove(cx))));
        }
        let picked = self.picked();
        let size: u64 = picked.iter().map(|entry| entry.size).sum();
        let count = |count: usize| if count == 1 { say("1 Objekt").to_string() } else { fill("{} Objekte", &[&count]) };
        let chosen = match (picked.len(), picked.iter().any(|entry| entry.folder)) {
            (0, _) => None,
            (many, true) => Some(fill("{} ausgewählt", &[&many])),
            (many, false) => Some(fill("{} ausgewählt, {}", &[&many, &text::bytes(size)])),
        };
        let hidden = self.entries.iter().filter(|entry| entry.hidden).count();
        let shows = hub(cx).read(cx).saved.hidden_files;
        let hover = c.text;
        line.h(px(32.))
            .text_color(c.low)
            .child(count(self.shown.len()))
            .children(chosen.map(|text| div().text_color(c.mid).child(text)))
            .child(div().flex_1())
            .when(hidden > 0, |line| {
                line.child(
                    div()
                        .id("hidden-files")
                        .cursor_pointer()
                        .hover(move |style| style.text_color(hover))
                        .child(if shows { say("Verstecktes ausblenden").to_string() } else { fill("{} versteckt", &[&hidden]) })
                        .on_click(cx.listener(|half, _, _, cx| half.show_hidden(cx))),
                )
            })
    }
}

fn line(symbol: &str, label: impl Into<SharedString>, key: &'static str, c: &Colors) -> Stateful<Div> {
    let (label, hover) = (label.into(), c.hover);
    div()
        .id(label.clone())
        .h(px(33.))
        .mx(px(6.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(11.))
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon(symbol, 15., c.mid))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(div().text_size(px(11.5)).text_color(c.low).child(key))
}
