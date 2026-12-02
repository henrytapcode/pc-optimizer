use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("INVALID_INPUT", message)
    }

    pub fn access_denied(message: impl Into<String>) -> Self {
        Self::new("ACCESS_DENIED", message)
    }

    pub fn protected_process(message: impl Into<String>) -> Self {
        Self::new("PROTECTED_PROCESS", message)
    }

    pub fn io_error(message: impl Into<String>) -> Self {
        Self::new("IO_ERROR", message)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModuleToggles {
    pub ram_boost: bool,
    pub junk_cleaner: bool,
    pub startup_manager: bool,
    pub dev_cleaner: bool,
    pub disk_scanner: bool,
    pub app_uninstaller: bool,
    pub mini_widget: bool,
}

impl Default for ModuleToggles {
    fn default() -> Self {
        Self {
            ram_boost: true,
            junk_cleaner: true,
            startup_manager: true,
            dev_cleaner: false,
            disk_scanner: false,
            app_uninstaller: false,
            mini_widget: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct RamConfig {
    pub whitelist: Vec<String>,
    pub auto_boost_enabled: bool,
    pub auto_boost_threshold_pct: u8,
    pub pause_when_fullscreen: bool,
}

impl Default for RamConfig {
    fn default() -> Self {
        Self {
            whitelist: vec![
                "code.exe".to_string(),
                "discord.exe".to_string(),
                "obs64.exe".to_string(),
            ],
            auto_boost_enabled: false,
            auto_boost_threshold_pct: 85,
            pause_when_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DevCleanerConfig {
    pub project_roots: Vec<String>,
    pub stale_days_threshold: u16,
}

impl Default for DevCleanerConfig {
    fn default() -> Self {
        Self {
            project_roots: Vec::new(),
            stale_days_threshold: 30,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub modules: ModuleToggles,
    pub ram: RamConfig,
    pub dev_cleaner: DevCleanerConfig,
    pub lazy_webview_unload_sec: u16,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            modules: ModuleToggles::default(),
            ram: RamConfig::default(),
            dev_cleaner: DevCleanerConfig::default(),
            lazy_webview_unload_sec: 15,
        }
    }
}

impl AppConfig {
    pub fn sanitized(mut self) -> Self {
        self.ram.auto_boost_threshold_pct = self.ram.auto_boost_threshold_pct.clamp(60, 95);
        self.lazy_webview_unload_sec = self.lazy_webview_unload_sec.min(300);
        self.dev_cleaner.stale_days_threshold =
            self.dev_cleaner.stale_days_threshold.clamp(7, 365);

        let mut deduped = BTreeSet::new();
        for entry in self.ram.whitelist {
            let trimmed = entry.trim().to_ascii_lowercase();
            if !trimmed.is_empty() && trimmed.len() <= 128 && deduped.len() < 100 {
                deduped.insert(trimmed);
            }
        }
        self.ram.whitelist = deduped.into_iter().collect();

        let mut seen_roots = BTreeSet::new();
        let mut clean_roots = Vec::new();
        for raw in self.dev_cleaner.project_roots {
            let trimmed = raw.trim().trim_end_matches(['\\', '/']);
            if trimmed.is_empty()
                || trimmed.len() > 260
                || trimmed.starts_with(r"\\")
                || trimmed.starts_with("//")
                || trimmed.chars().any(|c| c.is_control())
            {
                continue;
            }
            let key = trimmed.to_ascii_lowercase();
            if seen_roots.insert(key) {
                clean_roots.push(trimmed.to_string());
                if clean_roots.len() >= 20 {
                    break;
                }
            }
        }
        self.dev_cleaner.project_roots = clean_roots;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub memory_available_bytes: u64,
    pub memory_cached_bytes: u64,
    pub memory_usage_pct: u8,
    pub cpu_usage_pct: f32,
    pub is_elevated: bool,
    pub is_fullscreen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoostResult {
    pub freed_bytes: u64,
    pub trimmed_processes: u32,
    pub skipped_processes: u32,
    pub standby_purged: bool,
    pub before_used_bytes: u64,
    pub after_used_bytes: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum JunkGroup {
    Windows,
    Browser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JunkCategory {
    pub id: String,
    pub name: String,
    pub group: JunkGroup,
    pub size_bytes: u64,
    pub file_count: u64,
    pub requires_admin: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JunkScanResult {
    pub categories: Vec<JunkCategory>,
    pub total_bytes: u64,
    pub total_files: u64,
    pub scanned_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub freed_bytes: u64,
    pub deleted_files: u64,
    pub skipped_files: u64,
    pub requires_elevation_ids: Vec<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StartupLocation {
    HkcuRun,
    HklmRun,
    StartupFolder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: StartupLocation,
    pub enabled: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub is_eco_mode: bool,
    pub is_protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EcoModeResult {
    pub pid: u32,
    pub is_eco_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminateResult {
    pub pid: u32,
    pub terminated: bool,
}

// --- Wave 2 DTOs ---

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevCacheCategory {
    pub id: String,
    pub name: String,
    pub path_hint: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevCacheScanResult {
    pub categories: Vec<DevCacheCategory>,
    pub total_bytes: u64,
    pub total_files: u64,
    pub scanned_at_ms: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DevArtifactKind {
    NodeModules,
    Target,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleDevDir {
    pub path: String,
    pub project_name: String,
    pub kind: DevArtifactKind,
    pub size_bytes: u64,
    pub file_count: u64,
    pub age_days: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleDevScanResult {
    pub items: Vec<StaleDevDir>,
    pub total_bytes: u64,
    pub roots_scanned: u32,
    pub skipped_roots: Vec<String>,
    pub scanned_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub root_path: String,
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DiskScanState {
    Idle,
    Scanning,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskFolderEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub pct_of_scanned: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskFileEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskScanStatus {
    pub scan_id: u64,
    pub state: DiskScanState,
    pub root_path: String,
    pub min_large_file_mb: u32,
    pub scanned_bytes: u64,
    pub scanned_files: u64,
    pub scanned_dirs: u64,
    pub skipped_entries: u64,
    pub truncated: bool,
    pub elapsed_ms: u64,
    pub error: Option<String>,
    pub top_folders: Vec<DiskFolderEntry>,
    pub large_files: Vec<DiskFileEntry>,
}

impl Default for DiskScanStatus {
    fn default() -> Self {
        Self {
            scan_id: 0,
            state: DiskScanState::Idle,
            root_path: String::new(),
            min_large_file_mb: 100,
            scanned_bytes: 0,
            scanned_files: 0,
            scanned_dirs: 0,
            skipped_entries: 0,
            truncated: false,
            elapsed_ms: 0,
            error: None,
            top_folders: Vec::new(),
            large_files: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub estimated_size_bytes: u64,
    pub install_location: String,
    pub install_date: String,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchUninstallResult {
    pub id: String,
    pub launched: bool,
    pub used_elevation: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::enum_variant_names)]
pub enum LeftoverRoot {
    LocalAppData,
    RoamingAppData,
    ProgramData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverItem {
    pub root: LeftoverRoot,
    pub folder_name: String,
    pub full_path: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverTarget {
    pub root: LeftoverRoot,
    pub folder_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSnapshot {
    pub memory_usage_pct: u8,
    pub cpu_usage_pct: f32,
    pub net_down_bytes_per_sec: u64,
    pub net_up_bytes_per_sec: u64,
    pub is_fullscreen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    pub launch_at_startup: bool,
    pub elevated_task_enabled: bool,
    pub is_elevated: bool,
}
