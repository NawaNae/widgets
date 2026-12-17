//! Native OS window compositing effects (persistent acrylic blur, custom glass tint,
//! DWM rounded/square corners, borderless cleanup, transparent-glow shadow toggle,
//! click-through, and Win32 cursor hit-testing for selective hover-fade click-through).
//!
//! Architecture rule: ALL `unsafe` Win32 FFI calls in this repository are strictly isolated
//! inside this module with documented safety invariants.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use tauri::WebviewWindow;

#[cfg(not(target_os = "windows"))]
use crate::models::BackdropMode;
use crate::models::{ResolvedAppearance, WindowEffectState};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CachedWindowState {
    hwnd: usize,
    always_on_top: Option<bool>,
    skip_taskbar: Option<bool>,
    shadow: Option<bool>,
    click_through: Option<bool>,
    dwm_backdrop_disabled: bool,
    dwm_corner_pref: Option<u32>,
    dwm_border_cleared: bool,
    swca_policy: Option<(u32, (u8, u8, u8, u8))>,
}

fn effect_cache() -> &'static Mutex<HashMap<String, CachedWindowState>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedWindowState>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn read_cached_state(label: &str, hwnd: usize) -> CachedWindowState {
    let Ok(guard) = effect_cache().lock() else {
        return CachedWindowState {
            hwnd,
            ..Default::default()
        };
    };
    match guard.get(label) {
        Some(prev) if prev.hwnd == hwnd => prev.clone(),
        _ => CachedWindowState {
            hwnd,
            ..Default::default()
        },
    }
}

fn update_cached_state<F>(label: &str, hwnd: usize, f: F)
where
    F: FnOnce(&mut CachedWindowState),
{
    if let Ok(mut guard) = effect_cache().lock() {
        let entry = guard
            .entry(label.to_string())
            .or_insert_with(|| CachedWindowState {
                hwnd,
                ..Default::default()
            });
        if entry.hwnd != hwnd {
            *entry = CachedWindowState {
                hwnd,
                ..Default::default()
            };
        }
        f(entry);
    }
}

/// Clear cached native window state when a window is destroyed or explicitly reset.
pub fn clear_window_effect_cache(label: &str) {
    if let Ok(mut guard) = effect_cache().lock() {
        guard.remove(label);
    }
}

fn window_identity_key(window: &WebviewWindow) -> usize {
    #[cfg(target_os = "windows")]
    {
        window.hwnd().map(|h| h.0 as usize).unwrap_or(0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        1
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn is_glass_theme(theme: &str) -> bool {
    matches!(theme, "win11-acrylic" | "macos-vibrancy" | "win7-aero")
}

/// Parse `#RRGGBB` or `#RGB` into `(r, g, b)`.
pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        return Some((r, g, b));
    }
    if clean.len() == 3 {
        let r = u8::from_str_radix(&clean[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&clean[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&clean[2..3], 16).ok()? * 17;
        return Some((r, g, b));
    }
    None
}

/// Cursor position in logical CSS pixels relative to the window's client top-left,
/// plus whether the primary mouse button is currently pressed (to preserve active drags).
#[derive(Debug, Clone, Copy)]
pub struct WindowCursorSample {
    pub inside: bool,
    pub logical_x: f64,
    pub logical_y: f64,
    pub lbutton_down: bool,
}

/// Apply native backdrop, corner preference, shadow policy, always-on-top, and taskbar visibility.
/// Returns `WindowEffectState` so the View can align its CSS `--radius-shell` pixel-for-pixel
/// with the OS clip region and avoid protruding blur corners.
pub fn apply_window_effects(
    window: &WebviewWindow,
    appearance: &ResolvedAppearance,
    apply_taskbar_policy: bool,
    circular_mask: bool,
) -> WindowEffectState {
    let label = window.label();
    let hwnd_key = window_identity_key(window);
    let prev = read_cached_state(label, hwnd_key);

    if prev.always_on_top != Some(appearance.always_on_top) {
        let _ = window.set_always_on_top(appearance.always_on_top);
        update_cached_state(label, hwnd_key, |s| {
            s.always_on_top = Some(appearance.always_on_top);
        });
    }
    if apply_taskbar_policy && prev.skip_taskbar != Some(appearance.hide_from_taskbar) {
        let _ = window.set_skip_taskbar(appearance.hide_from_taskbar);
        update_cached_state(label, hwnd_key, |s| {
            s.skip_taskbar = Some(appearance.hide_from_taskbar);
        });
    }

    // On Windows 11, tao's undecorated shadow mode (`MARKER_UNDECORATED_SHADOW`) adds a 1-2px
    // `top_inset` inside WM_NCCALCSIZE. Combined with transparent WebView2 + DWMWA_COLOR_NONE,
    // that exposed non-client strip renders as a 1px horizontal black line along the top edge.
    // Disabling undecorated shadow on Windows keeps client_rect flush with the window rect while
    // preserving Win11 DWMWCP_ROUND corners and edge resizing.
    #[cfg(target_os = "windows")]
    let enable_shadow = false;
    #[cfg(not(target_os = "windows"))]
    let enable_shadow =
        appearance.backdrop_mode != BackdropMode::TransparentGlow && !circular_mask;
    if prev.shadow != Some(enable_shadow) {
        let _ = window.set_shadow(enable_shadow);
        update_cached_state(label, hwnd_key, |s| {
            s.shadow = Some(enable_shadow);
        });
    }

    #[cfg(target_os = "windows")]
    {
        win32::apply_windows_effects(window, appearance, false, circular_mask)
    }

    #[cfg(target_os = "macos")]
    {
        macos::apply_macos_effects(window, appearance, circular_mask)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        use crate::models::CornerStyle;
        let _ = (window, appearance, circular_mask);
        WindowEffectState {
            native_corner_radius_px: match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => None,
            },
            supports_native_round: false,
        }
    }
}

/// Temporarily suspend or restore native SWCA acrylic blur while the window is in hover-fade
/// transparent state, so moving the cursor in genuinely reveals the desktop/windows behind it.
pub fn set_hover_acrylic_suppressed(
    window: &WebviewWindow,
    appearance: &ResolvedAppearance,
    suppressed: bool,
    circular_mask: bool,
) {
    #[cfg(target_os = "windows")]
    {
        let _ = win32::apply_windows_effects(window, appearance, suppressed, circular_mask);
    }
    #[cfg(target_os = "macos")]
    {
        if suppressed {
            let _ = window_vibrancy::clear_vibrancy(window);
        } else {
            let _ = macos::apply_macos_effects(window, appearance, circular_mask);
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (window, appearance, suppressed, circular_mask);
    }
}

/// Sample the OS cursor relative to `window` without installing global mouse hooks.
pub fn query_cursor_in_window(window: &WebviewWindow) -> Option<WindowCursorSample> {
    #[cfg(target_os = "windows")]
    {
        win32::query_cursor_in_window(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        None
    }
}

/// Enable or disable mouse click-through (`WS_EX_TRANSPARENT` on Windows / `ignoresMouseEvents` on macOS).
pub fn apply_click_through(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
    let label = window.label();
    let hwnd_key = window_identity_key(window);
    let prev = read_cached_state(label, hwnd_key);
    if prev.click_through == Some(enabled) {
        return Ok(());
    }
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| format!("設定滑鼠穿透失敗: {}", e))?;
    update_cached_state(label, hwnd_key, |s| {
        s.click_through = Some(enabled);
    });
    Ok(())
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};

    use tauri::WebviewWindow;
    use windows_sys::Win32::Foundation::{BOOL, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::System::LibraryLoader::{
        GetModuleHandleA, GetProcAddress, LoadLibraryA,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos};

    use super::{
        is_glass_theme, parse_hex_rgb, read_cached_state, update_cached_state, WindowCursorSample,
    };
    use crate::models::{BackdropMode, CornerStyle, ResolvedAppearance, WindowEffectState};

    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;

    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;

    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWCP_ROUND: u32 = 2;

    const DWMSBT_DISABLE: u32 = 1;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut c_void,
        cb_data: usize,
    }

    type SwcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
    const WCA_ACCENT_POLICY: u32 = 19;

    fn windows_build_number() -> u32 {
        static BUILD: OnceLock<u32> = OnceLock::new();
        *BUILD.get_or_init(|| windows_version::OsVersion::current().build)
    }

    fn dwm_apply_mutex() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    /// Resolve `user32.dll!SetWindowCompositionAttribute` once per process without leaking
    /// repeated `LoadLibraryA` module reference counts or contending on the Windows Loader Lock.
    fn cached_swca_fn() -> Option<SwcaFn> {
        static SWCA: OnceLock<Option<SwcaFn>> = OnceLock::new();
        *SWCA.get_or_init(|| {
            // SAFETY: `user32.dll` is already loaded in every GUI process; `GetModuleHandleA`
            // does not increment refcount, and `LoadLibraryA` fallback runs at most once per process.
            // The returned symbol pointer is null-checked and transmuted to its exact Win32 ABI signature.
            unsafe {
                let mut module = GetModuleHandleA(b"user32.dll\0".as_ptr());
                if module.is_null() {
                    module = LoadLibraryA(b"user32.dll\0".as_ptr());
                }
                if module.is_null() {
                    return None;
                }
                let proc = GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr())?;
                Some(std::mem::transmute::<_, SwcaFn>(proc))
            }
        })
    }

    pub fn query_cursor_in_window(window: &WebviewWindow) -> Option<WindowCursorSample> {
        let raw_hwnd = window.hwnd().ok()?;
        let hwnd: HWND = raw_hwnd.0 as HWND;
        let scale = window.scale_factor().unwrap_or(1.0).max(0.5);

        let mut pt = POINT { x: 0, y: 0 };
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };

        // SAFETY: `pt` and `rect` are valid stack-allocated Win32 structs and `hwnd` is a live
        // top-level window handle managed by Tauri. `GetCursorPos`, `ScreenToClient`,
        // `GetClientRect`, and `GetAsyncKeyState` are standard read-only Win32 queries.
        unsafe {
            if GetCursorPos(&mut pt) == 0 {
                return None;
            }
            if ScreenToClient(hwnd, &mut pt) == 0 {
                return None;
            }
            if GetClientRect(hwnd, &mut rect) == 0 {
                return None;
            }
            let lbutton_down = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
            let inside = pt.x >= rect.left
                && pt.x < rect.right
                && pt.y >= rect.top
                && pt.y < rect.bottom;

            Some(WindowCursorSample {
                inside,
                logical_x: (pt.x as f64) / scale,
                logical_y: (pt.y as f64) / scale,
                lbutton_down,
            })
        }
    }

    pub fn apply_windows_effects(
        window: &WebviewWindow,
        appearance: &ResolvedAppearance,
        suppress_acrylic: bool,
        circular_mask: bool,
    ) -> WindowEffectState {
        let build = windows_build_number();
        let is_win11 = build >= 22000;
        let has_dwm_backdrop_api = build >= 22523;
        let has_swca = build >= 17763;

        let Ok(raw_hwnd) = window.hwnd() else {
            return WindowEffectState {
                native_corner_radius_px: None,
                supports_native_round: is_win11,
            };
        };
        let hwnd: HWND = raw_hwnd.0 as HWND;
        let hwnd_key = raw_hwnd.0 as usize;
        let label = window.label();

        // Windows 11 DWM SWCA acrylic always blurs the full rectangular HWND (ignoring GDI HRGN).
        // When `circular_mask` is active (frameless circular analog clock), disable native rectangular
        // SWCA so zero square blur box appears behind the circular frosted-glass dial.
        let wants_native_acrylic = is_glass_theme(&appearance.theme)
            && appearance.backdrop_mode == BackdropMode::Acrylic
            && has_swca
            && !circular_mask;
        let use_native_acrylic = wants_native_acrylic && !suppress_acrylic;

        let desired_corner_pref = match (appearance.corner_style, wants_native_acrylic) {
            (CornerStyle::Square, _) => DWMWCP_DONOTROUND,
            (CornerStyle::Rounded, true) => DWMWCP_ROUND,
            (CornerStyle::Rounded, false) => DWMWCP_DONOTROUND,
        };

        let desired_swca: (u32, (u8, u8, u8, u8)) = if use_native_acrylic {
            // Keep SWCA tint alpha at 1 (minimum required for acrylic blur pipeline) so CSS
            // `--surface-shell` & `--glass-opacity` remain the single source of truth for tint,
            // while aligning the RGB hint with any user-selected custom glass background color.
            let (r, g, b) = appearance
                .glass_bg_color
                .as_deref()
                .and_then(parse_hex_rgb)
                .unwrap_or_else(|| match appearance.theme.as_str() {
                    "win7-aero" => (18u8, 46u8, 80u8),
                    "macos-vibrancy" => (26u8, 33u8, 49u8),
                    _ => (20u8, 26u8, 36u8),
                });
            (ACCENT_ENABLE_ACRYLICBLURBEHIND, (r, g, b, 1u8))
        } else {
            (ACCENT_DISABLED, (0u8, 0u8, 0u8, 0u8))
        };

        // Serialize DWM/SWCA writes across worker threads and skip every unchanged attribute so
        // rapid CSS-only color/opacity drags invoke zero redundant Win32 compositor calls.
        let _dwm_guard = dwm_apply_mutex().lock();
        let prev = read_cached_state(label, hwnd_key);

        // 1. Always disable Win11 DWMWA_SYSTEMBACKDROP_TYPE once per HWND so Windows never overrides
        //    SWCA with focus-dependent acrylic (which turns solid opaque on blur).
        if has_dwm_backdrop_api && !prev.dwm_backdrop_disabled {
            let disable = DWMSBT_DISABLE;
            // SAFETY: `hwnd` is a valid top-level window handle owned by Tauri; `disable` is a
            // stack-allocated u32 with exact size 4 bytes matching DWMWA_SYSTEMBACKDROP_TYPE.
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &disable as *const u32 as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
            update_cached_state(label, hwnd_key, |s| s.dwm_backdrop_disabled = true);
        }

        // 2. Align OS window corner clip with CSS border-radius and strip the extra Win11 DWM
        //    outer border line only when corner preference changes or border hasn't been cleared yet.
        if is_win11 {
            if prev.dwm_corner_pref != Some(desired_corner_pref) {
                // SAFETY: `hwnd` is valid; `desired_corner_pref` is a stack-allocated u32
                // matching DWMWA_WINDOW_CORNER_PREFERENCE.
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        &desired_corner_pref as *const u32 as *const c_void,
                        std::mem::size_of::<u32>() as u32,
                    );
                }
                update_cached_state(label, hwnd_key, |s| {
                    s.dwm_corner_pref = Some(desired_corner_pref);
                });
            }
            if !prev.dwm_border_cleared {
                let no_border = DWMWA_COLOR_NONE;
                // SAFETY: `hwnd` is valid; `no_border` is a stack-allocated u32
                // matching DWMWA_BORDER_COLOR.
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_BORDER_COLOR,
                        &no_border as *const u32 as *const c_void,
                        std::mem::size_of::<u32>() as u32,
                    );
                }
                update_cached_state(label, hwnd_key, |s| s.dwm_border_cleared = true);
            }
        }

        // 3. Apply persistent SWCA acrylic only when accent state or tint RGB actually changed.
        if has_swca && prev.swca_policy != Some(desired_swca) {
            set_swca_accent(hwnd, desired_swca.0, desired_swca.1);
            update_cached_state(label, hwnd_key, |s| {
                s.swca_policy = Some(desired_swca);
            });
        }
        drop(_dwm_guard);

        let native_corner_radius_px = if circular_mask {
            None
        } else {
            match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => {
                    if wants_native_acrylic {
                        // Win11 DWMWCP_ROUND clips at 8px; Win10 SWCA has no native rounded clip -> 0px
                        Some(if is_win11 { 8 } else { 0 })
                    } else {
                        None
                    }
                }
            }
        };

        WindowEffectState {
            native_corner_radius_px,
            supports_native_round: is_win11,
        }
    }

    fn set_swca_accent(hwnd: HWND, accent_state: u32, rgba: (u8, u8, u8, u8)) {
        let Some(swca) = cached_swca_fn() else {
            return;
        };

        let (r, g, b, a) = rgba;
        let gradient_color =
            (r as u32) | ((g as u32) << 8) | ((b as u32) << 16) | ((a as u32) << 24);

        let mut policy = AccentPolicy {
            accent_state,
            accent_flags: 0,
            gradient_color,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            pv_data: &mut policy as *mut AccentPolicy as *mut c_void,
            cb_data: std::mem::size_of::<AccentPolicy>(),
        };

        // SAFETY: `swca` is the cached `user32.dll!SetWindowCompositionAttribute` entry point;
        // `hwnd` is a valid top-level window handle and `data`/`policy` live on the stack for the
        // entire synchronous Win32 call.
        unsafe {
            let _ = swca(hwnd, &mut data);
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use tauri::WebviewWindow;
    use window_vibrancy::{apply_vibrancy, clear_vibrancy, NSVisualEffectMaterial};

    use super::is_glass_theme;
    use crate::models::{BackdropMode, CornerStyle, ResolvedAppearance, WindowEffectState};

    pub fn apply_macos_effects(
        window: &WebviewWindow,
        appearance: &ResolvedAppearance,
        circular_mask: bool,
    ) -> WindowEffectState {
        let _ = clear_vibrancy(window);
        let use_native = is_glass_theme(&appearance.theme)
            && appearance.backdrop_mode == BackdropMode::Acrylic;
        let radius = if circular_mask {
            let scale = window.scale_factor().unwrap_or(1.0).max(0.5);
            window
                .inner_size()
                .ok()
                .map(|sz| (sz.width.min(sz.height) as f64) / scale / 2.0)
                .unwrap_or(136.0)
        } else {
            match appearance.corner_style {
                CornerStyle::Square => 0.0,
                CornerStyle::Rounded => 16.0,
            }
        };
        if use_native {
            let _ = apply_vibrancy(
                window,
                NSVisualEffectMaterial::HudWindow,
                None,
                Some(radius),
            );
        }
        WindowEffectState {
            native_corner_radius_px: if circular_mask {
                None
            } else {
                match appearance.corner_style {
                    CornerStyle::Square => Some(0),
                    CornerStyle::Rounded => if use_native { Some(16) } else { None },
                }
            },
            supports_native_round: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_hex_rgb;

    #[test]
    fn parses_six_and_three_digit_hex_colors() {
        assert_eq!(parse_hex_rgb("#141e30"), Some((20, 30, 48)));
        assert_eq!(parse_hex_rgb("60CDFF"), Some((96, 205, 255)));
        assert_eq!(parse_hex_rgb("#fff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_rgb("invalid"), None);
    }
}
