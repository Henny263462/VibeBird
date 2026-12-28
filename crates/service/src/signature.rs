use crate::place::Done;
use std::path::Path;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
};
use windows::core::{HSTRING, PCWSTR};

pub fn check(file: &Path, signer: &str) -> Done {
    let name = HSTRING::from(file);
    let mut about =
        WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(name.as_ptr()), ..Default::default() };
    let mut question = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut about },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let nobody = HWND(-1isize as *mut _);
    let verdict = unsafe { WinVerifyTrust(nobody, &mut action, (&raw mut question).cast()) };
    let found = if verdict == 0 { who(question.hWVTStateData) } else { None };
    question.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(nobody, &mut action, (&raw mut question).cast()) };
    match found {
        Some(found) if found == signer => Ok(()),
        Some(found) => Err(format!("{} ist von {found} statt von {signer} signiert.", file.display())),
        None => Err(format!("{} hat keine gültige Signatur.", file.display())),
    }
}

fn who(state: HANDLE) -> Option<String> {
    unsafe {
        let data = WTHelperProvDataFromStateData(state);
        let signer = WTHelperGetProvSignerFromChain(data.as_mut()?, 0, false, 0).as_ref()?;
        let certificate = signer.pasCertChain.as_ref()?.pCert;
        let mut text = [0u16; 256];
        let length = CertGetNameStringW(certificate, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut text)) as usize;
        Some(String::from_utf16_lossy(&text[..length.saturating_sub(1)]))
    }
}

#[cfg(test)]
mod tests {
    use super::check;
    use std::path::Path;

    #[test]
    fn only_the_right_signer_passes() {
        let folder = std::env::var("SystemRoot").unwrap();
        let signed = Path::new(&folder).join("System32").join("ntdll.dll");
        assert_eq!(check(&signed, "Microsoft Windows"), Ok(()));
        assert!(check(&signed, "NetBird GmbH").unwrap_err().contains("statt von"));
        let broken = std::env::temp_dir().join("vibebird-signatur.dll");
        let mut data = std::fs::read(&signed).unwrap();
        let middle = data.len() / 2;
        data[middle] ^= 1;
        std::fs::write(&broken, data).unwrap();
        let answer = check(&broken, "Microsoft Windows");
        std::fs::remove_file(&broken).unwrap();
        assert!(answer.unwrap_err().contains("keine gültige"));
    }
}
