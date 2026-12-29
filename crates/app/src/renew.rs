use crate::hub::Hub;
use crate::saved;
use gpui::{AsyncApp, Context, WeakEntity};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use vibebird_speech::heard;
use vibebird_update::{SETUP, newest};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FIRST: Duration = Duration::from_secs(20);
const PULSE: Duration = Duration::from_secs(30);
const HOUR: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Default, PartialEq)]
pub enum News {
    #[default]
    Unknown,
    Asking,
    Current,
    Loading(String),
    Ready(String),
    Failed(String),
}

fn folder() -> PathBuf {
    saved::folder().join("Update")
}

fn tried() -> PathBuf {
    folder().join("versucht.txt")
}

pub fn is_installed() -> bool {
    let home = dirs::data_local_dir().unwrap_or_default().join("Programs").join("VibeBird");
    std::env::current_exe().is_ok_and(|program| program.parent() == Some(home.as_path()))
}

impl Hub {
    pub(crate) fn keep_fresh(cx: &mut Context<Self>) {
        if !is_installed() {
            return;
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(FIRST).await;
            let mut asked: Option<Instant> = None;
            loop {
                let alive = this.update(cx, |hub, cx| {
                    if hub.saved.manual_updates {
                        return;
                    }
                    if asked.is_none_or(|asked| asked.elapsed() > HOUR) {
                        asked = Some(Instant::now());
                        hub.look_for_news(cx);
                    } else if cx.windows().is_empty() && !hub.reach.is_busy() && !hub.reach.has_shells() && !hub.post.is_busy() {
                        hub.renew(false, cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
                cx.background_executor().timer(PULSE).await;
            }
        })
        .detach();
    }

    pub fn look_for_news(&mut self, cx: &mut Context<Self>) {
        if matches!(self.news, News::Asking | News::Loading(_)) {
            return;
        }
        self.tell_news(News::Asking, cx);
        let asking = self.runtime.spawn_blocking(newest);
        let runtime = self.runtime.clone();
        cx.spawn(async move |this, cx| {
            let release = match asking.await {
                Ok(Ok(release)) => release,
                Ok(Err(reason)) => return this.update(cx, |hub, cx| hub.tell_news(News::Failed(heard(&reason)), cx)),
                Err(error) => return this.update(cx, |hub, cx| hub.tell_news(News::Failed(heard(&error.to_string())), cx)),
            };
            if !release.is_newer_than(VERSION) {
                let _ = std::fs::remove_dir_all(folder());
                return this.update(cx, |hub, cx| hub.tell_news(News::Current, cx));
            }
            let version = release.version.clone();
            this.update(cx, |hub, cx| hub.tell_news(News::Loading(version.clone()), cx))?;
            let loaded = runtime.spawn_blocking(move || release.fetch(SETUP, &folder().join(SETUP))).await;
            this.update(cx, |hub, cx| match loaded {
                Ok(Ok(())) => hub.tell_news(News::Ready(version), cx),
                Ok(Err(reason)) => hub.tell_news(News::Failed(heard(&reason)), cx),
                Err(error) => hub.tell_news(News::Failed(heard(&error.to_string())), cx),
            })
        })
        .detach();
    }

    fn tell_news(&mut self, news: News, cx: &mut Context<Self>) {
        self.news = news;
        cx.notify();
    }

    pub fn renew(&mut self, asked: bool, cx: &mut Context<Self>) {
        let News::Ready(version) = &self.news else { return };
        if !asked && std::fs::read_to_string(tried()).is_ok_and(|before| before == *version) {
            return;
        }
        let _ = std::fs::write(tried(), version);
        let mut setup = Command::new(folder().join(SETUP));
        setup.args(["--quiet", "--start"]);
        if asked {
            setup.arg("--shown");
        }
        match setup.spawn() {
            Ok(_) => cx.quit(),
            Err(error) => self.tell_news(News::Failed(heard(&error.to_string())), cx),
        }
    }
}
