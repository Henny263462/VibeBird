mod boxes;
mod keys;
mod mouse;
mod paint;
mod palette;
mod screen;
mod typing;

use crate::device::Target;
use crate::hub::hub;
use crate::theme::{Colors, colors};
use crate::ui::devices::{Kind, Open};
use crate::ui::gate::{Gate, Opened};
use crate::ui::widgets::{dot, icon};
use alacritty_terminal::event::Event;
use gpui::{
    Bounds, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, MouseButton, Pixels, Subscription, Window, div, prelude::*, px,
};
use screen::{Screen, Size};
use std::time::Duration;
use tokio::sync::mpsc::Receiver;
use vibebird_remote::{Session, Shell};

const BATCH: usize = 256 * 1024;

pub struct Console {
    pub(crate) target: Target,
    pub(crate) focus: FocusHandle,
    gate: Option<(Entity<Gate>, Subscription)>,
    screen: Screen,
    shell: Option<Shell>,
    user: String,
    title: Option<String>,
    bounds: Bounds<Pixels>,
    cell: Pixels,
    selecting: bool,
    pressed: Option<MouseButton>,
    last_cell: (usize, usize),
    turned: f32,
}

impl EventEmitter<Open> for Console {}

impl Console {
    pub fn new(target: Target, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut console = Self {
            target,
            focus: cx.focus_handle(),
            gate: None,
            screen: Screen::new(Size { columns: 100, rows: 30 }),
            shell: None,
            user: String::new(),
            title: None,
            bounds: Bounds::default(),
            cell: px(8.),
            selecting: false,
            pressed: None,
            last_cell: (0, 0),
            turned: 0.,
        };
        console.knock(window, cx);
        console
    }

    pub fn is_live(&self) -> bool {
        self.shell.is_some()
    }

    fn knock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gate = cx.new(|cx| Gate::new(self.target.clone(), window, cx));
        let opened = cx.subscribe_in(&gate, window, |console, _, Opened(session): &Opened, window, cx| {
            console.begin(session.clone(), window, cx);
        });
        self.gate = Some((gate, opened));
        cx.notify();
    }

    fn begin(&mut self, session: Session, window: &mut Window, cx: &mut Context<Self>) {
        let hub = hub(cx);
        let hub = hub.read(cx);
        self.user = hub.saved.known.get(&self.target.address).map(|known| known.user.clone()).unwrap_or_default();
        let size = self.screen.size;
        let opening = hub.runtime.spawn(async move { Shell::open(&session, size.columns as u32, size.rows as u32).await });
        cx.spawn_in(window, async move |this, cx| {
            let opened = opening.await;
            let _ = this.update_in(cx, |console, window, cx| {
                console.gate = None;
                match opened {
                    Ok(Ok((shell, output))) => {
                        shell.resize(console.screen.size.columns as u32, console.screen.size.rows as u32);
                        console.shell = Some(shell);
                        window.focus(&console.focus, cx);
                        console.listen(output, cx);
                    }
                    Ok(Err(error)) => console.say(&error.to_string()),
                    Err(error) => console.say(&error.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn listen(&mut self, mut output: Receiver<Vec<u8>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(mut data) = output.recv().await {
                while data.len() < BATCH
                    && let Ok(more) = output.try_recv()
                {
                    data.extend(more);
                }
                if this.update(cx, |console, cx| console.show(&data, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(1)).await;
            }
            let _ = this.update(cx, |console, cx| {
                console.shell = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn show(&mut self, data: &[u8], cx: &mut Context<Self>) {
        let events = self.screen.feed(data);
        self.answer(events, cx);
        if self.screen.is_held() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let _ = this.update(cx, |console, cx| {
                    if console.screen.is_held() {
                        let events = console.screen.release();
                        console.answer(events, cx);
                    }
                });
            })
            .detach();
        }
    }

    fn answer(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        for event in events {
            match event {
                Event::PtyWrite(text) => self.send(text.into_bytes()),
                Event::Title(title) => self.title = Some(title),
                Event::ResetTitle => self.title = None,
                Event::ClipboardStore(_, text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                Event::ColorRequest(index, form) => {
                    let found = palette::answer(index, self.screen.term.colors(), &colors(cx));
                    self.send(form(found).into_bytes());
                }
                _ => {}
            }
        }
        cx.notify();
    }

    fn say(&mut self, text: &str) {
        self.screen.feed(format!("\r\n{text}\r\n").as_bytes());
    }

    fn send(&self, data: Vec<u8>) {
        if let Some(shell) = &self.shell {
            shell.send(data);
        }
    }

    fn fit(&mut self, size: Size, bounds: Bounds<Pixels>, cell: Pixels) {
        self.bounds = bounds;
        self.cell = cell;
        if self.screen.size != size {
            self.screen.resize(size);
            if let Some(shell) = &self.shell {
                shell.resize(size.columns as u32, size.rows as u32);
            }
        }
    }

    fn foot(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let latency = hub(cx).read(cx).items.iter().find(|item| item.target.address == self.target.address).map(|item| item.state());
        let live = self.is_live();
        let text = match (live, self.target.vibebird) {
            (false, _) => "Getrennt. Eingabetaste verbindet neu.".into(),
            (_, true) => "Verbunden".into(),
            _ => format!("Verbunden als {}", self.user),
        };
        div()
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(18.))
            .px(px(20.))
            .bg(c.bg)
            .border_t_1()
            .border_color(c.line)
            .text_size(px(12.5))
            .text_color(c.mid)
            .child(div().flex().items_center().gap(px(7.)).child(dot(live, c)).child(text))
            .children(latency.filter(|text| live && text.ends_with("ms")))
            .children(self.title.clone().map(|title| div().flex_1().min_w_0().truncate().text_color(c.low).child(title)))
            .child(div().flex_1())
            .child(
                div()
                    .id("files-here")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .child(icon("folder", 14., c.mid))
                    .child("Dateien hier öffnen")
                    .on_click(cx.listener(|console, _, _, cx| cx.emit(Open(console.target.clone(), Kind::Files)))),
            )
    }
}

impl Render for Console {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if let Some((gate, _)) = &self.gate {
            return div().size_full().child(gate.clone()).into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("grid")
                    .flex_1()
                    .min_h_0()
                    .bg(c.term)
                    .px(px(18.))
                    .py(px(12.))
                    .cursor_text()
                    .track_focus(&self.focus)
                    .key_context("Console")
                    .on_key_down(cx.listener(Self::key))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
                    .on_mouse_move(cx.listener(Self::mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
                    .on_scroll(cx.listener(Self::wheel))
                    .child(paint::Grid(cx.entity())),
            )
            .child(self.foot(&c, cx))
            .into_any_element()
    }
}
