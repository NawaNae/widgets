use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;

use crate::models::AppSettings;

fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

pub fn load_settings() -> AppSettings {
    let Some(path) = settings_path() else {
        return AppSettings::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    serde_json::from_str::<AppSettings>(&raw).unwrap_or_default()
}

pub fn persist_settings(settings: &AppSettings) -> Result<(), String> {
    let Some(path) = settings_path() else {
        return Err("無法取得設定目錄".to_string());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗: {}", e))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("序列化設定失敗: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("寫入設定檔失敗: {}", e))
}
