use crate::models::{AppError, CleanResult, JunkCategory, JunkGroup, JunkScanResult};
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_WALK_DEPTH: usize = 16;
const MAX_TREE_CLEAN_DEPTH: usize = 64;

pub const ALLOWED_CATEGORY_IDS: &[&str] = &[
    "user_temp",
    "win_temp",
    "thumbnails",
    "dx_shader",
    "crash_dumps",
    "recycle_bin",
    "chrome_cache",
    "edge_cache",
    "brave_cache",
    "firefox_cache",
];

struct CategoryRule {
    id: &'static str,
    name: &'static str,
    group: JunkGroup,
    requires_admin: bool,
    description: &'static str,
    paths: Vec<PathBuf>,
    filename_prefixes: &'static [&'static str],
    is_recycle_bin: bool,
}

pub(crate) fn is_reparse_or_symlink(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return true;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

pub(crate) fn strip_verbatim_and_reject_unc(path: &Path) -> Option<PathBuf> {
    let raw = path.to_str()?;
    if raw
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case(r"\\?\UNC\"))
    {
        return None;
    }
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        if stripped.starts_with(r"\\") || stripped.starts_with("//") {
            return None;
        }
        return Some(PathBuf::from(stripped));
    }
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return None;
    }
    Some(path.to_path_buf())
}

pub(crate) fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn matches_prefix(path: &Path, prefixes: &[&str]) -> bool {
    if prefixes.is_empty() {
        return true;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    prefixes.iter().any(|p| lower.starts_with(p))
}

pub(crate) fn scan_directory_depth(root: &Path, prefixes: &[&str], max_depth: usize) -> (u64, u64) {
    if !root.exists() || is_reparse_or_symlink(root) {
        return (0, 0);
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];

    while let Some((dir, depth)) = stack.pop() {
        if depth > max_depth {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_reparse_or_symlink(&path) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                if prefixes.is_empty() {
                    stack.push((path, depth + 1));
                }
            } else if meta.is_file() && matches_prefix(&path, prefixes) {
                total_bytes = total_bytes.saturating_add(meta.len());
                total_files = total_files.saturating_add(1);
            }
        }
    }

    (total_bytes, total_files)
}

pub(crate) fn scan_directory(root: &Path, prefixes: &[&str]) -> (u64, u64) {
    scan_directory_depth(root, prefixes, MAX_WALK_DEPTH)
}

pub(crate) fn has_reparse_in_lineage(root: &Path, target: &Path) -> bool {
    if is_reparse_or_symlink(root) {
        return true;
    }
    let Ok(rel) = target.strip_prefix(root) else {
        return true;
    };
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        cur.push(comp);
        if is_reparse_or_symlink(&cur) {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn delete_handle_checked(path: &Path, is_dir: bool, expect_reparse: bool) -> Result<(), ErrorKind> {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FileDispositionInfo, GetFileInformationByHandle, SetFileInformationByHandle,
        BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let flags = if is_dir {
        FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS
    } else {
        FILE_FLAG_OPEN_REPARSE_POINT
    };

    unsafe {
        let handle = CreateFileW(
            wide.as_ptr(),
            DELETE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(if GetLastError() == ERROR_ACCESS_DENIED {
                ErrorKind::PermissionDenied
            } else {
                ErrorKind::Other
            });
        }

        let mut info: BY_HANDLE_FILE_INFORMATION = zeroed();
        let attr_ok = GetFileInformationByHandle(handle, &mut info) != 0;
        let is_reparse = (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        if !attr_ok || is_reparse != expect_reparse {
            CloseHandle(handle);
            return Err(ErrorKind::PermissionDenied);
        }

        let disp = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        let set_ok = SetFileInformationByHandle(
            handle,
            FileDispositionInfo,
            &disp as *const _ as *const c_void,
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        ) != 0;
        let last_err = GetLastError();
        CloseHandle(handle);

        if set_ok {
            Ok(())
        } else if last_err == ERROR_ACCESS_DENIED {
            Err(ErrorKind::PermissionDenied)
        } else {
            Err(ErrorKind::Other)
        }
    }
}

#[cfg(windows)]
pub(crate) fn safe_delete_non_reparse(path: &Path, is_dir: bool) -> Result<(), ErrorKind> {
    delete_handle_checked(path, is_dir, false)
}

#[cfg(not(windows))]
pub(crate) fn safe_delete_non_reparse(path: &Path, is_dir: bool) -> Result<(), ErrorKind> {
    if is_reparse_or_symlink(path) {
        return Err(ErrorKind::PermissionDenied);
    }
    let res = if is_dir {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    };
    res.map_err(|e| e.kind())
}

#[cfg(windows)]
fn unlink_reparse_entry(path: &Path, is_dir_link: bool) -> Result<(), ErrorKind> {
    delete_handle_checked(path, is_dir_link, true)
}

#[cfg(not(windows))]
fn unlink_reparse_entry(path: &Path, _is_dir_link: bool) -> Result<(), ErrorKind> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Err(ErrorKind::NotFound);
    };
    if !meta.file_type().is_symlink() {
        return Err(ErrorKind::PermissionDenied);
    }
    fs::remove_file(path).map_err(|e| e.kind())
}

#[cfg(windows)]
fn is_reparse_dir_entry(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
    (meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY) != 0
}

#[cfg(not(windows))]
fn is_reparse_dir_entry(_meta: &fs::Metadata) -> bool {
    false
}

pub(crate) fn clean_directory(root: &Path, prefixes: &[&str]) -> (u64, u64, u64, bool) {
    if !root.exists() || is_reparse_or_symlink(root) {
        return (0, 0, 0, false);
    }

    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut permission_denied = false;

    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut subdirs_to_prune: Vec<PathBuf> = Vec::new();

    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_WALK_DEPTH || has_reparse_in_lineage(root, &dir) {
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                if e.kind() == ErrorKind::PermissionDenied {
                    permission_denied = true;
                }
                continue;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if is_reparse_or_symlink(&path) {
                skipped_files += 1;
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                skipped_files += 1;
                continue;
            };
            if meta.is_dir() {
                if prefixes.is_empty() {
                    subdirs_to_prune.push(path.clone());
                    stack.push((path, depth + 1));
                }
            } else if meta.is_file() && matches_prefix(&path, prefixes) {
                let len = meta.len();
                match safe_delete_non_reparse(&path, false) {
                    Ok(()) => {
                        freed_bytes = freed_bytes.saturating_add(len);
                        deleted_files = deleted_files.saturating_add(1);
                    }
                    Err(kind) => {
                        if kind == ErrorKind::PermissionDenied {
                            permission_denied = true;
                        }
                        skipped_files = skipped_files.saturating_add(1);
                    }
                }
            }
        }
    }

    // Remove now-empty non-reparse subdirectories bottom-up while always preserving `root`.
    for dir in subdirs_to_prune.into_iter().rev() {
        if !has_reparse_in_lineage(root, &dir) {
            let _ = safe_delete_non_reparse(&dir, true);
        }
    }

    (freed_bytes, deleted_files, skipped_files, permission_denied)
}

/// Safely removes `target_dir` and all of its contents up to depth 64.
/// Verifies `target_dir` and every ancestor back to `allowed_ancestor` are non-reparse.
/// Unlinks child junctions/symlinks (e.g. `pnpm` `node_modules`) without ever descending into them.
pub(crate) fn clean_directory_tree_and_root(
    allowed_ancestor: &Path,
    target_dir: &Path,
) -> (u64, u64, u64, bool) {
    if !target_dir.exists()
        || is_reparse_or_symlink(target_dir)
        || has_reparse_in_lineage(allowed_ancestor, target_dir)
    {
        return (0, 0, 1, false);
    }

    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut permission_denied = false;

    let mut stack: Vec<(PathBuf, usize)> = vec![(target_dir.to_path_buf(), 0)];
    let mut subdirs_to_prune: Vec<PathBuf> = Vec::new();

    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_TREE_CLEAN_DEPTH || has_reparse_in_lineage(target_dir, &dir) {
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                if e.kind() == ErrorKind::PermissionDenied {
                    permission_denied = true;
                }
                continue;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                skipped_files = skipped_files.saturating_add(1);
                continue;
            };
            if is_reparse_or_symlink(&path) {
                // Never traverse into child symlinks/junctions; unlink only the link entry itself.
                let is_dir_link = is_reparse_dir_entry(&meta);
                match unlink_reparse_entry(&path, is_dir_link) {
                    Ok(()) => {
                        deleted_files = deleted_files.saturating_add(1);
                    }
                    Err(kind) => {
                        if kind == ErrorKind::PermissionDenied {
                            permission_denied = true;
                        }
                        skipped_files = skipped_files.saturating_add(1);
                    }
                }
                continue;
            }

            if meta.is_dir() {
                subdirs_to_prune.push(path.clone());
                stack.push((path, depth + 1));
            } else if meta.is_file() {
                let len = meta.len();
                match safe_delete_non_reparse(&path, false) {
                    Ok(()) => {
                        freed_bytes = freed_bytes.saturating_add(len);
                        deleted_files = deleted_files.saturating_add(1);
                    }
                    Err(kind) => {
                        if kind == ErrorKind::PermissionDenied {
                            permission_denied = true;
                        }
                        skipped_files = skipped_files.saturating_add(1);
                    }
                }
            }
        }
    }

    for dir in subdirs_to_prune.into_iter().rev() {
        if !has_reparse_in_lineage(target_dir, &dir) {
            let _ = safe_delete_non_reparse(&dir, true);
        }
    }
    if !has_reparse_in_lineage(allowed_ancestor, target_dir) {
        if let Err(kind) = safe_delete_non_reparse(target_dir, true) {
            if kind == ErrorKind::PermissionDenied {
                permission_denied = true;
            }
        }
    }

    (freed_bytes, deleted_files, skipped_files, permission_denied)
}

fn collect_chromium_cache_dirs(user_data_dir: PathBuf) -> Vec<PathBuf> {
    let mut dirs_out = Vec::new();
    if !user_data_dir.is_dir() || is_reparse_or_symlink(&user_data_dir) {
        return dirs_out;
    }
    let Ok(entries) = fs::read_dir(&user_data_dir) else {
        return dirs_out;
    };
    for entry in entries.flatten() {
        let profile_dir = entry.path();
        if !profile_dir.is_dir() || is_reparse_or_symlink(&profile_dir) {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == "Default" || name_str.starts_with("Profile ") {
            let cache_parent = profile_dir.join("Cache");
            if !is_reparse_or_symlink(&cache_parent) {
                let cache_data = cache_parent.join("Cache_Data");
                if cache_data.is_dir() && !is_reparse_or_symlink(&cache_data) {
                    dirs_out.push(cache_data);
                }
            }
            for rel in ["Code Cache", "GPUCache"] {
                let candidate = profile_dir.join(rel);
                if candidate.is_dir() && !is_reparse_or_symlink(&candidate) {
                    dirs_out.push(candidate);
                }
            }
        }
    }
    dirs_out
}

fn collect_firefox_cache_dirs(profiles_dir: PathBuf) -> Vec<PathBuf> {
    let mut dirs_out = Vec::new();
    if !profiles_dir.is_dir() || is_reparse_or_symlink(&profiles_dir) {
        return dirs_out;
    }
    let Ok(entries) = fs::read_dir(&profiles_dir) else {
        return dirs_out;
    };
    for entry in entries.flatten() {
        let profile_dir = entry.path();
        if !profile_dir.is_dir() || is_reparse_or_symlink(&profile_dir) {
            continue;
        }
        let candidate = profile_dir.join("cache2");
        if candidate.is_dir() && !is_reparse_or_symlink(&candidate) {
            dirs_out.push(candidate);
        }
    }
    dirs_out
}

#[cfg(windows)]
pub(crate) fn windows_dir_path() -> PathBuf {
    use windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW;
    let mut buf = [0u16; 260];
    let len = unsafe { GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len > 0 && len < buf.len() {
        PathBuf::from(String::from_utf16_lossy(&buf[..len]))
    } else {
        PathBuf::from(r"C:\Windows")
    }
}

#[cfg(not(windows))]
pub(crate) fn windows_dir_path() -> PathBuf {
    PathBuf::from(r"C:\Windows")
}

fn build_rules() -> Vec<CategoryRule> {
    let local_app_data = dirs::data_local_dir();
    let system_root = windows_dir_path();
    let local_paths = |rels: &[&str]| -> Vec<PathBuf> {
        match &local_app_data {
            Some(base) => rels.iter().map(|r| base.join(r)).collect(),
            None => Vec::new(),
        }
    };

    vec![
        CategoryRule {
            id: "user_temp",
            name: "User Temporary Files",
            group: JunkGroup::Windows,
            requires_admin: false,
            description: "Temporary scratch files created by apps in %TEMP%",
            paths: vec![std::env::temp_dir()],
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "win_temp",
            name: "Windows Temp",
            group: JunkGroup::Windows,
            requires_admin: true,
            description: "System-wide temporary files in Windows\\Temp",
            paths: vec![system_root.join("Temp")],
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "thumbnails",
            name: "Thumbnail & Icon Cache",
            group: JunkGroup::Windows,
            requires_admin: false,
            description: "Explorer thumbcache_*.db and iconcache_*.db files",
            paths: local_paths(&[r"Microsoft\Windows\Explorer"]),
            filename_prefixes: &["thumbcache_", "iconcache_"],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "dx_shader",
            name: "DirectX & GPU Shader Cache",
            group: JunkGroup::Windows,
            requires_admin: false,
            description: "Compiled DirectX, NVIDIA, and AMD shader caches",
            paths: local_paths(&["D3DSCache", r"NVIDIA\DXCache", r"AMD\DxCache"]),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "crash_dumps",
            name: "Crash Dumps & Error Reports",
            group: JunkGroup::Windows,
            requires_admin: false,
            description: "Local app CrashDumps and Windows Error Reporting archives",
            paths: local_paths(&["CrashDumps", r"Microsoft\Windows\WER\ReportArchive"]),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "recycle_bin",
            name: "Recycle Bin",
            group: JunkGroup::Windows,
            requires_admin: false,
            description: "Files waiting in the Windows Recycle Bin",
            paths: Vec::new(),
            filename_prefixes: &[],
            is_recycle_bin: true,
        },
        CategoryRule {
            id: "chrome_cache",
            name: "Google Chrome Cache",
            group: JunkGroup::Browser,
            requires_admin: false,
            description: "Cached web assets only (keeps cookies, passwords, history)",
            paths: local_app_data
                .as_ref()
                .map(|b| collect_chromium_cache_dirs(b.join(r"Google\Chrome\User Data")))
                .unwrap_or_default(),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "edge_cache",
            name: "Microsoft Edge Cache",
            group: JunkGroup::Browser,
            requires_admin: false,
            description: "Cached web assets only (keeps cookies, passwords, history)",
            paths: local_app_data
                .as_ref()
                .map(|b| collect_chromium_cache_dirs(b.join(r"Microsoft\Edge\User Data")))
                .unwrap_or_default(),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "brave_cache",
            name: "Brave Browser Cache",
            group: JunkGroup::Browser,
            requires_admin: false,
            description: "Cached web assets only (keeps cookies, passwords, history)",
            paths: local_app_data
                .as_ref()
                .map(|b| {
                    collect_chromium_cache_dirs(
                        b.join(r"BraveSoftware\Brave-Browser\User Data"),
                    )
                })
                .unwrap_or_default(),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
        CategoryRule {
            id: "firefox_cache",
            name: "Firefox Cache",
            group: JunkGroup::Browser,
            requires_admin: false,
            description: "Firefox cache2 data only (keeps logins, bookmarks, history)",
            paths: local_app_data
                .as_ref()
                .map(|b| collect_firefox_cache_dirs(b.join(r"Mozilla\Firefox\Profiles")))
                .unwrap_or_default(),
            filename_prefixes: &[],
            is_recycle_bin: false,
        },
    ]
}

#[cfg(windows)]
fn query_recycle_bin() -> (u64, u64) {
    use std::mem::{size_of, zeroed};
    use std::ptr::null;
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

    unsafe {
        let mut info: SHQUERYRBINFO = zeroed();
        info.cbSize = size_of::<SHQUERYRBINFO>() as u32;
        if SHQueryRecycleBinW(null(), &mut info) == 0 {
            (
                info.i64Size.max(0) as u64,
                info.i64NumItems.max(0) as u64,
            )
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
fn query_recycle_bin() -> (u64, u64) {
    (0, 0)
}

#[cfg(windows)]
fn empty_recycle_bin() -> (u64, u64) {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };

    let (before_bytes, before_items) = query_recycle_bin();
    if before_items == 0 && before_bytes == 0 {
        return (0, 0);
    }
    unsafe {
        let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
        if SHEmptyRecycleBinW(null_mut(), null(), flags) == 0 {
            (before_bytes, before_items)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> (u64, u64) {
    (0, 0)
}

pub fn scan_junk() -> JunkScanResult {
    let rules = build_rules();
    let mut categories = Vec::with_capacity(rules.len());
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;

    for rule in rules {
        let (size, files) = if rule.is_recycle_bin {
            query_recycle_bin()
        } else {
            rule.paths.iter().fold((0u64, 0u64), |(acc_b, acc_f), p| {
                let (b, f) = scan_directory(p, rule.filename_prefixes);
                (acc_b.saturating_add(b), acc_f.saturating_add(f))
            })
        };

        total_bytes = total_bytes.saturating_add(size);
        total_files = total_files.saturating_add(files);

        categories.push(JunkCategory {
            id: rule.id.to_string(),
            name: rule.name.to_string(),
            group: rule.group,
            size_bytes: size,
            file_count: files,
            requires_admin: rule.requires_admin,
            description: rule.description.to_string(),
        });
    }

    let scanned_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    JunkScanResult {
        categories,
        total_bytes,
        total_files,
        scanned_at_ms,
    }
}

pub fn validate_category_ids(category_ids: &[String]) -> Result<HashSet<String>, AppError> {
    if category_ids.is_empty() {
        return Err(AppError::invalid_input(
            "Select at least one category to clean.",
        ));
    }
    let mut selected = HashSet::new();
    for id in category_ids {
        if !ALLOWED_CATEGORY_IDS.contains(&id.as_str()) {
            return Err(AppError::invalid_input(format!(
                "Unknown junk category ID: {id}"
            )));
        }
        selected.insert(id.clone());
    }
    Ok(selected)
}

pub fn clean_junk(category_ids: &[String]) -> Result<CleanResult, AppError> {
    let selected = validate_category_ids(category_ids)?;
    let started = Instant::now();

    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut requires_elevation_ids = Vec::new();

    for rule in build_rules() {
        if !selected.contains(rule.id) {
            continue;
        }
        if rule.is_recycle_bin {
            let (b, f) = empty_recycle_bin();
            freed_bytes = freed_bytes.saturating_add(b);
            deleted_files = deleted_files.saturating_add(f);
            continue;
        }

        let mut any_denied = false;
        for path in &rule.paths {
            let (b, del, skip, denied) = clean_directory(path, rule.filename_prefixes);
            freed_bytes = freed_bytes.saturating_add(b);
            deleted_files = deleted_files.saturating_add(del);
            skipped_files = skipped_files.saturating_add(skip);
            any_denied |= denied;
        }
        if any_denied && rule.requires_admin {
            requires_elevation_ids.push(rule.id.to_string());
        }
    }

    Ok(CleanResult {
        freed_bytes,
        deleted_files,
        skipped_files,
        requires_elevation_ids,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("pc-opt-cleaner-{tag}-{nanos}"));
        fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    #[test]
    fn rejects_unknown_or_empty_category_ids() {
        assert!(validate_category_ids(&[]).is_err());
        assert!(validate_category_ids(&["../etc/passwd".into()]).is_err());
        assert!(validate_category_ids(&["user_temp".into(), "chrome_cache".into()]).is_ok());
    }

    #[test]
    fn scans_and_cleans_only_matching_prefix_and_preserves_root() {
        let dir = temp_test_dir("prefix");
        fs::write(dir.join("thumbcache_256.db"), [1u8; 1024]).expect("write cache");
        fs::write(dir.join("keep_me.txt"), [2u8; 512]).expect("write keep");

        let (bytes, count) = scan_directory(&dir, &["thumbcache_"]);
        assert_eq!(bytes, 1024);
        assert_eq!(count, 1);

        let (freed, deleted, skipped, _) = clean_directory(&dir, &["thumbcache_"]);
        assert_eq!(freed, 1024);
        assert_eq!(deleted, 1);
        assert_eq!(skipped, 0);
        assert!(dir.exists());
        assert!(dir.join("keep_me.txt").exists());
        assert!(!dir.join("thumbcache_256.db").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn strip_verbatim_handles_local_and_rejects_unc() {
        assert_eq!(
            strip_verbatim_and_reject_unc(Path::new(r"\\?\D:\Proj\app")),
            Some(PathBuf::from(r"D:\Proj\app"))
        );
        assert_eq!(
            strip_verbatim_and_reject_unc(Path::new(r"D:\Proj\app")),
            Some(PathBuf::from(r"D:\Proj\app"))
        );
        assert_eq!(
            strip_verbatim_and_reject_unc(Path::new(r"\\?\D:\Đồ án\app")),
            Some(PathBuf::from(r"D:\Đồ án\app"))
        );
        assert!(strip_verbatim_and_reject_unc(Path::new(r"\\?\UNC\server\share")).is_none());
        assert!(strip_verbatim_and_reject_unc(Path::new(r"\\server\share")).is_none());
    }

    #[test]
    fn clean_directory_tree_removes_nested_files_and_target_root() {
        let ancestor = temp_test_dir("tree");
        let target = ancestor.join("node_modules");
        let nested = target.join("a").join("b").join("c");
        fs::create_dir_all(&nested).expect("create nested");
        fs::write(nested.join("index.js"), [7u8; 2048]).expect("write file");

        let (freed, deleted, skipped, denied) = clean_directory_tree_and_root(&ancestor, &target);
        assert_eq!(freed, 2048);
        assert_eq!(deleted, 1);
        assert_eq!(skipped, 0);
        assert!(!denied);
        assert!(!target.exists());
        assert!(ancestor.exists());

        let _ = fs::remove_dir_all(&ancestor);
    }
}
