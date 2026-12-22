import type {
  CalendarReminder,
  CalendarSubscription,
  QuickCalendarProvider,
} from './calendar';
import { DEFAULT_MARKET_CONFIG, type MarketWidgetConfig } from './market';

export type ThemeId =
  | 'win11-acrylic'
  | 'macos-vibrancy'
  | 'win7-aero'
  | 'minimal-light'
  | 'minimal-dark';

export type CornerStyle = 'rounded' | 'square';
export type BackdropMode = 'acrylic' | 'pure-glass' | 'transparent-glow';
export type HoverFadeScope = 'single' | 'all';
export type ClockStyle =
  | 'analog-realistic'
  | 'analog-glass'
  | 'digital-electronic'
  | 'digital-minimal';

export type AlarmRepeatMode = 'once' | 'daily' | 'weekdays' | 'weekends' | 'custom';
export type AmPmStyle = 'en' | 'zh';

export interface UpdateSettings {
  autoCheck: boolean;
  checkIntervalHours: number;
  autoUpdate: boolean;
  includePrerelease: boolean;
  syncPushedDefaults: boolean;
  githubRepo: string;
  lastCheckedAt?: string | null;
  skippedVersion?: string | null;
}

export interface CatalogPalettePreset {
  id: string;
  name: string;
  glassBgColor: string | null;
  accentPrimary: string | null;
  accentSecondary: string | null;
}

export interface ConfigBackupInfo {
  filename: string;
  createdAt: string;
  reason: string;
  sizeBytes: number;
}

export type ImportSettingsMode = 'all' | 'appearance-only';
export type ResetSettingsSection = 'appearance' | 'weather' | 'calendar' | 'clock' | 'market' | 'all';

export interface ConfigStorageStatus {
  configDir: string;
  userSettingsPath: string;
  schemaVersion: number;
  appVersion: string;
  customFieldCount: number;
  customizedSections: string[];
  backups: ConfigBackupInfo[];
  defaultsPushVersion: string;
  defaultsPushSource: string;
  defaultsPushSyncedAt: string | null;
  extraPalettes: CatalogPalettePreset[];
  lastMigrationNote: string | null;
}

export interface GlobalSettings {
  theme: ThemeId;
  backdropMode: BackdropMode;
  cornerStyle: CornerStyle;
  glassOpacity: number;
  glassBgColor?: string | null;
  accentPrimary?: string | null;
  accentSecondary?: string | null;
  glowColor: string;
  glowStrength: number;
  widgetScale: number;
  fontScale: number;
  hoverFadeEnabled: boolean;
  hoverFadeOpacity: number;
  hoverFadeScope: HoverFadeScope;
  alwaysOnTop: boolean;
  autostart: boolean;
  closeToTray: boolean;
  hideFromTaskbar: boolean;
  update: UpdateSettings;
}

export interface AppearanceOverrides {
  enabled: boolean;
  theme?: ThemeId | null;
  backdropMode?: BackdropMode | null;
  cornerStyle?: CornerStyle | null;
  glassOpacity?: number | null;
  glassBgColor?: string | null;
  accentPrimary?: string | null;
  accentSecondary?: string | null;
  glowColor?: string | null;
  glowStrength?: number | null;
  widgetScale?: number | null;
  fontScale?: number | null;
  hoverFadeEnabled?: boolean | null;
  hoverFadeOpacity?: number | null;
  alwaysOnTop?: boolean | null;
}

export interface ResolvedAppearance {
  theme: ThemeId;
  backdropMode: BackdropMode;
  cornerStyle: CornerStyle;
  glassOpacity: number;
  glassBgColor: string | null;
  accentPrimary: string | null;
  accentSecondary: string | null;
  glowColor: string;
  glowStrength: number;
  widgetScale: number;
  fontScale: number;
  hoverFadeEnabled: boolean;
  hoverFadeOpacity: number;
  alwaysOnTop: boolean;
  hideFromTaskbar: boolean;
}

export type WeatherMetricId =
  | 'rain'
  | 'humidity'
  | 'wind'
  | 'uv'
  | 'sunrise'
  | 'sunset'
  | 'feelsLike';

export const DEFAULT_VISIBLE_WEATHER_METRICS: WeatherMetricId[] = [
  'rain',
  'humidity',
  'wind',
  'uv',
];

export type TempBarColorMode = 'temperature' | 'monochrome';

export interface WeatherWidgetConfig {
  county: string;
  township: string;
  refreshMinutes: number;
  useLiveObs: boolean;
  showExtraMetrics: boolean;
  visibleMetrics: WeatherMetricId[];
  showForecast: boolean;
  showHourlyChart: boolean;
  tempBarColorMode: TempBarColorMode;
  moenvApiKey: string;
  cwaApiKey: string;
  overrides: AppearanceOverrides;
}

export interface CalendarWidgetConfig {
  weekStartSunday: boolean;
  showRocYear: boolean;
  showHolidayPanel: boolean;
  showSolarTerms: boolean;
  reminders: CalendarReminder[];
  subscriptions: CalendarSubscription[];
  quickCalendarProvider: QuickCalendarProvider;
  notifySyncedEvents: boolean;
  overrides: AppearanceOverrides;
}

export interface AlarmItem {
  id: string;
  label: string;
  hour: number;
  minute: number;
  enabled: boolean;
  repeatMode: AlarmRepeatMode;
  /** 0 = Sun, 1 = Mon, ..., 6 = Sat */
  customDays: number[];
  skipTaiwanHolidays: boolean;
  includeMakeupWorkdays: boolean;
  snoozeMinutes: number;
  soundEnabled: boolean;
}

export interface CountdownItem {
  id: string;
  label: string;
  durationSecs: number;
}

export interface StopwatchItem {
  id: string;
  label: string;
}

export interface ClockWidgetConfig {
  style: ClockStyle;
  use24Hour: boolean;
  showAmPm: boolean;
  amPmStyle: AmPmStyle;
  timeFormat: string;
  dateFormat: string;
  showSeconds: boolean;
  showDate: boolean;
  showSolarTerm: boolean;
  showSolarTermPeriod: boolean;
  smoothSweep: boolean;
  dialNumerals: 'arabic' | 'roman' | 'minimal';
  hideAnalogFrame: boolean;
  useCustomElectronicColor: boolean;
  electronicColor: string;
  fontFamily: string;
  fontSize: number;
  fontBold: boolean;
  fontItalic: boolean;
  useCustomTextColor: boolean;
  textColor: string;
  textOpacity: number;
  useCustomBgColor: boolean;
  bgColor: string;
  bgOpacity: number;
  shadowEnabled: boolean;
  shadowColor: string;
  shadowBlur: number;
  shadowDepth: number;
  shadowAngle: number;
  lockPosition: boolean;
  clickThrough: boolean;
  alarms: AlarmItem[];
  timers: CountdownItem[];
  stopwatches: StopwatchItem[];
  overrides: AppearanceOverrides;
}

export interface SuiteConfig {
  schemaVersion: number;
  global: GlobalSettings;
  weather: WeatherWidgetConfig;
  calendar: CalendarWidgetConfig;
  clock: ClockWidgetConfig;
  market: MarketWidgetConfig;
  openWidgets: string[];
  widgetOverrides: Record<string, AppearanceOverrides>;
}

export interface WindowEffectState {
  nativeCornerRadiusPx: number | null;
  supportsNativeRound: boolean;
  supportsNativeBlur?: boolean;
}

export interface InteractiveRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface WidgetDescriptor {
  id: string;
  windowLabel: string;
  title: string;
  description: string;
  defaultWidth: number;
  defaultHeight: number;
  implemented: boolean;
}

export const DEFAULT_UPDATE_SETTINGS: UpdateSettings = {
  autoCheck: true,
  checkIntervalHours: 24,
  autoUpdate: false,
  includePrerelease: false,
  syncPushedDefaults: true,
  githubRepo: 'NawaNae/widgets',
  lastCheckedAt: null,
  skippedVersion: null,
};

export const DEFAULT_GLOBAL_SETTINGS: GlobalSettings = {
  theme: 'win11-acrylic',
  backdropMode: 'acrylic',
  cornerStyle: 'rounded',
  glassOpacity: 0.78,
  glassBgColor: null,
  accentPrimary: null,
  accentSecondary: null,
  glowColor: '#60cdff',
  glowStrength: 0.75,
  widgetScale: 1.0,
  fontScale: 1.0,
  hoverFadeEnabled: false,
  hoverFadeOpacity: 0.18,
  hoverFadeScope: 'single',
  alwaysOnTop: false,
  autostart: false,
  closeToTray: true,
  hideFromTaskbar: true,
  update: { ...DEFAULT_UPDATE_SETTINGS },
};

export const DEFAULT_OVERRIDES: AppearanceOverrides = {
  enabled: false,
};

export const DEFAULT_WEATHER_CONFIG: WeatherWidgetConfig = {
  county: '新竹市',
  township: '東區',
  refreshMinutes: 15,
  useLiveObs: true,
  showExtraMetrics: true,
  visibleMetrics: [...DEFAULT_VISIBLE_WEATHER_METRICS],
  showForecast: true,
  showHourlyChart: false,
  tempBarColorMode: 'temperature',
  moenvApiKey: '',
  cwaApiKey: '',
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_CALENDAR_CONFIG: CalendarWidgetConfig = {
  weekStartSunday: true,
  showRocYear: true,
  showHolidayPanel: true,
  showSolarTerms: false,
  reminders: [],
  subscriptions: [],
  quickCalendarProvider: 'google',
  notifySyncedEvents: false,
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_CLOCK_CONFIG: ClockWidgetConfig = {
  style: 'analog-glass',
  use24Hour: true,
  showAmPm: true,
  amPmStyle: 'en',
  timeFormat: 'HH:mm:ss',
  dateFormat: 'yyyy/MM/dd dddd',
  showSeconds: true,
  showDate: true,
  showSolarTerm: false,
  showSolarTermPeriod: false,
  smoothSweep: true,
  dialNumerals: 'arabic',
  hideAnalogFrame: true,
  useCustomElectronicColor: false,
  electronicColor: '#38f2b8',
  fontFamily: 'system',
  fontSize: 48,
  fontBold: false,
  fontItalic: false,
  useCustomTextColor: false,
  textColor: '#ffffff',
  textOpacity: 1.0,
  useCustomBgColor: false,
  bgColor: '#141a24',
  bgOpacity: 0.45,
  shadowEnabled: true,
  shadowColor: '#000000',
  shadowBlur: 12,
  shadowDepth: 3,
  shadowAngle: 135,
  lockPosition: false,
  clickThrough: false,
  alarms: [],
  timers: [
    { id: 'timer-5m', label: '休息 5 分鐘', durationSecs: 300 },
    { id: 'timer-25m', label: '番茄鐘', durationSecs: 1500 },
  ],
  stopwatches: [{ id: 'sw-1', label: '碼表 1' }],
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_SUITE_CONFIG: SuiteConfig = {
  schemaVersion: 5,
  global: { ...DEFAULT_GLOBAL_SETTINGS, update: { ...DEFAULT_UPDATE_SETTINGS } },
  weather: { ...DEFAULT_WEATHER_CONFIG, overrides: { ...DEFAULT_OVERRIDES } },
  calendar: {
    ...DEFAULT_CALENDAR_CONFIG,
    reminders: [],
    subscriptions: [],
    overrides: { ...DEFAULT_OVERRIDES },
  },
  clock: {
    ...DEFAULT_CLOCK_CONFIG,
    alarms: [],
    timers: DEFAULT_CLOCK_CONFIG.timers.map((t) => ({ ...t })),
    stopwatches: DEFAULT_CLOCK_CONFIG.stopwatches.map((s) => ({ ...s })),
    overrides: { ...DEFAULT_OVERRIDES },
  },
  market: {
    ...DEFAULT_MARKET_CONFIG,
    indices: DEFAULT_MARKET_CONFIG.indices.map((i) => ({ ...i })),
    watchlist: DEFAULT_MARKET_CONFIG.watchlist.map((w) => ({ ...w })),
    visibleMas: [...DEFAULT_MARKET_CONFIG.visibleMas],
    pinnedTickers: [],
    overrides: { ...DEFAULT_OVERRIDES },
  },
  openWidgets: ['weather'],
  widgetOverrides: {},
};

function cleanHex(v?: string | null): string | null {
  if (!v) return null;
  const t = v.trim();
  return t.length > 0 ? t : null;
}

export function resolveAppearance(
  global: GlobalSettings,
  overrides?: AppearanceOverrides,
): ResolvedAppearance {
  if (!overrides || !overrides.enabled) {
    return {
      theme: global.theme,
      backdropMode: global.backdropMode,
      cornerStyle: global.cornerStyle,
      glassOpacity: global.glassOpacity,
      glassBgColor: cleanHex(global.glassBgColor),
      accentPrimary: cleanHex(global.accentPrimary),
      accentSecondary: cleanHex(global.accentSecondary),
      glowColor: global.glowColor,
      glowStrength: global.glowStrength,
      widgetScale: global.widgetScale,
      fontScale: global.fontScale,
      hoverFadeEnabled: global.hoverFadeEnabled ?? false,
      hoverFadeOpacity: global.hoverFadeOpacity ?? 0.18,
      alwaysOnTop: global.alwaysOnTop,
      hideFromTaskbar: global.hideFromTaskbar,
    };
  }
  return {
    theme: overrides.theme ?? global.theme,
    backdropMode: overrides.backdropMode ?? global.backdropMode,
    cornerStyle: overrides.cornerStyle ?? global.cornerStyle,
    glassOpacity: overrides.glassOpacity ?? global.glassOpacity,
    glassBgColor: cleanHex(overrides.glassBgColor) ?? cleanHex(global.glassBgColor),
    accentPrimary: cleanHex(overrides.accentPrimary) ?? cleanHex(global.accentPrimary),
    accentSecondary: cleanHex(overrides.accentSecondary) ?? cleanHex(global.accentSecondary),
    glowColor: overrides.glowColor ?? global.glowColor,
    glowStrength: overrides.glowStrength ?? global.glowStrength,
    widgetScale: overrides.widgetScale ?? global.widgetScale,
    fontScale: overrides.fontScale ?? global.fontScale,
    hoverFadeEnabled: overrides.hoverFadeEnabled ?? global.hoverFadeEnabled ?? false,
    hoverFadeOpacity: overrides.hoverFadeOpacity ?? global.hoverFadeOpacity ?? 0.18,
    alwaysOnTop: overrides.alwaysOnTop ?? global.alwaysOnTop,
    hideFromTaskbar: global.hideFromTaskbar,
  };
}

export interface ThemeMeta {
  id: ThemeId;
  name: string;
  subtitle: string;
  swatchBg: string;
  swatchAccent: string;
  swatchText: string;
}

export const THEMES: ThemeMeta[] = [
  {
    id: 'win11-acrylic',
    name: 'Win 11 亞克力',
    subtitle: '微軟流暢霧面玻璃',
    swatchBg: 'linear-gradient(135deg, #1b2434 0%, #243347 100%)',
    swatchAccent: '#60CDFF',
    swatchText: '#F3F6FA',
  },
  {
    id: 'macos-vibrancy',
    name: 'macOS 半透明',
    subtitle: '蘋果高通透毛玻璃',
    swatchBg: 'linear-gradient(135deg, #1f283d 0%, #304261 100%)',
    swatchAccent: '#5AC8FA',
    swatchText: '#FFFFFF',
  },
  {
    id: 'win7-aero',
    name: 'Win 7 Aero',
    subtitle: '經典晶透玻璃光澤',
    swatchBg: 'linear-gradient(145deg, #27588c 0%, #153152 55%, #1d446f 100%)',
    swatchAccent: '#8CD7FF',
    swatchText: '#FFFFFF',
  },
  {
    id: 'minimal-light',
    name: '極簡純白',
    subtitle: '高對比清爽紙感',
    swatchBg: 'linear-gradient(135deg, #FFFFFF 0%, #F1F3F6 100%)',
    swatchAccent: '#18181B',
    swatchText: '#111318',
  },
  {
    id: 'minimal-dark',
    name: '極簡純黑',
    subtitle: 'OLED 深邃高對比',
    swatchBg: 'linear-gradient(135deg, #0D0E12 0%, #191C22 100%)',
    swatchAccent: '#E4E7EC',
    swatchText: '#F5F7FA',
  },
];
