mod config;
mod models;
mod modules;
mod tray;

use crate::models::{
    AppConfig, AppError, BoostResult, CleanResult, EcoModeResult, JunkScanResult, ProcessInfo,
    StartupItem, SystemSnapshot, TerminateResult,
};
use crate::tray::{AppState, EXPLICIT_QUIT};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, RunEvent, State};

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.current_config()
}

#[tauri::command]
fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, AppError> {
    let saved = config::save_config(config)?;
    let mut guard = match state.config.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard = saved.clone();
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
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::setup_tray(&handle)?;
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
