use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::net::Ipv4Addr;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, TokenElevation,
    LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, SetPriorityClass, HIGH_PRIORITY_CLASS,
    PROCESS_SET_INFORMATION, PROCESS_SUSPEND_RESUME,
};

use crate::{CoreError, Result};

const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
const MEMORY_PURGE_STANDBY_LIST: i32 = 4;

#[link(name = "ntdll")]
extern "system" {
    pub fn NtSetTimerResolution(
        desired_resolution: u32,
        set_resolution: u8,
        current_resolution: *mut u32,
    ) -> i32;
    pub fn NtQueryTimerResolution(
        minimum_resolution: *mut u32,
        maximum_resolution: *mut u32,
        current_resolution: *mut u32,
    ) -> i32;
    pub fn NtSetSystemInformation(
        system_information_class: i32,
        system_information: *mut c_void,
        system_information_length: u32,
    ) -> i32;
    pub fn NtSuspendProcess(process_handle: HANDLE) -> i32;
    pub fn NtResumeProcess(process_handle: HANDLE) -> i32;
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = zeroed();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

fn enable_privilege(name: &str) -> Result<()> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }

        let mut luid: LUID = zeroed();
        if LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) == 0 {
            let err = std::io::Error::last_os_error();
            CloseHandle(token);
            return Err(CoreError::Io(err));
        }

        let mut tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let ok = AdjustTokenPrivileges(token, 0, &mut tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
        let last_err = std::io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 || last_err.raw_os_error() == Some(1300) {
            return Err(CoreError::Io(last_err));
        }
        Ok(())
    }
}

pub fn purge_standby_list() -> Result<()> {
    enable_privilege("SeProfileSingleProcessPrivilege")?;
    let mut cmd = MEMORY_PURGE_STANDBY_LIST;
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&mut cmd as *mut i32).cast::<c_void>(),
            size_of::<i32>() as u32,
        )
    };
    if status < 0 {
        return Err(CoreError::Command(format!(
            "NtSetSystemInformation(PurgeStandby) failed: NTSTATUS 0x{status:08X}"
        )));
    }
    Ok(())
}

pub fn query_timer_resolution_ms() -> Option<f64> {
    let (mut min_r, mut max_r, mut cur_r) = (0u32, 0u32, 0u32);
    let status = unsafe { NtQueryTimerResolution(&mut min_r, &mut max_r, &mut cur_r) };
    if status >= 0 {
        Some(cur_r as f64 / 10_000.0)
    } else {
        None
    }
}

pub fn set_timer_resolution(resolution_100ns: Option<u32>) -> Result<()> {
    let mut cur = 0u32;
    let (res, set) = match resolution_100ns {
        Some(r) => (r, 1u8),
        None => (0, 0u8),
    };
    let status = unsafe { NtSetTimerResolution(res, set, &mut cur) };
    if status < 0 {
        return Err(CoreError::Command(format!(
            "NtSetTimerResolution failed: NTSTATUS 0x{status:08X}"
        )));
    }
    Ok(())
}

pub fn ping(ip: Ipv4Addr, timeout_ms: u32) -> Option<u32> {
    unsafe {
        let handle = IcmpCreateFile();
        if handle.is_null() || handle == (-1isize as HANDLE) {
            return None;
        }
        let payload = [b'E', b'X', b'B', b'O'];
        let reply_size = size_of::<ICMP_ECHO_REPLY>() + payload.len() + 8;
        let mut reply_buf = vec![0u8; reply_size];
        let dest = u32::from_ne_bytes(ip.octets());
        let count = IcmpSendEcho(
            handle,
            dest,
            payload.as_ptr().cast::<c_void>(),
            payload.len() as u16,
            std::ptr::null(),
            reply_buf.as_mut_ptr().cast::<c_void>(),
            reply_size as u32,
            timeout_ms,
        );
        IcmpCloseHandle(handle);
        if count == 0 {
            return None;
        }
        let reply = &*(reply_buf.as_ptr().cast::<ICMP_ECHO_REPLY>());
        if reply.Status == 0 {
            Some(reply.RoundTripTime)
        } else {
            None
        }
    }
}

pub fn list_processes() -> Result<Vec<(u32, String)>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == (-1isize as HANDLE) {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut out = Vec::new();
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                out.push((entry.th32ProcessID, name));
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        Ok(out)
    }
}

pub fn set_priority_high(pid: u32) -> Result<()> {
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if handle.is_null() {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        let ok = SetPriorityClass(handle, HIGH_PRIORITY_CLASS);
        let err = std::io::Error::last_os_error();
        CloseHandle(handle);
        if ok == 0 {
            return Err(CoreError::Io(err));
        }
        Ok(())
    }
}

pub fn suspend_process(pid: u32) -> Result<()> {
    unsafe {
        let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
        if handle.is_null() {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        let status = NtSuspendProcess(handle);
        CloseHandle(handle);
        if status < 0 {
            return Err(CoreError::Command(format!(
                "NtSuspendProcess({pid}) failed: NTSTATUS 0x{status:08X}"
            )));
        }
        Ok(())
    }
}

pub fn resume_process(pid: u32) -> Result<()> {
    unsafe {
        let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
        if handle.is_null() {
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        let status = NtResumeProcess(handle);
        CloseHandle(handle);
        if status < 0 {
            return Err(CoreError::Command(format!(
                "NtResumeProcess({pid}) failed: NTSTATUS 0x{status:08X}"
            )));
        }
        Ok(())
    }
}

pub fn memory_available_mb() -> u64 {
    unsafe {
        let mut status: MEMORYSTATUSEX = zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return 0;
        }
        status.ullAvailPhys / (1024 * 1024)
    }
}
