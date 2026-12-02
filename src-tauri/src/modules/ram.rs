use crate::models::{BoostResult, SystemSnapshot};
use std::collections::HashSet;
use std::time::Instant;

const PROTECTED_RAM_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "memory compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "dwm.exe",
    "svchost.exe",
    "audiodg.exe",
];

pub fn should_skip_ram_trim(process_name: &str, user_whitelist: &HashSet<String>) -> bool {
    let lower = process_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    PROTECTED_RAM_PROCESSES.contains(&lower.as_str()) || user_whitelist.contains(&lower)
}

pub fn normalize_whitelist(whitelist: &[String]) -> HashSet<String> {
    whitelist
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        win32::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn get_system_snapshot() -> SystemSnapshot {
    #[cfg(windows)]
    {
        win32::get_system_snapshot()
    }
    #[cfg(not(windows))]
    {
        SystemSnapshot {
            memory_total_bytes: 16 * 1024 * 1024 * 1024,
            memory_used_bytes: 8 * 1024 * 1024 * 1024,
            memory_available_bytes: 8 * 1024 * 1024 * 1024,
            memory_cached_bytes: 2 * 1024 * 1024 * 1024,
            memory_usage_pct: 50,
            cpu_usage_pct: 12.0,
            is_elevated: false,
            is_fullscreen: false,
        }
    }
}

pub fn boost_ram(whitelist: &[String]) -> BoostResult {
    let started = Instant::now();
    let wl = normalize_whitelist(whitelist);

    #[cfg(windows)]
    {
        win32::boost_ram(&wl, started)
    }
    #[cfg(not(windows))]
    {
        let _ = wl;
        BoostResult {
            freed_bytes: 0,
            trimmed_processes: 0,
            skipped_processes: 0,
            standby_purged: false,
            before_used_bytes: 0,
            after_used_bytes: 0,
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }
}

#[cfg(windows)]
mod win32 {
    use super::should_skip_ram_trim;
    use crate::models::{BoostResult, SystemSnapshot};
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::time::Instant;

    static PREV_CPU_TIMES: Mutex<Option<(u64, u64, u64)>> = Mutex::new(None);
    use windows_sys::Win32::Foundation::{
        CloseHandle, FILETIME, FALSE, HANDLE, INVALID_HANDLE_VALUE, LUID,
    };
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, TokenElevation,
        LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION,
        TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::ProcessStatus::{
        GetPerformanceInfo, K32EmptyWorkingSet, PERFORMANCE_INFORMATION,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetSystemTimes, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY,
        QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn read_memory_raw() -> (u64, u64, u64, u8) {
        unsafe {
            let mut status: MEMORYSTATUSEX = zeroed();
            status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) == 0 {
                return (0, 0, 0, 0);
            }
            let total = status.ullTotalPhys;
            let avail = status.ullAvailPhys;
            let used = total.saturating_sub(avail);
            let pct = status.dwMemoryLoad.min(100) as u8;
            (total, used, avail, pct)
        }
    }

    fn read_cached_bytes(avail: u64) -> u64 {
        unsafe {
            let mut perf: PERFORMANCE_INFORMATION = zeroed();
            perf.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
            if GetPerformanceInfo(&mut perf, perf.cb) == 0 {
                return 0;
            }
            let raw = (perf.SystemCache as u64).saturating_mul(perf.PageSize as u64);
            raw.min(avail)
        }
    }

    fn sample_cpu_pct() -> f32 {
        unsafe {
            let mut idle: FILETIME = zeroed();
            let mut kernel: FILETIME = zeroed();
            let mut user: FILETIME = zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return 0.0;
            }
            let cur = (
                filetime_to_u64(idle),
                filetime_to_u64(kernel),
                filetime_to_u64(user),
            );
            let mut guard = match PREV_CPU_TIMES.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let pct = if let Some(prev) = *guard {
                let idle_delta = cur.0.saturating_sub(prev.0);
                let kernel_delta = cur.1.saturating_sub(prev.1);
                let user_delta = cur.2.saturating_sub(prev.2);
                let total = kernel_delta.saturating_add(user_delta);
                if total == 0 {
                    0.0
                } else {
                    let busy = total.saturating_sub(idle_delta);
                    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
                }
            } else {
                0.0
            };
            *guard = Some(cur);
            pct
        }
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation: TOKEN_ELEVATION = zeroed();
            let mut ret_len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut c_void,
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    pub fn is_fullscreen() -> bool {
        unsafe {
            let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
            if SHQueryUserNotificationState(&mut state) != 0 {
                return false;
            }
            state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_BUSY
                || state == QUNS_PRESENTATION_MODE
        }
    }

    fn foreground_pid() -> u32 {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return 0;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            pid
        }
    }

    fn enable_profile_single_process_privilege() -> bool {
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            ) == 0
            {
                return false;
            }
            let priv_name: Vec<u16> = "SeProfileSingleProcessPrivilege\0".encode_utf16().collect();
            let mut luid: LUID = zeroed();
            let ok = LookupPrivilegeValueW(null(), priv_name.as_ptr(), &mut luid) != 0;
            if ok {
                let tp = TOKEN_PRIVILEGES {
                    PrivilegeCount: 1,
                    Privileges: [LUID_AND_ATTRIBUTES {
                        Luid: luid,
                        Attributes: SE_PRIVILEGE_ENABLED,
                    }],
                };
                AdjustTokenPrivileges(token, FALSE, &tp, 0, null_mut(), null_mut());
            }
            CloseHandle(token);
            ok
        }
    }

    fn try_purge_standby_list() -> bool {
        if !is_elevated() {
            return false;
        }
        let _ = enable_profile_single_process_privilege();

        type NtSetSystemInformationFn =
            unsafe extern "system" fn(i32, *mut c_void, u32) -> i32;

        unsafe {
            let module_name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
            let hmod = GetModuleHandleW(module_name.as_ptr());
            if hmod.is_null() {
                return false;
            }
            let proc = GetProcAddress(hmod, c"NtSetSystemInformation".as_ptr().cast::<u8>());
            let Some(func) = proc else {
                return false;
            };
            let nt_set = std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                NtSetSystemInformationFn,
            >(func);
            // SystemMemoryListInformation = 80, MemoryPurgeStandbyList = 4
            let mut command: i32 = 4;
            let status = nt_set(
                80,
                &mut command as *mut i32 as *mut c_void,
                size_of::<i32>() as u32,
            );
            status >= 0
        }
    }

    fn decode_wide_z(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    pub fn get_system_snapshot() -> SystemSnapshot {
        let (total, used, avail, pct) = read_memory_raw();
        let cached = read_cached_bytes(avail);
        let cpu = sample_cpu_pct();
        SystemSnapshot {
            memory_total_bytes: total,
            memory_used_bytes: used,
            memory_available_bytes: avail,
            memory_cached_bytes: cached,
            memory_usage_pct: pct,
            cpu_usage_pct: (cpu * 10.0).round() / 10.0,
            is_elevated: is_elevated(),
            is_fullscreen: is_fullscreen(),
        }
    }

    pub fn boost_ram(whitelist: &HashSet<String>, started: Instant) -> BoostResult {
        let (_, before_used, _, _) = read_memory_raw();
        let self_pid = unsafe { GetCurrentProcessId() };
        let fg_pid = foreground_pid();

        let mut trimmed = 0u32;
        let mut skipped = 0u32;

        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot != INVALID_HANDLE_VALUE {
                let mut entry: PROCESSENTRY32W = zeroed();
                entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
                if Process32FirstW(snapshot, &mut entry) != 0 {
                    loop {
                        let pid = entry.th32ProcessID;
                        let name = decode_wide_z(&entry.szExeFile);
                        if pid <= 4
                            || pid == self_pid
                            || pid == fg_pid
                            || should_skip_ram_trim(&name, whitelist)
                        {
                            skipped += 1;
                        } else {
                            let handle = OpenProcess(
                                PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
                                FALSE,
                                pid,
                            );
                            if !handle.is_null() {
                                if K32EmptyWorkingSet(handle) != 0 {
                                    trimmed += 1;
                                } else {
                                    skipped += 1;
                                }
                                CloseHandle(handle);
                            } else {
                                skipped += 1;
                            }
                        }

                        if Process32NextW(snapshot, &mut entry) == 0 {
                            break;
                        }
                    }
                }
                CloseHandle(snapshot);
            }
        }

        let standby_purged = try_purge_standby_list();
        let (_, after_used, _, _) = read_memory_raw();
        let freed = before_used.saturating_sub(after_used);

        BoostResult {
            freed_bytes: freed,
            trimmed_processes: trimmed,
            skipped_processes: skipped,
            standby_purged,
            before_used_bytes: before_used,
            after_used_bytes: after_used,
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_protected_and_whitelisted_processes() {
        let wl = normalize_whitelist(&["Code.exe".into(), "  discord.exe ".into()]);
        assert!(should_skip_ram_trim("lsass.exe", &wl));
        assert!(should_skip_ram_trim("DWM.EXE", &wl));
        assert!(should_skip_ram_trim("code.exe", &wl));
        assert!(should_skip_ram_trim("DISCORD.EXE", &wl));
        assert!(!should_skip_ram_trim("notepad.exe", &wl));
    }
}
