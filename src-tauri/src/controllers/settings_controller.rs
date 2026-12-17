use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;

use crate::controllers::window_controller::sync_tray_menu_state;
use crate::controllers::{AppState, HoverZoneState};
use crate::models::{
    AppearanceOverrides, CalendarWidgetConfig, ClockStyle, ClockWidgetConfig, GlobalSettings,
    InteractiveRect, ResolvedAppearance, SuiteConfig, WeatherWidgetConfig, WindowEffectState,
};
use crate::services::config_store::persist_suite_config;
use crate::services::window_effects::{apply_click_through, apply_window_effects};

pub const SETTINGS_UPDATED_EVENT: &str = "suite-config-updated";

pub fn resolve_for_widget(cfg: &SuiteConfig, widget_id: &str) -> ResolvedAppearance {
    match widget_id {
        "weather" | "main" => cfg.global.resolve(&cfg.weather.overrides),
        "calendar" | "widget-calendar" => cfg.global.resolve(&cfg.calendar.overrides),
        "clock" | "widget-clock" => cfg.global.resolve(&cfg.clock.overrides),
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

pub fn sync_all_windows_effects(app: &AppHandle, cfg: &SuiteConfig) {
    for (label, win) in app.webview_windows() {
        let is_widget = label != "settings-center" && label != "alert-popup";
        let resolved = resolve_for_widget(cfg, &label);
        let circular = effective_circular_mask(app, cfg, &label);
        let _ = apply_window_effects(&win, &resolved, is_widget, circular);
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
        persist_suite_config(&guard)?;
        guard.clone()
    };

    sync_all_windows_effects(&app, &updated);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, &updated);

    let label = window.label().to_string();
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
        persist_suite_config(&guard)?;
        guard.clone()
    };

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
        persist_suite_config(&guard)?;
        guard.clone()
    };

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
        persist_suite_config(&guard)?;
        guard.clone()
    };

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
        persist_suite_config(&guard)?;
        guard.clone()
    };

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
            let _ = persist_suite_config(&guard);
            guard.clone()
        };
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
            _ => {
                guard.global.always_on_top = enabled;
            }
        }
        persist_suite_config(&guard)?;
        guard.clone()
    };

    sync_all_windows_effects(&app, &updated);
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
