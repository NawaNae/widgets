pub mod calendar;
pub mod market;
pub mod settings;
pub mod updater;
pub mod weather;
pub mod window_state;

pub use calendar::{
    AlarmAlertPayload, AlertActionPayload, CalendarDayInfo, CalendarReminder,
    CalendarSubscription, CalendarSyncResult, CalendarYearData, SyncedCalendarEvent,
};
pub use market::{
    ticker_window_label, ChartTimeframe, IndicatorBundle, MaSeries, MarketColorScheme,
    MarketOverviewBundle, MarketRegion, MarketWidgetConfig, OhlcvBar, PinnedTickerWindow,
    QuoteSnapshot, TickerChartBundle, TickerSearchItem, WatchlistItem,
};
pub use settings::{
    AlarmItem, AppearanceOverrides, BackdropMode, CalendarWidgetConfig, CatalogPalettePreset,
    ClockStyle, ClockWidgetConfig, ConfigBackupInfo, ConfigStorageStatus, CornerStyle,
    CountdownItem, GlobalSettings, HoverFadeScope, ImportSettingsMode, InteractiveRect,
    PushedDefaultsDoc, ResolvedAppearance, StopwatchItem, SuiteConfig, UpdateSettings,
    UserSettingsDocument, WeatherWidgetConfig, WindowEffectState,
};
pub use updater::{ReleaseAssetInfo, UpdateApplyResult, UpdateCheckResult};
pub use weather::{
    AqiInfo, CurrentWeather, DailyPoint, DetectedLocation, HourlyPoint, TownshipInfo,
    WeatherAlert, WeatherBundle,
};
pub use window_state::{WindowGeometry, WindowStateMap};
