use crate::place::{Done, Explain, note};
use crate::renew::renew;
use crate::update::update;
use crate::{launch, stage};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::System::Services::{
    RegisterServiceCtrlHandlerW, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING,
    SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_HANDLE, SERVICE_STOPPED, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
    SetServiceStatus, StartServiceCtrlDispatcherW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::{PWSTR, w};

const FIRST: Duration = Duration::from_secs(45);
const SOON: Duration = Duration::from_secs(10 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);
const NIGHT: std::ops::RangeInclusive<u16> = 3..=5;

static BELL: OnceLock<Sender<()>> = OnceLock::new();
static STOPPED: AtomicBool = AtomicBool::new(false);

pub fn run() -> Done {
    let table = [
        SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(w!("VibeBird").as_ptr().cast_mut()), lpServiceProc: Some(main) },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }.explain("Dienst")
}

unsafe extern "system" fn main(_: u32, _: *mut PWSTR) {
    let (bell, rung) = channel();
    let _ = BELL.set(bell);
    let Ok(handle) = (unsafe { RegisterServiceCtrlHandlerW(w!("VibeBird"), Some(called)) }) else { return };
    report(handle, SERVICE_RUNNING);
    let screen = std::thread::spawn(|| launch::keep(|| STOPPED.load(Ordering::Relaxed)));
    keep(&rung);
    STOPPED.store(true, Ordering::Relaxed);
    let _ = screen.join();
    report(handle, SERVICE_STOPPED);
}

unsafe extern "system" fn called(what: u32) {
    if matches!(what, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN)
        && let Some(bell) = BELL.get()
    {
        let _ = bell.send(());
    }
}

fn report(handle: SERVICE_STATUS_HANDLE, state: SERVICE_STATUS_CURRENT_STATE) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
        ..Default::default()
    };
    let _ = unsafe { SetServiceStatus(handle, &status) };
}

fn keep(rung: &Receiver<()>) {
    let (mut wait, mut first) = (FIRST, true);
    while rung.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
        if stage::is_busy() {
            wait = SOON;
            continue;
        }
        let hour = unsafe { GetLocalTime() }.wHour;
        if (first || NIGHT.contains(&hour))
            && let Err(problem) = update()
        {
            note(&problem);
        }
        match renew() {
            Ok(true) => std::process::exit(0),
            Ok(false) => {}
            Err(problem) => note(&problem),
        }
        (wait, first) = (HOUR, false);
    }
}
