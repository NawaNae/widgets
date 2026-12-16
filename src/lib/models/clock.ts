import type { ClockStyle } from './settings';

export interface ClockStyleMeta {
  id: ClockStyle;
  name: string;
  subtitle: string;
}

export const CLOCK_STYLES: ClockStyleMeta[] = [
  {
    id: 'analog-realistic',
    name: '寫實實體鐘',
    subtitle: '經典金屬錶圈、立體刻度與實體指針',
  },
  {
    id: 'analog-glass',
    name: '玻璃實體鐘',
    subtitle: '實體指針融合藍寶石毛玻璃光澤',
  },
  {
    id: 'digital-electronic',
    name: '電子鐘',
    subtitle: '發光七段數位管 / OLED 霓虹電子錶',
  },
  {
    id: 'digital-minimal',
    name: '純數字鐘',
    subtitle: '極簡現代排版，支援自訂格式與陰影',
  },
];

export const CLOCK_FONT_OPTIONS: Array<{ id: string; label: string; css: string }> = [
  {
    id: 'system',
    label: '現代無襯線 (Segoe / SF Pro)',
    css: "'Segoe UI Variable Display', 'SF Pro Display', 'PingFang TC', 'Noto Sans TC', system-ui, sans-serif",
  },
  {
    id: 'mono',
    label: '等寬數位 (JetBrains / Cascadia)',
    css: "'JetBrains Mono', 'Cascadia Code', 'SF Mono', Consolas, ui-monospace, monospace",
  },
  {
    id: 'serif',
    label: '典雅襯線 (Georgia / 宋體)',
    css: "Georgia, 'Times New Roman', 'Noto Serif TC', 'PMingLiU', serif",
  },
  {
    id: 'display',
    label: '俐落窄體 (Bahnschrift / DIN)',
    css: "'Bahnschrift', 'DIN Alternate', 'Segoe UI Variable Display', sans-serif",
  },
  {
    id: 'rounded',
    label: '圓潤現代 (Rounded / 微軟正黑)',
    css: "'SF Pro Rounded', 'Nunito', 'Microsoft JhengHei UI', system-ui, sans-serif",
  },
];

export function resolveClockFontCss(fontFamily: string): string {
  const found = CLOCK_FONT_OPTIONS.find((f) => f.id === fontFamily);
  if (found) return found.css;
  return fontFamily.trim() ? `'${fontFamily}', system-ui, sans-serif` : CLOCK_FONT_OPTIONS[0].css;
}

export const CLOCK_FORMAT_PRESETS: Array<{ label: string; timeFormat: string; dateFormat: string }> = [
  { label: '24小時 (含秒)', timeFormat: 'HH:mm:ss', dateFormat: 'yyyy/MM/dd dddd' },
  { label: '24小時 (極簡)', timeFormat: 'HH:mm', dateFormat: 'MM月dd日 ddd' },
  { label: '12小時 (上午/下午)', timeFormat: 'tt hh:mm:ss', dateFormat: 'yyyy/MM/dd dddd' },
  { label: '單行完整 (WPF 預設)', timeFormat: 'F', dateFormat: '' },
];

const WEEK_SHORT = ['週日', '週一', '週二', '週三', '週四', '週五', '週六'];
const WEEK_LONG = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];

/**
 * Formats a Date using WPF-Desktop-Clock compatible format tokens:
 *   yyyy, MM, dd, dddd, ddd, HH, hh, mm, ss, tt, F, f
 */
export function formatClockPattern(date: Date, rawPattern: string): string {
  const trimmed = rawPattern.trim();
  const y = date.getFullYear();
  const mo = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  const h24 = date.getHours();
  const h12 = h24 % 12 === 0 ? 12 : h24 % 12;
  const HH = String(h24).padStart(2, '0');
  const hh = String(h12).padStart(2, '0');
  const mm = String(date.getMinutes()).padStart(2, '0');
  const ss = String(date.getSeconds()).padStart(2, '0');
  const tt = h24 < 12 ? '上午' : '下午';
  const dow = date.getDay();

  if (!trimmed) {
    return `${y}/${mo}/${d} ${tt} ${hh}:${mm}:${ss}`;
  }
  if (trimmed === 'f') {
    return `${y}/${mo}/${d} ${tt} ${hh}:${mm}`;
  }
  if (trimmed === 'F') {
    return `${y}/${mo}/${d} ${tt} ${hh}:${mm}:${ss}`;
  }

  return trimmed.replace(
    /yyyy|dddd|ddd|MM|dd|HH|hh|mm|ss|tt/g,
    (token) => {
      switch (token) {
        case 'yyyy':
          return String(y);
        case 'MM':
          return mo;
        case 'dd':
          return d;
        case 'dddd':
          return WEEK_LONG[dow];
        case 'ddd':
          return WEEK_SHORT[dow];
        case 'HH':
          return HH;
        case 'hh':
          return hh;
        case 'mm':
          return mm;
        case 'ss':
          return ss;
        case 'tt':
          return tt;
        default:
          return token;
      }
    },
  );
}

/** Convert hex color (`#rrggbb`) + alpha (`0..1`) into `rgba(r, g, b, a)`. */
export function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace('#', '').trim();
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16);
    const g = parseInt(clean[1] + clean[1], 16);
    const b = parseInt(clean[2] + clean[2], 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }
  if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16);
    const g = parseInt(clean.slice(2, 4), 16);
    const b = parseInt(clean.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return `rgba(${r}, ${g}, ${b}, ${alpha})`;
    }
  }
  return `rgba(255, 255, 255, ${alpha})`;
}

/** Compute CSS text-shadow / drop-shadow offset from WPF-style angle (deg) and depth (px). */
export function computeDirectionalShadow(
  angleDeg: number,
  depthPx: number,
  blurPx: number,
  color: string,
): string {
  const rad = (angleDeg * Math.PI) / 180;
  const dx = Math.cos(rad) * depthPx;
  const dy = Math.sin(rad) * depthPx;
  return `${dx.toFixed(1)}px ${dy.toFixed(1)}px ${blurPx.toFixed(1)}px ${color}`;
}
