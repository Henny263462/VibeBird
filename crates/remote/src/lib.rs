#[cfg_attr(target_os = "ios", allow(dead_code))]
mod about;
#[cfg(not(target_os = "ios"))]
mod busy;
mod copy;
mod desk;
mod door;
mod files;
mod freight;
#[cfg(not(target_os = "ios"))]
mod host;
#[cfg(not(target_os = "ios"))]
mod host_desk;
#[cfg(not(target_os = "ios"))]
mod host_door;
#[cfg(not(target_os = "ios"))]
mod host_files;
#[cfg(not(target_os = "ios"))]
mod host_mail;
#[cfg(not(target_os = "ios"))]
mod host_shell;
#[cfg(not(target_os = "ios"))]
mod kept;
mod parcel;
#[cfg(not(target_os = "ios"))]
mod past;
#[cfg_attr(target_os = "ios", allow(dead_code))]
mod roster;
mod send;
mod session;
mod shell;

pub use about::About;
pub use copy::{Progress, copy};
pub use desk::{Deed, Lan};
pub use door::{Kind, knock};
pub use files::{Entry, Place};
#[cfg(not(target_os = "ios"))]
pub use host::{Extra, HostKey, Meeting, serve};
#[cfg(not(target_os = "ios"))]
pub use host_desk::{Power, call};
#[cfg(not(target_os = "ios"))]
pub use host_door::answer;
#[cfg(not(target_os = "ios"))]
pub use host_mail::{Came, Mail};
#[cfg(not(target_os = "ios"))]
pub use kept::Shells;
pub use parcel::{Packed, Parcel, Piece};
pub use roster::Peer;
pub use send::Mailbox;
pub use session::{Access, Session};
pub use shell::{End, Output, Running, Shell};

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
