use super::{Things, strip};
use crate::device::{Item, Target};
use crate::files::{bytes, symbol};
use crate::hub::{Hub, Phase, hub};
use crate::theme::{self, Colors, FONT, colors};
use crate::ui::start::mark;
use crate::ui::tabs::control;
use crate::ui::widgets::{icon, main_button, quiet_button, small_icon};
use gpui::{
    AnyElement, ClipboardEntry, Context, Div, Entity, ExternalPaths, FontWeight, PathPromptOptions, Subscription, Window, WindowControlArea, div,
    prelude::*, px,
};
use std::path::PathBuf;
use vibebird_remote::Entry;
use vibebird_speech::{fill, say};

pub struct SendWindow {
    hub: Entity<Hub>,
    target: Option<Target>,
    things: Option<Things>,
    sent: bool,
    size: u64,
    note: Option<&'static str>,
    _watch: Vec<Subscription>,
}

fn weigh(things: &Things) -> u64 {
    match things {
        Things::Files(paths) => paths.iter().filter_map(|path| path.metadata().ok()).filter(|about| about.is_file()).map(|about| about.len()).sum(),
        Things::Text(_) => 0,
    }
}

impl SendWindow {
    pub fn new(target: Option<Target>, things: Option<Things>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let watch = vec![
            cx.observe(&hub, |_, _, cx| cx.notify()),
            cx.observe_window_appearance(window, |_, window, cx| {
                let look = crate::hub::hub(cx).read(cx).saved.look;
                theme::apply(look, window, cx);
            }),
        ];
        let size = things.as_ref().map_or(0, weigh);
        Self { hub, target, things, sent: false, size, note: None, _watch: watch }
    }

    pub fn renew(&mut self, target: Option<Target>, things: Option<Things>, cx: &mut Context<Self>) {
        let joined = match (self.things.take().filter(|_| !self.sent), things) {
            (Some(Things::Files(mut old)), Some(Things::Files(new))) => {
                old.extend(new.into_iter().filter(|path| !old.contains(path)).collect::<Vec<_>>());
                Some(Things::Files(old))
            }
            (_, new) => new,
        };
        self.target = target;
        self.choose(joined, cx);
    }

    fn choose(&mut self, things: Option<Things>, cx: &mut Context<Self>) {
        self.size = things.as_ref().map_or(0, weigh);
        (self.things, self.sent, self.note) = (things, false, None);
        if let (Some(target), Some(_)) = (self.target.clone(), &self.things) {
            self.send(&target, cx);
        }
        cx.notify();
    }

    fn send(&mut self, target: &Target, cx: &mut Context<Self>) {
        let Some(things) = self.things.clone() else { return };
        self.sent = true;
        self.hub.update(cx, |hub, cx| hub.send(target, things, cx));
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        let picking = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picking.await {
                let _ = this.update(cx, |window, cx| window.choose(Some(Things::Files(paths)), cx));
            }
        })
        .detach();
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let found = cx.read_from_clipboard().and_then(|item| {
            let text = item.text().filter(|text| !text.trim().is_empty());
            item.entries().iter().find_map(|entry| match entry {
                ClipboardEntry::ExternalPaths(paths) if !paths.paths().is_empty() => Some(Things::Files(paths.paths().to_vec())),
                ClipboardEntry::Image(picture) => super::picture::keep(picture).map(|path| Things::Files(vec![path])),
                _ => text.clone().map(Things::Text),
            })
        });
        match found {
            Some(things) => self.choose(Some(things), cx),
            None => self.note = Some(say("In der Zwischenablage ist nichts zum Senden.")),
        }
        cx.notify();
    }

    fn empty(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let button = |button: gpui::Stateful<Div>| button.h(px(36.)).px(px(15.)).text_size(px(13.));
        div()
            .px(px(24.))
            .pt(px(20.))
            .pb(px(26.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .child(icon("plane", 30., c.accent))
            .child(div().text_color(c.mid).child(self.note.unwrap_or(say("Zieh etwas hierher oder wähl es aus."))))
            .child(
                div()
                    .mt(px(4.))
                    .flex()
                    .gap(px(9.))
                    .child(button(main_button("pick", say("Dateien wählen"), c)).on_click(cx.listener(|window, _, _, cx| window.pick(cx))))
                    .child(button(quiet_button("paste", say("Zwischenablage"), c)).on_click(cx.listener(|window, _, _, cx| window.paste(cx)))),
            )
    }

    fn chosen(&self, things: &Things, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (look, about) = match things {
            Things::Files(paths) => {
                let path = paths.first().cloned().unwrap_or_default();
                let entry = Entry { name: things.label(), folder: path.is_dir(), size: 0, changed: None, hidden: false };
                let names = |path: &PathBuf| path.file_name().map(|name| name.to_string_lossy().into_owned());
                let more = if paths.len() > 1 { paths.iter().take(4).filter_map(names).collect::<Vec<_>>().join(", ") } else { String::new() };
                let parts = [if self.size > 0 { bytes(self.size) } else { String::new() }, more];
                (symbol(&entry, c), parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · "))
            }
            Things::Text(_) => (("doc", c.low), say("Text aus der Zwischenablage").into()),
        };
        div()
            .mx(px(24.))
            .pt(px(10.))
            .pb(px(18.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(icon(look.0, 26., look.1))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child(things.label()))
                    .when(!about.is_empty(), |body| body.child(div().truncate().text_size(px(12.5)).text_color(c.low).child(about))),
            )
            .child(small_icon("clear", "x", c).on_click(cx.listener(|window, _, _, cx| window.choose(None, cx))))
    }

    fn row(&self, index: usize, item: &Item, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let (target, hover, ready) = (item.target.clone(), c.hover, self.things.is_some());
        let (name, color) = mark(item, c);
        let last = self.hub.read(cx).post.sendings.iter().rev().find(|sending| sending.address == target.address).cloned();
        let hint = if target.picks_up() { say("Kommt an, sobald du dort VibeBird öffnest") } else { item.way() };
        div()
            .mx(px(12.))
            .child(
                div()
                    .id(("send-to", index))
                    .h(px(50.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .rounded(px(8.))
                    .when(ready, |row| {
                        row.cursor_pointer()
                            .hover(move |style| style.bg(hover))
                            .on_click(cx.listener(move |window, _, _, cx| window.send(&target, cx)))
                    })
                    .when(!ready, |row| row.opacity(0.6))
                    .child(icon(name, 19., color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(18.))
                            .child(div().truncate().child(item.target.name.clone()))
                            .child(div().truncate().text_size(px(12.)).text_color(c.low).child(hint)),
                    )
                    .when(ready, |row| row.child(icon("plane", 16., c.low))),
            )
            .children(last.map(|sending| div().pl(px(45.)).pr(px(12.)).child(strip(&sending, c))))
            .into_any_element()
    }

    fn list(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hub = self.hub.read(cx);
        let ready = hub.phase == Phase::Ready;
        let wanted = |item: &&Item| self.target.as_ref().is_none_or(|target| target.address == item.target.address);
        let items: Vec<Item> = hub.items.iter().filter(|item| ready && item.takes_post()).filter(wanted).cloned().collect();
        let nothing = items.is_empty().then(|| match ready {
            true => say("Gerade ist kein anderes Gerät mit VibeBird online."),
            false => say("Getrennt. Deine Geräte sind gerade nicht erreichbar."),
        });
        let title = match &self.target {
            Some(target) => fill("An {}", &[&target.name]),
            None => say("An welches Gerät?").into(),
        };
        let rows: Vec<_> = items.iter().enumerate().map(|(index, item)| self.row(index, item, c, cx)).collect();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(c.line)
            .bg(c.panel)
            .child(div().px(px(24.)).pt(px(13.)).pb(px(6.)).text_size(px(12.5)).text_color(c.low).child(title))
            .child(
                div()
                    .id("send-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(px(12.))
                    .children(nothing.map(|text| div().px(px(24.)).py(px(8.)).text_color(c.mid).child(text)))
                    .children(rows),
            )
    }
}

impl Render for SendWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let top = match self.things.clone() {
            Some(things) => self.chosen(&things, &c, cx),
            None => self.empty(&c, cx),
        };
        let bar = div().h_full().flex_1().flex().items_center().px(px(24.)).window_control_area(WindowControlArea::Drag);
        div()
            .id("send")
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(c.hover))
            .on_drop(cx.listener(|window, paths: &ExternalPaths, _, cx| window.choose(Some(Things::Files(paths.paths().to_vec())), cx)))
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .child(bar.child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(c.mid).child(say("Senden"))))
                    .child(control("x", WindowControlArea::Close, &c)),
            )
            .child(top)
            .child(self.list(&c, cx))
    }
}
