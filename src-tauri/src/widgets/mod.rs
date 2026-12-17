use serde::{Deserialize, Serialize};

/// Descriptor for a desktop widget tool hosted in this multi-window suite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetDescriptor {
    pub id: String,
    pub window_label: String,
    pub title: String,
    pub description: String,
    pub default_width: f64,
    pub default_height: f64,
    pub implemented: bool,
}

pub fn builtin_widgets() -> Vec<WidgetDescriptor> {
    vec![
        WidgetDescriptor {
            id: "weather".to_string(),
            window_label: "main".to_string(),
            title: "臺灣鄉鎮天氣".to_string(),
            description: "鄉鎮預報、即時測站、陣風、環境部 AQI 與 NCDR 精準警特報".to_string(),
            default_width: 360.0,
            default_height: 376.0,
            implemented: true,
        },
        WidgetDescriptor {
            id: "calendar".to_string(),
            window_label: "widget-calendar".to_string(),
            title: "臺灣行事曆".to_string(),
            description: "同步政府辦公日曆表，自動標示國定假日紅字、連假與補行上班日".to_string(),
            default_width: 348.0,
            default_height: 392.0,
            implemented: true,
        },
        WidgetDescriptor {
            id: "clock".to_string(),
            window_label: "widget-clock".to_string(),
            title: "桌面時鐘".to_string(),
            description: "寫實實體鐘、玻璃實體鐘、電子鐘與純數字鐘，支援全透明光暈與滑鼠穿透"
                .to_string(),
            default_width: 300.0,
            default_height: 300.0,
            implemented: true,
        },
        WidgetDescriptor {
            id: "market".to_string(),
            window_label: "widget-market".to_string(),
            title: "台美股看盤".to_string(),
            description: "台股大盤、美股指數與多支自選個股總覽，支援分時曲線、K線、均線、量、KD、MACD 與獨立盯盤視窗"
                .to_string(),
            default_width: 380.0,
            default_height: 452.0,
            implemented: true,
        },
    ]
}

pub fn find_widget(id_or_label: &str) -> Option<WidgetDescriptor> {
    builtin_widgets()
        .into_iter()
        .find(|w| w.id == id_or_label || w.window_label == id_or_label)
}
