//! Native OS window compositing effects (persistent acrylic blur, custom glass tint,
//! DWM rounded/square corners, borderless cleanup, transparent-glow shadow toggle,
//! click-through, Linux compositor blur detection + KDE/Deepin/Picom X11 blur region,
//! and Win32 cursor hit-testing for selective hover-fade click-through).
//!
//! Architecture rule: ALL `unsafe` OS FFI calls (Win32 / X11) in this repository are strictly
//! isolated inside this module with documented safety invariants.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use tauri::WebviewWindow;

#[cfg(target_os = "macos")]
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
    linux_blur_enabled: Option<bool>,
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
    #[cfg(target_os = "linux")]
    {
        linux_wm::window_identity_key(window)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = window;
        1
    }
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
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
    // `top_inset` inside WM_NCCALCSIZE, causing a top black line. On Linux (especially XFCE xfwm4),
    // native GTK shadows on undecorated transparent windows paint an unwanted rectangular box
    // around rounded/circular widgets. Only macOS NSWindow shadows conform cleanly to alpha masks.
    #[cfg(target_os = "macos")]
    let enable_shadow =
        appearance.backdrop_mode != BackdropMode::TransparentGlow && !circular_mask;
    #[cfg(not(target_os = "macos"))]
    let enable_shadow = false;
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

    #[cfg(target_os = "linux")]
    {
        linux_wm::apply_linux_effects(window, appearance, false, circular_mask)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        use crate::models::CornerStyle;
        let _ = (window, appearance, circular_mask);
        WindowEffectState {
            native_corner_radius_px: match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => None,
            },
            supports_native_round: false,
            supports_native_blur: false,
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
    #[cfg(target_os = "linux")]
    {
        let _ = linux_wm::apply_linux_effects(window, appearance, suppressed, circular_mask);
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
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
                supports_native_blur: has_swca,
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
            supports_native_blur: has_swca,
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
            supports_native_blur: true,
        }
    }
}

/// Pure Linux compositor / desktop-environment blur capability classifier.
/// Compiled on Linux and in unit tests across all platforms.
#[cfg(any(target_os = "linux", test))]
mod linux_detect {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum X11CompositorBlurKind {
        /// KDE KWin / Deepin DDE: honors `_KDE_NET_WM_BLUR_BEHIND_REGION` natively.
        KdeBlurProperty,
        /// Picom / Compton: supports blur when configured with a blur method.
        Picom,
        /// Compositors without app-requested blur-behind (XFCE xfwm4, GNOME Mutter,
        /// MATE Marco, Cinnamon Muffin, WSLg/XWayland, Openbox, or no compositor).
        Unsupported,
    }

    pub fn classify_x11_compositor(cm_name: Option<&str>, desktop_env: &str) -> X11CompositorBlurKind {
        let cm = cm_name.unwrap_or("").to_ascii_lowercase();
        if cm.contains("kwin") || cm.contains("deepin") || cm.contains("dde") {
            return X11CompositorBlurKind::KdeBlurProperty;
        }
        if cm.contains("picom") || cm.contains("compton") {
            return X11CompositorBlurKind::Picom;
        }
        if !cm.is_empty() {
            return X11CompositorBlurKind::Unsupported;
        }
        let de = desktop_env.to_ascii_lowercase();
        if de.contains("kde") || de.contains("plasma") || de.contains("deepin") || de.contains("dde") {
            return X11CompositorBlurKind::KdeBlurProperty;
        }
        X11CompositorBlurKind::Unsupported
    }

    /// Inspect picom CLI arguments or config text to check whether background blur is enabled.
    pub fn picom_cmdline_has_blur(cmdline: &str) -> bool {
        let lower = cmdline.to_ascii_lowercase();
        if lower.contains("--blur-method=none") || lower.contains("--blur-method none") {
            return false;
        }
        lower.contains("--blur-method")
            || lower.contains("--blur-background")
            || lower.contains("--blur-kern")
    }

    pub fn picom_config_has_blur(config_text: &str) -> bool {
        for raw_line in config_text.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim().to_ascii_lowercase();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("blur-method") {
                let val = rest.trim_start_matches([' ', '\t', '=', '"', '\'']);
                if !val.is_empty() && !val.starts_with("none") {
                    return true;
                }
            }
            if let Some(rest) = line.strip_prefix("method") {
                let val = rest.trim_start_matches([' ', '\t', '=', '"', '\'']);
                if val.starts_with("dual_kawase")
                    || val.starts_with("gaussian")
                    || val.starts_with("box")
                    || val.starts_with("kernel")
                {
                    return true;
                }
            }
            if line.starts_with("blur-background")
                && !line.starts_with("blur-background-exclude")
                && line.contains("true")
            {
                return true;
            }
        }
        false
    }

    /// Detect Wayland compositors that natively blur transparent surfaces by default
    /// (Hyprland, Wayfire, SwayFX). GNOME Mutter, Weston/WSLg, Labwc, and vanilla Sway
    /// do not blur third-party app windows automatically -> returns false for clear fallback.
    pub fn wayland_compositor_supports_blur(
        hyprland_sig: Option<&str>,
        wayfire_cfg: Option<&str>,
        desktop_env: &str,
    ) -> bool {
        if hyprland_sig.is_some_and(|s| !s.is_empty()) {
            return true;
        }
        if wayfire_cfg.is_some_and(|s| !s.is_empty()) {
            return true;
        }
        let de = desktop_env.to_ascii_lowercase();
        de.contains("hyprland") || de.contains("wayfire") || de.contains("swayfx")
    }

    pub fn parse_env_blur_override(val: Option<&str>) -> Option<bool> {
        let s = val?.trim().to_ascii_lowercase();
        match s.as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_wm {
    use std::ffi::{c_char, c_int, c_long, c_uchar, c_ulong, CStr};
    use std::ptr;
    use std::sync::OnceLock;

    use raw_window_handle::{
        HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    use tauri::WebviewWindow;
    use x11_dl::xlib::{self, Display, PropModeReplace, Window, Xlib, XA_CARDINAL};

    use super::linux_detect::{
        classify_x11_compositor, parse_env_blur_override, picom_cmdline_has_blur,
        picom_config_has_blur, wayland_compositor_supports_blur, X11CompositorBlurKind,
    };
    use super::{is_glass_theme, read_cached_state, update_cached_state};
    use crate::models::{BackdropMode, CornerStyle, ResolvedAppearance, WindowEffectState};

    fn xlib() -> Option<&'static Xlib> {
        static XLIB: OnceLock<Option<Xlib>> = OnceLock::new();
        XLIB.get_or_init(|| Xlib::open().ok()).as_ref()
    }

    pub fn window_identity_key(window: &WebviewWindow) -> usize {
        if let Ok(handle) = window.window_handle() {
            match handle.as_raw() {
                RawWindowHandle::Xlib(h) => return h.window as usize,
                RawWindowHandle::Xcb(h) => return h.window.get() as usize,
                RawWindowHandle::Wayland(h) => return h.surface.as_ptr() as usize,
                _ => {}
            }
        }
        1
    }

    fn current_desktop_env() -> String {
        let mut combined = String::new();
        for key in ["XDG_CURRENT_DESKTOP", "DESKTOP_SESSION", "XDG_SESSION_DESKTOP"] {
            if let Ok(v) = std::env::var(key) {
                if !combined.is_empty() {
                    combined.push(':');
                }
                combined.push_str(&v);
            }
        }
        combined
    }

    fn picom_blur_active(cm_pid: Option<u32>) -> bool {
        if let Some(pid) = cm_pid {
            let path = format!("/proc/{}/cmdline", pid);
            if let Ok(bytes) = std::fs::read(path) {
                let cmdline = bytes
                    .split(|&b| b == 0)
                    .map(|s| String::from_utf8_lossy(s))
                    .collect::<Vec<_>>()
                    .join(" ");
                if picom_cmdline_has_blur(&cmdline) {
                    return true;
                }
            }
        }
        let mut candidates = Vec::new();
        if let Ok(xdg_cfg) = std::env::var("XDG_CONFIG_HOME") {
            candidates.push(format!("{}/picom/picom.conf", xdg_cfg));
            candidates.push(format!("{}/picom.conf", xdg_cfg));
        }
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(format!("{}/.config/picom/picom.conf", home));
            candidates.push(format!("{}/.config/picom.conf", home));
        }
        candidates.push("/etc/xdg/picom.conf".to_string());
        for path in candidates {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if picom_config_has_blur(&text) {
                    return true;
                }
            }
        }
        false
    }

    /// Query the active X11 EWMH compositing manager (`_NET_WM_CM_S<screen>`) name and PID.
    fn query_x11_compositor(x: &Xlib, display: *mut Display) -> (Option<String>, Option<u32>) {
        // SAFETY: `display` is a valid open X11 Display pointer obtained from GTK/Tauri's
        // `HasDisplayHandle`. All X11 property buffers returned by `XGetWindowProperty` are
        // null-checked and freed via `XFree` before returning.
        unsafe {
            let screen = (x.XDefaultScreen)(display);
            let sel_name = format!("_NET_WM_CM_S{}\0", screen);
            let sel_atom = (x.XInternAtom)(display, sel_name.as_ptr() as *const c_char, 1);
            if sel_atom == 0 {
                return (None, None);
            }
            let owner = (x.XGetSelectionOwner)(display, sel_atom);
            if owner == 0 {
                return (None, None);
            }

            let name = read_x11_string_prop(x, display, owner, b"_NET_WM_NAME\0")
                .or_else(|| read_x11_string_prop(x, display, owner, b"WM_NAME\0"));
            let pid = read_x11_cardinal_prop(x, display, owner, b"_NET_WM_PID\0");
            (name, pid)
        }
    }

    /// SAFETY: Caller must guarantee `display` is a valid X11 Display and `prop_name_nul` is
    /// NUL-terminated ASCII.
    unsafe fn read_x11_string_prop(
        x: &Xlib,
        display: *mut Display,
        win: Window,
        prop_name_nul: &[u8],
    ) -> Option<String> {
        let atom = (x.XInternAtom)(display, prop_name_nul.as_ptr() as *const c_char, 1);
        if atom == 0 {
            return None;
        }
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut nitems: c_ulong = 0;
        let mut bytes_after: c_ulong = 0;
        let mut prop: *mut c_uchar = ptr::null_mut();

        let status = (x.XGetWindowProperty)(
            display,
            win,
            atom,
            0,
            64,
            0,
            xlib::AnyPropertyType as c_ulong,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );
        if status != 0 || prop.is_null() {
            return None;
        }
        let result = if actual_format == 8 && nitems > 0 {
            let slice = std::slice::from_raw_parts(prop, nitems as usize);
            let s = String::from_utf8_lossy(slice)
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        } else {
            let cstr = CStr::from_ptr(prop as *const c_char);
            let s = cstr.to_string_lossy().trim().to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        };
        (x.XFree)(prop as *mut _);
        result
    }

    /// SAFETY: Caller must guarantee `display` is a valid X11 Display and `prop_name_nul` is
    /// NUL-terminated ASCII.
    unsafe fn read_x11_cardinal_prop(
        x: &Xlib,
        display: *mut Display,
        win: Window,
        prop_name_nul: &[u8],
    ) -> Option<u32> {
        let atom = (x.XInternAtom)(display, prop_name_nul.as_ptr() as *const c_char, 1);
        if atom == 0 {
            return None;
        }
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut nitems: c_ulong = 0;
        let mut bytes_after: c_ulong = 0;
        let mut prop: *mut c_uchar = ptr::null_mut();

        let status = (x.XGetWindowProperty)(
            display,
            win,
            atom,
            0,
            1,
            0,
            XA_CARDINAL,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );
        if status != 0 || prop.is_null() {
            return None;
        }
        let result = if actual_format == 32 && nitems >= 1 {
            // Xlib format=32 always stores items as native `c_ulong` on both 32-bit and 64-bit ABIs.
            let val = *(prop as *const c_ulong);
            u32::try_from(val).ok()
        } else {
            None
        };
        (x.XFree)(prop as *mut _);
        result
    }

    /// Set or clear `_KDE_NET_WM_BLUR_BEHIND_REGION` on an X11 window (honored by KDE KWin,
    /// Deepin DDE, and compatible X11 compositors). Passing a single 0 requests full-window blur.
    fn set_x11_kde_blur_behind(x: &Xlib, display: *mut Display, win: Window, enable: bool) {
        // SAFETY: `display` and `win` are live handles from Tauri's GTK window. For Xlib
        // `format = 32`, `XChangeProperty` reads `nelements` values of type `c_ulong` (stack
        // variable `zero_region` is properly aligned and lives through the synchronous call).
        unsafe {
            let atom = (x.XInternAtom)(
                display,
                b"_KDE_NET_WM_BLUR_BEHIND_REGION\0".as_ptr() as *const c_char,
                0,
            );
            if atom == 0 {
                return;
            }
            if enable {
                let zero_region: c_ulong = 0;
                (x.XChangeProperty)(
                    display,
                    win,
                    atom,
                    XA_CARDINAL,
                    32,
                    PropModeReplace,
                    (&zero_region as *const c_ulong) as *const c_uchar,
                    1 as c_long as c_int,
                );
            } else {
                (x.XDeleteProperty)(display, win, atom);
            }
            (x.XFlush)(display);
        }
    }

    pub fn apply_linux_effects(
        window: &WebviewWindow,
        appearance: &ResolvedAppearance,
        suppress_acrylic: bool,
        circular_mask: bool,
    ) -> WindowEffectState {
        let label = window.label();
        let hwnd_key = window_identity_key(window);
        let prev = read_cached_state(label, hwnd_key);
        let desktop_env = current_desktop_env();
        let env_override = parse_env_blur_override(
            std::env::var("TAIWAN_WIDGET_NATIVE_BLUR").ok().as_deref(),
        );

        let wants_blur = is_glass_theme(&appearance.theme)
            && appearance.backdrop_mode == BackdropMode::Acrylic
            && !circular_mask
            && !suppress_acrylic;

        let mut supports_native_blur = false;

        if let (Ok(win_h), Ok(dpy_h)) = (window.window_handle(), window.display_handle()) {
            match (win_h.as_raw(), dpy_h.as_raw()) {
                (RawWindowHandle::Xlib(xwin), RawDisplayHandle::Xlib(xdpy)) => {
                    if let (Some(x), Some(dpy_ptr)) = (xlib(), xdpy.display) {
                        let display = dpy_ptr.as_ptr() as *mut Display;
                        let xid = xwin.window as Window;
                        let (cm_name, cm_pid) = query_x11_compositor(x, display);
                        let kind = classify_x11_compositor(cm_name.as_deref(), &desktop_env);

                        let can_blur = match kind {
                            X11CompositorBlurKind::KdeBlurProperty => true,
                            X11CompositorBlurKind::Picom => picom_blur_active(cm_pid),
                            X11CompositorBlurKind::Unsupported => false,
                        };
                        supports_native_blur = env_override.unwrap_or(can_blur);

                        // Apply or clear `_KDE_NET_WM_BLUR_BEHIND_REGION` for KDE/Deepin/Picom
                        // or whenever an explicit blur override is enabled.
                        if matches!(
                            kind,
                            X11CompositorBlurKind::KdeBlurProperty | X11CompositorBlurKind::Picom
                        ) || env_override == Some(true)
                        {
                            let desired_blur = wants_blur && supports_native_blur;
                            if prev.linux_blur_enabled != Some(desired_blur) {
                                set_x11_kde_blur_behind(x, display, xid, desired_blur);
                                update_cached_state(label, hwnd_key, |s| {
                                    s.linux_blur_enabled = Some(desired_blur);
                                });
                            }
                        }
                    }
                }
                (RawWindowHandle::Wayland(_), _) => {
                    let hypr = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok();
                    let wayfire = std::env::var("WAYFIRE_CONFIG_FILE").ok();
                    let can_blur = wayland_compositor_supports_blur(
                        hypr.as_deref(),
                        wayfire.as_deref(),
                        &desktop_env,
                    );
                    supports_native_blur = env_override.unwrap_or(can_blur);
                }
                _ => {
                    supports_native_blur = env_override.unwrap_or(false);
                }
            }
        } else {
            supports_native_blur = env_override.unwrap_or(false);
        }

        WindowEffectState {
            native_corner_radius_px: match appearance.corner_style {
                CornerStyle::Square => Some(0),
                CornerStyle::Rounded => None,
            },
            supports_native_round: false,
            supports_native_blur,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::linux_detect::{
        classify_x11_compositor, parse_env_blur_override, picom_cmdline_has_blur,
        picom_config_has_blur, wayland_compositor_supports_blur, X11CompositorBlurKind,
    };
    use super::parse_hex_rgb;

    #[test]
    fn parses_six_and_three_digit_hex_colors() {
        assert_eq!(parse_hex_rgb("#141e30"), Some((20, 30, 48)));
        assert_eq!(parse_hex_rgb("60CDFF"), Some((96, 205, 255)));
        assert_eq!(parse_hex_rgb("#fff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_rgb("invalid"), None);
    }

    #[test]
    fn classifies_major_linux_x11_compositors() {
        assert_eq!(
            classify_x11_compositor(Some("KWin"), "KDE"),
            X11CompositorBlurKind::KdeBlurProperty
        );
        assert_eq!(
            classify_x11_compositor(Some("deepin-wm"), "Deepin"),
            X11CompositorBlurKind::KdeBlurProperty
        );
        assert_eq!(
            classify_x11_compositor(Some("picom"), "XFCE"),
            X11CompositorBlurKind::Picom
        );
        assert_eq!(
            classify_x11_compositor(Some("xfwm4"), "XFCE"),
            X11CompositorBlurKind::Unsupported
        );
        assert_eq!(
            classify_x11_compositor(Some("GNOME Shell"), "ubuntu:GNOME"),
            X11CompositorBlurKind::Unsupported
        );
        assert_eq!(
            classify_x11_compositor(Some("Marco"), "MATE"),
            X11CompositorBlurKind::Unsupported
        );
    }

    #[test]
    fn detects_picom_blur_flags_and_config() {
        assert!(picom_cmdline_has_blur("picom --backend glx --blur-method dual_kawase"));
        assert!(!picom_cmdline_has_blur("picom --backend glx --blur-method none"));
        assert!(!picom_cmdline_has_blur("picom --backend glx"));

        assert!(picom_config_has_blur("blur: {\n  method = \"dual_kawase\";\n  strength = 6;\n}"));
        assert!(picom_config_has_blur("blur-background = true;"));
        assert!(!picom_config_has_blur("# blur-method = \"dual_kawase\"\nblur-method = \"none\";"));
        assert!(!picom_config_has_blur("blur-background-exclude = [ \"class_g = 'foo'\" ];"));
    }

    #[test]
    fn detects_wayland_blur_compositors_and_override() {
        assert!(wayland_compositor_supports_blur(Some("abc123"), None, "Hyprland"));
        assert!(wayland_compositor_supports_blur(None, Some("/etc/wayfire.ini"), "wayfire"));
        assert!(!wayland_compositor_supports_blur(None, None, "ubuntu:GNOME"));
        assert!(!wayland_compositor_supports_blur(None, None, "XFCE"));
        assert!(!wayland_compositor_supports_blur(None, None, "KDE"));

        assert_eq!(parse_env_blur_override(Some("1")), Some(true));
        assert_eq!(parse_env_blur_override(Some("false")), Some(false));
        assert_eq!(parse_env_blur_override(None), None);
    }
}
