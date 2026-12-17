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
  windDirectionDeg: number | null;
  beaufort: string;
  windGust: number | null;
  windGustBeaufort: string | null;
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

export interface DetectedLocation {
  county: string;
  township: string;
  lat: number;
  lon: number;
  source: string;
  note: string;
}

export interface SunTimes {
  sunrise: string;
  sunset: string;
}

/** Convert wind speed in m/s to Beaufort scale integer (0..12), matching CWA thresholds. */
export function beaufortScaleFromMs(ms: number): number {
  if (!Number.isFinite(ms) || ms < 0.3) return 0;
  if (ms < 1.6) return 1;
  if (ms < 3.4) return 2;
  if (ms < 5.5) return 3;
  if (ms < 8.0) return 4;
  if (ms < 10.8) return 5;
  if (ms < 13.9) return 6;
  if (ms < 17.2) return 7;
  if (ms < 20.8) return 8;
  if (ms < 24.5) return 9;
  if (ms < 28.5) return 10;
  if (ms < 32.7) return 11;
  return 12;
}

function formatMinutesHHMM(totalMins: number): string {
  const wrapped = ((Math.round(totalMins) % 1440) + 1440) % 1440;
  const hh = Math.floor(wrapped / 60);
  const mm = wrapped % 60;
  return `${String(hh).padStart(2, '0')}:${String(mm).padStart(2, '0')}`;
}

/**
 * NOAA solar equation for local sunrise & sunset at given latitude/longitude (default UTC+8 Taiwan).
 * Accurate within ~1 minute across Taiwan without any network calls.
 */
export function computeSunTimes(
  lat: number,
  lon: number,
  date: Date = new Date(),
  tzOffsetHours = 8,
): SunTimes {
  const startOfYear = new Date(date.getFullYear(), 0, 0);
  const dayOfYear = Math.floor((date.getTime() - startOfYear.getTime()) / 86_400_000);
  const rad = Math.PI / 180;
  const gamma = ((2 * Math.PI) / 365) * (dayOfYear - 1);

  const eqTime =
    229.18 *
    (0.000075 +
      0.001868 * Math.cos(gamma) -
      0.032077 * Math.sin(gamma) -
      0.014615 * Math.cos(2 * gamma) -
      0.040849 * Math.sin(2 * gamma));

  const decl =
    0.006918 -
    0.399912 * Math.cos(gamma) +
    0.070257 * Math.sin(gamma) -
    0.006758 * Math.cos(2 * gamma) +
    0.000907 * Math.sin(2 * gamma) -
    0.002697 * Math.cos(3 * gamma) +
    0.00148 * Math.sin(3 * gamma);

  const zenith = 90.833 * rad;
  const latRad = lat * rad;
  const cosHa =
    Math.cos(zenith) / (Math.cos(latRad) * Math.cos(decl)) - Math.tan(latRad) * Math.tan(decl);
  const haDeg = Math.acos(Math.max(-1, Math.min(1, cosHa))) / rad;

  const solarNoonMins = 720 - 4 * lon - eqTime + tzOffsetHours * 60;
  return {
    sunrise: formatMinutesHHMM(solarNoonMins - haDeg * 4),
    sunset: formatMinutesHHMM(solarNoonMins + haDeg * 4),
  };
}
