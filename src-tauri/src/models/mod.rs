pub mod calendar;
pub mod settings;
pub mod updater;
pub mod weather;

pub use calendar::{
    AlarmAlertPayload, AlertActionPayload, CalendarDayInfo, CalendarReminder,
    CalendarSubscription, CalendarSyncResult, CalendarYearData, SyncedCalendarEvent,
};
pub use settings::{
    AlarmItem, AppearanceOverrides, BackdropMode, CalendarWidgetConfig, ClockStyle,
    ClockWidgetConfig, CornerStyle, CountdownItem, GlobalSettings, HoverFadeScope, InteractiveRect,
    ResolvedAppearance, StopwatchItem, SuiteConfig, UpdateSettings, WeatherWidgetConfig,
    WindowEffectState,
};
pub use updater::{ReleaseAssetInfo, UpdateApplyResult, UpdateCheckResult};
pub use weather::{
    AqiInfo, CurrentWeather, DailyPoint, DetectedLocation, HourlyPoint, TownshipInfo,
    WeatherAlert, WeatherBundle,
};
