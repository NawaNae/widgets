use chrono::{FixedOffset, Utc};
use tauri::State;

use crate::controllers::AppState;
use crate::models::{DetectedLocation, TownshipInfo, WeatherBundle};
use crate::services::geolocation::detect_taiwan_township;
use crate::services::taiwan_geo::COUNTIES;

#[tauri::command]
pub fn list_counties() -> Vec<String> {
    COUNTIES.iter().map(|c| c.name.to_string()).collect()
}

#[tauri::command]
pub async fn list_townships(
    county: String,
    state: State<'_, AppState>,
) -> Result<Vec<TownshipInfo>, String> {
    state.cwa.list_townships(&county).await
}

#[tauri::command]
pub async fn auto_detect_location(
    state: State<'_, AppState>,
) -> Result<DetectedLocation, String> {
    detect_taiwan_township(&state.http, &state.cwa).await
}

#[tauri::command]
pub async fn get_weather_bundle(
    county: String,
    township: String,
    force_refresh: bool,
    state: State<'_, AppState>,
) -> Result<WeatherBundle, String> {
    if force_refresh {
        state.cwa.clear_cache().await;
        state.aqi.clear_cache().await;
    }

    let weather_cfg = state.config.read().await.weather.clone();
    let (location, current, hourly, daily) = state
        .cwa
        .fetch_township_weather(&county, &township, weather_cfg.use_live_obs)
        .await?;

    let (aqi_res, alerts_res) = tokio::join!(
        state
            .aqi
            .fetch_nearest_aqi(location.lat, location.lon, &weather_cfg.moenv_api_key),
        state.cwa.fetch_alerts(&location)
    );

    let aqi = aqi_res.ok().flatten();
    let (alerts, all_active_alerts) = alerts_res.unwrap_or_default();

    let tw_tz = FixedOffset::east_opt(8 * 3600).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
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
