pub mod controllers;
pub mod models;
pub mod services;
pub mod widgets;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, RwLock as StdRwLock};
use std::time::{Duration, Instant};

use reqwest::Client;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tokio::sync::{Mutex as TokioMutex, RwLock};

use crate::controllers::calendar_controller::{
    get_cached_calendar_events, get_taiwan_calendar_year, sync_calendar_subscriptions,
};
use crate::controllers::market_controller::{
    get_market_overview, get_ticker_chart, open_ticker_window, save_market_config, search_tickers,
    set_ticker_window_pinned,
};
use crate::controllers::settings_controller::{
    apply_window_appearance, clock_config_wants_circular, effective_circular_mask,
    export_user_settings, get_config_storage_status, get_suite_config, import_user_settings,
    open_config_folder, reset_settings_section, resolve_for_widget, restore_config_backup,
    save_calendar_config, save_clock_config, save_global_settings, save_weather_config,
    set_clock_click_through, set_hover_interactive_rects, set_widget_always_on_top,
    sync_pushed_defaults_now, toggle_clock_click_through_from_tray,
};
use crate::controllers::update_controller::{
    check_for_updates, download_and_install_update, get_app_version, get_cached_update,
    run_background_update_check,
};
use crate::controllers::weather_controller::{
    auto_detect_location, get_weather_bundle, list_counties, list_townships,
};
use crate::controllers::window_controller::{
    close_current_window, collect_visible_widgets, ensure_settings_center_window,
    ensure_ticker_window, ensure_widget_window, get_active_alert, get_visible_widgets,
    hide_to_tray, list_widgets, open_external_url, open_settings_center,
    open_settings_center_with_section, open_widget, quit_app, record_open_widget, respond_alert,
    restore_saved_window_position, schedule_window_geometry_save, set_widget_visible,
    show_alert_window, sync_tray_menu_state, toggle_widget, toggle_widget_window, TrayMenuState,
};
use crate::controllers::AppState;
use crate::models::{HoverFadeScope, ResolvedAppearance};
use crate::services::aqi_client::AqiClient;
use crate::services::calendar_client::CalendarClient;
use crate::services::config_store::load_config_bundle;
use crate::services::cwa_client::CwaClient;
use crate::services::ics_client::IcsClient;
use crate::services::market_client::MarketClient;
use crate::services::updater_service::{cleanup_previous_update_artifacts, current_app_version};
use crate::services::window_effects::{
    apply_click_through, apply_window_effects, query_cursor_in_window, set_hover_acrylic_suppressed,
};
use crate::services::window_state_store::load_window_state_map;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct HoverFadeEventPayload {
    faded: bool,
    direct: bool,
}

#[derive(Default, Clone, Copy)]
struct HoverWindowTrack {
    faded: bool,
    direct: bool,
    ignoring: bool,
    acrylic_suppressed: bool,
}

struct HoverSampleRow {
    label: String,
    win: tauri::WebviewWindow,
    resolved: ResolvedAppearance,
    circular: bool,
    full_click_through: bool,
    eligible: bool,
    direct_hovered: bool,
    direct_ignoring: bool,
}

fn spawn_hover_fade_poller(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(33));
        let mut tracked: HashMap<String, HoverWindowTrack> = HashMap::new();

        loop {
            interval.tick().await;
            let state = app.state::<AppState>();
            let Ok(cfg) = state.config.try_read() else {
                continue;
            };
            let cfg_snapshot = cfg.clone();
            drop(cfg);

            let zones_snapshot = state
                .hover_zones
                .read()
                .map(|m| m.clone())
                .unwrap_or_default();

            let fade_all = cfg_snapshot.global.hover_fade_scope == HoverFadeScope::All;

            // Pass 1: sample cursor position against every widget window independently.
            let mut rows: Vec<HoverSampleRow> = Vec::new();
            for (label, win) in app.webview_windows() {
                if label == "settings-center" || label == "alert-popup" {
                    continue;
                }
                let prev = tracked.get(&label).copied().unwrap_or_default();
                let visible = win.is_visible().unwrap_or(false);
                let resolved = resolve_for_widget(&cfg_snapshot, &label);
                let circular = effective_circular_mask(&app, &cfg_snapshot, &label);
                let full_click_through = label == "widget-clock" && cfg_snapshot.clock.click_through;
                let zone = zones_snapshot.get(&label);
                let paused = zone.map(|z| z.paused).unwrap_or(false);
                let eligible = visible && resolved.hover_fade_enabled && !full_click_through && !paused;

                let (direct_hovered, direct_ignoring) = if !eligible {
                    (false, false)
                } else if let Some(sample) = query_cursor_in_window(&win) {
                    if !sample.inside {
                        (false, false)
                    } else if sample.lbutton_down && !prev.ignoring {
                        // Keep active drags & button presses uninterrupted until mouse release
                        (prev.direct, false)
                    } else {
                        let over_interactive = zone
                            .map(|z| {
                                z.rects.iter().any(|r| {
                                    let pad = 4.0;
                                    sample.logical_x >= r.x - pad
                                        && sample.logical_x <= r.x + r.w + pad
                                        && sample.logical_y >= r.y - pad
                                        && sample.logical_y <= r.y + r.h + pad
                                })
                            })
                            .unwrap_or(false);
                        (true, !over_interactive)
                    }
                } else {
                    (prev.direct, prev.ignoring)
                };

                rows.push(HoverSampleRow {
                    label,
                    win,
                    resolved,
                    circular,
                    full_click_through,
                    eligible,
                    direct_hovered,
                    direct_ignoring,
                });
            }

            let any_direct_hovered = rows.iter().any(|r| r.direct_hovered);

            // Pass 2: apply targeted per-window fade event, OS acrylic suppression (for ALL faded
            // windows so zero blur remains), and selective click-through on the directly hovered window.
            for row in rows {
                let entry = tracked.entry(row.label.clone()).or_default();

                if !row.eligible {
                    if entry.faded || entry.direct {
                        entry.faded = false;
                        entry.direct = false;
                        let _ = app.emit_to(
                            &row.label,
                            "hover-fade-changed",
                            HoverFadeEventPayload {
                                faded: false,
                                direct: false,
                            },
                        );
                    }
                    if entry.acrylic_suppressed {
                        entry.acrylic_suppressed = false;
                        set_hover_acrylic_suppressed(&row.win, &row.resolved, false, row.circular);
                    }
                    if entry.ignoring {
                        entry.ignoring = false;
                        if !row.full_click_through {
                            let _ = apply_click_through(&row.win, false);
                        }
                    }
                    continue;
                }

                let next_direct = row.direct_hovered;
                let next_faded = next_direct || (fade_all && any_direct_hovered);
                let next_ignoring = row.direct_ignoring;

                if next_faded != entry.faded || next_direct != entry.direct {
                    entry.faded = next_faded;
                    entry.direct = next_direct;
                    // IMPORTANT: use `emit_to(&row.label, ...)` rather than `win.emit(...)`,
                    // because Tauri v2's `win.emit(...)` broadcasts to ALL windows globally!
                    let _ = app.emit_to(
                        &row.label,
                        "hover-fade-changed",
                        HoverFadeEventPayload {
                            faded: next_faded,
                            direct: next_direct,
                        },
                    );
                }

                let want_suppress_acrylic = next_faded;
                if want_suppress_acrylic != entry.acrylic_suppressed {
                    entry.acrylic_suppressed = want_suppress_acrylic;
                    set_hover_acrylic_suppressed(
                        &row.win,
                        &row.resolved,
                        want_suppress_acrylic,
                        row.circular,
                    );
                }

                if next_ignoring != entry.ignoring {
                    entry.ignoring = next_ignoring;
                    let _ = apply_click_through(&row.win, next_ignoring);
                }
            }
        }
    });
}

fn spawn_periodic_update_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Initial gentle delay so app startup and weather/calendar fetches finish first
        tokio::time::sleep(Duration::from_secs(18)).await;
        let mut last_run: Option<Instant> = None;

        loop {
            let (auto_check, interval_hours) = {
                let state = app.state::<AppState>();
                let guard = state.config.read().await;
                (
                    guard.global.update.auto_check,
                    guard.global.update.check_interval_hours.clamp(1, 720),
                )
            };

            let due = match last_run {
                None => true,
                Some(prev) => prev.elapsed() >= Duration::from_secs(interval_hours as u64 * 3600),
            };

            if auto_check && due {
                run_background_update_check(&app).await;
                last_run = Some(Instant::now());
            }

            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    cleanup_previous_update_artifacts();

    let ua = format!("TaiwanWidgetSuite/{} (Desktop)", current_app_version());
    let http = Client::builder()
        .user_agent(ua)
        .timeout(Duration::from_secs(25))
        .build()
        .expect("Failed to initialize HTTP client");

    let loaded = load_config_bundle();
    let initial_config = loaded.config;
    let initial_window_states = load_window_state_map();
    let init_clock_circular = clock_config_wants_circular(&initial_config);
    let state = AppState {
        http: http.clone(),
        cwa: CwaClient::new(http.clone()),
        aqi: AqiClient::new(http.clone()),
        calendar: CalendarClient::new(http.clone()),
        ics: IcsClient::new(http.clone()),
        market: MarketClient::new(http),
        config: Arc::new(RwLock::new(initial_config.clone())),
        user_doc: Arc::new(RwLock::new(loaded.user_doc)),
        pushed_defaults: Arc::new(RwLock::new(loaded.pushed_defaults)),
        migration_note: Arc::new(RwLock::new(loaded.migration_note)),
        persist_mutex: Arc::new(TokioMutex::new(())),
        window_states: Arc::new(StdRwLock::new(initial_window_states)),
        window_state_flush_seq: Arc::new(AtomicU64::new(0)),
        hover_zones: Arc::new(StdRwLock::new(HashMap::new())),
        clock_circular_mask: Arc::new(AtomicBool::new(init_clock_circular)),
        latest_update: Arc::new(RwLock::new(None)),
        active_alert: Arc::new(RwLock::new(None)),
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
                restore_saved_window_position(app.handle(), &win, "main");
                let resolved = resolve_for_widget(&initial_config, "weather");
                let _ = apply_window_effects(&win, &resolved, true, false);

                if !initial_config.open_widgets.is_empty()
                    && !initial_config.open_widgets.iter().any(|w| w == "weather")
                {
                    let _ = win.hide();
                }

                let win_clone = win.clone();
                let app_handle = app.handle().clone();
                win.on_window_event(move |event| match event {
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                        schedule_window_geometry_save(&app_handle, &win_clone, "main");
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
                            record_open_widget(&app_handle, "weather", false);
                            sync_tray_menu_state(&app_handle);
                        }
                    }
                    _ => {}
                });
            }

            // Reopen other widgets the user previously left open (calendar, clock, market)
            for widget_id in &initial_config.open_widgets {
                if widget_id != "weather" {
                    let _ = ensure_widget_window(app.handle(), widget_id);
                }
            }

            // Reopen detached single-ticker windows explicitly pinned by the user
            for pinned in &initial_config.market.pinned_tickers {
                let _ = ensure_ticker_window(
                    app.handle(),
                    &pinned.symbol,
                    &pinned.name,
                    pinned.region,
                    pinned.is_index,
                    pinned.compact,
                );
            }

            // Persistent System Tray menu with live checkmarks, Global Settings Center, and Updater
            let initial_visible = collect_visible_widgets(app.handle());
            let settings_i = MenuItem::with_id(
                app,
                "settings_center",
                "總設定中心（外觀・配色・更新）...",
                true,
                None::<&str>,
            )?;
            let sep0 = PredefinedMenuItem::separator(app)?;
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
            let toggle_market_i = CheckMenuItem::with_id(
                app,
                "toggle_market",
                "台美股看盤",
                true,
                initial_visible.iter().any(|w| w == "market"),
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
            let refresh_i = MenuItem::with_id(
                app,
                "refresh",
                "立即更新氣象、日曆與股市",
                true,
                None::<&str>,
            )?;
            let check_update_i = MenuItem::with_id(
                app,
                "check_update",
                format!("檢查更新 (v{})...", current_app_version()),
                true,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "結束程式", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &settings_i,
                    &sep0,
                    &toggle_weather_i,
                    &toggle_calendar_i,
                    &toggle_clock_i,
                    &toggle_market_i,
                    &sep1,
                    &clock_touch_i,
                    &refresh_i,
                    &check_update_i,
                    &sep2,
                    &quit_i,
                ],
            )?;

            app.manage(TrayMenuState {
                weather: toggle_weather_i,
                calendar: toggle_calendar_i,
                clock: toggle_clock_i,
                market: toggle_market_i,
                clock_click_through: clock_touch_i,
            });

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("臺灣桌面小工具套件（右鍵 / 點擊開啟總設定與小工具開關）")
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "settings_center" => {
                        let _ = ensure_settings_center_window(app);
                    }
                    "toggle_weather" => {
                        let _ = toggle_widget_window(app, "weather");
                    }
                    "toggle_calendar" => {
                        let _ = toggle_widget_window(app, "calendar");
                    }
                    "toggle_clock" => {
                        let _ = toggle_widget_window(app, "clock");
                    }
                    "toggle_market" => {
                        let _ = toggle_widget_window(app, "market");
                    }
                    "toggle_clock_click_through" => {
                        toggle_clock_click_through_from_tray(app);
                    }
                    "refresh" => {
                        let _ = app.emit("tray-refresh", ());
                    }
                    "check_update" => {
                        let _ = open_settings_center_with_section(app, "updates");
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            run_background_update_check(&handle).await;
                        });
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
            spawn_hover_fade_poller(app.handle().clone());
            spawn_periodic_update_checker(app.handle().clone());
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
            get_cached_calendar_events,
            sync_calendar_subscriptions,
            // Market controller
            get_market_overview,
            get_ticker_chart,
            search_tickers,
            save_market_config,
            open_ticker_window,
            set_ticker_window_pinned,
            // Settings controller
            get_suite_config,
            save_global_settings,
            save_weather_config,
            save_calendar_config,
            save_clock_config,
            set_clock_click_through,
            apply_window_appearance,
            set_widget_always_on_top,
            set_hover_interactive_rects,
            get_config_storage_status,
            export_user_settings,
            import_user_settings,
            reset_settings_section,
            restore_config_backup,
            sync_pushed_defaults_now,
            open_config_folder,
            // Updater controller
            get_app_version,
            get_cached_update,
            check_for_updates,
            download_and_install_update,
            // Window / suite controller
            list_widgets,
            get_visible_widgets,
            open_widget,
            toggle_widget,
            set_widget_visible,
            open_settings_center,
            show_alert_window,
            get_active_alert,
            respond_alert,
            hide_to_tray,
            close_current_window,
            quit_app,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TaiwanWeatherWidget");
}
