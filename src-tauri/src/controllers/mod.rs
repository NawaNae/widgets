pub mod calendar_controller;
pub mod settings_controller;
pub mod weather_controller;
pub mod window_controller;

use std::sync::Arc;

use reqwest::Client;
use tokio::sync::RwLock;

use crate::models::SuiteConfig;
use crate::services::aqi_client::AqiClient;
use crate::services::calendar_client::CalendarClient;
use crate::services::cwa_client::CwaClient;

/// Shared application state injected into Tauri controllers.
pub struct AppState {
    pub http: Client,
    pub cwa: CwaClient,
    pub aqi: AqiClient,
    pub calendar: CalendarClient,
    pub config: Arc<RwLock<SuiteConfig>>,
}
