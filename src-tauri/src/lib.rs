pub mod controllers;
pub mod models;
pub mod services;
pub mod widgets;

use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tokio::sync::RwLock;

use crate::controllers::calendar_controller::get_taiwan_calendar_year;
use crate::controllers::settings_controller::{
    apply_window_appearance, get_suite_config, resolve_for_widget, save_calendar_config,
    save_clock_config, save_global_settings, save_weather_config, set_clock_click_through,
    set_widget_always_on_top, toggle_clock_click_through_from_tray,
};
use crate::controllers::weather_controller::{
    auto_detect_location, get_weather_bundle, list_counties, list_townships,
};
use crate::controllers::window_controller::{
    close_current_window, collect_visible_widgets, ensure_settings_center_window,
    ensure_widget_window, get_visible_widgets, hide_to_tray, list_widgets, open_external_url,
    open_settings_center, open_widget, quit_app, record_open_widget, set_widget_visible,
    sync_tray_menu_state, toggle_widget, toggle_widget_window, TrayMenuState,
};
use crate::controllers::AppState;
use crate::services::aqi_client::AqiClient;
use crate::services::calendar_client::CalendarClient;
use crate::services::config_store::load_suite_config;
use crate::services::cwa_client::CwaClient;
use crate::services::window_effects::apply_window_effects;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let http = Client::builder()
        .user_agent("TaiwanWeatherWidget/0.3 (Desktop)")
        .timeout(Duration::from_secs(15))
        .build()
        .expect("Failed to initialize HTTP client");

    let initial_config = load_suite_config();
    let state = AppState {
        http: http.clone(),
        cwa: CwaClient::new(http.clone()),
        aqi: AqiClient::new(http.clone()),
        calendar: CalendarClient::new(http),
        config: Arc::new(RwLock::new(initial_config.clone())),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .manage(state)
        .setup(move |app| {
            // Configure main weather widget window initial appearance & taskbar policy
            if let Some(win) = app.get_webview_window("main") {
                let resolved = resolve_for_widget(&initial_config, "weather");
                let _ = apply_window_effects(&win, &resolved, true);

                if !initial_config.open_widgets.is_empty()
                    && !initial_config.open_widgets.iter().any(|w| w == "weather")
                {
                    let _ = win.hide();
                }

                let win_clone = win.clone();
                let app_handle = app.handle().clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let st = app_handle.state::<AppState>();
                        let hide = st
                            .config
                            .try_read()
                            .map(|c| c.global.close_to_tray)
                            .unwrap_or(true);
                        if hide {
                            api.prevent_close();
                            let _ = win_clone.hide();
                            record_open_widget(&app_handle, "weather", false);
                            sync_tray_menu_state(&app_handle);
                        }
                    }
                });
            }

            // Reopen other widgets the user previously left open (calendar, clock)
            for widget_id in &initial_config.open_widgets {
                if widget_id != "weather" {
                    let _ = ensure_widget_window(app.handle(), widget_id);
                }
            }

            // Persistent System Tray menu with live checkmarks for directly toggling all 3 widgets
            let initial_visible = collect_visible_widgets(app.handle());
            let toggle_weather_i = CheckMenuItem::with_id(
                app,
                "toggle_weather",
                "臺灣鄉鎮天氣",
                true,
                initial_visible.iter().any(|w| w == "weather"),
                None::<&str>,
            )?;
            let toggle_calendar_i = CheckMenuItem::with_id(
                app,
                "toggle_calendar",
                "臺灣行事曆",
                true,
                initial_visible.iter().any(|w| w == "calendar"),
                None::<&str>,
            )?;
            let toggle_clock_i = CheckMenuItem::with_id(
                app,
                "toggle_clock",
                "桌面時鐘",
                true,
                initial_visible.iter().any(|w| w == "clock"),
                None::<&str>,
            )?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let clock_touch_i = CheckMenuItem::with_id(
                app,
                "toggle_clock_click_through",
                "桌面時鐘滑鼠穿透",
                true,
                initial_config.clock.click_through,
                None::<&str>,
            )?;
            let settings_i = MenuItem::with_id(
                app,
                "settings_center",
                "主設定與小工具管理...",
                true,
                None::<&str>,
            )?;
            let refresh_i =
                MenuItem::with_id(app, "refresh", "立即更新氣象與日曆", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "結束程式", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &toggle_weather_i,
                    &toggle_calendar_i,
                    &toggle_clock_i,
                    &sep1,
                    &clock_touch_i,
                    &settings_i,
                    &refresh_i,
                    &sep2,
                    &quit_i,
                ],
            )?;

            app.manage(TrayMenuState {
                weather: toggle_weather_i,
                calendar: toggle_calendar_i,
                clock: toggle_clock_i,
                clock_click_through: clock_touch_i,
            });

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("臺灣桌面小工具套件（點擊開關天氣 · 行事曆 · 時鐘）")
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_weather" => {
                        let _ = toggle_widget_window(app, "weather");
                    }
                    "toggle_calendar" => {
                        let _ = toggle_widget_window(app, "calendar");
                    }
                    "toggle_clock" => {
                        let _ = toggle_widget_window(app, "clock");
                    }
                    "toggle_clock_click_through" => {
                        toggle_clock_click_through_from_tray(app);
                    }
                    "settings_center" => {
                        let _ = ensure_settings_center_window(app);
                    }
                    "refresh" => {
                        let _ = app.emit("tray-refresh", ());
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                });

            if let Ok(tray_icon) = Image::from_bytes(include_bytes!("../icons/tray-icon.png")) {
                tray_builder = tray_builder.icon(tray_icon);
            } else if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            sync_tray_menu_state(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Weather controller
            list_counties,
            list_townships,
            get_weather_bundle,
            auto_detect_location,
            // Calendar controller
            get_taiwan_calendar_year,
            // Settings controller
            get_suite_config,
            save_global_settings,
            save_weather_config,
            save_calendar_config,
            save_clock_config,
            set_clock_click_through,
            apply_window_appearance,
            set_widget_always_on_top,
            // Window / suite controller
            list_widgets,
            get_visible_widgets,
            open_widget,
            toggle_widget,
            set_widget_visible,
            open_settings_center,
            hide_to_tray,
            close_current_window,
            quit_app,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TaiwanWeatherWidget");
}
