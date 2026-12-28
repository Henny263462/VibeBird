pub mod opus;
pub mod play;
pub mod record;

use anyhow::Result;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Threading::CreateEventW;

pub const RATE: u32 = 48_000;
pub const FRAME: usize = 480;
const LENGTH: i64 = 200_000;

pub(crate) struct Device {
    pub client: IAudioClient,
    pub ring: HANDLE,
    id: String,
}

fn standard() -> Result<(IMMDevice, String)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = list.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let text = device.GetId()?;
        let id = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        Ok((device, id))
    }
}

impl Device {
    pub fn open(extra: u32) -> Result<Self> {
        let (device, id) = standard()?;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | extra;
        unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, LENGTH, 0, &format, None)?;
            let ring = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(ring)?;
            Ok(Self { client, ring, id })
        }
    }

    pub fn is_current(&self) -> bool {
        standard().is_ok_and(|(_, id)| id == self.id)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
            let _ = windows::Win32::Foundation::CloseHandle(self.ring);
        }
    }
}
