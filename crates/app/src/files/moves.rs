use vibebird_speech::{fill, heard, say};
use super::text;
use crate::hub::hub;
use crate::theme::{Colors, colors};
use crate::ui::widgets::{icon, quiet_button, small_icon};
use gpui::{Context, Div, EventEmitter, Window, div, prelude::*, px, relative};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use vibebird_remote::{Error, Place, Progress, copy};

#[derive(Clone)]
pub struct Job {
    pub from: Place,
    pub source: String,
    pub to: Place,
    pub folder: String,
    pub name: String,
}

struct Active {
    job: Job,
    progress: Arc<Progress>,
    since: Instant,
}

pub struct Finished;

#[derive(Default)]
pub struct Moves {
    waiting: VecDeque<Job>,
    active: Option<Active>,
    question: Option<Job>,
    problem: Option<String>,
}

impl EventEmitter<Finished> for Moves {}

impl Moves {
    pub fn add(&mut self, jobs: impl IntoIterator<Item = Job>, cx: &mut Context<Self>) {
        self.waiting.extend(jobs);
        self.problem = None;
        self.next(cx);
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.active.is_some() || self.question.is_some() {
            return;
        }
        if let Some(job) = self.waiting.pop_front() {
            self.run(job, false, cx);
        }
    }

    fn run(&mut self, job: Job, replace: bool, cx: &mut Context<Self>) {
        let progress = Arc::new(Progress::default());
        self.active = Some(Active { job: job.clone(), progress: progress.clone(), since: Instant::now() });
        let (task, doubt) = (job.clone(), job);
        let working = hub(cx).read(cx).runtime.spawn(async move {
            let target = task.to.join(&task.folder, &task.name);
            if !replace && task.to.exists(&target).await {
                return Ok(false);
            }
            copy(&task.from, &task.source, &task.to, &target, &progress).await.map(|()| true)
        });
        cx.spawn(async move |this, cx| {
            let worked = working.await;
            let _ = this.update(cx, |moves, cx| {
                moves.active = None;
                match worked {
                    Ok(Ok(true)) => cx.emit(Finished),
                    Ok(Ok(false)) => moves.question = Some(doubt),
                    Ok(Err(Error::Cancelled)) => cx.emit(Finished),
                    Ok(Err(error)) => moves.problem = Some(fill("{} ging nicht: {}", &[&doubt.name, &heard(&error.to_string())])),
                    Err(error) => moves.problem = Some(heard(&error.to_string())),
                }
                moves.next(cx);
            });
        })
        .detach();
        self.tick(cx);
    }

    fn tick(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let running = this.update(cx, |moves, cx| {
                    cx.notify();
                    moves.active.is_some()
                });
                if !running.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.waiting.clear();
        if let Some(active) = &self.active {
            active.progress.cancelled.store(true, Relaxed);
        }
        cx.notify();
    }

    fn decide(&mut self, replace: bool, cx: &mut Context<Self>) {
        match self.question.take() {
            Some(job) if replace => self.run(job, true, cx),
            _ => self.next(cx),
        }
        cx.notify();
    }

    fn progress(&self, active: &Active, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (done, total) = (active.progress.done.load(Relaxed), active.progress.total.load(Relaxed));
        let part = if total == 0 { 0. } else { (done as f32 / total as f32).min(1.) };
        let passed = active.since.elapsed();
        let mut state = fill("{} von {}", &[&text::bytes(done), &text::bytes(total)]);
        if passed > Duration::from_secs(1) && done > 0 && total > done {
            state += &format!(", {}", text::rest(passed.mul_f64((total - done) as f64 / done as f64)));
        }
        if !self.waiting.is_empty() {
            state += &format!(", {}", fill("{} weitere", &[&self.waiting.len()]));
        }
        bar(c)
            .child(icon("send", 18., c.mid))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .mb(px(6.))
                            .flex()
                            .justify_between()
                            .gap(px(20.))
                            .child(div().min_w_0().truncate().child(fill("{} nach {}", &[&active.job.name, &text::last(&active.job.folder)])))
                            .child(div().flex_none().text_color(c.mid).child(state)),
                    )
                    .child(div().h(px(4.)).rounded_full().bg(c.track).child(div().h_full().rounded_full().bg(c.main).w(relative(part)))),
            )
            .child(small_icon("cancel", "x", c).on_click(cx.listener(|moves, _, _, cx| moves.cancel(cx))))
    }
}

fn bar(c: &Colors) -> Div {
    div().h(px(58.)).flex_none().flex().items_center().gap(px(16.)).px(px(20.)).border_t_1().border_color(c.line).text_size(px(13.5))
}

impl Render for Moves {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if let Some(job) = &self.question {
            return bar(&c)
                .child(div().flex_1().min_w_0().truncate().child(fill("{} gibt es in {} schon. Ersetzen?", &[&job.name, &text::last(&job.folder)])))
                .child(quiet_button("skip", say("Überspringen"), &c).h(px(36.)).on_click(cx.listener(|moves, _, _, cx| moves.decide(false, cx))))
                .child(quiet_button("replace", say("Ersetzen"), &c).h(px(36.)).on_click(cx.listener(|moves, _, _, cx| moves.decide(true, cx))));
        }
        if let Some(active) = &self.active {
            return self.progress(active, &c, cx);
        }
        match self.problem.clone() {
            Some(problem) => bar(&c).child(div().flex_1().min_w_0().text_color(c.danger).child(problem)).child(
                small_icon("close", "x", &c).on_click(cx.listener(|moves, _, _, cx| {
                    moves.problem = None;
                    cx.notify();
                })),
            ),
            None => div(),
        }
    }
}
