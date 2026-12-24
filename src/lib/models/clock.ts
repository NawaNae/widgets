import type { CalendarDayInfo } from './calendar';
import type { AlarmItem, AmPmStyle, ClockStyle } from './settings';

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

export const CLOCK_FORMAT_PRESETS: Array<{
  label: string;
  timeFormat: string;
  dateFormat: string;
  use24Hour: boolean;
  showAmPm: boolean;
  amPmStyle: AmPmStyle;
}> = [
  {
    label: '24小時 (含秒)',
    timeFormat: 'HH:mm:ss',
    dateFormat: 'yyyy/MM/dd dddd',
    use24Hour: true,
    showAmPm: false,
    amPmStyle: 'en',
  },
  {
    label: '24小時 (極簡)',
    timeFormat: 'HH:mm',
    dateFormat: 'MM月dd日 ddd',
    use24Hour: true,
    showAmPm: false,
    amPmStyle: 'en',
  },
  {
    label: '12小時 (AM/PM)',
    timeFormat: 'TT hh:mm:ss',
    dateFormat: 'yyyy/MM/dd dddd',
    use24Hour: false,
    showAmPm: true,
    amPmStyle: 'en',
  },
  {
    label: '12小時 (上午/下午)',
    timeFormat: 'tt hh:mm:ss',
    dateFormat: 'yyyy/MM/dd dddd',
    use24Hour: false,
    showAmPm: true,
    amPmStyle: 'zh',
  },
];

const WEEK_SHORT = ['週日', '週一', '週二', '週三', '週四', '週五', '週六'];
const WEEK_LONG = ['星期日', '星期一', '星期二', '星期三', '星期四', '星期五', '星期六'];

export function getAmPmLabel(date: Date, style: AmPmStyle = 'en'): string {
  const isAm = date.getHours() < 12;
  if (style === 'zh') return isAm ? '上午' : '下午';
  return isAm ? 'AM' : 'PM';
}

/**
 * Formats a Date using WPF-Desktop-Clock compatible format tokens:
 *   yyyy, MM, dd, dddd, ddd, HH, hh, mm, ss, TT (AM/PM), tt (上午/下午), F, f
 */
export function formatClockPattern(
  date: Date,
  rawPattern: string,
  options?: { use24Hour?: boolean; showAmPm?: boolean; amPmStyle?: AmPmStyle },
): string {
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
  const amPmEn = h24 < 12 ? 'AM' : 'PM';
  const amPmZh = h24 < 12 ? '上午' : '下午';
  const dow = date.getDay();

  if (!trimmed) {
    return `${y}/${mo}/${d} ${amPmZh} ${hh}:${mm}:${ss}`;
  }
  if (trimmed === 'f') {
    return `${y}/${mo}/${d} ${amPmZh} ${hh}:${mm}`;
  }
  if (trimmed === 'F') {
    return `${y}/${mo}/${d} ${amPmZh} ${hh}:${mm}:${ss}`;
  }

  let effectivePattern = trimmed;
  if (options?.use24Hour === true) {
    effectivePattern = effectivePattern.replace(/\bhh\b/g, 'HH');
  } else if (options?.use24Hour === false) {
    effectivePattern = effectivePattern.replace(/\bHH\b/g, 'hh');
  }

  let out = effectivePattern.replace(
    /yyyy|dddd|ddd|MM|dd|HH|hh|mm|ss|TT|tt/g,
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
        case 'TT':
          return amPmEn;
        case 'tt':
          return options?.amPmStyle === 'en' ? amPmEn : amPmZh;
        default:
          return token;
      }
    },
  );

  // If caller explicitly disabled AM/PM, strip redundant AM/PM/上午/下午 tokens
  if (options?.showAmPm === false) {
    out = out.replace(/\b(AM|PM)\b/g, '').replace(/(上午|下午)/g, '').replace(/\s{2,}/g, ' ').trim();
  }
  return out;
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

// ── Alarm / Stopwatch / Countdown Domain Helpers ─────────────────────────────

export const WEEKDAY_PILLS: Array<{ dow: number; label: string }> = [
  { dow: 1, label: '一' },
  { dow: 2, label: '二' },
  { dow: 3, label: '三' },
  { dow: 4, label: '四' },
  { dow: 5, label: '五' },
  { dow: 6, label: '六' },
  { dow: 0, label: '日' },
];

export function formatAlarmTime(
  hour: number,
  minute: number,
  use24Hour: boolean,
  amPmStyle: AmPmStyle = 'en',
): { main: string; tag: string } {
  const mm = String(minute).padStart(2, '0');
  if (use24Hour) {
    return { main: `${String(hour).padStart(2, '0')}:${mm}`, tag: '' };
  }
  const h12 = hour % 12 === 0 ? 12 : hour % 12;
  const tag = amPmStyle === 'zh' ? (hour < 12 ? '上午' : '下午') : hour < 12 ? 'AM' : 'PM';
  return { main: `${String(h12).padStart(2, '0')}:${mm}`, tag };
}

export function describeAlarmSchedule(alarm: AlarmItem): string {
  let base = '';
  switch (alarm.repeatMode) {
    case 'once':
      base = '單次';
      break;
    case 'daily':
      base = '每天';
      break;
    case 'weekdays':
      base = '平日 (一～五)';
      break;
    case 'weekends':
      base = '假日 (六、日)';
      break;
    case 'custom': {
      const days = WEEKDAY_PILLS.filter((w) => alarm.customDays.includes(w.dow)).map(
        (w) => `週${w.label}`,
      );
      base = days.length === 7 ? '每天' : days.length > 0 ? days.join('、') : '單次';
      break;
    }
  }
  if (alarm.skipTaiwanHolidays) {
    return alarm.includeMakeupWorkdays ? `${base} · 避開國定假日(補班照響)` : `${base} · 避開國定假日`;
  }
  return base;
}

/**
 * Determine whether `alarm` should ring at `date`, taking Taiwan government holidays
 * and makeup workdays (補行上班日) into account.
 */
export function shouldAlarmTriggerAt(
  alarm: AlarmItem,
  date: Date,
  calendarMap: Map<string, CalendarDayInfo>,
): boolean {
  if (!alarm.enabled) return false;
  if (date.getHours() !== alarm.hour || date.getMinutes() !== alarm.minute) return false;

  const iso = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate(),
  ).padStart(2, '0')}`;
  const dow = date.getDay();
  const calDay = calendarMap.get(iso);

  const isNamedTaiwanHoliday = Boolean(
    calDay && calDay.isHoliday && !calDay.isMakeupWorkday && (calDay.description.trim().length > 0 || (dow >= 1 && dow <= 5)),
  );
  const isMakeupWorkday = Boolean(calDay && calDay.isMakeupWorkday);

  // Skip Taiwan national holidays when configured
  if (alarm.skipTaiwanHolidays && isNamedTaiwanHoliday) {
    return false;
  }

  // If this Saturday is a Taiwan makeup workday and user enabled includeMakeupWorkdays for weekday/custom-weekday alarms
  if (alarm.skipTaiwanHolidays && alarm.includeMakeupWorkdays && isMakeupWorkday) {
    if (alarm.repeatMode === 'weekdays') return true;
    if (alarm.repeatMode === 'weekends') return false;
  }

  switch (alarm.repeatMode) {
    case 'once':
    case 'daily':
      return true;
    case 'weekdays':
      return dow >= 1 && dow <= 5;
    case 'weekends':
      return dow === 0 || dow === 6;
    case 'custom':
      return alarm.customDays.length === 0 ? true : alarm.customDays.includes(dow);
    default:
      return false;
  }
}

export function formatStopwatchMs(ms: number): string {
  const safe = Math.max(0, Math.floor(ms));
  const totalSec = Math.floor(safe / 1000);
  const cs = Math.floor((safe % 1000) / 10);
  const hrs = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  const base = `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(cs).padStart(2, '0')}`;
  return hrs > 0 ? `${String(hrs).padStart(2, '0')}:${base}` : base;
}

export function formatCountdownSecs(totalSecs: number): string {
  const safe = Math.max(0, Math.ceil(totalSecs));
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  if (hrs > 0) {
    return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

const MAX_COUNTDOWN_SECS = 99 * 3600 + 59 * 60 + 59;

/**
 * Parses quick countdown text input into total seconds:
 * - "HH:MM:SS" or "MM:SS" (e.g. "1:30:00", "05:30", "0:45")
 * - Unit shorthand (e.g. "1h30m", "5m30s", "45s", "1時30分", "2分30秒", "90秒")
 * - Plain number treated as minutes (e.g. "5" -> 300s, "1.5" -> 90s)
 */
export function parseQuickCountdownInput(raw: string): number | null {
  const text = raw.trim().replace(/：/g, ':').toLowerCase();
  if (!text) return null;

  // Colon format: MM:SS or HH:MM:SS
  if (text.includes(':')) {
    const parts = text.split(':').map((p) => p.trim());
    if (parts.length < 2 || parts.length > 3 || parts.some((p) => !/^\d+$/.test(p))) {
      return null;
    }
    const nums = parts.map((p) => parseInt(p, 10));
    const total =
      parts.length === 3 ? nums[0] * 3600 + nums[1] * 60 + nums[2] : nums[0] * 60 + nums[1];
    return total > 0 ? Math.min(MAX_COUNTDOWN_SECS, total) : null;
  }

  // Plain number -> minutes (supports decimals like 1.5 -> 1m30s)
  if (/^\d+(?:\.\d+)?$/.test(text)) {
    const secs = Math.round(parseFloat(text) * 60);
    return secs > 0 ? Math.min(MAX_COUNTDOWN_SECS, secs) : null;
  }

  // Unit shorthand: e.g. 1h30m20s, 45s, 2分30秒, 1小時
  const unitRe = /(\d+(?:\.\d+)?)\s*(hours?|hrs?|hr|h|小時|時|mins?|min|m|分鐘|分|secs?|sec|s|秒鐘|秒)/g;
  let total = 0;
  let consumed = '';
  let match: RegExpExecArray | null;
  while ((match = unitRe.exec(text)) !== null) {
    const val = parseFloat(match[1]);
    const unit = match[2];
    if (unit.startsWith('h') || unit === '小時' || unit === '時') {
      total += val * 3600;
    } else if (unit.startsWith('m') || unit === '分鐘' || unit === '分') {
      total += val * 60;
    } else {
      total += val;
    }
    consumed += match[0];
  }
  if (!consumed || consumed.replace(/\s+/g, '') !== text.replace(/\s+/g, '')) {
    return null;
  }
  const rounded = Math.round(total);
  return rounded > 0 ? Math.min(MAX_COUNTDOWN_SECS, rounded) : null;
}
