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

export type CalendarProviderId = 'gmail' | 'outlook' | 'icloud' | 'custom';
export type QuickCalendarProvider = 'google' | 'outlook' | 'none';

export interface CalendarReminder {
  id: string;
  /** `YYYY-MM-DD` */
  date: string;
  /** Optional `HH:mm` (24h); null/empty for all-day reminder */
  time: string | null;
  title: string;
  note: string;
  notifyMinutesBefore: number;
  completed: boolean;
  soundEnabled: boolean;
}

export interface CalendarSubscription {
  id: string;
  name: string;
  provider: CalendarProviderId;
  url: string;
  color: string;
  enabled: boolean;
}

export interface SyncedCalendarEvent {
  uid: string;
  subscriptionId: string;
  subscriptionName: string;
  color: string;
  date: string;
  startTime: string | null;
  endTime: string | null;
  allDay: boolean;
  title: string;
  location: string;
  description: string;
}

export interface CalendarSyncResult {
  events: SyncedCalendarEvent[];
  syncedAt: string;
  errors: string[];
}

export interface AlarmAlertPayload {
  kind: 'alarm' | 'timer' | 'reminder';
  id: string;
  title: string;
  subtitle: string;
  snoozeMinutes?: number | null;
  durationSecs?: number | null;
  soundEnabled: boolean;
  sourceWidget: 'clock' | 'calendar';
}

export interface AlertActionPayload {
  action: 'dismiss' | 'snooze' | 'restart' | 'complete';
  id: string;
  kind: 'alarm' | 'timer' | 'reminder';
  sourceWidget: 'clock' | 'calendar';
}

/** Build a pre-filled Google Calendar event compose URL for one-click sync to Gmail Calendar. */
export function buildGoogleCalendarUrl(reminder: {
  date: string;
  time?: string | null;
  title: string;
  note?: string;
}): string {
  const cleanDate = reminder.date.replace(/-/g, '');
  let datesParam: string;
  if (reminder.time && /^\d{2}:\d{2}$/.test(reminder.time)) {
    const [hh, mm] = reminder.time.split(':').map(Number);
    const startDt = new Date(
      Number(reminder.date.slice(0, 4)),
      Number(reminder.date.slice(5, 7)) - 1,
      Number(reminder.date.slice(8, 10)),
      hh,
      mm,
    );
    const endDt = new Date(startDt.getTime() + 60 * 60 * 1000);
    const fmt = (dt: Date) =>
      `${dt.getFullYear()}${String(dt.getMonth() + 1).padStart(2, '0')}${String(dt.getDate()).padStart(2, '0')}T${String(dt.getHours()).padStart(2, '0')}${String(dt.getMinutes()).padStart(2, '0')}00`;
    datesParam = `${fmt(startDt)}/${fmt(endDt)}`;
  } else {
    const nextDay = new Date(
      Number(reminder.date.slice(0, 4)),
      Number(reminder.date.slice(5, 7)) - 1,
      Number(reminder.date.slice(8, 10)) + 1,
    );
    const nextStr = `${nextDay.getFullYear()}${String(nextDay.getMonth() + 1).padStart(2, '0')}${String(nextDay.getDate()).padStart(2, '0')}`;
    datesParam = `${cleanDate}/${nextStr}`;
  }
  const params = new URLSearchParams({
    action: 'TEMPLATE',
    text: reminder.title,
    dates: datesParam,
    details: reminder.note || '',
  });
  return `https://calendar.google.com/calendar/render?${params.toString()}`;
}

/** Build a pre-filled Outlook Calendar compose URL for one-click sync to Outlook / Hotmail. */
export function buildOutlookCalendarUrl(reminder: {
  date: string;
  time?: string | null;
  title: string;
  note?: string;
}): string {
  const params = new URLSearchParams({
    path: '/calendar/action/compose',
    rru: 'addevent',
    subject: reminder.title,
    body: reminder.note || '',
  });
  if (reminder.time && /^\d{2}:\d{2}$/.test(reminder.time)) {
    const [hh, mm] = reminder.time.split(':').map(Number);
    const startDt = new Date(
      Number(reminder.date.slice(0, 4)),
      Number(reminder.date.slice(5, 7)) - 1,
      Number(reminder.date.slice(8, 10)),
      hh,
      mm,
    );
    const endDt = new Date(startDt.getTime() + 60 * 60 * 1000);
    const fmt = (dt: Date) =>
      `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, '0')}-${String(dt.getDate()).padStart(2, '0')}T${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}:00`;
    params.set('startdt', fmt(startDt));
    params.set('enddt', fmt(endDt));
  } else {
    params.set('startdt', `${reminder.date}T09:00:00`);
    params.set('enddt', `${reminder.date}T10:00:00`);
    params.set('allday', 'true');
  }
  return `https://outlook.live.com/calendar/0/deeplink/compose?${params.toString()}`;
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
