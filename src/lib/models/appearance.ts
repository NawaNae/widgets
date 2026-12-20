import type { ResolvedAppearance, WindowEffectState } from './settings';

export interface ColorPalettePreset {
  id: string;
  name: string;
  glassBgColor: string | null;
  accentPrimary: string | null;
  accentSecondary: string | null;
}

export const COLOR_PALETTE_PRESETS: ColorPalettePreset[] = [
  {
    id: 'theme-default',
    name: '主題預設',
    glassBgColor: null,
    accentPrimary: null,
    accentSecondary: null,
  },
  {
    id: 'ocean-glass',
    name: '深海琉璃',
    glassBgColor: '#122033',
    accentPrimary: '#60cdff',
    accentSecondary: '#a78bfa',
  },
  {
    id: 'emerald-mist',
    name: '翡翠森霧',
    glassBgColor: '#0f2522',
    accentPrimary: '#34d399',
    accentSecondary: '#38bdf8',
  },
  {
    id: 'sakura-dusk',
    name: '櫻霧霞紫',
    glassBgColor: '#27172b',
    accentPrimary: '#f472b6',
    accentSecondary: '#c084fc',
  },
  {
    id: 'amber-ember',
    name: '暖陽琥珀',
    glassBgColor: '#291c14',
    accentPrimary: '#fbbf24',
    accentSecondary: '#fb923c',
  },
  {
    id: 'nordic-slate',
    name: '北歐冷灰',
    glassBgColor: '#1e242e',
    accentPrimary: '#88c0d0',
    accentSecondary: '#81a1c1',
  },
  {
    id: 'frosted-snow',
    name: '雪白霧透',
    glassBgColor: '#eef3f8',
    accentPrimary: '#2563eb',
    accentSecondary: '#0ea5e9',
  },
];

export function parseHexToRgbTuple(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, '');
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16);
    const g = parseInt(clean[1] + clean[1], 16);
    const b = parseInt(clean[2] + clean[2], 16);
    return Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b) ? null : [r, g, b];
  }
  if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    return Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b) ? null : [r, g, b];
  }
  return null;
}

/** Relative sRGB luminance (0 = black, 1 = white) for WCAG contrast decisions. */
export function hexLuminance(hex: string): number {
  const rgb = parseHexToRgbTuple(hex);
  if (!rgb) return 0.5;
  const [r, g, b] = rgb.map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function pickContrastText(hex: string): string {
  return hexLuminance(hex) > 0.45 ? '#0b1420' : '#ffffff';
}

export function isGlassTheme(theme: string): boolean {
  return theme === 'win11-acrylic' || theme === 'macos-vibrancy' || theme === 'win7-aero';
}

/**
 * Build the inline CSS variable string applied to `.widget-root` so Weather, Calendar,
 * Clock, and GlobalSettingsCenter share identical color-palette & glass-tint behavior.
 */
export function buildAppearanceRootStyle(
  appearance: Pick<
    ResolvedAppearance,
    | 'theme'
    | 'backdropMode'
    | 'glassOpacity'
    | 'glassBgColor'
    | 'accentPrimary'
    | 'accentSecondary'
    | 'glowColor'
    | 'glowStrength'
    | 'fontScale'
    | 'hoverFadeOpacity'
  >,
  effectState: WindowEffectState,
  options?: { minGlassOpacity?: number; forceFontScale?: number },
): string {
  const baseGlassOp = Math.max(options?.minGlassOpacity ?? 0, appearance.glassOpacity);
  // On Linux compositors without native blur-behind (e.g., XFCE xfwm4, GNOME Mutter,
  // WSLg Weston), Acrylic mode would otherwise degrade to low-contrast alpha transparency
  // where stacked windows & desktop icons bleed through. Lift effective opacity into a crisp,
  // high-legibility range while still respecting the user's opacity slider (and leaving
  // explicit `pure-glass` mode untouched).
  const needsClearAcrylicFallback =
    effectState.supportsNativeBlur === false &&
    appearance.backdropMode === 'acrylic' &&
    isGlassTheme(appearance.theme);
  const glassOp = needsClearAcrylicFallback
    ? Math.min(0.96, Math.max(baseGlassOp, 0.78 + baseGlassOp * 0.18))
    : baseGlassOp;
  const fontScale = options?.forceFontScale ?? appearance.fontScale;
  const glowRgb = parseHexToRgbTuple(appearance.glowColor) ?? [96, 205, 255];
  const parts: string[] = [
    `--font-scale: ${fontScale}`,
    `--glass-opacity: ${glassOp.toFixed(3)}`,
    `--glow-color: ${appearance.glowColor}`,
    `--glow-rgb: ${glowRgb[0]}, ${glowRgb[1]}, ${glowRgb[2]}`,
    `--glow-strength: ${appearance.glowStrength}`,
    `--hover-fade-opacity: ${appearance.hoverFadeOpacity}`,
  ];

  if (effectState.nativeCornerRadiusPx !== null) {
    parts.push(`--native-radius-shell: ${effectState.nativeCornerRadiusPx}px`);
  }

  if (needsClearAcrylicFallback && !appearance.glassBgColor) {
    parts.push('--border-outer: rgba(255, 255, 255, 0.22)');
  }

  // Group 1: Custom frosted glass background tint
  if (appearance.glassBgColor && appearance.backdropMode !== 'transparent-glow') {
    const rgb = parseHexToRgbTuple(appearance.glassBgColor);
    if (rgb) {
      const [r, g, b] = rgb;
      const lum = hexLuminance(appearance.glassBgColor);
      parts.push(`--glass-bg-rgb: ${r}, ${g}, ${b}`);
      parts.push(`--surface-shell: rgba(${r}, ${g}, ${b}, var(--glass-opacity))`);
      parts.push(`--surface-elevated: rgba(${r}, ${g}, ${b}, 0.97)`);

      // Automatically ensure text & card borders stay legible if user picks a very light or dark glass tint
      const themeIsLight = appearance.theme === 'minimal-light';
      if (lum > 0.58 && !themeIsLight) {
        parts.push('--text-primary: #11151d');
        parts.push('--text-secondary: rgba(24, 34, 48, 0.78)');
        parts.push('--text-muted: rgba(44, 58, 76, 0.62)');
        parts.push('--surface-card: rgba(15, 23, 42, 0.065)');
        parts.push('--surface-hover: rgba(15, 23, 42, 0.11)');
        parts.push('--surface-pill: rgba(15, 23, 42, 0.08)');
        parts.push(
          `--border-outer: rgba(15, 23, 42, ${needsClearAcrylicFallback ? '0.24' : '0.16'})`,
        );
        parts.push('--border-inner: rgba(15, 23, 42, 0.1)');
      } else if (lum <= 0.35 && themeIsLight) {
        parts.push('--text-primary: #f5f7fb');
        parts.push('--text-secondary: rgba(232, 239, 248, 0.8)');
        parts.push('--text-muted: rgba(204, 216, 232, 0.58)');
        parts.push('--surface-card: rgba(255, 255, 255, 0.075)');
        parts.push('--surface-hover: rgba(255, 255, 255, 0.13)');
        parts.push('--surface-pill: rgba(255, 255, 255, 0.09)');
        parts.push(
          `--border-outer: rgba(255, 255, 255, ${needsClearAcrylicFallback ? '0.24' : '0.16'})`,
        );
        parts.push('--border-inner: rgba(255, 255, 255, 0.09)');
      } else if (needsClearAcrylicFallback) {
        parts.push(
          lum > 0.58
            ? '--border-outer: rgba(15, 23, 42, 0.24)'
            : '--border-outer: rgba(255, 255, 255, 0.22)',
        );
      }
    }
  }

  // Group 2: Primary accent color
  if (appearance.accentPrimary) {
    const rgb = parseHexToRgbTuple(appearance.accentPrimary);
    if (rgb) {
      const [r, g, b] = rgb;
      parts.push(`--accent-primary: ${appearance.accentPrimary}`);
      parts.push(`--accent-contrast: ${pickContrastText(appearance.accentPrimary)}`);
      parts.push(`--accent-soft: rgba(${r}, ${g}, ${b}, 0.18)`);
      parts.push(`--surface-active: rgba(${r}, ${g}, ${b}, 0.24)`);
    }
  }

  // Group 3: Secondary accent color
  if (appearance.accentSecondary) {
    const rgb = parseHexToRgbTuple(appearance.accentSecondary);
    if (rgb) {
      const [r, g, b] = rgb;
      parts.push(`--accent-secondary: ${appearance.accentSecondary}`);
      parts.push(`--accent-secondary-rgb: ${r}, ${g}, ${b}`);
      parts.push(`--accent-secondary-soft: rgba(${r}, ${g}, ${b}, 0.18)`);
    }
  }

  return parts.join('; ');
}
