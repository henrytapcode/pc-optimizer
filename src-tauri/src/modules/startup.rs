use crate::models::{
    AppError, EcoModeResult, ProcessInfo, StartupItem, StartupLocation, TerminateResult,
};
use std::collections::HashSet;
use std::sync::Mutex;

static ECO_PIDS: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

const PROTECTED_TERMINATE_PROCESSES: &[&str] = &[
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
    "explorer.exe",
    "svchost.exe",
];

pub fn is_protected_process_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.is_empty() || PROTECTED_TERMINATE_PROCESSES.contains(&lower.as_str())
}

pub fn parse_startup_id(id: &str) -> Result<(StartupLocation, String), AppError> {
    if id.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(AppError::invalid_input(
            "Startup item ID contains invalid control characters.",
        ));
    }
    if let Some(name) = id.strip_prefix("hkcu_run::") {
        if !name.is_empty() {
            return Ok((StartupLocation::HkcuRun, name.to_string()));
        }
    } else if let Some(name) = id.strip_prefix("hklm_run::") {
        if !name.is_empty() {
            return Ok((StartupLocation::HklmRun, name.to_string()));
        }
    } else if let Some(name) = id.strip_prefix("startup_folder::") {
        if !name.is_empty() {
            return Ok((StartupLocation::StartupFolder, name.to_string()));
        }
    }
    Err(AppError::invalid_input(format!(
        "Malformed startup item ID: {id}"
    )))
}

fn mark_eco_pid(pid: u32, enabled: bool) {
    let mut guard = match ECO_PIDS.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let set = guard.get_or_insert_with(HashSet::new);
    if enabled {
        set.insert(pid);
    } else {
        set.remove(&pid);
    }
}

fn is_eco_pid(pid: u32) -> bool {
    let guard = match ECO_PIDS.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.as_ref().is_some_and(|set| set.contains(&pid))
}

pub fn list_startup_items() -> Vec<StartupItem> {
    #[cfg(windows)]
    {
        win32::list_startup_items()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn toggle_startup_item(id: &str, enabled: bool) -> Result<StartupItem, AppError> {
    let (location, name) = parse_startup_id(id)?;
    #[cfg(windows)]
    {
        win32::toggle_startup_item(id, location, &name, enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = (location, name, enabled);
        Err(AppError::new(
            "UNSUPPORTED_PLATFORM",
            "Startup management is only supported on Windows.",
        ))
    }
}

pub fn list_top_processes(limit: Option<u32>) -> Vec<ProcessInfo> {
    let capped = limit.unwrap_or(15).clamp(1, 50) as usize;
    #[cfg(windows)]
    {
        win32::list_top_processes(capped)
    }
    #[cfg(not(windows))]
    {
        let _ = capped;
        Vec::new()
    }
}

pub fn set_process_eco_mode(pid: u32, enabled: bool) -> Result<EcoModeResult, AppError> {
    if pid <= 4 {
        return Err(AppError::protected_process(
            "Cannot modify critical system process.",
        ));
    }
    #[cfg(windows)]
    {
        win32::set_process_eco_mode(pid, enabled)
    }
    #[cfg(not(windows))]
    {
        mark_eco_pid(pid, enabled);
        Ok(EcoModeResult {
            pid,
            is_eco_mode: enabled,
        })
    }
}

pub fn terminate_process(pid: u32) -> Result<TerminateResult, AppError> {
    if pid <= 4 {
        return Err(AppError::protected_process(
            "Cannot terminate critical system process.",
        ));
    }
    #[cfg(windows)]
    {
        win32::terminate_process(pid)
    }
    #[cfg(not(windows))]
    {
        Ok(TerminateResult {
            pid,
            terminated: false,
        })
    }
}

#[cfg(windows)]
mod win32 {
    use super::{is_eco_pid, is_protected_process_name, mark_eco_pid};
    use crate::models::{
        AppError, EcoModeResult, ProcessInfo, StartupItem, StartupLocation, TerminateResult,
    };
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::fs;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
        FALSE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_EXPAND_SZ,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, ProcessPowerThrottling, QueryFullProcessImageNameW,
        SetProcessInformation, TerminateProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
        PROCESS_VM_READ,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED_RUN_SUBKEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const APPROVED_FOLDER_SUBKEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn decode_wide_z(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn read_approved_map(root: HKEY, subkey: &str) -> HashMap<String, bool> {
        let mut map = HashMap::new();
        let wide_subkey = to_wide(subkey);
        let mut hkey: HKEY = null_mut();
        unsafe {
            if RegOpenKeyExW(root, wide_subkey.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
                return map;
            }
            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let mut val_type = 0u32;
                let mut data = [0u8; 32];
                let mut data_len = data.len() as u32;
                let rc = RegEnumValueW(
                    hkey,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    null(),
                    &mut val_type,
                    data.as_mut_ptr(),
                    &mut data_len,
                );
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc != ERROR_SUCCESS && rc != ERROR_MORE_DATA {
                    break;
                }
                if rc == ERROR_SUCCESS && val_type == REG_BINARY && data_len >= 1 {
                    let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                    // Windows StartupApproved: even first byte (e.g. 0x02) = enabled, odd (0x03) = disabled
                    let enabled = (data[0] & 1) == 0;
                    map.insert(name.to_ascii_lowercase(), enabled);
                }
                idx += 1;
            }
            RegCloseKey(hkey);
        }
        map
    }

    fn read_run_key(
        root: HKEY,
        location: StartupLocation,
        prefix: &str,
        requires_admin: bool,
    ) -> Vec<StartupItem> {
        let approved = read_approved_map(root, APPROVED_RUN_SUBKEY);
        let wide_subkey = to_wide(RUN_SUBKEY);
        let mut hkey: HKEY = null_mut();
        let mut items = Vec::new();

        unsafe {
            if RegOpenKeyExW(root, wide_subkey.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
                return items;
            }
            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let mut val_type = 0u32;
                let mut data_buf = [0u8; 2048];
                let mut data_len = data_buf.len() as u32;
                let rc = RegEnumValueW(
                    hkey,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    null(),
                    &mut val_type,
                    data_buf.as_mut_ptr(),
                    &mut data_len,
                );
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc != ERROR_SUCCESS && rc != ERROR_MORE_DATA {
                    break;
                }
                if rc == ERROR_SUCCESS && (val_type == REG_SZ || val_type == REG_EXPAND_SZ) {
                    let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                    let wide_chars: Vec<u16> = data_buf[..(data_len as usize & !1)]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .copied()
                        .map(u16::from_le_bytes)
                        .collect();
                    let command = decode_wide_z(&wide_chars);
                    let enabled = *approved.get(&name.to_ascii_lowercase()).unwrap_or(&true);
                    items.push(StartupItem {
                        id: format!("{prefix}{name}"),
                        name,
                        command,
                        location,
                        enabled,
                        requires_admin,
                    });
                }
                idx += 1;
            }
            RegCloseKey(hkey);
        }

        items
    }

    fn read_startup_folder() -> Vec<StartupItem> {
        let Some(roaming) = dirs::data_dir() else {
            return Vec::new();
        };
        let folder = roaming.join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        let Ok(entries) = fs::read_dir(&folder) else {
            return Vec::new();
        };
        let approved = read_approved_map(HKEY_CURRENT_USER, APPROVED_FOLDER_SUBKEY);
        let mut items = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let enabled = *approved
                .get(&file_name.to_ascii_lowercase())
                .unwrap_or(&true);
            items.push(StartupItem {
                id: format!("startup_folder::{file_name}"),
                name: file_name,
                command: path.to_string_lossy().to_string(),
                location: StartupLocation::StartupFolder,
                enabled,
                requires_admin: false,
            });
        }
        items
    }

    pub fn list_startup_items() -> Vec<StartupItem> {
        let mut items = Vec::new();
        items.extend(read_run_key(
            HKEY_CURRENT_USER,
            StartupLocation::HkcuRun,
            "hkcu_run::",
            false,
        ));
        items.extend(read_run_key(
            HKEY_LOCAL_MACHINE,
            StartupLocation::HklmRun,
            "hklm_run::",
            true,
        ));
        items.extend(read_startup_folder());
        items.sort_by_key(|a| a.name.to_ascii_lowercase());
        items
    }

    pub fn toggle_startup_item(
        id: &str,
        location: StartupLocation,
        name: &str,
        enabled: bool,
    ) -> Result<StartupItem, AppError> {
        let existing = list_startup_items();
        if !existing.iter().any(|item| item.id == id) {
            return Err(AppError::invalid_input(format!(
                "Startup item not found: {id}"
            )));
        }

        let (root, subkey) = match location {
            StartupLocation::HkcuRun => (HKEY_CURRENT_USER, APPROVED_RUN_SUBKEY),
            StartupLocation::HklmRun => (HKEY_LOCAL_MACHINE, APPROVED_RUN_SUBKEY),
            StartupLocation::StartupFolder => (HKEY_CURRENT_USER, APPROVED_FOLDER_SUBKEY),
        };

        let wide_subkey = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey: HKEY = null_mut();
        let data: [u8; 12] = if enabled {
            [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        } else {
            [0x03, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        };

        unsafe {
            let rc = RegCreateKeyExW(
                root,
                wide_subkey.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut hkey,
                null_mut(),
            );
            if rc == ERROR_ACCESS_DENIED {
                return Err(AppError::access_denied(
                    "Administrator permission is required to modify system-wide startup entries.",
                ));
            }
            if rc != ERROR_SUCCESS {
                return Err(AppError::io_error(format!(
                    "Failed to open StartupApproved registry key (code {rc})."
                )));
            }

            let set_rc = RegSetValueExW(
                hkey,
                wide_name.as_ptr(),
                0,
                REG_BINARY,
                data.as_ptr(),
                data.len() as u32,
            );
            RegCloseKey(hkey);

            if set_rc == ERROR_ACCESS_DENIED {
                return Err(AppError::access_denied(
                    "Administrator permission is required to modify this startup entry.",
                ));
            }
            if set_rc != ERROR_SUCCESS {
                return Err(AppError::io_error(format!(
                    "Failed to update StartupApproved entry (code {set_rc})."
                )));
            }
        }

        let updated = list_startup_items()
            .into_iter()
            .find(|item| item.id == id)
            .unwrap_or(StartupItem {
                id: id.to_string(),
                name: name.to_string(),
                command: String::new(),
                location,
                enabled,
                requires_admin: matches!(location, StartupLocation::HklmRun),
            });

        Ok(updated)
    }

    fn query_handle_basename(handle: HANDLE) -> Option<String> {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        unsafe {
            if QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) == 0 || len == 0 {
                return None;
            }
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let base = full.rsplit(['\\', '/']).next().unwrap_or(&full);
        if base.is_empty() {
            None
        } else {
            Some(base.to_string())
        }
    }

    pub fn list_top_processes(limit: usize) -> Vec<ProcessInfo> {
        let self_pid = unsafe { GetCurrentProcessId() };
        let mut list = Vec::new();

        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return list;
            }
            let mut entry: PROCESSENTRY32W = zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let pid = entry.th32ProcessID;
                    if pid > 4 {
                        let name = decode_wide_z(&entry.szExeFile);
                        let handle = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                            FALSE,
                            pid,
                        );
                        if !handle.is_null() {
                            let mut counters: PROCESS_MEMORY_COUNTERS = zeroed();
                            counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                            if K32GetProcessMemoryInfo(handle, &mut counters, counters.cb) != 0 {
                                let protected =
                                    pid == self_pid || is_protected_process_name(&name);
                                list.push(ProcessInfo {
                                    pid,
                                    name,
                                    memory_bytes: counters.WorkingSetSize as u64,
                                    is_eco_mode: is_eco_pid(pid),
                                    is_protected: protected,
                                });
                            }
                            CloseHandle(handle);
                        }
                    }
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
        }

        list.sort_by(|a, b| {
            b.memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| a.pid.cmp(&b.pid))
        });
        list.truncate(limit);
        list
    }

    pub fn set_process_eco_mode(pid: u32, enabled: bool) -> Result<EcoModeResult, AppError> {
        let self_pid = unsafe { GetCurrentProcessId() };
        if pid == self_pid {
            return Err(AppError::protected_process(
                "Cannot toggle Eco mode on PC Optimizer itself.",
            ));
        }

        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
                FALSE,
                pid,
            );
            if handle.is_null() {
                return Err(AppError::access_denied(
                    "Unable to open process for Efficiency Mode (may require Administrator).",
                ));
            }
            let Some(name) = query_handle_basename(handle) else {
                CloseHandle(handle);
                return Err(AppError::access_denied(
                    "Unable to verify target process identity.",
                ));
            };
            if is_protected_process_name(&name) {
                CloseHandle(handle);
                return Err(AppError::protected_process(format!(
                    "Process '{name}' is protected by Windows."
                )));
            }
            let state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: if enabled {
                    PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                } else {
                    0
                },
            };
            let ok = SetProcessInformation(
                handle,
                ProcessPowerThrottling,
                &state as *const _ as *const c_void,
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            CloseHandle(handle);
            if ok == 0 {
                return Err(AppError::io_error(
                    "Windows rejected Efficiency Mode change for this process.",
                ));
            }
        }

        mark_eco_pid(pid, enabled);
        Ok(EcoModeResult {
            pid,
            is_eco_mode: enabled,
        })
    }

    pub fn terminate_process(pid: u32) -> Result<TerminateResult, AppError> {
        let self_pid = unsafe { GetCurrentProcessId() };
        if pid == self_pid {
            return Err(AppError::protected_process(
                "Cannot terminate PC Optimizer itself.",
            ));
        }

        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                FALSE,
                pid,
            );
            if handle.is_null() {
                return Err(AppError::access_denied(
                    "Unable to terminate process (access denied or process already exited).",
                ));
            }
            let Some(name) = query_handle_basename(handle) else {
                CloseHandle(handle);
                return Err(AppError::access_denied(
                    "Unable to verify target process identity.",
                ));
            };
            if is_protected_process_name(&name) {
                CloseHandle(handle);
                return Err(AppError::protected_process(format!(
                    "Refusing to terminate protected Windows process '{name}'."
                )));
            }
            let ok = TerminateProcess(handle, 1);
            CloseHandle(handle);
            if ok == 0 {
                return Err(AppError::io_error("Failed to terminate process."));
            }
        }

        mark_eco_pid(pid, false);
        Ok(TerminateResult {
            pid,
            terminated: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_startup_ids_and_rejects_malformed() {
        assert_eq!(
            parse_startup_id("hkcu_run::Discord").expect("valid"),
            (StartupLocation::HkcuRun, "Discord".to_string())
        );
        assert_eq!(
            parse_startup_id("hklm_run::SecurityHealth").expect("valid"),
            (StartupLocation::HklmRun, "SecurityHealth".to_string())
        );
        assert_eq!(
            parse_startup_id("startup_folder::App.lnk").expect("valid"),
            (StartupLocation::StartupFolder, "App.lnk".to_string())
        );
        assert!(parse_startup_id("invalid::foo").is_err());
        assert!(parse_startup_id("hkcu_run::").is_err());
    }

    #[test]
    fn guards_critical_windows_processes() {
        assert!(is_protected_process_name("explorer.exe"));
        assert!(is_protected_process_name("LSASS.EXE"));
        assert!(!is_protected_process_name("notepad.exe"));
    }
}
