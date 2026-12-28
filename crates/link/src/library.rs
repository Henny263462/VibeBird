use libloading::Library;
use std::ffi::c_char;
use std::mem::ManuallyDrop;
use std::path::Path;

type Text = *mut c_char;
type Input = *const c_char;

pub struct Calls {
    pub free: unsafe extern "C" fn(Text),
    pub login_begin: unsafe extern "C" fn(Input) -> Text,
    pub login_wait: unsafe extern "C" fn() -> Text,
    pub start: unsafe extern "C" fn(Input) -> Text,
    pub stop: unsafe extern "C" fn() -> Text,
    pub status: unsafe extern "C" fn() -> Text,
    pub dial: unsafe extern "C" fn(Input, Input) -> Text,
    pub listen: unsafe extern "C" fn(Input, Input) -> Text,
    pub accept: unsafe extern "C" fn(u64) -> Text,
    pub read: unsafe extern "C" fn(u64, *mut u8, u32) -> i64,
    pub write: unsafe extern "C" fn(u64, *const u8, u32) -> i64,
    pub close: unsafe extern "C" fn(u64),
    _library: ManuallyDrop<Library>,
}

impl Calls {
    pub fn load(path: &Path) -> Result<Self, libloading::Error> {
        unsafe {
            let library = ManuallyDrop::new(Library::new(path)?);
            Ok(Self {
                free: *library.get(b"vb_free")?,
                login_begin: *library.get(b"vb_login_begin")?,
                login_wait: *library.get(b"vb_login_wait")?,
                start: *library.get(b"vb_start")?,
                stop: *library.get(b"vb_stop")?,
                status: *library.get(b"vb_status")?,
                dial: *library.get(b"vb_dial")?,
                listen: *library.get(b"vb_listen")?,
                accept: *library.get(b"vb_accept")?,
                read: *library.get(b"vb_read")?,
                write: *library.get(b"vb_write")?,
                close: *library.get(b"vb_close")?,
                _library: library,
            })
        }
    }
}
