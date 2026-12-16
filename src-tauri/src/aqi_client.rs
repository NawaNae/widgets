use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::models::AqiInfo;
use crate::taiwan_geo::haversine_km;

/// MOENV official public open-data keys for AQX_P_432 (works out-of-the-box without registration;
/// rotates automatically if a shared key hits MOENV's 5,000/day quota; users can override in Settings).
const DEFAULT_MOENV_PUBLIC_KEYS: &[&str] = &[
    "9e565f9a-84dd-4e79-9097-d403cae1ea75",
    "4c89a32a-a214-461b-bf29-30ff32a61a8a",
    "e8dd42e6-9b8b-43f8-991e-b3dee723a52d",
];
const MOENV_ENDPOINT: &str = "https://data.moenv.gov.tw/api/v2/aqx_p_432";

#[derive(Debug, Clone)]
pub struct RawAqiStation {
    pub site_name: String,
    pub county: String,
    pub aqi: i32,
    pub status: String,
    pub pollutant: String,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
    pub o3: Option<f64>,
    pub lat: f64,
    pub lon: f64,
    pub publish_time: String,
}

struct AqiCache {
    fetched_at: Instant,
    stations: Vec<RawAqiStation>,
}

#[derive(Clone)]
pub struct AqiClient {
    http: Client,
    cache: Arc<RwLock<Option<AqiCache>>>,
}

impl AqiClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            cache: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn clear_cache(&self) {
        let mut guard = self.cache.write().await;
        *guard = None;
    }

    pub async fn fetch_nearest_aqi(
        &self,
        lat: f64,
        lon: f64,
        custom_api_key: &str,
    ) -> Result<Option<AqiInfo>, String> {
        let stations = self.fetch_all_stations(custom_api_key).await?;
        Ok(find_nearest_station(&stations, lat, lon))
    }

    async fn fetch_all_stations(&self, custom_api_key: &str) -> Result<Vec<RawAqiStation>, String> {
        {
            let guard = self.cache.read().await;
            if let Some(cache) = guard.as_ref() {
                if cache.fetched_at.elapsed() < Duration::from_secs(25 * 60) {
                    return Ok(cache.stations.clone());
                }
            }
        }

        let custom = custom_api_key.trim();
        let keys: Vec<&str> = if custom.is_empty() {
            DEFAULT_MOENV_PUBLIC_KEYS.to_vec()
        } else {
            let mut list = vec![custom];
            list.extend_from_slice(DEFAULT_MOENV_PUBLIC_KEYS);
            list
        };

        let mut last_err = String::from("MOENV AQI unavailable");
        let mut stations = Vec::new();

        for key in keys {
            let url = format!("{}?api_key={}&limit=1000&format=JSON", MOENV_ENDPOINT, key);
            let resp = match self.http.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    last_err = format!("MOENV AQI request failed: {}", e);
                    continue;
                }
            };
            if !resp.status().is_success() {
                last_err = format!("MOENV AQI HTTP {}", resp.status());
                continue;
            }
            let val: Value = match resp.json().await {
                Ok(v) => v,
                Err(e) => {
                    last_err = format!("MOENV AQI JSON parse failed: {}", e);
                    continue;
                }
            };

            let records = match &val {
                Value::Array(arr) => arr.as_slice(),
                Value::Object(map) => map
                    .get("records")
                    .and_then(|v| v.as_array())
                    .map(|a| a.as_slice())
                    .unwrap_or(&[]),
                _ => &[],
            };

            stations.clear();
            for rec in records {
                if let Some(st) = parse_station_record(rec) {
                    stations.push(st);
                }
            }
            if !stations.is_empty() {
                break;
            }
            last_err = "MOENV AQI returned no valid stations".to_string();
        }

        if stations.is_empty() {
            // Fall back to stale cache if available
            let guard = self.cache.read().await;
            if let Some(cache) = guard.as_ref() {
                if !cache.stations.is_empty() {
                    return Ok(cache.stations.clone());
                }
            }
            return Err(last_err);
        }

        let mut guard = self.cache.write().await;
        *guard = Some(AqiCache {
            fetched_at: Instant::now(),
            stations: stations.clone(),
        });
        Ok(stations)
    }
}

pub fn find_nearest_station(stations: &[RawAqiStation], lat: f64, lon: f64) -> Option<AqiInfo> {
    let (best, dist) = stations
        .iter()
        .map(|s| (s, haversine_km(lat, lon, s.lat, s.lon)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))?;

    Some(AqiInfo {
        site_name: best.site_name.clone(),
        county: best.county.clone(),
        aqi: best.aqi,
        status: best.status.clone(),
        pollutant: best.pollutant.clone(),
        pm25: best.pm25,
        pm10: best.pm10,
        o3: best.o3,
        distance_km: (dist * 10.0).round() / 10.0,
        publish_time: best.publish_time.clone(),
        url: "https://airtw.moenv.gov.tw/".to_string(),
    })
}

fn parse_station_record(rec: &Value) -> Option<RawAqiStation> {
    let aqi_str = rec
        .get("aqi")
        .or_else(|| rec.get("AQI"))
        .and_then(|v| v.as_str())?
        .trim();
    let aqi = aqi_str.parse::<i32>().ok()?;
    let lat = parse_num(rec.get("latitude").or_else(|| rec.get("Latitude")))?;
    let lon = parse_num(rec.get("longitude").or_else(|| rec.get("Longitude")))?;
    let site_name = rec
        .get("sitename")
        .or_else(|| rec.get("SiteName"))
        .and_then(|v| v.as_str())?
        .to_string();
    let county = rec
        .get("county")
        .or_else(|| rec.get("County"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let status = rec
        .get("status")
        .or_else(|| rec.get("Status"))
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| status_from_aqi(aqi))
        .to_string();
    let pollutant = rec
        .get("pollutant")
        .or_else(|| rec.get("Pollutant"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let pm25 = parse_num(rec.get("pm2.5").or_else(|| rec.get("PM2.5")));
    let pm10 = parse_num(rec.get("pm10").or_else(|| rec.get("PM10")));
    let o3 = parse_num(rec.get("o3").or_else(|| rec.get("O3")));
    let publish_time = rec
        .get("publishtime")
        .or_else(|| rec.get("PublishTime"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    Some(RawAqiStation {
        site_name,
        county,
        aqi,
        status,
        pollutant,
        pm25,
        pm10,
        o3,
        lat,
        lon,
        publish_time,
    })
}

fn parse_num(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    if let Some(f) = v.as_f64() {
        return Some(f);
    }
    let s = v.as_str()?.trim();
    if s.is_empty() || s == "-" || s == "ND" {
        return None;
    }
    s.parse::<f64>().ok()
}

fn status_from_aqi(aqi: i32) -> &'static str {
    match aqi {
        0..=50 => "良好",
        51..=100 => "普通",
        101..=150 => "對敏感族群不健康",
        151..=200 => "對所有族群不健康",
        201..=300 => "非常不健康",
        _ => "危害",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_station_picks_hsinchu_for_hsinchu_east() {
        let stations = vec![
            RawAqiStation {
                site_name: "汐止".into(),
                county: "新北市".into(),
                aqi: 24,
                status: "良好".into(),
                pollutant: "".into(),
                pm25: Some(5.0),
                pm10: Some(10.0),
                o3: Some(28.0),
                lat: 25.06624,
                lon: 121.64081,
                publish_time: "2026/12/16 01:00:00".into(),
            },
            RawAqiStation {
                site_name: "新竹".into(),
                county: "新竹市".into(),
                aqi: 38,
                status: "良好".into(),
                pollutant: "".into(),
                pm25: Some(11.0),
                pm10: Some(21.0),
                o3: Some(32.0),
                lat: 24.805636,
                lon: 120.972075,
                publish_time: "2026/12/16 01:00:00".into(),
            },
            RawAqiStation {
                site_name: "竹東".into(),
                county: "新竹縣".into(),
                aqi: 32,
                status: "良好".into(),
                pollutant: "".into(),
                pm25: Some(9.0),
                pm10: Some(18.0),
                o3: Some(29.0),
                lat: 24.740914,
                lon: 121.088955,
                publish_time: "2026/12/16 01:00:00".into(),
            },
        ];

        // 新竹市東區 coordinates (24.806995, 120.965302)
        let best = find_nearest_station(&stations, 24.806995, 120.965302).unwrap();
        assert_eq!(best.site_name, "新竹");
        assert!(best.distance_km < 1.5);
    }
}
