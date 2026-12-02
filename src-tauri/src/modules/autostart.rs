use crate::models::{AppError, AutostartStatus};
use crate::modules::{cleaner, ram};
use std::path::{Path, PathBuf};

#[cfg(any(windows, test))]
const ELEVATED_TASK_NAME: &str = r"\PcOptimizerAutoStart";

#[cfg(windows)]
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "PcOptimizer";

#[cfg(any(windows, test))]
fn normalize_exe_path(path: &Path) -> Result<String, AppError> {
    let cleaned = cleaner::strip_verbatim_and_reject_unc(path)
        .ok_or_else(|| AppError::invalid_input("Executable path cannot be a UNC network path."))?;
    let raw = cleaned
        .to_str()
        .ok_or_else(|| AppError::invalid_input("Executable path is not valid UTF-8."))?
        .trim();
    if raw.is_empty()
        || raw.contains('"')
        || raw.chars().any(|c| c.is_control())
        || !Path::new(raw).is_absolute()
    {
        return Err(AppError::invalid_input(
            "Executable path contains invalid characters or is not absolute.",
        ));
    }
    Ok(raw.to_string())
}

#[cfg(any(windows, test))]
fn format_run_command(exe_path: &Path) -> Result<String, AppError> {
    let exe = normalize_exe_path(exe_path)?;
    Ok(format!("\"{exe}\" --minimized"))
}

#[cfg(any(windows, test))]
fn format_schtasks_create_params(exe_path: &Path) -> Result<String, AppError> {
    let exe = normalize_exe_path(exe_path)?;
    Ok(format!(
        "/Create /F /RL HIGHEST /SC ONLOGON /TN {ELEVATED_TASK_NAME} /TR \"\\\"{exe}\\\" --minimized\""
    ))
}

#[cfg(windows)]
fn resolve_current_exe() -> Result<PathBuf, AppError> {
    let raw = std::env::current_exe()
        .map_err(|err| AppError::io_error(format!("Failed to locate current executable: {err}")))?;
    let canonical = std::fs::canonicalize(&raw).unwrap_or(raw);
    cleaner::strip_verbatim_and_reject_unc(&canonical)
        .ok_or_else(|| AppError::invalid_input("Executable cannot reside on a UNC network path."))
}

pub fn get_autostart_status() -> AutostartStatus {
    AutostartStatus {
        launch_at_startup: win32::is_run_key_enabled(),
        elevated_task_enabled: win32::is_elevated_task_enabled(),
        is_elevated: ram::is_elevated(),
    }
}

pub fn set_launch_at_startup(enabled: bool) -> Result<AutostartStatus, AppError> {
    win32::set_run_key(enabled)?;
    Ok(get_autostart_status())
}

pub fn set_elevated_startup_task(enabled: bool) -> Result<AutostartStatus, AppError> {
    win32::set_elevated_task(enabled)?;
    if enabled {
        // Avoid launching two instances on login when switching to the elevated task.
        let _ = win32::set_run_key(false);
    }
    Ok(get_autostart_status())
}

pub fn relaunch_as_admin(minimized: bool) -> Result<bool, AppError> {
    if ram::is_elevated() {
        return Ok(false);
    }
    win32::relaunch_elevated(minimized)
}

#[cfg(windows)]
mod win32 {
    use super::{
        format_run_command, format_schtasks_create_params, normalize_exe_path,
        resolve_current_exe, ELEVATED_TASK_NAME, RUN_SUBKEY, RUN_VALUE_NAME,
    };
    use crate::models::AppError;
    use crate::modules::{cleaner, ram};
    use std::mem::size_of;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{
        GetLastError, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const ERROR_CANCELLED_CODE: u32 = 1223;
    const SE_ERR_ACCESSDENIED_CODE: isize = 5;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn schtasks_path() -> PathBuf {
        cleaner::windows_dir_path()
            .join("System32")
            .join("schtasks.exe")
    }

    pub fn is_run_key_enabled() -> bool {
        let wide_subkey = to_wide(RUN_SUBKEY);
        let wide_name = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = null_mut();

        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide_subkey.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            ) != ERROR_SUCCESS
            {
                return false;
            }

            let mut val_type: u32 = 0;
            let mut byte_len: u32 = 0;
            let rc = RegQueryValueExW(
                hkey,
                wide_name.as_ptr(),
                null(),
                &mut val_type,
                null_mut(),
                &mut byte_len,
            );
            RegCloseKey(hkey);

            rc == ERROR_SUCCESS
                && (val_type == REG_SZ || val_type == REG_EXPAND_SZ)
                && byte_len > size_of::<u16>() as u32
        }
    }

    pub fn set_run_key(enabled: bool) -> Result<(), AppError> {
        let wide_subkey = to_wide(RUN_SUBKEY);
        let wide_name = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = null_mut();

        unsafe {
            let rc = RegCreateKeyExW(
                HKEY_CURRENT_USER,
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
                    "Access denied while opening HKCU Run registry key.",
                ));
            }
            if rc != ERROR_SUCCESS {
                return Err(AppError::io_error(format!(
                    "Failed to open HKCU Run registry key (code {rc})."
                )));
            }

            let op_rc = if enabled {
                let exe = match resolve_current_exe() {
                    Ok(p) => p,
                    Err(err) => {
                        RegCloseKey(hkey);
                        return Err(err);
                    }
                };
                let cmd = match format_run_command(&exe) {
                    Ok(c) => c,
                    Err(err) => {
                        RegCloseKey(hkey);
                        return Err(err);
                    }
                };
                let wide_cmd = to_wide(&cmd);
                RegSetValueExW(
                    hkey,
                    wide_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide_cmd.as_ptr().cast::<u8>(),
                    (wide_cmd.len() * size_of::<u16>()) as u32,
                )
            } else {
                let del_rc = RegDeleteValueW(hkey, wide_name.as_ptr());
                if del_rc == ERROR_FILE_NOT_FOUND {
                    ERROR_SUCCESS
                } else {
                    del_rc
                }
            };

            RegCloseKey(hkey);

            if op_rc == ERROR_ACCESS_DENIED {
                return Err(AppError::access_denied(
                    "Access denied while updating HKCU Run startup value.",
                ));
            }
            if op_rc != ERROR_SUCCESS {
                return Err(AppError::io_error(format!(
                    "Failed to update HKCU Run startup value (code {op_rc})."
                )));
            }
        }

        Ok(())
    }

    pub fn is_elevated_task_enabled() -> bool {
        let exe = schtasks_path();
        Command::new(exe)
            .args(["/Query", "/TN", ELEVATED_TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn set_elevated_task(enabled: bool) -> Result<(), AppError> {
        let schtasks = schtasks_path();
        if !schtasks.is_file() {
            return Err(AppError::io_error(
                "System32\\schtasks.exe was not found on this system.",
            ));
        }

        if ram::is_elevated() {
            let mut cmd = Command::new(&schtasks);
            cmd.creation_flags(CREATE_NO_WINDOW);
            if enabled {
                let exe = resolve_current_exe()?;
                let tr_cmd = format_run_command(&exe)?;
                cmd.args([
                    "/Create",
                    "/F",
                    "/RL",
                    "HIGHEST",
                    "/SC",
                    "ONLOGON",
                    "/TN",
                    ELEVATED_TASK_NAME,
                    "/TR",
                    &tr_cmd,
                ]);
            } else {
                cmd.args(["/Delete", "/F", "/TN", ELEVATED_TASK_NAME]);
            }

            let output = cmd
                .output()
                .map_err(|err| AppError::io_error(format!("Failed to execute schtasks: {err}")))?;
            if output.status.success() || (!enabled && !is_elevated_task_enabled()) {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(AppError::io_error(if stderr.is_empty() {
                "Failed to update elevated startup scheduled task.".to_string()
            } else {
                format!("schtasks failed: {stderr}")
            }));
        }

        let params = if enabled {
            let exe = resolve_current_exe()?;
            format_schtasks_create_params(&exe)?
        } else {
            format!("/Delete /F /TN {ELEVATED_TASK_NAME}")
        };

        let verb_wide = to_wide("runas");
        let file_wide = to_wide(&schtasks.to_string_lossy());
        let params_wide = to_wide(&params);

        let ret_code = unsafe {
            ShellExecuteW(
                null_mut(),
                verb_wide.as_ptr(),
                file_wide.as_ptr(),
                params_wide.as_ptr(),
                null(),
                SW_HIDE,
            ) as isize
        };

        if ret_code <= 32 {
            let se_err = unsafe { GetLastError() };
            if se_err == ERROR_CANCELLED_CODE || ret_code == SE_ERR_ACCESSDENIED_CODE {
                return Err(AppError::access_denied(
                    "Administrator permission was cancelled or denied.",
                ));
            }
            return Err(AppError::io_error(format!(
                "Failed to launch elevated schtasks (code {ret_code}, Win32 error {se_err})."
            )));
        }

        // Wait briefly for the elevated schtasks process to apply the change.
        for _ in 0..16 {
            if is_elevated_task_enabled() == enabled {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(150));
        }

        if is_elevated_task_enabled() == enabled {
            Ok(())
        } else {
            Err(AppError::io_error(
                "Scheduled task state did not update after elevation.",
            ))
        }
    }

    pub fn relaunch_elevated(minimized: bool) -> Result<bool, AppError> {
        let exe = resolve_current_exe()?;
        let exe_str = normalize_exe_path(&exe)?;
        let verb_wide = to_wide("runas");
        let exe_wide = to_wide(&exe_str);
        let params_wide = to_wide("--minimized");
        let params_ptr = if minimized {
            params_wide.as_ptr()
        } else {
            null()
        };

        let ret_code = unsafe {
            ShellExecuteW(
                null_mut(),
                verb_wide.as_ptr(),
                exe_wide.as_ptr(),
                params_ptr,
                null(),
                SW_SHOWNORMAL,
            ) as isize
        };

        if ret_code > 32 {
            return Ok(true);
        }

        let se_err = unsafe { GetLastError() };
        if se_err == ERROR_CANCELLED_CODE || ret_code == SE_ERR_ACCESSDENIED_CODE {
            return Err(AppError::access_denied(
                "UAC elevation was cancelled or denied.",
            ));
        }

        Err(AppError::io_error(format!(
            "Failed to relaunch as administrator (code {ret_code}, Win32 error {se_err})."
        )))
    }
}

#[cfg(not(windows))]
mod win32 {
    use crate::models::AppError;

    pub fn is_run_key_enabled() -> bool {
        false
    }

    pub fn set_run_key(_enabled: bool) -> Result<(), AppError> {
        Err(AppError::io_error(
            "Startup registration is only supported on Windows.",
        ))
    }

    pub fn is_elevated_task_enabled() -> bool {
        false
    }

    pub fn set_elevated_task(_enabled: bool) -> Result<(), AppError> {
        Err(AppError::io_error(
            "Elevated scheduled tasks are only supported on Windows.",
        ))
    }

    pub fn relaunch_elevated(_minimized: bool) -> Result<bool, AppError> {
        Err(AppError::io_error(
            "Administrator relaunch is only supported on Windows.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_run_and_schtasks_commands_safely() {
        let path = Path::new(r"C:\Program Files\PC Optimizer\pc-optimizer.exe");
        let run_cmd = format_run_command(path).expect("valid exe path");
        assert_eq!(
            run_cmd,
            r#""C:\Program Files\PC Optimizer\pc-optimizer.exe" --minimized"#
        );

        let schtasks = format_schtasks_create_params(path).expect("valid schtasks params");
        assert!(schtasks.contains("/RL HIGHEST /SC ONLOGON /TN \\PcOptimizerAutoStart"));
        assert!(schtasks.contains(
            r#"/TR "\"C:\Program Files\PC Optimizer\pc-optimizer.exe\" --minimized""#
        ));
    }

    #[test]
    fn strips_verbatim_prefix_and_rejects_unsafe_paths() {
        let verbatim = Path::new(r"\\?\C:\Tools\pc-optimizer.exe");
        assert_eq!(
            format_run_command(verbatim).expect("verbatim stripped"),
            r#""C:\Tools\pc-optimizer.exe" --minimized"#
        );

        assert!(format_run_command(Path::new(r"\\server\share\app.exe")).is_err());
        assert!(format_run_command(Path::new("relative\\app.exe")).is_err());
        assert!(format_run_command(Path::new("C:\\Bad\"Quote\\app.exe")).is_err());
        assert!(format_run_command(Path::new("C:\\Bad\nLine\\app.exe")).is_err());
    }

    #[test]
    fn get_autostart_status_smoke() {
        let status = get_autostart_status();
        let _ = (
            status.launch_at_startup,
            status.elevated_task_enabled,
            status.is_elevated,
        );
    }
}
