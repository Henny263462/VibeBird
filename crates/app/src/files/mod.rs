mod edit;
mod half;
mod keys;
mod kind;
mod menu;
mod moves;
mod route;
mod text;
mod view;

pub use kind::symbol;
pub use text::bytes;

use vibebird_speech::{fill, heard, say};
use crate::device::Target;
use crate::hub::hub;
use crate::theme::colors;
use crate::ui::gate::{Gate, Opened};
use gpui::{Context, Entity, Subscription, Window, div, prelude::*};
use half::{Dragged, Dropped, Half};
use moves::{Finished, Job, Moves};
use vibebird_remote::{Place, Session};

pub struct Files {
    pub(crate) target: Target,
    gate: Option<(Entity<Gate>, Subscription)>,
    parted: bool,
    left: Entity<Half>,
    right: Entity<Half>,
    moves: Entity<Moves>,
    _watch: Vec<Subscription>,
}

impl Files {
    pub fn new(target: Target, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let left = cx.new(|cx| Half::new(say("Dieses Gerät"), "home", cx));
        let right = cx.new(|cx| Half::new(target.name.clone(), target.icon(), cx));
        let moves = cx.new(|_| Moves::default());
        let watch = vec![
            cx.subscribe(&left, Self::dropped),
            cx.subscribe(&right, Self::dropped),
            cx.subscribe(&moves, |files, _, _: &Finished, cx| files.refresh(cx)),
        ];
        left.update(cx, |half, cx| half.settle(Place::Here, cx));
        let mut files = Self { target, gate: None, parted: false, left, right, moves, _watch: watch };
        files.knock(window, cx);
        files
    }

    pub fn is_live(&self) -> bool {
        self.gate.is_none() && !self.parted
    }

    pub fn part(&mut self, cx: &mut Context<Self>) {
        self.parted = true;
        self.right.update(cx, |half, cx| half.fail(say("Getrennt."), cx));
    }

    pub fn knock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gate = cx.new(|cx| Gate::new(self.target.clone(), window, cx));
        let opened = cx.subscribe(&gate, |files, _, Opened(session): &Opened, cx| files.begin(session.clone(), cx));
        self.gate = Some((gate, opened));
        cx.notify();
    }

    fn begin(&mut self, session: Session, cx: &mut Context<Self>) {
        self.gate = None;
        self.parted = false;
        cx.notify();
        let opening = hub(cx).read(cx).runtime.spawn(async move { Place::remote(&session).await });
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            let _ = this.update(cx, |files, cx| {
                files.right.update(cx, |half, cx| match opened {
                    Ok(Ok(place)) => half.settle(place, cx),
                    Ok(Err(error)) => half.fail(&fill("Dieses Gerät gibt keine Dateien frei: {}", &[&heard(&error.to_string())]), cx),
                    Err(error) => half.fail(&error.to_string(), cx),
                })
            });
        })
        .detach();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        for half in [&self.left, &self.right] {
            half.update(cx, |half, cx| half.refresh(cx));
        }
    }

    fn dropped(&mut self, half: Entity<Half>, event: &Dropped, cx: &mut Context<Self>) {
        let Some(to) = half.read(cx).place.clone() else { return };
        match event {
            Dropped::Files { dragged, folder } if dragged.place.is_here() == to.is_here() => self.shift(dragged.clone(), folder.clone(), cx),
            Dropped::Files { dragged, folder } => self.bring(dragged, to, folder, cx),
            Dropped::Send(dragged) => {
                let other = if half == self.left { &self.right } else { &self.left };
                let (place, folder) = (other.read(cx).place.clone(), other.read(cx).folder.clone());
                if let Some(place) = place {
                    self.bring(dragged, place, &folder, cx);
                }
            }
            Dropped::Outside { paths, folder } => {
                let jobs: Vec<Job> = paths
                    .iter()
                    .filter_map(|path| {
                        let name = path.file_name()?.to_string_lossy().into_owned();
                        Some(Job { from: Place::Here, source: path.to_string_lossy().into_owned(), to: to.clone(), folder: folder.clone(), name })
                    })
                    .filter(|job| !(job.to.is_here() && job.to.join(&job.folder, &job.name) == job.source))
                    .collect();
                self.moves.update(cx, |moves, cx| moves.add(jobs, cx));
            }
        }
    }

    fn bring(&mut self, dragged: &Dragged, to: Place, folder: &str, cx: &mut Context<Self>) {
        let jobs: Vec<Job> = dragged
            .names
            .iter()
            .map(|name| Job {
                from: dragged.place.clone(),
                source: dragged.place.join(&dragged.folder, name),
                to: to.clone(),
                folder: folder.into(),
                name: name.clone(),
            })
            .collect();
        self.moves.update(cx, |moves, cx| moves.add(jobs, cx));
    }

    fn shift(&mut self, dragged: Dragged, folder: String, cx: &mut Context<Self>) {
        if folder == dragged.folder || dragged.names.iter().any(|name| dragged.place.join(&dragged.folder, name) == folder) {
            return;
        }
        let half = if dragged.place.is_here() { self.left.clone() } else { self.right.clone() };
        let working = hub(cx).read(cx).runtime.spawn(async move {
            for name in &dragged.names {
                let target = dragged.place.join(&folder, name);
                if dragged.place.exists(&target).await {
                    return Err(fill("{} gibt es dort schon.", &[&name]));
                }
                dragged.place.rename(&dragged.place.join(&dragged.folder, name), &target).await.map_err(|error| heard(&error.to_string()))?;
            }
            Ok(())
        });
        cx.spawn(async move |_, cx| {
            let worked = working.await;
            half.update(cx, |half, cx| {
                half.refresh(cx);
                if let Ok(Err(error)) = worked {
                    half.fail(&error, cx);
                }
            });
        })
        .detach();
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if let Some((gate, _)) = &self.gate {
            return div().size_full().child(gate.clone()).into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(c.line)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(div().flex_1().min_w_0().child(self.left.clone()))
                    .child(div().flex_1().min_w_0().border_l_1().border_color(c.line).bg(c.panel).child(self.right.clone())),
            )
            .child(self.moves.clone())
            .into_any_element()
    }
}
