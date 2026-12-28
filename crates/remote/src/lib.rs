mod about;
mod copy;
mod door;
mod files;
mod host;
mod host_files;
mod host_shell;
mod session;
mod shell;

pub use about::About;
pub use copy::{Progress, copy};
pub use door::{Kind, answer, knock};
pub use files::{Entry, Place};
pub use host::{Extra, HostKey, Meeting, serve};
pub use session::{Access, Session};
pub use shell::Shell;

pub const HOST_PORT: u16 = 22622;
pub const STAGE_PORT: u16 = 22623;
pub const HOST_USER: &str = "vibebird";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Ssh(#[from] russh::Error),
    #[error("{0}")]
    Files(#[from] russh_sftp::client::error::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("Die Anmeldung wurde abgelehnt.")]
    Denied,
    #[error("Das Gerät hat eine andere Kennung als beim letzten Mal.")]
    Changed { found: String },
    #[error("Das Gerät antwortet nicht.")]
    Silent,
    #[error("Auf dem anderen Gerät läuft eine ältere Version von VibeBird. Installiere dort die neue.")]
    Old,
    #[error("Abgebrochen.")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
