use crate::place::{Done, Explain, own, system};
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use vibebird_remote::{Extra, HostKey, Meeting, STAGE_PORT, answer};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::core::{PCWSTR, w};

const PULSE: Duration = Duration::from_secs(2);
const BUSY: PCWSTR = w!("Global\\VibeBirdBesuch");

fn mark() -> PathBuf {
    own().join("bildschirm.an")
}

pub fn is_allowed() -> bool {
    mark().exists()
}

pub fn allow(on: bool) -> Done {
    if on {
        return std::fs::write(mark(), "").explain("Bildschirm");
    }
    if is_allowed() { std::fs::remove_file(mark()).explain("Bildschirm") } else { Ok(()) }
}

pub fn private() -> PathBuf {
    system("config").join("systemprofile").join("AppData").join("Local").join("VibeBird")
}

pub fn is_busy() -> bool {
    let found = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, BUSY) };
    found.map(|event| unsafe { CloseHandle(event) }).is_ok()
}

struct Visit(HANDLE);

impl Drop for Visit {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

unsafe impl Send for Visit {}

#[cfg(not(feature = "trial"))]
async fn look(net: &vibebird_link::NetBird) -> Option<(Option<IpAddr>, HashSet<IpAddr>)> {
    let now = net.overview().await.ok()?;
    let own = now.address.split('/').next().and_then(|address| address.parse().ok());
    Some((own, now.devices.iter().filter_map(|device| device.address.parse().ok()).collect()))
}

#[cfg(feature = "trial")]
async fn look(_: &vibebird_link::NetBird) -> Option<(Option<IpAddr>, HashSet<IpAddr>)> {
    let here = IpAddr::from([127, 0, 0, 1]);
    Some((Some(here), HashSet::from([here])))
}

pub fn run() -> Done {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let key = HostKey::load(&private().join("host.key")).explain("Schlüssel")?;
    #[cfg(feature = "trial")]
    std::thread::spawn(|| vibebird_screen::host::proof::run(&own()));
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().explain("Laufzeit")?;
    runtime.block_on(async move {
        let net = vibebird_link::NetBird::new();
        let welcome: Arc<RwLock<HashSet<IpAddr>>> = Arc::default();
        let show = |Meeting { stream, own, peer, visit }| {
            tokio::spawn(async move { (vibebird_screen::host::serve(stream, own, peer).await, visit) });
        };
        let extra = Extra::new(show).only_screen();
        let mut open: Option<(IpAddr, tokio::task::JoinHandle<()>)> = None;
        let mut visit = None;
        loop {
            if let Some((own, guests)) = look(&net).await {
                *welcome.write().unwrap() = guests;
                if open.as_ref().map(|(address, _)| *address) != own {
                    if let Some((_, answering)) = open.take() {
                        answering.abort();
                    }
                    let (allowed, extra, key) = (welcome.clone(), extra.clone(), key.clone());
                    open = own.map(|own| {
                        let address = SocketAddr::new(own, STAGE_PORT);
                        (own, tokio::spawn(answer(address, key, move |from| allowed.read().unwrap().contains(&from), extra)))
                    });
                }
            }
            visit = match (extra.is_busy(), visit.take()) {
                (false, _) => None,
                (true, None) => unsafe { CreateEventW(None, true, false, BUSY) }.ok().map(Visit),
                (true, there) => there,
            };
            tokio::time::sleep(PULSE).await;
        }
    })
}
