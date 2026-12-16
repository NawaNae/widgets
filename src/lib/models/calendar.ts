export interface CalendarDayInfo {
  date: string;
  week: string;
  isHoliday: boolean;
  isMakeupWorkday: boolean;
  description: string;
}

export interface CalendarYearData {
  year: number;
  source: string;
  isFallback: boolean;
  days: CalendarDayInfo[];
}

export function formatIsoDate(year: number, monthIndex0: number, day: number): string {
  const m = String(monthIndex0 + 1).padStart(2, '0');
  const d = String(day).padStart(2, '0');
  return `${year}-${m}-${d}`;
}

export function toRocYear(gregorianYear: number): number {
  return gregorianYear - 1911;
}

/** Shorten verbose Taiwan official holiday descriptions to fit crisply inside a calendar cell. */
export function compactHolidayLabel(desc: string): string {
  const s = desc.trim();
  if (!s) return '';
  const map: Record<string, string> = {
    開國紀念日: '元旦',
    開國紀念日補假: '補假',
    和平紀念日: '二二八',
    兒童節及民族掃墓節: '清明兒童',
    兒童節及清明節: '清明兒童',
    民族掃墓節: '清明節',
    農曆除夕: '除夕',
    小年夜: '小年夜',
    臺灣光復暨金門古寧頭大捷紀念日: '光復節',
    臺灣光復紀念日: '光復節',
    行憲紀念日: '行憲',
    孔子誕辰紀念日: '教師節',
    補行上班: '補班',
    調整放假: '調休',
  };
  if (map[s]) return map[s];
  if (s.includes('補行上班') || s.includes('補班')) return '補班';
  if (s.includes('春節')) return '春節';
  if (s.includes('除夕')) return '除夕';
  if (s.includes('端午')) return '端午節';
  if (s.includes('中秋')) return '中秋節';
  if (s.includes('國慶')) return '國慶日';
  if (s.includes('勞動')) return '勞動節';
  if (s.includes('教師')) return '教師節';
  if (s.includes('清明')) return '清明節';
  if (s.includes('兒童')) return '兒童節';
  if (s.includes('補假')) return '補假';
  return s.length > 4 ? s.slice(0, 4) : s;
}
