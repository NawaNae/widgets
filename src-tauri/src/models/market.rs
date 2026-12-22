use serde::{Deserialize, Serialize};

use crate::models::AppearanceOverrides;

/// Market region classification for color conventions, trading-hours badges, and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum MarketRegion {
    #[default]
    Tw,
    Us,
    Index,
}

/// Up/down color convention preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MarketColorScheme {
    /// Taiwan convention: red up, green down across all markets.
    #[default]
    Taiwan,
    /// US/International convention: green up, red down across all markets.
    Us,
    /// Taiwan tickers use red up/green down; US tickers use green up/red down.
    Auto,
}

/// Chart display mode / timeframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ChartTimeframe {
    /// Single-day intraday curve (1m/5m points + previous-close baseline + VWAP).
    #[default]
    Intraday,
    /// 60-minute candlesticks.
    M60,
    /// Daily candlesticks (2y history -> enough bars for MA240).
    D1,
    /// Weekly candlesticks.
    W1,
    /// Monthly candlesticks.
    Mo1,
}

/// Watchlist entry persisted inside `MarketWidgetConfig`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WatchlistItem {
    pub symbol: String,
    pub name: String,
    pub region: MarketRegion,
    pub is_index: bool,
}

impl Default for WatchlistItem {
    fn default() -> Self {
        Self {
            symbol: "2330.TW".to_string(),
            name: "台積電".to_string(),
            region: MarketRegion::Tw,
            is_index: false,
        }
    }
}

/// Pinned detached single-ticker floating window remembered across restarts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PinnedTickerWindow {
    pub symbol: String,
    pub name: String,
    pub region: MarketRegion,
    pub is_index: bool,
    /// `true` for Compact Mini Card, `false` for Full Technical Analysis Chart window.
    pub compact: bool,
}

impl Default for PinnedTickerWindow {
    fn default() -> Self {
        Self {
            symbol: "2330.TW".to_string(),
            name: "台積電".to_string(),
            region: MarketRegion::Tw,
            is_index: false,
            compact: true,
        }
    }
}

pub fn default_market_indices() -> Vec<WatchlistItem> {
    vec![
        WatchlistItem {
            symbol: "^TWII".to_string(),
            name: "加權指數".to_string(),
            region: MarketRegion::Tw,
            is_index: true,
        },
        WatchlistItem {
            symbol: "^GSPC".to_string(),
            name: "S&P 500".to_string(),
            region: MarketRegion::Us,
            is_index: true,
        },
        WatchlistItem {
            symbol: "^SOX".to_string(),
            name: "費城半導體".to_string(),
            region: MarketRegion::Us,
            is_index: true,
        },
        WatchlistItem {
            symbol: "^IXIC".to_string(),
            name: "NASDAQ".to_string(),
            region: MarketRegion::Us,
            is_index: true,
        },
    ]
}

pub fn default_market_watchlist() -> Vec<WatchlistItem> {
    vec![
        WatchlistItem {
            symbol: "2330.TW".to_string(),
            name: "台積電".to_string(),
            region: MarketRegion::Tw,
            is_index: false,
        },
        WatchlistItem {
            symbol: "2454.TW".to_string(),
            name: "聯發科".to_string(),
            region: MarketRegion::Tw,
            is_index: false,
        },
        WatchlistItem {
            symbol: "0050.TW".to_string(),
            name: "元大台灣50".to_string(),
            region: MarketRegion::Tw,
            is_index: false,
        },
        WatchlistItem {
            symbol: "NVDA".to_string(),
            name: "NVIDIA".to_string(),
            region: MarketRegion::Us,
            is_index: false,
        },
        WatchlistItem {
            symbol: "AAPL".to_string(),
            name: "Apple".to_string(),
            region: MarketRegion::Us,
            is_index: false,
        },
    ]
}

pub fn default_ma_periods() -> Vec<u16> {
    vec![5, 20, 60, 240]
}

/// Persisted configuration for the Taiwan & US Market Watch desktop widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarketWidgetConfig {
    pub indices: Vec<WatchlistItem>,
    pub watchlist: Vec<WatchlistItem>,
    pub color_scheme: MarketColorScheme,
    pub default_timeframe: ChartTimeframe,
    /// Enabled moving average periods (subset of 5, 10, 20, 60, 120, 240).
    pub visible_mas: Vec<u16>,
    pub show_volume: bool,
    pub show_kd: bool,
    pub show_macd: bool,
    pub show_vwap: bool,
    /// Show change pill as percentage (`true`) or absolute points (`false`).
    pub show_percent_change: bool,
    /// Keep K-line / intraday chart canvas interactive (wheel zoom, pan, crosshair) during hover-fade click-through.
    pub interactive_chart_in_hover_fade: bool,
    /// Whether detached single-ticker windows participate in hover-fade transparency & click-through.
    /// Defaults to `false` so popped-out ticker windows remain freely zoomable and draggable.
    pub ticker_window_hover_fade: bool,
    /// Animate price changes (smooth number roll + directional tick flash) when the market is open.
    pub price_change_animation: bool,
    /// Polling interval in seconds during active market hours (clamped 15..=300).
    pub refresh_seconds: u32,
    /// Detached single-ticker windows explicitly pinned by user to auto-reopen on launch.
    pub pinned_tickers: Vec<PinnedTickerWindow>,
    pub overrides: AppearanceOverrides,
}

impl Default for MarketWidgetConfig {
    fn default() -> Self {
        Self {
            indices: default_market_indices(),
            watchlist: default_market_watchlist(),
            color_scheme: MarketColorScheme::Taiwan,
            default_timeframe: ChartTimeframe::Intraday,
            visible_mas: default_ma_periods(),
            show_volume: true,
            show_kd: true,
            show_macd: false,
            show_vwap: true,
            show_percent_change: true,
            interactive_chart_in_hover_fade: true,
            ticker_window_hover_fade: false,
            price_change_animation: true,
            refresh_seconds: 30,
            pinned_tickers: vec![],
            overrides: AppearanceOverrides::default(),
        }
    }
}

/// Real-time / latest quote snapshot + lightweight intraday sparkline for the overview list.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteSnapshot {
    pub symbol: String,
    pub name: String,
    pub region: MarketRegion,
    pub is_index: bool,
    pub currency: String,
    pub price: f64,
    pub previous_close: f64,
    pub change: f64,
    pub change_percent: f64,
    pub open: Option<f64>,
    pub day_high: Option<f64>,
    pub day_low: Option<f64>,
    pub volume: u64,
    /// `"REGULAR"` | `"PRE"` | `"POST"` | `"CLOSED"`
    pub market_state: String,
    /// Downsampled intraday closing prices (<= 48 points) for inline SVG sparklines.
    pub sparkline: Vec<f64>,
    pub updated_at: String,
    pub error: Option<String>,
}

/// Full overview bundle returned to the Market Widget panel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketOverviewBundle {
    pub indices: Vec<QuoteSnapshot>,
    pub watchlist: Vec<QuoteSnapshot>,
    pub tw_market_open: bool,
    pub us_market_open: bool,
    pub updated_at: String,
}

/// Single OHLCV bar for K-line or intraday chart rendering.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OhlcvBar {
    /// Unix epoch seconds.
    pub timestamp: i64,
    /// Human-readable label (e.g. `"09:15"` for intraday, `"2026/12/18"` for daily).
    pub label: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: u64,
}

/// Computed moving average series aligned 1:1 with `bars`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaSeries {
    pub period: u16,
    pub values: Vec<Option<f64>>,
}

/// Computed technical indicators aligned 1:1 with `bars`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IndicatorBundle {
    pub mas: Vec<MaSeries>,
    pub vol_ma5: Vec<Option<f64>>,
    pub vwap: Vec<Option<f64>>,
    pub kd_k: Vec<Option<f64>>,
    pub kd_d: Vec<Option<f64>>,
    pub macd_dif: Vec<Option<f64>>,
    pub macd_dea: Vec<Option<f64>>,
    pub macd_osc: Vec<Option<f64>>,
}

/// Full chart payload returned for Level 2 inline expansion or Level 3 detached ticker window.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TickerChartBundle {
    pub quote: QuoteSnapshot,
    pub timeframe: ChartTimeframe,
    pub bars: Vec<OhlcvBar>,
    pub indicators: IndicatorBundle,
    pub source_note: String,
}

/// Ticker search result returned by built-in Taiwan/US directory + Yahoo Search fallback.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TickerSearchItem {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    pub region: MarketRegion,
    pub is_index: bool,
}

/// Deterministic, safe Tauri window label for a detached single-ticker window (e.g. `widget-ticker-2330_TW`).
pub fn ticker_window_label(symbol: &str) -> String {
    let safe: String = symbol
        .trim()
        .to_ascii_uppercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("widget-ticker-{}", safe)
}
