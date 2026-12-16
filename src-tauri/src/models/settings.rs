use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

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

/// Shared global defaults inherited by all desktop widget windows in the suite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalSettings {
    pub theme: String,
    pub backdrop_mode: BackdropMode,
    pub corner_style: CornerStyle,
    pub glass_opacity: f64,
    pub glow_color: String,
    pub glow_strength: f64,
    pub widget_scale: f64,
    pub font_scale: f64,
    pub always_on_top: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub hide_from_taskbar: bool,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            theme: "win11-acrylic".to_string(),
            backdrop_mode: BackdropMode::Acrylic,
            corner_style: CornerStyle::Rounded,
            glass_opacity: 0.78,
            glow_color: "#60cdff".to_string(),
            glow_strength: 0.75,
            widget_scale: 1.0,
            font_scale: 1.0,
            always_on_top: false,
            autostart: false,
            close_to_tray: true,
            hide_from_taskbar: true,
        }
    }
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
                glow_color: self.glow_color.clone(),
                glow_strength: self.glow_strength.clamp(0.0, 1.5),
                widget_scale: self.widget_scale.clamp(0.75, 1.3),
                font_scale: self.font_scale.clamp(0.8, 1.3),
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
    pub glow_color: Option<String>,
    pub glow_strength: Option<f64>,
    pub widget_scale: Option<f64>,
    pub font_scale: Option<f64>,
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
    pub glow_color: String,
    pub glow_strength: f64,
    pub widget_scale: f64,
    pub font_scale: f64,
    pub always_on_top: bool,
    pub hide_from_taskbar: bool,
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
    pub show_hourly_chart: bool,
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
            show_hourly_chart: false,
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
    pub overrides: AppearanceOverrides,
}

impl Default for CalendarWidgetConfig {
    fn default() -> Self {
        Self {
            week_start_sunday: true,
            show_roc_year: true,
            show_holiday_panel: true,
            overrides: AppearanceOverrides::default(),
        }
    }
}

/// Desktop Clock widget configuration (supports realistic analog, glass analog, electronic,
/// pure numeric, WPF-Desktop-Clock customization, lock position, and click-through).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClockWidgetConfig {
    pub style: ClockStyle,
    pub time_format: String,
    pub date_format: String,
    pub show_seconds: bool,
    pub show_date: bool,
    pub smooth_sweep: bool,
    pub dial_numerals: String,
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
    pub overrides: AppearanceOverrides,
}

impl Default for ClockWidgetConfig {
    fn default() -> Self {
        Self {
            style: ClockStyle::AnalogGlass,
            time_format: "HH:mm:ss".to_string(),
            date_format: "yyyy/MM/dd dddd".to_string(),
            show_seconds: true,
            show_date: true,
            smooth_sweep: true,
            dial_numerals: "arabic".to_string(),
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
            open_widgets: vec!["weather".to_string()],
            widget_overrides: HashMap::new(),
        }
    }
}

/// Effective native OS backdrop/corner metrics returned to the View so CSS borders match OS clips pixel-for-pixel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowEffectState {
    /// Exact CSS border-radius in pixels when OS backdrop clipping dictates the window shape
    /// (e.g., `Some(8)` on Win11 DWM rounded acrylic, `Some(0)` for square/Win10 acrylic),
    /// or `None` when WebView CSS controls arbitrary rounding (pure-glass, transparent-glow, or solid themes).
    pub native_corner_radius_px: Option<u32>,
    pub supports_native_round: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_inherits_global_when_overrides_disabled() {
        let global = GlobalSettings {
            theme: "macos-vibrancy".into(),
            widget_scale: 0.9,
            glow_color: "#ffaa00".into(),
            ..Default::default()
        };
        let overrides = AppearanceOverrides {
            enabled: false,
            theme: Some("minimal-dark".into()),
            widget_scale: Some(1.15),
            glow_color: Some("#00ffcc".into()),
            ..Default::default()
        };
        let resolved = global.resolve(&overrides);
        assert_eq!(resolved.theme, "macos-vibrancy");
        assert_eq!(resolved.glow_color, "#ffaa00");
        assert!((resolved.widget_scale - 0.9).abs() < f64::EPSILON);
    }

    #[test]
    fn resolve_applies_partial_overrides_when_enabled() {
        let global = GlobalSettings {
            theme: "win11-acrylic".into(),
            glass_opacity: 0.78,
            font_scale: 1.0,
            ..Default::default()
        };
        let overrides = AppearanceOverrides {
            enabled: true,
            theme: Some("win7-aero".into()),
            backdrop_mode: Some(BackdropMode::TransparentGlow),
            font_scale: Some(1.1),
            ..Default::default()
        };
        let resolved = global.resolve(&overrides);
        assert_eq!(resolved.theme, "win7-aero");
        assert_eq!(resolved.backdrop_mode, BackdropMode::TransparentGlow);
        assert!((resolved.font_scale - 1.1).abs() < f64::EPSILON);
        assert!((resolved.glass_opacity - 0.78).abs() < f64::EPSILON);
    }
}
