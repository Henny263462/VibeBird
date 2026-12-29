use crate::host::Visit;
use crate::host_shell::Terminal;
use russh::ChannelId;
use russh::server::Session;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub use crate::shell::Running;

const ROUND: Duration = Duration::from_secs(600);
const IDLE: Duration = Duration::from_secs(3600);
const LONGEST: Duration = Duration::from_secs(7 * 86_400);
const MOST: usize = 32;

#[derive(Clone, Default)]
pub struct Shells(Arc<Mutex<HashMap<String, Arc<Terminal>>>>);

impl Shells {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Arc<Terminal>>> {
        self.0.lock().unwrap()
    }

    pub fn is_empty(&self) -> bool {
        self.all().values().all(|terminal| terminal.is_over())
    }

    pub fn end_all(&self) {
        self.all().values().for_each(|terminal| terminal.end());
    }

    pub(crate) fn end(&self, id: &str) {
        self.all().get(id).into_iter().for_each(|terminal| terminal.end());
    }

    pub(crate) fn forget(&self, id: &str) {
        let gone = self.all().remove(id);
        drop(gone);
    }

    pub(crate) fn list(&self) -> Vec<Running> {
        let all: Vec<_> = self.all().values().cloned().collect();
        let mut found: Vec<Running> = all.iter().filter(|terminal| !terminal.is_over()).map(|terminal| terminal.about()).collect();
        found.sort_by_key(|running| running.age);
        found
    }

    pub(crate) fn join(
        &self,
        id: Option<String>,
        size: (u16, u16),
        channel: ChannelId,
        visit: Option<Visit>,
        session: &mut Session,
    ) -> Result<Seated, russh::Error> {
        let id = id.unwrap_or_default();
        let known = self.all().get(&id).filter(|terminal| !terminal.is_over()).cloned();
        let again = known.is_some();
        let terminal = match known {
            Some(terminal) => terminal,
            None if !id.is_empty() && self.all().len() >= MOST => return Err(russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::ResourceShortage)),
            None => Terminal::open(id.clone(), size, self.clone())?,
        };
        let round = terminal.sit(channel, visit, again, session)?;
        if !id.is_empty() {
            self.all().insert(id, terminal.clone());
        }
        if again {
            terminal.resize(size);
        }
        Ok(Seated { terminal, round })
    }
}

pub(crate) struct Seated {
    pub terminal: Arc<Terminal>,
    round: u64,
}

impl Drop for Seated {
    fn drop(&mut self) {
        if self.terminal.id.is_empty() {
            return self.terminal.end();
        }
        if self.terminal.leave(self.round) {
            tokio::spawn(watch(self.terminal.clone()));
        }
    }
}

async fn watch(terminal: Arc<Terminal>) {
    loop {
        tokio::time::sleep(ROUND).await;
        let Some(left) = terminal.left().filter(|_| !terminal.is_over()) else { return };
        if left > LONGEST || (left > IDLE && !terminal.is_busy()) {
            return terminal.end();
        }
    }
}
