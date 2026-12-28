use crate::words::Trouble;
use std::sync::Arc;
use vibebird_remote::Session;

#[uniffi::export(with_foreign)]
pub trait ShellWatcher: Send + Sync {
    fn output(&self, data: Vec<u8>);
    fn ended(&self);
}

#[derive(uniffi::Object)]
pub struct Shell(vibebird_remote::Shell);

impl Shell {
    pub(crate) async fn open(session: &Session, columns: u32, rows: u32, watcher: Arc<dyn ShellWatcher>) -> Result<Arc<Self>, Trouble> {
        let (shell, mut output) = vibebird_remote::Shell::open(session, columns.max(1), rows.max(1)).await?;
        tokio::spawn(async move {
            while let Some(mut data) = output.recv().await {
                while data.len() < 64 * 1024
                    && let Ok(more) = output.try_recv()
                {
                    data.extend(more);
                }
                watcher.output(data);
            }
            watcher.ended();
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
}
