use crate::place::{Done, Explain, note, own};
use crate::stage::is_allowed;
use std::time::{Duration, Instant};
use vibebird_update::SERVICE;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
use windows::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, SetTokenInformation, TOKEN_ALL_ACCESS, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
    TokenSessionId,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessAsUserW, GetCurrentProcess, OpenProcessToken, PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess,
    WaitForSingleObject,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

const NOBODY: u32 = u32::MAX;
const PULSE: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_secs(5);

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Helper {
    session: u32,
    process: Owned,
}

impl Helper {
    fn lives(&self) -> bool {
        unsafe { WaitForSingleObject(self.process.0, 0) == WAIT_TIMEOUT }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = unsafe { TerminateProcess(self.process.0, 0) };
    }
}

fn job() -> Done<Owned> {
    let job = Owned(unsafe { CreateJobObjectW(None, PCWSTR::null()) }.explain("Job")?);
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let length = size_of_val(&limits) as u32;
    unsafe { SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), length) }.explain("Job")?;
    Ok(job)
}

fn start(session: u32, job: &Owned) -> Done<Helper> {
    let (mut own_token, mut token) = (HANDLE::default(), HANDLE::default());
    let program = HSTRING::from(own().join(SERVICE).as_path());
    let mut words: Vec<u16> = "vibebird-service screen".encode_utf16().chain([0]).collect();
    let mut desk: Vec<u16> = "winsta0\\default".encode_utf16().chain([0]).collect();
    let about = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk.as_mut_ptr()), ..Default::default() };
    let mut made = PROCESS_INFORMATION::default();
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_QUERY, &mut own_token).explain("Rechte")?;
        let own_token = Owned(own_token);
        DuplicateTokenEx(own_token.0, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenPrimary, &mut token).explain("Rechte")?;
        let token = Owned(token);
        SetTokenInformation(token.0, TokenSessionId, (&raw const session).cast(), size_of::<u32>() as u32).explain("Sitzung")?;
        let words = Some(PWSTR(words.as_mut_ptr()));
        CreateProcessAsUserW(Some(token.0), &program, words, None, None, false, CREATE_NO_WINDOW, None, w!("C:\\"), &about, &mut made)
            .explain("Bildschirm")?;
        drop(Owned(made.hThread));
        let helper = Helper { session, process: Owned(made.hProcess) };
        AssignProcessToJobObject(job.0, helper.process.0).explain("Job")?;
        Ok(helper)
    }
}

pub fn keep(stopped: impl Fn() -> bool) {
    let job = match job() {
        Ok(job) => job,
        Err(problem) => return note(&problem),
    };
    let mut helper: Option<Helper> = None;
    let mut tried: Option<Instant> = None;
    while !stopped() {
        let session = if is_allowed() { unsafe { WTSGetActiveConsoleSessionId() } } else { NOBODY };
        helper = helper.filter(|helper| helper.session == session && helper.lives());
        if helper.is_none() && session != NOBODY && tried.is_none_or(|tried| tried.elapsed() > AGAIN) {
            tried = Some(Instant::now());
            match start(session, &job) {
                Ok(fresh) => helper = Some(fresh),
                Err(problem) => note(&problem),
            }
        }
        std::thread::sleep(PULSE);
    }
}
