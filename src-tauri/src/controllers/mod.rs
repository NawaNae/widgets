pub mod calendar_controller;
pub mod market_controller;
pub mod settings_controller;
pub mod update_controller;
pub mod weather_controller;
pub mod window_controller;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, RwLock as StdRwLock};

use reqwest::Client;
use tokio::sync::{Mutex as TokioMutex, RwLock};

use crate::models::{
    AlarmAlertPayload, InteractiveRect, PushedDefaultsDoc, SuiteConfig, UpdateCheckResult,
    UserSettingsDocument, WindowStateMap,
};
use crate::services::aqi_client::AqiClient;
use crate::services::calendar_client::CalendarClient;
use crate::services::cwa_client::CwaClient;
use crate::services::ics_client::IcsClient;
use crate::services::market_client::MarketClient;

/// Per-window interactive bounding boxes reported by the View so hover-fade mode
/// keeps buttons & drag handles clickable while non-button faded areas pass clicks through.
#[derive(Debug, Clone, Default)]
pub struct HoverZoneState {
    pub rects: Vec<InteractiveRect>,
    /// True while a settings sheet, modal, or picker overlay is open (temporarily pauses hover-fade).
    pub paused: bool,
}

/// Shared application state injected into Tauri controllers.
pub struct AppState {
    pub http: Client,
    pub cwa: CwaClient,
    pub aqi: AqiClient,
    pub calendar: CalendarClient,
    pub ics: IcsClient,
    pub market: MarketClient,
    pub config: Arc<RwLock<SuiteConfig>>,
    /// Layer 3 sparse user settings document (`user-settings.json`) synced with `config`.
    pub user_doc: Arc<RwLock<UserSettingsDocument>>,
    /// Layer 2 non-destructive pushed defaults (`pushed-defaults.json`).
    pub pushed_defaults: Arc<RwLock<PushedDefaultsDoc>>,
    /// Optional startup migration or corruption-recovery notice surfaced in Settings Center.
    pub migration_note: Arc<RwLock<Option<String>>>,
    /// Serializes off-lock atomic disk writes so `config` write lock never blocks on file I/O.
    pub persist_mutex: Arc<TokioMutex<()>>,
    /// Independent window geometry state (`window-state.json`) + debounce generation counter.
    pub window_states: Arc<StdRwLock<WindowStateMap>>,
    pub window_state_flush_seq: Arc<AtomicU64>,
    pub hover_zones: Arc<StdRwLock<HashMap<String, HoverZoneState>>>,
    /// Tracks whether the desktop clock window is currently displaying its frameless circular dial.
    pub clock_circular_mask: Arc<AtomicBool>,
    pub latest_update: Arc<RwLock<Option<UpdateCheckResult>>>,
    pub active_alert: Arc<RwLock<Option<AlarmAlertPayload>>>,
}
