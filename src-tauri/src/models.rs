use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TownshipInfo {
    pub county: String,
    pub township: String,
    pub geocode: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentWeather {
    pub temp: f64,
    pub feels_like: f64,
    pub humidity: i32,
    pub wind_speed: f64,
    pub wind_direction: String,
    pub beaufort: String,
    pub rain_prob: i32,
    pub weather: String,
    pub weather_code: String,
    pub comfort: String,
    pub uv_index: Option<i32>,
    pub uv_level: Option<String>,
    pub high_temp: f64,
    pub low_temp: f64,
    pub obs_station: Option<String>,
    pub obs_time: Option<String>,
    pub is_live_obs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlyPoint {
    pub time: String,
    pub label: String,
    pub temp: f64,
    pub feels_like: f64,
    pub rain_prob: i32,
    pub humidity: i32,
    pub wind_speed: f64,
    pub wind_direction: String,
    pub weather: String,
    pub weather_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyPoint {
    pub date: String,
    pub day_label: String,
    pub temp_min: f64,
    pub temp_max: f64,
    pub rain_prob: i32,
    pub humidity: i32,
    pub uv_index: Option<i32>,
    pub uv_level: Option<String>,
    pub day_weather: String,
    pub day_code: String,
    pub night_weather: String,
    pub night_code: String,
    pub wind_direction: String,
    pub wind_speed: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AqiInfo {
    pub site_name: String,
    pub county: String,
    pub aqi: i32,
    pub status: String,
    pub pollutant: String,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
    pub o3: Option<f64>,
    pub distance_km: f64,
    pub publish_time: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherAlert {
    pub id: String,
    pub event: String,
    pub headline: String,
    pub severity: String, // "yellow" | "orange" | "red" | "info"
    pub severity_label: String,
    pub description: String,
    pub instruction: String,
    pub effective: String,
    pub expires: String,
    pub affected_areas: Vec<String>,
    pub matched_reason: Option<String>,
    pub web_url: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherBundle {
    pub location: TownshipInfo,
    pub current: CurrentWeather,
    pub hourly: Vec<HourlyPoint>,
    pub daily: Vec<DailyPoint>,
    pub aqi: Option<AqiInfo>,
    pub alerts: Vec<WeatherAlert>,
    pub all_active_alerts: Vec<WeatherAlert>,
    pub updated_at: String,
    pub source_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub county: String,
    pub township: String,
    pub theme: String,
    pub always_on_top: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub widget_scale: f64,
    pub font_scale: f64,
    pub glass_opacity: f64,
    pub refresh_minutes: u32,
    pub use_live_obs: bool,
    pub show_extra_metrics: bool,
    pub moenv_api_key: String,
    pub cwa_api_key: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            county: "新竹市".to_string(),
            township: "東區".to_string(),
            theme: "win11-acrylic".to_string(),
            always_on_top: false,
            autostart: false,
            close_to_tray: true,
            widget_scale: 1.0,
            font_scale: 1.0,
            glass_opacity: 0.78,
            refresh_minutes: 15,
            use_live_obs: true,
            show_extra_metrics: true,
            moenv_api_key: String::new(),
            cwa_api_key: String::new(),
        }
    }
}
