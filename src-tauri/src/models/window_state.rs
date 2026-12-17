use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Saved desktop window position and logical/physical geometry stored independently in `window-state.json`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowGeometry {
    /// Physical outer position X in screen coordinates.
    pub x: i32,
    /// Physical outer position Y in screen coordinates.
    pub y: i32,
    /// Physical inner width (0 means use default).
    pub width: u32,
    /// Physical inner height (0 means use default).
    pub height: u32,
    /// Monitor scale factor at the time of capture.
    pub scale_factor: f64,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            scale_factor: 1.0,
        }
    }
}

/// Root persisted map of window label -> desktop geometry.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowStateMap {
    pub schema_version: u32,
    pub windows: HashMap<String, WindowGeometry>,
}
