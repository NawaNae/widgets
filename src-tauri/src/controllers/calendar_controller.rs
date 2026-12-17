use tauri::State;

use crate::controllers::AppState;
use crate::models::{CalendarSyncResult, CalendarYearData};

#[tauri::command]
pub async fn get_taiwan_calendar_year(
    year: i32,
    force_refresh: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CalendarYearData, String> {
    state
        .calendar
        .get_year(year, force_refresh.unwrap_or(false))
        .await
}

#[tauri::command]
pub async fn get_cached_calendar_events(
    state: State<'_, AppState>,
) -> Result<CalendarSyncResult, String> {
    Ok(state.ics.get_cached().await)
}

#[tauri::command]
pub async fn sync_calendar_subscriptions(
    force_refresh: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CalendarSyncResult, String> {
    let subs = state.config.read().await.calendar.subscriptions.clone();
    Ok(state
        .ics
        .sync_subscriptions(&subs, force_refresh.unwrap_or(true))
        .await)
}
