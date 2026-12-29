use crate::busy::has_children;
use crate::host::Visit;
use crate::kept::{Running, Shells};
use crate::past::Past;
use crate::shell::{HEAD, Head, PAST};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use russh::ChannelId;
use russh::server::{Handle, Session};
use std::io::{Error, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tokio::runtime::Handle as Runtime;

struct Seat {
    channel: ChannelId,
    guest: Handle,
    _visit: Option<Visit>,
}

struct View {
    past: Option<Past>,
    size: (u16, u16),
    seat: Option<Seat>,
    round: u64,
    left: Option<Instant>,
    over: bool,
}

pub struct Terminal {
    pub id: String,
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    typing: Sender<Vec<u8>>,
    process: Option<u32>,
    begun: Instant,
    view: Arc<Mutex<View>>,
}

impl Terminal {
    pub fn open(id: String, size: (u16, u16), shells: Shells) -> std::io::Result<Arc<Self>> {
        let pair = native_pty_system().openpty(measure(size)).map_err(Error::other)?;
        let mut child = pair.slave.spawn_command(shell()).map_err(Error::other)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(Error::other)?;
        let mut writer = pair.master.take_writer().map_err(Error::other)?;
        let (killer, process) = (child.clone_killer(), child.process_id());
        let past = (!id.is_empty()).then(Past::default);
        let view = Arc::new(Mutex::new(View { past, size, seat: None, round: 0, left: None, over: false }));
        let (typing, typed) = channel::<Vec<u8>>();
        thread::spawn(move || {
            while let Ok(data) = typed.recv() {
                if writer.write_all(&data).and_then(|()| writer.flush()).is_err() {
                    break;
                }
            }
        });
        let (runtime, output, shown) = (Runtime::current(), Runtime::current(), view.clone());
        thread::spawn(move || {
            let mut data = [0u8; 32 * 1024];
            while let Ok(count) = reader.read(&mut data) {
                if count == 0 {
                    break;
                }
                let seat = {
                    let mut view = shown.lock().unwrap();
                    view.past.iter_mut().for_each(|past| past.push(&data[..count]));
                    view.seat.as_ref().map(|seat| (seat.channel, seat.guest.clone()))
                };
                if let Some((channel, guest)) = seat {
                    let _ = output.block_on(guest.data(channel, data[..count].to_vec()));
                }
            }
        });
        let (ending, name) = (view.clone(), id.clone());
        thread::spawn(move || {
            let code = child.wait().map(|status| status.exit_code()).unwrap_or(1);
            thread::sleep(Duration::from_millis(100));
            let seat = {
                let mut view = ending.lock().unwrap();
                view.over = true;
                view.seat.take()
            };
            shells.forget(&name);
            if let Some(seat) = seat {
                runtime.block_on(async {
                    let _ = seat.guest.exit_status_request(seat.channel, code).await;
                    let _ = seat.guest.close(seat.channel).await;
                });
            }
        });
        let (master, killer) = (Mutex::new(pair.master), Mutex::new(killer));
        Ok(Arc::new(Self { id, master, killer, typing, process, begun: Instant::now(), view }))
    }

    fn view(&self) -> MutexGuard<'_, View> {
        self.view.lock().unwrap()
    }

    pub fn sit(&self, channel: ChannelId, visit: Option<Visit>, again: bool, session: &mut Session) -> Result<u64, russh::Error> {
        let mut view = self.view();
        if again {
            let data = view.past.as_ref().map(Past::replay).unwrap_or_default();
            let head = Head { columns: view.size.0.into(), rows: view.size.1.into(), length: data.len() };
            session.extended_data(channel, HEAD, serde_json::to_vec(&head).unwrap_or_default())?;
            session.extended_data(channel, PAST, data)?;
        }
        if let Some(old) = view.seat.replace(Seat { channel, guest: session.handle(), _visit: visit }) {
            tokio::spawn(async move { old.guest.close(old.channel).await });
        }
        view.left = None;
        view.round += 1;
        Ok(view.round)
    }

    pub fn leave(&self, round: u64) -> bool {
        let mut view = self.view();
        if view.round != round || view.over {
            return false;
        }
        view.seat = None;
        view.left = Some(Instant::now());
        true
    }

    pub fn is_over(&self) -> bool {
        self.view().over
    }

    pub fn left(&self) -> Option<Duration> {
        self.view().left.map(|left| left.elapsed())
    }

    pub fn is_busy(&self) -> bool {
        #[cfg(unix)]
        if let Some(leader) = self.master.lock().unwrap().process_group_leader() {
            return self.process != u32::try_from(leader).ok();
        }
        self.process.is_some_and(has_children)
    }

    pub fn about(&self) -> Running {
        let title = self.view().past.as_ref().map(Past::title).unwrap_or_default();
        Running { id: self.id.clone(), title, busy: self.is_busy(), age: self.begun.elapsed().as_secs(), used: self.view().seat.is_some() }
    }

    pub fn end(&self) {
        let _ = self.killer.lock().unwrap().kill();
    }

    pub fn send(&self, data: Vec<u8>) {
        let _ = self.typing.send(data);
    }

    pub fn resize(&self, size: (u16, u16)) {
        self.view().size = size;
        let _ = self.master.lock().unwrap().resize(measure(size));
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
