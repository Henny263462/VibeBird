pub mod acts;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod cursor;
#[cfg(windows)]
mod desk;
pub mod ears;
#[cfg(windows)]
mod keys;
#[cfg(windows)]
pub mod pane;
#[cfg(windows)]
mod show;
pub mod wire;

#[cfg(windows)]
pub(crate) use desk::{Place, Shared};
#[cfg(windows)]
pub use desk::{Viewer, open};
pub use wire::{Event, Stats};
