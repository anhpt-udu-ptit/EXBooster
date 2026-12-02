use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::net::Ipv4Addr;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, LUID};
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
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessIoCounters, GetProcessTimes, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, SetPriorityClass, HIGH_PRIORITY_CLASS, IO_COUNTERS,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SUSPEND_RESUME,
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

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(
        enum_func: unsafe extern "system" fn(hwnd: isize, lparam: isize) -> i32,
        lparam: isize,
    ) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, process_id: *mut u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn ProcessIdToSessionId(process_id: u32, session_id: *mut u32) -> i32;
    fn CreateMutexW(
        lp_mutex_attributes: *const c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> HANDLE;
    fn CreateEventW(
        lp_event_attributes: *const c_void,
        b_manual_reset: i32,
        b_initial_state: i32,
        lp_name: *const u16,
    ) -> HANDLE;
    fn OpenEventW(dw_desired_access: u32, b_inherit_handle: i32, lp_name: *const u16) -> HANDLE;
    fn SetEvent(h_event: HANDLE) -> i32;
    fn WaitForSingleObject(h_handle: HANDLE, dw_milliseconds: u32) -> u32;
    fn GetLastError() -> u32;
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

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let ok = AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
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
        let payload = *b"EXBO";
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

pub struct RawDetailedProc {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    pub session_id: u32,
    pub has_visible_window: bool,
    pub memory_mb: u64,
    pub cpu_time_ms: u64,
    pub cpu_pct: f32,
    pub gpu_pct: f32,
    pub net_kbps: f32,
}

unsafe extern "system" fn enum_visible_windows_cb(hwnd: isize, lparam: isize) -> i32 {
    if IsWindowVisible(hwnd) != 0 {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != 0 && lparam != 0 {
            let set = &mut *(lparam as *mut HashSet<u32>);
            set.insert(pid);
        }
    }
    1
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub fn uptime_secs() -> u64 {
    unsafe { GetTickCount64() / 1000 }
}

fn read_proc_times_and_io(handle: HANDLE) -> (u64, u64) {
    unsafe {
        let (mut create, mut exit, mut kernel, mut user): (
            FILETIME,
            FILETIME,
            FILETIME,
            FILETIME,
        ) = (zeroed(), zeroed(), zeroed(), zeroed());
        let cpu_100ns = if GetProcessTimes(handle, &mut create, &mut exit, &mut kernel, &mut user)
            != 0
        {
            filetime_to_u64(kernel).saturating_add(filetime_to_u64(user))
        } else {
            0
        };
        let mut io: IO_COUNTERS = zeroed();
        // shortcut: uses GetProcessIoCounters OtherTransferCount delta (no ETW kernel trace needed),
        // upgrade to ETW TcpIp trace if socket-only byte accounting is required.
        let io_other = if GetProcessIoCounters(handle, &mut io) != 0 {
            io.OtherTransferCount
        } else {
            0
        };
        (cpu_100ns, io_other)
    }
}

fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 && len < 1024 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }
}

fn parse_gpu_instance_pid(instance_name: &str) -> Option<u32> {
    let rest = instance_name.strip_prefix("pid_")?;
    let end = rest.find('_').unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

pub fn list_detailed_processes() -> Result<Vec<RawDetailedProc>> {
    let mut visible_pids: HashSet<u32> = HashSet::new();
    unsafe {
        EnumWindows(
            enum_visible_windows_cb,
            (&mut visible_pids as *mut HashSet<u32>) as isize,
        );
    }

    let mut gpu_query: PDH_HQUERY = null_mut();
    let mut gpu_counter: PDH_HCOUNTER = null_mut();
    let mut has_gpu_pdh = false;
    unsafe {
        if PdhOpenQueryW(null(), 0, &mut gpu_query) == 0 && !gpu_query.is_null() {
            let gpu_path: Vec<u16> = r"\GPU Engine(pid_*)\Utilization Percentage"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if PdhAddEnglishCounterW(gpu_query, gpu_path.as_ptr(), 0, &mut gpu_counter) == 0 {
                let _ = PdhCollectQueryData(gpu_query);
                has_gpu_pdh = true;
            }
        }
    }

    struct Pass1 {
        pid: u32,
        parent_pid: u32,
        name: String,
        exe_path: Option<String>,
        session_id: u32,
        has_visible_window: bool,
        memory_mb: u64,
        cpu_100ns_1: u64,
        io_other_1: u64,
    }

    let mut pass1: Vec<Pass1> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == (-1isize as HANDLE) {
            if !gpu_query.is_null() {
                PdhCloseQuery(gpu_query);
            }
            return Err(CoreError::Io(std::io::Error::last_os_error()));
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            let mut path_buf = vec![0u16; 1024];
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let pid = entry.th32ProcessID;
                let parent_pid = entry.th32ParentProcessID;

                let mut session_id = 0u32;
                let _ = ProcessIdToSessionId(pid, &mut session_id);

                let mut exe_path = None;
                let mut memory_mb = 0u64;
                let mut cpu_100ns_1 = 0u64;
                let mut io_other_1 = 0u64;

                if pid != 0 && pid != 4 {
                    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if !handle.is_null() {
                        let mut size = path_buf.len() as u32;
                        if QueryFullProcessImageNameW(handle, 0, path_buf.as_mut_ptr(), &mut size)
                            != 0
                            && size > 0
                        {
                            exe_path =
                                Some(String::from_utf16_lossy(&path_buf[..size as usize]));
                        }

                        let mut mem: PROCESS_MEMORY_COUNTERS = zeroed();
                        mem.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                        if K32GetProcessMemoryInfo(handle, &mut mem, mem.cb) != 0 {
                            memory_mb = (mem.WorkingSetSize as u64) / (1024 * 1024);
                        }

                        (cpu_100ns_1, io_other_1) = read_proc_times_and_io(handle);
                        CloseHandle(handle);
                    }
                }

                pass1.push(Pass1 {
                    pid,
                    parent_pid,
                    name,
                    exe_path,
                    session_id,
                    has_visible_window: visible_pids.contains(&pid),
                    memory_mb,
                    cpu_100ns_1,
                    io_other_1,
                });

                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    const WINDOW_MS: u64 = 200;
    thread::sleep(Duration::from_millis(WINDOW_MS));
    let window_secs = WINDOW_MS as f64 / 1000.0;
    let window_100ns = (WINDOW_MS as f64) * 10_000.0;
    let n_cpus = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as f64;

    let mut gpu_by_pid: HashMap<u32, f32> = HashMap::new();
    if has_gpu_pdh && !gpu_query.is_null() && !gpu_counter.is_null() {
        unsafe {
            if PdhCollectQueryData(gpu_query) == 0 {
                let mut buf_size = 0u32;
                let mut item_count = 0u32;
                let _ = PdhGetFormattedCounterArrayW(
                    gpu_counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    null_mut(),
                );
                if buf_size > 0 && item_count > 0 {
                    let elem_size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                    let cap = (buf_size as usize).div_ceil(elem_size);
                    let mut items = vec![zeroed::<PDH_FMT_COUNTERVALUE_ITEM_W>(); cap];
                    if PdhGetFormattedCounterArrayW(
                        gpu_counter,
                        PDH_FMT_DOUBLE,
                        &mut buf_size,
                        &mut item_count,
                        items.as_mut_ptr(),
                    ) == 0
                    {
                        for it in &items[..item_count as usize] {
                            let inst = wide_ptr_to_string(it.szName);
                            if let Some(pid) = parse_gpu_instance_pid(&inst) {
                                let v = it.FmtValue.Anonymous.doubleValue.max(0.0) as f32;
                                *gpu_by_pid.entry(pid).or_insert(0.0) += v;
                            }
                        }
                    }
                }
            }
            PdhCloseQuery(gpu_query);
        }
    } else if !gpu_query.is_null() {
        unsafe {
            PdhCloseQuery(gpu_query);
        }
    }

    let mut out = Vec::with_capacity(pass1.len());
    for p in pass1 {
        let mut cpu_100ns_2 = p.cpu_100ns_1;
        let mut io_other_2 = p.io_other_1;
        if p.pid != 0 && p.pid != 4 {
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p.pid);
                if !handle.is_null() {
                    (cpu_100ns_2, io_other_2) = read_proc_times_and_io(handle);
                    CloseHandle(handle);
                }
            }
        }
        let delta_cpu = cpu_100ns_2.saturating_sub(p.cpu_100ns_1) as f64;
        let cpu_pct = ((delta_cpu / (window_100ns * n_cpus)) * 100.0).clamp(0.0, 100.0) as f32;
        let delta_io = io_other_2.saturating_sub(p.io_other_1) as f64;
        let net_kbps = ((delta_io / 1024.0) / window_secs).max(0.0) as f32;
        let gpu_pct = gpu_by_pid.get(&p.pid).copied().unwrap_or(0.0).clamp(0.0, 100.0);

        out.push(RawDetailedProc {
            pid: p.pid,
            parent_pid: p.parent_pid,
            name: p.name,
            exe_path: p.exe_path,
            session_id: p.session_id,
            has_visible_window: p.has_visible_window,
            memory_mb: p.memory_mb,
            cpu_time_ms: cpu_100ns_2 / 10_000,
            cpu_pct,
            gpu_pct,
            net_kbps,
        });
    }
    Ok(out)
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

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_ALREADY_EXISTS: u32 = 183;
const EVENT_MODIFY_STATE: u32 = 0x0002;
const INFINITE: u32 = 0xFFFF_FFFF;
const WAIT_OBJECT_0: u32 = 0;

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct SingleInstanceGuard(HANDLE);

unsafe impl Send for SingleInstanceGuard {}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub struct WakeEventGuard(HANDLE);

unsafe impl Send for WakeEventGuard {}

impl Drop for WakeEventGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

impl WakeEventGuard {
    pub fn wait_forever(&self) -> bool {
        if self.0.is_null() {
            return false;
        }
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }
}

/// Acquires a system-wide single-instance mutex. Returns `None` if another instance already holds it.
pub fn acquire_single_instance(name: &str) -> Option<SingleInstanceGuard> {
    let global_name = to_wide_null(&format!(r"Global\{name}"));
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, global_name.as_ptr());
        if !h.is_null() {
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return None;
            }
            return Some(SingleInstanceGuard(h));
        }
        if GetLastError() == ERROR_ACCESS_DENIED {
            return None;
        }

        let local_name = to_wide_null(&format!(r"Local\{name}"));
        let h_local = CreateMutexW(std::ptr::null(), 0, local_name.as_ptr());
        if !h_local.is_null() {
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h_local);
                return None;
            }
            return Some(SingleInstanceGuard(h_local));
        }
        None
    }
}

/// Creates an auto-reset wake event so a secondary launch can bring the existing window to front.
pub fn create_wake_event(name: &str) -> Option<WakeEventGuard> {
    let global_name = to_wide_null(&format!(r"Global\{name}"));
    unsafe {
        let h = CreateEventW(std::ptr::null(), 0, 0, global_name.as_ptr());
        if !h.is_null() {
            return Some(WakeEventGuard(h));
        }
        let local_name = to_wide_null(&format!(r"Local\{name}"));
        let h_local = CreateEventW(std::ptr::null(), 0, 0, local_name.as_ptr());
        if !h_local.is_null() {
            return Some(WakeEventGuard(h_local));
        }
        None
    }
}

/// Signals the running instance's wake event to restore/focus its window.
pub fn signal_wake_event(name: &str) {
    for prefix in [r"Global\", r"Local\"] {
        let wide = to_wide_null(&format!("{prefix}{name}"));
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr());
            if !h.is_null() {
                let _ = SetEvent(h);
                CloseHandle(h);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_mutex_blocks_second_acquire_until_dropped() {
        let name = format!("EXBooster_TestMutex_{}", std::process::id());
        let first = acquire_single_instance(&name);
        assert!(first.is_some(), "first acquire should succeed");
        assert!(
            acquire_single_instance(&name).is_none(),
            "second acquire while held must fail"
        );
        drop(first);
        let third = acquire_single_instance(&name);
        assert!(third.is_some(), "acquire after drop should succeed");
    }

    #[test]
    fn wake_event_signals_waiter() {
        let name = format!("EXBooster_TestWake_{}", std::process::id());
        let ev = create_wake_event(&name).expect("wake event created");
        let handle = std::thread::spawn(move || ev.wait_forever());
        std::thread::sleep(std::time::Duration::from_millis(20));
        signal_wake_event(&name);
        assert!(handle.join().unwrap());
    }
}
