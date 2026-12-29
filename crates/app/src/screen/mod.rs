mod bar;
mod frame;
mod side;

use vibebird_speech::{heard, say};
use crate::device::Target;
use crate::hub::hub;
use crate::saved::View;
use crate::ui::gate::{Gate, Opened};
use frame::Frame;
use gpui::{Context, Entity, Subscription, Task, Window, prelude::*};
use std::net::IpAddr;
use std::time::Duration;
use vibebird_remote::Session;
use vibebird_screen::view::{Event, Stats, Viewer};
use vibebird_screen::words::{Mode, Monitor, Wish};

const TRIES: u32 = 12;
pub const ANY: u32 = u32::MAX;

enum State {
    Gate(Entity<Gate>, #[allow(dead_code)] Subscription),
    Opening,
    Live,
    Lost(String),
}

pub struct Screen {
    pub(crate) target: Target,
    state: State,
    alone: bool,
    monitor: u32,
    monitors: Vec<Monitor>,
    view: View,
    viewer: Option<Viewer>,
    frame: Frame,
    stats: Stats,
    about: String,
    trouble: Option<String>,
    options: bool,
    edge: bool,
    tries: u32,
    work: Option<Task<()>>,
    _watch: Subscription,
}

impl Screen {
    pub fn new(mut target: Target, monitor: u32, alone: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe_window_activation(window, |screen, window, _| {
            if window.is_window_active() {
                screen.frame.focus();
            }
        });
        let view = hub(cx).read(cx).saved.views.get(&target.address).cloned().unwrap_or_default();
        target.stage = target.deep;
        let mut screen = Self {
            target,
            state: State::Opening,
            alone,
            monitor,
            monitors: Vec::new(),
            view,
            viewer: None,
            frame: Frame::default(),
            stats: Stats::default(),
            about: String::new(),
            trouble: None,
            options: false,
            edge: false,
            tries: 0,
            work: None,
            _watch: watch,
        };
        screen.knock(window, cx);
        screen
    }

    pub fn part(&mut self, cx: &mut Context<Self>) {
        self.frame.detach();
        self.viewer = None;
        self.work = None;
        self.state = State::Lost(say("NetBird ist getrennt.").into());
        cx.notify();
    }

    pub fn renew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if hub(cx).update(cx, |hub, cx| hub.wake(cx)) {
            return;
        }
        self.tries = 0;
        self.work = None;
        self.knock(window, cx);
    }

    fn knock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gate = cx.new(|cx| Gate::new(self.target.clone(), window, cx));
        let opened = cx.subscribe_in(&gate, window, |screen, _, Opened(session): &Opened, window, cx| screen.begin(session.clone(), window, cx));
        self.state = State::Gate(gate, opened);
        cx.notify();
    }

    fn begin(&mut self, session: Session, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::Opening;
        self.trouble = None;
        self.about.clear();
        cx.notify();
        let (address, wish, monitor) = (self.target.place(), self.view.wish, self.monitor);
        let opening = hub(cx).read(cx).runtime.spawn(async move {
            let peer: IpAddr = address.parse().map_err(|_| say("Unbekannte Adresse").to_string())?;
            let stream = session.screen().await.map_err(|error| heard(&error.to_string()))?;
            vibebird_screen::view::open(stream, peer, wish, monitor).await.map_err(|error| heard(&error.to_string()))
        });
        self.work = Some(cx.spawn_in(window, async move |this, cx| {
            let opened = opening.await.map_err(|error| heard(&error.to_string())).flatten();
            let mut events = match opened {
                Ok((viewer, events)) => {
                    let live = this.update_in(cx, |screen, window, cx| {
                        viewer.grab_keys(screen.view.grab);
                        viewer.watch_only(screen.view.watch);
                        screen.frame.attach(&viewer, window);
                        screen.viewer = Some(viewer);
                        screen.state = State::Live;
                        cx.notify();
                    });
                    if live.is_err() {
                        return;
                    }
                    events
                }
                Err(problem) => {
                    let _ = this.update_in(cx, |screen, window, cx| screen.lose(problem, window, cx));
                    return;
                }
            };
            while let Some(event) = events.recv().await {
                if this.update_in(cx, |screen, window, cx| screen.hear(event, window, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    fn hear(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Monitors(monitors) => self.monitors = monitors,
            Event::Picture { codec, width, height, monitor, .. } => {
                self.monitor = monitor;
                self.tries = 0;
                self.about = format!("{} · {width} × {height}", codec.name());
            }
            Event::Trouble(trouble) => self.trouble = trouble.map(|text| heard(&text)),
            Event::Stats(stats) => self.stats = stats,
            Event::Edge(near) if self.edge != near && window.is_fullscreen() => self.edge = near,
            Event::Edge(_) => return,
            Event::Full => self.full(window, cx),
            Event::Closed(reason) => {
                let reason = reason.map(|text| heard(&text)).unwrap_or_else(|| say("Die Verbindung wurde beendet.").into());
                self.lose(reason, window, cx);
            }
        }
        cx.notify();
    }

    fn lose(&mut self, reason: String, window: &mut Window, cx: &mut Context<Self>) {
        let was_live = self.viewer.is_some() || self.tries > 0;
        self.frame.detach();
        self.viewer = None;
        self.state = State::Lost(reason);
        cx.notify();
        if !was_live || self.tries >= TRIES {
            return;
        }
        self.tries += 1;
        self.work = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let Ok(connecting) = this.update(cx, |screen, cx| hub(cx).update(cx, |hub, cx| hub.connect(screen.target.clone(), None, None, cx)))
            else {
                return;
            };
            let opened = connecting.await;
            let _ = this.update_in(cx, |screen, window, cx| match opened {
                Ok(session) => screen.begin(session, window, cx),
                Err(_) => {
                    screen.target.stage = screen.target.deep && !screen.target.stage;
                    screen.lose(say("Die Verbindung ist weg.").into(), window, cx);
                }
            });
        }));
    }

    fn change(&mut self, change: impl FnOnce(&mut Wish), cx: &mut Context<Self>) {
        change(&mut self.view.wish);
        if let Some(viewer) = &self.viewer {
            viewer.wish(self.view.wish);
        }
        self.remember(cx);
    }

    fn remember(&mut self, cx: &mut Context<Self>) {
        let (address, view) = (self.target.address.clone(), self.view.clone());
        hub(cx).update(cx, |hub, _| {
            hub.saved.views.insert(address, view);
            hub.saved.store();
        });
        cx.notify();
    }

    fn play(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.change(
            |wish| {
                wish.mode = mode;
                wish.frames = if mode == Mode::Game { 120 } else { 60 };
            },
            cx,
        );
        self.frame.focus();
    }

    fn switch(&mut self, monitor: u32, cx: &mut Context<Self>) {
        self.monitor = monitor;
        if let Some(viewer) = &self.viewer {
            viewer.monitor(monitor);
        }
        self.frame.focus();
        cx.notify();
    }

    pub fn full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edge = false;
        window.toggle_fullscreen();
        self.frame.focus();
        cx.notify();
    }

    pub fn show(&self) {
        self.frame.focus();
    }

    pub fn hide(&self) {
        self.frame.hide();
    }

    pub fn is_live(&self) -> bool {
        self.viewer.is_some()
    }
}
