use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn place(address: &str) -> Vec<u16> {
    wide(&format!("VibeBird/{address}"))
}

pub fn store(address: &str, user: &str, password: &str) -> bool {
    let (mut target, mut user, mut secret) = (place(address), wide(user), password.as_bytes().to_vec());
    let entry = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
        CredentialBlobSize: secret.len() as u32,
        CredentialBlob: secret.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: user.as_mut_ptr(),
    };
    unsafe { CredWriteW(&entry, 0) != 0 }
}

pub fn read(address: &str) -> Option<String> {
    let mut found: *mut CREDENTIALW = null_mut();
    unsafe {
        if CredReadW(place(address).as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 || found.is_null() {
            return None;
        }
        let entry = &*found;
        let secret = match entry.CredentialBlob.cast_const() {
            data if data == null() => Vec::new(),
            data => std::slice::from_raw_parts(data, entry.CredentialBlobSize as usize).to_vec(),
        };
        CredFree(found.cast());
        String::from_utf8(secret).ok()
    }
}

pub fn forget(address: &str) {
    unsafe { CredDeleteW(place(address).as_ptr(), CRED_TYPE_GENERIC, 0) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn password_survives_and_is_forgotten() {
        let place = format!("test-{}", std::process::id());
        assert_eq!(super::read(&place), None);
        assert!(super::store(&place, "henny", "gehéim ß"));
        assert_eq!(super::read(&place).as_deref(), Some("gehéim ß"));
        super::forget(&place);
        assert_eq!(super::read(&place), None);
    }
}
