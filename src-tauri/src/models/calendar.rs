use serde::{Deserialize, Serialize};

/// A single day record from Taiwan's Directorate-General of Personnel Administration calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarDayInfo {
    /// Date formatted as `YYYY-MM-DD`.
    pub date: String,
    /// Traditional Chinese weekday character (`日`, `一`, ..., `六`).
    pub week: String,
    /// True for statutory holidays, bridge holidays, and regular off-duty weekends.
    pub is_holiday: bool,
    /// True when a Saturday/Sunday is designated as a makeup workday (`補行上班`).
    pub is_makeup_workday: bool,
    /// Holiday or note description (e.g., `開國紀念日`, `春節`, `補行上班`), empty for regular days.
    pub description: String,
}

/// Cached full-year Taiwan calendar payload returned to the Calendar widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarYearData {
    pub year: i32,
    pub source: String,
    pub is_fallback: bool,
    pub days: Vec<CalendarDayInfo>,
}
