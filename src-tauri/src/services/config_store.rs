use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;
use directories::ProjectDirs;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::models::settings::{CURRENT_SCHEMA_VERSION, USER_SETTINGS_FORMAT_ID};
use crate::models::{
    CalendarWidgetConfig, ClockWidgetConfig, ConfigBackupInfo, GlobalSettings, ImportSettingsMode,
    MarketWidgetConfig, PushedDefaultsDoc, SuiteConfig, UserSettingsDocument, WeatherWidgetConfig,
};
use crate::services::updater_service::current_app_version;

const MAX_ROTATING_BACKUPS: usize = 5;

/// Paths that Layer 2 (`pushed-defaults.json`) is STRICTLY forbidden from overriding.
/// Even if a remote or bundled defaults manifest includes any of these paths, the merge engine
/// strips them before resolution so user personal identity, styles, schedules, and secrets stay safe.
const NEVER_OVERRIDE_PATHS: &[&str] = &[
    "weather.county",
    "weather.township",
    "weather.moenvApiKey",
    "weather.cwaApiKey",
    "weather.overrides",
    "global.theme",
    "global.backdropMode",
    "global.cornerStyle",
    "global.glassBgColor",
    "global.accentPrimary",
    "global.accentSecondary",
    "global.glowColor",
    "global.autostart",
    "global.alwaysOnTop",
    "global.closeToTray",
    "global.hideFromTaskbar",
    "global.update",
    "calendar.reminders",
    "calendar.subscriptions",
    "calendar.overrides",
    "clock.style",
    "clock.alarms",
    "clock.timers",
    "clock.stopwatches",
    "clock.overrides",
    "market.watchlist",
    "market.pinnedTickers",
    "market.overrides",
    "openWidgets",
    "widgetOverrides",
];

/// Personal identity paths pinned automatically when migrating legacy v1-v4 `settings.json`
/// so existing users keep their exact location, theme, and style even if defaults change later.
const LEGACY_PIN_PATHS: &[&str] = &[
    "weather.county",
    "weather.township",
    "global.theme",
    "global.backdropMode",
    "global.cornerStyle",
    "global.glassOpacity",
    "clock.style",
    "openWidgets",
];

/// Appearance-only paths imported when the user chooses `ImportSettingsMode::AppearanceOnly`.
const APPEARANCE_GLOBAL_KEYS: &[&str] = &[
    "theme",
    "backdropMode",
    "cornerStyle",
    "glassOpacity",
    "glassBgColor",
    "accentPrimary",
    "accentSecondary",
    "glowColor",
    "glowStrength",
    "widgetScale",
    "fontScale",
    "hoverFadeEnabled",
    "hoverFadeOpacity",
    "hoverFadeScope",
];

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

/// Complete runtime bundle produced at startup and maintained alongside `SuiteConfig`.
#[derive(Debug, Clone)]
pub struct LoadedConfigBundle {
    pub config: SuiteConfig,
    pub user_doc: UserSettingsDocument,
    pub pushed_defaults: PushedDefaultsDoc,
    pub migration_note: Option<String>,
}

pub fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .map(|dirs| dirs.config_dir().to_path_buf())
}

pub fn user_settings_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("user-settings.json"))
}

pub fn pushed_defaults_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("pushed-defaults.json"))
}

fn legacy_settings_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

fn backups_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("backups"))
}

fn now_timestamp_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

fn now_filename_stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn sanitize_version_tag(ver: &str) -> String {
    let cleaned: String = ver
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "unknown".to_string()
    } else {
        cleaned
    }
}

/// Atomic file write using temp sibling + `sync_all()` + rename fallback.
pub fn atomic_write_string(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立設定目錄失敗: {}", e))?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let write_tmp = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();

    if write_tmp.is_ok() && fs::rename(&tmp_path, path).is_ok() {
        return Ok(());
    }

    // Fallback on Windows when an AV scanner momentarily holds the destination path
    let _ = fs::remove_file(&tmp_path);
    let mut f = File::create(path).map_err(|e| format!("寫入設定檔失敗: {}", e))?;
    f.write_all(content.as_bytes())
        .map_err(|e| format!("寫入設定檔內容失敗: {}", e))?;
    let _ = f.sync_all();
    Ok(())
}

/// Deep-merge `overlay` JSON onto `base` (objects recurse, primitives & arrays replace).
pub fn deep_merge_value(base: &mut Value, overlay: &Value) {
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(over_map)) => {
            for (k, v) in over_map {
                match base_map.get_mut(k) {
                    Some(existing) if existing.is_object() && v.is_object() => {
                        deep_merge_value(existing, v);
                    }
                    _ => {
                        base_map.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (target, src) => {
            *target = src.clone();
        }
    }
}

fn remove_dot_path(root: &mut Value, dot_path: &str) {
    let parts: Vec<&str> = dot_path.split('.').collect();
    remove_path_segments(root, &parts);
}

fn remove_path_segments(node: &mut Value, segments: &[&str]) {
    let Some((first, rest)) = segments.split_first() else {
        return;
    };
    let Some(map) = node.as_object_mut() else {
        return;
    };
    if rest.is_empty() {
        map.remove(*first);
    } else if let Some(child) = map.get_mut(*first) {
        remove_path_segments(child, rest);
        if child.as_object().map(|m| m.is_empty()).unwrap_or(false) {
            map.remove(*first);
        }
    }
}

fn get_dot_path<'a>(root: &'a Value, dot_path: &str) -> Option<&'a Value> {
    let mut cur = root;
    for seg in dot_path.split('.') {
        cur = cur.as_object()?.get(seg)?;
    }
    Some(cur)
}

fn set_dot_path(root: &mut Value, dot_path: &str, val: Value) {
    let parts: Vec<&str> = dot_path.split('.').collect();
    if parts.is_empty() {
        return;
    }
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    let mut cur = root;
    for (idx, seg) in parts.iter().enumerate() {
        if idx + 1 == parts.len() {
            if let Some(map) = cur.as_object_mut() {
                map.insert((*seg).to_string(), val);
            }
            return;
        }
        let Some(map) = cur.as_object_mut() else {
            return;
        };
        let entry = map
            .entry((*seg).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        cur = entry;
    }
}

/// Remove every path listed in `NEVER_OVERRIDE_PATHS` from a pushed defaults JSON object.
pub fn strip_protected_paths(defaults_val: &mut Value) {
    for path in NEVER_OVERRIDE_PATHS {
        remove_dot_path(defaults_val, path);
    }
    if let Some(map) = defaults_val.as_object_mut() {
        map.remove("schemaVersion");
    }
}

/// Build Layer 1 (`AppDefaults`) + sanitized Layer 2 (`PushedDefaults`).
pub fn build_defaults_layer(pushed: &PushedDefaultsDoc) -> Value {
    let mut base = serde_json::to_value(SuiteConfig::default()).unwrap_or_else(|_| Value::Object(Map::new()));
    let mut safe_pushed = pushed.defaults.clone();
    strip_protected_paths(&mut safe_pushed);
    if safe_pushed.is_object() {
        deep_merge_value(&mut base, &safe_pushed);
    }
    base
}

fn deserialize_section_resilient<T>(
    section_name: &str,
    default_section: &Value,
    merged_section: Option<&Value>,
    warnings: &mut Vec<String>,
) -> T
where
    T: Default + serde::de::DeserializeOwned,
{
    let Some(candidate) = merged_section else {
        return serde_json::from_value::<T>(default_section.clone()).unwrap_or_default();
    };
    if let Ok(parsed) = serde_json::from_value::<T>(candidate.clone()) {
        return parsed;
    }

    // Field-by-field recovery: retain every valid key and revert ONLY the single offending field.
    let mut recovered = default_section.clone();
    if let (Some(rec_map), Some(cand_map)) = (recovered.as_object_mut(), candidate.as_object()) {
        for (k, v) in cand_map {
            let prev = rec_map.get(k).cloned();
            rec_map.insert(k.clone(), v.clone());
            let test_val = Value::Object(rec_map.clone());
            if serde_json::from_value::<T>(test_val).is_err() {
                // Revert only this single bad key
                match prev {
                    Some(p) => {
                        rec_map.insert(k.clone(), p);
                    }
                    None => {
                        rec_map.remove(k);
                    }
                }
                warnings.push(format!("{}.{}", section_name, k));
            }
        }
    } else {
        warnings.push(section_name.to_string());
    }

    serde_json::from_value::<T>(recovered).unwrap_or_default()
}

/// Merge Layer 1+2 (`defaults_layer`) with Layer 3 (`user_overrides`) using per-field
/// resilient deserialization so one bad field or future enum never resets the user's config.
pub fn resolve_effective_config_resilient(
    defaults_layer: &Value,
    user_overrides: &Value,
) -> (SuiteConfig, Vec<String>) {
    let mut merged = defaults_layer.clone();
    if user_overrides.is_object() {
        deep_merge_value(&mut merged, user_overrides);
    }

    // Fast path: entire config valid
    if let Ok(mut cfg) = serde_json::from_value::<SuiteConfig>(merged.clone()) {
        cfg.schema_version = CURRENT_SCHEMA_VERSION;
        return (cfg, Vec::new());
    }

    // Resilient per-section & per-field path
    let mut warnings = Vec::new();
    let global: GlobalSettings = deserialize_section_resilient(
        "global",
        defaults_layer.get("global").unwrap_or(&Value::Null),
        merged.get("global"),
        &mut warnings,
    );
    let weather: WeatherWidgetConfig = deserialize_section_resilient(
        "weather",
        defaults_layer.get("weather").unwrap_or(&Value::Null),
        merged.get("weather"),
        &mut warnings,
    );
    let calendar: CalendarWidgetConfig = deserialize_section_resilient(
        "calendar",
        defaults_layer.get("calendar").unwrap_or(&Value::Null),
        merged.get("calendar"),
        &mut warnings,
    );
    let clock: ClockWidgetConfig = deserialize_section_resilient(
        "clock",
        defaults_layer.get("clock").unwrap_or(&Value::Null),
        merged.get("clock"),
        &mut warnings,
    );
    let market: MarketWidgetConfig = deserialize_section_resilient(
        "market",
        defaults_layer.get("market").unwrap_or(&Value::Null),
        merged.get("market"),
        &mut warnings,
    );

    let open_widgets: Vec<String> = merged
        .get("openWidgets")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_else(|| {
            warnings.push("openWidgets".to_string());
            vec!["weather".to_string()]
        });

    let widget_overrides = merged
        .get("widgetOverrides")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let cfg = SuiteConfig {
        schema_version: CURRENT_SCHEMA_VERSION,
        global,
        weather,
        calendar,
        clock,
        market,
        open_widgets,
        widget_overrides,
    };
    (cfg, warnings)
}

/// Compute the sparse `overrides` JSON tree by diffing `next_cfg` against `defaults_layer`,
/// while preserving:
/// 1. Every previously-customized key in `prev_overrides` (explicit-touch sticky lock),
/// 2. Every unknown future key in `prev_overrides` (forward compatibility across downgrades),
/// 3. Every path in `force_pin_paths` (even if equal to today's default).
pub fn compute_sparse_overrides(
    defaults_layer: &Value,
    prev_overrides: &Value,
    next_cfg: &SuiteConfig,
    force_pin_paths: &[&str],
) -> Value {
    let next_val = serde_json::to_value(next_cfg).unwrap_or_else(|_| Value::Object(Map::new()));
    let mut out = diff_object_preserving(defaults_layer, prev_overrides, &next_val, "");
    if let Some(map) = out.as_object_mut() {
        map.remove("schemaVersion");
    }
    for path in force_pin_paths {
        if let Some(val) = get_dot_path(&next_val, path) {
            set_dot_path(&mut out, path, val.clone());
        }
    }
    out
}

fn diff_object_preserving(defaults: &Value, prev: &Value, next: &Value, prefix: &str) -> Value {
    let (Some(def_map), Some(next_map)) = (defaults.as_object(), next.as_object()) else {
        return next.clone();
    };
    let prev_map = prev.as_object();
    let mut result = Map::new();

    for (k, next_v) in next_map {
        if prefix.is_empty() && k == "schemaVersion" {
            continue;
        }
        let child_prefix = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{}.{}", prefix, k)
        };
        let def_v = def_map.get(k);
        let prev_v = prev_map.and_then(|m| m.get(k));

        match (def_v, next_v) {
            (Some(dv), nv) if dv.is_object() && nv.is_object() => {
                let sub = diff_object_preserving(
                    dv,
                    prev_v.unwrap_or(&Value::Null),
                    nv,
                    &child_prefix,
                );
                if sub.as_object().map(|m| !m.is_empty()).unwrap_or(false) {
                    result.insert(k.clone(), sub);
                }
            }
            (Some(dv), nv) => {
                // Keep if changed from default OR previously explicitly locked by user
                if nv != dv || prev_v.is_some() {
                    result.insert(k.clone(), nv.clone());
                }
            }
            (None, nv) => {
                result.insert(k.clone(), nv.clone());
            }
        }
    }

    // Preserve unknown future keys from `prev_overrides` that are not part of current schema
    if let Some(pm) = prev_map {
        for (k, pv) in pm {
            if !next_map.contains_key(k) && !def_map.contains_key(k) {
                result.insert(k.clone(), pv.clone());
            }
        }
    }

    Value::Object(result)
}

/// Count leaf custom fields and list customized top-level sections for diagnostics UI.
pub fn summarize_user_overrides(overrides: &Value) -> (usize, Vec<String>) {
    fn count_leaves(v: &Value) -> usize {
        match v {
            Value::Object(m) => m.values().map(count_leaves).sum(),
            Value::Null => 0,
            _ => 1,
        }
    }
    let Some(map) = overrides.as_object() else {
        return (0, vec![]);
    };
    let mut sections = Vec::new();
    let mut total = 0usize;
    for (k, v) in map {
        let c = count_leaves(v);
        if c > 0 {
            sections.push(k.clone());
            total += c;
        }
    }
    sections.sort();
    (total, sections)
}

/// Load Layer 2 (`pushed-defaults.json`) from disk, falling back to bundled empty defaults.
pub fn load_pushed_defaults() -> PushedDefaultsDoc {
    let Some(path) = pushed_defaults_path() else {
        return PushedDefaultsDoc::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return PushedDefaultsDoc::default();
    };
    match serde_json::from_str::<PushedDefaultsDoc>(&raw) {
        Ok(mut doc) => {
            strip_protected_paths(&mut doc.defaults);
            doc
        }
        Err(_) => PushedDefaultsDoc::default(),
    }
}

pub fn save_pushed_defaults(doc: &PushedDefaultsDoc) -> Result<(), String> {
    let Some(path) = pushed_defaults_path() else {
        return Err("無法取得設定目錄".to_string());
    };
    let mut clean = doc.clone();
    strip_protected_paths(&mut clean.defaults);
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("序列化推送預設失敗: {}", e))?;
    atomic_write_string(&path, &json)
}

pub fn persist_user_settings_doc(doc: &UserSettingsDocument) -> Result<(), String> {
    let Some(path) = user_settings_path() else {
        return Err("無法取得設定目錄".to_string());
    };
    let json = serde_json::to_string_pretty(doc)
        .map_err(|e| format!("序列化使用者設定失敗: {}", e))?;
    atomic_write_string(&path, &json)
}

/// Create a timestamped backup under `config/backups/` and prune older backups beyond `MAX_ROTATING_BACKUPS`.
pub fn write_config_backup(reason: &str, raw_json: &str) -> Result<String, String> {
    let Some(dir) = backups_dir() else {
        return Err("無法取得備份目錄".to_string());
    };
    fs::create_dir_all(&dir).map_err(|e| format!("建立備份目錄失敗: {}", e))?;
    let safe_reason: String = reason
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let filename = format!("user-settings-{}-{}.json", safe_reason, now_filename_stamp());
    let path = dir.join(&filename);
    atomic_write_string(&path, raw_json)?;
    prune_old_backups(&dir);
    Ok(filename)
}

fn prune_old_backups(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                return None;
            }
            let modified = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            Some((p, modified))
        })
        .collect();

    files.sort_by(|a, b| b.1.cmp(&a.1));
    for (old_path, _) in files.into_iter().skip(MAX_ROTATING_BACKUPS) {
        let _ = fs::remove_file(old_path);
    }
}

pub fn list_config_backups() -> Vec<ConfigBackupInfo> {
    let Some(dir) = backups_dir() else {
        return vec![];
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return vec![];
    };
    let mut items: Vec<(std::time::SystemTime, ConfigBackupInfo)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                return None;
            }
            let filename = p.file_name()?.to_str()?.to_string();
            let meta = e.metadata().ok()?;
            let modified = meta
                .modified()
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let created_dt: chrono::DateTime<Local> = modified.into();
            let reason = parse_backup_reason(&filename);
            Some((
                modified,
                ConfigBackupInfo {
                    filename,
                    created_at: created_dt.format("%Y/%m/%d %H:%M:%S").to_string(),
                    reason,
                    size_bytes: meta.len(),
                },
            ))
        })
        .collect();

    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, info)| info).collect()
}

fn parse_backup_reason(filename: &str) -> String {
    let stem = filename
        .trim_start_matches("user-settings-")
        .trim_end_matches(".json");
    if stem.starts_with("upgrade-") {
        "版本升級自動備份".to_string()
    } else if stem.starts_with("legacy-") {
        "舊版設定檔自動遷移備份".to_string()
    } else if stem.starts_with("pre-import") {
        "匯入設定前安全備份".to_string()
    } else if stem.starts_with("pre-reset") {
        "還原預設前安全備份".to_string()
    } else if stem.starts_with("pre-restore") {
        "還原備份前安全備份".to_string()
    } else {
        "手動 / 自動快照".to_string()
    }
}

pub fn read_backup_file(filename: &str) -> Result<String, String> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
        || !filename.ends_with(".json")
    {
        return Err("備份檔名不合法".to_string());
    }
    let Some(dir) = backups_dir() else {
        return Err("無法取得備份目錄".to_string());
    };
    let path = dir.join(filename);
    fs::read_to_string(&path).map_err(|e| format!("讀取備份檔失敗: {}", e))
}

/// Parse legacy v1-v4 `settings.json` into a `SuiteConfig` with resilient fallback.
pub fn parse_or_migrate(raw: &str) -> SuiteConfig {
    let defaults = serde_json::to_value(SuiteConfig::default())
        .unwrap_or_else(|_| Value::Object(Map::new()));
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return SuiteConfig::default();
    };

    if val.get("schemaVersion").is_some() && val.get("global").is_some() {
        let (cfg, _) = resolve_effective_config_resilient(&defaults, &val);
        return cfg;
    }

    if let Ok(v1) = serde_json::from_value::<LegacyAppSettingsV1>(val) {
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

    SuiteConfig::default()
}

/// Parse either a v5 `UserSettingsDocument` or a legacy v1-v4 `settings.json` into overrides.
pub fn parse_any_settings_to_overrides(
    raw: &str,
    defaults_layer: &Value,
) -> Result<Value, String> {
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("設定檔 JSON 格式錯誤: {}", e))?;
    if !val.is_object() {
        return Err("設定檔根節點必須為 JSON 物件".to_string());
    }

    // Native v5 UserSettingsDocument
    if val.get("format").and_then(|v| v.as_str()) == Some(USER_SETTINGS_FORMAT_ID)
        || (val.get("overrides").and_then(|v| v.as_object()).is_some()
            && val.get("global").is_none())
    {
        let overrides = val
            .get("overrides")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        if !overrides.is_object() {
            return Err("overrides 欄位格式錯誤".to_string());
        }
        return Ok(overrides);
    }

    // Legacy v1-v4 flat or full snapshot
    let legacy_cfg = parse_or_migrate(raw);
    let overrides = compute_sparse_overrides(
        defaults_layer,
        &Value::Object(Map::new()),
        &legacy_cfg,
        LEGACY_PIN_PATHS,
    );
    Ok(overrides)
}

/// Load the 3-layer configuration at startup with automatic v1-v4 → v5 migration,
/// pre-upgrade rotating backups, and automatic corruption recovery.
pub fn load_config_bundle() -> LoadedConfigBundle {
    let app_ver = current_app_version();
    let pushed_defaults = load_pushed_defaults();
    let defaults_layer = build_defaults_layer(&pushed_defaults);

    let Some(user_path) = user_settings_path() else {
        let (cfg, _) = resolve_effective_config_resilient(&defaults_layer, &Value::Object(Map::new()));
        return LoadedConfigBundle {
            config: cfg,
            user_doc: UserSettingsDocument {
                last_app_version: app_ver,
                ..Default::default()
            },
            pushed_defaults,
            migration_note: None,
        };
    };

    let mut migration_note: Option<String> = None;

    // 1. Primary path: `user-settings.json` (Schema v5)
    if user_path.exists() {
        match fs::read_to_string(&user_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<UserSettingsDocument>(&raw).ok().map(|d| (raw, d)))
        {
            Some((raw, mut doc)) => {
                // Version upgrade auto-backup before touching anything
                if !doc.last_app_version.is_empty() && doc.last_app_version != app_ver {
                    let tag = format!(
                        "upgrade-v{}-to-v{}",
                        sanitize_version_tag(&doc.last_app_version),
                        sanitize_version_tag(&app_ver)
                    );
                    let _ = write_config_backup(&tag, &raw);
                    migration_note = Some(format!(
                        "已保留 v{} 個人設定並自動建立升級前備份",
                        doc.last_app_version
                    ));
                    doc.last_app_version = app_ver.clone();
                    doc.schema_version = CURRENT_SCHEMA_VERSION;
                    doc.updated_at = now_timestamp_iso();
                    let _ = persist_user_settings_doc(&doc);
                }

                let (cfg, warnings) =
                    resolve_effective_config_resilient(&defaults_layer, &doc.overrides);
                if !warnings.is_empty() {
                    let note = format!(
                        "偵測到 {} 個跨版不相容欄位（{}），已安全回退該欄位並完整保留其餘設定",
                        warnings.len(),
                        warnings.join(", ")
                    );
                    migration_note = Some(note);
                }
                return LoadedConfigBundle {
                    config: cfg,
                    user_doc: doc,
                    pushed_defaults,
                    migration_note,
                };
            }
            None => {
                // Corrupt `user-settings.json`: preserve damaged file & auto-recover from latest backup
                let corrupt_name = format!("user-settings.corrupt-{}.json", now_filename_stamp());
                if let Some(dir) = user_path.parent() {
                    let _ = fs::rename(&user_path, dir.join(corrupt_name));
                }
                for backup in list_config_backups() {
                    if let Ok(backup_raw) = read_backup_file(&backup.filename) {
                        if let Ok(overrides) =
                            parse_any_settings_to_overrides(&backup_raw, &defaults_layer)
                        {
                            let doc = UserSettingsDocument {
                                format: USER_SETTINGS_FORMAT_ID.to_string(),
                                schema_version: CURRENT_SCHEMA_VERSION,
                                last_app_version: app_ver.clone(),
                                updated_at: now_timestamp_iso(),
                                overrides,
                            };
                            let _ = persist_user_settings_doc(&doc);
                            let (cfg, _) =
                                resolve_effective_config_resilient(&defaults_layer, &doc.overrides);
                            return LoadedConfigBundle {
                                config: cfg,
                                user_doc: doc,
                                pushed_defaults,
                                migration_note: Some(format!(
                                    "偵測到設定檔異常，已自動從備份 {} 還原個人設定",
                                    backup.filename
                                )),
                            };
                        }
                    }
                }
            }
        }
    }

    // 2. One-time transparent migration from legacy `settings.json` (v1-v4)
    if let Some(legacy_path) = legacy_settings_path() {
        if let Ok(legacy_raw) = fs::read_to_string(&legacy_path) {
            let _ = write_config_backup("legacy-pre-v5", &legacy_raw);
            let legacy_cfg = parse_or_migrate(&legacy_raw);
            let overrides = compute_sparse_overrides(
                &defaults_layer,
                &Value::Object(Map::new()),
                &legacy_cfg,
                LEGACY_PIN_PATHS,
            );
            let doc = UserSettingsDocument {
                format: USER_SETTINGS_FORMAT_ID.to_string(),
                schema_version: CURRENT_SCHEMA_VERSION,
                last_app_version: app_ver,
                updated_at: now_timestamp_iso(),
                overrides,
            };
            let _ = persist_user_settings_doc(&doc);
            let (cfg, _) = resolve_effective_config_resilient(&defaults_layer, &doc.overrides);
            return LoadedConfigBundle {
                config: cfg,
                user_doc: doc,
                pushed_defaults,
                migration_note: Some(
                    "已將舊版設定檔無痛升級為分層存檔（user-settings.json），完整保留氣象區、風格與個人資料"
                        .to_string(),
                ),
            };
        }
    }

    // 3. Fresh install
    let doc = UserSettingsDocument {
        format: USER_SETTINGS_FORMAT_ID.to_string(),
        schema_version: CURRENT_SCHEMA_VERSION,
        last_app_version: app_ver,
        updated_at: now_timestamp_iso(),
        overrides: Value::Object(Map::new()),
    };
    let (cfg, _) = resolve_effective_config_resilient(&defaults_layer, &doc.overrides);
    LoadedConfigBundle {
        config: cfg,
        user_doc: doc,
        pushed_defaults,
        migration_note,
    }
}

/// Export current user settings document as formatted JSON (optionally stripping secret API keys).
pub fn export_user_settings_json(
    doc: &UserSettingsDocument,
    include_api_keys: bool,
) -> Result<String, String> {
    let mut exported = doc.clone();
    exported.updated_at = now_timestamp_iso();
    if !include_api_keys {
        remove_dot_path(&mut exported.overrides, "weather.moenvApiKey");
        remove_dot_path(&mut exported.overrides, "weather.cwaApiKey");
    }
    serde_json::to_string_pretty(&exported).map_err(|e| format!("匯出設定失敗: {}", e))
}

/// Merge an imported JSON string into existing user overrides according to `ImportSettingsMode`.
pub fn merge_imported_overrides(
    raw_json: &str,
    mode: ImportSettingsMode,
    current_overrides: &Value,
    defaults_layer: &Value,
) -> Result<Value, String> {
    let incoming = parse_any_settings_to_overrides(raw_json, defaults_layer)?;
    match mode {
        ImportSettingsMode::All => Ok(incoming),
        ImportSettingsMode::AppearanceOnly => {
            let mut next = current_overrides.clone();
            if !next.is_object() {
                next = Value::Object(Map::new());
            }
            if let Some(in_global) = incoming.get("global").and_then(|v| v.as_object()) {
                for key in APPEARANCE_GLOBAL_KEYS {
                    if let Some(val) = in_global.get(*key) {
                        set_dot_path(&mut next, &format!("global.{}", key), val.clone());
                    }
                }
            }
            for widget_sec in ["weather", "calendar", "clock", "market"] {
                if let Some(ov) = incoming
                    .get(widget_sec)
                    .and_then(|w| w.get("overrides"))
                {
                    set_dot_path(&mut next, &format!("{}.overrides", widget_sec), ov.clone());
                }
            }
            if let Some(wov) = incoming.get("widgetOverrides") {
                set_dot_path(&mut next, "widgetOverrides", wov.clone());
            }
            Ok(next)
        }
    }
}

/// Clear user overrides for a specific section so those fields cleanly revert to Layer 1 + Layer 2 defaults.
pub fn reset_overrides_section(overrides: &mut Value, section: &str) -> Result<(), String> {
    if !overrides.is_object() {
        *overrides = Value::Object(Map::new());
    }
    match section {
        "appearance" => {
            for key in APPEARANCE_GLOBAL_KEYS {
                remove_dot_path(overrides, &format!("global.{}", key));
            }
            remove_dot_path(overrides, "weather.overrides");
            remove_dot_path(overrides, "calendar.overrides");
            remove_dot_path(overrides, "clock.overrides");
            remove_dot_path(overrides, "market.overrides");
            remove_dot_path(overrides, "widgetOverrides");
            Ok(())
        }
        "weather" => {
            remove_dot_path(overrides, "weather");
            Ok(())
        }
        "calendar" => {
            remove_dot_path(overrides, "calendar");
            Ok(())
        }
        "clock" => {
            remove_dot_path(overrides, "clock");
            Ok(())
        }
        "market" => {
            remove_dot_path(overrides, "market");
            Ok(())
        }
        "all" => {
            *overrides = Value::Object(Map::new());
            Ok(())
        }
        other => Err(format!("不支援的重設區段：{}", other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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

    #[test]
    fn pushed_defaults_update_untouched_keys_without_overwriting_user_settings() {
        let pushed = PushedDefaultsDoc {
            defaults_version: "2026.12.1".to_string(),
            defaults: json!({
                "global": {
                    "glassOpacity": 0.72,
                    "theme": "minimal-dark"
                },
                "weather": {
                    "county": "高雄市",
                    "township": "苓雅區",
                    "refreshMinutes": 20
                }
            }),
            ..Default::default()
        };

        let defaults_layer = build_defaults_layer(&pushed);
        // Never-override guard must strip protected keys from pushed defaults even for fresh users!
        assert_eq!(defaults_layer["global"]["theme"], "win11-acrylic");
        assert_eq!(defaults_layer["weather"]["county"], "新竹市");
        // Non-protected pushed defaults DO take effect for untouched fields!
        assert_eq!(defaults_layer["global"]["glassOpacity"], 0.72);
        assert_eq!(defaults_layer["weather"]["refreshMinutes"], 20);

        // User customized county & glassOpacity: user layer always wins
        let user_overrides = json!({
            "weather": { "county": "臺北市", "township": "信義區" },
            "global": { "theme": "macos-vibrancy", "glassOpacity": 0.85 }
        });
        let (cfg, warnings) = resolve_effective_config_resilient(&defaults_layer, &user_overrides);
        assert!(warnings.is_empty());
        assert_eq!(cfg.weather.county, "臺北市");
        assert_eq!(cfg.weather.township, "信義區");
        assert_eq!(cfg.global.theme, "macos-vibrancy");
        assert!((cfg.global.glass_opacity - 0.85).abs() < 1e-6);
        // Untouched field picks up pushed default
        assert_eq!(cfg.weather.refresh_minutes, 20);
    }

    #[test]
    fn resilient_deserializer_preserves_valid_fields_when_one_field_is_corrupt() {
        let defaults = build_defaults_layer(&PushedDefaultsDoc::default());
        let user_overrides = json!({
            "weather": {
                "county": "臺中市",
                "township": "西屯區"
            },
            "global": {
                "theme": "win7-aero",
                "accentPrimary": "#f472b6"
            },
            "clock": {
                "style": "future-hologram-invalid-enum",
                "fontSize": 56.0
            }
        });

        let (cfg, warnings) = resolve_effective_config_resilient(&defaults, &user_overrides);
        // Corrupt clock.style falls back to default, while ALL other fields survive intact!
        assert_eq!(warnings, vec!["clock.style".to_string()]);
        assert_eq!(cfg.clock.style, crate::models::ClockStyle::AnalogGlass);
        assert!((cfg.clock.font_size - 56.0).abs() < 1e-6);
        assert_eq!(cfg.weather.county, "臺中市");
        assert_eq!(cfg.weather.township, "西屯區");
        assert_eq!(cfg.global.theme, "win7-aero");
        assert_eq!(cfg.global.accent_primary.as_deref(), Some("#f472b6"));
    }

    #[test]
    fn sparse_diff_preserves_future_unknown_keys_and_explicit_pins() {
        let defaults = build_defaults_layer(&PushedDefaultsDoc::default());
        let prev_overrides = json!({
            "futureMarketWidget": { "watchlist": ["2330.TW", "NVDA"] },
            "weather": { "county": "新竹市" }
        });
        let mut next = SuiteConfig::default();
        next.global.theme = "macos-vibrancy".to_string();

        let sparse = compute_sparse_overrides(
            &defaults,
            &prev_overrides,
            &next,
            &["weather.township"],
        );

        // Future key preserved intact
        assert_eq!(sparse["futureMarketWidget"]["watchlist"][0], "2330.TW");
        // Previously-pinned default county preserved
        assert_eq!(sparse["weather"]["county"], "新竹市");
        // Explicitly pinned township preserved even though equal to default
        assert_eq!(sparse["weather"]["township"], "東區");
        // Modified theme recorded
        assert_eq!(sparse["global"]["theme"], "macos-vibrancy");
        // Untouched defaults omitted so future default pushes can reach them
        assert!(sparse["weather"].get("refreshMinutes").is_none());
    }

    #[test]
    fn appearance_only_import_preserves_weather_location_and_api_keys() {
        let defaults = build_defaults_layer(&PushedDefaultsDoc::default());
        let current = json!({
            "weather": {
                "county": "臺北市",
                "township": "大安區",
                "moenvApiKey": "secret-key-123"
            },
            "global": {
                "theme": "win11-acrylic"
            }
        });
        let imported_raw = r##"{
            "format": "taiwan-widget-suite-user-settings",
            "schemaVersion": 5,
            "overrides": {
                "weather": { "county": "高雄市", "township": "左營區" },
                "global": { "theme": "macos-vibrancy", "accentPrimary": "#34d399" }
            }
        }"##;

        let merged = merge_imported_overrides(
            imported_raw,
            ImportSettingsMode::AppearanceOnly,
            &current,
            &defaults,
        )
        .expect("import should succeed");

        assert_eq!(merged["global"]["theme"], "macos-vibrancy");
        assert_eq!(merged["global"]["accentPrimary"], "#34d399");
        assert_eq!(merged["weather"]["county"], "臺北市");
        assert_eq!(merged["weather"]["township"], "大安區");
        assert_eq!(merged["weather"]["moenvApiKey"], "secret-key-123");
    }

    #[test]
    fn export_without_api_keys_strips_secrets() {
        let doc = UserSettingsDocument {
            overrides: json!({
                "weather": {
                    "county": "臺北市",
                    "moenvApiKey": "my-secret",
                    "cwaApiKey": "my-cwa-secret"
                }
            }),
            ..Default::default()
        };
        let exported = export_user_settings_json(&doc, false).expect("export");
        assert!(!exported.contains("my-secret"));
        assert!(!exported.contains("my-cwa-secret"));
        assert!(exported.contains("臺北市"));
    }
}
