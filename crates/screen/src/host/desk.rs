use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GENERIC_ALL, HANDLE};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS, GetUserObjectInformationW, HDESK, OpenInputDesktop, SetThreadDesktop, UOI_NAME,
};

const PULSE: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Desk {
    held: Option<HDESK>,
    name: String,
    looked: Option<Instant>,
}

impl Desk {
    pub fn follow(&mut self) -> bool {
        self.looked = Some(Instant::now());
        let Ok(now) = (unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(GENERIC_ALL.0)) }) else { return false };
        let name = name(now);
        if name == self.name || unsafe { SetThreadDesktop(now) }.is_err() {
            let _ = unsafe { CloseDesktop(now) };
            return false;
        }
        if let Some(old) = self.held.replace(now) {
            let _ = unsafe { CloseDesktop(old) };
        }
        self.name = name;
        true
    }

    #[cfg(feature = "trial")]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn follow_sometimes(&mut self) -> bool {
        self.looked.is_none_or(|looked| looked.elapsed() > PULSE) && self.follow()
    }
}

fn name(desk: HDESK) -> String {
    let (mut text, mut needed) = ([0u16; 128], 0);
    let length = size_of_val(&text) as u32;
    let read = unsafe { GetUserObjectInformationW(HANDLE(desk.0), UOI_NAME, Some(text.as_mut_ptr().cast()), length, Some(&mut needed)) };
    let end = text.iter().position(|letter| *letter == 0).unwrap_or(0);
    if read.is_ok() { String::from_utf16_lossy(&text[..end]) } else { String::new() }
}
