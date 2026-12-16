use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, Weekday};
use directories::ProjectDirs;
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::models::{CalendarDayInfo, CalendarYearData};

const CDN_URL_TEMPLATE: &str = "https://cdn.jsdelivr.net/gh/ruyut/TaiwanCalendar/data/{year}.json";
const RAW_URL_TEMPLATE: &str =
    "https://raw.githubusercontent.com/ruyut/TaiwanCalendar/master/data/{year}.json";

#[derive(Debug, Deserialize)]
struct RawTaiwanCalendarRow {
    date: String,
    #[serde(default)]
    week: String,
    #[serde(rename = "isHoliday", default)]
    is_holiday: bool,
    #[serde(default)]
    description: String,
}

pub struct CalendarClient {
    http: Client,
    cache: Arc<RwLock<HashMap<i32, CalendarYearData>>>,
}

impl CalendarClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get_year(
        &self,
        year: i32,
        force_refresh: bool,
    ) -> Result<CalendarYearData, String> {
        if !(1912..=2100).contains(&year) {
            return Err(format!("不支援的年份：{}", year));
        }

        if !force_refresh {
            if let Some(cached) = self.cache.read().await.get(&year).cloned() {
                if !cached.is_fallback {
                    return Ok(cached);
                }
            }
            if let Some(disk_data) = load_disk_cache(year) {
                self.cache.write().await.insert(year, disk_data.clone());
                return Ok(disk_data);
            }
        }

        let urls = [
            CDN_URL_TEMPLATE.replace("{year}", &year.to_string()),
            RAW_URL_TEMPLATE.replace("{year}", &year.to_string()),
        ];

        for url in &urls {
            if let Ok(resp) = self.http.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        if let Ok(days) = parse_taiwan_calendar_json(&text) {
                            if !days.is_empty() {
                                let payload = CalendarYearData {
                                    year,
                                    source: "政府行政機關辦公日曆表".to_string(),
                                    is_fallback: false,
                                    days,
                                };
                                save_disk_cache(year, &payload);
                                self.cache.write().await.insert(year, payload.clone());
                                return Ok(payload);
                            }
                        }
                    }
                }
            }
        }

        // If network fails, fall back to disk cache (even on force_refresh) or deterministic offline rules.
        if let Some(disk_data) = load_disk_cache(year) {
            self.cache.write().await.insert(year, disk_data.clone());
            return Ok(disk_data);
        }

        let fallback = generate_fallback_year(year);
        self.cache.write().await.insert(year, fallback.clone());
        Ok(fallback)
    }
}

pub fn parse_taiwan_calendar_json(raw: &str) -> Result<Vec<CalendarDayInfo>, String> {
    let rows: Vec<RawTaiwanCalendarRow> =
        serde_json::from_str(raw).map_err(|e| format!("解析台灣行事曆 JSON 失敗: {}", e))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let trimmed = row.date.trim();
        let iso_date = if trimmed.len() == 8 && trimmed.chars().all(|c| c.is_ascii_digit()) {
            format!("{}-{}-{}", &trimmed[0..4], &trimmed[4..6], &trimmed[6..8])
        } else {
            trimmed.to_string()
        };

        let week = row.week.trim().to_string();
        let desc = row.description.trim().to_string();
        let is_weekend = week == "六" || week == "日";
        let is_makeup_workday =
            (!row.is_holiday && is_weekend) || desc.contains("補行上班") || desc.contains("補班");

        out.push(CalendarDayInfo {
            date: iso_date,
            week,
            is_holiday: row.is_holiday,
            is_makeup_workday,
            description: desc,
        });
    }
    Ok(out)
}

pub fn generate_fallback_year(year: i32) -> CalendarYearData {
    let mut days = Vec::with_capacity(366);
    let mut current = NaiveDate::from_ymd_opt(year, 1, 1);

    while let Some(d) = current {
        if d.year() != year {
            break;
        }
        let week = match d.weekday() {
            Weekday::Sun => "日",
            Weekday::Mon => "一",
            Weekday::Tue => "二",
            Weekday::Wed => "三",
            Weekday::Thu => "四",
            Weekday::Fri => "五",
            Weekday::Sat => "六",
        };
        let is_weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let fixed_holiday = match (d.month(), d.day()) {
            (1, 1) => Some("開國紀念日"),
            (2, 28) => Some("和平紀念日"),
            (4, 4) => Some("兒童節"),
            (5, 1) => Some("勞動節"),
            (9, 28) => Some("教師節"),
            (10, 10) => Some("國慶日"),
            (10, 25) => Some("臺灣光復紀念日"),
            (12, 25) => Some("行憲紀念日"),
            _ => None,
        };

        days.push(CalendarDayInfo {
            date: d.format("%Y-%m-%d").to_string(),
            week: week.to_string(),
            is_holiday: is_weekend || fixed_holiday.is_some(),
            is_makeup_workday: false,
            description: fixed_holiday.unwrap_or("").to_string(),
        });
        current = d.succ_opt();
    }

    CalendarYearData {
        year,
        source: "離線預設（含固定國定假日與週末）".to_string(),
        is_fallback: true,
        days,
    }
}

fn cache_path(year: i32) -> Option<PathBuf> {
    ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .map(|dirs| dirs.cache_dir().join(format!("taiwan_calendar_{}.json", year)))
}

fn load_disk_cache(year: i32) -> Option<CalendarYearData> {
    let path = cache_path(year)?;
    let raw = fs::read_to_string(path).ok()?;
    let data: CalendarYearData = serde_json::from_str(&raw).ok()?;
    if data.year == year && !data.days.is_empty() && !data.is_fallback {
        Some(data)
    } else {
        None
    }
}

fn save_disk_cache(year: i32, data: &CalendarYearData) {
    let Some(path) = cache_path(year) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(data) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, &json).is_ok() && fs::rename(&tmp, &path).is_ok() {
            return;
        }
        let _ = fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_holidays_and_makeup_workdays() {
        let sample = r#"[
            {"date":"20260101","week":"四","isHoliday":true,"description":"開國紀念日"},
            {"date":"20260207","week":"六","isHoliday":false,"description":"補行上班"},
            {"date":"20260217","week":"二","isHoliday":true,"description":"春節"}
        ]"#;
        let parsed = parse_taiwan_calendar_json(sample).expect("should parse sample");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].date, "2026-01-01");
        assert!(parsed[0].is_holiday);
        assert!(!parsed[0].is_makeup_workday);
        assert_eq!(parsed[0].description, "開國紀念日");

        assert_eq!(parsed[1].date, "2026-02-07");
        assert!(!parsed[1].is_holiday);
        assert!(parsed[1].is_makeup_workday);

        assert_eq!(parsed[2].date, "2026-02-17");
        assert!(parsed[2].is_holiday);
        assert_eq!(parsed[2].description, "春節");
    }

    #[test]
    fn fallback_generates_full_year_with_statutory_holidays() {
        let data = generate_fallback_year(2026);
        assert_eq!(data.days.len(), 365);
        assert!(data.is_fallback);
        let oct10 = data
            .days
            .iter()
            .find(|d| d.date == "2026-10-10")
            .expect("Oct 10 exists");
        assert!(oct10.is_holiday);
        assert_eq!(oct10.description, "國慶日");
    }
}
