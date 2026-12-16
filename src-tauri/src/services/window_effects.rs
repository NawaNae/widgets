//! Native OS window compositing effects (persistent acrylic blur, DWM rounded/square corners,
//! borderless cleanup, transparent-glow shadow toggle, and click-through).
//!
//! Architecture rule: ALL `unsafe` Win32 FFI calls in this repository are strictly isolated
//! inside this module with documented safety invariants.

use tauri::WebviewWindow;

use crate::models::{BackdropMode, ResolvedAppearance, WindowEffectState};

fn is_glass_theme(theme: &str) -> bool {
    matches!(theme, "win11-acrylic" | "macos-vibrancy" | "win7-aero")
}

/// Apply native backdrop, corner preference, shadow policy, always-on-top, and taskbar visibility.
/// Returns `WindowEffectState` so the View can align its CSS `--radius-shell` pixel-for-pixel
/// with the OS clip region and avoid protruding blur corners.
pub fn apply_window_effects(
    window: &WebviewWindow,
    appearance: &ResolvedAppearance,
    apply_taskbar_policy: bool,
) -> WindowEffectState {
    let _ = window.set_always_on_top(appearance.always_on_top);
    if apply_taskbar_policy {
        let _ = window.set_skip_taskbar(appearance.hide_from_taskbar);
    }

    // Disable OS window drop shadow in TransparentGlow mode so zero rectangular frame surrounds floating content.
    let enable_shadow = appearance.backdrop_mode != BackdropMode::TransparentGlow;
    let _ = window.set_shadow(enable_shadow);

    #[cfg(target_os = "windows")]
    {
        win32::apply_windows_effects(window, appearance)
    }

    #[cfg(target_os = "macos")]
    {
        macos::apply_macos_effects(window, appearance)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        use crate::models::CornerStyle;
        let _ = (window, appearance);
        WindowEffectState {
            native_corner_radius_px: match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => None,
            },
            supports_native_round: false,
        }
    }
}

/// Enable or disable mouse click-through (`WS_EX_TRANSPARENT` on Windows / `ignoresMouseEvents` on macOS).
pub fn apply_click_through(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
    window
        .set_ignore_cursor_events(enabled)
        .map_err(|e| format!("設定滑鼠穿透失敗: {}", e))
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ffi::c_void;

    use tauri::WebviewWindow;
    use windows_sys::Win32::Foundation::{BOOL, HWND};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    use super::is_glass_theme;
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

    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
    const WCA_ACCENT_POLICY: u32 = 19;

    pub fn apply_windows_effects(
        window: &WebviewWindow,
        appearance: &ResolvedAppearance,
    ) -> WindowEffectState {
        let os = windows_version::OsVersion::current();
        let is_win11 = os.build >= 22000;
        let has_dwm_backdrop_api = os.build >= 22523;
        let has_swca = os.build >= 17763;

        let Ok(raw_hwnd) = window.hwnd() else {
            return WindowEffectState {
                native_corner_radius_px: None,
                supports_native_round: is_win11,
            };
        };
        let hwnd: HWND = raw_hwnd.0 as HWND;

        let use_native_acrylic = is_glass_theme(&appearance.theme)
            && appearance.backdrop_mode == BackdropMode::Acrylic
            && has_swca;

        // 1. Always disable Win11 DWMWA_SYSTEMBACKDROP_TYPE so Windows never overrides SWCA
        //    with focus-dependent acrylic (which turns solid opaque whenever the widget loses focus).
        if has_dwm_backdrop_api {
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
        }

        // 2. Align OS window corner clip with CSS border-radius and strip the extra Win11 DWM
        //    outer border line so the widget's CSS border stays uniform on all four edges.
        if is_win11 {
            let corner_pref = match (appearance.corner_style, use_native_acrylic) {
                (CornerStyle::Square, _) => DWMWCP_DONOTROUND,
                (CornerStyle::Rounded, true) => DWMWCP_ROUND,
                // When native acrylic is off (PureGlass, TransparentGlow, or solid theme), keep HWND
                // unclipped so transparent WebView2 renders crisp anti-aliased CSS border-radius.
                (CornerStyle::Rounded, false) => DWMWCP_DONOTROUND,
            };
            let no_border = DWMWA_COLOR_NONE;
            // SAFETY: `hwnd` is valid; `corner_pref` and `no_border` are stack-allocated u32 values
            // matching DWMWA_WINDOW_CORNER_PREFERENCE and DWMWA_BORDER_COLOR.
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner_pref as *const u32 as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_BORDER_COLOR,
                    &no_border as *const u32 as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }

        // 3. Apply persistent SWCA acrylic (stays translucent when unfocused AND avoids the
        //    deprecated Win11 ACCENT_ENABLE_BLURBEHIND flicker/opaque bug on Win7 Aero theme).
        if has_swca {
            if use_native_acrylic {
                // Keep SWCA tint alpha at 1 (minimum required for acrylic blur pipeline) so CSS
                // `--surface-shell` & `--glass-opacity` remain the single source of truth for tint.
                let tint = match appearance.theme.as_str() {
                    "win7-aero" => (18u8, 46u8, 80u8, 1u8),
                    "macos-vibrancy" => (26u8, 33u8, 49u8, 1u8),
                    _ => (20u8, 26u8, 36u8, 1u8),
                };
                set_swca_accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, Some(tint));
            } else {
                set_swca_accent(hwnd, ACCENT_DISABLED, None);
            }
        }

        let native_corner_radius_px = match appearance.corner_style {
            CornerStyle::Square => Some(0),
            CornerStyle::Rounded => {
                if use_native_acrylic {
                    // Win11 DWMWCP_ROUND clips at 8px; Win10 SWCA has no native rounded clip -> 0px
                    Some(if is_win11 { 8 } else { 0 })
                } else {
                    None
                }
            }
        };

        WindowEffectState {
            native_corner_radius_px,
            supports_native_round: is_win11,
        }
    }

    fn set_swca_accent(hwnd: HWND, accent_state: u32, rgba: Option<(u8, u8, u8, u8)>) {
        type SwcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

        // SAFETY: Loading user32.dll and resolving SetWindowCompositionAttribute by exact C signature.
        // The function pointer is null-checked before invocation and operates on valid stack structs.
        unsafe {
            let module = LoadLibraryA(b"user32.dll\0".as_ptr());
            if module.is_null() {
                return;
            }
            let proc = GetProcAddress(module, b"SetWindowCompositionAttribute\0".as_ptr());
            let Some(func_ptr) = proc else {
                return;
            };
            let swca: SwcaFn = std::mem::transmute(func_ptr);

            let (r, g, b, a) = rgba.unwrap_or((0, 0, 0, 0));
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
    ) -> WindowEffectState {
        let _ = clear_vibrancy(window);
        let use_native = is_glass_theme(&appearance.theme)
            && appearance.backdrop_mode == BackdropMode::Acrylic;
        let radius = match appearance.corner_style {
            CornerStyle::Square => 0.0,
            CornerStyle::Rounded => 16.0,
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
            native_corner_radius_px: match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => if use_native { Some(16) } else { None },
            },
            supports_native_round: true,
        }
    }
}
