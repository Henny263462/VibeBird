use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::process::Command;
use vibebird_remote::{Deed, Lan, Power};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::NetworkManagement::IpHelper::{GAA_FLAG_INCLUDE_GATEWAYS, GetAdaptersAddresses, IF_TYPE_ETHERNET_CSMACD, IP_ADAPTER_ADDRESSES_LH};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcess, OpenProcessToken};

pub struct Own;

impl Power for Own {
    fn lans(&self) -> Vec<Lan> {
        lans()
    }

    fn act(&self, deed: Deed) {
        match deed {
            Deed::Lock => drop(unsafe { LockWorkStation() }),
            Deed::Sleep => sleep(),
            Deed::Restart => shut("/r"),
            Deed::Off => shut("/s"),
        }
    }
}

fn shut(way: &str) {
    let folder = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let program = std::path::Path::new(&folder).join(r"System32\shutdown.exe");
    let _ = Command::new(program).args([way, "/t", "0"]).creation_flags(CREATE_NO_WINDOW).status();
}

fn sleep() {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) != 0 {
            let mut id = LUID::default();
            LookupPrivilegeValueW(std::ptr::null(), SE_SHUTDOWN_NAME, &mut id);
            let right = LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED };
            let rights = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [right] };
            AdjustTokenPrivileges(token, 0, &rights, 0, std::ptr::null_mut(), std::ptr::null_mut());
            CloseHandle(token);
        }
        SetSuspendState(false, false, false);
    }
}

fn lans() -> Vec<Lan> {
    let mut size = 64 * 1024u32;
    let mut space = vec![0u64; size as usize / 8];
    let first = space.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    if unsafe { GetAdaptersAddresses(u32::from(AF_INET), GAA_FLAG_INCLUDE_GATEWAYS, std::ptr::null(), first, &mut size) } != 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut next = first;
    while let Some(card) = unsafe { next.as_ref() } {
        next = card.Next;
        let wired = card.IfType == IF_TYPE_ETHERNET_CSMACD && card.OperStatus == IfOperStatusUp && card.PhysicalAddressLength == 6;
        if !wired || card.FirstGatewayAddress.is_null() {
            continue;
        }
        let Some(own) = (unsafe { card.FirstUnicastAddress.as_ref() }) else { continue };
        let address = unsafe { (*own.Address.lpSockaddr.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr };
        let mut mac = [0; 6];
        mac.copy_from_slice(&card.PhysicalAddress[..6]);
        found.push(Lan { mac, address: Ipv4Addr::from(address.to_ne_bytes()), prefix: own.OnLinkPrefixLength });
    }
    found
}

#[cfg(test)]
mod tests {
    #[test]
    fn own_cards_are_complete() {
        for lan in super::lans() {
            assert!(lan.mac != [0; 6] && lan.address.is_private() && (8..=30).contains(&lan.prefix), "{lan:?}");
        }
    }
}
