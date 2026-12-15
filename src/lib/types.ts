export type ThemeId =
  | 'win11-acrylic'
  | 'macos-vibrancy'
  | 'win7-aero'
  | 'minimal-light'
  | 'minimal-dark';

export interface TownshipInfo {
  county: string;
  township: string;
  geocode: string;
  lat: number;
  lon: number;
}

export interface CurrentWeather {
  temp: number;
  feelsLike: number;
  humidity: number;
  windSpeed: number;
  windDirection: string;
  beaufort: string;
  rainProb: number;
  weather: string;
  weatherCode: string;
  comfort: string;
  uvIndex: number | null;
  uvLevel: string | null;
  highTemp: number;
  lowTemp: number;
  obsStation: string | null;
  obsTime: string | null;
  isLiveObs: boolean;
}

export interface HourlyPoint {
  time: string;
  label: string;
  temp: number;
  feelsLike: number;
  rainProb: number;
  humidity: number;
  windSpeed: number;
  windDirection: string;
  weather: string;
  weatherCode: string;
}

export interface DailyPoint {
  date: string;
  dayLabel: string;
  tempMin: number;
  tempMax: number;
  rainProb: number;
  humidity: number;
  uvIndex: number | null;
  uvLevel: string | null;
  dayWeather: string;
  dayCode: string;
  nightWeather: string;
  nightCode: string;
  windDirection: string;
  windSpeed: number;
}

export interface AqiInfo {
  siteName: string;
  county: string;
  aqi: number;
  status: string;
  pollutant: string;
  pm25: number | null;
  pm10: number | null;
  o3: number | null;
  distanceKm: number;
  publishTime: string;
  url: string;
}

export interface WeatherAlert {
  id: string;
  event: string;
  headline: string;
  severity: 'yellow' | 'orange' | 'red' | 'info';
  severityLabel: string;
  description: string;
  instruction: string;
  effective: string;
  expires: string;
  affectedAreas: string[];
  matchedReason: string | null;
  webUrl: string;
  source: string;
}

export interface WeatherBundle {
  location: TownshipInfo;
  current: CurrentWeather;
  hourly: HourlyPoint[];
  daily: DailyPoint[];
  aqi: AqiInfo | null;
  alerts: WeatherAlert[];
  allActiveAlerts: WeatherAlert[];
  updatedAt: string;
  sourceNote: string;
}

export interface AppSettings {
  county: string;
  township: string;
  theme: ThemeId;
  alwaysOnTop: boolean;
  autostart: boolean;
  closeToTray: boolean;
  widgetScale: number;
  fontScale: number;
  glassOpacity: number;
  refreshMinutes: number;
  useLiveObs: boolean;
  showExtraMetrics: boolean;
  moenvApiKey: string;
  cwaApiKey: string;
}

export const DEFAULT_SETTINGS: AppSettings = {
  county: '新竹市',
  township: '東區',
  theme: 'win11-acrylic',
  alwaysOnTop: false,
  autostart: false,
  closeToTray: true,
  widgetScale: 1.0,
  fontScale: 1.0,
  glassOpacity: 0.78,
  refreshMinutes: 15,
  useLiveObs: true,
  showExtraMetrics: true,
  moenvApiKey: '',
  cwaApiKey: '',
};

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
