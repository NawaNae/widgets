use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use crate::models::DetectedLocation;
use crate::services::cwa_client::CwaClient;
use crate::services::taiwan_geo::{haversine_km, nearest_counties};

struct RawGeoFix {
    lat: f64,
    lon: f64,
    country_code: String,
    city: String,
    source: &'static str,
}

/// Best-effort IP-based geolocation mapped to the nearest exact Taiwan CWA township.
/// Runs entirely inside Rust backend so WebView CSP stays locked down and zero third-party
/// scripts execute in the UI.
pub async fn detect_taiwan_township(
    http: &Client,
    cwa: &CwaClient,
) -> Result<DetectedLocation, String> {
    let fix = fetch_ip_geo(http).await?;

    // Check Taiwan bounding box (including Penghu, Kinmen, Matsu)
    let in_taiwan =
        (21.5..=26.6).contains(&fix.lat) && (118.0..=122.5).contains(&fix.lon);
    if !in_taiwan {
        return Err(format!(
            "偵測到目前網路位置位於臺灣以外（{} {}），請手動選擇鄉鎮",
            fix.country_code, fix.city
        ));
    }

    // Fetch township lists for the 3 nearest counties concurrently and pick the exact closest township
    let candidate_counties = nearest_counties(fix.lat, fix.lon, 3);
    let mut best: Option<(String, String, f64, f64, f64)> = None;

    for ds in candidate_counties {
        if let Ok(townships) = cwa.list_townships(ds.name).await {
            for t in townships {
                let d = haversine_km(fix.lat, fix.lon, t.lat, t.lon);
                if best.as_ref().map(|b| d < b.4).unwrap_or(true) {
                    best = Some((t.county, t.township, t.lat, t.lon, d));
                }
            }
        }
    }

    if let Some((county, township, lat, lon, dist_km)) = best {
        return Ok(DetectedLocation {
            county,
            township,
            lat,
            lon,
            source: fix.source.to_string(),
            note: format!("已依網路 IP 近似定位（距鄉鎮中心約 {:.1} km）", dist_km),
        });
    }

    Err("無法比對臺灣鄉鎮座標，請手動選擇地區".to_string())
}

async fn fetch_ip_geo(http: &Client) -> Result<RawGeoFix, String> {
    let timeout = Duration::from_secs(5);

    // Provider 1: ipwho.is (HTTPS, free, no API key)
    if let Ok(resp) = http.get("https://ipwho.is/").timeout(timeout).send().await {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                if val.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
                    if let (Some(lat), Some(lon)) = (
                        val.get("latitude").and_then(|v| v.as_f64()),
                        val.get("longitude").and_then(|v| v.as_f64()),
                    ) {
                        return Ok(RawGeoFix {
                            lat,
                            lon,
                            country_code: val
                                .get("country_code")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            city: val
                                .get("city")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            source: "ipwho.is",
                        });
                    }
                }
            }
        }
    }

    // Provider 2: ip-api.com (reliable fallback for Taiwan ISPs)
    if let Ok(resp) = http
        .get("http://ip-api.com/json/?fields=status,countryCode,city,lat,lon")
        .timeout(timeout)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                if val.get("status").and_then(|v| v.as_str()) == Some("success") {
                    if let (Some(lat), Some(lon)) = (
                        val.get("lat").and_then(|v| v.as_f64()),
                        val.get("lon").and_then(|v| v.as_f64()),
                    ) {
                        return Ok(RawGeoFix {
                            lat,
                            lon,
                            country_code: val
                                .get("countryCode")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            city: val
                                .get("city")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            source: "ip-api.com",
                        });
                    }
                }
            }
        }
    }

    // Provider 3: ipapi.co (HTTPS fallback)
    if let Ok(resp) = http
        .get("https://ipapi.co/json/")
        .timeout(timeout)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(val) = resp.json::<Value>().await {
                if let (Some(lat), Some(lon)) = (
                    val.get("latitude").and_then(|v| v.as_f64()),
                    val.get("longitude").and_then(|v| v.as_f64()),
                ) {
                    return Ok(RawGeoFix {
                        lat,
                        lon,
                        country_code: val
                            .get("country_code")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        city: val
                            .get("city")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        source: "ipapi.co",
                    });
                }
            }
        }
    }

    Err("自動定位連線失敗，請檢查網路或手動選擇鄉鎮".to_string())
}
