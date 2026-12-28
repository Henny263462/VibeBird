use std::io::{Error, ErrorKind, Result};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_millis(50);

#[cfg(windows)]
pub type Wire = tokio::net::windows::named_pipe::NamedPipeClient;

#[cfg(windows)]
const PIPE: &str = r"\\.\pipe\ProtectedPrefix\Administrators\netbird";

#[cfg(windows)]
fn dial() -> Result<Wire> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::IntoRawHandle;
    const READ: u32 = 0x8000_0000;
    const WRITE_DATA: u32 = 0x2;
    const OVERLAPPED: u32 = 0x4000_0000;
    const IDENTIFICATION: u32 = 0x1_0000;
    let mut options = std::fs::OpenOptions::new();
    options.access_mode(READ | WRITE_DATA).custom_flags(OVERLAPPED).security_qos_flags(IDENTIFICATION);
    let file = options.open(PIPE)?;
    unsafe { Wire::from_raw_handle(file.into_raw_handle()) }
}

#[cfg(windows)]
fn busy(error: &Error) -> bool {
    error.raw_os_error() == Some(231)
}

#[cfg(windows)]
pub async fn open() -> Result<Wire> {
    for _ in 0..40 {
        match dial() {
            Err(error) if busy(&error) => tokio::time::sleep(PATIENCE).await,
            other => return other,
        }
    }
    Err(ErrorKind::TimedOut.into())
}

#[cfg(unix)]
pub type Wire = tokio::net::UnixStream;

#[cfg(unix)]
pub async fn open() -> Result<Wire> {
    let opening = Wire::connect("/var/run/netbird.sock");
    tokio::time::timeout(PATIENCE * 40, opening).await.map_err(|_| Error::from(ErrorKind::TimedOut))?
}
