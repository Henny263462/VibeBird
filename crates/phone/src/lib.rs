mod desk;
mod door;
mod files;
mod keys;
mod look;
mod post;
mod screen;
mod shell;
mod speech;
mod video;
mod words;

pub use desk::{Deed, Lan, Running};
pub use door::{Door, Target};
pub use files::{Files, Item, Load, Spot};
pub use look::{Found, Peer, look, netbird_address};
pub use post::{Letter, Post};
pub use screen::{Screen, ScreenWatcher};
pub use speech::{speak, spoken};
pub use shell::{Ending, Shell, ShellWatcher};
pub use video::Frame;
pub use words::{Arrow, Kind, Monitor, News, Trouble, Wish};

uniffi::setup_scaffolding!();
