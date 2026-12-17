use std::collections::HashMap;
use std::sync::atomic::Ordering;

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

use crate::controllers::window_controller::sync_tray_menu_state;
use crate::controllers::{AppState, HoverZoneState};
use crate::models::settings::{CURRENT_SCHEMA_VERSION, USER_SETTINGS_FORMAT_ID};
use crate::models::{
    AppearanceOverrides, CalendarWidgetConfig, ClockStyle, ClockWidgetConfig, ConfigStorageStatus,
    GlobalSettings, ImportSettingsMode, InteractiveRect, ResolvedAppearance, SuiteConfig,
    WeatherWidgetConfig, WindowEffectState,
};
use crate::services::config_store::{
    build_defaults_layer, compute_sparse_overrides, config_dir, export_user_settings_json,
    list_config_backups, merge_imported_overrides, parse_any_settings_to_overrides,
    persist_user_settings_doc, read_backup_file, reset_overrides_section,
    resolve_effective_config_resilient, summarize_user_overrides, user_settings_path,
    write_config_backup,
};
use crate::services::defaults_pusher::sync_remote_defaults;
use crate::services::updater_service::current_app_version;
use crate::services::window_effects::{apply_click_through, apply_window_effects};

pub const SETTINGS_UPDATED_EVENT: &str = "suite-config-updated";

pub fn resolve_for_widget(cfg: &SuiteConfig, widget_id: &str) -> ResolvedAppearance {
    if widget_id.starts_with("widget-ticker-") || widget_id == "ticker" {
        let mut r = cfg.global.resolve(&cfg.market.overrides);
        if !cfg.market.ticker_window_hover_fade {
            r.hover_fade_enabled = false;
        }
        return r;
    }
    match widget_id {
        "weather" | "main" => cfg.global.resolve(&cfg.weather.overrides),
        "calendar" | "widget-calendar" => cfg.global.resolve(&cfg.calendar.overrides),
        "clock" | "widget-clock" => cfg.global.resolve(&cfg.clock.overrides),
        "market" | "widget-market" => cfg.global.resolve(&cfg.market.overrides),
        "settings-center" => {
            let mut r = cfg.global.resolve(&AppearanceOverrides::default());
            if r.backdrop_mode == crate::models::BackdropMode::TransparentGlow {
                r.backdrop_mode = crate::models::BackdropMode::PureGlass;
            }
            r
        }
        "alert-popup" => {
            let mut r = cfg.global.resolve(&AppearanceOverrides::default());
            if r.backdrop_mode == crate::models::BackdropMode::TransparentGlow {
                r.backdrop_mode = crate::models::BackdropMode::PureGlass;
            }
            r.always_on_top = true;
            r.hover_fade_enabled = false;
            r
        }
        other => {
            let overrides = cfg
                .widget_overrides
                .get(other)
                .cloned()
                .unwrap_or_default();
            cfg.global.resolve(&overrides)
        }
    }
}

pub fn clock_config_wants_circular(cfg: &SuiteConfig) -> bool {
    cfg.clock.hide_analog_frame
        && matches!(
            cfg.clock.style,
            ClockStyle::AnalogRealistic | ClockStyle::AnalogGlass
        )
}

pub fn effective_circular_mask(app: &AppHandle, cfg: &SuiteConfig, label: &str) -> bool {
    if label != "clock" && label != "widget-clock" {
        return false;
    }
    let allowed = app
        .try_state::<AppState>()
        .map(|st| st.clock_circular_mask.load(Ordering::Relaxed))
        .unwrap_or(true);
    allowed && clock_config_wants_circular(cfg)
}

/// Apply native window effects across all open windows once per window and return each window's
/// resulting `WindowEffectState` so callers never invoke `apply_window_effects` a second time.
pub fn sync_all_windows_effects(
    app: &AppHandle,
    cfg: &SuiteConfig,
) -> HashMap<String, WindowEffectState> {
    let mut states = HashMap::new();
    for (label, win) in app.webview_windows() {
        let is_widget = label != "settings-center" && label != "alert-popup";
        let resolved = resolve_for_widget(cfg, &label);
        let circular = effective_circular_mask(app, cfg, &label);
        let effect = apply_window_effects(&win, &resolved, is_widget, circular);
        states.insert(label.clone(), effect);
        if label == "alert-popup" {
            let _ = win.set_always_on_top(true);
            let _ = apply_click_through(&win, false);
            continue;
        }
        if label == "widget-clock" {
            if cfg.clock.click_through {
                let _ = apply_click_through(&win, true);
            } else if !resolved.hover_fade_enabled {
                let _ = apply_click_through(&win, false);
            }
        } else if is_widget && !resolved.hover_fade_enabled {
            let _ = apply_click_through(&win, false);
        }
    }
    states
}

pub fn apply_autostart_state(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch
            .enable()
            .map_err(|e| format!("啟用開機自啟動失敗: {}", e))
    } else {
        let _ = autolaunch.disable();
        Ok(())
    }
}

/// Persist sparse user overrides (`user-settings.json`) off the `config` write lock so rapid
/// slider/color saves never stall concurrent readers or block Tokio worker threads.
pub async fn persist_config_snapshot(
    state: &AppState,
    next_cfg: &SuiteConfig,
    force_pin_paths: &[&str],
) -> Result<(), String> {
    let pushed = state.pushed_defaults.read().await.clone();
    let defaults_layer = build_defaults_layer(&pushed);

    let doc_snapshot = {
        let mut doc = state.user_doc.write().await;
        let next_overrides =
            compute_sparse_overrides(&defaults_layer, &doc.overrides, next_cfg, force_pin_paths);
        doc.format = USER_SETTINGS_FORMAT_ID.to_string();
        doc.schema_version = CURRENT_SCHEMA_VERSION;
        doc.last_app_version = current_app_version();
        doc.updated_at = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        doc.overrides = next_overrides;
        doc.clone()
    };

    let _io_guard = state.persist_mutex.lock().await;
    tokio::task::spawn_blocking(move || persist_user_settings_doc(&doc_snapshot))
        .await
        .map_err(|e| format!("寫入設定工作失敗: {}", e))?
}

async fn build_storage_status(state: &AppState) -> ConfigStorageStatus {
    let user_doc = state.user_doc.read().await.clone();
    let pushed = state.pushed_defaults.read().await.clone();
    let migration_note = state.migration_note.read().await.clone();
    let (custom_field_count, customized_sections) = summarize_user_overrides(&user_doc.overrides);
    let backups = tokio::task::spawn_blocking(list_config_backups)
        .await
        .unwrap_or_default();

    ConfigStorageStatus {
        config_dir: config_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        user_settings_path: user_settings_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        schema_version: CURRENT_SCHEMA_VERSION,
        app_version: current_app_version(),
        custom_field_count,
        customized_sections,
        backups,
        defaults_push_version: pushed.defaults_version,
        defaults_push_source: pushed.source,
        defaults_push_synced_at: if pushed.synced_at.is_empty() {
            None
        } else {
            Some(pushed.synced_at)
        },
        extra_palettes: pushed.extra_palettes,
        last_migration_note: migration_note,
    }
}

/// Apply new Layer 2 `PushedDefaultsDoc`, re-resolving ONLY untouched keys (never clobbering user overrides).
pub async fn apply_pushed_defaults_update(
    app: &AppHandle,
    state: &AppState,
    new_pushed: crate::models::PushedDefaultsDoc,
) -> SuiteConfig {
    let defaults_layer = build_defaults_layer(&new_pushed);
    let user_overrides = state.user_doc.read().await.overrides.clone();
    let (resolved_cfg, _) = resolve_effective_config_resilient(&defaults_layer, &user_overrides);

    {
        let mut pushed_guard = state.pushed_defaults.write().await;
        *pushed_guard = new_pushed;
    }
    {
        let mut cfg_guard = state.config.write().await;
        *cfg_guard = resolved_cfg.clone();
    }

    let _ = sync_all_windows_effects(app, &resolved_cfg);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &resolved_cfg);
    resolved_cfg
}

#[tauri::command]
pub async fn get_suite_config(state: State<'_, AppState>) -> Result<SuiteConfig, String> {
    Ok(state.config.read().await.clone())
}

#[tauri::command]
pub async fn save_global_settings(
    global: GlobalSettings,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let updated = {
        let mut guard = state.config.write().await;
        let prev_autostart = guard.global.autostart;
        guard.global = global;
        if guard.global.autostart != prev_autostart {
            let _ = apply_autostart_state(&app, guard.global.autostart);
        }
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &["global.theme"]).await?;

    let mut effect_map = sync_all_windows_effects(&app, &updated);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);

    let label = window.label().to_string();
    if let Some(effect) = effect_map.remove(&label) {
        return Ok(effect);
    }

    let resolved = resolve_for_widget(&updated, &label);
    let circular = effective_circular_mask(&app, &updated, &label);
    Ok(apply_window_effects(
        &window,
        &resolved,
        label != "settings-center",
        circular,
    ))
}

#[tauri::command]
pub async fn save_weather_config(
    weather: WeatherWidgetConfig,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let updated = {
        let mut guard = state.config.write().await;
        guard.weather = weather;
        guard.clone()
    };

    // Always pin county & township so explicit location confirmation stays locked across updates
    persist_config_snapshot(&state, &updated, &["weather.county", "weather.township"]).await?;

    let resolved = resolve_for_widget(&updated, "weather");
    let effect_state = apply_window_effects(&window, &resolved, true, false);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(effect_state)
}

#[tauri::command]
pub async fn save_calendar_config(
    calendar: CalendarWidgetConfig,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let updated = {
        let mut guard = state.config.write().await;
        guard.calendar = calendar;
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &[]).await?;

    let resolved = resolve_for_widget(&updated, "calendar");
    let effect_state = apply_window_effects(&window, &resolved, true, false);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(effect_state)
}

#[tauri::command]
pub async fn save_clock_config(
    clock: ClockWidgetConfig,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let click_through = clock.click_through;
    let updated = {
        let mut guard = state.config.write().await;
        guard.clock = clock;
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &["clock.style"]).await?;

    let resolved = resolve_for_widget(&updated, "clock");
    let circular = effective_circular_mask(&app, &updated, "clock");
    let effect_state = apply_window_effects(&window, &resolved, true, circular);
    if let Some(clock_win) = app.get_webview_window("widget-clock") {
        let _ = apply_click_through(&clock_win, click_through);
    }
    sync_tray_menu_state(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(effect_state)
}

#[tauri::command]
pub async fn set_clock_click_through(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let updated = {
        let mut guard = state.config.write().await;
        guard.clock.click_through = enabled;
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &[]).await?;

    if let Some(clock_win) = app.get_webview_window("widget-clock") {
        apply_click_through(&clock_win, enabled)?;
    }
    sync_tray_menu_state(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(())
}

pub fn toggle_clock_click_through_from_tray(app: &AppHandle) {
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let st = app_handle.state::<AppState>();
        let updated = {
            let mut guard = st.config.write().await;
            guard.clock.click_through = !guard.clock.click_through;
            guard.clone()
        };
        let _ = persist_config_snapshot(&st, &updated, &[]).await;
        if let Some(clock_win) = app_handle.get_webview_window("widget-clock") {
            let _ = apply_click_through(&clock_win, updated.clock.click_through);
        }
        sync_tray_menu_state(&app_handle);
        let _ = app_handle.emit(SETTINGS_UPDATED_EVENT, &updated);
    });
}

#[tauri::command]
pub async fn apply_window_appearance(
    widget_id: String,
    circular_mask: Option<bool>,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<WindowEffectState, String> {
    let cfg = state.config.read().await.clone();
    let resolved = resolve_for_widget(&cfg, &widget_id);
    if widget_id == "clock" || widget_id == "widget-clock" {
        if let Some(mask) = circular_mask {
            state.clock_circular_mask.store(mask, Ordering::Relaxed);
        }
        let _ = apply_click_through(&window, cfg.clock.click_through);
    }
    let circular = effective_circular_mask(&app, &cfg, &widget_id);
    Ok(apply_window_effects(
        &window,
        &resolved,
        widget_id != "settings-center" && widget_id != "alert-popup",
        circular,
    ))
}

#[tauri::command]
pub async fn set_widget_always_on_top(
    widget_id: String,
    enabled: bool,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    window
        .set_always_on_top(enabled)
        .map_err(|e| format!("設定視窗置頂失敗: {}", e))?;

    if widget_id.starts_with("widget-ticker-") || widget_id == "ticker" {
        return Ok(());
    }

    let updated = {
        let mut guard = state.config.write().await;
        match widget_id.as_str() {
            "weather" | "main" if guard.weather.overrides.enabled => {
                guard.weather.overrides.always_on_top = Some(enabled);
            }
            "calendar" | "widget-calendar" if guard.calendar.overrides.enabled => {
                guard.calendar.overrides.always_on_top = Some(enabled);
            }
            "clock" | "widget-clock" if guard.clock.overrides.enabled => {
                guard.clock.overrides.always_on_top = Some(enabled);
            }
            "market" | "widget-market" if guard.market.overrides.enabled => {
                guard.market.overrides.always_on_top = Some(enabled);
            }
            _ => {
                guard.global.always_on_top = enabled;
            }
        }
        guard.clone()
    };

    persist_config_snapshot(&state, &updated, &[]).await?;

    let _ = sync_all_windows_effects(&app, &updated);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);
    Ok(())
}

#[tauri::command]
pub fn set_hover_interactive_rects(
    rects: Vec<InteractiveRect>,
    paused: bool,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let label = window.label().to_string();
    if let Ok(mut map) = state.hover_zones.write() {
        map.insert(label, HoverZoneState { rects, paused });
    }
    if paused {
        let _ = apply_click_through(&window, false);
    }
    Ok(())
}

// ── Layered Persistence, Backup, Import/Export & Defaults Push Commands ───────

#[tauri::command]
pub async fn get_config_storage_status(
    state: State<'_, AppState>,
) -> Result<ConfigStorageStatus, String> {
    Ok(build_storage_status(&state).await)
}

#[tauri::command]
pub async fn export_user_settings(
    include_api_keys: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let doc = state.user_doc.read().await.clone();
    export_user_settings_json(&doc, include_api_keys)
}

#[tauri::command]
pub async fn import_user_settings(
    raw_json: String,
    mode: ImportSettingsMode,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SuiteConfig, String> {
    let pushed = state.pushed_defaults.read().await.clone();
    let defaults_layer = build_defaults_layer(&pushed);
    let current_doc = state.user_doc.read().await.clone();

    let next_overrides = merge_imported_overrides(
        &raw_json,
        mode,
        &current_doc.overrides,
        &defaults_layer,
    )?;

    // Safety backup before applying import
    if let Ok(prev_json) = serde_json::to_string_pretty(&current_doc) {
        let _ = tokio::task::spawn_blocking(move || write_config_backup("pre-import", &prev_json))
            .await;
    }

    let (resolved_cfg, _) = resolve_effective_config_resilient(&defaults_layer, &next_overrides);
    let next_doc = {
        let mut doc = state.user_doc.write().await;
        doc.format = USER_SETTINGS_FORMAT_ID.to_string();
        doc.schema_version = CURRENT_SCHEMA_VERSION;
        doc.last_app_version = current_app_version();
        doc.updated_at = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        doc.overrides = next_overrides;
        doc.clone()
    };
    {
        let mut cfg_guard = state.config.write().await;
        *cfg_guard = resolved_cfg.clone();
    }

    {
        let _io_guard = state.persist_mutex.lock().await;
        tokio::task::spawn_blocking(move || persist_user_settings_doc(&next_doc))
            .await
            .map_err(|e| format!("寫入匯入設定失敗: {}", e))??;
    }

    let _ = sync_all_windows_effects(&app, &resolved_cfg);
    sync_tray_menu_state(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &resolved_cfg);
    Ok(resolved_cfg)
}

#[tauri::command]
pub async fn reset_settings_section(
    section: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SuiteConfig, String> {
    let pushed = state.pushed_defaults.read().await.clone();
    let defaults_layer = build_defaults_layer(&pushed);
    let current_doc = state.user_doc.read().await.clone();

    let mut next_overrides = current_doc.overrides.clone();
    reset_overrides_section(&mut next_overrides, &section)?;

    if let Ok(prev_json) = serde_json::to_string_pretty(&current_doc) {
        let reason = format!("pre-reset-{}", section);
        let _ = tokio::task::spawn_blocking(move || write_config_backup(&reason, &prev_json)).await;
    }

    let (resolved_cfg, _) = resolve_effective_config_resilient(&defaults_layer, &next_overrides);
    let next_doc = {
        let mut doc = state.user_doc.write().await;
        doc.format = USER_SETTINGS_FORMAT_ID.to_string();
        doc.schema_version = CURRENT_SCHEMA_VERSION;
        doc.last_app_version = current_app_version();
        doc.updated_at = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        doc.overrides = next_overrides;
        doc.clone()
    };
    {
        let mut cfg_guard = state.config.write().await;
        *cfg_guard = resolved_cfg.clone();
    }

    {
        let _io_guard = state.persist_mutex.lock().await;
        tokio::task::spawn_blocking(move || persist_user_settings_doc(&next_doc))
            .await
            .map_err(|e| format!("寫入重設設定失敗: {}", e))??;
    }

    let _ = sync_all_windows_effects(&app, &resolved_cfg);
    sync_tray_menu_state(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &resolved_cfg);
    Ok(resolved_cfg)
}

#[tauri::command]
pub async fn restore_config_backup(
    filename: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SuiteConfig, String> {
    let backup_raw = tokio::task::spawn_blocking(move || read_backup_file(&filename))
        .await
        .map_err(|e| format!("讀取備份工作失敗: {}", e))??;

    let pushed = state.pushed_defaults.read().await.clone();
    let defaults_layer = build_defaults_layer(&pushed);
    let next_overrides = parse_any_settings_to_overrides(&backup_raw, &defaults_layer)?;

    let current_doc = state.user_doc.read().await.clone();
    if let Ok(prev_json) = serde_json::to_string_pretty(&current_doc) {
        let _ =
            tokio::task::spawn_blocking(move || write_config_backup("pre-restore", &prev_json))
                .await;
    }

    let (resolved_cfg, _) = resolve_effective_config_resilient(&defaults_layer, &next_overrides);
    let next_doc = {
        let mut doc = state.user_doc.write().await;
        doc.format = USER_SETTINGS_FORMAT_ID.to_string();
        doc.schema_version = CURRENT_SCHEMA_VERSION;
        doc.last_app_version = current_app_version();
        doc.updated_at = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        doc.overrides = next_overrides;
        doc.clone()
    };
    {
        let mut cfg_guard = state.config.write().await;
        *cfg_guard = resolved_cfg.clone();
    }

    {
        let _io_guard = state.persist_mutex.lock().await;
        tokio::task::spawn_blocking(move || persist_user_settings_doc(&next_doc))
            .await
            .map_err(|e| format!("寫入還原設定失敗: {}", e))??;
    }

    let _ = sync_all_windows_effects(&app, &resolved_cfg);
    sync_tray_menu_state(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &resolved_cfg);
    Ok(resolved_cfg)
}

#[tauri::command]
pub async fn sync_pushed_defaults_now(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ConfigStorageStatus, String> {
    let repo = state.config.read().await.global.update.github_repo.clone();
    if let Some(new_doc) = sync_remote_defaults(&state.http, &repo).await? {
        let _ = apply_pushed_defaults_update(&app, &state, new_doc).await;
    }
    Ok(build_storage_status(&state).await)
}

#[tauri::command]
pub fn open_config_folder(app: AppHandle) -> Result<(), String> {
    let Some(dir) = config_dir() else {
        return Err("無法取得設定目錄".to_string());
    };
    let _ = std::fs::create_dir_all(&dir);
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("無法開啟設定資料夾: {}", e))
}
