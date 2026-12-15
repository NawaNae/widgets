import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type TownshipInfo,
  type WeatherBundle,
} from './types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const SETTINGS_LS_KEY = 'tww_settings_v1';

// Rich realistic fallback dataset used ONLY when previewing directly in a plain browser (Visual QA / Vite dev)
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
        '黃色燈號：注意！在戶外請小心路樹、不堅固建築或定置物被強風吹落之碎片；戶外工作者請注意安全；加強牢固戶外物品；行車減速慢行。',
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
      temp: 18.4,
      feelsLike: 17.2,
      humidity: 78,
      windSpeed: 3.6,
      windDirection: '東北風',
      beaufort: '3級',
      rainProb: 10,
      weather: '晴時多雲',
      weatherCode: '02',
      comfort: '稍有寒意',
      uvIndex: 5,
      uvLevel: '中量級',
      highTemp: 22,
      lowTemp: 15,
      obsStation: '新竹 (0.9km)',
      obsTime: '01:50',
      isLiveObs: true,
    },
    hourly: [
      { time: '2026-12-16T03:00:00+08:00', label: '現在', temp: 18, feelsLike: 17, rainProb: 10, humidity: 78, windSpeed: 3.6, windDirection: '東北風', weather: '晴時多雲', weatherCode: '02' },
      { time: '2026-12-16T06:00:00+08:00', label: '06:00', temp: 16, feelsLike: 15, rainProb: 10, humidity: 82, windSpeed: 3.2, windDirection: '東北風', weather: '晴', weatherCode: '01' },
      { time: '2026-12-16T09:00:00+08:00', label: '09:00', temp: 19, feelsLike: 19, rainProb: 0, humidity: 70, windSpeed: 4.1, windDirection: '東北風', weather: '晴', weatherCode: '01' },
      { time: '2026-12-16T12:00:00+08:00', label: '12:00', temp: 22, feelsLike: 22, rainProb: 0, humidity: 62, windSpeed: 4.8, windDirection: '東北風', weather: '晴時多雲', weatherCode: '02' },
      { time: '2026-12-16T15:00:00+08:00', label: '15:00', temp: 21, feelsLike: 20, rainProb: 20, humidity: 66, windSpeed: 5.0, windDirection: '東北風', weather: '多雲', weatherCode: '04' },
      { time: '2026-12-16T18:00:00+08:00', label: '18:00', temp: 18, feelsLike: 17, rainProb: 30, humidity: 75, windSpeed: 4.2, windDirection: '東北風', weather: '多雲短暫雨', weatherCode: '08' },
      { time: '2026-12-16T21:00:00+08:00', label: '21:00', temp: 17, feelsLike: 16, rainProb: 20, humidity: 80, windSpeed: 3.5, windDirection: '東北風', weather: '多雲', weatherCode: '04' },
      { time: '2026-12-17T00:00:00+08:00', label: '00:00', temp: 16, feelsLike: 15, rainProb: 10, humidity: 84, windSpeed: 3.0, windDirection: '偏北風', weather: '晴時多雲', weatherCode: '02' },
    ],
    daily: [
      { date: '2026-12-16', dayLabel: '今天', tempMin: 15, tempMax: 22, rainProb: 20, humidity: 74, uvIndex: 5, uvLevel: '中量級', dayWeather: '晴時多雲', dayCode: '02', nightWeather: '多雲', nightCode: '04', windDirection: '東北風', windSpeed: 4.2 },
      { date: '2026-12-17', dayLabel: '明天', tempMin: 16, tempMax: 23, rainProb: 10, humidity: 70, uvIndex: 6, uvLevel: '高量級', dayWeather: '晴', dayCode: '01', nightWeather: '晴時多雲', nightCode: '02', windDirection: '東北風', windSpeed: 3.5 },
      { date: '2026-12-18', dayLabel: '週五 12/18', tempMin: 17, tempMax: 24, rainProb: 20, humidity: 72, uvIndex: 5, uvLevel: '中量級', dayWeather: '多雲時晴', dayCode: '03', nightWeather: '多雲', nightCode: '04', windDirection: '東北風', windSpeed: 3.8 },
      { date: '2026-12-19', dayLabel: '週六 12/19', tempMin: 15, tempMax: 20, rainProb: 60, humidity: 84, uvIndex: 3, uvLevel: '中量級', dayWeather: '陰短暫雨', dayCode: '11', nightWeather: '陰短暫雨', nightCode: '11', windDirection: '東北風', windSpeed: 5.4 },
      { date: '2026-12-20', dayLabel: '週日 12/20', tempMin: 13, tempMax: 18, rainProb: 40, humidity: 80, uvIndex: 3, uvLevel: '中量級', dayWeather: '多雲短暫雨', dayCode: '08', nightWeather: '多雲', nightCode: '04', windDirection: '偏北風', windSpeed: 5.8 },
      { date: '2026-12-21', dayLabel: '週一 12/21', tempMin: 14, tempMax: 20, rainProb: 10, humidity: 68, uvIndex: 5, uvLevel: '中量級', dayWeather: '晴時多雲', dayCode: '02', nightWeather: '晴', nightCode: '01', windDirection: '東北風', windSpeed: 3.6 },
      { date: '2026-12-22', dayLabel: '週二 12/22', tempMin: 16, tempMax: 23, rainProb: 10, humidity: 66, uvIndex: 6, uvLevel: '高量級', dayWeather: '晴', dayCode: '01', nightWeather: '晴時多雲', nightCode: '02', windDirection: '偏東風', windSpeed: 2.9 },
    ],
    aqi: {
      siteName: '新竹',
      county: '新竹市',
      aqi: 34,
      status: '良好',
      pollutant: '',
      pm25: 9,
      pm10: 18,
      o3: 31,
      distanceKm: 0.7,
      publishTime: '2026/12/16 01:00:00',
      url: 'https://airtw.moenv.gov.tw/',
    },
    alerts: matchedAlerts,
    allActiveAlerts: matchedAlerts,
    updatedAt: '01:55',
    sourceNote: '氣象署鄉鎮預報 + 即時測站 + 環境部 AQI',
  };
}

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

export async function getSettings(): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    try {
      const raw = localStorage.getItem(SETTINGS_LS_KEY);
      return raw ? { ...DEFAULT_SETTINGS, ...JSON.parse(raw) } : { ...DEFAULT_SETTINGS };
    } catch {
      return { ...DEFAULT_SETTINGS };
    }
  }
  return invoke<AppSettings>('get_settings');
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  if (!isTauriRuntime()) {
    localStorage.setItem(SETTINGS_LS_KEY, JSON.stringify(settings));
    return;
  }
  return invoke<void>('save_settings', { settings });
}

export async function setAlwaysOnTop(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('set_always_on_top', { enabled });
}

export async function setAutostart(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('set_autostart', { enabled });
}

export async function applyThemeEffect(theme: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('apply_theme_effect', { theme });
}

export async function hideToTray(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('hide_to_tray');
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, '_blank', 'noopener,noreferrer');
    return;
  }
  return invoke<void>('open_external_url', { url });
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

export async function listenTrayEvents(
  onRefresh: () => void,
  onTogglePin: () => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const u1 = await listen('tray-refresh', () => onRefresh());
  const u2 = await listen('tray-toggle-pin', () => onTogglePin());
  return () => {
    u1();
    u2();
  };
}
