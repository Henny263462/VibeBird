mod boxes;
mod find;
mod foot;
mod keys;
mod lasting;
mod links;
mod mouse;
mod paint;
mod palette;
mod screen;
mod style;
mod typing;

use crate::device::Target;
use crate::hub::hub;
use crate::saved::Pen;
use crate::theme::colors;
use crate::ui::devices::Open;
use crate::ui::gate::{Gate, Opened};
use alacritty_terminal::event::Event;
use gpui::{
    Bounds, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, ModifiersChangedEvent, MouseButton, Pixels, Subscription, Window, div,
    prelude::*, px, rgb,
};
use screen::{Screen, Size};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Receiver;
use vibebird_remote::{Output, Session, Shell};
use vibebird_speech::heard;

pub use lasting::is_open;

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
    row: Pixels,
    pen: Pen,
    find: Option<find::Find>,
    link: Option<links::Link>,
    styling: bool,
    styled: Option<Instant>,
    sliding: bool,
    selecting: bool,
    pressed: Option<MouseButton>,
    last_cell: (usize, usize),
    turned: f32,
    round: u64,
    name: lasting::Name,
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
            row: px(20.),
            pen: Pen::default(),
            find: None,
            link: None,
            styling: false,
            styled: None,
            sliding: false,
            selecting: false,
            pressed: None,
            last_cell: (0, 0),
            turned: 0.,
            round: 0,
            name: lasting::Name::new(hub(cx).update(cx, |hub, _| hub.resume.take())),
        };
        console.knock(window, cx);
        console
    }

    pub fn is_live(&self) -> bool {
        self.shell.is_some()
    }

    pub fn part(&mut self, cx: &mut Context<Self>) {
        self.shell = None;
        self.round += 1;
        cx.notify();
    }

    pub fn knock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let id = if self.target.vibebird { self.name.0.clone() } else { String::new() };
        let opening = hub.runtime.spawn(async move { Shell::open(&session, &id, size.columns as u32, size.rows as u32).await });
        cx.spawn_in(window, async move |this, cx| {
            let opened = opening.await;
            let _ = this.update_in(cx, |console, window, cx| {
                console.gate = None;
                match opened {
                    Ok(Ok((shell, output))) => {
                        shell.resize(console.screen.size.columns as u32, console.screen.size.rows as u32);
                        console.shell = Some(shell);
                        window.focus(&console.focus, cx);
                        console.listen(output, window, cx);
                    }
                    Ok(Err(error)) => console.say(&heard(&error.to_string())),
                    Err(error) => console.say(&heard(&error.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn listen(&mut self, mut output: Receiver<Output>, window: &mut Window, cx: &mut Context<Self>) {
        self.round += 1;
        let round = self.round;
        cx.spawn_in(window, async move |this, cx| {
            let mut next = None;
            while let Some(shown) = match next.take() {
                Some(shown) => Some(shown),
                None => output.recv().await,
            } {
                let mut data = match shown {
                    Output::Fresh(data) => data,
                    Output::Past { columns, rows, data } => {
                        let _ = this.update(cx, |console, cx| if console.round == round { console.replay(columns, rows, &data, cx) });
                        continue;
                    }
                };
                while data.len() < BATCH && next.is_none() {
                    match output.try_recv() {
                        Ok(Output::Fresh(more)) => data.extend(more),
                        Ok(past) => next = Some(past),
                        Err(_) => break,
                    }
                }
                let shown = this.update(cx, |console, cx| {
                    let current = console.round == round;
                    if current {
                        console.show(&data, cx);
                    }
                    current
                });
                if !shown.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(1)).await;
            }
            let _ = this.update_in(cx, |console, window, cx| {
                if console.round == round {
                    console.ended(window, cx);
                }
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
                    let found = palette::answer(index, self.screen.term.colors(), palette::theme(&self.pen, &colors(cx)));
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

    fn fit(&mut self, size: Size, bounds: Bounds<Pixels>, cell: Pixels, row: Pixels) {
        self.bounds = bounds;
        self.row = row;
        self.cell = cell;
        if self.screen.size != size {
            self.screen.resize(size);
            if let Some(shell) = &self.shell {
                shell.resize(size.columns as u32, size.rows as u32);
            }
        }
    }
}

impl Render for Console {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let pen = hub(cx).read(cx).saved.pen.clone();
        self.screen.shape(pen.bar);
        self.pen = pen;
        let theme = palette::theme(&self.pen, &c);
        if let Some((gate, _)) = &self.gate {
            return div().size_full().child(gate.clone()).into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id("grid")
                            .size_full()
                            .bg(rgb(theme.back))
                            .px(px(18.))
                            .py(px(12.))
                            .map(|grid| if self.link.is_some() { grid.cursor_pointer() } else { grid.cursor_text() })
                            .track_focus(&self.focus)
                            .key_context("Console")
                            .on_key_down(cx.listener(Self::key))
                            .on_modifiers_changed(cx.listener(|console, event: &ModifiersChangedEvent, _, cx| {
                                if !event.modifiers.control && console.link.take().is_some() {
                                    cx.notify();
                                }
                            }))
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
                    .children(self.latest(&c, cx))
                    .children(self.finder(&c, cx))
                    .children(self.styles(&c, cx)),
            )
            .child(self.foot(&c, cx))
            .into_any_element()
    }
}
