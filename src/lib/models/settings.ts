export type ThemeId =
  | 'win11-acrylic'
  | 'macos-vibrancy'
  | 'win7-aero'
  | 'minimal-light'
  | 'minimal-dark';

export type CornerStyle = 'rounded' | 'square';
export type BackdropMode = 'acrylic' | 'pure-glass' | 'transparent-glow';
export type ClockStyle =
  | 'analog-realistic'
  | 'analog-glass'
  | 'digital-electronic'
  | 'digital-minimal';

export interface GlobalSettings {
  theme: ThemeId;
  backdropMode: BackdropMode;
  cornerStyle: CornerStyle;
  glassOpacity: number;
  glowColor: string;
  glowStrength: number;
  widgetScale: number;
  fontScale: number;
  alwaysOnTop: boolean;
  autostart: boolean;
  closeToTray: boolean;
  hideFromTaskbar: boolean;
}

export interface AppearanceOverrides {
  enabled: boolean;
  theme?: ThemeId | null;
  backdropMode?: BackdropMode | null;
  cornerStyle?: CornerStyle | null;
  glassOpacity?: number | null;
  glowColor?: string | null;
  glowStrength?: number | null;
  widgetScale?: number | null;
  fontScale?: number | null;
  alwaysOnTop?: boolean | null;
}

export interface ResolvedAppearance {
  theme: ThemeId;
  backdropMode: BackdropMode;
  cornerStyle: CornerStyle;
  glassOpacity: number;
  glowColor: string;
  glowStrength: number;
  widgetScale: number;
  fontScale: number;
  alwaysOnTop: boolean;
  hideFromTaskbar: boolean;
}

export interface WeatherWidgetConfig {
  county: string;
  township: string;
  refreshMinutes: number;
  useLiveObs: boolean;
  showExtraMetrics: boolean;
  showHourlyChart: boolean;
  moenvApiKey: string;
  cwaApiKey: string;
  overrides: AppearanceOverrides;
}

export interface CalendarWidgetConfig {
  weekStartSunday: boolean;
  showRocYear: boolean;
  showHolidayPanel: boolean;
  overrides: AppearanceOverrides;
}

export interface ClockWidgetConfig {
  style: ClockStyle;
  timeFormat: string;
  dateFormat: string;
  showSeconds: boolean;
  showDate: boolean;
  smoothSweep: boolean;
  dialNumerals: 'arabic' | 'roman' | 'minimal';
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
  overrides: AppearanceOverrides;
}

export interface SuiteConfig {
  schemaVersion: number;
  global: GlobalSettings;
  weather: WeatherWidgetConfig;
  calendar: CalendarWidgetConfig;
  clock: ClockWidgetConfig;
  openWidgets: string[];
  widgetOverrides: Record<string, AppearanceOverrides>;
}

export interface WindowEffectState {
  nativeCornerRadiusPx: number | null;
  supportsNativeRound: boolean;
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

export const DEFAULT_GLOBAL_SETTINGS: GlobalSettings = {
  theme: 'win11-acrylic',
  backdropMode: 'acrylic',
  cornerStyle: 'rounded',
  glassOpacity: 0.78,
  glowColor: '#60cdff',
  glowStrength: 0.75,
  widgetScale: 1.0,
  fontScale: 1.0,
  alwaysOnTop: false,
  autostart: false,
  closeToTray: true,
  hideFromTaskbar: true,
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
  showHourlyChart: false,
  moenvApiKey: '',
  cwaApiKey: '',
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_CALENDAR_CONFIG: CalendarWidgetConfig = {
  weekStartSunday: true,
  showRocYear: true,
  showHolidayPanel: true,
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_CLOCK_CONFIG: ClockWidgetConfig = {
  style: 'analog-glass',
  timeFormat: 'HH:mm:ss',
  dateFormat: 'yyyy/MM/dd dddd',
  showSeconds: true,
  showDate: true,
  smoothSweep: true,
  dialNumerals: 'arabic',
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
  overrides: { ...DEFAULT_OVERRIDES },
};

export const DEFAULT_SUITE_CONFIG: SuiteConfig = {
  schemaVersion: 3,
  global: { ...DEFAULT_GLOBAL_SETTINGS },
  weather: { ...DEFAULT_WEATHER_CONFIG, overrides: { ...DEFAULT_OVERRIDES } },
  calendar: { ...DEFAULT_CALENDAR_CONFIG, overrides: { ...DEFAULT_OVERRIDES } },
  clock: { ...DEFAULT_CLOCK_CONFIG, overrides: { ...DEFAULT_OVERRIDES } },
  openWidgets: ['weather'],
  widgetOverrides: {},
};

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
      glowColor: global.glowColor,
      glowStrength: global.glowStrength,
      widgetScale: global.widgetScale,
      fontScale: global.fontScale,
      alwaysOnTop: global.alwaysOnTop,
      hideFromTaskbar: global.hideFromTaskbar,
    };
  }
  return {
    theme: overrides.theme ?? global.theme,
    backdropMode: overrides.backdropMode ?? global.backdropMode,
    cornerStyle: overrides.cornerStyle ?? global.cornerStyle,
    glassOpacity: overrides.glassOpacity ?? global.glassOpacity,
    glowColor: overrides.glowColor ?? global.glowColor,
    glowStrength: overrides.glowStrength ?? global.glowStrength,
    widgetScale: overrides.widgetScale ?? global.widgetScale,
    fontScale: overrides.fontScale ?? global.fontScale,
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
