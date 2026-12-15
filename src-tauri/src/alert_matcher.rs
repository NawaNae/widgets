use crate::taiwan_geo::{
    belongs_to_special_region, find_county_dataset, is_coastal_township, is_mountain_township,
    is_plain_township, normalize_tw, to_geocode_7,
};

/// A single `<area>` entry parsed from a CWA CAP XML or W-C0033 warning record.
#[derive(Debug, Clone)]
pub struct AlertAreaEntry {
    pub area_desc: String,
    pub geocodes: Vec<String>,
}

/// User's selected township target for alert matching.
#[derive(Debug, Clone)]
pub struct TargetLocation {
    pub county: String,
    pub township: String,
    pub geocode: String,
}

/// Multi-tier precision Taiwan geographic alert matcher.
///
/// Rules:
/// 1. If the alert contains explicit township-level geocodes (7-digit Taiwan_Geocode_103),
///    we enforce township-level precision: ONLY match if the user's township geocode is listed
///    (or an areaDesc explicitly names the user's county+township). This prevents false positives
///    when a typhoon/wind alert applies only to coastal townships (e.g. 新竹市北區/香山區) while
///    the user is in 新竹市東區.
/// 2. If an areaDesc specifies a sub-region qualifier (沿海鄉鎮/沿海, 山區, 平地, 恆春半島,
///    蘭嶼綠島, 基隆北海岸, 大臺北), evaluate both county scope and terrain/coastal membership:
///    - "新竹市沿海鄉鎮" -> matches 新竹市北區/香山區, does NOT match 新竹市東區.
///    - "新竹平地" -> matches 新竹市東區 (plain township in 新竹市/新竹縣).
///    - "新竹山區" -> matches 尖石鄉/五峰鄉, does NOT match 新竹市東區.
/// 3. If an area specifies a county-wide scope with NO finer township or terrain restriction
///    (e.g. "新竹市" or county geocode "10018"), match all townships in that county (e.g. 新竹市東區).
pub fn match_alert_to_location(
    target: &TargetLocation,
    areas: &[AlertAreaEntry],
) -> Option<String> {
    if areas.is_empty() {
        return None;
    }

    let t_county = normalize_tw(&target.county);
    let t_township = normalize_tw(&target.township);
    let t_geo7 = to_geocode_7(&target.geocode);
    let t_county_geo = find_county_dataset(&t_county)
        .map(|d| d.county_geocode.to_string())
        .unwrap_or_default();

    // Detect if this alert carries granular 7-digit township geocodes
    let has_township_geocodes = areas.iter().any(|a| {
        a.geocodes
            .iter()
            .any(|g| is_township_geocode(g))
    });

    // Tier 1: Exact township geocode match (7-digit Taiwan_Geocode_103)
    if !t_geo7.is_empty() {
        for area in areas {
            for g in &area.geocodes {
                if to_geocode_7(g) == t_geo7 {
                    return Some(format!(
                        "鄉鎮精準匹配 ({} · {})",
                        t_geo7,
                        if area.area_desc.is_empty() {
                            format!("{}{}", t_county, t_township)
                        } else {
                            area.area_desc.clone()
                        }
                    ));
                }
            }
        }
    }

    // Tier 1b: Explicit township name match in areaDesc (e.g. "新竹市東區")
    let full_name = format!("{}{}", t_county, t_township);
    for area in areas {
        let desc = normalize_tw(&area.area_desc);
        if desc == full_name || (desc.contains(&t_county) && desc.contains(&t_township)) {
            return Some(format!("鄉鎮名稱匹配 ({})", area.area_desc));
        }
    }

    // If CAP explicitly enumerated township-level geocodes and our township was NOT in them,
    // do NOT fall back to a broad county match (avoids coastal/mountain false positives!).
    if has_township_geocodes {
        return None;
    }

    // Tier 2 & Tier 3: Sub-region qualifiers (沿海/平地/山區/special regions) and County-wide matches
    for area in areas {
        let desc = normalize_tw(&area.area_desc);

        // 2a. Named special CWA regions (恆春半島, 蘭嶼綠島, 基隆北海岸, 大臺北)
        if belongs_to_special_region(&t_county, &t_township, &desc) {
            return Some(format!("特定區域匹配 ({})", area.area_desc));
        }

        // 2b. Check if this areaDesc references another specific township in the same county
        //     e.g., "新竹市香山區" when user is in "新竹市東區" -> MUST NOT match!
        if references_specific_other_township(&desc, &t_county, &t_township) {
            continue;
        }

        // 2c. Check if this areaDesc is in our county scope (handles both exact "新竹市" and combined "新竹平地"/"新竹沿海")
        let county_scope_hit = matches_county_scope(&desc, &t_county);

        // Check county-level geocode match too
        let county_geo_hit = !t_county_geo.is_empty()
            && area.geocodes.iter().any(|g| g.trim() == t_county_geo);

        if !county_scope_hit && !county_geo_hit {
            continue;
        }

        // Evaluate terrain / coastal qualifiers if present
        let wants_coastal = desc.contains("沿海") || desc.contains("濱海") || desc.contains("空曠");
        let wants_mountain = desc.contains("山區") || desc.contains("高山");
        let wants_plain = desc.contains("平地") || desc.contains("盆地") || desc.contains("內陸");

        if wants_coastal || wants_mountain || wants_plain {
            let mut matched_kind = None;
            if wants_coastal && is_coastal_township(&t_county, &t_township) {
                matched_kind = Some("沿海鄉鎮");
            } else if wants_mountain && is_mountain_township(&t_county, &t_township) {
                matched_kind = Some("山區");
            } else if wants_plain && is_plain_township(&t_county, &t_township) {
                matched_kind = Some("平地");
            }

            if let Some(kind) = matched_kind {
                return Some(format!(
                    "區域範圍涵蓋 ({} → {}屬{})",
                    area.area_desc, t_township, kind
                ));
            }
            // Qualifier was present (e.g. 新竹市沿海鄉鎮) and our township didn't qualify -> skip!
            continue;
        }

        // Tier 3: Pure county-wide match (e.g. "新竹市" or county geocode "10018")
        // Ensure "新竹縣" does NOT match "新竹市" and vice versa!
        if is_exact_county_match(&desc, &t_county) || county_geo_hit {
            return Some(format!(
                "縣市範圍涵蓋 ({} → {}{})",
                if area.area_desc.is_empty() {
                    &t_county
                } else {
                    &area.area_desc
                },
                t_county,
                t_township
            ));
        }
    }

    None
}

fn is_township_geocode(g: &str) -> bool {
    let trimmed = g.trim();
    trimmed.len() >= 7 && trimmed.chars().all(|c| c.is_ascii_digit())
}

/// Checks if `desc` refers to a specific other township within `t_county`, like "新竹市香山區".
fn references_specific_other_township(desc: &str, t_county: &str, t_township: &str) -> bool {
    if !desc.starts_with(t_county) {
        return false;
    }
    let rest = &desc[t_county.len()..];
    if rest.is_empty() {
        return false;
    }
    // If the remainder is a terrain qualifier rather than a specific township name, allow Tier 2c
    if rest.starts_with("沿海")
        || rest.starts_with("濱海")
        || rest.starts_with("平地")
        || rest.starts_with("山區")
        || rest.starts_with("全區")
        || rest.starts_with("地區")
        || rest.starts_with("局部")
    {
        return false;
    }
    // Otherwise if it ends with 區/鄉/鎮/市 and is NOT our township, it's a different township!
    let looks_like_township =
        rest.ends_with('區') || rest.ends_with('鄉') || rest.ends_with('鎮') || rest.ends_with('市');
    looks_like_township && rest != t_township
}

/// Checks whether `desc` targets our county or the paired city/county stem (e.g. "新竹平地" covers both 新竹市 and 新竹縣;
/// "嘉義平地" covers both 嘉義市 and 嘉義縣), while strictly keeping "新竹縣" != "新竹市"!
fn matches_county_scope(desc: &str, t_county: &str) -> bool {
    if desc.contains(t_county) {
        return true;
    }
    // Handle combined short forms like "新竹平地", "新竹沿海", "新竹山區", "嘉義平地", "臺北平地", "高雄山區", "屏東平地"
    let stem = t_county
        .trim_end_matches('市')
        .trim_end_matches('縣');
    if stem.is_empty() || !desc.contains(stem) {
        return false;
    }
    // Guard: if desc explicitly says "新竹縣..." and user is in "新竹市", do NOT match!
    let other_suffix = if t_county.ends_with('市') {
        format!("{}縣", stem)
    } else {
        format!("{}市", stem)
    };
    if desc.contains(&other_suffix) {
        return false;
    }
    // Allow stem match ONLY when paired with a regional qualifier (平地/山區/沿海/濱海/地區)
    desc.contains("平地")
        || desc.contains("山區")
        || desc.contains("沿海")
        || desc.contains("濱海")
        || desc.contains("地區")
}

fn is_exact_county_match(desc: &str, t_county: &str) -> bool {
    desc == t_county
        || desc == format!("{}地區", t_county)
        || desc == format!("{}全區", t_county)
        || desc.starts_with(&format!("{}(", t_county))
        || desc.starts_with(&format!("{}（", t_county))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hsinchu_east() -> TargetLocation {
        TargetLocation {
            county: "新竹市".to_string(),
            township: "東區".to_string(),
            geocode: "10018010".to_string(),
        }
    }

    fn hsinchu_xiangshan() -> TargetLocation {
        TargetLocation {
            county: "新竹市".to_string(),
            township: "香山區".to_string(),
            geocode: "10018030".to_string(),
        }
    }

    #[test]
    fn coastal_township_alert_does_not_match_hsinchu_east() {
        let loc = hsinchu_east();
        // Descriptive coastal warning: 新竹市沿海鄉鎮
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹市沿海鄉鎮".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_none());

        // Same alert DOES match 香山區 (coastal)
        let coastal_loc = hsinchu_xiangshan();
        assert!(match_alert_to_location(&coastal_loc, &areas).is_some());
    }

    #[test]
    fn cap_township_geocodes_exclude_non_listed_township() {
        let loc = hsinchu_east();
        // CAP strong wind alert lists only 北區 (1001802) and 香山區 (1001803)
        let areas = vec![
            AlertAreaEntry {
                area_desc: "新竹市北區".to_string(),
                geocodes: vec!["1001802".to_string()],
            },
            AlertAreaEntry {
                area_desc: "新竹市香山區".to_string(),
                geocodes: vec!["1001803".to_string()],
            },
        ];
        assert!(match_alert_to_location(&loc, &areas).is_none());

        // 香山區 DOES match exact geocode
        assert!(match_alert_to_location(&hsinchu_xiangshan(), &areas).is_some());
    }

    #[test]
    fn hsinchu_plain_matches_hsinchu_east() {
        let loc = hsinchu_east();
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹平地".to_string(),
            geocodes: vec![],
        }];
        let res = match_alert_to_location(&loc, &areas);
        assert!(res.is_some(), "Expected 新竹平地 to match 新竹市東區");
    }

    #[test]
    fn hsinchu_mountain_does_not_match_hsinchu_east() {
        let loc = hsinchu_east();
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹山區".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_none());
    }

    #[test]
    fn county_wide_hsinchu_city_matches_hsinchu_east() {
        let loc = hsinchu_east();
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹市".to_string(),
            geocodes: vec!["10018".to_string()],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_some());
    }

    #[test]
    fn hsinchu_county_does_not_match_hsinchu_city_east() {
        let loc = hsinchu_east();
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹縣".to_string(),
            geocodes: vec!["10004".to_string()],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_none());
    }

    #[test]
    fn tai_variant_normalization_works() {
        let loc = TargetLocation {
            county: "台北市".to_string(),
            township: "大安區".to_string(),
            geocode: "63003000".to_string(),
        };
        let areas = vec![AlertAreaEntry {
            area_desc: "臺北市".to_string(),
            geocodes: vec!["63".to_string()],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_some());
    }

    #[test]
    fn hengchun_peninsula_matches_hengchun_not_pingtung_city() {
        let hengchun = TargetLocation {
            county: "屏東縣".to_string(),
            township: "恆春鎮".to_string(),
            geocode: "10013040".to_string(),
        };
        let pingtung_city = TargetLocation {
            county: "屏東縣".to_string(),
            township: "屏東市".to_string(),
            geocode: "10013010".to_string(),
        };
        let areas = vec![AlertAreaEntry {
            area_desc: "恆春半島".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&hengchun, &areas).is_some());
        assert!(match_alert_to_location(&pingtung_city, &areas).is_none());
    }
}
