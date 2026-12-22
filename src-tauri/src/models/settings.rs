use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::models::calendar::{CalendarReminder, CalendarSubscription};
use crate::models::market::MarketWidgetConfig;

pub const CURRENT_SCHEMA_VERSION: u32 = 5;
pub const USER_SETTINGS_FORMAT_ID: &str = "taiwan-widget-suite-user-settings";

/// Native window corner preference synced with CSS `--radius-shell` to prevent OS backdrop bleed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CornerStyle {
    #[default]
    Rounded,
    Square,
}

/// Translucent backdrop compositing strategy on desktop platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BackdropMode {
    /// Persistent OS acrylic (Windows SWCA ACCENT_ENABLE_ACRYLICBLURBEHIND / macOS NSVisualEffect).
    /// Stays translucent when unfocused and clips cleanly to OS corner preference.
    #[default]
    Acrylic,
    /// Pure WebView alpha transparency with arbitrary CSS border-radius and zero OS backdrop bleed.
    PureGlass,
    /// Completely transparent background with ambient luminous glow around foreground content.
    TransparentGlow,
}

/// Scope of hover-fade transparency when the mouse enters any widget window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum HoverFadeScope {
    /// Only fade the widget window currently under the cursor.
    #[default]
    Single,
    /// Simultaneously fade ALL visible widgets (and suppress their OS blur) when hovering any widget.
    All,
}

/// Visual mode for the Desktop Clock widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ClockStyle {
    /// Classic physical analog clock with metallic bezel, recessed dial, and realistic hands.
    AnalogRealistic,
    /// Physical analog clock fused with sapphire frosted glass effects and luminous accents.
    #[default]
    AnalogGlass,
    /// Luminous 7-segment LED / OLED electronic clock.
    DigitalElectronic,
    /// Clean pure-numeric typography clock (supports full WPF-Desktop-Clock customization).
    DigitalMinimal,
}

/// GitHub Releases update checker and automatic update policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSettings {
    pub auto_check: bool,
    pub check_interval_hours: u32,
    pub auto_update: bool,
    pub include_prerelease: bool,
    /// Allow syncing non-destructive pushed defaults & extra palette/ticker catalogs from GitHub.
    /// Never overwrites user-customized fields or protected personal settings.
    pub sync_pushed_defaults: bool,
    pub github_repo: String,
    pub last_checked_at: Option<String>,
    pub skipped_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            check_interval_hours: 24,
            auto_update: false,
            include_prerelease: false,
            sync_pushed_defaults: true,
            github_repo: "NawaNae/widgets".to_string(),
            last_checked_at: None,
            skipped_version: None,
        }
    }
}

/// Shared global defaults inherited by all desktop widget windows in the suite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalSettings {
    pub theme: String,
    pub backdrop_mode: BackdropMode,
    pub corner_style: CornerStyle,
    pub glass_opacity: f64,
    /// Custom frosted glass background tint hex (e.g. `#141e30`). `None` uses theme default.
    pub glass_bg_color: Option<String>,
    /// Custom primary accent hex color. `None` uses theme default.
    pub accent_primary: Option<String>,
    /// Custom secondary accent hex color. `None` uses theme default.
    pub accent_secondary: Option<String>,
    pub glow_color: String,
    pub glow_strength: f64,
    pub widget_scale: f64,
    pub font_scale: f64,
    /// Fade non-button surface when mouse enters and auto-pass clicks through faded areas.
    pub hover_fade_enabled: bool,
    /// Opacity (0.0..=0.85) of the faded surface when mouse enters in hover-fade mode.
    pub hover_fade_opacity: f64,
    /// Whether hover-fade applies only to the hovered widget (`single`) or all widgets (`all`).
    pub hover_fade_scope: HoverFadeScope,
    pub always_on_top: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub hide_from_taskbar: bool,
    pub update: UpdateSettings,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            theme: "win11-acrylic".to_string(),
            backdrop_mode: BackdropMode::Acrylic,
            corner_style: CornerStyle::Rounded,
            glass_opacity: 0.78,
            glass_bg_color: None,
            accent_primary: None,
            accent_secondary: None,
            glow_color: "#60cdff".to_string(),
            glow_strength: 0.75,
            widget_scale: 1.0,
            font_scale: 1.0,
            hover_fade_enabled: false,
            hover_fade_opacity: 0.18,
            hover_fade_scope: HoverFadeScope::Single,
            always_on_top: false,
            autostart: false,
            close_to_tray: true,
            hide_from_taskbar: true,
            update: UpdateSettings::default(),
        }
    }
}

fn sanitize_opt_hex(val: &Option<String>) -> Option<String> {
    val.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl GlobalSettings {
    /// Pure deterministic resolution of effective appearance for a widget instance.
    pub fn resolve(&self, overrides: &AppearanceOverrides) -> ResolvedAppearance {
        if !overrides.enabled {
            return ResolvedAppearance {
                theme: self.theme.clone(),
                backdrop_mode: self.backdrop_mode,
                corner_style: self.corner_style,
                glass_opacity: self.glass_opacity.clamp(0.0, 0.98),
                glass_bg_color: sanitize_opt_hex(&self.glass_bg_color),
                accent_primary: sanitize_opt_hex(&self.accent_primary),
                accent_secondary: sanitize_opt_hex(&self.accent_secondary),
                glow_color: self.glow_color.clone(),
                glow_strength: self.glow_strength.clamp(0.0, 1.5),
                widget_scale: self.widget_scale.clamp(0.75, 1.3),
                font_scale: self.font_scale.clamp(0.8, 1.3),
                hover_fade_enabled: self.hover_fade_enabled,
                hover_fade_opacity: self.hover_fade_opacity.clamp(0.0, 0.85),
                always_on_top: self.always_on_top,
                hide_from_taskbar: self.hide_from_taskbar,
            };
        }

        ResolvedAppearance {
            theme: overrides
                .theme
                .clone()
                .unwrap_or_else(|| self.theme.clone()),
            backdrop_mode: overrides.backdrop_mode.unwrap_or(self.backdrop_mode),
            corner_style: overrides.corner_style.unwrap_or(self.corner_style),
            glass_opacity: overrides
                .glass_opacity
                .unwrap_or(self.glass_opacity)
                .clamp(0.0, 0.98),
            glass_bg_color: sanitize_opt_hex(&overrides.glass_bg_color)
                .or_else(|| sanitize_opt_hex(&self.glass_bg_color)),
            accent_primary: sanitize_opt_hex(&overrides.accent_primary)
                .or_else(|| sanitize_opt_hex(&self.accent_primary)),
            accent_secondary: sanitize_opt_hex(&overrides.accent_secondary)
                .or_else(|| sanitize_opt_hex(&self.accent_secondary)),
            glow_color: overrides
                .glow_color
                .clone()
                .unwrap_or_else(|| self.glow_color.clone()),
            glow_strength: overrides
                .glow_strength
                .unwrap_or(self.glow_strength)
                .clamp(0.0, 1.5),
            widget_scale: overrides
                .widget_scale
                .unwrap_or(self.widget_scale)
                .clamp(0.75, 1.3),
            font_scale: overrides
                .font_scale
                .unwrap_or(self.font_scale)
                .clamp(0.8, 1.3),
            hover_fade_enabled: overrides
                .hover_fade_enabled
                .unwrap_or(self.hover_fade_enabled),
            hover_fade_opacity: overrides
                .hover_fade_opacity
                .unwrap_or(self.hover_fade_opacity)
                .clamp(0.0, 0.85),
            always_on_top: overrides.always_on_top.unwrap_or(self.always_on_top),
            hide_from_taskbar: self.hide_from_taskbar,
        }
    }
}

/// Optional per-widget appearance override layer.
/// When `enabled == false` or a field is `None`, the widget inherits from `GlobalSettings`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceOverrides {
    pub enabled: bool,
    pub theme: Option<String>,
    pub backdrop_mode: Option<BackdropMode>,
    pub corner_style: Option<CornerStyle>,
    pub glass_opacity: Option<f64>,
    pub glass_bg_color: Option<String>,
    pub accent_primary: Option<String>,
    pub accent_secondary: Option<String>,
    pub glow_color: Option<String>,
    pub glow_strength: Option<f64>,
    pub widget_scale: Option<f64>,
    pub font_scale: Option<f64>,
    pub hover_fade_enabled: Option<bool>,
    pub hover_fade_opacity: Option<f64>,
    pub always_on_top: Option<bool>,
}

/// Concrete appearance computed from `GlobalSettings + AppearanceOverrides`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedAppearance {
    pub theme: String,
    pub backdrop_mode: BackdropMode,
    pub corner_style: CornerStyle,
    pub glass_opacity: f64,
    pub glass_bg_color: Option<String>,
    pub accent_primary: Option<String>,
    pub accent_secondary: Option<String>,
    pub glow_color: String,
    pub glow_strength: f64,
    pub widget_scale: f64,
    pub font_scale: f64,
    pub hover_fade_enabled: bool,
    pub hover_fade_opacity: f64,
    pub always_on_top: bool,
    pub hide_from_taskbar: bool,
}

/// Logical CSS pixel bounding box for interactive controls that remain clickable in hover-fade mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractiveRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn default_visible_weather_metrics() -> Vec<String> {
    vec![
        "rain".to_string(),
        "humidity".to_string(),
        "wind".to_string(),
        "uv".to_string(),
    ]
}

/// Color mapping strategy for the 7-day forecast temperature range bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TempBarColorMode {
    /// Fixed absolute temperature color scale (°C -> blue/cyan/green/yellow/orange/red).
    #[default]
    Temperature,
    /// Monochrome gradient derived from the active theme accent color.
    Monochrome,
}

/// Weather widget tool-specific configuration + independent appearance overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WeatherWidgetConfig {
    pub county: String,
    pub township: String,
    pub refresh_minutes: u32,
    pub use_live_obs: bool,
    pub show_extra_metrics: bool,
    /// Ordered list of metric IDs to show in the compact divided metric strip:
    /// `"rain"`, `"humidity"`, `"wind"`, `"uv"`, `"sunrise"`, `"sunset"`, `"feelsLike"`.
    pub visible_metrics: Vec<String>,
    pub show_forecast: bool,
    pub show_hourly_chart: bool,
    pub temp_bar_color_mode: TempBarColorMode,
    pub moenv_api_key: String,
    pub cwa_api_key: String,
    pub overrides: AppearanceOverrides,
}

impl Default for WeatherWidgetConfig {
    fn default() -> Self {
        Self {
            county: "新竹市".to_string(),
            township: "東區".to_string(),
            refresh_minutes: 15,
            use_live_obs: true,
            show_extra_metrics: true,
            visible_metrics: default_visible_weather_metrics(),
            show_forecast: true,
            show_hourly_chart: false,
            temp_bar_color_mode: TempBarColorMode::Temperature,
            moenv_api_key: String::new(),
            cwa_api_key: String::new(),
            overrides: AppearanceOverrides::default(),
        }
    }
}

/// Taiwan Calendar widget configuration + independent appearance overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarWidgetConfig {
    pub week_start_sunday: bool,
    pub show_roc_year: bool,
    pub show_holiday_panel: bool,
    /// Display traditional 24 solar terms (二十四節氣) on calendar cells and day details.
    pub show_solar_terms: bool,
    pub reminders: Vec<CalendarReminder>,
    pub subscriptions: Vec<CalendarSubscription>,
    /// Quick external calendar link target when creating reminders: `"google"` | `"outlook"` | `"none"`
    pub quick_calendar_provider: String,
    /// Show desktop alert popup for synced email/ICS events that have a specific start time
    pub notify_synced_events: bool,
    pub overrides: AppearanceOverrides,
}

impl Default for CalendarWidgetConfig {
    fn default() -> Self {
        Self {
            week_start_sunday: true,
            show_roc_year: true,
            show_holiday_panel: true,
            show_solar_terms: false,
            reminders: vec![],
            subscriptions: vec![],
            quick_calendar_provider: "google".to_string(),
            notify_synced_events: false,
            overrides: AppearanceOverrides::default(),
        }
    }
}

/// Single alarm entry supporting smartphone-style schedules and Taiwan national holiday avoidance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AlarmItem {
    pub id: String,
    pub label: String,
    pub hour: u8,
    pub minute: u8,
    pub enabled: bool,
    /// `"once"` | `"daily"` | `"weekdays"` | `"weekends"` | `"custom"`
    pub repeat_mode: String,
    /// Weekday indices (0 = Sun, 1 = Mon, ..., 6 = Sat) used when `repeat_mode == "custom"`.
    pub custom_days: Vec<u8>,
    /// Skip ringing when Taiwan government calendar marks the day as a national holiday.
    pub skip_taiwan_holidays: bool,
    /// When `skip_taiwan_holidays` is true, still ring on Taiwan makeup workdays (補行上班日).
    pub include_makeup_workdays: bool,
    pub snooze_minutes: u8,
    pub sound_enabled: bool,
}

impl Default for AlarmItem {
    fn default() -> Self {
        Self {
            id: "alarm-default".to_string(),
            label: "鬧鐘".to_string(),
            hour: 7,
            minute: 30,
            enabled: true,
            repeat_mode: "weekdays".to_string(),
            custom_days: vec![1, 2, 3, 4, 5],
            skip_taiwan_holidays: true,
            include_makeup_workdays: true,
            snooze_minutes: 5,
            sound_enabled: true,
        }
    }
}

/// Persisted multi-countdown timer entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CountdownItem {
    pub id: String,
    pub label: String,
    pub duration_secs: u64,
}

impl Default for CountdownItem {
    fn default() -> Self {
        Self {
            id: "timer-default".to_string(),
            label: "專注倒數".to_string(),
            duration_secs: 300,
        }
    }
}

/// Persisted multi-stopwatch entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StopwatchItem {
    pub id: String,
    pub label: String,
}

impl Default for StopwatchItem {
    fn default() -> Self {
        Self {
            id: "sw-1".to_string(),
            label: "碼表 1".to_string(),
        }
    }
}

/// Desktop Clock widget configuration (supports realistic analog, glass analog, electronic,
/// pure numeric, 12/24h AM/PM display, multi-alarm, multi-stopwatch, multi-countdown,
/// lock position, and click-through).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClockWidgetConfig {
    pub style: ClockStyle,
    pub use_24_hour: bool,
    pub show_am_pm: bool,
    /// `"en"` (`AM`/`PM`) or `"zh"` (`上午`/`下午`)
    pub am_pm_style: String,
    pub time_format: String,
    pub date_format: String,
    pub show_seconds: bool,
    pub show_date: bool,
    /// Display today's traditional 24 solar term (二十四節氣) on digital and analog clocks.
    pub show_solar_term: bool,
    /// When false (default), only display the solar term badge on the exact transition day.
    /// When true, continuously display the active ~15-day solar term period.
    pub show_solar_term_period: bool,
    pub smooth_sweep: bool,
    pub dial_numerals: String,
    /// Hide the rectangular outer card behind circular analog clocks (keeps circular frosted glass).
    pub hide_analog_frame: bool,
    /// When false (default), 7-segment LED color automatically follows the active theme primary accent.
    pub use_custom_electronic_color: bool,
    pub electronic_color: String,
    pub font_family: String,
    pub font_size: f64,
    pub font_bold: bool,
    pub font_italic: bool,
    pub use_custom_text_color: bool,
    pub text_color: String,
    pub text_opacity: f64,
    pub use_custom_bg_color: bool,
    pub bg_color: String,
    pub bg_opacity: f64,
    pub shadow_enabled: bool,
    pub shadow_color: String,
    pub shadow_blur: f64,
    pub shadow_depth: f64,
    pub shadow_angle: f64,
    pub lock_position: bool,
    pub click_through: bool,
    pub alarms: Vec<AlarmItem>,
    pub timers: Vec<CountdownItem>,
    pub stopwatches: Vec<StopwatchItem>,
    pub overrides: AppearanceOverrides,
}

impl Default for ClockWidgetConfig {
    fn default() -> Self {
        Self {
            style: ClockStyle::AnalogGlass,
            use_24_hour: true,
            show_am_pm: true,
            am_pm_style: "en".to_string(),
            time_format: "HH:mm:ss".to_string(),
            date_format: "yyyy/MM/dd dddd".to_string(),
            show_seconds: true,
            show_date: true,
            show_solar_term: false,
            show_solar_term_period: false,
            smooth_sweep: true,
            dial_numerals: "arabic".to_string(),
            hide_analog_frame: true,
            use_custom_electronic_color: false,
            electronic_color: "#38f2b8".to_string(),
            font_family: "system".to_string(),
            font_size: 48.0,
            font_bold: false,
            font_italic: false,
            use_custom_text_color: false,
            text_color: "#ffffff".to_string(),
            text_opacity: 1.0,
            use_custom_bg_color: false,
            bg_color: "#141a24".to_string(),
            bg_opacity: 0.45,
            shadow_enabled: true,
            shadow_color: "#000000".to_string(),
            shadow_blur: 12.0,
            shadow_depth: 3.0,
            shadow_angle: 135.0,
            lock_position: false,
            click_through: false,
            alarms: vec![],
            timers: vec![
                CountdownItem {
                    id: "timer-5m".to_string(),
                    label: "休息 5 分鐘".to_string(),
                    duration_secs: 300,
                },
                CountdownItem {
                    id: "timer-25m".to_string(),
                    label: "番茄鐘".to_string(),
                    duration_secs: 1500,
                },
            ],
            stopwatches: vec![StopwatchItem {
                id: "sw-1".to_string(),
                label: "碼表 1".to_string(),
            }],
            overrides: AppearanceOverrides::default(),
        }
    }
}

/// Root persisted configuration for the multi-widget suite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SuiteConfig {
    pub schema_version: u32,
    pub global: GlobalSettings,
    pub weather: WeatherWidgetConfig,
    pub calendar: CalendarWidgetConfig,
    pub clock: ClockWidgetConfig,
    pub market: MarketWidgetConfig,
    /// List of widget IDs to automatically restore on app launch.
    pub open_widgets: Vec<String>,
    /// Reserved per-widget override store for future tools.
    pub widget_overrides: HashMap<String, AppearanceOverrides>,
}

impl Default for SuiteConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            global: GlobalSettings::default(),
            weather: WeatherWidgetConfig::default(),
            calendar: CalendarWidgetConfig::default(),
            clock: ClockWidgetConfig::default(),
            market: MarketWidgetConfig::default(),
            open_widgets: vec!["weather".to_string()],
            widget_overrides: HashMap::new(),
        }
    }
}

/// Effective native OS backdrop/corner metrics returned to the View so CSS borders match OS clips pixel-for-pixel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowEffectState {
    /// Exact CSS border-radius in pixels when OS backdrop clipping dictates the window shape
    /// (e.g., `Some(8)` on Win11 DWM rounded acrylic, `Some(0)` for square/Win10 acrylic),
    /// or `None` when WebView CSS controls arbitrary rounding (pure-glass, transparent-glow, or solid themes).
    pub native_corner_radius_px: Option<u32>,
    pub supports_native_round: bool,
    /// True when the OS / desktop compositor provides real behind-window blur (Win10/11 SWCA,
    /// macOS NSVisualEffectView, KDE KWin, Deepin, Picom w/ blur, Hyprland, Wayfire, SwayFX).
    /// When false (e.g., XFCE xfwm4, GNOME Mutter, WSLg Weston), the View applies a clearer
    /// high-legibility fallback surface for Acrylic mode.
    pub supports_native_blur: bool,
}

impl Default for WindowEffectState {
    fn default() -> Self {
        Self {
            native_corner_radius_px: None,
            supports_native_round: false,
            supports_native_blur: false,
        }
    }
}

/// On-disk sparse user settings file (`user-settings.json`, Schema v5).
/// Stores ONLY user-customized / explicitly-locked fields so app updates and pushed defaults
/// never overwrite personal preferences while still delivering new defaults for untouched keys.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserSettingsDocument {
    pub format: String,
    pub schema_version: u32,
    pub last_app_version: String,
    pub updated_at: String,
    /// Sparse JSON object of user overrides; also preserves unknown future keys across downgrades.
    pub overrides: serde_json::Value,
}

impl Default for UserSettingsDocument {
    fn default() -> Self {
        Self {
            format: USER_SETTINGS_FORMAT_ID.to_string(),
            schema_version: CURRENT_SCHEMA_VERSION,
            last_app_version: String::new(),
            updated_at: String::new(),
            overrides: serde_json::json!({}),
        }
    }
}

/// Additive color palette preset delivered by bundled or pushed defaults catalog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogPalettePreset {
    pub id: String,
    pub name: String,
    pub glass_bg_color: Option<String>,
    pub accent_primary: Option<String>,
    pub accent_secondary: Option<String>,
}

impl Default for CatalogPalettePreset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            glass_bg_color: None,
            accent_primary: None,
            accent_secondary: None,
        }
    }
}

/// Layer 2 non-destructive pushed defaults document (`pushed-defaults.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PushedDefaultsDoc {
    pub defaults_version: String,
    pub min_app_version: Option<String>,
    pub synced_at: String,
    /// `"bundled"` | `"github-remote"`
    pub source: String,
    pub sha256: Option<String>,
    /// Suggested default overrides (strictly filtered through NEVER_OVERRIDE_PATHS before merge).
    pub defaults: serde_json::Value,
    /// Additive palette presets appended to the appearance picker without changing user's active style.
    pub extra_palettes: Vec<CatalogPalettePreset>,
}

impl Default for PushedDefaultsDoc {
    fn default() -> Self {
        Self {
            defaults_version: "bundled-v5".to_string(),
            min_app_version: None,
            synced_at: String::new(),
            source: "bundled".to_string(),
            sha256: None,
            defaults: serde_json::json!({}),
            extra_palettes: vec![],
        }
    }
}

/// Metadata for an automatic or pre-upgrade backup snapshot under `config/backups/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConfigBackupInfo {
    pub filename: String,
    pub created_at: String,
    pub reason: String,
    pub size_bytes: u64,
}

impl Default for ConfigBackupInfo {
    fn default() -> Self {
        Self {
            filename: String::new(),
            created_at: String::new(),
            reason: String::new(),
            size_bytes: 0,
        }
    }
}

/// Mode for importing a user settings backup JSON file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ImportSettingsMode {
    /// Replace all user settings overrides (after creating an automatic safety backup).
    #[default]
    All,
    /// Import only appearance/theme/color overrides while preserving weather location, reminders, alarms, and API keys.
    AppearanceOnly,
}

/// Diagnostic summary returned to the Settings Center for backup, defaults push, and reset controls.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ConfigStorageStatus {
    pub config_dir: String,
    pub user_settings_path: String,
    pub schema_version: u32,
    pub app_version: String,
    pub custom_field_count: usize,
    pub customized_sections: Vec<String>,
    pub backups: Vec<ConfigBackupInfo>,
    pub defaults_push_version: String,
    pub defaults_push_source: String,
    pub defaults_push_synced_at: Option<String>,
    pub extra_palettes: Vec<CatalogPalettePreset>,
    pub last_migration_note: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_inherits_global_when_overrides_disabled() {
        let global = GlobalSettings {
            theme: "macos-vibrancy".into(),
            widget_scale: 0.9,
            glass_bg_color: Some("#102420".into()),
            accent_primary: Some("#34d399".into()),
            accent_secondary: Some("#6ee7b7".into()),
            hover_fade_enabled: true,
            hover_fade_opacity: 0.22,
            glow_color: "#ffaa00".into(),
            ..Default::default()
        };
        let overrides = AppearanceOverrides {
            enabled: false,
            theme: Some("minimal-dark".into()),
            glass_bg_color: Some("#ffffff".into()),
            hover_fade_enabled: Some(false),
            widget_scale: Some(1.15),
            glow_color: Some("#00ffcc".into()),
            ..Default::default()
        };
        let resolved = global.resolve(&overrides);
        assert_eq!(resolved.theme, "macos-vibrancy");
        assert_eq!(resolved.glass_bg_color.as_deref(), Some("#102420"));
        assert_eq!(resolved.accent_primary.as_deref(), Some("#34d399"));
        assert_eq!(resolved.accent_secondary.as_deref(), Some("#6ee7b7"));
        assert!(resolved.hover_fade_enabled);
        assert!((resolved.hover_fade_opacity - 0.22).abs() < f64::EPSILON);
        assert_eq!(resolved.glow_color, "#ffaa00");
        assert!((resolved.widget_scale - 0.9).abs() < f64::EPSILON);
    }

    #[test]
    fn resolve_applies_partial_overrides_when_enabled() {
        let global = GlobalSettings {
            theme: "win11-acrylic".into(),
            glass_opacity: 0.78,
            accent_primary: Some("#60cdff".into()),
            font_scale: 1.0,
            ..Default::default()
        };
        let overrides = AppearanceOverrides {
            enabled: true,
            theme: Some("win7-aero".into()),
            backdrop_mode: Some(BackdropMode::TransparentGlow),
            accent_secondary: Some("#f472b6".into()),
            hover_fade_enabled: Some(true),
            hover_fade_opacity: Some(0.15),
            font_scale: Some(1.1),
            ..Default::default()
        };
        let resolved = global.resolve(&overrides);
        assert_eq!(resolved.theme, "win7-aero");
        assert_eq!(resolved.backdrop_mode, BackdropMode::TransparentGlow);
        assert_eq!(resolved.accent_primary.as_deref(), Some("#60cdff"));
        assert_eq!(resolved.accent_secondary.as_deref(), Some("#f472b6"));
        assert!(resolved.hover_fade_enabled);
        assert!((resolved.hover_fade_opacity - 0.15).abs() < f64::EPSILON);
        assert!((resolved.font_scale - 1.1).abs() < f64::EPSILON);
        assert!((resolved.glass_opacity - 0.78).abs() < f64::EPSILON);
    }

    #[test]
    fn v04_new_fields_default_cleanly_on_legacy_json() {
        let cfg: SuiteConfig = serde_json::from_str(r#"{"schemaVersion":4}"#).expect("valid json");
        assert_eq!(
            cfg.weather.visible_metrics,
            vec!["rain", "humidity", "wind", "uv"]
        );
        assert_eq!(cfg.weather.temp_bar_color_mode, TempBarColorMode::Temperature);
        assert!(cfg.clock.hide_analog_frame);
        assert!(!cfg.clock.use_custom_electronic_color);
        assert!(!cfg.clock.show_solar_term);
        assert!(!cfg.clock.show_solar_term_period);
        assert!(!cfg.calendar.show_solar_terms);
        assert_eq!(cfg.global.hover_fade_scope, HoverFadeScope::Single);
    }
}
