/// Taiwan geographic metadata:
/// - CWA F-D0047 dataset IDs for all 22 counties (3-day 3-hourly & 7-day 12-hourly)
/// - County geocode prefixes & approximate centroids (for fast IP/GPS auto-location lookup)
/// - Coastal, mountain, and special CWA sub-region classifications for precision alert matching

#[derive(Debug, Clone, Copy)]
pub struct CountyDataset {
    pub name: &'static str,
    pub code_3d: &'static str,
    pub code_7d: &'static str,
    pub county_geocode: &'static str,
    pub center_lat: f64,
    pub center_lon: f64,
}

pub const COUNTIES: &[CountyDataset] = &[
    CountyDataset { name: "基隆市", code_3d: "049", code_7d: "051", county_geocode: "10017", center_lat: 25.128, center_lon: 121.739 },
    CountyDataset { name: "臺北市", code_3d: "061", code_7d: "063", county_geocode: "63", center_lat: 25.033, center_lon: 121.565 },
    CountyDataset { name: "新北市", code_3d: "069", code_7d: "071", county_geocode: "65", center_lat: 25.012, center_lon: 121.465 },
    CountyDataset { name: "桃園市", code_3d: "005", code_7d: "007", county_geocode: "68", center_lat: 24.993, center_lon: 121.301 },
    CountyDataset { name: "新竹市", code_3d: "053", code_7d: "055", county_geocode: "10018", center_lat: 24.804, center_lon: 120.969 },
    CountyDataset { name: "新竹縣", code_3d: "009", code_7d: "011", county_geocode: "10004", center_lat: 24.703, center_lon: 121.125 },
    CountyDataset { name: "苗栗縣", code_3d: "013", code_7d: "015", county_geocode: "10005", center_lat: 24.560, center_lon: 120.821 },
    CountyDataset { name: "臺中市", code_3d: "073", code_7d: "075", county_geocode: "66", center_lat: 24.147, center_lon: 120.674 },
    CountyDataset { name: "彰化縣", code_3d: "017", code_7d: "019", county_geocode: "10007", center_lat: 24.051, center_lon: 120.516 },
    CountyDataset { name: "南投縣", code_3d: "021", code_7d: "023", county_geocode: "10008", center_lat: 23.915, center_lon: 120.686 },
    CountyDataset { name: "雲林縣", code_3d: "025", code_7d: "027", county_geocode: "10009", center_lat: 23.709, center_lon: 120.431 },
    CountyDataset { name: "嘉義市", code_3d: "057", code_7d: "059", county_geocode: "10020", center_lat: 23.480, center_lon: 120.449 },
    CountyDataset { name: "嘉義縣", code_3d: "029", code_7d: "031", county_geocode: "10010", center_lat: 23.458, center_lon: 120.574 },
    CountyDataset { name: "臺南市", code_3d: "077", code_7d: "079", county_geocode: "67", center_lat: 22.999, center_lon: 120.227 },
    CountyDataset { name: "高雄市", code_3d: "065", code_7d: "067", county_geocode: "64", center_lat: 22.627, center_lon: 120.301 },
    CountyDataset { name: "屏東縣", code_3d: "033", code_7d: "035", county_geocode: "10013", center_lat: 22.551, center_lon: 120.548 },
    CountyDataset { name: "宜蘭縣", code_3d: "001", code_7d: "003", county_geocode: "10002", center_lat: 24.702, center_lon: 121.737 },
    CountyDataset { name: "花蓮縣", code_3d: "041", code_7d: "043", county_geocode: "10015", center_lat: 23.987, center_lon: 121.601 },
    CountyDataset { name: "臺東縣", code_3d: "037", code_7d: "039", county_geocode: "10014", center_lat: 22.758, center_lon: 121.144 },
    CountyDataset { name: "澎湖縣", code_3d: "045", code_7d: "047", county_geocode: "10016", center_lat: 23.571, center_lon: 119.579 },
    CountyDataset { name: "金門縣", code_3d: "085", code_7d: "087", county_geocode: "09020", center_lat: 24.436, center_lon: 118.318 },
    CountyDataset { name: "連江縣", code_3d: "081", code_7d: "083", county_geocode: "09007", center_lat: 26.150, center_lon: 119.928 },
];

pub fn normalize_tw(input: &str) -> String {
    input.trim().replace('台', "臺")
}

pub fn find_county_dataset(county: &str) -> Option<&'static CountyDataset> {
    let norm = normalize_tw(county);
    COUNTIES.iter().find(|c| c.name == norm)
}

/// Return top `limit` nearest counties to a WGS84 coordinate.
pub fn nearest_counties(lat: f64, lon: f64, limit: usize) -> Vec<&'static CountyDataset> {
    let mut ranked: Vec<(&'static CountyDataset, f64)> = COUNTIES
        .iter()
        .map(|c| (c, haversine_km(lat, lon, c.center_lat, c.center_lon)))
        .collect();
    ranked.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    ranked.into_iter().take(limit).map(|(c, _)| c).collect()
}

/// Canonical 7-digit Taiwan_Geocode_103 from CWA 7 or 8 digit geocode.
pub fn to_geocode_7(geocode: &str) -> String {
    let trimmed = geocode.trim();
    if trimmed.len() == 8 && trimmed.ends_with('0') {
        trimmed[..7].to_string()
    } else {
        trimmed.to_string()
    }
}

const COASTAL_TOWNSHIPS: &[(&str, &str)] = &[
    ("基隆市", "中正區"), ("基隆市", "仁愛區"), ("基隆市", "中山區"), ("基隆市", "安樂區"),
    ("新北市", "淡水區"), ("新北市", "三芝區"), ("新北市", "石門區"), ("新北市", "金山區"),
    ("新北市", "萬里區"), ("新北市", "瑞芳區"), ("新北市", "貢寮區"), ("新北市", "八里區"),
    ("新北市", "林口區"),
    ("桃園市", "蘆竹區"), ("桃園市", "大園區"), ("桃園市", "觀音區"), ("桃園市", "新屋區"),
    ("新竹市", "北區"), ("新竹市", "香山區"),
    ("新竹縣", "新豐鄉"), ("新竹縣", "竹北市"),
    ("苗栗縣", "竹南鎮"), ("苗栗縣", "後龍鎮"), ("苗栗縣", "通霄鎮"), ("苗栗縣", "苑裡鎮"),
    ("臺中市", "大安區"), ("臺中市", "大甲區"), ("臺中市", "清水區"), ("臺中市", "梧棲區"),
    ("臺中市", "龍井區"),
    ("彰化縣", "伸港鄉"), ("彰化縣", "線西鄉"), ("彰化縣", "鹿港鎮"), ("彰化縣", "福興鄉"),
    ("彰化縣", "芳苑鄉"), ("彰化縣", "大城鄉"),
    ("雲林縣", "麥寮鄉"), ("雲林縣", "臺西鄉"), ("雲林縣", "四湖鄉"), ("雲林縣", "口湖鄉"),
    ("嘉義縣", "東石鄉"), ("嘉義縣", "布袋鎮"),
    ("臺南市", "北門區"), ("臺南市", "將軍區"), ("臺南市", "七股區"), ("臺南市", "安南區"),
    ("臺南市", "安平區"), ("臺南市", "南區"),
    ("高雄市", "茄萣區"), ("高雄市", "永安區"), ("高雄市", "彌陀區"), ("高雄市", "梓官區"),
    ("高雄市", "楠梓區"), ("高雄市", "左營區"), ("高雄市", "鼓山區"), ("高雄市", "旗津區"),
    ("高雄市", "小港區"), ("高雄市", "林園區"),
    ("屏東縣", "新園鄉"), ("屏東縣", "東港鎮"), ("屏東縣", "林邊鄉"), ("屏東縣", "佳冬鄉"),
    ("屏東縣", "枋寮鄉"), ("屏東縣", "枋山鄉"), ("屏東縣", "車城鄉"), ("屏東縣", "恆春鎮"),
    ("屏東縣", "滿州鄉"), ("屏東縣", "牡丹鄉"), ("屏東縣", "琉球鄉"),
    ("宜蘭縣", "頭城鎮"), ("宜蘭縣", "壯圍鄉"), ("宜蘭縣", "五結鄉"), ("宜蘭縣", "蘇澳鎮"),
    ("宜蘭縣", "南澳鄉"),
    ("花蓮縣", "秀林鄉"), ("花蓮縣", "新城鄉"), ("花蓮縣", "花蓮市"), ("花蓮縣", "吉安鄉"),
    ("花蓮縣", "壽豐鄉"), ("花蓮縣", "豐濱鄉"),
    ("臺東縣", "長濱鄉"), ("臺東縣", "成功鎮"), ("臺東縣", "東河鄉"), ("臺東縣", "卑南鄉"),
    ("臺東縣", "臺東市"), ("臺東縣", "太麻里鄉"), ("臺東縣", "大武鄉"), ("臺東縣", "達仁鄉"),
    ("臺東縣", "綠島鄉"), ("臺東縣", "蘭嶼鄉"),
];

const MOUNTAIN_TOWNSHIPS: &[(&str, &str)] = &[
    ("臺北市", "北投區"), ("臺北市", "士林區"), ("臺北市", "內湖區"), ("臺北市", "南港區"),
    ("臺北市", "文山區"),
    ("新北市", "烏來區"), ("新北市", "坪林區"), ("新北市", "石碇區"), ("新北市", "平溪區"),
    ("新北市", "雙溪區"), ("新北市", "三峽區"), ("新北市", "新店區"), ("新北市", "汐止區"),
    ("桃園市", "復興區"), ("桃園市", "大溪區"),
    ("新竹縣", "尖石鄉"), ("新竹縣", "五峰鄉"), ("新竹縣", "關西鎮"), ("新竹縣", "橫山鄉"),
    ("苗栗縣", "泰安鄉"), ("苗栗縣", "南庄鄉"), ("苗栗縣", "獅潭鄉"), ("苗栗縣", "大湖鄉"),
    ("臺中市", "和平區"), ("臺中市", "新社區"), ("臺中市", "東勢區"), ("臺中市", "太平區"),
    ("南投縣", "仁愛鄉"), ("南投縣", "信義鄉"), ("南投縣", "魚池鄉"), ("南投縣", "水里鄉"),
    ("南投縣", "鹿谷鄉"), ("南投縣", "國姓鄉"), ("南投縣", "埔里鎮"), ("南投縣", "竹山鎮"),
    ("雲林縣", "古坑鄉"),
    ("嘉義縣", "阿里山鄉"), ("嘉義縣", "梅山鄉"), ("嘉義縣", "竹崎鄉"), ("嘉義縣", "番路鄉"),
    ("嘉義縣", "大埔鄉"),
    ("臺南市", "南化區"), ("臺南市", "楠西區"), ("臺南市", "白河區"), ("臺南市", "東山區"),
    ("高雄市", "桃源區"), ("高雄市", "那瑪夏區"), ("高雄市", "茂林區"), ("高雄市", "六龜區"),
    ("高雄市", "甲仙區"),
    ("屏東縣", "三地門鄉"), ("屏東縣", "霧臺鄉"), ("屏東縣", "瑪家鄉"), ("屏東縣", "泰武鄉"),
    ("屏東縣", "來義鄉"), ("屏東縣", "春日鄉"), ("屏東縣", "獅子鄉"), ("屏東縣", "牡丹鄉"),
    ("宜蘭縣", "大同鄉"), ("宜蘭縣", "南澳鄉"),
    ("花蓮縣", "秀林鄉"), ("花蓮縣", "萬榮鄉"), ("花蓮縣", "卓溪鄉"),
    ("臺東縣", "海端鄉"), ("臺東縣", "延平鄉"), ("臺東縣", "金峰鄉"), ("臺東縣", "達仁鄉"),
];

const PURE_MOUNTAIN_TOWNSHIPS: &[(&str, &str)] = &[
    ("新北市", "烏來區"),
    ("桃園市", "復興區"),
    ("新竹縣", "尖石鄉"), ("新竹縣", "五峰鄉"),
    ("苗栗縣", "泰安鄉"),
    ("臺中市", "和平區"),
    ("南投縣", "仁愛鄉"), ("南投縣", "信義鄉"),
    ("嘉義縣", "阿里山鄉"),
    ("高雄市", "桃源區"), ("高雄市", "那瑪夏區"), ("高雄市", "茂林區"),
    ("屏東縣", "三地門鄉"), ("屏東縣", "霧臺鄉"), ("屏東縣", "瑪家鄉"), ("屏東縣", "泰武鄉"),
    ("屏東縣", "來義鄉"), ("屏東縣", "春日鄉"), ("屏東縣", "獅子鄉"), ("屏東縣", "牡丹鄉"),
    ("宜蘭縣", "大同鄉"), ("宜蘭縣", "南澳鄉"),
    ("花蓮縣", "秀林鄉"), ("花蓮縣", "萬榮鄉"), ("花蓮縣", "卓溪鄉"),
    ("臺東縣", "海端鄉"), ("臺東縣", "延平鄉"), ("臺東縣", "金峰鄉"), ("臺東縣", "達仁鄉"),
];

pub fn is_coastal_township(county: &str, township: &str) -> bool {
    let c = normalize_tw(county);
    let t = normalize_tw(township);
    if matches!(c.as_str(), "澎湖縣" | "金門縣" | "連江縣") {
        return true;
    }
    COASTAL_TOWNSHIPS.iter().any(|&(cc, tt)| cc == c && tt == t)
}

pub fn is_mountain_township(county: &str, township: &str) -> bool {
    let c = normalize_tw(county);
    let t = normalize_tw(township);
    MOUNTAIN_TOWNSHIPS.iter().any(|&(cc, tt)| cc == c && tt == t)
}

pub fn is_plain_township(county: &str, township: &str) -> bool {
    let c = normalize_tw(county);
    let t = normalize_tw(township);
    !PURE_MOUNTAIN_TOWNSHIPS.iter().any(|&(cc, tt)| cc == c && tt == t)
}

pub fn belongs_to_special_region(county: &str, township: &str, region_desc: &str) -> bool {
    let c = normalize_tw(county);
    let t = normalize_tw(township);
    let r = normalize_tw(region_desc);

    if r.contains("恆春半島") {
        return c == "屏東縣"
            && matches!(t.as_str(), "恆春鎮" | "車城鄉" | "滿州鄉" | "牡丹鄉" | "枋山鄉" | "獅子鄉");
    }
    if r.contains("蘭嶼綠島") || r.contains("綠島蘭嶼") {
        return c == "臺東縣" && matches!(t.as_str(), "蘭嶼鄉" | "綠島鄉");
    }
    if r.contains("蘭嶼") && !r.contains("臺東") {
        return c == "臺東縣" && t == "蘭嶼鄉";
    }
    if r.contains("綠島") && !r.contains("臺東") {
        return c == "臺東縣" && t == "綠島鄉";
    }
    if r.contains("基隆北海岸") || r.contains("北海岸") {
        return c == "基隆市"
            || (c == "新北市"
                && matches!(
                    t.as_str(),
                    "淡水區" | "三芝區" | "石門區" | "金山區" | "萬里區" | "瑞芳區" | "貢寮區"
                ));
    }
    if r.contains("大臺北") {
        let in_taipei = c == "臺北市" || c == "新北市";
        if !in_taipei {
            return false;
        }
        if r.contains("山區") {
            return is_mountain_township(&c, &t);
        }
        return true;
    }
    false
}

pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    r * c
}
