use tauri::State;

use crate::controllers::AppState;
use crate::models::CalendarYearData;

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
