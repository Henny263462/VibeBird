use crate::words::Trouble;
use std::sync::Arc;
use vibebird_remote::{End, Output, Session};

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum Ending {
    Cut,
    Over,
    Taken,
}

impl From<End> for Ending {
    fn from(end: End) -> Self {
        match end {
            End::Cut => Self::Cut,
            End::Over => Self::Over,
            End::Taken => Self::Taken,
        }
    }
}

#[uniffi::export(with_foreign)]
pub trait ShellWatcher: Send + Sync {
    fn past(&self, columns: u32, rows: u32, data: Vec<u8>);
    fn output(&self, data: Vec<u8>);
    fn ended(&self, how: Ending);
}

#[derive(uniffi::Object)]
pub struct Shell(vibebird_remote::Shell);

impl Shell {
    pub(crate) async fn open(session: &Session, id: &str, size: (u32, u32), watcher: Arc<dyn ShellWatcher>) -> Result<Arc<Self>, Trouble> {
        let (shell, mut output) = vibebird_remote::Shell::open(session, id, size.0.max(1), size.1.max(1)).await?;
        let ending = shell.clone();
        tokio::spawn(async move {
            let mut next = None;
            loop {
                let Some(shown) = (match next.take() {
                    Some(shown) => Some(shown),
                    None => output.recv().await,
                }) else {
                    break;
                };
                match shown {
                    Output::Past { columns, rows, data } => watcher.past(columns, rows, data),
                    Output::Fresh(mut data) => {
                        while data.len() < 64 * 1024 {
                            match output.try_recv() {
                                Ok(Output::Fresh(more)) => data.extend(more),
                                Ok(past) => {
                                    next = Some(past);
                                    break;
                                }
                                Err(_) => break,
                            }
                        }
                        watcher.output(data);
                    }
                }
            }
            watcher.ended(ending.end().into());
        });
        Ok(Arc::new(Self(shell)))
    }
}

#[uniffi::export]
impl Shell {
    pub fn send(&self, data: Vec<u8>) {
        self.0.send(data);
    }

    pub fn resize(&self, columns: u32, rows: u32) {
        self.0.resize(columns.max(1), rows.max(1));
    }

    pub fn finish(&self) {
        self.0.finish();
    }
}
