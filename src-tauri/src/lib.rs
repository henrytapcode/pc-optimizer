mod config;
mod models;
mod modules;
mod tray;

use crate::models::{
    AppConfig, AppError, AutostartStatus, BoostResult, CleanResult, DevCacheScanResult,
    DiskScanStatus, DriveInfo, EcoModeResult, InstalledApp, JunkScanResult, LaunchUninstallResult,
    LeftoverItem, LeftoverTarget, ProcessInfo, StaleDevScanResult, StartupItem, SystemSnapshot,
    TerminateResult, WidgetSnapshot,
};
use crate::tray::{AppState, EXPLICIT_QUIT};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, RunEvent, State};

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.current_config()
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, AppError> {
    let saved = config::save_config(config)?;
    state.replace_config(saved.clone());
    tray::sync_widget_window(&app, None);
    Ok(saved)
}

#[tauri::command]
fn get_system_snapshot() -> SystemSnapshot {
    modules::ram::get_system_snapshot()
}

#[tauri::command]
fn boost_ram(state: State<'_, AppState>) -> BoostResult {
    let whitelist = state.current_config().ram.whitelist;
    modules::ram::boost_ram(&whitelist)
}

#[tauri::command]
fn scan_junk() -> JunkScanResult {
    modules::cleaner::scan_junk()
}

#[tauri::command]
fn clean_junk(category_ids: Vec<String>) -> Result<CleanResult, AppError> {
    modules::cleaner::clean_junk(&category_ids)
}

#[tauri::command]
fn list_startup_items() -> Vec<StartupItem> {
    modules::startup::list_startup_items()
}

#[tauri::command]
fn toggle_startup_item(id: String, enabled: bool) -> Result<StartupItem, AppError> {
    modules::startup::toggle_startup_item(&id, enabled)
}

#[tauri::command]
fn list_top_processes(limit: Option<u32>) -> Vec<ProcessInfo> {
    modules::startup::list_top_processes(limit)
}

#[tauri::command]
fn set_process_eco_mode(pid: u32, enabled: bool) -> Result<EcoModeResult, AppError> {
    modules::startup::set_process_eco_mode(pid, enabled)
}

#[tauri::command]
fn terminate_process(pid: u32) -> Result<TerminateResult, AppError> {
    modules::startup::terminate_process(pid)
}

#[tauri::command]
fn hide_flyout_window(app: AppHandle) {
    tray::hide_flyout(&app);
}

#[tauri::command]
fn open_flyout_window(app: AppHandle) {
    tray::show_or_create_flyout(&app);
}

#[tauri::command]
fn scan_dev_caches() -> DevCacheScanResult {
    modules::dev_cleaner::scan_dev_caches()
}

#[tauri::command]
fn clean_dev_caches(category_ids: Vec<String>) -> Result<CleanResult, AppError> {
    modules::dev_cleaner::clean_dev_caches(&category_ids)
}

#[tauri::command]
fn scan_stale_dev_dirs(state: State<'_, AppState>) -> StaleDevScanResult {
    let cfg = state.current_config();
    modules::dev_cleaner::scan_stale_dev_dirs(
        &cfg.dev_cleaner.project_roots,
        cfg.dev_cleaner.stale_days_threshold,
    )
}

#[tauri::command]
fn clean_stale_dev_dirs(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<CleanResult, AppError> {
    let cfg = state.current_config();
    modules::dev_cleaner::clean_stale_dev_dirs(&cfg.dev_cleaner.project_roots, &paths)
}

#[tauri::command]
fn list_drives() -> Vec<DriveInfo> {
    modules::disk_scanner::list_drives()
}

#[tauri::command]
fn start_disk_scan(
    state: State<'_, AppState>,
    root_path: String,
    min_large_file_mb: Option<u32>,
) -> Result<DiskScanStatus, AppError> {
    state.disk_scan.start_scan(&root_path, min_large_file_mb)
}

#[tauri::command]
fn get_disk_scan_status(state: State<'_, AppState>) -> DiskScanStatus {
    state.disk_scan.status()
}

#[tauri::command]
fn cancel_disk_scan(state: State<'_, AppState>) -> DiskScanStatus {
    state.disk_scan.cancel()
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> Result<(), AppError> {
    modules::disk_scanner::reveal_in_explorer(&path)
}

#[tauri::command]
fn list_installed_apps() -> Vec<InstalledApp> {
    modules::uninstaller::list_installed_apps()
}

#[tauri::command]
fn launch_uninstaller(app_id: String) -> Result<LaunchUninstallResult, AppError> {
    modules::uninstaller::launch_uninstaller(&app_id)
}

#[tauri::command]
fn scan_app_leftovers(
    app_name: String,
    publisher: Option<String>,
) -> Result<Vec<LeftoverItem>, AppError> {
    modules::uninstaller::scan_app_leftovers(&app_name, publisher.as_deref())
}

#[tauri::command]
fn clean_app_leftovers(targets: Vec<LeftoverTarget>) -> Result<CleanResult, AppError> {
    modules::uninstaller::clean_app_leftovers(&targets)
}

#[tauri::command]
fn get_widget_snapshot() -> WidgetSnapshot {
    modules::network::get_widget_snapshot()
}

#[tauri::command]
fn get_autostart_status() -> AutostartStatus {
    modules::autostart::get_autostart_status()
}

#[tauri::command]
fn set_launch_at_startup(enabled: bool) -> Result<AutostartStatus, AppError> {
    modules::autostart::set_launch_at_startup(enabled)
}

#[tauri::command]
fn set_elevated_startup_task(enabled: bool) -> Result<AutostartStatus, AppError> {
    modules::autostart::set_elevated_startup_task(enabled)
}

#[tauri::command]
fn relaunch_as_admin(app: AppHandle, minimized: Option<bool>) -> Result<bool, AppError> {
    let relaunched = modules::autostart::relaunch_as_admin(minimized.unwrap_or(false))?;
    if relaunched {
        EXPLICIT_QUIT.store(true, Ordering::SeqCst);
        app.exit(0);
    }
    Ok(relaunched)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config();
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");

    let app = tauri::Builder::default()
        .manage(AppState::new(initial_config))
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_system_snapshot,
            boost_ram,
            scan_junk,
            clean_junk,
            list_startup_items,
            toggle_startup_item,
            list_top_processes,
            set_process_eco_mode,
            terminate_process,
            hide_flyout_window,
            open_flyout_window,
            scan_dev_caches,
            clean_dev_caches,
            scan_stale_dev_dirs,
            clean_stale_dev_dirs,
            list_drives,
            start_disk_scan,
            get_disk_scan_status,
            cancel_disk_scan,
            reveal_in_explorer,
            list_installed_apps,
            launch_uninstaller,
            scan_app_leftovers,
            clean_app_leftovers,
            get_widget_snapshot,
            get_autostart_status,
            set_launch_at_startup,
            set_elevated_startup_task,
            relaunch_as_admin,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::setup_tray(&handle)?;
            tray::sync_widget_window(&handle, None);
            tray::spawn_background_monitor(handle.clone());
            if !start_minimized {
                tray::show_or_create_flyout(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building PC Optimizer");

    app.run(|_app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if !EXPLICIT_QUIT.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
    });
}
