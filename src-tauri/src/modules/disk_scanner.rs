use std::cmp::Reverse;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use crate::models::{
    AppError, DiskFileEntry, DiskFolderEntry, DiskScanState, DiskScanStatus, DriveInfo,
};
use crate::modules::cleaner;

const MAX_DISK_SCAN_DEPTH: usize = 32;
const MAX_DISK_SCAN_FILES: u64 = 500_000;
const MAX_TOP_FOLDERS: usize = 20;
const MAX_LARGE_FILES: usize = 50;
const DEFAULT_LARGE_FILE_MB: u32 = 100;
const MIN_LARGE_FILE_MB: u32 = 50;
const MAX_LARGE_FILE_MB: u32 = 10_000;
const MAX_SCAN_WORKERS: usize = 4;
const PROGRESS_UPDATE_INTERVAL: Duration = Duration::from_millis(120);

pub struct DiskScanManager {
    status: Arc<Mutex<DiskScanStatus>>,
    cancel_flag: Mutex<Option<Arc<AtomicBool>>>,
    scan_id: AtomicU64,
}

impl Default for DiskScanManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DiskScanManager {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(DiskScanStatus::default())),
            cancel_flag: Mutex::new(None),
            scan_id: AtomicU64::new(0),
        }
    }

    pub fn status(&self) -> DiskScanStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn cancel(&self) -> DiskScanStatus {
        if let Some(flag) = self
            .cancel_flag
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            flag.store(true, Ordering::Relaxed);
        }

        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if guard.state == DiskScanState::Scanning {
            guard.state = DiskScanState::Cancelled;
        }
        guard.clone()
    }

    pub fn start_scan(
        &self,
        root_path: &str,
        min_large_file_mb: Option<u32>,
    ) -> Result<DiskScanStatus, AppError> {
        let clean_root = validate_scan_root(root_path)?;
        let clean_root_str = clean_root.to_string_lossy().into_owned();
        let clamped_mb = min_large_file_mb
            .unwrap_or(DEFAULT_LARGE_FILE_MB)
            .clamp(MIN_LARGE_FILE_MB, MAX_LARGE_FILE_MB);

        let new_cancel = Arc::new(AtomicBool::new(false));
        {
            let mut cancel_guard = self.cancel_flag.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = cancel_guard.as_ref() {
                prev.store(true, Ordering::Relaxed);
            }
            *cancel_guard = Some(Arc::clone(&new_cancel));
        }

        let scan_id = self.scan_id.fetch_add(1, Ordering::Relaxed) + 1;
        let initial = DiskScanStatus {
            scan_id,
            state: DiskScanState::Scanning,
            root_path: clean_root_str,
            min_large_file_mb: clamped_mb,
            ..DiskScanStatus::default()
        };

        {
            let mut status_guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
            *status_guard = initial.clone();
        }

        let status_ref = Arc::clone(&self.status);
        std::thread::spawn(move || {
            run_disk_scan(scan_id, clean_root, clamped_mb, new_cancel, status_ref);
        });

        Ok(initial)
    }
}

fn validate_basic_path_input(raw: &str) -> Result<&str, AppError> {
    if raw.chars().any(|c| c.is_control()) {
        return Err(AppError::invalid_input(
            "Path contains invalid control characters",
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input("Path cannot be empty"));
    }
    if trimmed.starts_with(r"\\") || trimmed.starts_with("//") {
        return Err(AppError::invalid_input("UNC paths are not supported"));
    }
    if trimmed.split(['\\', '/']).any(|seg| seg == "..")
        || Path::new(trimmed)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(AppError::invalid_input(
            "Path traversal ('..') is not allowed",
        ));
    }
    Ok(trimmed)
}

fn validate_scan_root(root_path: &str) -> Result<PathBuf, AppError> {
    let trimmed = validate_basic_path_input(root_path)?;
    let raw_path = Path::new(trimmed);

    let meta = fs::symlink_metadata(raw_path)
        .map_err(|_| AppError::invalid_input("Root path does not exist or is inaccessible"))?;
    if !meta.is_dir() {
        return Err(AppError::invalid_input("Root path must be a directory"));
    }
    if cleaner::is_reparse_or_symlink(raw_path) {
        return Err(AppError::invalid_input(
            "Root path cannot be a symlink or reparse point",
        ));
    }

    let canonical = fs::canonicalize(raw_path)
        .map_err(|e| AppError::io_error(format!("Failed to resolve root path: {e}")))?;
    let clean = cleaner::strip_verbatim_and_reject_unc(&canonical)
        .ok_or_else(|| AppError::invalid_input("UNC paths are not supported"))?;

    if !clean.is_dir() || cleaner::is_reparse_or_symlink(&clean) {
        return Err(AppError::invalid_input(
            "Root path must be a non-reparse directory",
        ));
    }

    Ok(clean)
}

struct ScanSharedState<'a> {
    scan_id: u64,
    started_at: Instant,
    min_large_file_bytes: u64,
    cancel: &'a AtomicBool,
    status: &'a Mutex<DiskScanStatus>,
    last_progress_push: Mutex<Instant>,
    total_bytes: AtomicU64,
    total_files: AtomicU64,
    total_dirs: AtomicU64,
    skipped_entries: AtomicU64,
    truncated: AtomicBool,
}

impl<'a> ScanSharedState<'a> {
    fn should_stop(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.truncated.load(Ordering::Relaxed)
    }

    fn try_reserve_file(&self) -> bool {
        loop {
            let current = self.total_files.load(Ordering::Relaxed);
            if current >= MAX_DISK_SCAN_FILES {
                self.truncated.store(true, Ordering::Relaxed);
                return false;
            }
            if self
                .total_files
                .compare_exchange_weak(
                    current,
                    current + 1,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                return true;
            }
        }
    }

    fn maybe_publish_progress(&self) {
        let should_push = {
            let mut last = self
                .last_progress_push
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if last.elapsed() >= PROGRESS_UPDATE_INTERVAL {
                *last = Instant::now();
                true
            } else {
                false
            }
        };

        if !should_push {
            return;
        }

        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if guard.scan_id == self.scan_id && guard.state == DiskScanState::Scanning {
            guard.scanned_bytes = self.total_bytes.load(Ordering::Relaxed);
            guard.scanned_files = self.total_files.load(Ordering::Relaxed);
            guard.scanned_dirs = self.total_dirs.load(Ordering::Relaxed);
            guard.skipped_entries = self.skipped_entries.load(Ordering::Relaxed);
            guard.truncated = self.truncated.load(Ordering::Relaxed);
            guard.elapsed_ms = self.started_at.elapsed().as_millis() as u64;
        }
    }
}

fn modified_epoch_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn scan_subtree(
    top_dir: &Path,
    shared: &ScanSharedState<'_>,
    large_files: &mut Vec<DiskFileEntry>,
) -> DiskFolderEntry {
    let mut folder_bytes = 0u64;
    let mut folder_files = 0u64;
    let mut stack: Vec<(PathBuf, usize)> = vec![(top_dir.to_path_buf(), 1)];
    let mut ops_since_progress = 0u32;

    while let Some((dir, depth)) = stack.pop() {
        if shared.should_stop() {
            break;
        }

        shared.total_dirs.fetch_add(1, Ordering::Relaxed);

        let Ok(entries) = fs::read_dir(&dir) else {
            shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
            continue;
        };

        for entry_res in entries {
            if shared.should_stop() {
                break;
            }

            let Ok(entry) = entry_res else {
                shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
                continue;
            };

            let path = entry.path();
            if cleaner::is_reparse_or_symlink(&path) {
                shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
                continue;
            }

            let Ok(meta) = fs::symlink_metadata(&path) else {
                shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
                continue;
            };

            if meta.is_dir() {
                if depth < MAX_DISK_SCAN_DEPTH {
                    stack.push((path, depth + 1));
                } else {
                    shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
                }
            } else if meta.is_file() {
                if !shared.try_reserve_file() {
                    break;
                }
                let size = meta.len();
                folder_bytes = folder_bytes.saturating_add(size);
                folder_files = folder_files.saturating_add(1);
                shared.total_bytes.fetch_add(size, Ordering::Relaxed);

                if size >= shared.min_large_file_bytes {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_string();
                    large_files.push(DiskFileEntry {
                        path: path.to_string_lossy().into_owned(),
                        name,
                        size_bytes: size,
                        modified_ms: modified_epoch_ms(&meta),
                    });
                }
            }

            ops_since_progress += 1;
            if ops_since_progress >= 128 {
                ops_since_progress = 0;
                shared.maybe_publish_progress();
            }
        }
    }

    let name = top_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();

    DiskFolderEntry {
        path: top_dir.to_string_lossy().into_owned(),
        name,
        size_bytes: folder_bytes,
        file_count: folder_files,
        pct_of_scanned: 0.0,
    }
}

fn run_disk_scan(
    scan_id: u64,
    clean_root: PathBuf,
    min_large_file_mb: u32,
    cancel: Arc<AtomicBool>,
    status: Arc<Mutex<DiskScanStatus>>,
) {
    let started_at = Instant::now();
    let min_large_file_bytes = u64::from(min_large_file_mb) * 1024 * 1024;
    let shared = ScanSharedState {
        scan_id,
        started_at,
        min_large_file_bytes,
        cancel: &cancel,
        status: &status,
        last_progress_push: Mutex::new(Instant::now()),
        total_bytes: AtomicU64::new(0),
        total_files: AtomicU64::new(0),
        total_dirs: AtomicU64::new(1),
        skipped_entries: AtomicU64::new(0),
        truncated: AtomicBool::new(false),
    };

    let root_entries = match fs::read_dir(&clean_root) {
        Ok(entries) => entries,
        Err(err) => {
            let mut guard = status.lock().unwrap_or_else(|e| e.into_inner());
            if guard.scan_id == scan_id {
                guard.state = DiskScanState::Failed;
                guard.error = Some(format!("Failed to read root directory: {err}"));
                guard.elapsed_ms = started_at.elapsed().as_millis() as u64;
            }
            return;
        }
    };

    let mut top_dirs: Vec<PathBuf> = Vec::new();
    let mut root_large_files: Vec<DiskFileEntry> = Vec::new();

    for entry_res in root_entries {
        if shared.should_stop() {
            break;
        }

        let Ok(entry) = entry_res else {
            shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
            continue;
        };

        let path = entry.path();
        if cleaner::is_reparse_or_symlink(&path) {
            shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        let Ok(meta) = fs::symlink_metadata(&path) else {
            shared.skipped_entries.fetch_add(1, Ordering::Relaxed);
            continue;
        };

        if meta.is_dir() {
            top_dirs.push(path);
        } else if meta.is_file() {
            if !shared.try_reserve_file() {
                break;
            }
            let size = meta.len();
            shared.total_bytes.fetch_add(size, Ordering::Relaxed);
            if size >= min_large_file_bytes {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string();
                root_large_files.push(DiskFileEntry {
                    path: path.to_string_lossy().into_owned(),
                    name,
                    size_bytes: size,
                    modified_ms: modified_epoch_ms(&meta),
                });
            }
        }
    }

    let next_idx = AtomicUsize::new(0);
    let worker_count = top_dirs.len().min(MAX_SCAN_WORKERS);
    let folder_results: Mutex<Vec<DiskFolderEntry>> = Mutex::new(Vec::new());
    let large_file_results: Mutex<Vec<DiskFileEntry>> = Mutex::new(root_large_files);

    if worker_count > 0 && !shared.should_stop() {
        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    let mut local_folders = Vec::new();
                    let mut local_large = Vec::new();

                    loop {
                        if shared.should_stop() {
                            break;
                        }
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        let Some(dir_path) = top_dirs.get(idx) else {
                            break;
                        };
                        let folder = scan_subtree(dir_path, &shared, &mut local_large);
                        local_folders.push(folder);
                        shared.maybe_publish_progress();
                    }

                    folder_results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .extend(local_folders);
                    large_file_results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .extend(local_large);
                });
            }
        });
    }

    let scanned_bytes = shared.total_bytes.load(Ordering::Relaxed);
    let scanned_files = shared.total_files.load(Ordering::Relaxed);
    let scanned_dirs = shared.total_dirs.load(Ordering::Relaxed);
    let skipped_entries = shared.skipped_entries.load(Ordering::Relaxed);
    let truncated = shared.truncated.load(Ordering::Relaxed);
    let elapsed_ms = started_at.elapsed().as_millis() as u64;

    let mut top_folders = folder_results
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    for folder in &mut top_folders {
        folder.pct_of_scanned = if scanned_bytes > 0 {
            ((folder.size_bytes as f64 / scanned_bytes as f64) * 100.0) as f32
        } else {
            0.0
        };
    }
    top_folders.sort_by_key(|f| Reverse(f.size_bytes));
    top_folders.truncate(MAX_TOP_FOLDERS);

    let mut large_files = large_file_results
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    large_files.sort_by_key(|f| Reverse(f.size_bytes));
    large_files.truncate(MAX_LARGE_FILES);

    let final_state = if cancel.load(Ordering::Relaxed) {
        DiskScanState::Cancelled
    } else {
        DiskScanState::Completed
    };

    let mut guard = status.lock().unwrap_or_else(|e| e.into_inner());
    if guard.scan_id == scan_id {
        guard.state = final_state;
        guard.scanned_bytes = scanned_bytes;
        guard.scanned_files = scanned_files;
        guard.scanned_dirs = scanned_dirs;
        guard.skipped_entries = skipped_entries;
        guard.truncated = truncated;
        guard.elapsed_ms = elapsed_ms;
        guard.top_folders = top_folders;
        guard.large_files = large_files;
    }
}

pub fn list_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        };

        const DRIVE_FIXED: u32 = 3;

        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();

        for i in 0..26u8 {
            if (mask & (1u32 << i)) == 0 {
                continue;
            }
            let letter = (b'A' + i) as char;
            let root_str = format!("{letter}:\\");
            let root_wide: [u16; 4] = [u16::from(b'A' + i), u16::from(b':'), u16::from(b'\\'), 0];

            let drive_type = unsafe { GetDriveTypeW(root_wide.as_ptr()) };
            if drive_type != DRIVE_FIXED {
                continue;
            }

            let mut total_bytes: u64 = 0;
            let mut free_bytes: u64 = 0;
            let space_ok = unsafe {
                GetDiskFreeSpaceExW(
                    root_wide.as_ptr(),
                    std::ptr::null_mut(),
                    &mut total_bytes,
                    &mut free_bytes,
                )
            };
            if space_ok == 0 {
                total_bytes = 0;
                free_bytes = 0;
            }

            let mut vol_name_buf = [0u16; 261];
            let vol_ok = unsafe {
                GetVolumeInformationW(
                    root_wide.as_ptr(),
                    vol_name_buf.as_mut_ptr(),
                    vol_name_buf.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                )
            };
            let label = if vol_ok != 0 {
                let len = vol_name_buf
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(vol_name_buf.len());
                String::from_utf16_lossy(&vol_name_buf[..len])
            } else {
                String::new()
            };

            drives.push(DriveInfo {
                root_path: root_str,
                label,
                total_bytes,
                free_bytes,
                used_bytes: total_bytes.saturating_sub(free_bytes),
            });
        }

        drives
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn reveal_in_explorer(path: &str) -> Result<(), AppError> {
    let trimmed = validate_basic_path_input(path)?;
    if trimmed.contains('"') {
        return Err(AppError::invalid_input(
            "Path cannot contain double quotes",
        ));
    }

    let raw_path = Path::new(trimmed);
    fs::symlink_metadata(raw_path)
        .map_err(|_| AppError::invalid_input("Target path does not exist"))?;

    let canonical = fs::canonicalize(raw_path)
        .map_err(|e| AppError::io_error(format!("Failed to resolve path: {e}")))?;
    let clean = cleaner::strip_verbatim_and_reject_unc(&canonical)
        .ok_or_else(|| AppError::invalid_input("UNC paths are not supported"))?;
    let clean_str = clean.to_string_lossy();
    if clean_str.contains('"') {
        return Err(AppError::invalid_input(
            "Path cannot contain double quotes",
        ));
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let explorer_exe = cleaner::windows_dir_path().join("explorer.exe");
        std::process::Command::new(explorer_exe)
            .raw_arg(format!("/select,\"{}\"", clean_str))
            .spawn()
            .map_err(|e| AppError::io_error(format!("Failed to launch explorer.exe: {e}")))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = clean_str;
        Err(AppError::io_error(
            "Explorer reveal is only supported on Windows",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::time::{Duration, SystemTime};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pc_optimizer_{prefix}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn wait_for_completion(mgr: &DiskScanManager) -> DiskScanStatus {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let status = mgr.status();
            if status.state != DiskScanState::Scanning {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for disk scan"
            );
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    #[test]
    fn validates_scan_root_inputs() {
        let mgr = DiskScanManager::new();
        assert!(mgr.start_scan("", None).is_err());
        assert!(mgr.start_scan("   ", None).is_err());
        assert!(mgr.start_scan(r"\\server\share", None).is_err());
        assert!(mgr.start_scan("//server/share", None).is_err());
        assert!(mgr.start_scan(r"C:\Temp\..\Windows", None).is_err());
        assert!(mgr.start_scan("C:\\Temp\0bad", None).is_err());
        assert!(mgr.start_scan("C:\\Temp\nbad", None).is_err());
        assert!(mgr
            .start_scan(r"C:\Definitely_Missing_Dir_987654", None)
            .is_err());
    }

    #[test]
    fn validates_reveal_in_explorer_inputs() {
        assert!(reveal_in_explorer("").is_err());
        assert!(reveal_in_explorer(r#"C:\Temp\"quoted""#).is_err());
        assert!(reveal_in_explorer(r"\\server\share\file.txt").is_err());
        assert!(reveal_in_explorer("//server/share/file.txt").is_err());
        assert!(reveal_in_explorer(r"C:\Temp\..\file.txt").is_err());
        assert!(reveal_in_explorer("C:\\Temp\0bad").is_err());
        assert!(reveal_in_explorer(r"C:\Definitely_Missing_File_987654.bin").is_err());
    }

    #[test]
    fn scans_nested_folders_and_large_files_with_clamped_threshold() {
        let root = unique_temp_dir("disk_scan");
        let big_dir = root.join("big_folder");
        let nested_dir = big_dir.join("nested");
        let small_dir = root.join("small_folder");
        fs::create_dir_all(&nested_dir).expect("create nested dir");
        fs::create_dir_all(&small_dir).expect("create small dir");

        let large_file_path = nested_dir.join("large_blob.bin");
        let large_file = File::create(&large_file_path).expect("create large file");
        let fifty_one_mb = 51 * 1024 * 1024;
        large_file
            .set_len(fifty_one_mb)
            .expect("set large file len");

        let mut small_file =
            File::create(small_dir.join("notes.txt")).expect("create small file");
        small_file.write_all(b"hello world").expect("write small file");

        let mgr = DiskScanManager::new();
        // Passing Some(1) should clamp to MIN_LARGE_FILE_MB (50 MiB).
        let started = mgr
            .start_scan(root.to_string_lossy().as_ref(), Some(1))
            .expect("start scan");
        assert_eq!(started.state, DiskScanState::Scanning);
        assert_eq!(started.min_large_file_mb, MIN_LARGE_FILE_MB);

        let finished = wait_for_completion(&mgr);
        assert_eq!(finished.state, DiskScanState::Completed);
        assert_eq!(finished.scanned_files, 2);
        assert!(finished.scanned_bytes >= fifty_one_mb);
        assert!(!finished.truncated);
        assert_eq!(finished.top_folders.len(), 2);
        assert_eq!(finished.top_folders[0].name, "big_folder");
        assert_eq!(finished.large_files.len(), 1);
        assert_eq!(finished.large_files[0].name, "large_blob.bin");
        assert_eq!(finished.large_files[0].size_bytes, fifty_one_mb);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cancel_sets_cancelled_state() {
        let root = unique_temp_dir("disk_cancel");
        for i in 0..10 {
            let sub = root.join(format!("sub_{i}"));
            fs::create_dir_all(&sub).expect("create sub");
            let mut f = File::create(sub.join("data.txt")).expect("create file");
            f.write_all(b"sample").expect("write");
        }

        let mgr = DiskScanManager::new();
        let started = mgr
            .start_scan(root.to_string_lossy().as_ref(), None)
            .expect("start scan");
        assert_eq!(started.min_large_file_mb, DEFAULT_LARGE_FILE_MB);

        let cancelled = mgr.cancel();
        assert_eq!(cancelled.state, DiskScanState::Cancelled);

        let final_status = wait_for_completion(&mgr);
        assert_eq!(final_status.state, DiskScanState::Cancelled);

        let _ = fs::remove_dir_all(&root);
    }
}
