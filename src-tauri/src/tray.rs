use crate::config;
use crate::models::AppConfig;
use crate::modules::disk_scanner::DiskScanManager;
use crate::modules::ram;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, Position, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};

pub const FLYOUT_LABEL: &str = "flyout";
pub const WIDGET_LABEL: &str = "widget";
pub const TRAY_ID: &str = "pc-optimizer-tray";
const FLYOUT_WIDTH: f64 = 380.0;
const FLYOUT_HEIGHT: f64 = 600.0;
const WIDGET_WIDTH: f64 = 248.0;
const WIDGET_HEIGHT: f64 = 36.0;
const AUTO_BOOST_COOLDOWN_SECS: u64 = 300;

pub static EXPLICIT_QUIT: AtomicBool = AtomicBool::new(false);

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub unload_generation: AtomicU64,
    pub last_auto_boost: Mutex<Option<Instant>>,
    pub last_hidden_at: Mutex<Option<Instant>>,
    pub disk_scan: DiskScanManager,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config: Mutex::new(config),
            unload_generation: AtomicU64::new(0),
            last_auto_boost: Mutex::new(None),
            last_hidden_at: Mutex::new(None),
            disk_scan: DiskScanManager::new(),
        }
    }

    pub fn current_config(&self) -> AppConfig {
        match self.config.lock() {
            Ok(g) => g.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn replace_config(&self, next: AppConfig) {
        let mut guard = match self.config.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = next;
    }
}

#[cfg(windows)]
fn work_area_rect() -> Option<(i32, i32, i32, i32)> {
    use std::ffi::c_void;
    use std::mem::zeroed;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    unsafe {
        let mut rect: RECT = zeroed();
        let ok = SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut _ as *mut c_void, 0);
        if ok != 0 {
            Some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn work_area_rect() -> Option<(i32, i32, i32, i32)> {
    None
}

fn position_flyout(window: &tauri::WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let width_px = (FLYOUT_WIDTH * scale).round() as i32;
    let height_px = (FLYOUT_HEIGHT * scale).round() as i32;
    let margin_px = (12.0 * scale).round() as i32;

    if let Some((left, top, right, bottom)) = work_area_rect() {
        let x = (right - width_px - margin_px).max(left);
        let y = (bottom - height_px - margin_px).max(top);
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

fn position_widget(window: &tauri::WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let width_px = (WIDGET_WIDTH * scale).round() as i32;
    let margin_px = (16.0 * scale).round() as i32;

    if let Some((left, top, right, _bottom)) = work_area_rect() {
        let x = (right - width_px - margin_px).max(left);
        let y = top + margin_px;
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

pub fn sync_widget_window(app: &AppHandle, fullscreen_override: Option<bool>) {
    let enabled = app.state::<AppState>().current_config().modules.mini_widget;
    if !enabled {
        if let Some(win) = app.get_webview_window(WIDGET_LABEL) {
            let _ = win.destroy();
        }
        return;
    }

    let is_fullscreen =
        fullscreen_override.unwrap_or_else(|| ram::get_system_snapshot().is_fullscreen);
    if is_fullscreen {
        if let Some(win) = app.get_webview_window(WIDGET_LABEL) {
            if win.is_visible().unwrap_or(false) {
                let _ = win.hide();
            }
        }
        return;
    }

    if let Some(win) = app.get_webview_window(WIDGET_LABEL) {
        if !win.is_visible().unwrap_or(false) {
            let _ = win.show();
        }
        return;
    }

    let builder = WebviewWindowBuilder::new(
        app,
        WIDGET_LABEL,
        WebviewUrl::App("index.html?view=widget".into()),
    )
    .title("PC Optimizer Widget")
    .inner_size(WIDGET_WIDTH, WIDGET_HEIGHT)
    .resizable(false)
    .decorations(false)
    .skip_taskbar(true)
    .always_on_top(true)
    .focused(false)
    .visible(false);

    if let Ok(win) = builder.build() {
        position_widget(&win);
        let _ = win.show();

        let app_clone = app.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let still_enabled = app_clone
                    .state::<AppState>()
                    .current_config()
                    .modules
                    .mini_widget;
                if still_enabled && !EXPLICIT_QUIT.load(Ordering::SeqCst) {
                    api.prevent_close();
                    if let Some(w) = app_clone.get_webview_window(WIDGET_LABEL) {
                        let _ = w.hide();
                    }
                }
            }
        });
    }
}

fn schedule_lazy_unload(app: &AppHandle) {
    let state = app.state::<AppState>();
    let delay_sec = state.current_config().lazy_webview_unload_sec;
    let generation = state.unload_generation.fetch_add(1, Ordering::SeqCst) + 1;

    if delay_sec == 0 {
        return;
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(u64::from(delay_sec)));
        let st = handle.state::<AppState>();
        if st.unload_generation.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Some(win) = handle.get_webview_window(FLYOUT_LABEL) {
            if !win.is_visible().unwrap_or(false) {
                let _ = win.destroy();
            }
        }
    });
}

pub fn hide_flyout(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(FLYOUT_LABEL) {
        if win.is_visible().unwrap_or(false) {
            let state = app.state::<AppState>();
            let mut guard = match state.last_hidden_at.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            *guard = Some(Instant::now());
        }
        let _ = win.hide();
        schedule_lazy_unload(app);
    }
}

pub fn show_or_create_flyout(app: &AppHandle) {
    let state = app.state::<AppState>();
    // Cancel any pending lazy-unload timer immediately.
    state.unload_generation.fetch_add(1, Ordering::SeqCst);

    if let Some(win) = app.get_webview_window(FLYOUT_LABEL) {
        position_flyout(&win);
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    let builder = WebviewWindowBuilder::new(app, FLYOUT_LABEL, WebviewUrl::App("index.html".into()))
        .title("PC Optimizer")
        .inner_size(FLYOUT_WIDTH, FLYOUT_HEIGHT)
        .resizable(false)
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false);

    if let Ok(win) = builder.build() {
        position_flyout(&win);
        let _ = win.show();
        let _ = win.set_focus();

        let app_clone = app.clone();
        win.on_window_event(move |event| match event {
            WindowEvent::Focused(false) => {
                hide_flyout(&app_clone);
            }
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_flyout(&app_clone);
            }
            _ => {}
        });
    }
}

pub fn toggle_flyout(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(FLYOUT_LABEL) {
        if win.is_visible().unwrap_or(false) {
            hide_flyout(app);
            return;
        }
    }
    let state = app.state::<AppState>();
    let hidden_just_now = {
        let guard = match state.last_hidden_at.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.is_some_and(|t| t.elapsed() < Duration::from_millis(250))
    };
    if hidden_just_now {
        return;
    }
    show_or_create_flyout(app);
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let boost_item = MenuItem::with_id(app, "boost", "Boost RAM Now", true, None::<&str>)?;
    let open_item = MenuItem::with_id(app, "open", "Open PC Optimizer", true, None::<&str>)?;
    let widget_item = MenuItem::with_id(
        app,
        "toggle_widget",
        "Toggle Mini Widget",
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&boost_item, &open_item, &widget_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("PC Optimizer")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_or_create_flyout(app),
            "boost" => {
                let whitelist = app.state::<AppState>().current_config().ram.whitelist;
                std::thread::spawn(move || {
                    let _ = ram::boost_ram(&whitelist);
                });
            }
            "toggle_widget" => {
                let state = app.state::<AppState>();
                let mut next = state.current_config();
                next.modules.mini_widget = !next.modules.mini_widget;
                if let Ok(saved) = config::save_config(next) {
                    state.replace_config(saved.clone());
                    sync_widget_window(app, None);
                    let _ = app.emit("config-updated", &saved);
                }
            }
            "quit" => {
                EXPLICIT_QUIT.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_flyout(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn spawn_background_monitor(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(3));
        if EXPLICIT_QUIT.load(Ordering::SeqCst) {
            break;
        }

        let snap = ram::get_system_snapshot();
        let used_gb = snap.memory_used_bytes as f64 / 1_073_741_824.0;
        let total_gb = snap.memory_total_bytes as f64 / 1_073_741_824.0;
        let tip = format!(
            "PC Optimizer - RAM {}% ({:.1} / {:.1} GB)",
            snap.memory_usage_pct, used_gb, total_gb
        );

        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            let _ = tray.set_tooltip(Some(&tip));
        }

        // Sync mini floating widget visibility BEFORE auto-boost fullscreen early-continue.
        sync_widget_window(&app, Some(snap.is_fullscreen));

        let state = app.state::<AppState>();
        let cfg = state.current_config();
        if cfg.modules.ram_boost
            && cfg.ram.auto_boost_enabled
            && snap.memory_usage_pct >= cfg.ram.auto_boost_threshold_pct
        {
            if cfg.ram.pause_when_fullscreen && snap.is_fullscreen {
                continue;
            }
            let can_run = {
                let mut guard = match state.last_auto_boost.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                let ready = guard
                    .map(|t| t.elapsed() >= Duration::from_secs(AUTO_BOOST_COOLDOWN_SECS))
                    .unwrap_or(true);
                if ready {
                    *guard = Some(Instant::now());
                }
                ready
            };
            if can_run {
                let _ = ram::boost_ram(&cfg.ram.whitelist);
            }
        }
    });
}
