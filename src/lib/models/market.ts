import type { AppearanceOverrides } from './settings';

export type MarketRegion = 'TW' | 'US' | 'INDEX';
export type MarketColorScheme = 'taiwan' | 'us' | 'auto';
export type ChartTimeframe = 'intraday' | 'm60' | 'd1' | 'w1' | 'mo1';

export interface WatchlistItem {
  symbol: string;
  name: string;
  region: MarketRegion;
  isIndex: boolean;
}

export interface PinnedTickerWindow {
  symbol: string;
  name: string;
  region: MarketRegion;
  isIndex: boolean;
  compact: boolean;
}

export interface MarketWidgetConfig {
  indices: WatchlistItem[];
  watchlist: WatchlistItem[];
  colorScheme: MarketColorScheme;
  defaultTimeframe: ChartTimeframe;
  visibleMas: number[];
  showVolume: boolean;
  showKd: boolean;
  showMacd: boolean;
  showVwap: boolean;
  showPercentChange: boolean;
  interactiveChartInHoverFade: boolean;
  tickerWindowHoverFade: boolean;
  priceChangeAnimation: boolean;
  refreshSeconds: number;
  pinnedTickers: PinnedTickerWindow[];
  overrides: AppearanceOverrides;
}

export interface QuoteSnapshot {
  symbol: string;
  name: string;
  region: MarketRegion;
  isIndex: boolean;
  currency: string;
  price: number;
  previousClose: number;
  change: number;
  changePercent: number;
  open?: number | null;
  dayHigh?: number | null;
  dayLow?: number | null;
  volume: number;
  marketState: string;
  sparkline: number[];
  updatedAt: string;
  error?: string | null;
}

export interface MarketOverviewBundle {
  indices: QuoteSnapshot[];
  watchlist: QuoteSnapshot[];
  twMarketOpen: boolean;
  usMarketOpen: boolean;
  updatedAt: string;
}

export interface OhlcvBar {
  timestamp: number;
  label: string;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

export interface MaSeries {
  period: number;
  values: Array<number | null>;
}

export interface IndicatorBundle {
  mas: MaSeries[];
  volMa5: Array<number | null>;
  vwap: Array<number | null>;
  kdK: Array<number | null>;
  kdD: Array<number | null>;
  macdDif: Array<number | null>;
  macdDea: Array<number | null>;
  macdOsc: Array<number | null>;
}

export interface TickerChartBundle {
  quote: QuoteSnapshot;
  timeframe: ChartTimeframe;
  bars: OhlcvBar[];
  indicators: IndicatorBundle;
  sourceNote: string;
}

export interface TickerSearchItem {
  symbol: string;
  name: string;
  exchange: string;
  region: MarketRegion;
  isIndex: boolean;
}

export const ALL_MA_PERIODS: Array<{ period: number; label: string; color: string }> = [
  { period: 5, label: '5日', color: '#fbbf24' },
  { period: 10, label: '10日', color: '#38bdf8' },
  { period: 20, label: '月線', color: '#c084fc' },
  { period: 60, label: '季線', color: '#fb923c' },
  { period: 120, label: '半年', color: '#2dd4bf' },
  { period: 240, label: '年線', color: '#f472b6' },
];

export const MA_COLOR_MAP: Record<number, string> = Object.fromEntries(
  ALL_MA_PERIODS.map((m) => [m.period, m.color]),
);

export const TIMEFRAME_OPTIONS: Array<{ id: ChartTimeframe; label: string; short: string }> = [
  { id: 'intraday', label: '單日分時', short: '分時' },
  { id: 'm60', label: '60分K', short: '60分' },
  { id: 'd1', label: '日K線', short: '日K' },
  { id: 'w1', label: '週K線', short: '週K' },
  { id: 'mo1', label: '月K線', short: '月K' },
];

export const DEFAULT_MARKET_INDICES: WatchlistItem[] = [
  { symbol: '^TWII', name: '加權指數', region: 'TW', isIndex: true },
  { symbol: '^GSPC', name: 'S&P 500', region: 'US', isIndex: true },
  { symbol: '^SOX', name: '費城半導體', region: 'US', isIndex: true },
  { symbol: '^IXIC', name: 'NASDAQ', region: 'US', isIndex: true },
];

export const DEFAULT_MARKET_WATCHLIST: WatchlistItem[] = [
  { symbol: '2330.TW', name: '台積電', region: 'TW', isIndex: false },
  { symbol: '2454.TW', name: '聯發科', region: 'TW', isIndex: false },
  { symbol: '0050.TW', name: '元大台灣50', region: 'TW', isIndex: false },
  { symbol: 'NVDA', name: 'NVIDIA', region: 'US', isIndex: false },
  { symbol: 'AAPL', name: 'Apple', region: 'US', isIndex: false },
];

export const DEFAULT_MARKET_CONFIG: MarketWidgetConfig = {
  indices: DEFAULT_MARKET_INDICES,
  watchlist: DEFAULT_MARKET_WATCHLIST,
  colorScheme: 'taiwan',
  defaultTimeframe: 'intraday',
  visibleMas: [5, 20, 60, 240],
  showVolume: true,
  showKd: true,
  showMacd: false,
  showVwap: true,
  showPercentChange: true,
  interactiveChartInHoverFade: true,
  tickerWindowHoverFade: false,
  priceChangeAnimation: true,
  refreshSeconds: 30,
  pinnedTickers: [],
  overrides: { enabled: false },
};

/** Resolve whether positive price moves should render in red (Taiwan) or green (US). */
export function isRedUpForTicker(region: MarketRegion, scheme: MarketColorScheme): boolean {
  if (scheme === 'taiwan') return true;
  if (scheme === 'us') return false;
  return region === 'TW';
}

export type QuoteTone = 'red' | 'green' | 'flat';

export function getQuoteTone(
  change: number,
  region: MarketRegion,
  scheme: MarketColorScheme,
): QuoteTone {
  if (!Number.isFinite(change) || Math.abs(change) < 1e-6) return 'flat';
  const redUp = isRedUpForTicker(region, scheme);
  if (change > 0) return redUp ? 'red' : 'green';
  return redUp ? 'green' : 'red';
}

export function shortTickerCode(symbol: string): string {
  const s = symbol.trim().toUpperCase();
  if (s.endsWith('.TWO')) return s.slice(0, -4);
  if (s.endsWith('.TW')) return s.slice(0, -3);
  if (s.startsWith('^')) return s.slice(1);
  return s;
}

export function formatQuotePrice(price: number, region: MarketRegion, isIndex = false): string {
  if (!Number.isFinite(price) || price <= 0) return '—';
  if (isIndex) {
    return price.toLocaleString('en-US', {
      minimumFractionDigits: price >= 1000 ? 1 : 2,
      maximumFractionDigits: price >= 1000 ? 1 : 2,
    });
  }
  if (region === 'TW') {
    const digits = price >= 500 ? 0 : price >= 100 ? 1 : 2;
    return price.toLocaleString('en-US', {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
  }
  return price.toLocaleString('en-US', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

export function formatSignedPoints(change: number, region: MarketRegion, isIndex = false): string {
  if (!Number.isFinite(change)) return '0.00';
  const sign = change > 0 ? '+' : change < 0 ? '-' : '';
  const abs = Math.abs(change);
  const digits = isIndex && abs >= 100 ? 1 : region === 'TW' && abs >= 50 ? 1 : 2;
  return `${sign}${abs.toLocaleString('en-US', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })}`;
}

export function formatSignedPercent(pct: number): string {
  if (!Number.isFinite(pct)) return '0.00%';
  const sign = pct > 0 ? '+' : pct < 0 ? '-' : '';
  return `${sign}${Math.abs(pct).toFixed(2)}%`;
}

export function formatVolumeCompact(volume: number, region: MarketRegion): string {
  if (!Number.isFinite(volume) || volume <= 0) return '—';
  if (region === 'TW') {
    // Taiwan equities commonly report in lots (張 = 1,000 shares)
    const lots = volume / 1000;
    if (lots >= 10000) return `${(lots / 10000).toFixed(1)}萬張`;
    if (lots >= 1) return `${Math.round(lots).toLocaleString('en-US')}張`;
    return `${volume.toLocaleString('en-US')}股`;
  }
  if (volume >= 1_000_000_000) return `${(volume / 1_000_000_000).toFixed(2)}B`;
  if (volume >= 1_000_000) return `${(volume / 1_000_000).toFixed(2)}M`;
  if (volume >= 1_000) return `${(volume / 1_000).toFixed(1)}K`;
  return String(volume);
}
