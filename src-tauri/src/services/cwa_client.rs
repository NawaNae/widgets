use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset, NaiveDateTime, TimeZone, Utc};
use quick_xml::events::Event;
use quick_xml::Reader;
use reqwest::Client;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::models::{CurrentWeather, DailyPoint, HourlyPoint, TownshipInfo, WeatherAlert};
use crate::services::alert_matcher::{match_alert_to_location, AlertAreaEntry, TargetLocation};
use crate::services::taiwan_geo::{find_county_dataset, haversine_km, normalize_tw};

const CWA_S3_BASE: &str = "https://cwaopendata.s3.ap-northeast-1.amazonaws.com";
const NCDR_ATOM_FEED: &str = "https://alerts.ncdr.nat.gov.tw/JSONAtomFeed.ashx";

struct CacheEntry<T> {
    fetched_at: Instant,
    data: T,
}

#[derive(Default)]
struct CwaCache {
    forecasts: HashMap<String, CacheEntry<Value>>,
    observations: Option<CacheEntry<Vec<ObsStation>>>,
    alerts: Option<CacheEntry<Vec<ParsedCapAlert>>>,
}

#[derive(Debug, Clone)]
struct ObsStation {
    name: String,
    lat: f64,
    lon: f64,
    temp: f64,
    humidity: Option<i32>,
    wind_speed: Option<f64>,
    wind_dir_deg: Option<f64>,
    wind_gust: Option<f64>,
    weather: Option<String>,
    obs_time: String,
}

#[derive(Debug, Clone)]
struct CapInfoTier {
    event: String,
    headline: String,
    severity: String,
    severity_label: String,
    description: String,
    instruction: String,
    effective: String,
    expires: String,
    web_url: String,
    areas: Vec<AlertAreaEntry>,
}

#[derive(Debug, Clone)]
struct ParsedCapAlert {
    id: String,
    event: String,
    headline: String,
    source: String,
    tiers: Vec<CapInfoTier>,
}

#[derive(Clone)]
pub struct CwaClient {
    http: Client,
    cache: Arc<RwLock<CwaCache>>,
}

impl CwaClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            cache: Arc::new(RwLock::new(CwaCache::default())),
        }
    }

    pub async fn clear_cache(&self) {
        let mut guard = self.cache.write().await;
        guard.forecasts.clear();
        guard.observations = None;
        guard.alerts = None;
    }

    async fn fetch_dataset(&self, code: &str) -> Result<Value, String> {
        {
            let guard = self.cache.read().await;
            if let Some(entry) = guard.forecasts.get(code) {
                if entry.fetched_at.elapsed() < Duration::from_secs(20 * 60) {
                    return Ok(entry.data.clone());
                }
            }
        }

        let url = format!("{}/Forecast/F-D0047-{}.json", CWA_S3_BASE, code);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("CWA forecast request failed ({}): {}", code, e))?;
        if !resp.status().is_success() {
            return Err(format!("CWA forecast HTTP {} ({})", resp.status(), code));
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("CWA forecast JSON parse failed: {}", e))?;

        let mut guard = self.cache.write().await;
        guard.forecasts.insert(
            code.to_string(),
            CacheEntry {
                fetched_at: Instant::now(),
                data: val.clone(),
            },
        );
        Ok(val)
    }

    pub async fn list_townships(&self, county: &str) -> Result<Vec<TownshipInfo>, String> {
        let ds = find_county_dataset(county)
            .ok_or_else(|| format!("找不到縣市資料集: {}", county))?;
        let val = self.fetch_dataset(ds.code_3d).await?;
        let locs = extract_locations(&val)?;
        let mut out = Vec::with_capacity(locs.len());
        for loc in locs {
            let name = loc
                .get("LocationName")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let geocode = loc
                .get("Geocode")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let lat = parse_f64(loc.get("Latitude")).unwrap_or(24.8);
            let lon = parse_f64(loc.get("Longitude")).unwrap_or(121.0);
            if !name.is_empty() {
                out.push(TownshipInfo {
                    county: ds.name.to_string(),
                    township: name,
                    geocode,
                    lat,
                    lon,
                });
            }
        }
        Ok(out)
    }

    pub async fn fetch_township_weather(
        &self,
        county: &str,
        township: &str,
        use_live_obs: bool,
    ) -> Result<(TownshipInfo, CurrentWeather, Vec<HourlyPoint>, Vec<DailyPoint>), String> {
        let ds = find_county_dataset(county)
            .ok_or_else(|| format!("找不到縣市: {}", county))?;
        let norm_town = normalize_tw(township);

        let (res_3d, res_7d, obs_res) = tokio::join!(
            self.fetch_dataset(ds.code_3d),
            self.fetch_dataset(ds.code_7d),
            async {
                if use_live_obs {
                    self.fetch_observations().await.ok()
                } else {
                    None
                }
            }
        );

        let val_3d = res_3d?;
        let val_7d = res_7d?;

        let locs_3d = extract_locations(&val_3d)?;
        let loc_3d = locs_3d
            .iter()
            .find(|l| {
                l.get("LocationName")
                    .and_then(|v| v.as_str())
                    .map(normalize_tw)
                    .as_deref()
                    == Some(norm_town.as_str())
            })
            .or_else(|| locs_3d.first())
            .ok_or_else(|| format!("找不到鄉鎮預報: {} {}", ds.name, township))?;

        let actual_township = loc_3d
            .get("LocationName")
            .and_then(|v| v.as_str())
            .unwrap_or(township)
            .to_string();
        let geocode = loc_3d
            .get("Geocode")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let lat = parse_f64(loc_3d.get("Latitude")).unwrap_or(24.807);
        let lon = parse_f64(loc_3d.get("Longitude")).unwrap_or(120.965);

        let location = TownshipInfo {
            county: ds.name.to_string(),
            township: actual_township.clone(),
            geocode,
            lat,
            lon,
        };

        let hourly = parse_hourly_3d(loc_3d);

        let locs_7d = extract_locations(&val_7d)?;
        let loc_7d = locs_7d
            .iter()
            .find(|l| {
                l.get("LocationName")
                    .and_then(|v| v.as_str())
                    .map(normalize_tw)
                    .as_deref()
                    == Some(normalize_tw(&actual_township).as_str())
            })
            .or_else(|| locs_7d.first())
            .ok_or_else(|| "找不到7日預報".to_string())?;

        let daily = parse_daily_7d(loc_7d);

        let first_h = hourly.first();
        let first_d = daily.first();
        let fallback_wind_dir = first_h
            .map(|h| h.wind_direction.clone())
            .unwrap_or_else(|| "偏北風".to_string());

        let mut current = CurrentWeather {
            temp: first_h.map(|h| h.temp).unwrap_or(22.0),
            feels_like: first_h.map(|h| h.feels_like).unwrap_or(22.0),
            humidity: first_h.map(|h| h.humidity).unwrap_or(70),
            wind_speed: first_h.map(|h| h.wind_speed).unwrap_or(2.0),
            wind_direction_deg: deg_from_wind_dir_text(&fallback_wind_dir),
            wind_direction: fallback_wind_dir,
            beaufort: beaufort_from_ms(first_h.map(|h| h.wind_speed).unwrap_or(2.0)),
            wind_gust: None,
            wind_gust_beaufort: None,
            rain_prob: first_h.map(|h| h.rain_prob).unwrap_or(0),
            weather: first_h
                .map(|h| h.weather.clone())
                .unwrap_or_else(|| "多雲".to_string()),
            weather_code: first_h
                .map(|h| h.weather_code.clone())
                .unwrap_or_else(|| "04".to_string()),
            comfort: extract_current_comfort(loc_3d).unwrap_or_else(|| "舒適".to_string()),
            uv_index: first_d.and_then(|d| d.uv_index),
            uv_level: first_d.and_then(|d| d.uv_level.clone()),
            high_temp: first_d.map(|d| d.temp_max).unwrap_or_else(|| {
                hourly
                    .iter()
                    .take(8)
                    .map(|h| h.temp)
                    .fold(f64::MIN, f64::max)
            }),
            low_temp: first_d.map(|d| d.temp_min).unwrap_or_else(|| {
                hourly
                    .iter()
                    .take(8)
                    .map(|h| h.temp)
                    .fold(f64::MAX, f64::min)
            }),
            obs_station: None,
            obs_time: None,
            is_live_obs: false,
        };

        // Blend nearest live CWA station observation if within 18 km
        if let Some(stations) = obs_res {
            if let Some((best, dist)) = stations
                .iter()
                .map(|s| (s, haversine_km(lat, lon, s.lat, s.lon)))
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            {
                if dist <= 18.0 && best.temp > -30.0 && best.temp < 55.0 {
                    current.temp = (best.temp * 10.0).round() / 10.0;
                    if let Some(rh) = best.humidity {
                        if (0..=100).contains(&rh) {
                            current.humidity = rh;
                        }
                    }
                    if let Some(ws) = best.wind_speed {
                        if (0.0..80.0).contains(&ws) {
                            current.wind_speed = (ws * 10.0).round() / 10.0;
                            current.beaufort = beaufort_from_ms(ws);
                        }
                    }
                    if let Some(deg) = best.wind_dir_deg {
                        if (0.0..=360.0).contains(&deg) {
                            current.wind_direction_deg = Some(deg);
                            current.wind_direction = wind_dir_from_deg(deg).to_string();
                        }
                    }
                    if let Some(gust) = best.wind_gust {
                        current.wind_gust = Some((gust * 10.0).round() / 10.0);
                        current.wind_gust_beaufort = Some(beaufort_from_ms(gust));
                    }
                    if let Some(w) = &best.weather {
                        if !w.is_empty() && w != "-99" && w != "X" {
                            current.weather = w.clone();
                        }
                    }
                    current.obs_station = Some(format!("{} ({:.1}km)", best.name, dist));
                    current.obs_time = Some(format_short_time(&best.obs_time));
                    current.is_live_obs = true;
                }
            }

            // Smart gust fallback: automated O-A0001 stations often report PeakGustSpeed = -99,
            // so supplement from the nearest manned O-A0003 station with valid gust within 25 km.
            if current.wind_gust.is_none() {
                if let Some((gust_station, dist)) = stations
                    .iter()
                    .filter(|s| s.wind_gust.is_some())
                    .map(|s| (s, haversine_km(lat, lon, s.lat, s.lon)))
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                {
                    if dist <= 25.0 {
                        if let Some(gust) = gust_station.wind_gust {
                            current.wind_gust = Some((gust * 10.0).round() / 10.0);
                            current.wind_gust_beaufort = Some(beaufort_from_ms(gust));
                        }
                    }
                }
            }
        }

        Ok((location, current, hourly, daily))
    }

    async fn fetch_observations(&self) -> Result<Vec<ObsStation>, String> {
        {
            let guard = self.cache.read().await;
            if let Some(entry) = &guard.observations {
                if entry.fetched_at.elapsed() < Duration::from_secs(8 * 60) {
                    return Ok(entry.data.clone());
                }
            }
        }

        let (r3, r1) = tokio::join!(
            self.http
                .get(format!("{}/Observation/O-A0003-001.json", CWA_S3_BASE))
                .send(),
            self.http
                .get(format!("{}/Observation/O-A0001-001.json", CWA_S3_BASE))
                .send(),
        );

        let mut stations = Vec::new();
        for resp_res in [r3, r1] {
            if let Ok(resp) = resp_res {
                if resp.status().is_success() {
                    if let Ok(val) = resp.json::<Value>().await {
                        parse_obs_stations(&val, &mut stations);
                    }
                }
            }
        }

        if !stations.is_empty() {
            let mut guard = self.cache.write().await;
            guard.observations = Some(CacheEntry {
                fetched_at: Instant::now(),
                data: stations.clone(),
            });
        }
        Ok(stations)
    }

    pub async fn fetch_alerts(
        &self,
        location: &TownshipInfo,
    ) -> Result<(Vec<WeatherAlert>, Vec<WeatherAlert>), String> {
        let raw_alerts = self.fetch_all_active_cap_alerts().await?;

        let target = TargetLocation {
            county: location.county.clone(),
            township: location.township.clone(),
            geocode: location.geocode.clone(),
        };

        let mut matched = Vec::new();
        let mut all_active = Vec::new();

        for raw in raw_alerts {
            if let Some(alert) = build_weather_alert_for_location(&raw, &target) {
                if alert.matched_reason.is_some() {
                    matched.push(alert.clone());
                }
                all_active.push(alert);
            }
        }

        Ok((matched, all_active))
    }

    async fn fetch_all_active_cap_alerts(&self) -> Result<Vec<ParsedCapAlert>, String> {
        {
            let guard = self.cache.read().await;
            if let Some(entry) = &guard.alerts {
                if entry.fetched_at.elapsed() < Duration::from_secs(5 * 60) {
                    return Ok(entry.data.clone());
                }
            }
        }

        let now = Utc::now();
        let mut parsed_alerts: Vec<ParsedCapAlert> = Vec::new();
        let mut seen_event_keys: HashSet<String> = HashSet::new();

        if let Ok(resp) = self.http.get(NCDR_ATOM_FEED).send().await {
            if resp.status().is_success() {
                if let Ok(feed) = resp.json::<Value>().await {
                    let entries = match feed.get("entry") {
                        Some(Value::Array(arr)) => arr.clone(),
                        Some(obj @ Value::Object(_)) => vec![obj.clone()],
                        _ => vec![],
                    };

                    let mut cap_urls: Vec<String> = Vec::new();
                    let mut seen_titles: HashSet<String> = HashSet::new();
                    for entry in &entries {
                        let author = entry
                            .get("author")
                            .and_then(|a| a.get("name"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        if !author.contains("氣象署") && !author.contains("氣象局") {
                            continue;
                        }
                        let title = entry
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let href = entry
                            .get("link")
                            .and_then(|l| l.get("@href"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        if href.is_empty() || !href.ends_with(".cap") {
                            continue;
                        }
                        let key = if title.contains("雷雨") || title.contains("災防") {
                            href.clone()
                        } else {
                            title.clone()
                        };
                        if seen_titles.insert(key) {
                            cap_urls.push(href);
                            if cap_urls.len() >= 12 {
                                break;
                            }
                        }
                    }

                    let mut handles = Vec::with_capacity(cap_urls.len());
                    for url in cap_urls {
                        let client = self.http.clone();
                        handles.push(tokio::spawn(async move {
                            match client.get(&url).send().await {
                                Ok(r) if r.status().is_success() => r.text().await.ok(),
                                _ => None,
                            }
                        }));
                    }

                    for handle in handles {
                        if let Ok(Some(xml)) = handle.await {
                            if let Some(cap) = parse_cap_xml(&xml, now) {
                                seen_event_keys.insert(normalize_event_key(&cap.event));
                                seen_event_keys.insert(normalize_event_key(&cap.headline));
                                parsed_alerts.push(cap);
                            }
                        }
                    }
                }
            }
        }

        if let Ok(resp) = self
            .http
            .get(format!("{}/Warning/W-C0033-002.json", CWA_S3_BASE))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    for fallback in parse_w_c0033_002(&val, now) {
                        let k1 = normalize_event_key(&fallback.event);
                        let k2 = normalize_event_key(&fallback.headline);
                        if !seen_event_keys.contains(&k1) && !seen_event_keys.contains(&k2) {
                            parsed_alerts.push(fallback);
                        }
                    }
                }
            }
        }

        let mut guard = self.cache.write().await;
        guard.alerts = Some(CacheEntry {
            fetched_at: Instant::now(),
            data: parsed_alerts.clone(),
        });
        Ok(parsed_alerts)
    }
}

fn extract_locations(val: &Value) -> Result<&Vec<Value>, String> {
    val.pointer("/cwaopendata/Dataset/Locations/Location")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "CWA JSON 格式異常：缺少 Locations/Location".to_string())
}

fn parse_f64(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    if let Some(f) = v.as_f64() {
        return Some(f);
    }
    let s = v.as_str()?.trim();
    if s.is_empty() || s == "-" || s == "-99" || s == "-99.0" {
        return None;
    }
    s.parse::<f64>().ok()
}

fn parse_i32(val: Option<&Value>) -> Option<i32> {
    parse_f64(val).map(|f| f.round() as i32)
}

fn element_map(loc: &Value) -> HashMap<String, &Vec<Value>> {
    let mut map = HashMap::new();
    if let Some(arr) = loc.get("WeatherElement").and_then(|v| v.as_array()) {
        for el in arr {
            if let (Some(name), Some(times)) = (
                el.get("ElementName").and_then(|v| v.as_str()),
                el.get("Time").and_then(|v| v.as_array()),
            ) {
                map.insert(name.to_string(), times);
            }
        }
    }
    map
}

fn extract_current_comfort(loc: &Value) -> Option<String> {
    let map = element_map(loc);
    let times = map.get("舒適度指數")?;
    let now = Utc::now();
    let best = find_closest_time_entry(times, now)?;
    best.pointer("/ElementValue/ComfortIndexDescription")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn parse_hourly_3d(loc: &Value) -> Vec<HourlyPoint> {
    let map = element_map(loc);
    let Some(wx_times) = map.get("天氣現象") else {
        return vec![];
    };
    let temp_times = map.get("溫度").copied();
    let feels_times = map.get("體感溫度").copied();
    let rh_times = map.get("相對濕度").copied();
    let pop_times = map.get("3小時降雨機率").copied();
    let ws_times = map.get("風速").copied();
    let wd_times = map.get("風向").copied();

    let now = Utc::now();
    let mut points = Vec::new();

    for slot in *wx_times {
        let start_str = slot
            .get("StartTime")
            .or_else(|| slot.get("DataTime"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let end_str = slot
            .get("EndTime")
            .and_then(|v| v.as_str())
            .unwrap_or(start_str);

        if let Some(end_dt) = parse_iso_dt(end_str) {
            if end_dt < now {
                continue;
            }
        }

        let slot_dt = parse_iso_dt(start_str).unwrap_or(now);
        let weather = slot
            .pointer("/ElementValue/Weather")
            .and_then(|v| v.as_str())
            .unwrap_or("多雲")
            .to_string();
        let weather_code = slot
            .pointer("/ElementValue/WeatherCode")
            .and_then(|v| v.as_str())
            .unwrap_or("04")
            .to_string();

        let temp = temp_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| parse_f64(e.pointer("/ElementValue/Temperature")))
            .unwrap_or(22.0);
        let feels_like = feels_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| parse_f64(e.pointer("/ElementValue/ApparentTemperature")))
            .unwrap_or(temp);
        let humidity = rh_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| parse_i32(e.pointer("/ElementValue/RelativeHumidity")))
            .unwrap_or(70);
        let rain_prob = pop_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| parse_i32(e.pointer("/ElementValue/ProbabilityOfPrecipitation")))
            .unwrap_or(0);
        let wind_speed = ws_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| parse_f64(e.pointer("/ElementValue/WindSpeed")))
            .unwrap_or(2.0);
        let wind_direction = wd_times
            .and_then(|t| find_closest_time_entry(t, slot_dt))
            .and_then(|e| {
                e.pointer("/ElementValue/WindDirection")
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("偏北風")
            .to_string();

        points.push(HourlyPoint {
            time: start_str.to_string(),
            label: format_hour_label(start_str, points.is_empty()),
            temp,
            feels_like,
            rain_prob,
            humidity,
            wind_speed,
            wind_direction,
            weather,
            weather_code,
        });

        if points.len() >= 16 {
            break;
        }
    }

    points
}

fn parse_daily_7d(loc: &Value) -> Vec<DailyPoint> {
    let map = element_map(loc);
    let Some(wx_times) = map.get("天氣現象") else {
        return vec![];
    };
    let max_t = map.get("最高溫度").copied();
    let min_t = map.get("最低溫度").copied();
    let pop_t = map.get("12小時降雨機率").copied();
    let rh_t = map.get("平均相對濕度").copied();
    let uv_t = map.get("紫外線指數").copied();
    let ws_t = map.get("風速").copied();
    let wd_t = map.get("風向").copied();

    let mut order: Vec<String> = Vec::new();
    let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();

    for (idx, slot) in wx_times.iter().enumerate() {
        let start = slot
            .get("StartTime")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if start.len() < 10 {
            continue;
        }
        let date_key = start[..10].to_string();
        if !buckets.contains_key(&date_key) {
            order.push(date_key.clone());
        }
        buckets.entry(date_key).or_default().push(idx);
    }

    let mut days = Vec::new();
    for (day_idx, date_key) in order.into_iter().take(7).enumerate() {
        let indices = &buckets[&date_key];
        let mut t_max = f64::MIN;
        let mut t_min = f64::MAX;
        let mut max_pop = 0_i32;
        let mut rh_sum = 0_i32;
        let mut rh_cnt = 0_i32;
        let mut day_weather = String::new();
        let mut day_code = String::new();
        let mut night_weather = String::new();
        let mut night_code = String::new();
        let mut wind_dir = String::from("偏北風");
        let mut wind_spd = 2.0_f64;

        for &i in indices {
            let slot = &wx_times[i];
            let start = slot
                .get("StartTime")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let hour: u32 = start.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(6);
            let w = slot
                .pointer("/ElementValue/Weather")
                .and_then(|v| v.as_str())
                .unwrap_or("多雲")
                .to_string();
            let c = slot
                .pointer("/ElementValue/WeatherCode")
                .and_then(|v| v.as_str())
                .unwrap_or("04")
                .to_string();

            if (6..18).contains(&hour) {
                day_weather = w.clone();
                day_code = c.clone();
            } else {
                night_weather = w.clone();
                night_code = c.clone();
            }

            if let Some(v) = max_t
                .and_then(|a| a.get(i))
                .and_then(|e| parse_f64(e.pointer("/ElementValue/MaxTemperature")))
            {
                t_max = t_max.max(v);
            }
            if let Some(v) = min_t
                .and_then(|a| a.get(i))
                .and_then(|e| parse_f64(e.pointer("/ElementValue/MinTemperature")))
            {
                t_min = t_min.min(v);
            }
            if let Some(v) = pop_t
                .and_then(|a| a.get(i))
                .and_then(|e| parse_i32(e.pointer("/ElementValue/ProbabilityOfPrecipitation")))
            {
                max_pop = max_pop.max(v);
            }
            if let Some(v) = rh_t
                .and_then(|a| a.get(i))
                .and_then(|e| parse_i32(e.pointer("/ElementValue/RelativeHumidity")))
            {
                rh_sum += v;
                rh_cnt += 1;
            }
            if let Some(v) = ws_t
                .and_then(|a| a.get(i))
                .and_then(|e| parse_f64(e.pointer("/ElementValue/WindSpeed")))
            {
                wind_spd = v;
            }
            if let Some(v) = wd_t
                .and_then(|a| a.get(i))
                .and_then(|e| e.pointer("/ElementValue/WindDirection").and_then(|x| x.as_str()))
            {
                wind_dir = v.to_string();
            }
        }

        if day_weather.is_empty() {
            day_weather = night_weather.clone();
            day_code = night_code.clone();
        }
        if night_weather.is_empty() {
            night_weather = day_weather.clone();
            night_code = day_code.clone();
        }
        if t_max == f64::MIN {
            t_max = 24.0;
        }
        if t_min == f64::MAX {
            t_min = 18.0;
        }

        let (uv_index, uv_level) = uv_t
            .and_then(|arr| {
                arr.iter().find(|e| {
                    e.get("StartTime")
                        .and_then(|v| v.as_str())
                        .map(|s| s.starts_with(&date_key))
                        .unwrap_or(false)
                })
            })
            .map(|e| {
                (
                    parse_i32(e.pointer("/ElementValue/UVIndex")),
                    e.pointer("/ElementValue/UVExposureLevel")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                )
            })
            .unwrap_or((None, None));

        days.push(DailyPoint {
            date: date_key.clone(),
            day_label: format_day_label(&date_key, day_idx),
            temp_min: t_min,
            temp_max: t_max,
            rain_prob: max_pop,
            humidity: if rh_cnt > 0 { rh_sum / rh_cnt } else { 72 },
            uv_index,
            uv_level,
            day_weather,
            day_code,
            night_weather,
            night_code,
            wind_direction: wind_dir,
            wind_speed: wind_spd,
        });
    }

    days
}

fn parse_obs_stations(val: &Value, out: &mut Vec<ObsStation>) {
    let Some(arr) = val
        .pointer("/cwaopendata/dataset/Station")
        .and_then(|v| v.as_array())
    else {
        return;
    };
    for st in arr {
        let name = st
            .get("StationName")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let obs_time = st
            .pointer("/ObsTime/DateTime")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let coords = st
            .pointer("/GeoInfo/Coordinates")
            .and_then(|v| v.as_array());
        let wgs84 = coords.and_then(|cs| {
            cs.iter()
                .find(|c| c.get("CoordinateName").and_then(|v| v.as_str()) == Some("WGS84"))
                .or_else(|| cs.last())
        });
        let (Some(lat), Some(lon)) = (
            wgs84.and_then(|c| parse_f64(c.get("StationLatitude"))),
            wgs84.and_then(|c| parse_f64(c.get("StationLongitude"))),
        ) else {
            continue;
        };
        let Some(temp) = parse_f64(st.pointer("/WeatherElement/AirTemperature")) else {
            continue;
        };
        if temp <= -50.0 {
            continue;
        }
        let humidity = parse_i32(st.pointer("/WeatherElement/RelativeHumidity"));
        let wind_speed = parse_f64(st.pointer("/WeatherElement/WindSpeed"));
        let wind_dir_deg = parse_f64(st.pointer("/WeatherElement/WindDirection"));
        let wind_gust = parse_f64(st.pointer("/WeatherElement/GustInfo/PeakGustSpeed"))
            .filter(|&g| g > 0.0 && g < 120.0);
        let weather = st
            .pointer("/WeatherElement/Weather")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        out.push(ObsStation {
            name,
            lat,
            lon,
            temp,
            humidity,
            wind_speed,
            wind_dir_deg,
            wind_gust,
            weather,
            obs_time,
        });
    }
}

#[derive(Default)]
struct RawCapInfo {
    language: String,
    event: String,
    headline: String,
    severity: String,
    severity_param: String,
    description: String,
    instruction: String,
    effective: String,
    expires: String,
    web_url: String,
    areas: Vec<AlertAreaEntry>,
}

fn severity_rank(tier: &str) -> u8 {
    match tier {
        "red" => 0,
        "orange" => 1,
        "yellow" => 2,
        _ => 3,
    }
}

fn build_weather_alert_for_location(
    raw: &ParsedCapAlert,
    target: &TargetLocation,
) -> Option<WeatherAlert> {
    let primary = raw.tiers.first()?;
    let mut matched_tier: Option<(&CapInfoTier, String)> = None;
    for tier in &raw.tiers {
        if let Some(reason) = match_alert_to_location(target, &tier.areas) {
            matched_tier = Some((tier, reason));
            break;
        }
    }

    let (chosen, matched_reason) = match matched_tier {
        Some((tier, reason)) => (tier, Some(reason)),
        None => (primary, None),
    };

    let all_areas: Vec<AlertAreaEntry> = raw
        .tiers
        .iter()
        .flat_map(|t| t.areas.iter().cloned())
        .collect();

    Some(WeatherAlert {
        id: raw.id.clone(),
        event: chosen.event.clone(),
        headline: chosen.headline.clone(),
        severity: chosen.severity.clone(),
        severity_label: chosen.severity_label.clone(),
        description: chosen.description.clone(),
        instruction: chosen.instruction.clone(),
        effective: chosen.effective.clone(),
        expires: chosen.expires.clone(),
        affected_areas: summarize_area_names(&all_areas),
        matched_reason,
        web_url: chosen.web_url.clone(),
        source: raw.source.clone(),
    })
}

fn parse_cap_xml(xml: &str, now: DateTime<Utc>) -> Option<ParsedCapAlert> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<String> = Vec::new();
    let mut id = String::new();
    let mut msg_type = String::new();

    let mut raw_infos: Vec<RawCapInfo> = Vec::new();
    let mut cur_info: Option<RawCapInfo> = None;
    let mut cur_area: Option<AlertAreaEntry> = None;
    let mut cur_param_name = String::new();

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if tag == "info" {
                    cur_info = Some(RawCapInfo::default());
                } else if tag == "area" && cur_info.is_some() {
                    cur_area = Some(AlertAreaEntry {
                        area_desc: String::new(),
                        geocodes: Vec::new(),
                    });
                } else if tag == "parameter" && cur_info.is_some() {
                    cur_param_name.clear();
                }
                stack.push(tag);
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if tag == "area" {
                    if let (Some(info), Some(a)) = (&mut cur_info, cur_area.take()) {
                        info.areas.push(a);
                    }
                } else if tag == "info" {
                    if let Some(info) = cur_info.take() {
                        raw_infos.push(info);
                    }
                }
                stack.pop();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().ok()?.to_string();
                if text.is_empty() {
                    continue;
                }
                let parent = stack.last().map(|s| s.as_str()).unwrap_or("");
                let grand = stack
                    .len()
                    .checked_sub(2)
                    .and_then(|i| stack.get(i))
                    .map(|s| s.as_str())
                    .unwrap_or("");

                if grand == "alert" {
                    match parent {
                        "identifier" => id = text,
                        "msgType" => msg_type = text,
                        _ => {}
                    }
                } else if let Some(info) = &mut cur_info {
                    match (grand, parent) {
                        ("info", "language") => info.language = text,
                        ("info", "event") => info.event.push_str(&text),
                        ("info", "headline") => info.headline.push_str(&text),
                        ("info", "severity") => info.severity = text,
                        ("info", "description") => info.description.push_str(&text),
                        ("info", "instruction") => info.instruction.push_str(&text),
                        ("info", "effective") => info.effective = text,
                        ("info", "expires") => info.expires = text,
                        ("info", "web") => info.web_url = text,
                        ("parameter", "valueName") => cur_param_name = text,
                        ("parameter", "value") => {
                            if cur_param_name == "severity_level" {
                                info.severity_param = text;
                            }
                        }
                        ("area", "areaDesc") => {
                            if let Some(a) = &mut cur_area {
                                a.area_desc.push_str(&text);
                            }
                        }
                        ("geocode", "value") => {
                            if let Some(a) = &mut cur_area {
                                a.geocodes.push(text);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }

    if msg_type.eq_ignore_ascii_case("Cancel") {
        return None;
    }

    let has_zh = raw_infos
        .iter()
        .any(|i| i.language.is_empty() || i.language.to_ascii_lowercase().starts_with("zh"));

    let mut tiers: Vec<CapInfoTier> = Vec::new();
    for info in raw_infos {
        if has_zh && !info.language.is_empty() && !info.language.to_ascii_lowercase().starts_with("zh")
        {
            continue;
        }
        if let Some(exp_dt) = parse_iso_dt(&info.expires) {
            if exp_dt < now {
                continue;
            }
        }
        if info.event.is_empty() && info.headline.is_empty() {
            continue;
        }

        let (sev_tier, sev_label) = classify_severity(
            &info.severity,
            &info.severity_param,
            &info.headline,
            &info.event,
        );
        let final_url = if info.web_url.is_empty() {
            "https://www.cwa.gov.tw/V8/C/P/Warning/FIFOWS.html".to_string()
        } else {
            info.web_url
        };

        tiers.push(CapInfoTier {
            event: if info.event.is_empty() {
                info.headline.clone()
            } else {
                info.event
            },
            headline: if info.headline.is_empty() {
                "氣象警特報".to_string()
            } else {
                info.headline
            },
            severity: sev_tier,
            severity_label: sev_label,
            description: info.description,
            instruction: info.instruction,
            effective: format_alert_time(&info.effective),
            expires: format_alert_time(&info.expires),
            web_url: final_url,
            areas: info.areas,
        });
    }

    if tiers.is_empty() {
        return None;
    }

    tiers.sort_by_key(|t| severity_rank(&t.severity));

    Some(ParsedCapAlert {
        id,
        event: tiers[0].event.clone(),
        headline: tiers[0].headline.clone(),
        source: "中央氣象署 CAP".to_string(),
        tiers,
    })
}

fn parse_w_c0033_002(val: &Value, now: DateTime<Utc>) -> Vec<ParsedCapAlert> {
    let mut out = Vec::new();
    let Some(ds) = val.pointer("/cwaopendata/dataset") else {
        return out;
    };
    let end_str = ds
        .pointer("/datasetInfo/validTime/endTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if let Some(exp_dt) = parse_iso_dt(end_str) {
        if exp_dt < now {
            return out;
        }
    }
    let start_str = ds
        .pointer("/datasetInfo/validTime/startTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let title = ds
        .pointer("/datasetInfo/datasetDescription")
        .and_then(|v| v.as_str())
        .unwrap_or("天氣特報")
        .to_string();
    let content = ds
        .pointer("/contents/content/contentText")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let id = val
        .pointer("/cwaopendata/identifier")
        .and_then(|v| v.as_str())
        .unwrap_or("CWA-W-C0033-002")
        .to_string();

    let hazards_val = ds.pointer("/hazardConditions/hazards/hazard");
    let hazard_list: Vec<&Value> = match hazards_val {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(obj @ Value::Object(_)) => vec![obj],
        _ => vec![],
    };

    for h in hazard_list {
        let phenomena = h
            .pointer("/info/phenomena")
            .and_then(|v| v.as_str())
            .unwrap_or(&title);
        let significance = h
            .pointer("/info/significance")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let headline = format!("{}{}", phenomena, significance);
        let loc_val = h.pointer("/info/affectedAreas/location");
        let locs: Vec<&Value> = match loc_val {
            Some(Value::Array(a)) => a.iter().collect(),
            Some(obj @ Value::Object(_)) => vec![obj],
            _ => vec![],
        };
        let areas: Vec<AlertAreaEntry> = locs
            .into_iter()
            .filter_map(|l| {
                l.get("locationName")
                    .and_then(|v| v.as_str())
                    .map(|n| AlertAreaEntry {
                        area_desc: n.to_string(),
                        geocodes: vec![],
                    })
            })
            .collect();
        if areas.is_empty() {
            continue;
        }
        let (sev_tier, sev_label) = classify_severity("", "", &headline, phenomena);
        out.push(ParsedCapAlert {
            id: format!("{}-{}", id, phenomena),
            event: phenomena.to_string(),
            headline: headline.clone(),
            source: "中央氣象署 W-C0033".to_string(),
            tiers: vec![CapInfoTier {
                event: phenomena.to_string(),
                headline,
                severity: sev_tier,
                severity_label: sev_label,
                description: content.clone(),
                instruction: String::new(),
                effective: format_alert_time(start_str),
                expires: format_alert_time(end_str),
                web_url: "https://www.cwa.gov.tw/V8/C/P/Warning/FIFOWS.html".to_string(),
                areas,
            }],
        });
    }
    out
}

fn classify_severity(cap_sev: &str, param: &str, headline: &str, event: &str) -> (String, String) {
    let combined = format!("{} {} {}", param, headline, event);
    if combined.contains("紅色")
        || combined.contains("超大豪雨")
        || combined.contains("陸上颱風警報")
        || combined.contains("非常寒冷")
        || cap_sev.eq_ignore_ascii_case("Extreme")
    {
        return (
            "red".to_string(),
            if !param.is_empty() {
                param.to_string()
            } else {
                "紅色警戒".to_string()
            },
        );
    }
    if combined.contains("橙色")
        || combined.contains("大豪雨")
        || combined.contains("豪雨")
        || combined.contains("颱風")
        || combined.contains("大雷雨")
        || cap_sev.eq_ignore_ascii_case("Severe")
    {
        return (
            "orange".to_string(),
            if !param.is_empty() {
                param.to_string()
            } else {
                "橙色警戒".to_string()
            },
        );
    }
    if combined.contains("黃色")
        || combined.contains("大雨")
        || combined.contains("強風")
        || combined.contains("濃霧")
        || combined.contains("低溫")
        || combined.contains("高溫")
        || cap_sev.eq_ignore_ascii_case("Moderate")
    {
        return (
            "yellow".to_string(),
            if !param.is_empty() {
                param.to_string()
            } else {
                "黃色注意".to_string()
            },
        );
    }
    ("info".to_string(), "氣象特報".to_string())
}

fn summarize_area_names(areas: &[AlertAreaEntry]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut res = Vec::new();
    for a in areas {
        let name = a.area_desc.trim();
        if !name.is_empty() && seen.insert(name.to_string()) {
            res.push(name.to_string());
        }
    }
    res
}

fn normalize_event_key(s: &str) -> String {
    if s.contains("強風") {
        return "強風".to_string();
    }
    if s.contains("豪雨") || s.contains("大雨") {
        return "雨量".to_string();
    }
    if s.contains("低溫") {
        return "低溫".to_string();
    }
    if s.contains("高溫") {
        return "高溫".to_string();
    }
    if s.contains("濃霧") {
        return "濃霧".to_string();
    }
    if s.contains("颱風") {
        return "颱風".to_string();
    }
    s.trim().to_string()
}

fn find_closest_time_entry(times: &[Value], target: DateTime<Utc>) -> Option<&Value> {
    times.iter().min_by_key(|entry| {
        let ts = entry
            .get("DataTime")
            .or_else(|| entry.get("StartTime"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        parse_iso_dt(ts)
            .map(|dt| (dt.timestamp() - target.timestamp()).abs())
            .unwrap_or(i64::MAX)
    })
}

fn parse_iso_dt(s: &str) -> Option<DateTime<Utc>> {
    if s.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    let tw = FixedOffset::east_opt(8 * 3600)?;
    if let Ok(ndt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return tw
            .from_local_datetime(&ndt)
            .single()
            .map(|d| d.with_timezone(&Utc));
    }
    None
}

fn format_hour_label(iso: &str, is_first: bool) -> String {
    if is_first {
        return "現在".to_string();
    }
    if iso.len() >= 16 {
        return iso[11..16].to_string();
    }
    iso.to_string()
}

fn format_short_time(iso: &str) -> String {
    if iso.len() >= 16 {
        return iso[11..16].to_string();
    }
    iso.to_string()
}

fn format_alert_time(iso: &str) -> String {
    if iso.len() >= 16 {
        return format!("{} {}", &iso[5..10].replace('-', "/"), &iso[11..16]);
    }
    iso.to_string()
}

fn format_day_label(date_key: &str, idx: usize) -> String {
    if idx == 0 {
        return "今天".to_string();
    }
    if idx == 1 {
        return "明天".to_string();
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(date_key, "%Y-%m-%d") {
        use chrono::Datelike;
        let wd = match d.weekday() {
            chrono::Weekday::Mon => "週一",
            chrono::Weekday::Tue => "週二",
            chrono::Weekday::Wed => "週三",
            chrono::Weekday::Thu => "週四",
            chrono::Weekday::Fri => "週五",
            chrono::Weekday::Sat => "週六",
            chrono::Weekday::Sun => "週日",
        };
        return format!("{} {}/{}", wd, d.month(), d.day());
    }
    date_key.to_string()
}

fn beaufort_from_ms(ms: f64) -> String {
    let scale = match ms {
        x if x < 0.3 => 0,
        x if x < 1.6 => 1,
        x if x < 3.4 => 2,
        x if x < 5.5 => 3,
        x if x < 8.0 => 4,
        x if x < 10.8 => 5,
        x if x < 13.9 => 6,
        x if x < 17.2 => 7,
        x if x < 20.8 => 8,
        x if x < 24.5 => 9,
        x if x < 28.5 => 10,
        x if x < 32.7 => 11,
        _ => 12,
    };
    format!("{}級", scale)
}

fn wind_dir_from_deg(deg: f64) -> &'static str {
    const DIRS: [&str; 8] = [
        "北風",
        "東北風",
        "東風",
        "東南風",
        "南風",
        "西南風",
        "西風",
        "西北風",
    ];
    let idx = (((deg + 22.5) % 360.0) / 45.0).floor() as usize % 8;
    DIRS[idx]
}

fn deg_from_wind_dir_text(dir: &str) -> Option<f64> {
    if dir.contains("東北") {
        Some(45.0)
    } else if dir.contains("東南") {
        Some(135.0)
    } else if dir.contains("西南") {
        Some(225.0)
    } else if dir.contains("西北") {
        Some(315.0)
    } else if dir.contains('北') {
        Some(0.0)
    } else if dir.contains('東') {
        Some(90.0)
    } else if dir.contains('南') {
        Some(180.0)
    } else if dir.contains('西') {
        Some(270.0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cap_xml_matches_secondary_info_tiers_with_tier_severity() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<alert xmlns="urn:oasis:names:tc:emergency:cap:1.2">
  <identifier>CWA-Weather_cold-surge_202612241539001</identifier>
  <msgType>Alert</msgType>
  <info>
    <language>zh-TW</language>
    <event>低溫</event>
    <severity>Severe</severity>
    <effective>2026-12-24T15:35:00+08:00</effective>
    <expires>2026-12-27T00:00:00+08:00</expires>
    <headline>低溫特報</headline>
    <description>寒流南下</description>
    <parameter><valueName>severity_level</valueName><value>低溫橙色燈號1</value></parameter>
    <area><areaDesc>新竹縣關西鎮</areaDesc><geocode><valueName>Taiwan_Geocode_103</valueName><value>1000404</value></geocode></area>
  </info>
  <info>
    <language>zh-TW</language>
    <event>低溫</event>
    <severity>Severe</severity>
    <effective>2026-12-24T15:35:00+08:00</effective>
    <expires>2026-12-27T00:00:00+08:00</expires>
    <headline>低溫特報</headline>
    <description>寒流南下</description>
    <parameter><valueName>severity_level</valueName><value>低溫橙色燈號2</value></parameter>
    <area><areaDesc>新竹市東區</areaDesc><geocode><valueName>Taiwan_Geocode_103</valueName><value>1001801</value></geocode></area>
  </info>
  <info>
    <language>zh-TW</language>
    <event>低溫</event>
    <severity>Moderate</severity>
    <effective>2026-12-24T15:35:00+08:00</effective>
    <expires>2026-12-27T00:00:00+08:00</expires>
    <headline>低溫特報</headline>
    <description>寒流南下</description>
    <parameter><valueName>severity_level</valueName><value>低溫黃色燈號</value></parameter>
    <area><areaDesc>彰化縣彰化市</areaDesc><geocode><valueName>Taiwan_Geocode_103</valueName><value>1000701</value></geocode></area>
  </info>
  <info>
    <language>en-US</language>
    <event>Cold Surge</event>
    <severity>Severe</severity>
    <expires>2026-12-27T00:00:00+08:00</expires>
    <headline>Cold Surge Advisory</headline>
    <area><areaDesc>East District</areaDesc><geocode><valueName>Taiwan_Geocode_103</valueName><value>1001801</value></geocode></area>
  </info>
</alert>"#;

        let now = parse_iso_dt("2026-12-24T22:00:00+08:00").expect("valid time");
        let parsed = parse_cap_xml(xml, now).expect("should parse cap");
        assert_eq!(parsed.tiers.len(), 3);

        let hsinchu_east = TargetLocation {
            county: "新竹市".to_string(),
            township: "東區".to_string(),
            geocode: "10018010".to_string(),
        };
        let alert_hc =
            build_weather_alert_for_location(&parsed, &hsinchu_east).expect("alert exists");
        assert!(alert_hc.matched_reason.is_some());
        assert_eq!(alert_hc.severity, "orange");
        assert_eq!(alert_hc.severity_label, "低溫橙色燈號2");
        assert_eq!(alert_hc.affected_areas.len(), 3);

        let changhua = TargetLocation {
            county: "彰化縣".to_string(),
            township: "彰化市".to_string(),
            geocode: "10007010".to_string(),
        };
        let alert_ch = build_weather_alert_for_location(&parsed, &changhua).expect("alert exists");
        assert!(alert_ch.matched_reason.is_some());
        assert_eq!(alert_ch.severity, "yellow");
        assert_eq!(alert_ch.severity_label, "低溫黃色燈號");

        let kaohsiung = TargetLocation {
            county: "高雄市".to_string(),
            township: "前鎮區".to_string(),
            geocode: "64009000".to_string(),
        };
        let alert_kh =
            build_weather_alert_for_location(&parsed, &kaohsiung).expect("alert exists");
        assert!(alert_kh.matched_reason.is_none());
        assert_eq!(alert_kh.severity, "orange");
    }
}
