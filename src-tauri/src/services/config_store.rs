use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::Deserialize;

use crate::models::{GlobalSettings, SuiteConfig, WeatherWidgetConfig};
use crate::models::settings::CURRENT_SCHEMA_VERSION;

/// Legacy v1 flat settings schema kept solely for transparent one-way migration.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyAppSettingsV1 {
    county: Option<String>,
    township: Option<String>,
    theme: Option<String>,
    always_on_top: Option<bool>,
    autostart: Option<bool>,
    close_to_tray: Option<bool>,
    widget_scale: Option<f64>,
    font_scale: Option<f64>,
    glass_opacity: Option<f64>,
    refresh_minutes: Option<u32>,
    use_live_obs: Option<bool>,
    show_extra_metrics: Option<bool>,
    moenv_api_key: Option<String>,
    cwa_api_key: Option<String>,
}

fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

pub fn load_suite_config() -> SuiteConfig {
    let Some(path) = settings_path() else {
        return SuiteConfig::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return SuiteConfig::default();
    };
    parse_or_migrate(&raw)
}

pub fn parse_or_migrate(raw: &str) -> SuiteConfig {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) {
        // v2+ structured SuiteConfig
        if val.get("schemaVersion").is_some() && val.get("global").is_some() {
            if let Ok(mut cfg) = serde_json::from_value::<SuiteConfig>(val) {
                cfg.schema_version = CURRENT_SCHEMA_VERSION;
                return cfg;
            }
        } else if let Ok(v1) = serde_json::from_value::<LegacyAppSettingsV1>(val) {
            let mut global = GlobalSettings::default();
            if let Some(v) = v1.theme {
                global.theme = v;
            }
            if let Some(v) = v1.always_on_top {
                global.always_on_top = v;
            }
            if let Some(v) = v1.autostart {
                global.autostart = v;
            }
            if let Some(v) = v1.close_to_tray {
                global.close_to_tray = v;
            }
            if let Some(v) = v1.widget_scale {
                global.widget_scale = v;
            }
            if let Some(v) = v1.font_scale {
                global.font_scale = v;
            }
            if let Some(v) = v1.glass_opacity {
                global.glass_opacity = v;
            }

            let mut weather = WeatherWidgetConfig::default();
            if let Some(v) = v1.county {
                weather.county = v;
            }
            if let Some(v) = v1.township {
                weather.township = v;
            }
            if let Some(v) = v1.refresh_minutes {
                weather.refresh_minutes = v;
            }
            if let Some(v) = v1.use_live_obs {
                weather.use_live_obs = v;
            }
            if let Some(v) = v1.show_extra_metrics {
                weather.show_extra_metrics = v;
            }
            if let Some(v) = v1.moenv_api_key {
                weather.moenv_api_key = v;
            }
            if let Some(v) = v1.cwa_api_key {
                weather.cwa_api_key = v;
            }

            return SuiteConfig {
                schema_version: CURRENT_SCHEMA_VERSION,
                global,
                weather,
                ..Default::default()
            };
        }
    }
    SuiteConfig::default()
}

pub fn persist_suite_config(config: &SuiteConfig) -> Result<(), String> {
    let Some(path) = settings_path() else {
        return Err("無法取得設定目錄".to_string());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗: {}", e))?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("序列化設定失敗: {}", e))?;

    // Atomic-style write via sibling temp file to prevent corrupting settings.json on crash
    let tmp_path = path.with_extension("json.tmp");
    if fs::write(&tmp_path, &json).is_ok() && fs::rename(&tmp_path, &path).is_ok() {
        return Ok(());
    }
    fs::write(&path, json).map_err(|e| format!("寫入設定檔失敗: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_v1_flat_settings_cleanly() {
        let legacy = r#"{
            "county": "臺北市",
            "township": "大安區",
            "theme": "win7-aero",
            "alwaysOnTop": true,
            "widgetScale": 0.9,
            "glassOpacity": 0.68,
            "refreshMinutes": 10
        }"#;
        let cfg = parse_or_migrate(legacy);
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(cfg.weather.county, "臺北市");
        assert_eq!(cfg.weather.township, "大安區");
        assert_eq!(cfg.global.theme, "win7-aero");
        assert!(cfg.global.always_on_top);
        assert!(cfg.global.hide_from_taskbar);
        assert_eq!(cfg.weather.refresh_minutes, 10);
    }
}
