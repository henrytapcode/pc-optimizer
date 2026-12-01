use crate::models::{AppConfig, AppError};
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("pc-optimizer").join("config.json")
}

pub fn load_config() -> AppConfig {
    load_config_from(&default_config_path())
}

pub fn load_config_from(path: &Path) -> AppConfig {
    match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<AppConfig>(&raw)
            .unwrap_or_default()
            .sanitized(),
        Err(_) => AppConfig::default().sanitized(),
    }
}

pub fn save_config(config: AppConfig) -> Result<AppConfig, AppError> {
    save_config_to(&default_config_path(), config)
}

pub fn save_config_to(path: &Path, config: AppConfig) -> Result<AppConfig, AppError> {
    let clean = config.sanitized();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::io_error(format!("Failed to create config directory: {e}")))?;
    }

    let payload = serde_json::to_string_pretty(&clean)
        .map_err(|e| AppError::io_error(format!("Failed to serialize config: {e}")))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &payload)
        .map_err(|e| AppError::io_error(format!("Failed to write temp config: {e}")))?;

    if fs::rename(&tmp_path, path).is_err() {
        fs::copy(&tmp_path, path)
            .map_err(|e| AppError::io_error(format!("Failed to persist config: {e}")))?;
        let _ = fs::remove_file(&tmp_path);
    }

    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_file(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("pc-opt-test-{name}-{nanos}.json"))
    }

    #[test]
    fn sanitizes_bounds_and_whitelist() {
        let cfg = AppConfig {
            lazy_webview_unload_sec: 999,
            ram: crate::models::RamConfig {
                auto_boost_threshold_pct: 120,
                whitelist: vec![
                    " Code.EXE ".into(),
                    "".into(),
                    "code.exe".into(),
                    "Game.exe".into(),
                ],
                ..crate::models::RamConfig::default()
            },
            ..AppConfig::default()
        };

        let clean = cfg.sanitized();
        assert_eq!(clean.ram.auto_boost_threshold_pct, 95);
        assert_eq!(clean.lazy_webview_unload_sec, 300);
        assert_eq!(clean.ram.whitelist, vec!["code.exe", "game.exe"]);
    }

    #[test]
    fn saves_and_loads_roundtrip() {
        let path = unique_temp_file("roundtrip");
        let cfg = AppConfig {
            lazy_webview_unload_sec: 20,
            ram: crate::models::RamConfig {
                auto_boost_enabled: true,
                auto_boost_threshold_pct: 82,
                ..crate::models::RamConfig::default()
            },
            ..AppConfig::default()
        };

        let saved = save_config_to(&path, cfg).expect("save should succeed");
        let loaded = load_config_from(&path);
        assert_eq!(saved, loaded);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn falls_back_to_default_on_corrupt_json() {
        let path = unique_temp_file("corrupt");
        fs::write(&path, "{not valid json").expect("write corrupt");
        let loaded = load_config_from(&path);
        assert_eq!(loaded, AppConfig::default().sanitized());
        let _ = fs::remove_file(&path);
    }
}
