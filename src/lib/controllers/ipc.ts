import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';

import type {
  AlarmAlertPayload,
  AlertActionPayload,
  CalendarSyncResult,
  CalendarYearData,
} from '../models/calendar';
import {
  DEFAULT_MARKET_CONFIG,
  type ChartTimeframe,
  type MarketOverviewBundle,
  type MarketRegion,
  type MarketWidgetConfig,
  type PinnedTickerWindow,
  type TickerChartBundle,
  type TickerSearchItem,
} from '../models/market';
import {
  DEFAULT_CALENDAR_CONFIG,
  DEFAULT_CLOCK_CONFIG,
  DEFAULT_GLOBAL_SETTINGS,
  DEFAULT_SUITE_CONFIG,
  DEFAULT_UPDATE_SETTINGS,
  DEFAULT_WEATHER_CONFIG,
  type CalendarWidgetConfig,
  type ClockWidgetConfig,
  type ConfigStorageStatus,
  type GlobalSettings,
  type ImportSettingsMode,
  type InteractiveRect,
  type ResetSettingsSection,
  type SuiteConfig,
  type WeatherWidgetConfig,
  type WidgetDescriptor,
  type WindowEffectState,
} from '../models/settings';
import type { UpdateApplyResult, UpdateCheckResult } from '../models/updater';
import type { DetectedLocation, TownshipInfo, WeatherBundle } from '../models/weather';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export interface CoalescedSaver<T, R> {
  schedule: (value: T, immediate?: boolean) => void;
  isBusy: () => boolean;
  cancel: () => void;
}

/**
 * Coalesce high-frequency UI updates (color pickers, range sliders) into serialized IPC calls
 * with at most one in-flight request and a trailing-edge flush so rapid drags never flood
 * the Rust/Win32 pipeline or overwrite newer local edits with stale broadcast echoes.
 */
export function createCoalescedSaver<T, R>(
  saveFn: (value: T) => Promise<R>,
  onResult?: (res: R) => void,
  throttleMs = 110,
): CoalescedSaver<T, R> {
  let pending: T | null = null;
  let inFlight = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastSentAt = 0;
  let suppressEchoUntil = 0;

  const pump = async () => {
    if (inFlight || pending === null) return;
    const now = Date.now();
    const wait = Math.max(0, lastSentAt + throttleMs - now);
    if (wait > 0) {
      if (!timer) {
        timer = setTimeout(() => {
          timer = null;
          void pump();
        }, wait);
      }
      return;
    }

    const next = pending;
    pending = null;
    inFlight = true;
    lastSentAt = Date.now();
    suppressEchoUntil = lastSentAt + throttleMs + 180;
    try {
      const res = await saveFn(next);
      onResult?.(res);
    } catch {
      // Ignore transient IPC errors during rapid updates or window teardown
    } finally {
      inFlight = false;
      if (pending !== null) {
        void pump();
      }
    }
  };

  return {
    schedule: (value: T, immediate = false) => {
      pending = value;
      suppressEchoUntil = Date.now() + throttleMs + 220;
      if (immediate) {
        if (timer) {
          clearTimeout(timer);
          timer = null;
        }
        lastSentAt = 0;
      }
      void pump();
    },
    isBusy: () => inFlight || pending !== null || timer !== null || Date.now() < suppressEchoUntil,
    cancel: () => {
      pending = null;
      if (timer) {
        clearTimeout(timer);
        timer = null;
      }
    },
  };
}

const SUITE_LS_KEY = 'tww_suite_config_v4';

const PREVIEW_COUNTIES = [
  '基隆市', '臺北市', '新北市', '桃園市', '新竹市', '新竹縣', '苗栗縣',
  '臺中市', '彰化縣', '南投縣', '雲林縣', '嘉義市', '嘉義縣', '臺南市',
  '高雄市', '屏東縣', '宜蘭縣', '花蓮縣', '臺東縣', '澎湖縣', '金門縣', '連江縣',
];

const PREVIEW_TOWNSHIPS: Record<string, TownshipInfo[]> = {
  新竹市: [
    { county: '新竹市', township: '東區', geocode: '10018010', lat: 24.807, lon: 120.965 },
    { county: '新竹市', township: '北區', geocode: '10018020', lat: 24.816, lon: 120.955 },
    { county: '新竹市', township: '香山區', geocode: '10018030', lat: 24.769, lon: 120.927 },
  ],
  臺北市: [
    { county: '臺北市', township: '大安區', geocode: '63003000', lat: 25.026, lon: 121.543 },
    { county: '臺北市', township: '信義區', geocode: '63002000', lat: 25.031, lon: 121.571 },
    { county: '臺北市', township: '中正區', geocode: '63005000', lat: 25.032, lon: 121.518 },
  ],
  桃園市: [
    { county: '桃園市', township: '觀音區', geocode: '68012000', lat: 25.035, lon: 121.082 },
    { county: '桃園市', township: '中壢區', geocode: '68002000', lat: 24.965, lon: 121.224 },
  ],
};

function loadPreviewConfig(): SuiteConfig {
  try {
    const raw = localStorage.getItem(SUITE_LS_KEY);
    if (!raw) return structuredClone(DEFAULT_SUITE_CONFIG);
    const parsed = JSON.parse(raw) as Partial<SuiteConfig>;
    return {
      schemaVersion: 4,
      global: {
        ...DEFAULT_GLOBAL_SETTINGS,
        ...(parsed.global ?? {}),
        update: { ...DEFAULT_UPDATE_SETTINGS, ...(parsed.global?.update ?? {}) },
      },
      weather: {
        ...DEFAULT_WEATHER_CONFIG,
        ...(parsed.weather ?? {}),
        overrides: { enabled: false, ...(parsed.weather?.overrides ?? {}) },
      },
      calendar: {
        ...DEFAULT_CALENDAR_CONFIG,
        ...(parsed.calendar ?? {}),
        overrides: { enabled: false, ...(parsed.calendar?.overrides ?? {}) },
      },
      clock: {
        ...DEFAULT_CLOCK_CONFIG,
        ...(parsed.clock ?? {}),
        overrides: { enabled: false, ...(parsed.clock?.overrides ?? {}) },
      },
      market: {
        ...DEFAULT_MARKET_CONFIG,
        ...(parsed.market ?? {}),
        overrides: { enabled: false, ...(parsed.market?.overrides ?? {}) },
      },
      openWidgets: parsed.openWidgets ?? ['weather'],
      widgetOverrides: parsed.widgetOverrides ?? {},
    };
  } catch {
    return structuredClone(DEFAULT_SUITE_CONFIG);
  }
}

function savePreviewConfig(cfg: SuiteConfig) {
  localStorage.setItem(SUITE_LS_KEY, JSON.stringify(cfg));
}

function makePreviewCalendarYear(year: number): CalendarYearData {
  const days: CalendarYearData['days'] = [];
  const wk = ['日', '一', '二', '三', '四', '五', '六'];
  const fixed: Record<string, string> = {
    '01-01': '開國紀念日',
    '02-28': '和平紀念日',
    '04-04': '兒童節及民族掃墓節',
    '05-01': '勞動節',
    '09-28': '教師節',
    '10-10': '國慶日',
    '10-25': '臺灣光復紀念日',
    '12-25': '行憲紀念日',
  };
  const d = new Date(year, 0, 1);
  while (d.getFullYear() === year) {
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    const md = `${m}-${day}`;
    const dow = d.getDay();
    const desc = fixed[md] ?? '';
    days.push({
      date: `${year}-${md}`,
      week: wk[dow],
      isHoliday: dow === 0 || dow === 6 || desc !== '',
      isMakeupWorkday: false,
      description: desc,
    });
    d.setDate(d.getDate() + 1);
  }
  return {
    year,
    source: '預覽模式（固定國定假日）',
    isFallback: true,
    days,
  };
}

function makePreviewBundle(county: string, township: string): WeatherBundle {
  const isCoastal = township === '香山區' || township === '北區' || township === '觀音區';
  const matchedAlerts: WeatherBundle['alerts'] = [
    {
      id: 'CWA-Weather_strong-wind_demo',
      event: '強風',
      headline: '陸上強風特報(黃色燈號)',
      severity: 'yellow',
      severityLabel: '強風黃色燈號',
      description:
        '東北風偏強，今日至明日新竹平地、桃園市、臺中市及恆春半島局部地區有平均風6級以上或陣風8級以上發生的機率(黃色燈號)，請注意。',
      instruction:
        '黃色燈號：注意！在戶外請小心路樹、不堅固建築或定置物被強風吹落之碎片；加強牢固戶外物品。',
      effective: '12/15 22:26',
      expires: '12/16 23:00',
      affectedAreas: ['新竹平地', '桃園市觀音區', '臺中市大甲區', '恆春半島', '澎湖縣'],
      matchedReason: isCoastal
        ? `鄉鎮精準匹配 (${county}${township})`
        : `區域範圍涵蓋 (新竹平地 → ${township}屬平地)`,
      webUrl: 'https://www.cwa.gov.tw/V8/C/P/Warning/W25.html',
      source: '中央氣象署 CAP',
    },
  ];
  return {
    location: { county, township, geocode: '10018010', lat: 24.807, lon: 120.965 },
    current: {
      temp: 19.6,
      feelsLike: 18.8,
      humidity: 81,
      windSpeed: 3.1,
      windDirection: '東北風',
      windDirectionDeg: 45,
      beaufort: '2級',
      windGust: 8.7,
      windGustBeaufort: '5級',
      rainProb: 10,
      weather: '陰',
      weatherCode: '07',
      comfort: '舒適',
      uvIndex: 3,
      uvLevel: '中量級',
      highTemp: 21,
      lowTemp: 18,
      obsStation: '新竹市東區 (2.4km)',
      obsTime: '19:47',
      isLiveObs: true,
    },
    hourly: [
      { time: '2026-12-16T18:00:00+08:00', label: '現在', temp: 21, feelsLike: 20, rainProb: 10, humidity: 81, windSpeed: 3.1, windDirection: '東北風', weather: '陰', weatherCode: '07' },
      { time: '2026-12-16T21:00:00+08:00', label: '21:00', temp: 20, feelsLike: 19, rainProb: 10, humidity: 82, windSpeed: 3.2, windDirection: '東北風', weather: '陰', weatherCode: '07' },
      { time: '2026-12-17T00:00:00+08:00', label: '00:00', temp: 20, feelsLike: 19, rainProb: 20, humidity: 84, windSpeed: 3.6, windDirection: '東北風', weather: '多雲', weatherCode: '04' },
      { time: '2026-12-17T03:00:00+08:00', label: '03:00', temp: 19, feelsLike: 18, rainProb: 20, humidity: 85, windSpeed: 3.8, windDirection: '東北風', weather: '多雲', weatherCode: '04' },
      { time: '2026-12-17T06:00:00+08:00', label: '06:00', temp: 18, feelsLike: 17, rainProb: 20, humidity: 83, windSpeed: 4.0, windDirection: '東北風', weather: '陰', weatherCode: '07' },
      { time: '2026-12-17T09:00:00+08:00', label: '09:00', temp: 21, feelsLike: 20, rainProb: 10, humidity: 76, windSpeed: 4.5, windDirection: '東北風', weather: '多雲時晴', weatherCode: '03' },
      { time: '2026-12-17T12:00:00+08:00', label: '12:00', temp: 23, feelsLike: 22, rainProb: 10, humidity: 68, windSpeed: 4.8, windDirection: '東北風', weather: '晴時多雲', weatherCode: '02' },
      { time: '2026-12-17T15:00:00+08:00', label: '15:00', temp: 22, feelsLike: 21, rainProb: 20, humidity: 72, windSpeed: 5.1, windDirection: '東北風', weather: '多雲', weatherCode: '04' },
      { time: '2026-12-17T18:00:00+08:00', label: '18:00', temp: 19, feelsLike: 18, rainProb: 30, humidity: 79, windSpeed: 4.2, windDirection: '東北風', weather: '多雲短暫雨', weatherCode: '08' },
      { time: '2026-12-17T21:00:00+08:00', label: '21:00', temp: 18, feelsLike: 17, rainProb: 20, humidity: 82, windSpeed: 3.5, windDirection: '偏北風', weather: '多雲', weatherCode: '04' },
    ],
    daily: [
      { date: '2026-12-16', dayLabel: '今天', tempMin: 18, tempMax: 21, rainProb: 20, humidity: 81, uvIndex: 3, uvLevel: '中量級', dayWeather: '陰', dayCode: '07', nightWeather: '多雲', nightCode: '04', windDirection: '東北風', windSpeed: 3.8 },
      { date: '2026-12-17', dayLabel: '明天', tempMin: 17, tempMax: 23, rainProb: 20, humidity: 74, uvIndex: 5, uvLevel: '中量級', dayWeather: '晴時多雲', dayCode: '02', nightWeather: '多雲', nightCode: '04', windDirection: '東北風', windSpeed: 4.2 },
      { date: '2026-12-18', dayLabel: '週五 12/18', tempMin: 17, tempMax: 24, rainProb: 20, humidity: 72, uvIndex: 5, uvLevel: '中量級', dayWeather: '多雲時晴', dayCode: '03', nightWeather: '多雲', nightCode: '04', windDirection: '東北風', windSpeed: 3.8 },
      { date: '2026-12-19', dayLabel: '週六 12/19', tempMin: 15, tempMax: 20, rainProb: 60, humidity: 84, uvIndex: 3, uvLevel: '中量級', dayWeather: '陰短暫雨', dayCode: '11', nightWeather: '陰短暫雨', nightCode: '11', windDirection: '東北風', windSpeed: 5.4 },
      { date: '2026-12-20', dayLabel: '週日 12/20', tempMin: 13, tempMax: 18, rainProb: 40, humidity: 80, uvIndex: 3, uvLevel: '中量級', dayWeather: '多雲短暫雨', dayCode: '08', nightWeather: '多雲', nightCode: '04', windDirection: '偏北風', windSpeed: 5.8 },
      { date: '2026-12-21', dayLabel: '週一 12/21', tempMin: 14, tempMax: 20, rainProb: 10, humidity: 68, uvIndex: 5, uvLevel: '中量級', dayWeather: '晴時多雲', dayCode: '02', nightWeather: '晴', nightCode: '01', windDirection: '東北風', windSpeed: 3.6 },
      { date: '2026-12-22', dayLabel: '週二 12/22', tempMin: 16, tempMax: 23, rainProb: 10, humidity: 66, uvIndex: 6, uvLevel: '高量級', dayWeather: '晴', dayCode: '01', nightWeather: '晴時多雲', nightCode: '02', windDirection: '偏東風', windSpeed: 2.9 },
    ],
    aqi: {
      siteName: '新竹',
      county: '新竹市',
      aqi: 33,
      status: '良好',
      pollutant: '',
      pm25: 7,
      pm10: 15,
      o3: 31,
      distanceKm: 0.7,
      publishTime: '2026/12/16 19:00:00',
      url: 'https://airtw.moenv.gov.tw/',
    },
    alerts: matchedAlerts,
    allActiveAlerts: matchedAlerts,
    updatedAt: '19:47',
    sourceNote: '氣象署鄉鎮預報 + 即時測站 + 環境部 AQI',
  };
}

// ── Weather Controller IPC ───────────────────────────────────────────────────

export async function listCounties(): Promise<string[]> {
  if (!isTauriRuntime()) return PREVIEW_COUNTIES;
  return invoke<string[]>('list_counties');
}

export async function listTownships(county: string): Promise<TownshipInfo[]> {
  if (!isTauriRuntime()) {
    return (
      PREVIEW_TOWNSHIPS[county] ?? [
        { county, township: '市區', geocode: '10000010', lat: 24.8, lon: 121.0 },
      ]
    );
  }
  return invoke<TownshipInfo[]>('list_townships', { county });
}

export async function autoDetectLocation(): Promise<DetectedLocation> {
  if (!isTauriRuntime()) {
    return {
      county: '新竹市',
      township: '東區',
      lat: 24.807,
      lon: 120.965,
      source: 'preview',
      note: '瀏覽器預覽模式模擬定位',
    };
  }
  return invoke<DetectedLocation>('auto_detect_location');
}

export async function getWeatherBundle(
  county: string,
  township: string,
  forceRefresh = false,
): Promise<WeatherBundle> {
  if (!isTauriRuntime()) {
    return makePreviewBundle(county, township);
  }
  return invoke<WeatherBundle>('get_weather_bundle', { county, township, forceRefresh });
}

// ── Calendar Controller IPC ──────────────────────────────────────────────────

export async function getTaiwanCalendarYear(
  year: number,
  forceRefresh = false,
): Promise<CalendarYearData> {
  if (!isTauriRuntime()) {
    return makePreviewCalendarYear(year);
  }
  return invoke<CalendarYearData>('get_taiwan_calendar_year', { year, forceRefresh });
}

export async function getCachedCalendarEvents(): Promise<CalendarSyncResult> {
  if (!isTauriRuntime()) {
    return { events: [], syncedAt: '', errors: [] };
  }
  return invoke<CalendarSyncResult>('get_cached_calendar_events');
}

export async function syncCalendarSubscriptions(
  forceRefresh = true,
): Promise<CalendarSyncResult> {
  if (!isTauriRuntime()) {
    return { events: [], syncedAt: '預覽模式', errors: [] };
  }
  return invoke<CalendarSyncResult>('sync_calendar_subscriptions', { forceRefresh });
}

// ── Market Controller IPC ────────────────────────────────────────────────────

function makePreviewOverview(): MarketOverviewBundle {
  const mk = (
    symbol: string,
    name: string,
    region: MarketRegion,
    isIndex: boolean,
    price: number,
    prev: number,
    spark: number[],
  ) => ({
    symbol,
    name,
    region,
    isIndex,
    currency: region === 'TW' ? 'TWD' : 'USD',
    price,
    previousClose: prev,
    change: price - prev,
    changePercent: ((price - prev) / prev) * 100,
    open: spark[0],
    dayHigh: Math.max(...spark),
    dayLow: Math.min(...spark),
    volume: isIndex ? 0 : 28450000,
    marketState: 'REGULAR',
    sparkline: spark,
    updatedAt: '13:25:00',
    error: null,
  });
  return {
    indices: [
      mk('^TWII', '加權指數', 'TW', true, 23142.5, 22886.1, [22910, 22980, 23020, 22990, 23080, 23142.5]),
      mk('^GSPC', 'S&P 500', 'US', true, 6051.2, 6022.4, [6028, 6035, 6019, 6040, 6047, 6051.2]),
      mk('^SOX', '費城半導體', 'US', true, 5180.4, 5223.1, [5220, 5205, 5212, 5192, 5175, 5180.4]),
      mk('^IXIC', 'NASDAQ', 'US', true, 19840.1, 19712.0, [19730, 19760, 19795, 19810, 19825, 19840.1]),
    ],
    watchlist: [
      mk('2330.TW', '台積電', 'TW', false, 1085, 1060, [1065, 1070, 1075, 1072, 1080, 1085]),
      mk('2454.TW', '聯發科', 'TW', false, 1360, 1370, [1375, 1370, 1365, 1368, 1358, 1360]),
      mk('0050.TW', '元大台灣50', 'TW', false, 196.4, 194.0, [194.2, 194.8, 195.1, 195.6, 196.0, 196.4]),
      mk('NVDA', 'NVIDIA', 'US', false, 138.6, 134.32, [135.0, 136.2, 135.8, 137.4, 138.1, 138.6]),
      mk('AAPL', 'Apple', 'US', false, 248.12, 248.64, [249.0, 248.5, 248.2, 247.9, 248.3, 248.12]),
    ],
    twMarketOpen: true,
    usMarketOpen: false,
    updatedAt: '13:25:00',
  };
}

export async function getMarketOverview(forceRefresh = false): Promise<MarketOverviewBundle> {
  if (!isTauriRuntime()) return makePreviewOverview();
  return invoke<MarketOverviewBundle>('get_market_overview', { forceRefresh });
}

export async function getTickerChart(params: {
  symbol: string;
  name?: string;
  region?: MarketRegion;
  isIndex?: boolean;
  timeframe: ChartTimeframe;
  forceRefresh?: boolean;
}): Promise<TickerChartBundle> {
  if (!isTauriRuntime()) {
    const ov = makePreviewOverview();
    const quote =
      [...ov.indices, ...ov.watchlist].find((q) => q.symbol === params.symbol) ?? ov.watchlist[0];
    const bars = Array.from({ length: 80 }, (_, i) => {
      const base = quote.previousClose * (0.94 + i * 0.001 + Math.sin(i * 0.35) * 0.015);
      const close = base * (1 + Math.cos(i * 0.6) * 0.008);
      return {
        timestamp: 1730000000 + i * 86400,
        label: params.timeframe === 'intraday' ? `09:${String(i % 60).padStart(2, '0')}` : `10/${String((i % 28) + 1).padStart(2, '0')}`,
        open: base,
        high: Math.max(base, close) * 1.008,
        low: Math.min(base, close) * 0.992,
        close,
        volume: 1200000 + (i % 9) * 350000,
      };
    });
    return {
      quote,
      timeframe: params.timeframe,
      bars,
      indicators: {
        mas: [5, 20, 60].map((period) => ({
          period,
          values: bars.map((_, i) => (i + 1 >= period ? bars[i].close : null)),
        })),
        volMa5: bars.map((b) => b.volume),
        vwap: bars.map((b) => b.close),
        kdK: bars.map((_, i) => 45 + Math.sin(i * 0.3) * 30),
        kdD: bars.map((_, i) => 45 + Math.sin(i * 0.3 - 0.5) * 26),
        macdDif: bars.map((_, i) => Math.sin(i * 0.25) * 12),
        macdDea: bars.map((_, i) => Math.sin(i * 0.25 - 0.4) * 10),
        macdOsc: bars.map((_, i) => Math.cos(i * 0.25) * 4),
      },
      sourceNote: '瀏覽器預覽模擬線圖',
    };
  }
  return invoke<TickerChartBundle>('get_ticker_chart', {
    symbol: params.symbol,
    name: params.name ?? null,
    region: params.region ?? null,
    isIndex: params.isIndex ?? null,
    timeframe: params.timeframe,
    forceRefresh: params.forceRefresh ?? false,
  });
}

export async function searchTickers(query: string): Promise<TickerSearchItem[]> {
  if (!isTauriRuntime()) {
    return [
      { symbol: '2330.TW', name: '台積電', exchange: 'TWSE', region: 'TW', isIndex: false },
      { symbol: '^TWII', name: '加權指數', exchange: 'TWSE', region: 'TW', isIndex: true },
      { symbol: 'NVDA', name: 'NVIDIA', exchange: 'NASDAQ', region: 'US', isIndex: false },
    ];
  }
  return invoke<TickerSearchItem[]>('search_tickers', { query });
}

export async function saveMarketConfig(market: MarketWidgetConfig): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.market = market;
    savePreviewConfig(cfg);
    return { nativeCornerRadiusPx: null, supportsNativeRound: true, supportsNativeBlur: true };
  }
  return invoke<WindowEffectState>('save_market_config', { market });
}

export async function openTickerWindow(params: {
  symbol: string;
  name?: string;
  region?: MarketRegion;
  isIndex?: boolean;
  compact?: boolean;
}): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('open_ticker_window', {
    symbol: params.symbol,
    name: params.name ?? null,
    region: params.region ?? null,
    isIndex: params.isIndex ?? null,
    compact: params.compact ?? false,
  });
}

export async function setTickerWindowPinned(
  ticker: PinnedTickerWindow,
  pinned: boolean,
): Promise<PinnedTickerWindow[]> {
  if (!isTauriRuntime()) return pinned ? [ticker] : [];
  return invoke<PinnedTickerWindow[]>('set_ticker_window_pinned', { ticker, pinned });
}

// ── Settings Controller IPC ──────────────────────────────────────────────────

export async function getSuiteConfig(): Promise<SuiteConfig> {
  if (!isTauriRuntime()) return loadPreviewConfig();
  return invoke<SuiteConfig>('get_suite_config');
}

export async function saveGlobalSettings(global: GlobalSettings): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.global = global;
    savePreviewConfig(cfg);
    return {
      nativeCornerRadiusPx: global.cornerStyle === 'square' ? 0 : null,
      supportsNativeRound: true,
      supportsNativeBlur: true,
    };
  }
  return invoke<WindowEffectState>('save_global_settings', { global });
}

export async function saveWeatherConfig(weather: WeatherWidgetConfig): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.weather = weather;
    savePreviewConfig(cfg);
    return { nativeCornerRadiusPx: null, supportsNativeRound: true, supportsNativeBlur: true };
  }
  return invoke<WindowEffectState>('save_weather_config', { weather });
}

export async function saveCalendarConfig(
  calendar: CalendarWidgetConfig,
): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.calendar = calendar;
    savePreviewConfig(cfg);
    return { nativeCornerRadiusPx: null, supportsNativeRound: true, supportsNativeBlur: true };
  }
  return invoke<WindowEffectState>('save_calendar_config', { calendar });
}

export async function saveClockConfig(clock: ClockWidgetConfig): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.clock = clock;
    savePreviewConfig(cfg);
    return { nativeCornerRadiusPx: null, supportsNativeRound: true, supportsNativeBlur: true };
  }
  return invoke<WindowEffectState>('save_clock_config', { clock });
}

export async function setClockClickThrough(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    cfg.clock.clickThrough = enabled;
    savePreviewConfig(cfg);
    return;
  }
  return invoke<void>('set_clock_click_through', { enabled });
}

export async function applyWindowAppearance(
  widgetId: string,
  circularMask?: boolean,
): Promise<WindowEffectState> {
  if (!isTauriRuntime()) {
    return { nativeCornerRadiusPx: null, supportsNativeRound: true, supportsNativeBlur: true };
  }
  return invoke<WindowEffectState>('apply_window_appearance', {
    widgetId,
    circularMask: circularMask ?? null,
  });
}

export async function setWidgetAlwaysOnTop(widgetId: string, enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('set_widget_always_on_top', { widgetId, enabled });
}

export async function setHoverInteractiveRects(
  rects: InteractiveRect[],
  paused: boolean,
): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await invoke<void>('set_hover_interactive_rects', { rects, paused });
  } catch {
    // Ignore transient IPC errors during window teardown
  }
}

export async function getConfigStorageStatus(): Promise<ConfigStorageStatus> {
  if (!isTauriRuntime()) {
    return {
      configDir: '(瀏覽器預覽模式 / localStorage)',
      userSettingsPath: 'localStorage',
      schemaVersion: 5,
      appVersion: '0.4.1',
      customFieldCount: 0,
      customizedSections: [],
      backups: [],
      defaultsPushVersion: 'bundled-v5',
      defaultsPushSource: 'bundled',
      defaultsPushSyncedAt: null,
      extraPalettes: [],
      lastMigrationNote: null,
    };
  }
  return invoke<ConfigStorageStatus>('get_config_storage_status');
}

export async function exportUserSettings(includeApiKeys = false): Promise<string> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    return JSON.stringify(
      {
        format: 'taiwan-widget-suite-user-settings',
        schemaVersion: 5,
        overrides: cfg,
      },
      null,
      2,
    );
  }
  return invoke<string>('export_user_settings', { includeApiKeys });
}

export async function importUserSettings(
  rawJson: string,
  mode: ImportSettingsMode,
): Promise<SuiteConfig> {
  if (!isTauriRuntime()) {
    const parsed = JSON.parse(rawJson) as { overrides?: Partial<SuiteConfig> };
    const next = { ...loadPreviewConfig(), ...(parsed.overrides ?? {}) } as SuiteConfig;
    savePreviewConfig(next);
    return next;
  }
  return invoke<SuiteConfig>('import_user_settings', { rawJson, mode });
}

export async function resetSettingsSection(section: ResetSettingsSection): Promise<SuiteConfig> {
  if (!isTauriRuntime()) {
    const next = structuredClone(DEFAULT_SUITE_CONFIG);
    savePreviewConfig(next);
    return next;
  }
  return invoke<SuiteConfig>('reset_settings_section', { section });
}

export async function restoreConfigBackup(filename: string): Promise<SuiteConfig> {
  if (!isTauriRuntime()) {
    return loadPreviewConfig();
  }
  return invoke<SuiteConfig>('restore_config_backup', { filename });
}

export async function syncPushedDefaultsNow(): Promise<ConfigStorageStatus> {
  if (!isTauriRuntime()) {
    return getConfigStorageStatus();
  }
  return invoke<ConfigStorageStatus>('sync_pushed_defaults_now');
}

export async function openConfigFolder(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('open_config_folder');
}

// ── Updater Controller IPC ───────────────────────────────────────────────────

export async function getAppVersion(): Promise<string> {
  if (!isTauriRuntime()) return '0.4.0';
  return invoke<string>('get_app_version');
}

export async function getCachedUpdate(): Promise<UpdateCheckResult | null> {
  if (!isTauriRuntime()) return null;
  return invoke<UpdateCheckResult | null>('get_cached_update');
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  if (!isTauriRuntime()) {
    return {
      currentVersion: '0.4.0',
      latestVersion: '0.4.0',
      hasUpdate: false,
      releaseName: 'v0.4.0 (預覽模式)',
      releaseNotes: '瀏覽器預覽模式下不執行實際 GitHub 下載。',
      publishedAt: new Date().toISOString(),
      htmlUrl: 'https://github.com/NawaNae/widgets/releases',
      isPrerelease: false,
      asset: null,
      sha256VerifiedAvailable: true,
      installStrategy: 'atomic-replace',
      checkedAt: '剛剛',
    };
  }
  return invoke<UpdateCheckResult>('check_for_updates');
}

export async function downloadAndInstallUpdate(
  check: UpdateCheckResult,
  requireSha256 = false,
): Promise<UpdateApplyResult> {
  if (!isTauriRuntime()) {
    return {
      status: 'up-to-date',
      message: '瀏覽器預覽模式無法執行本機更新。',
      restartRequired: false,
      filePath: null,
      verifiedSha256: null,
    };
  }
  return invoke<UpdateApplyResult>('download_and_install_update', { check, requireSha256 });
}

// ── Window & Suite Controller IPC ────────────────────────────────────────────

export async function listWidgets(): Promise<WidgetDescriptor[]> {
  if (!isTauriRuntime()) {
    return [
      {
        id: 'weather',
        windowLabel: 'main',
        title: '臺灣鄉鎮天氣',
        description: '鄉鎮預報、即時測站、陣風、環境部 AQI 與 NCDR 精準警特報',
        defaultWidth: 360,
        defaultHeight: 376,
        implemented: true,
      },
      {
        id: 'calendar',
        windowLabel: 'widget-calendar',
        title: '臺灣行事曆',
        description: '同步政府辦公日曆表，自動標示國定假日紅字、連假與補行上班日',
        defaultWidth: 348,
        defaultHeight: 392,
        implemented: true,
      },
      {
        id: 'clock',
        windowLabel: 'widget-clock',
        title: '桌面時鐘',
        description: '寫實實體鐘、玻璃實體鐘、電子鐘與純數字鐘，支援全透明光暈與滑鼠穿透',
        defaultWidth: 300,
        defaultHeight: 300,
        implemented: true,
      },
      {
        id: 'market',
        windowLabel: 'widget-market',
        title: '台美股看盤',
        description: '台股大盤、美股指數與多支自選個股總覽，支援分時曲線、K線、均線、量、KD、MACD 與獨立盯盤視窗',
        defaultWidth: 380,
        defaultHeight: 452,
        implemented: true,
      },
    ];
  }
  return invoke<WidgetDescriptor[]>('list_widgets');
}

export async function getVisibleWidgets(): Promise<string[]> {
  if (!isTauriRuntime()) return ['weather', 'calendar', 'clock'];
  return invoke<string[]>('get_visible_widgets');
}

export async function openWidget(widgetId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('open_widget', { widgetId });
}

export async function toggleWidget(widgetId: string): Promise<boolean> {
  if (!isTauriRuntime()) return true;
  return invoke<boolean>('toggle_widget', { widgetId });
}

export async function setWidgetVisible(widgetId: string, visible: boolean): Promise<string[]> {
  if (!isTauriRuntime()) {
    const cfg = loadPreviewConfig();
    const set = new Set(cfg.openWidgets);
    if (visible) set.add(widgetId);
    else set.delete(widgetId);
    cfg.openWidgets = Array.from(set);
    savePreviewConfig(cfg);
    return cfg.openWidgets;
  }
  return invoke<string[]>('set_widget_visible', { widgetId, visible });
}

export async function openSettingsCenter(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('open_settings_center');
}

export async function showAlertWindow(payload: AlarmAlertPayload): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('show_alert_window', { payload });
}

export async function getActiveAlert(): Promise<AlarmAlertPayload | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AlarmAlertPayload | null>('get_active_alert');
}

export async function respondAlert(
  action: AlertActionPayload['action'],
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('respond_alert', { action });
}

export async function hideToTray(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('hide_to_tray');
}

export async function closeCurrentWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('close_current_window');
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, '_blank', 'noopener,noreferrer');
    return;
  }
  return invoke<void>('open_external_url', { url });
}

export async function startWindowDrag(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    await getCurrentWindow().startDragging();
  } catch {
    // Ignore if drag is interrupted
  }
}

/**
 * Reliable window drag handler for headers/sheets where Tauri's `data-tauri-drag-region`
 * alone does not bubble through child text spans. Ignores clicks on interactive controls.
 */
export function handleDragRegionMouseDown(e: MouseEvent): void {
  if (e.button !== 0) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest('button, input, select, textarea, a, label, [role="button"]')) return;
  void startWindowDrag();
}

export async function resizeWidgetWindow(width: number, height: number): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const win = getCurrentWindow();
    await win.setSize(new LogicalSize(Math.round(width), Math.round(height)));
  } catch {
    // Ignore on platforms where programmatic resize is restricted
  }
}

export interface HoverFadeEventPayload {
  faded: boolean;
  direct: boolean;
}

export async function listenSuiteEvents(handlers: {
  onConfigUpdated?: (cfg: SuiteConfig) => void;
  onWidgetsVisibilityChanged?: (visibleIds: string[]) => void;
  onTrayRefresh?: () => void;
  onTrayTogglePin?: () => void;
  onHoverFadeChanged?: (state: HoverFadeEventPayload) => void;
  onUpdateStatus?: (result: UpdateCheckResult) => void;
  onFocusSettingsSection?: (section: string) => void;
  onAlertPayload?: (payload: AlarmAlertPayload) => void;
  onAlertAction?: (payload: AlertActionPayload) => void;
}): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const unsubs: Array<() => void> = [];
  if (handlers.onConfigUpdated) {
    unsubs.push(
      await listen<SuiteConfig>('suite-config-updated', (ev) => {
        handlers.onConfigUpdated?.(ev.payload);
      }),
    );
  }
  if (handlers.onWidgetsVisibilityChanged) {
    unsubs.push(
      await listen<string[]>('widgets-visibility-changed', (ev) => {
        handlers.onWidgetsVisibilityChanged?.(ev.payload);
      }),
    );
  }
  if (handlers.onTrayRefresh) {
    unsubs.push(await listen('tray-refresh', () => handlers.onTrayRefresh?.()));
  }
  if (handlers.onTrayTogglePin) {
    unsubs.push(await listen('tray-toggle-pin', () => handlers.onTrayTogglePin?.()));
  }
  if (handlers.onHoverFadeChanged) {
    const win = getCurrentWindow();
    unsubs.push(
      await win.listen<HoverFadeEventPayload | boolean>('hover-fade-changed', (ev) => {
        const raw = ev.payload;
        if (typeof raw === 'boolean') {
          handlers.onHoverFadeChanged?.({ faded: raw, direct: raw });
        } else if (raw && typeof raw === 'object') {
          handlers.onHoverFadeChanged?.({
            faded: Boolean(raw.faded),
            direct: Boolean(raw.direct),
          });
        }
      }),
    );
  }
  if (handlers.onUpdateStatus) {
    unsubs.push(
      await listen<UpdateCheckResult>('suite-update-status', (ev) => {
        handlers.onUpdateStatus?.(ev.payload);
      }),
    );
  }
  if (handlers.onFocusSettingsSection) {
    unsubs.push(
      await listen<string>('settings-center-focus-section', (ev) => {
        handlers.onFocusSettingsSection?.(ev.payload);
      }),
    );
  }
  if (handlers.onAlertPayload) {
    const win = getCurrentWindow();
    unsubs.push(
      await win.listen<AlarmAlertPayload>('alert-payload-updated', (ev) => {
        handlers.onAlertPayload?.(ev.payload);
      }),
    );
  }
  if (handlers.onAlertAction) {
    unsubs.push(
      await listen<AlertActionPayload>('alert-action', (ev) => {
        handlers.onAlertAction?.(ev.payload);
      }),
    );
  }
  return () => {
    for (const u of unsubs) u();
  };
}
