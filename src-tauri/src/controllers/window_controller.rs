use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::menu::CheckMenuItem;
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_opener::OpenerExt;

use crate::controllers::settings_controller::{
    effective_circular_mask, persist_config_snapshot, resolve_for_widget, SETTINGS_UPDATED_EVENT,
};
use crate::controllers::AppState;
use crate::models::{ticker_window_label, AlarmAlertPayload, AlertActionPayload, MarketRegion};
use crate::services::window_effects::{
    apply_click_through, apply_window_effects, clear_window_effect_cache,
};
use crate::services::window_state_store::{
    capture_window_geometry, restore_window_position_if_valid, save_window_state_map,
};
use crate::widgets::{builtin_widgets, find_widget, WidgetDescriptor};

pub const SETTINGS_CENTER_LABEL: &str = "settings-center";
pub const ALERT_POPUP_LABEL: &str = "alert-popup";
pub const WIDGETS_VISIBILITY_EVENT: &str = "widgets-visibility-changed";
pub const ALERT_PAYLOAD_EVENT: &str = "alert-payload-updated";
pub const ALERT_ACTION_EVENT: &str = "alert-action";

/// Managed handles to native system tray checkable menu items so visibility & click-through
/// stay synchronized regardless of whether toggled from the tray, settings, or window buttons.
pub struct TrayMenuState {
    pub weather: CheckMenuItem<Wry>,
    pub calendar: CheckMenuItem<Wry>,
    pub clock: CheckMenuItem<Wry>,
    pub market: CheckMenuItem<Wry>,
    pub clock_click_through: CheckMenuItem<Wry>,
}

pub fn collect_visible_widgets(app: &AppHandle) -> Vec<String> {
    let mut visible = Vec::new();
    for w in builtin_widgets() {
        if let Some(win) = app.get_webview_window(&w.window_label) {
            if win.is_visible().unwrap_or(false) {
                visible.push(w.id);
            }
        }
    }
    visible
}

pub fn sync_tray_menu_state(app: &AppHandle) {
    let visible = collect_visible_widgets(app);
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        let _ = tray_state
            .weather
            .set_checked(visible.iter().any(|w| w == "weather"));
        let _ = tray_state
            .calendar
            .set_checked(visible.iter().any(|w| w == "calendar"));
        let _ = tray_state
            .clock
            .set_checked(visible.iter().any(|w| w == "clock"));
        let _ = tray_state
            .market
            .set_checked(visible.iter().any(|w| w == "market"));

        if let Some(st) = app.try_state::<AppState>() {
            if let Ok(cfg) = st.config.try_read() {
                let _ = tray_state
                    .clock_click_through
                    .set_checked(cfg.clock.click_through);
            }
        }
    }
    let _ = app.emit(WIDGETS_VISIBILITY_EVENT, &visible);
}

pub fn record_open_widget(app: &AppHandle, widget_id: &str, is_open: bool) {
    let app_handle = app.clone();
    let id = widget_id.to_string();
    tauri::async_runtime::spawn(async move {
        let st = app_handle.state::<AppState>();
        let updated = {
            let mut guard = st.config.write().await;
            if is_open {
                if !guard.open_widgets.iter().any(|w| w == &id) {
                    guard.open_widgets.push(id);
                }
            } else {
                guard.open_widgets.retain(|w| w != &id);
            }
            guard.clone()
        };
        let _ = persist_config_snapshot(&st, &updated, &["openWidgets"]).await;
        let _ = app_handle.emit(SETTINGS_UPDATED_EVENT, &updated);
    });
}

/// Restore saved outer desktop coordinates for `label` if they still fall inside a connected monitor.
pub fn restore_saved_window_position(app: &AppHandle, win: &WebviewWindow, label: &str) {
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    let saved = st
        .window_states
        .read()
        .ok()
        .and_then(|map| map.windows.get(label).copied());
    if let Some(geom) = saved {
        let _ = restore_window_position_if_valid(win, &geom);
    }
}

/// Record window position/size changes with a 500ms coalesced background disk write to `window-state.json`.
pub fn schedule_window_geometry_save(app: &AppHandle, win: &WebviewWindow, label: &str) {
    let Some(geom) = capture_window_geometry(win) else {
        return;
    };
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    if let Ok(mut map) = st.window_states.write() {
        if map.windows.get(label) == Some(&geom) {
            return;
        }
        map.windows.insert(label.to_string(), geom);
    } else {
        return;
    }

    let seq = st
        .window_state_flush_seq
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1);
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let st = app_handle.state::<AppState>();
        if st.window_state_flush_seq.load(Ordering::Relaxed) != seq {
            return;
        }
        let snapshot = match st.window_states.read() {
            Ok(m) => m.clone(),
            Err(_) => return,
        };
        let _ = tokio::task::spawn_blocking(move || save_window_state_map(&snapshot)).await;
    });
}

fn reapply_widget_effects(app: &AppHandle, win: &WebviewWindow, widget_id: &str) {
    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(cfg) = st.config.try_read() {
            let resolved = resolve_for_widget(&cfg, widget_id);
            let circular = effective_circular_mask(app, &cfg, widget_id);
            let _ = apply_window_effects(win, &resolved, true, circular);
            if widget_id == "clock" {
                let _ = apply_click_through(win, cfg.clock.click_through);
            }
        }
    }
}

pub fn ensure_widget_window(app: &AppHandle, widget_id: &str) -> Result<(), String> {
    let desc = find_widget(widget_id)
        .ok_or_else(|| format!("找不到小工具：{}", widget_id))?;

    if let Some(win) = app.get_webview_window(&desc.window_label) {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        clear_window_effect_cache(&desc.window_label);
        reapply_widget_effects(app, &win, &desc.id);
        record_open_widget(app, &desc.id, true);
        sync_tray_menu_state(app);
        return Ok(());
    }

    let url_str = if desc.id == "weather" {
        "index.html".to_string()
    } else {
        format!("index.html?view={}", desc.id)
    };
    let url = WebviewUrl::App(url_str.into());

    let (min_w, min_h, max_w, max_h) = match desc.id.as_str() {
        "calendar" => (260.0, 280.0, 560.0, 740.0),
        "clock" => (180.0, 96.0, 760.0, 760.0),
        "market" => (320.0, 260.0, 1080.0, 900.0),
        _ => (252.0, 128.0, 520.0, 780.0),
    };

    // Explicitly set RGBA(0, 0, 0, 0) background_color so tao's Windows WM_ERASEBKGND
    // paints transparent black (0x00000000) instead of leaving an opaque white host surface
    // behind the transparent WebView2 (matching WindowBuilder::with_config for "main").
    let win = WebviewWindowBuilder::new(app, &desc.window_label, url)
        .title(&desc.title)
        .inner_size(desc.default_width, desc.default_height)
        .min_inner_size(min_w, min_h)
        .max_inner_size(max_w, max_h)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .shadow(cfg!(not(target_os = "windows")))
        .skip_taskbar(true)
        .center()
        .build()
        .map_err(|e| format!("開啟 {} 視窗失敗: {}", desc.title, e))?;

    restore_saved_window_position(app, &win, &desc.window_label);
    reapply_widget_effects(app, &win, &desc.id);

    let win_clone = win.clone();
    let app_handle = app.clone();
    let id_clone = desc.id.clone();
    let label_clone = desc.window_label.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(_) => {
            schedule_window_geometry_save(&app_handle, &win_clone, &label_clone);
        }
        WindowEvent::Resized(_) => {
            schedule_window_geometry_save(&app_handle, &win_clone, &label_clone);
            if id_clone == "clock" {
                reapply_widget_effects(&app_handle, &win_clone, &id_clone);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            let st = app_handle.state::<AppState>();
            let hide = st
                .config
                .try_read()
                .map(|c| c.global.close_to_tray)
                .unwrap_or(true);
            if hide {
                api.prevent_close();
                let _ = win_clone.hide();
                record_open_widget(&app_handle, &id_clone, false);
                sync_tray_menu_state(&app_handle);
            }
        }
        _ => {}
    });

    record_open_widget(app, &desc.id, true);
    sync_tray_menu_state(app);
    Ok(())
}

pub fn set_widget_visible_internal(
    app: &AppHandle,
    widget_id: &str,
    visible: bool,
) -> Result<Vec<String>, String> {
    let desc = find_widget(widget_id)
        .ok_or_else(|| format!("找不到小工具：{}", widget_id))?;

    if visible {
        ensure_widget_window(app, &desc.id)?;
    } else {
        if let Some(win) = app.get_webview_window(&desc.window_label) {
            let _ = win.hide();
        }
        record_open_widget(app, &desc.id, false);
        sync_tray_menu_state(app);
    }

    Ok(collect_visible_widgets(app))
}

pub fn toggle_widget_window(app: &AppHandle, widget_id: &str) -> Result<bool, String> {
    let desc = find_widget(widget_id)
        .ok_or_else(|| format!("找不到小工具：{}", widget_id))?;

    let currently_visible = app
        .get_webview_window(&desc.window_label)
        .and_then(|win| win.is_visible().ok())
        .unwrap_or(false);

    let next_visible = !currently_visible;
    set_widget_visible_internal(app, &desc.id, next_visible)?;
    Ok(next_visible)
}

pub fn ensure_settings_center_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(SETTINGS_CENTER_LABEL) {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return Ok(());
    }

    let url = WebviewUrl::App("index.html?view=settings-center".into());
    let win = WebviewWindowBuilder::new(app, SETTINGS_CENTER_LABEL, url)
        .title("小工具共用總設定中心")
        .inner_size(456.0, 660.0)
        .min_inner_size(380.0, 480.0)
        .max_inner_size(620.0, 860.0)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .shadow(cfg!(not(target_os = "windows")))
        .skip_taskbar(true)
        .center()
        .build()
        .map_err(|e| format!("開啟共用設定視窗失敗: {}", e))?;

    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(cfg) = st.config.try_read() {
            let resolved = resolve_for_widget(&cfg, SETTINGS_CENTER_LABEL);
            let _ = apply_window_effects(&win, &resolved, false, false);
        }
    }
    restore_saved_window_position(app, &win, SETTINGS_CENTER_LABEL);

    let win_clone = win.clone();
    let app_handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            schedule_window_geometry_save(&app_handle, &win_clone, SETTINGS_CENTER_LABEL);
        }
        WindowEvent::Destroyed => {
            clear_window_effect_cache(SETTINGS_CENTER_LABEL);
        }
        _ => {}
    });

    Ok(())
}

pub fn open_settings_center_with_section(app: &AppHandle, section: &str) -> Result<(), String> {
    ensure_settings_center_window(app)?;
    let _ = app.emit("settings-center-focus-section", section);
    Ok(())
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.as_bytes() {
        let ch = *b as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Open (or focus) a detached floating window dedicated to a single stock or market index.
/// Multiple distinct tickers can be opened simultaneously (`widget-ticker-<sanitized>`).
pub fn ensure_ticker_window(
    app: &AppHandle,
    symbol: &str,
    name: &str,
    region: MarketRegion,
    is_index: bool,
    compact: bool,
) -> Result<(), String> {
    let label = ticker_window_label(symbol);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        clear_window_effect_cache(&label);
        reapply_widget_effects(app, &win, &label);
        return Ok(());
    }

    let region_str = match region {
        MarketRegion::Tw => "TW",
        MarketRegion::Us => "US",
        MarketRegion::Index => "INDEX",
    };
    let url_str = format!(
        "index.html?view=ticker&symbol={}&name={}&region={}&isIndex={}&compact={}",
        encode_query_component(symbol),
        encode_query_component(name),
        region_str,
        if is_index { "1" } else { "0" },
        if compact { "1" } else { "0" },
    );
    let url = WebviewUrl::App(url_str.into());
    let (init_w, init_h) = if compact {
        (292.0, 186.0)
    } else {
        (580.0, 468.0)
    };

    let win = WebviewWindowBuilder::new(app, &label, url)
        .title(format!("{} ({})", name, symbol))
        .inner_size(init_w, init_h)
        .min_inner_size(248.0, 152.0)
        .max_inner_size(1120.0, 860.0)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .shadow(cfg!(not(target_os = "windows")))
        .skip_taskbar(true)
        .center()
        .build()
        .map_err(|e| format!("開啟 {} 獨立看盤視窗失敗: {}", name, e))?;

    restore_saved_window_position(app, &win, &label);
    reapply_widget_effects(app, &win, &label);

    let win_clone = win.clone();
    let app_handle = app.clone();
    let label_clone = label.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            schedule_window_geometry_save(&app_handle, &win_clone, &label_clone);
        }
        WindowEvent::Destroyed => {
            clear_window_effect_cache(&label_clone);
        }
        _ => {}
    });

    Ok(())
}

/// Show (or update) the dedicated unclipped floating alert window for alarms, timers, and calendar reminders.
pub async fn ensure_alert_popup_window(
    app: &AppHandle,
    payload: AlarmAlertPayload,
) -> Result<(), String> {
    {
        let st = app.state::<AppState>();
        *st.active_alert.write().await = Some(payload.clone());
    }

    if let Some(win) = app.get_webview_window(ALERT_POPUP_LABEL) {
        if let Some(st) = app.try_state::<AppState>() {
            if let Ok(cfg) = st.config.try_read() {
                let resolved = resolve_for_widget(&cfg, ALERT_POPUP_LABEL);
                let _ = apply_window_effects(&win, &resolved, false, false);
            }
        }
        let _ = win.set_always_on_top(true);
        let _ = apply_click_through(&win, false);
        let _ = win.center();
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        let _ = win.emit(ALERT_PAYLOAD_EVENT, &payload);
        return Ok(());
    }

    let url = WebviewUrl::App("index.html?view=alert".into());
    let win = WebviewWindowBuilder::new(app, ALERT_POPUP_LABEL, url)
        .title("提醒通知")
        .inner_size(336.0, 224.0)
        .min_inner_size(300.0, 196.0)
        .max_inner_size(420.0, 320.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .background_color(Color(0, 0, 0, 0))
        .shadow(cfg!(not(target_os = "windows")))
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .build()
        .map_err(|e| format!("開啟提醒視窗失敗: {}", e))?;

    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(cfg) = st.config.try_read() {
            let resolved = resolve_for_widget(&cfg, ALERT_POPUP_LABEL);
            let _ = apply_window_effects(&win, &resolved, false, false);
        }
    }
    let _ = win.set_always_on_top(true);
    let _ = win.set_focus();

    let win_clone = win.clone();
    let app_handle = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = win_clone.hide();
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let st = handle.state::<AppState>();
                let prev = st.active_alert.write().await.take();
                if let Some(alert) = prev {
                    let _ = handle.emit(
                        ALERT_ACTION_EVENT,
                        AlertActionPayload {
                            action: "dismiss".to_string(),
                            id: alert.id,
                            kind: alert.kind,
                            source_widget: alert.source_widget,
                        },
                    );
                }
            });
        }
    });

    let _ = win.emit(ALERT_PAYLOAD_EVENT, &payload);
    Ok(())
}

#[tauri::command]
pub async fn show_alert_window(
    payload: AlarmAlertPayload,
    app: AppHandle,
) -> Result<(), String> {
    ensure_alert_popup_window(&app, payload).await
}

#[tauri::command]
pub async fn get_active_alert(state: State<'_, AppState>) -> Result<Option<AlarmAlertPayload>, String> {
    Ok(state.active_alert.read().await.clone())
}

#[tauri::command]
pub async fn respond_alert(
    action: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let prev = state.active_alert.write().await.take();
    if let Some(win) = app.get_webview_window(ALERT_POPUP_LABEL) {
        let _ = win.hide();
    }
    if let Some(alert) = prev {
        let _ = app.emit(
            ALERT_ACTION_EVENT,
            AlertActionPayload {
                action,
                id: alert.id,
                kind: alert.kind,
                source_widget: alert.source_widget,
            },
        );
    }
    Ok(())
}

#[tauri::command]
pub fn list_widgets() -> Vec<WidgetDescriptor> {
    builtin_widgets()
}

#[tauri::command]
pub fn get_visible_widgets(app: AppHandle) -> Vec<String> {
    collect_visible_widgets(&app)
}

#[tauri::command]
pub async fn open_widget(widget_id: String, app: AppHandle) -> Result<(), String> {
    ensure_widget_window(&app, &widget_id)
}

#[tauri::command]
pub async fn toggle_widget(widget_id: String, app: AppHandle) -> Result<bool, String> {
    toggle_widget_window(&app, &widget_id)
}

#[tauri::command]
pub async fn set_widget_visible(
    widget_id: String,
    visible: bool,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    set_widget_visible_internal(&app, &widget_id, visible)
}

#[tauri::command]
pub async fn open_settings_center(
    app: AppHandle,
    _state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_settings_center_window(&app)
}

#[tauri::command]
pub fn hide_to_tray(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let label = window.label().to_string();
    window.hide().map_err(|e| format!("隱藏視窗失敗: {}", e))?;
    if let Some(desc) = find_widget(&label) {
        record_open_widget(&app, &desc.id, false);
    }
    sync_tray_menu_state(&app);
    Ok(())
}

#[tauri::command]
pub fn close_current_window(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| format!("關閉視窗失敗: {}", e))
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn open_external_url(url: String, app: AppHandle) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("僅允許開啟 http/https 連結".to_string());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("無法開啟網頁: {}", e))
}
