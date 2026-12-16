use crate::services::taiwan_geo::{
    belongs_to_special_region, find_county_dataset, is_coastal_township, is_mountain_township,
    is_plain_township, normalize_tw, to_geocode_7,
};

#[derive(Debug, Clone)]
pub struct AlertAreaEntry {
    pub area_desc: String,
    pub geocodes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TargetLocation {
    pub county: String,
    pub township: String,
    pub geocode: String,
}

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

    let has_township_geocodes = areas
        .iter()
        .any(|a| a.geocodes.iter().any(|g| is_township_geocode(g)));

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

    let full_name = format!("{}{}", t_county, t_township);
    for area in areas {
        let desc = normalize_tw(&area.area_desc);
        if desc == full_name || (desc.contains(&t_county) && desc.contains(&t_township)) {
            return Some(format!("鄉鎮名稱匹配 ({})", area.area_desc));
        }
    }

    if has_township_geocodes {
        return None;
    }

    for area in areas {
        let desc = normalize_tw(&area.area_desc);

        if belongs_to_special_region(&t_county, &t_township, &desc) {
            return Some(format!("特定區域匹配 ({})", area.area_desc));
        }

        if references_specific_other_township(&desc, &t_county, &t_township) {
            continue;
        }

        let county_scope_hit = matches_county_scope(&desc, &t_county);
        let county_geo_hit = !t_county_geo.is_empty()
            && area.geocodes.iter().any(|g| g.trim() == t_county_geo);

        if !county_scope_hit && !county_geo_hit {
            continue;
        }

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
            continue;
        }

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

fn references_specific_other_township(desc: &str, t_county: &str, t_township: &str) -> bool {
    if !desc.starts_with(t_county) {
        return false;
    }
    let rest = &desc[t_county.len()..];
    if rest.is_empty() {
        return false;
    }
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
    let looks_like_township =
        rest.ends_with('區') || rest.ends_with('鄉') || rest.ends_with('鎮') || rest.ends_with('市');
    looks_like_township && rest != t_township
}

fn matches_county_scope(desc: &str, t_county: &str) -> bool {
    if desc.contains(t_county) {
        return true;
    }
    let stem = t_county
        .trim_end_matches('市')
        .trim_end_matches('縣');
    if stem.is_empty() || !desc.contains(stem) {
        return false;
    }
    let other_suffix = if t_county.ends_with('市') {
        format!("{}縣", stem)
    } else {
        format!("{}市", stem)
    };
    if desc.contains(&other_suffix) {
        return false;
    }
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
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹市沿海鄉鎮".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&loc, &areas).is_none());
        assert!(match_alert_to_location(&hsinchu_xiangshan(), &areas).is_some());
    }

    #[test]
    fn cap_township_geocodes_exclude_non_listed_township() {
        let loc = hsinchu_east();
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
        assert!(match_alert_to_location(&hsinchu_xiangshan(), &areas).is_some());
    }

    #[test]
    fn hsinchu_plain_matches_hsinchu_east() {
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹平地".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&hsinchu_east(), &areas).is_some());
    }

    #[test]
    fn hsinchu_mountain_does_not_match_hsinchu_east() {
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹山區".to_string(),
            geocodes: vec![],
        }];
        assert!(match_alert_to_location(&hsinchu_east(), &areas).is_none());
    }

    #[test]
    fn county_wide_hsinchu_city_matches_hsinchu_east() {
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹市".to_string(),
            geocodes: vec!["10018".to_string()],
        }];
        assert!(match_alert_to_location(&hsinchu_east(), &areas).is_some());
    }

    #[test]
    fn hsinchu_county_does_not_match_hsinchu_city_east() {
        let areas = vec![AlertAreaEntry {
            area_desc: "新竹縣".to_string(),
            geocodes: vec!["10004".to_string()],
        }];
        assert!(match_alert_to_location(&hsinchu_east(), &areas).is_none());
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
