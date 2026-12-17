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

/// User-created local reminder or memo attached to a calendar date.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarReminder {
    pub id: String,
    /// Date formatted as `YYYY-MM-DD`.
    pub date: String,
    /// Optional 24h time `HH:mm`; `None` or empty means an all-day note/reminder.
    pub time: Option<String>,
    pub title: String,
    pub note: String,
    /// Minutes before `time` to pop up the floating desktop alert (0, 5, 15, 30, 60).
    pub notify_minutes_before: u32,
    pub completed: bool,
    pub sound_enabled: bool,
}

impl Default for CalendarReminder {
    fn default() -> Self {
        Self {
            id: String::new(),
            date: String::new(),
            time: None,
            title: String::new(),
            note: String::new(),
            notify_minutes_before: 0,
            completed: false,
            sound_enabled: true,
        }
    }
}

/// External email/calendar iCalendar (.ics / webcal://) subscription (Gmail, Outlook, iCloud, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarSubscription {
    pub id: String,
    pub name: String,
    /// `"gmail"` | `"outlook"` | `"icloud"` | `"custom"`
    pub provider: String,
    pub url: String,
    pub color: String,
    pub enabled: bool,
}

impl Default for CalendarSubscription {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "我的信箱行事曆".to_string(),
            provider: "gmail".to_string(),
            url: String::new(),
            color: "#60cdff".to_string(),
            enabled: true,
        }
    }
}

/// Event parsed from a subscribed iCalendar (.ics) feed, normalized into local date/time.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedCalendarEvent {
    pub uid: String,
    pub subscription_id: String,
    pub subscription_name: String,
    pub color: String,
    /// Local date `YYYY-MM-DD`.
    pub date: String,
    /// Optional local start time `HH:mm`.
    pub start_time: Option<String>,
    /// Optional local end time `HH:mm`.
    pub end_time: Option<String>,
    pub all_day: bool,
    pub title: String,
    pub location: String,
    pub description: String,
}

/// Aggregated result returned after syncing configured email/calendar subscriptions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSyncResult {
    pub events: Vec<SyncedCalendarEvent>,
    pub synced_at: String,
    pub errors: Vec<String>,
}

/// Payload shown in the dedicated unclipped floating alert window (alarm, timer, or calendar reminder).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmAlertPayload {
    /// `"alarm"` | `"timer"` | `"reminder"`
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub snooze_minutes: Option<u8>,
    pub duration_secs: Option<u64>,
    pub sound_enabled: bool,
    /// `"clock"` | `"calendar"`
    pub source_widget: String,
}

/// Action emitted from the floating alert window back to the originating widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertActionPayload {
    /// `"dismiss"` | `"snooze"` | `"restart"` | `"complete"`
    pub action: String,
    pub id: String,
    pub kind: String,
    pub source_widget: String,
}
