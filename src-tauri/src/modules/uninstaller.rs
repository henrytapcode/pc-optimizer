use crate::models::{
    AppError, CleanResult, InstalledApp, LaunchUninstallResult, LeftoverItem, LeftoverRoot,
    LeftoverTarget,
};
use crate::modules::cleaner;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

const MAX_SUBKEY_LEN: usize = 255;
const MAX_LEFTOVER_ITEMS: usize = 30;
const MIN_FOLDER_NAME_LEN: usize = 3;
const MAX_FOLDER_NAME_LEN: usize = 128;

#[cfg(any(windows, test))]
const BLOCKED_INTERPRETERS: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "rundll32.exe",
];

const PROTECTED_LEFTOVER_NAMES: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "programs",
    "google",
    "mozilla",
    "mozilla firefox",
    "nvidia",
    "nvidia corporation",
    "amd",
    "intel",
    "apple",
    "adobe",
    "common files",
    "package cache",
    "pc-optimizer",
    "com.henrytapcode.pc-optimizer",
    "crashdumps",
    "d3dscache",
    "elevateddiagnostics",
    "iconcache",
];

const GENERIC_PUBLISHER_WORDS: &[&str] = &[
    "inc",
    "llc",
    "ltd",
    "corp",
    "corporation",
    "co",
    "gmbh",
    "sa",
    "limited",
    "technologies",
    "technology",
    "software",
    "systems",
    "solutions",
    "group",
    "studio",
    "studios",
    "labs",
    "international",
    "the",
    "and",
    "for",
    "app",
    "client",
    "desktop",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegRootKind {
    Hklm64,
    Hklm32,
    Hkcu,
}

fn parse_app_id(app_id: &str) -> Result<(RegRootKind, String), AppError> {
    let (kind, subkey) = if let Some(rest) = app_id.strip_prefix("hklm64::") {
        (RegRootKind::Hklm64, rest)
    } else if let Some(rest) = app_id.strip_prefix("hklm32::") {
        (RegRootKind::Hklm32, rest)
    } else if let Some(rest) = app_id.strip_prefix("hkcu::") {
        (RegRootKind::Hkcu, rest)
    } else {
        return Err(AppError::invalid_input("Invalid application ID prefix"));
    };

    if subkey.is_empty() || subkey.len() > MAX_SUBKEY_LEN {
        return Err(AppError::invalid_input("Invalid application ID length"));
    }
    if subkey.contains('\\')
        || subkey.contains('/')
        || subkey.contains('\0')
        || subkey.chars().any(char::is_control)
    {
        return Err(AppError::invalid_input(
            "Invalid characters in application ID",
        ));
    }

    Ok((kind, subkey.to_string()))
}

#[cfg(any(windows, test))]
fn expand_windows_dir_prefix(raw: &str, windows_dir: &Path) -> String {
    let win_str = windows_dir.to_string_lossy();
    let win_trimmed = win_str.trim_end_matches(['\\', '/']);

    for prefix in ["%systemroot%", "%windir%"] {
        if raw
            .get(..prefix.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        {
            let rest = &raw[prefix.len()..];
            if rest.is_empty() || rest.starts_with(['\\', '/']) {
                return format!("{win_trimmed}{rest}");
            }
            return format!("{win_trimmed}\\{rest}");
        }
    }
    raw.to_string()
}

#[cfg(any(windows, test))]
fn is_windows_drive_rooted(path_str: &str) -> bool {
    let b = path_str.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

#[cfg(any(windows, test))]
fn file_name_lower(path_str: &str) -> String {
    path_str
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(path_str)
        .to_ascii_lowercase()
}

#[cfg(any(windows, test))]
fn validate_exe_target(exe_str: &str) -> Result<PathBuf, AppError> {
    if exe_str.is_empty() {
        return Err(AppError::invalid_input("Empty uninstaller executable path"));
    }
    if exe_str.starts_with(r"\\") || exe_str.starts_with("//") {
        return Err(AppError::invalid_input(
            "UNC uninstaller paths are not allowed",
        ));
    }
    if !is_windows_drive_rooted(exe_str) {
        return Err(AppError::invalid_input(
            "Relative uninstaller paths are not allowed",
        ));
    }

    let lower_name = file_name_lower(exe_str);
    if !lower_name.ends_with(".exe") {
        return Err(AppError::invalid_input(
            "Uninstaller target must be a .exe executable",
        ));
    }
    if BLOCKED_INTERPRETERS.contains(&lower_name.as_str()) {
        return Err(AppError::access_denied(format!(
            "Blocked script/interpreter uninstaller: {lower_name}"
        )));
    }

    Ok(PathBuf::from(exe_str))
}

#[cfg(any(windows, test))]
pub(crate) fn parse_uninstall_command(
    raw: &str,
    windows_dir: &Path,
) -> Result<(PathBuf, String), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.chars().any(char::is_control) {
        return Err(AppError::invalid_input("Invalid uninstall command"));
    }

    if let Some(after_open_quote) = trimmed.strip_prefix('"') {
        let Some(close_idx) = after_open_quote.find('"') else {
            return Err(AppError::invalid_input(
                "Unterminated quote in uninstall command",
            ));
        };
        let raw_exe = after_open_quote[..close_idx].trim();
        let raw_args = after_open_quote[close_idx + 1..].trim().to_string();

        if raw_exe.eq_ignore_ascii_case("msiexec") || raw_exe.eq_ignore_ascii_case("msiexec.exe") {
            let msi_path = windows_dir.join("System32").join("msiexec.exe");
            return Ok((msi_path, raw_args));
        }

        let expanded_exe = expand_windows_dir_prefix(raw_exe, windows_dir);
        let exe_path = validate_exe_target(&expanded_exe)?;
        return Ok((exe_path, raw_args));
    }

    let expanded = expand_windows_dir_prefix(trimmed, windows_dir);

    let first_ws = expanded
        .find(char::is_whitespace)
        .unwrap_or(expanded.len());
    let first_tok = &expanded[..first_ws];
    if first_tok.eq_ignore_ascii_case("msiexec") || first_tok.eq_ignore_ascii_case("msiexec.exe") {
        let msi_path = windows_dir.join("System32").join("msiexec.exe");
        let raw_args = expanded[first_ws..].trim().to_string();
        return Ok((msi_path, raw_args));
    }

    let lower = expanded.to_ascii_lowercase();
    let mut search_start = 0usize;
    while let Some(rel_idx) = lower[search_start..].find(".exe") {
        let end_idx = search_start + rel_idx + 4;
        let at_boundary = end_idx == expanded.len()
            || expanded[end_idx..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace);

        if at_boundary {
            let candidate_str = expanded[..end_idx].trim();
            if is_windows_drive_rooted(candidate_str) && Path::new(candidate_str).is_file() {
                let exe_path = validate_exe_target(candidate_str)?;
                let raw_args = expanded[end_idx..].trim().to_string();
                return Ok((exe_path, raw_args));
            }
        }
        search_start = end_idx;
    }

    Err(AppError::invalid_input(
        "Could not resolve a valid .exe uninstaller path",
    ))
}

#[cfg(windows)]
mod win_impl {
    use super::{
        parse_app_id, parse_uninstall_command, RegRootKind, APP_UNINSTALL_SUBKEY,
    };
    use crate::models::{AppError, InstalledApp, LaunchUninstallResult};
    use crate::modules::cleaner;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ,
        REG_SZ,
    };
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const ERROR_ELEVATION_REQUIRED_CODE: u32 = 740;
    const ERROR_CANCELLED_CODE: u32 = 1223;
    const SE_ERR_ACCESSDENIED_CODE: isize = 5;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn decode_wide_z(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    unsafe fn read_reg_string(hkey: HKEY, value_name: &str) -> Option<String> {
        let wide_name = to_wide(value_name);
        let mut buf: Vec<u16> = vec![0u16; 256];
        let mut val_type: u32 = 0;
        let mut byte_len: u32 = (buf.len() * size_of::<u16>()) as u32;

        let mut rc = RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            null(),
            &mut val_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        );

        if rc == ERROR_MORE_DATA && byte_len > 0 {
            let needed_u16 = (byte_len as usize).div_ceil(size_of::<u16>());
            buf.resize(needed_u16, 0);
            byte_len = (buf.len() * size_of::<u16>()) as u32;
            rc = RegQueryValueExW(
                hkey,
                wide_name.as_ptr(),
                null(),
                &mut val_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            );
        }

        if rc != ERROR_SUCCESS || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
            return None;
        }

        let u16_len = ((byte_len as usize) / size_of::<u16>()).min(buf.len());
        Some(decode_wide_z(&buf[..u16_len]))
    }

    unsafe fn read_reg_dword(hkey: HKEY, value_name: &str) -> Option<u32> {
        let wide_name = to_wide(value_name);
        let mut val: u32 = 0;
        let mut val_type: u32 = 0;
        let mut byte_len: u32 = size_of::<u32>() as u32;

        let rc = RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            null(),
            &mut val_type,
            &mut val as *mut u32 as *mut u8,
            &mut byte_len,
        );

        if rc == ERROR_SUCCESS && val_type == REG_DWORD && byte_len == size_of::<u32>() as u32 {
            Some(val)
        } else {
            None
        }
    }

    fn root_params(kind: RegRootKind) -> (HKEY, u32, &'static str, bool) {
        match kind {
            RegRootKind::Hklm64 => (
                HKEY_LOCAL_MACHINE,
                KEY_READ | KEY_WOW64_64KEY,
                "hklm64::",
                true,
            ),
            RegRootKind::Hklm32 => (
                HKEY_LOCAL_MACHINE,
                KEY_READ | KEY_WOW64_32KEY,
                "hklm32::",
                true,
            ),
            RegRootKind::Hkcu => (HKEY_CURRENT_USER, KEY_READ, "hkcu::", false),
        }
    }

    fn read_uninstall_root(kind: RegRootKind) -> Vec<InstalledApp> {
        let (root_hkey, sam_desired, prefix, requires_admin) = root_params(kind);
        let wide_subkey = to_wide(APP_UNINSTALL_SUBKEY);
        let mut parent_hkey: HKEY = null_mut();
        let mut apps = Vec::new();

        unsafe {
            if RegOpenKeyExW(
                root_hkey,
                wide_subkey.as_ptr(),
                0,
                sam_desired,
                &mut parent_hkey,
            ) != ERROR_SUCCESS
            {
                return apps;
            }

            let mut idx: u32 = 0;
            loop {
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let rc = RegEnumKeyExW(
                    parent_hkey,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc == ERROR_MORE_DATA {
                    idx += 1;
                    continue;
                }
                if rc != ERROR_SUCCESS {
                    break;
                }

                let subkey_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let subkey_wide = to_wide(&subkey_name);
                let mut sub_hkey: HKEY = null_mut();

                if RegOpenKeyExW(
                    parent_hkey,
                    subkey_wide.as_ptr(),
                    0,
                    sam_desired,
                    &mut sub_hkey,
                ) == ERROR_SUCCESS
                {
                    let system_component = read_reg_dword(sub_hkey, "SystemComponent").unwrap_or(0);
                    let parent_key = read_reg_string(sub_hkey, "ParentKeyName")
                        .unwrap_or_default()
                        .trim()
                        .to_string();

                    if system_component != 1 && parent_key.is_empty() {
                        let display_name = read_reg_string(sub_hkey, "DisplayName")
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let uninstall_str = read_reg_string(sub_hkey, "UninstallString")
                            .unwrap_or_default()
                            .trim()
                            .to_string();

                        if !display_name.is_empty() && !uninstall_str.is_empty() {
                            let publisher = read_reg_string(sub_hkey, "Publisher")
                                .unwrap_or_default()
                                .trim()
                                .to_string();
                            let version = read_reg_string(sub_hkey, "DisplayVersion")
                                .unwrap_or_default()
                                .trim()
                                .to_string();
                            let estimated_size_bytes = read_reg_dword(sub_hkey, "EstimatedSize")
                                .map(|kb| u64::from(kb).saturating_mul(1024))
                                .unwrap_or(0);
                            let install_location = read_reg_string(sub_hkey, "InstallLocation")
                                .unwrap_or_default()
                                .trim()
                                .to_string();
                            let install_date = read_reg_string(sub_hkey, "InstallDate")
                                .unwrap_or_default()
                                .trim()
                                .to_string();

                            apps.push(InstalledApp {
                                id: format!("{prefix}{subkey_name}"),
                                name: display_name,
                                publisher,
                                version,
                                estimated_size_bytes,
                                install_location,
                                install_date,
                                requires_admin,
                            });
                        }
                    }

                    RegCloseKey(sub_hkey);
                }

                idx += 1;
            }

            RegCloseKey(parent_hkey);
        }

        apps
    }

    pub fn list_installed_apps() -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        apps.extend(read_uninstall_root(RegRootKind::Hklm64));
        apps.extend(read_uninstall_root(RegRootKind::Hklm32));
        apps.extend(read_uninstall_root(RegRootKind::Hkcu));
        apps.sort_by_key(|a| a.name.to_ascii_lowercase());
        apps
    }

    pub fn launch_uninstaller(app_id: &str) -> Result<LaunchUninstallResult, AppError> {
        let (kind, subkey) = parse_app_id(app_id)?;
        let (root_hkey, sam_desired, _, _) = root_params(kind);
        let full_subkey = format!("{APP_UNINSTALL_SUBKEY}\\{subkey}");
        let wide_subkey = to_wide(&full_subkey);

        let raw_uninstall = unsafe {
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(root_hkey, wide_subkey.as_ptr(), 0, sam_desired, &mut hkey)
                != ERROR_SUCCESS
            {
                return Err(AppError::invalid_input(
                    "Installed application entry not found in Registry",
                ));
            }
            let val = read_reg_string(hkey, "UninstallString");
            RegCloseKey(hkey);
            val.unwrap_or_default()
        };

        if raw_uninstall.trim().is_empty() {
            return Err(AppError::invalid_input(
                "Application has no UninstallString",
            ));
        }

        let windows_dir = cleaner::windows_dir_path();
        let (exe_path, raw_args) = parse_uninstall_command(&raw_uninstall, &windows_dir)?;
        if !Path::new(&exe_path).is_file() {
            return Err(AppError::io_error("Uninstaller executable not found"));
        }

        let exe_str = exe_path.to_string_lossy();
        let exe_wide = to_wide(&exe_str);
        let cmdline = if raw_args.is_empty() {
            format!("\"{exe_str}\"")
        } else {
            format!("\"{exe_str}\" {raw_args}")
        };
        let mut cmdline_wide = to_wide(&cmdline);

        unsafe {
            let mut si: STARTUPINFOW = zeroed();
            si.cb = size_of::<STARTUPINFOW>() as u32;
            let mut pi: PROCESS_INFORMATION = zeroed();

            let ok = CreateProcessW(
                exe_wide.as_ptr(),
                cmdline_wide.as_mut_ptr(),
                null(),
                null(),
                0,
                0,
                null::<c_void>(),
                null(),
                &si,
                &mut pi,
            );

            if ok != 0 {
                CloseHandle(pi.hProcess);
                CloseHandle(pi.hThread);
                return Ok(LaunchUninstallResult {
                    id: app_id.to_string(),
                    launched: true,
                    used_elevation: false,
                });
            }

            let err = GetLastError();
            if err != ERROR_ELEVATION_REQUIRED_CODE {
                return Err(AppError::io_error(format!(
                    "Failed to start uninstaller process (Win32 error {err})"
                )));
            }

            let verb_wide = to_wide("runas");
            let args_wide = to_wide(&raw_args);
            let args_ptr = if raw_args.is_empty() {
                null()
            } else {
                args_wide.as_ptr()
            };

            let ret = ShellExecuteW(
                null_mut(),
                verb_wide.as_ptr(),
                exe_wide.as_ptr(),
                args_ptr,
                null(),
                SW_SHOWNORMAL,
            );

            let ret_code = ret as isize;
            if ret_code > 32 {
                return Ok(LaunchUninstallResult {
                    id: app_id.to_string(),
                    launched: true,
                    used_elevation: true,
                });
            }

            let se_err = GetLastError();
            if se_err == ERROR_CANCELLED_CODE || ret_code == SE_ERR_ACCESSDENIED_CODE {
                return Err(AppError::access_denied(
                    "Elevation was cancelled or denied",
                ));
            }

            Err(AppError::io_error(format!(
                "Failed to launch elevated uninstaller (code {ret_code}, Win32 error {se_err})"
            )))
        }
    }
}

#[cfg(windows)]
const APP_UNINSTALL_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

#[cfg(not(windows))]
mod non_win_impl {
    use super::parse_app_id;
    use crate::models::{AppError, InstalledApp, LaunchUninstallResult};

    pub fn list_installed_apps() -> Vec<InstalledApp> {
        Vec::new()
    }

    pub fn launch_uninstaller(app_id: &str) -> Result<LaunchUninstallResult, AppError> {
        let _ = parse_app_id(app_id)?;
        Err(AppError::io_error(
            "App uninstaller is only supported on Windows",
        ))
    }
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    #[cfg(windows)]
    {
        win_impl::list_installed_apps()
    }
    #[cfg(not(windows))]
    {
        non_win_impl::list_installed_apps()
    }
}

pub fn launch_uninstaller(app_id: &str) -> Result<LaunchUninstallResult, AppError> {
    #[cfg(windows)]
    {
        win_impl::launch_uninstaller(app_id)
    }
    #[cfg(not(windows))]
    {
        non_win_impl::launch_uninstaller(app_id)
    }
}

fn program_data_dir() -> PathBuf {
    let win_dir = cleaner::windows_dir_path();
    let mut drive_root = PathBuf::new();
    for comp in win_dir.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => drive_root.push(comp),
            _ => break,
        }
    }
    if drive_root.as_os_str().is_empty() {
        PathBuf::from(r"C:\ProgramData")
    } else {
        drive_root.join("ProgramData")
    }
}

fn resolve_leftover_root(root: LeftoverRoot) -> Option<PathBuf> {
    match root {
        LeftoverRoot::LocalAppData => dirs::data_local_dir(),
        LeftoverRoot::RoamingAppData => dirs::data_dir(),
        LeftoverRoot::ProgramData => Some(program_data_dir()),
    }
}

fn is_protected_leftover_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    PROTECTED_LEFTOVER_NAMES.contains(&lower.as_str())
}

fn validate_folder_name(name: &str) -> Result<(), AppError> {
    if !(MIN_FOLDER_NAME_LEN..=MAX_FOLDER_NAME_LEN).contains(&name.len()) {
        return Err(AppError::invalid_input(
            "Leftover folder name length out of range",
        ));
    }
    if name == "."
        || name == ".."
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.chars().any(char::is_control)
    {
        return Err(AppError::invalid_input(
            "Invalid characters in leftover folder name",
        ));
    }
    if is_protected_leftover_name(name) {
        return Err(AppError::access_denied(format!(
            "Protected folder cannot be deleted: {name}"
        )));
    }
    Ok(())
}

fn normalize_compact(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn build_search_tokens(app_name: &str, publisher: Option<&str>) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut push_unique = |tok: String| {
        if !tok.is_empty() && !tokens.contains(&tok) {
            tokens.push(tok);
        }
    };

    let app_compact = normalize_compact(app_name);
    if app_compact.len() >= 3 || (app_name.trim().len() >= 2 && app_compact.len() >= 2) {
        push_unique(app_compact);
    }

    for word in app_name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let lower = word.to_ascii_lowercase();
        if lower.len() >= 4
            && !GENERIC_PUBLISHER_WORDS.contains(&lower.as_str())
            && !is_protected_leftover_name(&lower)
        {
            push_unique(lower);
        }
    }

    if let Some(pub_raw) = publisher {
        let pub_trimmed = pub_raw.trim();
        if !pub_trimmed.is_empty() && !is_protected_leftover_name(pub_trimmed) {
            let meaningful: String = pub_trimmed
                .split(|c: char| !c.is_ascii_alphanumeric())
                .map(str::to_ascii_lowercase)
                .filter(|w| !w.is_empty() && !GENERIC_PUBLISHER_WORDS.contains(&w.as_str()))
                .collect();
            if meaningful.len() >= 3 && !is_protected_leftover_name(&meaningful) {
                push_unique(meaningful);
            }
        }
    }

    tokens
}

fn matches_leftover_tokens(folder_name: &str, tokens: &[String]) -> bool {
    let folder_compact = normalize_compact(folder_name);
    if folder_compact.len() < 2 {
        return false;
    }
    tokens.iter().any(|tok| {
        folder_compact == *tok || (tok.len() >= 4 && folder_compact.contains(tok.as_str()))
    })
}

pub fn scan_app_leftovers(
    app_name: &str,
    publisher: Option<&str>,
) -> Result<Vec<LeftoverItem>, AppError> {
    let trimmed = app_name.trim();
    if trimmed.len() < 2 {
        return Err(AppError::invalid_input(
            "App name must be at least 2 characters",
        ));
    }

    let tokens = build_search_tokens(trimmed, publisher);
    if tokens.is_empty() {
        return Ok(Vec::new());
    }

    let roots = [
        LeftoverRoot::LocalAppData,
        LeftoverRoot::RoamingAppData,
        LeftoverRoot::ProgramData,
    ];

    let mut items = Vec::new();
    let mut seen: HashSet<(LeftoverRoot, String)> = HashSet::new();

    for root in roots {
        let Some(root_path) = resolve_leftover_root(root) else {
            continue;
        };
        if !root_path.is_dir() || cleaner::is_reparse_or_symlink(&root_path) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root_path) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if cleaner::is_reparse_or_symlink(&path) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }

            let Some(folder_name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if is_protected_leftover_name(&folder_name) {
                continue;
            }
            if !matches_leftover_tokens(&folder_name, &tokens) {
                continue;
            }
            if !seen.insert((root, folder_name.to_ascii_lowercase())) {
                continue;
            }

            let (size_bytes, file_count) = cleaner::scan_directory(&path, &[]);
            items.push(LeftoverItem {
                root,
                folder_name,
                full_path: path.to_string_lossy().into_owned(),
                size_bytes,
                file_count,
            });
        }
    }

    items.sort_by_key(|item| std::cmp::Reverse(item.size_bytes));
    items.truncate(MAX_LEFTOVER_ITEMS);
    Ok(items)
}

pub fn clean_app_leftovers(targets: &[LeftoverTarget]) -> Result<CleanResult, AppError> {
    if targets.is_empty() {
        return Err(AppError::invalid_input("No leftover targets specified"));
    }

    for target in targets {
        validate_folder_name(&target.folder_name)?;
    }

    let start = Instant::now();
    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut requires_elevation_ids: Vec<String> = Vec::new();
    let mut seen: HashSet<(LeftoverRoot, String)> = HashSet::new();

    for target in targets {
        if !seen.insert((target.root, target.folder_name.to_ascii_lowercase())) {
            continue;
        }
        let Some(root_path) = resolve_leftover_root(target.root) else {
            continue;
        };
        if !root_path.is_dir() || cleaner::is_reparse_or_symlink(&root_path) {
            skipped_files = skipped_files.saturating_add(1);
            continue;
        }

        let target_path = root_path.join(&target.folder_name);
        if !target_path.exists() {
            continue;
        }

        if cleaner::is_reparse_or_symlink(&target_path)
            || cleaner::has_reparse_in_lineage(&root_path, &target_path)
        {
            skipped_files = skipped_files.saturating_add(1);
            continue;
        }

        let (freed, deleted, skipped, perm_denied) =
            cleaner::clean_directory_tree_and_root(&root_path, &target_path);
        freed_bytes = freed_bytes.saturating_add(freed);
        deleted_files = deleted_files.saturating_add(deleted);
        skipped_files = skipped_files.saturating_add(skipped);
        if perm_denied && !requires_elevation_ids.contains(&target.folder_name) {
            requires_elevation_ids.push(target.folder_name.clone());
        }
    }

    Ok(CleanResult {
        freed_bytes,
        deleted_files,
        skipped_files,
        requires_elevation_ids,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_uninstall_command_quoted_and_args() {
        let win = Path::new(r"C:\Windows");
        let (exe, args) =
            parse_uninstall_command(r#""C:\Program Files\My App\uninstall.exe" /S --quiet"#, win)
                .unwrap();
        assert_eq!(exe, PathBuf::from(r"C:\Program Files\My App\uninstall.exe"));
        assert_eq!(args, "/S --quiet");
    }

    #[test]
    fn parse_uninstall_command_bare_msiexec() {
        let win = Path::new(r"C:\Windows");
        let (exe, args) = parse_uninstall_command("MsiExec.exe /X{1234-ABCD} /qn", win).unwrap();
        assert_eq!(exe, PathBuf::from(r"C:\Windows\System32\msiexec.exe"));
        assert_eq!(args, "/X{1234-ABCD} /qn");

        let (exe2, args2) = parse_uninstall_command("msiexec /i {9999}", win).unwrap();
        assert_eq!(exe2, PathBuf::from(r"C:\Windows\System32\msiexec.exe"));
        assert_eq!(args2, "/i {9999}");
    }

    #[test]
    fn parse_uninstall_command_expands_system_root_and_windir() {
        let win = Path::new(r"D:\WinOS");
        let (exe, args) =
            parse_uninstall_command(r#""%SystemRoot%\System32\msiexec.exe" /x {ABCD}"#, win)
                .unwrap();
        assert_eq!(exe, PathBuf::from(r"D:\WinOS\System32\msiexec.exe"));
        assert_eq!(args, "/x {ABCD}");

        let (exe2, args2) =
            parse_uninstall_command(r#""%WINDIR%\uninst.exe""#, win).unwrap();
        assert_eq!(exe2, PathBuf::from(r"D:\WinOS\uninst.exe"));
        assert_eq!(args2, "");
    }

    #[test]
    fn parse_uninstall_command_blocks_interpreters() {
        let win = Path::new(r"C:\Windows");
        for interp in [
            r#""C:\Windows\System32\cmd.exe" /c del foo"#,
            r#""C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -Command x"#,
            r#""C:\Program Files\PowerShell\7\pwsh.exe" -File a.ps1"#,
            r#""C:\Windows\System32\wscript.exe" a.vbs"#,
            r#""C:\Windows\System32\cscript.exe" a.vbs"#,
            r#""C:\Windows\System32\mshta.exe" http://example.com"#,
            r#""C:\Windows\System32\rundll32.exe" foo.dll,Bar"#,
        ] {
            let res = parse_uninstall_command(interp, win);
            assert!(res.is_err(), "expected interpreter to be blocked: {interp}");
        }
    }

    #[test]
    fn parse_uninstall_command_rejects_unc_relative_and_non_exe() {
        let win = Path::new(r"C:\Windows");
        assert!(parse_uninstall_command(r#""\\server\share\uninst.exe""#, win).is_err());
        assert!(parse_uninstall_command(r#""//server/share/uninst.exe""#, win).is_err());
        assert!(parse_uninstall_command(r#""uninstall.exe" /S"#, win).is_err());
        assert!(parse_uninstall_command(r#"".\sub\uninstall.exe""#, win).is_err());
        assert!(parse_uninstall_command(r#""C:\App\uninstall.bat""#, win).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn parse_uninstall_command_unquoted_with_spaces_on_disk() {
        let base = std::env::temp_dir().join("pc_opt_uninstaller_test dir");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let exe_file = base.join("setup uninst.exe");
        fs::write(&exe_file, b"stub").unwrap();

        let cmd = format!("{} /SILENT", exe_file.display());
        let (parsed_exe, parsed_args) =
            parse_uninstall_command(&cmd, Path::new(r"C:\Windows")).unwrap();
        assert_eq!(parsed_exe, exe_file);
        assert_eq!(parsed_args, "/SILENT");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parse_app_id_validates_prefix_and_rejects_traversal() {
        assert_eq!(
            parse_app_id("hklm64::7-Zip").unwrap(),
            (RegRootKind::Hklm64, "7-Zip".to_string())
        );
        assert_eq!(
            parse_app_id("hklm32::VLC media player").unwrap(),
            (RegRootKind::Hklm32, "VLC media player".to_string())
        );
        assert_eq!(
            parse_app_id("hkcu::Discord").unwrap(),
            (RegRootKind::Hkcu, "Discord".to_string())
        );

        assert!(parse_app_id("hkcr::Foo").is_err());
        assert!(parse_app_id("hklm64::").is_err());
        assert!(parse_app_id("hklm64::..\\Run").is_err());
        assert!(parse_app_id("hkcu::a/b").is_err());
        assert!(parse_app_id("hkcu::a\0b").is_err());
        assert!(parse_app_id("hkcu::a\nb").is_err());
        let too_long = format!("hkcu::{}", "a".repeat(256));
        assert!(parse_app_id(&too_long).is_err());
    }

    #[test]
    fn protected_denylist_enforcement() {
        for protected in [
            "Microsoft",
            "windows",
            "Packages",
            "Temp",
            "Programs",
            "Google",
            "Mozilla",
            "Mozilla Firefox",
            "NVIDIA",
            "NVIDIA Corporation",
            "AMD",
            "Intel",
            "Apple",
            "Adobe",
            "Common Files",
            "Package Cache",
            "PC-Optimizer",
            "com.henrytapcode.pc-optimizer",
            "CrashDumps",
            "D3DSCache",
            "ElevatedDiagnostics",
            "IconCache",
        ] {
            assert!(
                is_protected_leftover_name(protected),
                "expected protected: {protected}"
            );
        }
        assert!(!is_protected_leftover_name("SomeRandomApp"));
    }

    #[test]
    fn validate_folder_name_rejects_traversal_and_protected() {
        assert!(validate_folder_name("MyOldApp").is_ok());
        assert!(validate_folder_name("ab").is_err());
        assert!(validate_folder_name(&"x".repeat(129)).is_err());
        assert!(validate_folder_name(".").is_err());
        assert!(validate_folder_name("..").is_err());
        assert!(validate_folder_name("foo..bar").is_err());
        assert!(validate_folder_name("foo/bar").is_err());
        assert!(validate_folder_name(r"foo\bar").is_err());
        assert!(validate_folder_name("foo\0bar").is_err());
        assert!(validate_folder_name("foo\nbar").is_err());
        assert!(validate_folder_name("Windows").is_err());
        assert!(validate_folder_name("Microsoft").is_err());
    }
}
