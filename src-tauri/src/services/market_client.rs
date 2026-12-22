//! Taiwan & US market data client backed by Yahoo Finance Chart v8 + Search API
//! with built-in Chinese ticker directory, multi-host failover, and shared TTL memory cache.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, Timelike, Utc, Weekday};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::models::{
    ChartTimeframe, MarketOverviewBundle, MarketRegion, OhlcvBar, QuoteSnapshot, TickerChartBundle,
    TickerSearchItem, WatchlistItem,
};
use crate::services::indicators::compute_indicator_bundle;

const QUOTE_CACHE_TTL: Duration = Duration::from_secs(20);
const CHART_CACHE_TTL: Duration = Duration::from_secs(180);

struct CachedQuote {
    data: QuoteSnapshot,
    fetched_at: Instant,
}

struct CachedChart {
    data: TickerChartBundle,
    fetched_at: Instant,
}

/// Shared async market client stored in `AppState` so the Overview Panel and all detached
/// single-ticker floating windows share one deduplicated cache.
#[derive(Clone)]
pub struct MarketClient {
    http: Client,
    quote_cache: Arc<RwLock<HashMap<String, CachedQuote>>>,
    chart_cache: Arc<RwLock<HashMap<(String, String), CachedChart>>>,
}

#[derive(Debug, Clone, Copy)]
struct BuiltinTickerDef {
    symbol: &'static str,
    name: &'static str,
    aliases: &'static str,
    exchange: &'static str,
    region: MarketRegion,
    is_index: bool,
}

const BUILTIN_DIRECTORY: &[BuiltinTickerDef] = &[
    // Taiwan & Global Indices
    BuiltinTickerDef { symbol: "^TWII", name: "加權指數", aliases: "taiex twse 台股 大盤", exchange: "TWSE", region: MarketRegion::Tw, is_index: true },
    BuiltinTickerDef { symbol: "^TWOII", name: "櫃買指數", aliases: "tpex otc 櫃買", exchange: "TPEX", region: MarketRegion::Tw, is_index: true },
    BuiltinTickerDef { symbol: "^GSPC", name: "S&P 500", aliases: "sp500 標普 美國大盤", exchange: "US", region: MarketRegion::Us, is_index: true },
    BuiltinTickerDef { symbol: "^SOX", name: "費城半導體", aliases: "sox phlx 費半 半導體", exchange: "US", region: MarketRegion::Us, is_index: true },
    BuiltinTickerDef { symbol: "^IXIC", name: "NASDAQ", aliases: "nasdaq 那斯達克 納斯達克", exchange: "US", region: MarketRegion::Us, is_index: true },
    BuiltinTickerDef { symbol: "^DJI", name: "道瓊工業", aliases: "dow dji 道瓊", exchange: "US", region: MarketRegion::Us, is_index: true },
    BuiltinTickerDef { symbol: "^VIX", name: "VIX 恐慌指數", aliases: "vix 恐慌", exchange: "US", region: MarketRegion::Us, is_index: true },
    BuiltinTickerDef { symbol: "^N225", name: "日經 225", aliases: "nikkei 日股", exchange: "JP", region: MarketRegion::Index, is_index: true },
    // Taiwan Popular Stocks & ETFs
    BuiltinTickerDef { symbol: "2330.TW", name: "台積電", aliases: "tsmc 2330", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2317.TW", name: "鴻海", aliases: "foxconn honhai 2317", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2454.TW", name: "聯發科", aliases: "mediatek mtk 2454", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2308.TW", name: "台達電", aliases: "delta 2308", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2382.TW", name: "廣達", aliases: "quanta 2382", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2881.TW", name: "富邦金", aliases: "fubon 2881", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2882.TW", name: "國泰金", aliases: "cathay 2882", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2891.TW", name: "中信金", aliases: "ctbc 2891", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2303.TW", name: "聯電", aliases: "umc 2303", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "3711.TW", name: "日月光投控", aliases: "ase 3711", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2603.TW", name: "長榮", aliases: "evergreen 2603", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2609.TW", name: "陽明", aliases: "yangming 2609", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2615.TW", name: "萬海", aliases: "wanhai 2615", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "3008.TW", name: "大立光", aliases: "largan 3008", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "3231.TW", name: "緯創", aliases: "wistron 3231", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "6669.TW", name: "緯穎", aliases: "wiwynn 6669", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2357.TW", name: "華碩", aliases: "asus 2357", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2345.TW", name: "智邦", aliases: "accton 2345", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2376.TW", name: "技嘉", aliases: "gigabyte 2376", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "3017.TW", name: "奇鋐", aliases: "avc 3017", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "2412.TW", name: "中華電", aliases: "cht 2412", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "0050.TW", name: "元大台灣50", aliases: "台灣50 0050 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "0056.TW", name: "元大高股息", aliases: "高股息 0056 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "006208.TW", name: "富邦台50", aliases: "台50 006208 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "00878.TW", name: "國泰永續高股息", aliases: "永續高股息 00878 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "00919.TW", name: "群益台灣精選高息", aliases: "00919 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "00929.TW", name: "復華台灣科技優息", aliases: "00929 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "00713.TW", name: "元大台灣高息低波", aliases: "00713 etf", exchange: "TWSE", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "00679B.TWO", name: "元大美債20年", aliases: "美債 00679b etf", exchange: "TPEX", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "3293.TWO", name: "鈊象", aliases: "igs 3293", exchange: "TPEX", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "8069.TWO", name: "元太", aliases: "eink 8069", exchange: "TPEX", region: MarketRegion::Tw, is_index: false },
    BuiltinTickerDef { symbol: "5274.TWO", name: "信驊", aliases: "aspeed 5274 股王", exchange: "TPEX", region: MarketRegion::Tw, is_index: false },
    // US Popular Stocks & ETFs
    BuiltinTickerDef { symbol: "NVDA", name: "NVIDIA", aliases: "輝達 黃仁勳 gpu ai", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "AAPL", name: "Apple", aliases: "蘋果 iphone", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "MSFT", name: "Microsoft", aliases: "微軟", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "TSM", name: "台積電 ADR", aliases: "tsmc adr 台積電美股", exchange: "NYSE", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "GOOGL", name: "Alphabet", aliases: "google 谷歌", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "AMZN", name: "Amazon", aliases: "亞馬遜", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "META", name: "Meta", aliases: "facebook fb 臉書", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "TSLA", name: "Tesla", aliases: "特斯拉", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "AVGO", name: "Broadcom", aliases: "博通", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "AMD", name: "AMD", aliases: "超微", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "MU", name: "Micron", aliases: "美光", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "ARM", name: "Arm", aliases: "安謀", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "PLTR", name: "Palantir", aliases: "帕蘭泰爾", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "SPY", name: "SPDR S&P 500 ETF", aliases: "標普 etf", exchange: "NYSE", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "QQQ", name: "Invesco QQQ", aliases: "那指 那斯達克 etf", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "SOXX", name: "iShares 費半 ETF", aliases: "半導體 etf", exchange: "NASDAQ", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "VOO", name: "Vanguard S&P 500", aliases: "標普 etf", exchange: "NYSE", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "VT", name: "Vanguard 全球股市", aliases: "全球 etf", exchange: "NYSE", region: MarketRegion::Us, is_index: false },
    BuiltinTickerDef { symbol: "BTC-USD", name: "Bitcoin", aliases: "比特幣 btc crypto", exchange: "CRYPTO", region: MarketRegion::Us, is_index: false },
];

pub fn lookup_builtin_name(symbol: &str) -> Option<&'static str> {
    let upper = symbol.trim().to_ascii_uppercase();
    BUILTIN_DIRECTORY
        .iter()
        .find(|d| d.symbol.eq_ignore_ascii_case(&upper))
        .map(|d| d.name)
}

pub fn infer_region_from_symbol(symbol: &str) -> (MarketRegion, bool) {
    let upper = symbol.trim().to_ascii_uppercase();
    if let Some(found) = BUILTIN_DIRECTORY
        .iter()
        .find(|d| d.symbol.eq_ignore_ascii_case(&upper))
    {
        return (found.region, found.is_index);
    }
    let is_index = upper.starts_with('^');
    if upper.ends_with(".TW") || upper.ends_with(".TWO") || upper == "^TWII" || upper == "^TWOII" {
        (MarketRegion::Tw, is_index)
    } else if is_index {
        (MarketRegion::Us, true)
    } else {
        (MarketRegion::Us, false)
    }
}

/// Approximate Taiwan stock exchange regular hours: Mon-Fri 09:00..=13:30 UTC+8.
pub fn is_tw_market_open_now() -> bool {
    let Some(tw_offset) = FixedOffset::east_opt(8 * 3600) else {
        return false;
    };
    let now = Utc::now().with_timezone(&tw_offset);
    if matches!(now.weekday(), Weekday::Sat | Weekday::Sun) {
        return false;
    }
    let mins = now.hour() * 60 + now.minute();
    (9 * 60..=13 * 60 + 30).contains(&mins)
}

/// Exact US Daylight Saving Time check (2nd Sunday in March 07:00 UTC .. 1st Sunday in November 06:00 UTC).
fn is_us_eastern_dst(utc: DateTime<Utc>) -> bool {
    let year = utc.year();
    let Some(mar1) = NaiveDate::from_ymd_opt(year, 3, 1) else {
        return false;
    };
    let Some(nov1) = NaiveDate::from_ymd_opt(year, 11, 1) else {
        return false;
    };
    let mar_days_to_sun = (7 - mar1.weekday().num_days_from_sunday()) % 7;
    let nov_days_to_sun = (7 - nov1.weekday().num_days_from_sunday()) % 7;
    let Some(dst_start) = NaiveDate::from_ymd_opt(year, 3, 8 + mar_days_to_sun)
        .and_then(|d| d.and_hms_opt(7, 0, 0))
    else {
        return false;
    };
    let Some(dst_end) = NaiveDate::from_ymd_opt(year, 11, 1 + nov_days_to_sun)
        .and_then(|d| d.and_hms_opt(6, 0, 0))
    else {
        return false;
    };
    let naive = utc.naive_utc();
    naive >= dst_start && naive < dst_end
}

/// Exact US regular trading hours (Mon-Fri 09:30..16:00 US Eastern Time, DST-aware).
pub fn is_us_market_open_at(utc: DateTime<Utc>) -> bool {
    let offset_hours = if is_us_eastern_dst(utc) { 4 } else { 5 };
    let Some(et_offset) = FixedOffset::west_opt(offset_hours * 3600) else {
        return false;
    };
    let now = utc.with_timezone(&et_offset);
    if matches!(now.weekday(), Weekday::Sat | Weekday::Sun) {
        return false;
    }
    let mins = now.hour() * 60 + now.minute();
    (9 * 60 + 30..16 * 60).contains(&mins)
}

pub fn is_us_market_open_now() -> bool {
    is_us_market_open_at(Utc::now())
}

#[derive(Debug, Deserialize)]
struct YahooChartResponse {
    chart: YahooChartBody,
}

#[derive(Debug, Deserialize)]
struct YahooChartBody {
    result: Option<Vec<YahooChartResult>>,
    error: Option<YahooErrorObj>,
}

#[derive(Debug, Deserialize)]
struct YahooErrorObj {
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YahooChartResult {
    meta: YahooChartMeta,
    #[serde(default)]
    timestamp: Vec<i64>,
    indicators: YahooIndicators,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YahooChartMeta {
    symbol: Option<String>,
    currency: Option<String>,
    short_name: Option<String>,
    long_name: Option<String>,
    regular_market_price: Option<f64>,
    regular_market_previous_close: Option<f64>,
    regular_market_open: Option<f64>,
    chart_previous_close: Option<f64>,
    previous_close: Option<f64>,
    regular_market_day_high: Option<f64>,
    regular_market_day_low: Option<f64>,
    regular_market_volume: Option<u64>,
    gmtoffset: Option<i32>,
    current_trading_period: Option<YahooTradingPeriods>,
}

#[derive(Debug, Deserialize)]
struct YahooTradingPeriods {
    regular: Option<YahooTradingWindow>,
}

#[derive(Debug, Deserialize)]
struct YahooTradingWindow {
    start: Option<i64>,
    end: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct YahooIndicators {
    #[serde(default)]
    quote: Vec<YahooQuoteColumns>,
}

#[derive(Debug, Deserialize)]
struct YahooQuoteColumns {
    #[serde(default)]
    open: Vec<Option<f64>>,
    #[serde(default)]
    high: Vec<Option<f64>>,
    #[serde(default)]
    low: Vec<Option<f64>>,
    #[serde(default)]
    close: Vec<Option<f64>>,
    #[serde(default)]
    volume: Vec<Option<u64>>,
}

#[derive(Debug, Deserialize)]
struct YahooSearchResponse {
    #[serde(default)]
    quotes: Vec<YahooSearchQuote>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YahooSearchQuote {
    symbol: Option<String>,
    shortname: Option<String>,
    longname: Option<String>,
    exchange: Option<String>,
    quote_type: Option<String>,
}

fn timeframe_params(tf: ChartTimeframe) -> (&'static str, &'static str, &'static str) {
    match tf {
        ChartTimeframe::Intraday => ("1d", "1m", "intraday"),
        ChartTimeframe::M60 => ("1mo", "60m", "60m"),
        ChartTimeframe::D1 => ("2y", "1d", "1d"),
        ChartTimeframe::W1 => ("5y", "1wk", "1wk"),
        ChartTimeframe::Mo1 => ("max", "1mo", "1mo"),
    }
}

fn downsample_sparkline(values: &[f64], max_points: usize) -> Vec<f64> {
    if values.len() <= max_points || max_points < 2 {
        return values.to_vec();
    }
    let last_idx = values.len() - 1;
    let mut out = Vec::with_capacity(max_points);
    for i in 0..max_points {
        let pos = (i * last_idx) / (max_points - 1);
        out.push(values[pos]);
    }
    out
}

fn format_bar_label(ts: i64, gmt_offset_secs: i32, tf: ChartTimeframe) -> String {
    let Some(offset) =
        FixedOffset::east_opt(gmt_offset_secs).or_else(|| FixedOffset::east_opt(8 * 3600))
    else {
        return String::new();
    };
    let Some(dt_utc) = DateTime::from_timestamp(ts, 0) else {
        return String::new();
    };
    let dt = dt_utc.with_timezone(&offset);
    match tf {
        ChartTimeframe::Intraday => dt.format("%H:%M").to_string(),
        ChartTimeframe::M60 => dt.format("%m/%d %H:%M").to_string(),
        ChartTimeframe::Mo1 => dt.format("%Y/%m").to_string(),
        ChartTimeframe::D1 | ChartTimeframe::W1 => dt.format("%Y/%m/%d").to_string(),
    }
}

fn encode_symbol_for_url(symbol: &str) -> String {
    let mut out = String::with_capacity(symbol.len() + 4);
    for ch in symbol.trim().chars() {
        match ch {
            '^' => out.push_str("%5E"),
            ' ' => {}
            c if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '=') => out.push(c),
            _ => {}
        }
    }
    out
}

fn is_valid_price(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

fn parse_yahoo_chart_payload(
    raw: &str,
    fallback_item: &WatchlistItem,
    tf: ChartTimeframe,
) -> Result<(QuoteSnapshot, Vec<OhlcvBar>), String> {
    let parsed: YahooChartResponse =
        serde_json::from_str(raw).map_err(|e| format!("解析報價資料失敗: {}", e))?;

    if let Some(err) = parsed.chart.error {
        return Err(err
            .description
            .unwrap_or_else(|| "查無此股票或指數資料".to_string()));
    }

    let result = parsed
        .chart
        .result
        .and_then(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) })
        .ok_or_else(|| "查無此標的報價資料".to_string())?;

    let meta = result.meta;
    let gmt_offset = meta.gmtoffset.unwrap_or(8 * 3600);
    let mut bars: Vec<OhlcvBar> = Vec::with_capacity(result.timestamp.len());

    if let Some(cols) = result.indicators.quote.first() {
        for (idx, &ts) in result.timestamp.iter().enumerate() {
            let Some(Some(close)) = cols.close.get(idx) else {
                continue;
            };
            if !is_valid_price(*close) {
                continue;
            }
            let open = cols
                .open
                .get(idx)
                .and_then(|v| *v)
                .filter(|v| is_valid_price(*v))
                .unwrap_or(*close);
            let high = cols
                .high
                .get(idx)
                .and_then(|v| *v)
                .filter(|v| is_valid_price(*v))
                .unwrap_or(open.max(*close));
            let low = cols
                .low
                .get(idx)
                .and_then(|v| *v)
                .filter(|v| is_valid_price(*v))
                .unwrap_or(open.min(*close));
            let volume = cols.volume.get(idx).and_then(|v| *v).unwrap_or(0);

            bars.push(OhlcvBar {
                timestamp: ts,
                label: format_bar_label(ts, gmt_offset, tf),
                open,
                high: high.max(open).max(*close),
                low: low.min(open).min(*close),
                close: *close,
                volume,
            });
        }
    }

    let last_bar_close = bars.last().map(|b| b.close);
    let price = meta
        .regular_market_price
        .filter(|v| is_valid_price(*v))
        .or(last_bar_close)
        .ok_or_else(|| "缺少有效成交價".to_string())?;

    // IMPORTANT: On multi-year ranges (`2y`/`5y`/`max`), Yahoo sets `chartPreviousClose`
    // to the price at the START of the entire historical window (e.g. 2 to 25 years ago!),
    // NOT yesterday's close. Only use `chartPreviousClose` for single-day intraday responses.
    let previous_close = meta
        .regular_market_previous_close
        .or(meta.previous_close)
        .or_else(|| {
            if tf == ChartTimeframe::Intraday {
                meta.chart_previous_close
            } else {
                None
            }
        })
        .filter(|v| is_valid_price(*v))
        .or_else(|| {
            if tf == ChartTimeframe::D1 && bars.len() >= 2 {
                Some(bars[bars.len() - 2].close)
            } else {
                None
            }
        })
        .unwrap_or(price);

    let change = price - previous_close;
    let change_percent = if previous_close.abs() > 1e-9 {
        (change / previous_close) * 100.0
    } else {
        0.0
    };

    let symbol = meta
        .symbol
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback_item.symbol.clone());

    let display_name = if !fallback_item.name.trim().is_empty()
        && fallback_item.name != fallback_item.symbol
    {
        fallback_item.name.clone()
    } else if let Some(zh) = lookup_builtin_name(&symbol) {
        zh.to_string()
    } else {
        meta.short_name
            .or(meta.long_name)
            .unwrap_or_else(|| symbol.clone())
    };

    let spark_source: Vec<f64> = bars.iter().map(|b| b.close).collect();
    let sparkline = downsample_sparkline(&spark_source, 44);
    let first_open = meta.regular_market_open.filter(|v| is_valid_price(*v)).or_else(|| {
        if tf == ChartTimeframe::Intraday {
            bars.first().map(|b| b.open)
        } else {
            bars.last().map(|b| b.open)
        }
    });

    let now_ts = Utc::now().timestamp();
    let is_open_now = meta
        .current_trading_period
        .as_ref()
        .and_then(|tp| tp.regular.as_ref())
        .and_then(|r| Some((r.start?, r.end?)))
        .map(|(start, end)| now_ts >= start && now_ts < end)
        .unwrap_or_else(|| match fallback_item.region {
            MarketRegion::Tw => is_tw_market_open_now(),
            MarketRegion::Us => is_us_market_open_now(),
            MarketRegion::Index => false,
        });

    let quote = QuoteSnapshot {
        symbol,
        name: display_name,
        region: fallback_item.region,
        is_index: fallback_item.is_index,
        currency: meta.currency.unwrap_or_else(|| {
            if fallback_item.region == MarketRegion::Tw {
                "TWD".to_string()
            } else {
                "USD".to_string()
            }
        }),
        price,
        previous_close,
        change,
        change_percent,
        open: first_open,
        day_high: meta.regular_market_day_high.or_else(|| {
            bars.iter()
                .map(|b| b.high)
                .reduce(f64::max)
        }),
        day_low: meta.regular_market_day_low.or_else(|| {
            bars.iter()
                .map(|b| b.low)
                .reduce(f64::min)
        }),
        volume: meta
            .regular_market_volume
            .unwrap_or_else(|| bars.iter().map(|b| b.volume).sum()),
        market_state: if is_open_now {
            "REGULAR".to_string()
        } else {
            "CLOSED".to_string()
        },
        sparkline,
        updated_at: Local::now().format("%H:%M:%S").to_string(),
        error: None,
    };

    Ok((quote, bars))
}

impl MarketClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            quote_cache: Arc::new(RwLock::new(HashMap::new())),
            chart_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    async fn fetch_yahoo_chart_raw(
        &self,
        symbol: &str,
        range: &str,
        interval: &str,
    ) -> Result<String, String> {
        let encoded = encode_symbol_for_url(symbol);
        if encoded.is_empty() {
            return Err("標的代號不合法".to_string());
        }

        let hosts = [
            "https://query1.finance.yahoo.com",
            "https://query2.finance.yahoo.com",
        ];
        let mut last_err = String::from("無法連線至報價伺服器");

        for host in hosts {
            let url = format!(
                "{}/v8/finance/chart/{}?range={}&interval={}&includePrePost=false",
                host, encoded, range, interval
            );
            let res = self
                .http
                .get(&url)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                )
                .header("Accept", "application/json")
                .send()
                .await;

            match res {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(text) = resp.text().await {
                        return Ok(text);
                    }
                }
                Ok(resp) => {
                    last_err = format!("報價伺服器回傳 HTTP {}", resp.status());
                }
                Err(e) => {
                    last_err = format!("報價連線失敗: {}", e);
                }
            }
        }
        Err(last_err)
    }

    /// Fetch single quote snapshot (with intraday 5m sparkline) using shared 20s cache.
    pub async fn get_quote(
        &self,
        item: &WatchlistItem,
        force_refresh: bool,
    ) -> QuoteSnapshot {
        let key = item.symbol.trim().to_ascii_uppercase();
        if !force_refresh {
            let cache = self.quote_cache.read().await;
            if let Some(hit) = cache.get(&key) {
                if hit.fetched_at.elapsed() < QUOTE_CACHE_TTL {
                    let mut q = hit.data.clone();
                    if !item.name.trim().is_empty() && item.name != item.symbol {
                        q.name = item.name.clone();
                    }
                    q.region = item.region;
                    q.is_index = item.is_index;
                    return q;
                }
            }
        }

        match self.fetch_yahoo_chart_raw(&item.symbol, "1d", "5m").await {
            Ok(raw) => match parse_yahoo_chart_payload(&raw, item, ChartTimeframe::Intraday) {
                Ok((quote, _)) => {
                    let mut cache = self.quote_cache.write().await;
                    cache.insert(
                        key,
                        CachedQuote {
                            data: quote.clone(),
                            fetched_at: Instant::now(),
                        },
                    );
                    quote
                }
                Err(err) => self.fallback_error_quote(item, &key, err).await,
            },
            Err(err) => self.fallback_error_quote(item, &key, err).await,
        }
    }

    async fn fallback_error_quote(
        &self,
        item: &WatchlistItem,
        key: &str,
        err: String,
    ) -> QuoteSnapshot {
        if let Some(hit) = self.quote_cache.read().await.get(key) {
            let mut stale = hit.data.clone();
            stale.error = Some(err);
            return stale;
        }
        QuoteSnapshot {
            symbol: item.symbol.clone(),
            name: item.name.clone(),
            region: item.region,
            is_index: item.is_index,
            currency: if item.region == MarketRegion::Tw {
                "TWD".to_string()
            } else {
                "USD".to_string()
            },
            price: 0.0,
            previous_close: 0.0,
            change: 0.0,
            change_percent: 0.0,
            open: None,
            day_high: None,
            day_low: None,
            volume: 0,
            market_state: "CLOSED".to_string(),
            sparkline: vec![],
            updated_at: Local::now().format("%H:%M:%S").to_string(),
            error: Some(err),
        }
    }

    /// Fetch overview bundle (all indices + watchlist) concurrently in parallel tasks.
    pub async fn get_overview(
        &self,
        indices: &[WatchlistItem],
        watchlist: &[WatchlistItem],
        force_refresh: bool,
    ) -> MarketOverviewBundle {
        let mut idx_handles = Vec::with_capacity(indices.len());
        for item in indices {
            let client = self.clone();
            let cloned = item.clone();
            idx_handles.push(tokio::spawn(async move {
                client.get_quote(&cloned, force_refresh).await
            }));
        }

        let mut wl_handles = Vec::with_capacity(watchlist.len());
        for item in watchlist {
            let client = self.clone();
            let cloned = item.clone();
            wl_handles.push(tokio::spawn(async move {
                client.get_quote(&cloned, force_refresh).await
            }));
        }

        let mut idx_out = Vec::with_capacity(idx_handles.len());
        for (i, h) in idx_handles.into_iter().enumerate() {
            if let Ok(q) = h.await {
                idx_out.push(q);
            } else if let Some(item) = indices.get(i) {
                idx_out.push(
                    self.fallback_error_quote(item, &item.symbol, "抓取逾時".to_string())
                        .await,
                );
            }
        }

        let mut wl_out = Vec::with_capacity(wl_handles.len());
        for (i, h) in wl_handles.into_iter().enumerate() {
            if let Ok(q) = h.await {
                wl_out.push(q);
            } else if let Some(item) = watchlist.get(i) {
                wl_out.push(
                    self.fallback_error_quote(item, &item.symbol, "抓取逾時".to_string())
                        .await,
                );
            }
        }

        let tw_quotes: Vec<&QuoteSnapshot> = idx_out
            .iter()
            .chain(wl_out.iter())
            .filter(|q| q.region == MarketRegion::Tw && q.error.is_none())
            .collect();
        let us_quotes: Vec<&QuoteSnapshot> = idx_out
            .iter()
            .chain(wl_out.iter())
            .filter(|q| q.region == MarketRegion::Us && q.error.is_none())
            .collect();
        let tw_market_open = if tw_quotes.is_empty() {
            is_tw_market_open_now()
        } else {
            tw_quotes.iter().any(|q| q.market_state == "REGULAR")
        };
        let us_market_open = if us_quotes.is_empty() {
            is_us_market_open_now()
        } else {
            us_quotes.iter().any(|q| q.market_state == "REGULAR")
        };

        MarketOverviewBundle {
            indices: idx_out,
            watchlist: wl_out,
            tw_market_open,
            us_market_open,
            updated_at: Local::now().format("%H:%M:%S").to_string(),
        }
    }

    /// Fetch full OHLCV bars + pre-computed technical indicators for Level 2 / Level 3 charts.
    pub async fn get_ticker_chart(
        &self,
        item: &WatchlistItem,
        timeframe: ChartTimeframe,
        force_refresh: bool,
    ) -> Result<TickerChartBundle, String> {
        let (range, interval, tf_tag) = timeframe_params(timeframe);
        let sym_key = item.symbol.trim().to_ascii_uppercase();
        let cache_key = (sym_key.clone(), tf_tag.to_string());
        let ttl = if timeframe == ChartTimeframe::Intraday {
            QUOTE_CACHE_TTL
        } else {
            CHART_CACHE_TTL
        };

        if !force_refresh {
            let cache = self.chart_cache.read().await;
            if let Some(hit) = cache.get(&cache_key) {
                if hit.fetched_at.elapsed() < ttl {
                    return Ok(hit.data.clone());
                }
            }
        }

        let raw = self.fetch_yahoo_chart_raw(&item.symbol, range, interval).await?;
        let (mut quote, bars) = parse_yahoo_chart_payload(&raw, item, timeframe)?;

        // Also refresh the quote cache when intraday is fetched; for multi-day K-line ranges
        // (60m / 1d / 1wk / 1mo), reconcile the header quote against today's real daily quote so
        // daily change & percentage never reflect a multi-year/weekly/monthly range delta.
        if timeframe == ChartTimeframe::Intraday {
            let mut qcache = self.quote_cache.write().await;
            qcache.insert(
                sym_key,
                CachedQuote {
                    data: quote.clone(),
                    fetched_at: Instant::now(),
                },
            );
        } else {
            let daily_quote = self.get_quote(item, false).await;
            if daily_quote.error.is_none() && is_valid_price(daily_quote.price) {
                quote.price = daily_quote.price;
                quote.previous_close = daily_quote.previous_close;
                quote.change = daily_quote.change;
                quote.change_percent = daily_quote.change_percent;
                quote.open = daily_quote.open.or(quote.open);
                quote.day_high = daily_quote.day_high.or(quote.day_high);
                quote.day_low = daily_quote.day_low.or(quote.day_low);
                if daily_quote.volume > 0 {
                    quote.volume = daily_quote.volume;
                }
            }
        }

        let is_intraday = timeframe == ChartTimeframe::Intraday;
        let indicators = compute_indicator_bundle(&bars, is_intraday);
        let bundle = TickerChartBundle {
            quote,
            timeframe,
            bars,
            indicators,
            source_note: format!("Yahoo Finance ({} / {})", range, interval),
        };

        let mut cache = self.chart_cache.write().await;
        cache.insert(
            cache_key,
            CachedChart {
                data: bundle.clone(),
                fetched_at: Instant::now(),
            },
        );

        Ok(bundle)
    }

    /// Search tickers across built-in Taiwan/US Chinese directory + smart TW code synthesis + Yahoo Search.
    pub async fn search_tickers(&self, query: &str) -> Vec<TickerSearchItem> {
        let q = query.trim();
        let q_lower = q.to_ascii_lowercase();
        let mut results: Vec<TickerSearchItem> = Vec::new();
        let mut seen = std::collections::HashSet::<String>::new();

        fn push_unique(
            results: &mut Vec<TickerSearchItem>,
            seen: &mut std::collections::HashSet<String>,
            item: TickerSearchItem,
        ) {
            let k = item.symbol.to_ascii_uppercase();
            if seen.insert(k) {
                results.push(item);
            }
        }

        // 1. Built-in curated directory (empty query returns popular picks)
        for def in BUILTIN_DIRECTORY {
            let matched = q.is_empty()
                || def.symbol.to_ascii_lowercase().contains(&q_lower)
                || def
                    .symbol
                    .trim_end_matches(".TW")
                    .trim_end_matches(".TWO")
                    .to_ascii_lowercase()
                    .contains(&q_lower)
                || def.name.to_lowercase().contains(&q_lower)
                || def.aliases.to_lowercase().contains(&q_lower);
            if matched {
                push_unique(
                    &mut results,
                    &mut seen,
                    TickerSearchItem {
                        symbol: def.symbol.to_string(),
                        name: def.name.to_string(),
                        exchange: def.exchange.to_string(),
                        region: def.region,
                        is_index: def.is_index,
                    },
                );
            }
            if q.is_empty() && results.len() >= 14 {
                break;
            }
        }

        if q.is_empty() {
            return results;
        }

        // 2. Smart Taiwan numeric stock/ETF code shortcut (e.g., "2301" -> 2301.TW & 2301.TWO)
        let is_tw_code = (4..=6).contains(&q.len())
            && q.chars().all(|c| c.is_ascii_alphanumeric())
            && q.chars().take(4).all(|c| c.is_ascii_digit());
        if is_tw_code {
            let upper = q.to_ascii_uppercase();
            push_unique(
                &mut results,
                &mut seen,
                TickerSearchItem {
                    symbol: format!("{}.TW", upper),
                    name: format!("台股上市 {}", upper),
                    exchange: "TWSE".to_string(),
                    region: MarketRegion::Tw,
                    is_index: false,
                },
            );
            push_unique(
                &mut results,
                &mut seen,
                TickerSearchItem {
                    symbol: format!("{}.TWO", upper),
                    name: format!("台股上櫃 {}", upper),
                    exchange: "TPEX".to_string(),
                    region: MarketRegion::Tw,
                    is_index: false,
                },
            );
        }

        // 3. Remote Yahoo Finance search enrichment for any worldwide symbol
        if results.len() < 10 {
            let encoded: String = q
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '^' | '-' | ' '))
                .collect();
            if !encoded.trim().is_empty() {
                let url = format!(
                    "https://query1.finance.yahoo.com/v1/finance/search?q={}&quotesCount=8&newsCount=0",
                    encoded.trim().replace(' ', "%20")
                );
                if let Ok(resp) = self
                    .http
                    .get(&url)
                    .header(
                        "User-Agent",
                        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                    )
                    .send()
                    .await
                {
                    if let Ok(body) = resp.json::<YahooSearchResponse>().await {
                        for item in body.quotes {
                            let Some(sym) = item.symbol.filter(|s| !s.trim().is_empty()) else {
                                continue;
                            };
                            let (region, inferred_idx) = infer_region_from_symbol(&sym);
                            let is_index = inferred_idx
                                || item
                                    .quote_type
                                    .as_deref()
                                    .map(|t| t.eq_ignore_ascii_case("INDEX"))
                                    .unwrap_or(false);
                            let name = lookup_builtin_name(&sym)
                                .map(str::to_string)
                                .or(item.shortname)
                                .or(item.longname)
                                .unwrap_or_else(|| sym.clone());
                            push_unique(
                                &mut results,
                                &mut seen,
                                TickerSearchItem {
                                    symbol: sym,
                                    name,
                                    exchange: item.exchange.unwrap_or_else(|| "MARKET".to_string()),
                                    region,
                                    is_index,
                                },
                            );
                        }
                    }
                }
            }
        }

        results.truncate(16);
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_v8_chart_json_into_quote_and_bars() {
        let sample = r#"{
            "chart": {
                "result": [{
                    "meta": {
                        "symbol": "2330.TW",
                        "currency": "TWD",
                        "regularMarketPrice": 1085.0,
                        "chartPreviousClose": 1060.0,
                        "regularMarketDayHigh": 1090.0,
                        "regularMarketDayLow": 1065.0,
                        "regularMarketVolume": 41280000,
                        "gmtoffset": 28800
                    },
                    "timestamp": [1734483600, 1734483900],
                    "indicators": {
                        "quote": [{
                            "open": [1070.0, 1080.0],
                            "high": [1082.0, 1090.0],
                            "low": [1065.0, 1078.0],
                            "close": [1080.0, 1085.0],
                            "volume": [1200000, 950000]
                        }]
                    }
                }],
                "error": null
            }
        }"#;

        let item = WatchlistItem::default();
        let (quote, bars) =
            parse_yahoo_chart_payload(sample, &item, ChartTimeframe::Intraday).expect("valid");
        assert_eq!(quote.symbol, "2330.TW");
        assert_eq!(quote.name, "台積電");
        assert!((quote.price - 1085.0).abs() < 1e-6);
        assert!((quote.change - 25.0).abs() < 1e-6);
        assert_eq!(bars.len(), 2);
        assert_eq!(quote.sparkline.len(), 2);
    }

    #[test]
    fn encodes_index_caret_safely() {
        assert_eq!(encode_symbol_for_url("^TWII"), "%5ETWII");
        assert_eq!(encode_symbol_for_url("2330.TW"), "2330.TW");
    }

    #[test]
    fn monthly_and_daily_charts_ignore_multiyear_chart_previous_close() {
        let sample = r#"{
            "chart": {
                "result": [{
                    "meta": {
                        "symbol": "2330.TW",
                        "currency": "TWD",
                        "regularMarketPrice": 1085.0,
                        "chartPreviousClose": 30.0,
                        "gmtoffset": 28800
                    },
                    "timestamp": [1734397200, 1734483600],
                    "indicators": {
                        "quote": [{
                            "open": [1055.0, 1070.0],
                            "high": [1065.0, 1090.0],
                            "low": [1050.0, 1065.0],
                            "close": [1060.0, 1085.0],
                            "volume": [1000000, 1200000]
                        }]
                    }
                }],
                "error": null
            }
        }"#;

        let item = WatchlistItem::default();
        let (daily_q, _) =
            parse_yahoo_chart_payload(sample, &item, ChartTimeframe::D1).expect("d1");
        // Must use yesterday's bar close (1060), NOT 25-year-old chartPreviousClose (30)!
        assert!((daily_q.previous_close - 1060.0).abs() < 1e-6);
        assert!((daily_q.change - 25.0).abs() < 1e-6);

        let (monthly_q, _) =
            parse_yahoo_chart_payload(sample, &item, ChartTimeframe::Mo1).expect("mo1");
        // Must NOT compute +3516% from chartPreviousClose=30
        assert!(monthly_q.change_percent.abs() < 1e-6);
    }

    #[test]
    fn us_market_hours_respect_winter_est_and_summer_edt() {
        // Winter (Dec 22, 2026 - EST UTC-5): 22:29 TW = 14:29 UTC = 09:29 EST -> CLOSED
        let winter_before = NaiveDate::from_ymd_opt(2026, 12, 22)
            .and_then(|d| d.and_hms_opt(14, 29, 0))
            .expect("valid")
            .and_utc();
        assert!(!is_us_market_open_at(winter_before));

        // Winter: 22:30 TW = 14:30 UTC = 09:30 EST -> OPEN
        let winter_open = NaiveDate::from_ymd_opt(2026, 12, 22)
            .and_then(|d| d.and_hms_opt(14, 30, 0))
            .expect("valid")
            .and_utc();
        assert!(is_us_market_open_at(winter_open));

        // Summer (Jul 15, 2026 - EDT UTC-4): 21:29 TW = 13:29 UTC = 09:29 EDT -> CLOSED
        let summer_before = NaiveDate::from_ymd_opt(2026, 7, 15)
            .and_then(|d| d.and_hms_opt(13, 29, 0))
            .expect("valid")
            .and_utc();
        assert!(!is_us_market_open_at(summer_before));

        // Summer: 21:30 TW = 13:30 UTC = 09:30 EDT -> OPEN
        let summer_open = NaiveDate::from_ymd_opt(2026, 7, 15)
            .and_then(|d| d.and_hms_opt(13, 30, 0))
            .expect("valid")
            .and_utc();
        assert!(is_us_market_open_at(summer_open));
    }
}
