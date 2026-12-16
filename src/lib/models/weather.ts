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
