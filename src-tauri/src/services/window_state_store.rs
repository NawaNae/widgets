//! Independent window geometry persistence (`window-state.json`).
//!
//! Keeps desktop widget coordinates & sizes separated from `user-settings.json` so moving
//! windows never pollutes user preference diffs, and verifies monitor bounds on restore
//! so unplugging a secondary display never strands a widget off-screen.

use std::fs;
use std::path::PathBuf;

use tauri::{PhysicalPosition, WebviewWindow};

use crate::models::{WindowGeometry, WindowStateMap};
use crate::services::config_store::{atomic_write_string, config_dir};

const WINDOW_STATE_SCHEMA_VERSION: u32 = 1;

pub fn window_state_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("window-state.json"))
}

pub fn load_window_state_map() -> WindowStateMap {
    let Some(path) = window_state_path() else {
        return WindowStateMap {
            schema_version: WINDOW_STATE_SCHEMA_VERSION,
            ..Default::default()
        };
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return WindowStateMap {
            schema_version: WINDOW_STATE_SCHEMA_VERSION,
            ..Default::default()
        };
    };
    serde_json::from_str::<WindowStateMap>(&raw).unwrap_or(WindowStateMap {
        schema_version: WINDOW_STATE_SCHEMA_VERSION,
        ..Default::default()
    })
}

pub fn save_window_state_map(map: &WindowStateMap) -> Result<(), String> {
    let Some(path) = window_state_path() else {
        return Err("無法取得設定目錄".to_string());
    };
    let mut normalized = map.clone();
    normalized.schema_version = WINDOW_STATE_SCHEMA_VERSION;
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("序列化視窗位置失敗: {}", e))?;
    atomic_write_string(&path, &json)
}

/// Capture the current physical outer position & inner size of `window`.
pub fn capture_window_geometry(window: &WebviewWindow) -> Option<WindowGeometry> {
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    let scale = window.scale_factor().unwrap_or(1.0);
    // Ignore minimized / off-screen sentinel coordinates on Windows (-32000, -32000)
    if pos.x <= -10000 || pos.y <= -10000 || size.width < 80 || size.height < 60 {
        return None;
    }
    Some(WindowGeometry {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        scale_factor: scale,
    })
}

/// Pure check verifying that at least a visible portion of a saved window sits inside
/// one of the connected monitors' bounding boxes `(mx, my, mw, mh)`.
pub fn is_geometry_on_any_monitor(
    geom: &WindowGeometry,
    monitors: &[(i32, i32, u32, u32)],
) -> bool {
    if monitors.is_empty() {
        return false;
    }
    let w = geom.width.max(160) as i32;
    let h = geom.height.max(100) as i32;
    let min_overlap_x = 64.min(w);
    let min_overlap_y = 48.min(h);

    monitors.iter().any(|&(mx, my, mw, mh)| {
        let m_right = mx.saturating_add(mw as i32);
        let m_bottom = my.saturating_add(mh as i32);
        let w_right = geom.x.saturating_add(w);
        let w_bottom = geom.y.saturating_add(h);

        let overlap_x = w_right.min(m_right) - geom.x.max(mx);
        let overlap_y = w_bottom.min(m_bottom) - geom.y.max(my);
        overlap_x >= min_overlap_x && overlap_y >= min_overlap_y
    })
}

/// Restore saved outer position onto `window` if and only if it lies within a connected monitor.
pub fn restore_window_position_if_valid(window: &WebviewWindow, geom: &WindowGeometry) -> bool {
    let Ok(monitors) = window.available_monitors() else {
        return false;
    };
    let rects: Vec<(i32, i32, u32, u32)> = monitors
        .into_iter()
        .map(|m| {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width, s.height)
        })
        .collect();

    if !is_geometry_on_any_monitor(geom, &rects) {
        return false;
    }

    window
        .set_position(PhysicalPosition::new(geom.x, geom.y))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_window_geometry_against_connected_monitors() {
        let single = vec![(0, 0, 1920, 1080)];
        let visible = WindowGeometry {
            x: 1500,
            y: 120,
            width: 360,
            height: 400,
            scale_factor: 1.0,
        };
        assert!(is_geometry_on_any_monitor(&visible, &single));

        // Previously on disconnected second monitor at x = 2500
        let stranded = WindowGeometry {
            x: 2500,
            y: 120,
            width: 360,
            height: 400,
            scale_factor: 1.0,
        };
        assert!(!is_geometry_on_any_monitor(&stranded, &single));
    }
}
