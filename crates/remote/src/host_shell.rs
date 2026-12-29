use crate::host::Visit;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use russh::ChannelId;
use russh::server::Handle;
use std::io::{Error, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use tokio::runtime::Handle as Runtime;

pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    typing: Sender<Vec<u8>>,
    visit: Arc<Mutex<Option<Visit>>>,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.killer.kill();
        self.visit.lock().unwrap().take();
    }
}

impl Terminal {
    pub fn open(size: (u16, u16), id: ChannelId, guest: Handle, visit: Option<Visit>) -> std::io::Result<Self> {
        let pair = native_pty_system().openpty(measure(size)).map_err(Error::other)?;
        let mut child = pair.slave.spawn_command(shell()).map_err(Error::other)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(Error::other)?;
        let mut writer = pair.master.take_writer().map_err(Error::other)?;
        let killer = child.clone_killer();
        let visit = Arc::new(Mutex::new(visit));
        let ending = visit.clone();
        let (typing, typed) = channel::<Vec<u8>>();
        thread::spawn(move || {
            while let Ok(data) = typed.recv() {
                if writer.write_all(&data).and_then(|()| writer.flush()).is_err() {
                    break;
                }
            }
        });
        let runtime = Runtime::current();
        let (output, waiting) = (runtime.clone(), guest.clone());
        thread::spawn(move || {
            let mut data = [0u8; 32 * 1024];
            while let Ok(count) = reader.read(&mut data) {
                if count == 0 || output.block_on(waiting.data(id, data[..count].to_vec())).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            let code = child.wait().map(|status| status.exit_code()).unwrap_or(1);
            runtime.block_on(async {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                let _ = guest.exit_status_request(id, code).await;
                let _ = guest.close(id).await;
            });
            ending.lock().unwrap().take();
        });
        Ok(Self { master: pair.master, killer, typing, visit })
    }

    pub fn send(&self, data: Vec<u8>) {
        let _ = self.typing.send(data);
    }

    pub fn resize(&self, size: (u16, u16)) {
        let _ = self.master.resize(measure(size));
    }
}

fn measure((cols, rows): (u16, u16)) -> PtySize {
    PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }
}

fn shell() -> CommandBuilder {
    let program = if cfg!(windows) { windows_shell() } else { std::env::var_os("SHELL").map_or("/bin/sh".into(), PathBuf::from) };
    let mut command = CommandBuilder::new(program);
    if cfg!(windows) {
        command.arg("-NoLogo");
    } else {
        command.arg("-l");
        command.env("TERM", "xterm-256color");
    }
    if let Some(home) = dirs::home_dir() {
        command.cwd(home);
    }
    command
}

fn windows_shell() -> PathBuf {
    let modern = PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
    if modern.is_file() { modern } else { "powershell.exe".into() }
}
