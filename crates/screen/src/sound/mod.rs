#[cfg(windows)]
mod device;
pub mod opus;
#[cfg(windows)]
pub mod play;
#[cfg(windows)]
pub mod record;
pub mod tones;

#[cfg(windows)]
pub(crate) use device::Device;

pub const RATE: u32 = 48_000;
pub const FRAME: usize = 480;
