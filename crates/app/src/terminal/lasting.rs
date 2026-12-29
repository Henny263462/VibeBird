use super::Console;
use super::screen::{Screen, Size};
use alacritty_terminal::event::Event;
use gpui::{Context, Window};
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};
use vibebird_remote::End;
use vibebird_speech::say;

static OPEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static COUNT: AtomicU64 = AtomicU64::new(0);

pub struct Name(pub String);

impl Name {
    pub fn new(known: Option<String>) -> Self {
        let fresh = || {
            let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |passed| passed.as_nanos());
            format!("{time:x}-{:x}-{:x}", std::process::id(), COUNT.fetch_add(1, Relaxed))
        };
        let name = known.unwrap_or_else(fresh);
        OPEN.lock().unwrap().insert(name.clone());
        Self(name)
    }
}

impl Drop for Name {
    fn drop(&mut self) {
        OPEN.lock().unwrap().remove(&self.0);
    }
}

pub fn is_open(id: &str) -> bool {
    OPEN.lock().unwrap().contains(id)
}

impl Console {
    pub fn finish(&self) {
        if let Some(shell) = &self.shell {
            shell.finish();
        }
    }

    pub(super) fn replay(&mut self, columns: u32, rows: u32, data: &[u8], cx: &mut Context<Self>) {
        let size = self.screen.size;
        self.screen = Screen::new(Size { columns: (columns as usize).max(2), rows: (rows as usize).max(2) });
        let events = self.screen.feed(data);
        self.answer(events.into_iter().filter(|event| matches!(event, Event::Title(_) | Event::ResetTitle)).collect(), cx);
        self.screen.resize(size);
    }

    pub(super) fn ended(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.shell.take().map_or(End::Over, |shell| shell.end());
        match end {
            End::Cut if self.target.vibebird => self.knock(window, cx),
            End::Taken if self.target.vibebird => self.say(say("Diese Konsole ist jetzt auf einem anderen Gerät offen.")),
            _ => {}
        }
        cx.notify();
    }
}
