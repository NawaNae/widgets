pub mod alert_matcher;
pub mod aqi_client;
pub mod config;
pub mod cwa_client;
pub mod models;
pub mod taiwan_geo;

use std::sync::Arc;
use std::time::Duration;

use chrono::FixedOffset;
use chrono::Utc;
use reqwest::Client;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::RwLock;

use crate::aqi_client::AqiClient;
use crate::config::{load_settings, persist_settings};
use crate::cwa_client::CwaClient;
use crate::models::{AppSettings, TownshipInfo, WeatherBundle};
use crate::taiwan_geo::COUNTIES;

struct AppState {
    cwa: CwaClient,
    aqi: AqiClient,
    settings: Arc<RwLock<AppSettings>>,
}

#[tauri::command]
fn list_counties() -> Vec<String> {
    COUNTIES.iter().map(|c| c.name.to_string()).collect()
}

#[tauri::command]
async fn list_townships(
    county: String,
    state: State<'_, AppState>,
) -> Result<Vec<TownshipInfo>, String> {
    state.cwa.list_townships(&county).await
}

#[tauri::command]
async fn get_weather_bundle(
    county: String,
    township: String,
    force_refresh: bool,
    state: State<'_, AppState>,
) -> Result<WeatherBundle, String> {
    if force_refresh {
        state.cwa.clear_cache().await;
        state.aqi.clear_cache().await;
    }

    let settings = state.settings.read().await.clone();
    let (location, current, hourly, daily) = state
        .cwa
        .fetch_township_weather(&county, &township, settings.use_live_obs)
        .await?;

    let (aqi_res, alerts_res) = tokio::join!(
        state
            .aqi
            .fetch_nearest_aqi(location.lat, location.lon, &settings.moenv_api_key),
        state.cwa.fetch_alerts(&location)
    );

    let aqi = aqi_res.ok().flatten();
    let (alerts, all_active_alerts) = alerts_res.unwrap_or_default();

    let tw_tz = FixedOffset::east_opt(8 * 3600).unwrap();
    let updated_at = Utc::now()
        .with_timezone(&tw_tz)
        .format("%H:%M")
        .to_string();

    let source_note = if current.is_live_obs {
        "氣象署鄉鎮預報 + 即時測站 + 環境部 AQI".to_string()
    } else {
        "氣象署鄉鎮預報 + 環境部 AQI".to_string()
    };

    Ok(WeatherBundle {
        location,
        current,
        hourly,
        daily,
        aqi,
        alerts,
        all_active_alerts,
        updated_at,
        source_note,
    })
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
async fn save_settings(
    settings: AppSettings,
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    persist_settings(&settings)?;
    {
        let mut guard = state.settings.write().await;
        *guard = settings.clone();
    }
    let _ = window.set_always_on_top(settings.always_on_top);
    let _ = apply_autostart_state(&app, settings.autostart);
    apply_native_vibrancy(&window, &settings.theme);
    Ok(())
}

#[tauri::command]
async fn set_always_on_top(
    enabled: bool,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    window
        .set_always_on_top(enabled)
        .map_err(|e| format!("設定視窗置頂失敗: {}", e))?;
    let mut guard = state.settings.write().await;
    guard.always_on_top = enabled;
    let _ = persist_settings(&guard);
    Ok(())
}

#[tauri::command]
async fn set_autostart(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    apply_autostart_state(&app, enabled)?;
    let mut guard = state.settings.write().await;
    guard.autostart = enabled;
    let _ = persist_settings(&guard);
    Ok(())
}

#[tauri::command]
fn apply_theme_effect(theme: String, window: WebviewWindow) {
    apply_native_vibrancy(&window, &theme);
}

#[tauri::command]
fn hide_to_tray(window: WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|e| format!("隱藏視窗失敗: {}", e))
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn open_external_url(url: String, app: AppHandle) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("僅允許開啟 http/https 連結".to_string());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("無法開啟網頁: {}", e))
}

fn apply_autostart_state(app: &AppHandle, enabled: bool) -> Result<(), String> {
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

fn apply_native_vibrancy(window: &WebviewWindow, theme: &str) {
    #[cfg(target_os = "windows")]
    {
        use window_vibrancy::{apply_acrylic, apply_blur, clear_acrylic, clear_blur};
        let _ = clear_acrylic(window);
        let _ = clear_blur(window);
        match theme {
            "win11-acrylic" => {
                let _ = apply_acrylic(window, Some((18, 24, 34, 150)));
            }
            "macos-vibrancy" => {
                let _ = apply_acrylic(window, Some((22, 26, 36, 140)));
            }
            "win7-aero" => {
                let _ = apply_blur(window, Some((24, 52, 86, 130)));
            }
            _ => {
                // Minimal solid themes: keep pure crisp surface without OS tint bleed
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial};
        let _ = clear_vibrancy(window);
        match theme {
            "win11-acrylic" | "macos-vibrancy" | "win7-aero" => {
                let _ = apply_vibrancy(window, NSVisualEffectMaterial::HudWindow, None, Some(16.0));
            }
            _ => {}
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = (window, theme);
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let http = Client::builder()
        .user_agent("TaiwanWeatherWidget/0.1 (Desktop)")
        .timeout(Duration::from_secs(15))
        .build()
        .expect("Failed to initialize HTTP client");

    let initial_settings = load_settings();
    let state = AppState {
        cwa: CwaClient::new(http.clone()),
        aqi: AqiClient::new(http),
        settings: Arc::new(RwLock::new(initial_settings.clone())),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .manage(state)
        .setup(move |app| {
            // Configure main window initial state
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_always_on_top(initial_settings.always_on_top);
                apply_native_vibrancy(&win, &initial_settings.theme);

                // Close button hides to tray when close_to_tray is enabled
                let win_clone = win.clone();
                let app_handle = app.handle().clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let st = app_handle.state::<AppState>();
                        let hide = st
                            .settings
                            .try_read()
                            .map(|s| s.close_to_tray)
                            .unwrap_or(true);
                        if hide {
                            api.prevent_close();
                            let _ = win_clone.hide();
                        }
                    }
                });
            }

            // Build persistent System Tray menu
            let toggle_i = MenuItem::with_id(app, "toggle", "顯示 / 隱藏天氣小工具", true, None::<&str>)?;
            let refresh_i = MenuItem::with_id(app, "refresh", "立即更新氣象資料", true, None::<&str>)?;
            let pin_i = MenuItem::with_id(app, "pin", "切換視窗置頂 (Always on Top)", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "結束程式", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_i, &refresh_i, &pin_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("臺灣鄉鎮天氣小工具")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_main_window(app),
                    "refresh" => {
                        let _ = app.emit("tray-refresh", ());
                    }
                    "pin" => {
                        let _ = app.emit("tray-toggle-pin", ());
                    }
                    "quit" => {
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
                        toggle_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_counties,
            list_townships,
            get_weather_bundle,
            get_settings,
            save_settings,
            set_always_on_top,
            set_autostart,
            apply_theme_effect,
            hide_to_tray,
            quit_app,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TaiwanWeatherWidget");
}
