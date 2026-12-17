use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use directories::ProjectDirs;
use reqwest::Client;
use tokio::sync::RwLock;

use crate::models::{CalendarSubscription, CalendarSyncResult, SyncedCalendarEvent};

const MAX_ICS_BYTES: usize = 5 * 1024 * 1024; // 5 MB safety limit per feed
const MAX_MULTIDAY_SPAN: i64 = 14;
const MAX_RRULE_OCCURRENCES: usize = 400;

pub struct IcsClient {
    http: Client,
    cache: Arc<RwLock<Option<CalendarSyncResult>>>,
}

impl IcsClient {
    pub fn new(http: Client) -> Self {
        let initial = load_disk_cache();
        Self {
            http,
            cache: Arc::new(RwLock::new(initial)),
        }
    }

    pub async fn get_cached(&self) -> CalendarSyncResult {
        self.cache.read().await.clone().unwrap_or_default()
    }

    pub async fn sync_subscriptions(
        &self,
        subscriptions: &[CalendarSubscription],
        force: bool,
    ) -> CalendarSyncResult {
        let enabled: Vec<CalendarSubscription> = subscriptions
            .iter()
            .filter(|s| s.enabled && !s.url.trim().is_empty())
            .cloned()
            .collect();

        if enabled.is_empty() {
            let empty = CalendarSyncResult {
                events: vec![],
                synced_at: Local::now().format("%H:%M").to_string(),
                errors: vec![],
            };
            *self.cache.write().await = Some(empty.clone());
            save_disk_cache(&empty);
            return empty;
        }

        if !force {
            if let Some(cached) = self.cache.read().await.clone() {
                if !cached.events.is_empty() && !cached.synced_at.is_empty() {
                    return cached;
                }
            }
        }

        let today = Local::now().date_naive();
        let window_start = NaiveDate::from_ymd_opt(today.year() - 1, 1, 1).unwrap_or(today);
        let window_end = NaiveDate::from_ymd_opt(today.year() + 1, 12, 31).unwrap_or(today);

        let mut all_events: Vec<SyncedCalendarEvent> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        for sub in &enabled {
            let normalized = match normalize_ics_url(&sub.url) {
                Ok(u) => u,
                Err(msg) => {
                    errors.push(format!("「{}」{}", sub.name, msg));
                    continue;
                }
            };

            let resp = match self
                .http
                .get(&normalized)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                Ok(r) => r,
                Err(_) => {
                    errors.push(format!("「{}」連線逾時或無法存取", sub.name));
                    continue;
                }
            };

            if !resp.status().is_success() {
                let code = resp.status().as_u16();
                if code == 404
                    && normalized.contains("calendar.google.com/calendar/ical/")
                    && normalized.contains("/public/")
                {
                    errors.push(format!(
                        "「{}」HTTP 404：這是 Google「公開」iCal 網址，若不想公開日曆，請改複製整合日曆中的「iCal 格式的私密網址」（網址含 private-）",
                        sub.name
                    ));
                } else {
                    errors.push(format!("「{}」伺服器回應錯誤 (HTTP {})", sub.name, code));
                }
                continue;
            }

            if let Some(len) = resp.content_length() {
                if len as usize > MAX_ICS_BYTES {
                    errors.push(format!("「{}」行事曆檔案過大（超過 5 MB）", sub.name));
                    continue;
                }
            }

            let bytes = match resp.bytes().await {
                Ok(b) if b.len() <= MAX_ICS_BYTES => b,
                Ok(_) => {
                    errors.push(format!("「{}」行事曆檔案過大（超過 5 MB）", sub.name));
                    continue;
                }
                Err(_) => {
                    errors.push(format!("「{}」讀取行事曆資料失敗", sub.name));
                    continue;
                }
            };

            let text = String::from_utf8_lossy(&bytes);
            if !text.contains("BEGIN:VCALENDAR") {
                errors.push(format!(
                    "「{}」內容非標準 iCalendar (.ics) 格式，請確認複製的是 iCal 網址",
                    sub.name
                ));
                continue;
            }

            let parsed = parse_ics_events(&text, sub, window_start, window_end);
            all_events.extend(parsed);
        }

        all_events.sort_by(|a, b| {
            a.date
                .cmp(&b.date)
                .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                .then_with(|| {
                    a.start_time
                        .as_deref()
                        .unwrap_or("")
                        .cmp(b.start_time.as_deref().unwrap_or(""))
                })
                .then_with(|| a.title.cmp(&b.title))
        });

        let result = CalendarSyncResult {
            events: all_events,
            synced_at: Local::now().format("%H:%M").to_string(),
            errors,
        };

        // Keep previous cached events if all fetches failed and we had cached data
        if result.events.is_empty() && !result.errors.is_empty() {
            if let Some(prev) = self.cache.read().await.clone() {
                if !prev.events.is_empty() {
                    return CalendarSyncResult {
                        events: prev.events,
                        synced_at: prev.synced_at,
                        errors: result.errors,
                    };
                }
            }
        }

        *self.cache.write().await = Some(result.clone());
        save_disk_cache(&result);
        result
    }
}

/// Normalize `webcal://` / `webcals://` to `https://` and reject unsupported schemes.
pub fn normalize_ics_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("網址不得為空".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let normalized = if lower.starts_with("webcal://") {
        format!("https://{}", &trimmed[9..])
    } else if lower.starts_with("webcals://") {
        format!("https://{}", &trimmed[10..])
    } else if lower.starts_with("https://") || lower.starts_with("http://") {
        trimmed.to_string()
    } else {
        return Err("僅支援 https://、http:// 或 webcal:// 網址".to_string());
    };

    let after_scheme = normalized
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    let host = after_scheme.split('/').next().unwrap_or("").trim();
    if host.is_empty() || !host.contains('.') && !host.starts_with("localhost") {
        return Err("網址格式無效".to_string());
    }
    Ok(normalized)
}

#[derive(Debug, Clone)]
struct ParsedIcsDateTime {
    date: NaiveDate,
    time_hm: Option<String>,
    all_day: bool,
}

#[derive(Debug, Default)]
struct RawVEvent {
    uid: String,
    summary: String,
    location: String,
    description: String,
    dtstart: Option<ParsedIcsDateTime>,
    dtend: Option<ParsedIcsDateTime>,
    rrule: Option<String>,
    exdates: HashSet<NaiveDate>,
}

/// Unfold RFC 5545 folded lines (CRLF/LF followed by a single space or horizontal tab).
fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").split('\n') {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(line.trim_end_matches('\r').to_string());
    }
    lines
}

fn unescape_ics_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn parse_ics_datetime(params: &str, value: &str) -> Option<ParsedIcsDateTime> {
    let val = value.trim();
    let is_date_param = params.to_ascii_uppercase().contains("VALUE=DATE")
        && !params.to_ascii_uppercase().contains("VALUE=DATE-TIME");

    // All-day: YYYYMMDD
    if val.len() == 8 && val.chars().all(|c| c.is_ascii_digit()) {
        let y: i32 = val[0..4].parse().ok()?;
        let m: u32 = val[4..6].parse().ok()?;
        let d: u32 = val[6..8].parse().ok()?;
        let date = NaiveDate::from_ymd_opt(y, m, d)?;
        return Some(ParsedIcsDateTime {
            date,
            time_hm: None,
            all_day: true,
        });
    }

    // Date-Time: YYYYMMDDTHHMMSS[Z]
    if val.len() >= 15 && val.as_bytes().get(8) == Some(&b'T') {
        let core = &val[0..15];
        let naive = NaiveDateTime::parse_from_str(core, "%Y%m%dT%H%M%S").ok()?;
        if val.ends_with('Z') || val.ends_with('z') {
            let utc_dt = Utc.from_utc_datetime(&naive);
            let local_dt = utc_dt.with_timezone(&Local);
            return Some(ParsedIcsDateTime {
                date: local_dt.date_naive(),
                time_hm: if is_date_param {
                    None
                } else {
                    Some(local_dt.format("%H:%M").to_string())
                },
                all_day: is_date_param,
            });
        }
        return Some(ParsedIcsDateTime {
            date: naive.date(),
            time_hm: if is_date_param {
                None
            } else {
                Some(naive.format("%H:%M").to_string())
            },
            all_day: is_date_param,
        });
    }

    None
}

fn parse_rrule_weekday(token: &str) -> Option<Weekday> {
    let suffix = if token.len() >= 2 {
        &token[token.len() - 2..]
    } else {
        token
    };
    match suffix {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn expand_rrule_dates(
    start: NaiveDate,
    rrule: &str,
    exdates: &HashSet<NaiveDate>,
    window_start: NaiveDate,
    window_end: NaiveDate,
) -> Vec<NaiveDate> {
    let mut freq = "";
    let mut interval: u32 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<NaiveDate> = None;
    let mut byday: Vec<Weekday> = Vec::new();

    for part in rrule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.trim(),
            "INTERVAL" => {
                if let Ok(n) = v.trim().parse::<u32>() {
                    interval = n.clamp(1, 366);
                }
            }
            "COUNT" => {
                if let Ok(n) = v.trim().parse::<usize>() {
                    count = Some(n.min(MAX_RRULE_OCCURRENCES));
                }
            }
            "UNTIL" => {
                if let Some(dt) = parse_ics_datetime("", v.trim()) {
                    until = Some(dt.date);
                }
            }
            "BYDAY" => {
                for item in v.split(',') {
                    if let Some(wd) = parse_rrule_weekday(item.trim()) {
                        byday.push(wd);
                    }
                }
            }
            _ => {}
        }
    }

    let effective_end = until.map(|u| u.min(window_end)).unwrap_or(window_end);
    if start > effective_end {
        return vec![];
    }

    let mut out: Vec<NaiveDate> = Vec::new();
    let mut emitted_total: usize = 0;
    let max_count = count.unwrap_or(MAX_RRULE_OCCURRENCES);

    match freq.to_ascii_uppercase().as_str() {
        "YEARLY" => {
            let mut y = start.year();
            let step = interval as i32;
            while y <= effective_end.year() && emitted_total < max_count && out.len() < MAX_RRULE_OCCURRENCES {
                if let Some(d) = NaiveDate::from_ymd_opt(y, start.month(), start.day()) {
                    if d > effective_end {
                        break;
                    }
                    emitted_total += 1;
                    if d >= window_start && !exdates.contains(&d) {
                        out.push(d);
                    }
                }
                y += step;
            }
        }
        "MONTHLY" => {
            let mut total_months = start.year() * 12 + (start.month() as i32 - 1);
            let step = interval as i32;
            let mut iter = 0usize;
            while emitted_total < max_count && out.len() < MAX_RRULE_OCCURRENCES && iter < 2400 {
                iter += 1;
                let y = total_months.div_euclid(12);
                let m = (total_months.rem_euclid(12) + 1) as u32;
                if let Some(d) = NaiveDate::from_ymd_opt(y, m, start.day()) {
                    if d > effective_end {
                        break;
                    }
                    emitted_total += 1;
                    if d >= window_start && !exdates.contains(&d) {
                        out.push(d);
                    }
                }
                total_months += step;
                if y > effective_end.year() + 1 {
                    break;
                }
            }
        }
        "WEEKLY" => {
            let target_days: Vec<Weekday> = if byday.is_empty() {
                vec![start.weekday()]
            } else {
                byday
            };
            let mut week_anchor = start - ChronoDuration::days(start.weekday().num_days_from_monday() as i64);
            let step_days = (interval as i64) * 7;
            let mut iter = 0usize;
            while week_anchor <= effective_end
                && emitted_total < max_count
                && out.len() < MAX_RRULE_OCCURRENCES
                && iter < 1200
            {
                iter += 1;
                for offset in 0..7 {
                    let d = week_anchor + ChronoDuration::days(offset);
                    if d < start {
                        continue;
                    }
                    if d > effective_end {
                        break;
                    }
                    if target_days.contains(&d.weekday()) {
                        emitted_total += 1;
                        if emitted_total > max_count {
                            break;
                        }
                        if d >= window_start && !exdates.contains(&d) {
                            out.push(d);
                        }
                    }
                }
                week_anchor += ChronoDuration::days(step_days);
            }
        }
        "DAILY" => {
            let mut d = start;
            let step = ChronoDuration::days(interval as i64);
            // Fast-forward when start is far before window_start and no COUNT limit
            if count.is_none() && d < window_start {
                let diff = (window_start - d).num_days();
                let jumps = diff / (interval as i64);
                d += ChronoDuration::days(jumps * (interval as i64));
            }
            while d <= effective_end && emitted_total < max_count && out.len() < MAX_RRULE_OCCURRENCES {
                emitted_total += 1;
                if d >= window_start && !exdates.contains(&d) {
                    out.push(d);
                }
                d += step;
            }
        }
        _ => {
            if start >= window_start && start <= effective_end && !exdates.contains(&start) {
                out.push(start);
            }
        }
    }

    out
}

pub fn parse_ics_events(
    raw: &str,
    sub: &CalendarSubscription,
    window_start: NaiveDate,
    window_end: NaiveDate,
) -> Vec<SyncedCalendarEvent> {
    let lines = unfold_ics_lines(raw);
    let mut events: Vec<SyncedCalendarEvent> = Vec::new();
    let mut current: Option<RawVEvent> = None;
    let mut alarm_depth: usize = 0;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            current = Some(RawVEvent::default());
            alarm_depth = 0;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if let Some(ev) = current.take() {
                push_materialized_event(&mut events, ev, sub, window_start, window_end);
            }
            alarm_depth = 0;
            continue;
        }
        if current.is_none() {
            continue;
        }
        if trimmed.eq_ignore_ascii_case("BEGIN:VALARM") {
            alarm_depth += 1;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VALARM") {
            alarm_depth = alarm_depth.saturating_sub(1);
            continue;
        }
        if alarm_depth > 0 {
            continue;
        }

        let Some((lhs, value)) = line.split_once(':') else {
            continue;
        };
        let (prop_name, params) = match lhs.split_once(';') {
            Some((name, p)) => (name.trim().to_ascii_uppercase(), p),
            None => (lhs.trim().to_ascii_uppercase(), ""),
        };

        if let Some(ev) = current.as_mut() {
            match prop_name.as_str() {
                "UID" => ev.uid = value.trim().to_string(),
                "SUMMARY" => ev.summary = unescape_ics_text(value),
                "LOCATION" => ev.location = unescape_ics_text(value),
                "DESCRIPTION" => ev.description = unescape_ics_text(value),
                "DTSTART" => ev.dtstart = parse_ics_datetime(params, value),
                "DTEND" => ev.dtend = parse_ics_datetime(params, value),
                "RRULE" => ev.rrule = Some(value.trim().to_string()),
                "EXDATE" => {
                    for part in value.split(',') {
                        if let Some(dt) = parse_ics_datetime(params, part) {
                            ev.exdates.insert(dt.date);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    events
}

fn push_materialized_event(
    out: &mut Vec<SyncedCalendarEvent>,
    ev: RawVEvent,
    sub: &CalendarSubscription,
    window_start: NaiveDate,
    window_end: NaiveDate,
) {
    let Some(start) = ev.dtstart else {
        return;
    };
    let title = if ev.summary.is_empty() {
        "（無標題活動）".to_string()
    } else {
        ev.summary
    };
    let uid_base = if ev.uid.is_empty() {
        format!("{}-{}", start.date, title)
    } else {
        ev.uid
    };

    let end_time = ev.dtend.as_ref().and_then(|e| e.time_hm.clone());

    if let Some(rrule) = ev.rrule.as_deref() {
        let dates = expand_rrule_dates(start.date, rrule, &ev.exdates, window_start, window_end);
        for d in dates {
            out.push(SyncedCalendarEvent {
                uid: format!("{}@{}", uid_base, d.format("%Y%m%d")),
                subscription_id: sub.id.clone(),
                subscription_name: sub.name.clone(),
                color: sub.color.clone(),
                date: d.format("%Y-%m-%d").to_string(),
                start_time: start.time_hm.clone(),
                end_time: end_time.clone(),
                all_day: start.all_day,
                title: title.clone(),
                location: ev.location.clone(),
                description: ev.description.clone(),
            });
        }
        return;
    }

    // Non-recurring event (expand multi-day all-day spans up to MAX_MULTIDAY_SPAN)
    let span_days = if start.all_day {
        ev.dtend
            .as_ref()
            .map(|e| (e.date - start.date).num_days().clamp(1, MAX_MULTIDAY_SPAN))
            .unwrap_or(1)
    } else {
        1
    };

    for offset in 0..span_days {
        let d = start.date + ChronoDuration::days(offset);
        if d < window_start || d > window_end {
            continue;
        }
        out.push(SyncedCalendarEvent {
            uid: if span_days > 1 {
                format!("{}@{}", uid_base, d.format("%Y%m%d"))
            } else {
                uid_base.clone()
            },
            subscription_id: sub.id.clone(),
            subscription_name: sub.name.clone(),
            color: sub.color.clone(),
            date: d.format("%Y-%m-%d").to_string(),
            start_time: start.time_hm.clone(),
            end_time: end_time.clone(),
            all_day: start.all_day,
            title: title.clone(),
            location: ev.location.clone(),
            description: ev.description.clone(),
        });
    }
}

fn cache_path() -> Option<PathBuf> {
    ProjectDirs::from("tw", "TaiwanWeatherWidget", "TaiwanWeatherWidget")
        .map(|dirs| dirs.cache_dir().join("ics_events_cache.json"))
}

fn load_disk_cache() -> Option<CalendarSyncResult> {
    let path = cache_path()?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<CalendarSyncResult>(&raw).ok()
}

fn save_disk_cache(data: &CalendarSyncResult) {
    let Some(path) = cache_path() else {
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

    fn sample_sub() -> CalendarSubscription {
        CalendarSubscription {
            id: "sub-1".into(),
            name: "Gmail".into(),
            provider: "gmail".into(),
            url: "https://calendar.google.com/calendar/ical/demo/basic.ics".into(),
            color: "#60cdff".into(),
            enabled: true,
        }
    }

    #[test]
    fn normalizes_webcal_and_rejects_bad_schemes() {
        assert_eq!(
            normalize_ics_url("webcal://p12-caldav.icloud.com/published/2/abc").unwrap(),
            "https://p12-caldav.icloud.com/published/2/abc"
        );
        assert!(normalize_ics_url("file:///etc/passwd").is_err());
        assert!(normalize_ics_url("   ").is_err());
    }

    #[test]
    fn parses_folded_lines_all_day_and_ignores_valarm_summary() {
        let ics = "BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:evt-1\r\n\
DTSTART;VALUE=DATE:20260510\r\n\
DTEND;VALUE=DATE:20260512\r\n\
SUMMARY:母親節連假\\,\r\n 家族聚餐\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
SUMMARY:Alarm Title Should Be Ignored\r\n\
END:VALARM\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:evt-2\r\n\
DTSTART;TZID=Asia/Taipei:20260515T143000\r\n\
DTEND;TZID=Asia/Taipei:20260515T153000\r\n\
SUMMARY:專案週會\r\n\
LOCATION:會議室 A\r\n\
END:VEVENT\r\n\
END:VCALENDAR";

        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let events = parse_ics_events(ics, &sample_sub(), start, end);

        assert_eq!(events.len(), 3); // 2 days of all-day + 1 timed event
        assert_eq!(events[0].date, "2026-05-10");
        assert!(events[0].all_day);
        assert_eq!(events[0].title, "母親節連假,家族聚餐");
        assert_eq!(events[1].date, "2026-05-11");
        assert_eq!(events[2].date, "2026-05-15");
        assert_eq!(events[2].start_time.as_deref(), Some("14:30"));
        assert_eq!(events[2].end_time.as_deref(), Some("15:30"));
        assert_eq!(events[2].location, "會議室 A");
    }

    #[test]
    fn expands_yearly_and_weekly_rrules_with_exdate() {
        let ics = "BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\n\
UID:bday-1\r\n\
DTSTART;VALUE=DATE:20240520\r\n\
RRULE:FREQ=YEARLY\r\n\
SUMMARY:紀念日\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:standup\r\n\
DTSTART:20260504T093000\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\n\
EXDATE:20260511T093000\r\n\
SUMMARY:每週站會\r\n\
END:VEVENT\r\n\
END:VCALENDAR";

        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let events = parse_ics_events(ics, &sample_sub(), start, end);

        assert!(events.iter().any(|e| e.date == "2026-05-20" && e.title == "紀念日"));
        let standups: Vec<&str> = events
            .iter()
            .filter(|e| e.title == "每週站會")
            .map(|e| e.date.as_str())
            .collect();
        assert_eq!(standups, vec!["2026-05-04", "2026-05-18"]);
    }
}
