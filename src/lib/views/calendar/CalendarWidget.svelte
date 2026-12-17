<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    createHoverZoneReporter,
    type HoverZoneReporter,
  } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    createCoalescedSaver,
    getCachedCalendarEvents,
    getSuiteConfig,
    getTaiwanCalendarYear,
    getVisibleWidgets,
    handleDragRegionMouseDown,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openExternalUrl,
    openSettingsCenter,
    resizeWidgetWindow,
    saveCalendarConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
    showAlertWindow,
    syncCalendarSubscriptions,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    buildGoogleCalendarUrl,
    buildOutlookCalendarUrl,
    compactHolidayLabel,
    formatIsoDate,
    toRocYear,
    type CalendarDayInfo,
    type CalendarReminder,
    type CalendarSyncResult,
    type CalendarYearData,
    type SyncedCalendarEvent,
  } from '../../models/calendar';
  import { startRepeatingChime, stopRepeatingChime } from '../../models/chime';
  import { getExactSolarTerm, getSolarTermForDate } from '../../models/solarTerms';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type CalendarWidgetConfig,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import HoverDragButton from '../shared/HoverDragButton.svelte';
  import CalendarSettingsSheet from './CalendarSettingsSheet.svelte';

  const BASE_WIDTH = 348;

  interface ReminderSnooze {
    id: string;
    title: string;
    subtitle: string;
    soundEnabled: boolean;
    triggerAtMs: number;
  }

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  const initNow = new Date();
  let viewYear = $state(initNow.getFullYear());
  let viewMonth = $state(initNow.getMonth()); // 0..11
  let todayYear = $state(initNow.getFullYear());
  let todayMonth = $state(initNow.getMonth());
  let todayIso = $state(formatIsoDate(initNow.getFullYear(), initNow.getMonth(), initNow.getDate()));
  let selectedIso = $state(formatIsoDate(initNow.getFullYear(), initNow.getMonth(), initNow.getDate()));

  let yearCache = $state<Record<number, CalendarYearData>>({});
  let loading = $state(false);
  let showSettings = $state(false);
  let isHovering = $state(false);
  let hoverFaded = $state(false);
  let hoverFadeDirect = $state(false);
  let visibleWidgets = $state<string[]>(['calendar']);

  // Email / ICS synced events & local reminders
  let syncState = $state<CalendarSyncResult>({ events: [], syncedAt: '', errors: [] });
  let syncingSubs = $state(false);
  let reminderFormOpen = $state(false);
  let draftRemTitle = $state('');
  let draftRemTime = $state('');
  let draftRemNote = $state('');
  let draftRemNotifyMins = $state(0);
  let draftRemSound = $state(true);

  const triggeredReminderKeys = new Set<string>();
  let reminderSnoozeQueue = $state<ReminderSnooze[]>([]);

  // Wheel page-flip throttle state
  let wheelAccum = 0;
  let lastWheelFlipMs = 0;

  let rootEl = $state<HTMLElement | null>(null);
  let shellEl = $state<HTMLElement | null>(null);
  let monthNavEl = $state<HTMLElement | null>(null);
  let calBodyEl = $state<HTMLElement | null>(null);
  let contentMeasureEl = $state<HTMLElement | null>(null);
  let footerEl = $state<HTMLElement | null>(null);
  let viewportWidth = $state(BASE_WIDTH);
  let hoverReporter: HoverZoneReporter | null = null;

  const inBrowserPreview = !isTauriRuntime();
  const calConfig = $derived(suiteConfig.calendar);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.calendar.overrides));
  const reminders = $derived(calConfig.reminders ?? []);
  const subscriptions = $derived(calConfig.subscriptions ?? []);
  const hasEnabledSubs = $derived(subscriptions.some((s) => s.enabled && s.url.trim().length > 0));
  const isCurrentMonth = $derived(viewYear === todayYear && viewMonth === todayMonth);

  const effectiveUiScale = $derived(() => {
    const target = appearance.widgetScale;
    if (!isTauriRuntime()) return target;
    const fitWidthScale = viewportWidth / BASE_WIDTH;
    const clamped = Math.min(target, fitWidthScale);
    return Math.max(0.7, Math.min(1.25, clamped));
  });

  const rootStyle = $derived(buildAppearanceRootStyle(appearance, effectState));

  $effect(() => {
    const paused = showSettings || reminderFormOpen;
    void appearance.hoverFadeEnabled;
    void isCurrentMonth;
    void hasEnabledSubs;
    void selectedIso;
    void hoverFaded;
    hoverReporter?.sync(paused);
    if (!appearance.hoverFadeEnabled) {
      hoverFaded = false;
      hoverFadeDirect = false;
    }
  });

  // Lookup map across all loaded years (current + adjacent years for leading/trailing cells & countdown)
  const dayMap = $derived(() => {
    const map = new Map<string, CalendarDayInfo>();
    for (const yrData of Object.values(yearCache)) {
      for (const d of yrData.days) {
        map.set(d.date, d);
      }
    }
    return map;
  });

  const remindersByDate = $derived(() => {
    const map = new Map<string, CalendarReminder[]>();
    for (const r of reminders) {
      const list = map.get(r.date) ?? [];
      list.push(r);
      map.set(r.date, list);
    }
    for (const list of map.values()) {
      list.sort((a, b) => (a.time ?? '99:99').localeCompare(b.time ?? '99:99'));
    }
    return map;
  });

  const syncedEventsByDate = $derived(() => {
    const map = new Map<string, SyncedCalendarEvent[]>();
    for (const ev of syncState.events) {
      const list = map.get(ev.date) ?? [];
      list.push(ev);
      map.set(ev.date, list);
    }
    return map;
  });

  const selectedReminders = $derived(remindersByDate().get(selectedIso) ?? []);
  const selectedSyncedEvents = $derived(syncedEventsByDate().get(selectedIso) ?? []);

  const weekdaysHeader = $derived(
    calConfig.weekStartSunday
      ? [
          { label: '日', weekend: true },
          { label: '一', weekend: false },
          { label: '二', weekend: false },
          { label: '三', weekend: false },
          { label: '四', weekend: false },
          { label: '五', weekend: false },
          { label: '六', weekend: true },
        ]
      : [
          { label: '一', weekend: false },
          { label: '二', weekend: false },
          { label: '三', weekend: false },
          { label: '四', weekend: false },
          { label: '五', weekend: false },
          { label: '六', weekend: true },
          { label: '日', weekend: true },
        ],
  );

  interface GridCell {
    iso: string;
    day: number;
    inMonth: boolean;
    isToday: boolean;
    isHoliday: boolean;
    isMakeup: boolean;
    badge: string;
    isSolarTag: boolean;
    fullDesc: string;
    weekdayChar: string;
    dotColors: string[];
    tooltip: string;
  }

  const monthCells = $derived(() => {
    const map = dayMap();
    const remMap = remindersByDate();
    const evMap = syncedEventsByDate();
    const first = new Date(viewYear, viewMonth, 1);
    const firstDow = first.getDay(); // 0=Sun..6=Sat
    const leading = calConfig.weekStartSunday ? firstDow : (firstDow + 6) % 7;
    const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
    const totalNeeded = leading + daysInMonth;
    const totalCells = Math.ceil(totalNeeded / 7) * 7;

    const startDate = new Date(viewYear, viewMonth, 1 - leading);
    const wkChars = ['日', '一', '二', '三', '四', '五', '六'];
    const cells: GridCell[] = [];

    for (let i = 0; i < totalCells; i++) {
      const d = new Date(startDate.getFullYear(), startDate.getMonth(), startDate.getDate() + i);
      const iso = formatIsoDate(d.getFullYear(), d.getMonth(), d.getDate());
      const info = map.get(iso);
      const dow = d.getDay();
      const isHoliday = info ? info.isHoliday : dow === 0 || dow === 6;
      const isMakeup = info ? info.isMakeupWorkday : false;
      const fullDesc = info?.description ?? '';
      const solarTerm = calConfig.showSolarTerms
        ? getExactSolarTerm(d.getFullYear(), d.getMonth() + 1, d.getDate())
        : null;
      const holidayBadge = isMakeup ? '補班' : compactHolidayLabel(fullDesc);
      const badge = holidayBadge || solarTerm || '';
      const isSolarTag = !holidayBadge && Boolean(solarTerm);

      const dayRems = remMap.get(iso) ?? [];
      const dayEvs = evMap.get(iso) ?? [];
      const dotColors: string[] = [];
      if (dayRems.some((r) => !r.completed)) {
        dotColors.push('var(--accent-primary)');
      } else if (dayRems.length > 0) {
        dotColors.push('var(--text-muted)');
      }
      for (const ev of dayEvs) {
        if (!dotColors.includes(ev.color) && dotColors.length < 3) {
          dotColors.push(ev.color);
        }
      }

      const tipParts = [iso];
      if (fullDesc) tipParts.push(fullDesc);
      if (solarTerm) tipParts.push(`節氣：${solarTerm}`);
      for (const r of dayRems.slice(0, 2)) {
        tipParts.push(`提醒: ${r.time ? `${r.time} ` : ''}${r.title}`);
      }
      for (const ev of dayEvs.slice(0, 2)) {
        tipParts.push(`${ev.startTime ? `${ev.startTime} ` : ''}${ev.title}`);
      }

      cells.push({
        iso,
        day: d.getDate(),
        inMonth: d.getMonth() === viewMonth,
        isToday: iso === todayIso,
        isHoliday,
        isMakeup,
        badge,
        isSolarTag,
        fullDesc,
        weekdayChar: info?.week || wkChars[dow],
        dotColors,
        tooltip: tipParts.join(' · '),
      });
    }
    return cells;
  });

  const currentYearData = $derived(yearCache[viewYear] ?? null);

  const monthHolidayCount = $derived(() => {
    const prefix = `${viewYear}-${String(viewMonth + 1).padStart(2, '0')}-`;
    const yr = yearCache[viewYear];
    if (!yr) return 0;
    return yr.days.filter((d) => d.date.startsWith(prefix) && d.isHoliday).length;
  });

  const selectedDayDetail = $derived(() => {
    const map = dayMap();
    const info = map.get(selectedIso);
    const [y, m, d] = selectedIso.split('-').map((n) => parseInt(n, 10));
    const dt = new Date(y, (m || 1) - 1, d || 1);
    const wk = ['日', '一', '二', '三', '四', '五', '六'][dt.getDay()];
    const isHoliday = info ? info.isHoliday : dt.getDay() === 0 || dt.getDay() === 6;
    const isMakeup = info ? info.isMakeupWorkday : false;
    const solarTerm = calConfig.showSolarTerms ? getSolarTermForDate(dt) : null;
    return {
      iso: selectedIso,
      display: `${y}/${String(m).padStart(2, '0')}/${String(d).padStart(2, '0')} (${info?.week || wk})`,
      description: info?.description || '',
      isHoliday,
      isMakeup,
      solarTerm,
    };
  });

  const nextHolidayInfo = $derived(() => {
    const allDays: CalendarDayInfo[] = [];
    const yrs = Object.keys(yearCache)
      .map(Number)
      .sort((a, b) => a - b);
    for (const yr of yrs) {
      allDays.push(...yearCache[yr].days);
    }
    const upcoming = allDays.find(
      (d) => d.date >= todayIso && d.isHoliday && d.description.trim().length > 0,
    );
    if (!upcoming) return null;

    const [ty, tm, td] = todayIso.split('-').map(Number);
    const [uy, um, ud] = upcoming.date.split('-').map(Number);
    const todayMs = Date.UTC(ty, tm - 1, td);
    const targetMs = Date.UTC(uy, um - 1, ud);
    const diffDays = Math.round((targetMs - todayMs) / 86400000);
    return {
      name: upcoming.description,
      shortDate: `${um}/${ud}`,
      diffDays,
    };
  });

  async function ensureYearLoaded(year: number, force = false) {
    if (!force && yearCache[year] && !yearCache[year].isFallback) return;
    loading = true;
    try {
      const data = await getTaiwanCalendarYear(year, force);
      yearCache = { ...yearCache, [year]: data };
    } catch {
      // Keep existing cache or weekend-only fallback
    } finally {
      loading = false;
      void syncWindowSize();
    }
  }

  async function runSubscriptionSync(force = true) {
    if (syncingSubs) return;
    syncingSubs = true;
    try {
      syncState = await syncCalendarSubscriptions(force);
    } finally {
      syncingSubs = false;
      void syncWindowSize();
    }
  }

  async function navigateMonth(delta: number) {
    const target = new Date(viewYear, viewMonth + delta, 1);
    viewYear = target.getFullYear();
    viewMonth = target.getMonth();
    await ensureYearLoaded(viewYear);
    if (viewMonth === 11) void ensureYearLoaded(viewYear + 1);
    if (viewMonth === 0) void ensureYearLoaded(viewYear - 1);
    void syncWindowSize();
  }

  async function jumpToToday() {
    const t = new Date();
    viewYear = t.getFullYear();
    viewMonth = t.getMonth();
    todayYear = t.getFullYear();
    todayMonth = t.getMonth();
    todayIso = formatIsoDate(t.getFullYear(), t.getMonth(), t.getDate());
    selectedIso = todayIso;
    await ensureYearLoaded(viewYear);
    void syncWindowSize();
  }

  function handleCalendarWheel(e: WheelEvent) {
    if (showSettings || reminderFormOpen) return;
    const target = e.target as HTMLElement | null;
    const scrollBox = target?.closest('.day-events-scroll') as HTMLElement | null;
    if (scrollBox && scrollBox.scrollHeight > scrollBox.clientHeight + 2) {
      return;
    }

    e.preventDefault();
    const nowTs = Date.now();
    if (nowTs - lastWheelFlipMs < 180) return;

    wheelAccum += e.deltaY;
    if (Math.abs(wheelAccum) >= 24) {
      const dir = wheelAccum > 0 ? 1 : -1;
      wheelAccum = 0;
      lastWheelFlipMs = nowTs;
      void navigateMonth(dir);
    }
  }

  function selectDate(iso: string) {
    selectedIso = iso;
    void syncWindowSize();
  }

  // ── Personal Reminders CRUD & External Calendar Deep-Link ──────────────────

  function toggleReminderForm() {
    reminderFormOpen = !reminderFormOpen;
    if (reminderFormOpen) {
      draftRemTitle = '';
      draftRemTime = '';
      draftRemNote = '';
      draftRemNotifyMins = 0;
      draftRemSound = true;
    }
    void syncWindowSize();
  }

  async function saveNewReminder(alsoPushExternal = false) {
    const title = draftRemTitle.trim();
    if (!title) return;
    const item: CalendarReminder = {
      id: `rem-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
      date: selectedIso,
      time: draftRemTime.trim() ? draftRemTime.trim() : null,
      title,
      note: draftRemNote.trim(),
      notifyMinutesBefore: draftRemNotifyMins,
      completed: false,
      soundEnabled: draftRemSound,
    };
    const next = [...reminders, item];
    reminderFormOpen = false;
    draftRemTitle = '';
    draftRemTime = '';
    draftRemNote = '';
    await updateCalendarConfig({ reminders: next });

    if (alsoPushExternal) {
      openExternalCalendarForReminder(item);
    }
  }

  async function toggleReminderCompleted(id: string) {
    const next = reminders.map((r) => (r.id === id ? { ...r, completed: !r.completed } : r));
    await updateCalendarConfig({ reminders: next });
  }

  async function deleteReminder(id: string) {
    const next = reminders.filter((r) => r.id !== id);
    await updateCalendarConfig({ reminders: next });
  }

  function openExternalCalendarForReminder(r: CalendarReminder) {
    const provider = calConfig.quickCalendarProvider ?? 'google';
    if (provider === 'none') return;
    const url =
      provider === 'outlook' ? buildOutlookCalendarUrl(r) : buildGoogleCalendarUrl(r);
    void openExternalUrl(url);
  }

  // ── Reminder Desktop Popup Scheduler ───────────────────────────────────────

  function parseLocalDateTimeMs(isoDate: string, hm: string): number | null {
    if (!/^\d{4}-\d{2}-\d{2}$/.test(isoDate) || !/^\d{2}:\d{2}$/.test(hm)) return null;
    const y = Number(isoDate.slice(0, 4));
    const m = Number(isoDate.slice(5, 7)) - 1;
    const d = Number(isoDate.slice(8, 10));
    const [hh, mm] = hm.split(':').map(Number);
    return new Date(y, m, d, hh, mm, 0, 0).getTime();
  }

  function fireReminderAlert(input: {
    id: string;
    title: string;
    subtitle: string;
    soundEnabled: boolean;
  }) {
    if (input.soundEnabled) {
      startRepeatingChime('alarm');
    }
    if (isTauriRuntime()) {
      void showAlertWindow({
        kind: 'reminder',
        id: input.id,
        title: input.title,
        subtitle: input.subtitle,
        snoozeMinutes: 5,
        durationSecs: null,
        soundEnabled: input.soundEnabled,
        sourceWidget: 'calendar',
      });
    }
  }

  function evaluateReminderAlerts() {
    const nowDate = new Date();
    const nowMs = nowDate.getTime();
    const curIso = formatIsoDate(nowDate.getFullYear(), nowDate.getMonth(), nowDate.getDate());

    // 1. Check snoozed reminders
    if (reminderSnoozeQueue.length > 0) {
      const due = reminderSnoozeQueue.find((s) => nowMs >= s.triggerAtMs);
      if (due) {
        reminderSnoozeQueue = reminderSnoozeQueue.filter((s) => s !== due);
        fireReminderAlert({
          id: due.id,
          title: due.title,
          subtitle: due.subtitle,
          soundEnabled: due.soundEnabled,
        });
        return;
      }
    }

    // 2. Check personal timed reminders
    for (const r of reminders) {
      if (r.completed || !r.time) continue;
      const targetMs = parseLocalDateTimeMs(r.date, r.time);
      if (targetMs === null) continue;
      const triggerMs = targetMs - (r.notifyMinutesBefore ?? 0) * 60_000;
      const key = `rem:${r.id}:${triggerMs}`;
      if (triggeredReminderKeys.has(key)) continue;
      if (nowMs >= triggerMs && nowMs < triggerMs + 90_000) {
        triggeredReminderKeys.add(key);
        const leadText =
          r.notifyMinutesBefore > 0 ? `（${r.notifyMinutesBefore} 分後）` : '';
        fireReminderAlert({
          id: r.id,
          title: r.title,
          subtitle: `${r.date} ${r.time}${leadText}${r.note ? ` · ${r.note}` : ''}`,
          soundEnabled: r.soundEnabled,
        });
        return;
      }
    }

    // 3. Optionally notify synced email/ICS events 5 minutes before start
    if (calConfig.notifySyncedEvents) {
      for (const ev of syncState.events) {
        if (ev.date !== curIso || ev.allDay || !ev.startTime) continue;
        const targetMs = parseLocalDateTimeMs(ev.date, ev.startTime);
        if (targetMs === null) continue;
        const triggerMs = targetMs - 5 * 60_000;
        const key = `ics:${ev.uid}:${triggerMs}`;
        if (triggeredReminderKeys.has(key)) continue;
        if (nowMs >= triggerMs && nowMs < triggerMs + 90_000) {
          triggeredReminderKeys.add(key);
          fireReminderAlert({
            id: ev.uid,
            title: ev.title,
            subtitle: `${ev.subscriptionName} · ${ev.startTime}${ev.location ? ` @ ${ev.location}` : ''}`,
            soundEnabled: true,
          });
          return;
        }
      }
    }
  }

  function computeTargetHeight(): number {
    if (showSettings) return 560;
    const rows = monthCells().length / 7;
    const hasItems = selectedReminders.length > 0 || selectedSyncedEvents.length > 0;
    const detailExtra =
      (calConfig.showHolidayPanel || reminderFormOpen || hasItems ? 62 : 0) +
      (reminderFormOpen ? 128 : 0) +
      (hasItems ? Math.min(116, (selectedReminders.length + selectedSyncedEvents.length) * 32) : 0);
    return 144 + rows * 44 + detailExtra;
  }

  async function syncWindowSize() {
    const scale = appearance.widgetScale;
    if (showSettings) {
      void resizeWidgetWindow(BASE_WIDTH * scale, 560 * scale);
      return;
    }
    await tick();
    let targetH = computeTargetHeight();
    if (shellEl && contentMeasureEl && footerEl) {
      const headerEl = shellEl.querySelector('header');
      const navEl = shellEl.querySelector('.month-nav-bar');
      const headerH = headerEl ? headerEl.getBoundingClientRect().height : 36;
      const navH = navEl ? navEl.getBoundingClientRect().height : 30;
      const contentH = contentMeasureEl.offsetHeight;
      const footerH = footerEl.offsetHeight;
      const z = effectiveUiScale() || 1;
      const measured = Math.ceil((headerH + navH) / z + contentH + footerH + 6);
      if (measured >= 280 && measured <= 720) {
        targetH = measured;
      }
    }
    void resizeWidgetWindow(BASE_WIDTH * scale, targetH * scale);
  }

  const calendarSaver = createCoalescedSaver(
    saveCalendarConfig,
    (st) => {
      effectState = st;
    },
    110,
  );

  async function updateCalendarConfig(patch: Partial<CalendarWidgetConfig>) {
    const prevApp = appearance;
    const next: CalendarWidgetConfig = { ...suiteConfig.calendar, ...patch };
    suiteConfig = { ...suiteConfig, calendar: next };
    const nextApp = resolveAppearance(suiteConfig.global, next.overrides);
    const needsResize =
      patch.weekStartSunday !== undefined ||
      patch.showHolidayPanel !== undefined ||
      patch.reminders !== undefined ||
      patch.subscriptions !== undefined ||
      Math.abs(nextApp.widgetScale - prevApp.widgetScale) > 0.001 ||
      Math.abs(nextApp.fontScale - prevApp.fontScale) > 0.001;
    calendarSaver.schedule(next, patch.reminders !== undefined || patch.subscriptions !== undefined);
    if (needsResize) {
      void syncWindowSize();
    }
  }

  async function handleTogglePin() {
    const nextPin = !appearance.alwaysOnTop;
    await setWidgetAlwaysOnTop('calendar', nextPin);
    if (suiteConfig.calendar.overrides.enabled) {
      suiteConfig = {
        ...suiteConfig,
        calendar: {
          ...suiteConfig.calendar,
          overrides: { ...suiteConfig.calendar.overrides, alwaysOnTop: nextPin },
        },
      };
    } else {
      suiteConfig = {
        ...suiteConfig,
        global: { ...suiteConfig.global, alwaysOnTop: nextPin },
      };
    }
  }

  async function handleSetWidgetVisible(widgetId: string, visible: boolean) {
    visibleWidgets = await setWidgetVisible(widgetId, visible);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (showSettings) {
        showSettings = false;
        void syncWindowSize();
      } else if (reminderFormOpen) {
        reminderFormOpen = false;
        void syncWindowSize();
      }
    }
  }

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let ro: ResizeObserver | undefined;
    let reminderTimer: ReturnType<typeof setInterval> | undefined;
    let icsRefreshTimer: ReturnType<typeof setInterval> | undefined;

    if (rootEl && typeof ResizeObserver !== 'undefined') {
      ro = new ResizeObserver((entries) => {
        for (const entry of entries) {
          if (entry.contentRect.width > 0) {
            viewportWidth = entry.contentRect.width;
          }
        }
      });
      ro.observe(rootEl);
    }

    const wheelTargets = [monthNavEl, calBodyEl].filter((el): el is HTMLElement => el !== null);
    for (const el of wheelTargets) {
      el.addEventListener('wheel', handleCalendarWheel, { passive: false });
    }

    hoverReporter = createHoverZoneReporter(
      () => shellEl,
      () => showSettings || reminderFormOpen,
    );
    hoverReporter.sync(showSettings);

    (async () => {
      suiteConfig = await getSuiteConfig();
      visibleWidgets = await getVisibleWidgets();
      effectState = await applyWindowAppearance('calendar');
      syncState = await getCachedCalendarEvents();

      await ensureYearLoaded(viewYear);
      if (viewMonth >= 9) {
        void ensureYearLoaded(viewYear + 1);
      }
      if ((suiteConfig.calendar.subscriptions ?? []).some((s) => s.enabled && s.url.trim())) {
        void runSubscriptionSync(true);
      }
      void syncWindowSize();
      hoverReporter?.sync(showSettings);

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevApp = appearance;
          if (calendarSaver.isBusy()) {
            suiteConfig = { ...updated, calendar: suiteConfig.calendar };
            return;
          }
          suiteConfig = updated;
          const nextApp = resolveAppearance(updated.global, updated.calendar.overrides);
          if (
            nextApp.theme !== prevApp.theme ||
            nextApp.backdropMode !== prevApp.backdropMode ||
            nextApp.cornerStyle !== prevApp.cornerStyle
          ) {
            void applyWindowAppearance('calendar').then((st) => {
              effectState = st;
            });
          }
          if (
            Math.abs(nextApp.widgetScale - prevApp.widgetScale) > 0.001 ||
            Math.abs(nextApp.fontScale - prevApp.fontScale) > 0.001
          ) {
            void syncWindowSize();
          }
          hoverReporter?.sync(showSettings || reminderFormOpen);
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
        onTrayRefresh: () => {
          void ensureYearLoaded(viewYear, true);
          if (hasEnabledSubs) void runSubscriptionSync(true);
        },
        onHoverFadeChanged: ({ faded, direct }) => {
          hoverFaded = faded;
          hoverFadeDirect = direct;
        },
        onAlertAction: (ev) => {
          if (ev.sourceWidget !== 'calendar') return;
          stopRepeatingChime();
          if (ev.action === 'complete') {
            const exists = reminders.some((r) => r.id === ev.id);
            if (exists) {
              void updateCalendarConfig({
                reminders: reminders.map((r) =>
                  r.id === ev.id ? { ...r, completed: true } : r,
                ),
              });
            }
          } else if (ev.action === 'snooze') {
            const rem = reminders.find((r) => r.id === ev.id);
            reminderSnoozeQueue = [
              ...reminderSnoozeQueue,
              {
                id: ev.id,
                title: rem ? `${rem.title}（稍後提醒）` : '行事曆提醒',
                subtitle: rem?.time ? `${rem.date} ${rem.time}` : selectedIso,
                soundEnabled: rem?.soundEnabled ?? true,
                triggerAtMs: Date.now() + 5 * 60_000,
              },
            ];
          }
        },
      });

      reminderTimer = setInterval(() => {
        const cur = new Date();
        const iso = formatIsoDate(cur.getFullYear(), cur.getMonth(), cur.getDate());
        if (iso !== todayIso) {
          todayIso = iso;
          todayYear = cur.getFullYear();
          todayMonth = cur.getMonth();
        }
        evaluateReminderAlerts();
      }, 15 * 1000);

      // Periodic 30-minute background ICS refresh
      icsRefreshTimer = setInterval(() => {
        if (hasEnabledSubs) {
          void runSubscriptionSync(true);
        }
      }, 30 * 60 * 1000);
    })();

    return () => {
      calendarSaver.cancel();
      for (const el of wheelTargets) {
        el.removeEventListener('wheel', handleCalendarWheel);
      }
      stopRepeatingChime();
      hoverReporter?.destroy();
      hoverReporter = null;
      ro?.disconnect();
      cleanupEvents?.();
      if (reminderTimer) clearInterval(reminderTimer);
      if (icsRefreshTimer) clearInterval(icsRefreshTimer);
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<main
  bind:this={rootEl}
  class="widget-root theme-{appearance.theme}"
  class:backdrop-transparent-glow={appearance.backdropMode === 'transparent-glow'}
  class:browser-stage={inBrowserPreview}
  style={rootStyle}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={shellEl}
    class="widget-shell"
    class:controls-visible={isHovering || hoverFadeDirect}
    class:hover-faded={appearance.hoverFadeEnabled && hoverFaded && !showSettings && !reminderFormOpen}
    class:hover-faded-peer={appearance.hoverFadeEnabled && hoverFaded && !hoverFadeDirect && !showSettings && !reminderFormOpen}
    style="zoom: {effectiveUiScale()}; {inBrowserPreview ? `width: ${BASE_WIDTH}px; height: ${computeTargetHeight()}px;` : ''}"
    onmouseenter={() => {
      isHovering = true;
      if (inBrowserPreview && appearance.hoverFadeEnabled && !showSettings) {
        hoverFaded = true;
        hoverFadeDirect = true;
      }
    }}
    onmouseleave={() => {
      isHovering = false;
      if (inBrowserPreview) {
        hoverFaded = false;
        hoverFadeDirect = false;
      }
    }}
  >
    <div class="sheen-layer" aria-hidden="true"></div>

    <!-- Top Chrome Bar: Year + ROC Pill | Sync + Pin + Settings + Hide -->
    <header class="cal-header glow-scope" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <div class="cal-header-left">
        {#if appearance.hoverFadeEnabled}
          <span class="hover-reveal-controls">
            <HoverDragButton compact={true} />
          </span>
        {/if}
        <div class="year-title-group hover-fade-layer">
          <span class="year-main t-num">{viewYear}年</span>
          {#if calConfig.showRocYear && toRocYear(viewYear) > 0}
            <span class="roc-pill t-num">民國{toRocYear(viewYear)}</span>
          {/if}
        </div>
      </div>

      <div class="header-actions hover-reveal-controls">
        {#if hasEnabledSubs}
          <button
            type="button"
            class="icon-btn"
            class:spinning={syncingSubs}
            data-hover-keep="true"
            onclick={() => void runSubscriptionSync(true)}
            title={syncState.syncedAt
              ? `同步信箱行事曆（上次：${syncState.syncedAt} · ${syncState.events.length} 筆）`
              : '立即同步信箱行事曆'}
            aria-label="同步信箱行事曆"
          >
            <svg viewBox="0 0 18 18" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">
              <path d="M14.5 9a5.5 5.5 0 1 1-1.3-3.6" />
              <polyline points="14.5 3.3 14.5 6.4 11.4 6.4" />
            </svg>
          </button>
        {/if}

        <button
          type="button"
          class="icon-btn"
          class:active={appearance.alwaysOnTop}
          data-hover-keep="true"
          onclick={() => void handleTogglePin()}
          title={appearance.alwaysOnTop ? '取消視窗置頂' : '視窗置頂 (Always on Top)'}
          aria-label="切換視窗置頂"
        >
          <svg viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={appearance.alwaysOnTop ? 'currentColor' : 'none'} />
            <line x1="9" y1="11.2" x2="9" y2="15.2" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn"
          data-hover-keep="true"
          onclick={() => {
            showSettings = true;
            void syncWindowSize();
          }}
          title="臺灣行事曆與信箱同步設定"
          aria-label="設定"
        >
          <svg viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="9" cy="9" r="2.4" />
            <path d="M9 2.6v1.6M9 13.8v1.6M2.6 9h1.6M13.8 9h1.6M4.5 4.5l1.1 1.1M12.4 12.4l1.1 1.1M13.5 4.5l-1.1 1.1M5.6 12.4l-1.1 1.1" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn close-btn"
          data-hover-keep="true"
          onclick={() => void hideToTray()}
          title="隱藏至系統匣"
          aria-label="隱藏至系統匣"
        >
          <svg viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
            <line x1="5" y1="5" x2="13" y2="13" />
            <line x1="13" y1="5" x2="5" y2="13" />
          </svg>
        </button>
      </div>
    </header>

    <!-- Month Navigation Row: 12月    < > [本月] -->
    <div
      bind:this={monthNavEl}
      class="month-nav-bar glow-scope"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <span class="month-label t-num hover-fade-layer">{viewMonth + 1}月</span>

      <div class="month-nav-controls">
        <div class="month-stepper hover-reveal-controls">
          <button
            type="button"
            class="step-btn"
            data-hover-keep="true"
            onclick={() => void navigateMonth(-1)}
            title="上個月（也可使用滑鼠滾輪翻頁）"
            aria-label="上個月"
          >
            ‹
          </button>
          <button
            type="button"
            class="step-btn"
            data-hover-keep="true"
            onclick={() => void navigateMonth(1)}
            title="下個月（也可使用滑鼠滾輪翻頁）"
            aria-label="下個月"
          >
            ›
          </button>
        </div>

        <button
          type="button"
          class="this-month-btn"
          class:away={!isCurrentMonth}
          class:hover-reveal-controls={isCurrentMonth}
          data-hover-keep="true"
          onclick={() => void jumpToToday()}
          title="切回本月與今天"
        >
          本月
        </button>
      </div>
    </div>

    <div bind:this={calBodyEl} class="cal-body glow-scope">
      <div class="content-measure" bind:this={contentMeasureEl}>
        <div class="week-row hover-fade-layer" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
          {#each weekdaysHeader as wk}
            <span class="wk-cell" class:weekend={wk.weekend}>{wk.label}</span>
          {/each}
        </div>

        <div class="days-grid hover-fade-layer" role="grid" aria-label="{viewYear}年{viewMonth + 1}月日曆">
          {#each monthCells() as cell (cell.iso)}
            <button
              type="button"
              class="day-cell"
              class:outside={!cell.inMonth}
              class:holiday={cell.isHoliday}
              class:named-holiday={cell.isHoliday && cell.badge !== '' && !cell.isSolarTag}
              class:makeup={cell.isMakeup}
              class:today={cell.isToday}
              class:selected={cell.iso === selectedIso}
              onclick={() => selectDate(cell.iso)}
              title={cell.tooltip}
            >
              <span class="day-num t-num">{cell.day}</span>
              {#if cell.badge}
                <span class="day-tag" class:solar-tag={cell.isSolarTag}>{cell.badge}</span>
              {/if}
              {#if cell.dotColors.length > 0}
                <span class="day-dots" aria-hidden="true">
                  {#each cell.dotColors as color}
                    <span class="day-dot" style="background: {color};"></span>
                  {/each}
                </span>
              {/if}
            </button>
          {/each}
        </div>

        {#if calConfig.showHolidayPanel || reminderFormOpen || selectedReminders.length > 0 || selectedSyncedEvents.length > 0}
          <div class="holiday-strip card-surface">
            <div class="sel-row" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
              <div class="sel-left hover-fade-layer">
                <span class="sel-date t-num">{selectedDayDetail().display}</span>
                {#if selectedDayDetail().isMakeup}
                  <span class="sel-badge makeup">補行上班</span>
                {:else if selectedDayDetail().description}
                  <span class="sel-badge holiday">{selectedDayDetail().description}</span>
                {:else if selectedDayDetail().isHoliday}
                  <span class="sel-badge holiday">例假日</span>
                {:else}
                  <span class="sel-badge normal">上班日</span>
                {/if}
                {#if selectedDayDetail().solarTerm}
                  {@const st = selectedDayDetail().solarTerm!}
                  <span class="sel-badge solar" class:exact={st.isExactDay} title={st.tooltip}>
                    {st.name}
                  </span>
                {/if}
              </div>

              <button
                type="button"
                class="add-rem-btn"
                class:hover-reveal-controls={!reminderFormOpen}
                data-hover-keep="true"
                onclick={toggleReminderForm}
                title="於此日期新增提醒或行程"
              >
                {reminderFormOpen ? '收合' : '+ 提醒'}
              </button>
            </div>

            {#if reminderFormOpen}
              <div class="rem-form">
                <input
                  type="text"
                  class="rem-input"
                  bind:value={draftRemTitle}
                  maxlength="40"
                  placeholder="提醒標題（例：繳卡費、牙醫預約）"
                  aria-label="提醒標題"
                />
                <div class="rem-row-2">
                  <input
                    type="time"
                    class="rem-time t-num"
                    bind:value={draftRemTime}
                    title="提醒時間（留空為全天）"
                    aria-label="提醒時間"
                  />
                  <select
                    class="rem-select"
                    bind:value={draftRemNotifyMins}
                    disabled={!draftRemTime}
                    aria-label="提前提醒"
                  >
                    <option value={0}>準時提醒</option>
                    <option value={5}>5 分前</option>
                    <option value={15}>15 分前</option>
                    <option value={30}>30 分前</option>
                  </select>
                  <label class="rem-sound-chk" title="到期播放提醒鈴聲">
                    <input type="checkbox" bind:checked={draftRemSound} />
                    <span>鈴聲</span>
                  </label>
                </div>
                <input
                  type="text"
                  class="rem-input"
                  bind:value={draftRemNote}
                  maxlength="80"
                  placeholder="備註（選填）"
                  aria-label="備註"
                />
                <div class="rem-actions">
                  <button type="button" class="rem-btn ghost" onclick={toggleReminderForm}>
                    取消
                  </button>
                  {#if (calConfig.quickCalendarProvider ?? 'google') !== 'none'}
                    <button
                      type="button"
                      class="rem-btn secondary"
                      disabled={!draftRemTitle.trim()}
                      onclick={() => void saveNewReminder(true)}
                      title="儲存本地提醒並開啟信箱行事曆填入"
                    >
                      存並加入 {calConfig.quickCalendarProvider === 'outlook' ? 'Outlook' : 'Google'}
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="rem-btn primary"
                    disabled={!draftRemTitle.trim()}
                    onclick={() => void saveNewReminder(false)}
                  >
                    儲存
                  </button>
                </div>
              </div>
            {/if}

            {#if selectedReminders.length > 0 || selectedSyncedEvents.length > 0}
              <div class="day-events-scroll thin-scroll">
                {#each selectedReminders as rem (rem.id)}
                  <div class="event-row" class:done={rem.completed}>
                    <input
                      type="checkbox"
                      class="rem-check"
                      checked={rem.completed}
                      onchange={() => void toggleReminderCompleted(rem.id)}
                      aria-label="標記完成"
                    />
                    <span class="ev-time t-num">{rem.time || '全天'}</span>
                    <span class="ev-title" title={rem.note ? `${rem.title}：${rem.note}` : rem.title}>
                      {rem.title}
                    </span>
                    {#if (calConfig.quickCalendarProvider ?? 'google') !== 'none'}
                      <button
                        type="button"
                        class="ev-icon-btn"
                        onclick={() => openExternalCalendarForReminder(rem)}
                        title="同步寫入 {calConfig.quickCalendarProvider === 'outlook' ? 'Outlook' : 'Google'} 行事曆"
                        aria-label="寫入外部行事曆"
                      >
                        ↗
                      </button>
                    {/if}
                    <button
                      type="button"
                      class="ev-icon-btn danger"
                      onclick={() => void deleteReminder(rem.id)}
                      title="刪除提醒"
                      aria-label="刪除提醒"
                    >
                      ×
                    </button>
                  </div>
                {/each}

                {#each selectedSyncedEvents as ev (ev.uid)}
                  <div
                    class="event-row synced"
                    title="{ev.subscriptionName}{ev.location ? ` · ${ev.location}` : ''}{ev.description ? `\n${ev.description}` : ''}"
                  >
                    <span class="ev-color-bar" style="background: {ev.color};"></span>
                    <span class="ev-time t-num">{ev.allDay ? '全天' : ev.startTime || ''}</span>
                    <span class="ev-title">{ev.title}</span>
                    <span class="ev-source">{ev.subscriptionName}</span>
                  </div>
                {/each}
              </div>
            {/if}

            {#if calConfig.showHolidayPanel && nextHolidayInfo()}
              {@const next = nextHolidayInfo()!}
              <div class="countdown-row t-caption hover-fade-layer" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
                <span class="cd-label">下個國定假日</span>
                <span class="cd-val t-num">
                  <strong>{next.name}</strong>
                  ({next.shortDate} · {next.diffDays === 0 ? '就是今天' : `還有 ${next.diffDays} 天`})
                </span>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>

    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <footer class="cal-footer glow-scope hover-fade-layer" bind:this={footerEl} data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <span class="t-caption">
        {#if loading}
          更新臺灣行事曆中...
        {:else if hasEnabledSubs}
          {syncingSubs ? '同步信箱行事曆中...' : `已連結 ${subscriptions.filter((s) => s.enabled).length} 個信箱行事曆`}
        {:else if currentYearData}
          {currentYearData.source}
        {:else}
          臺灣行事曆
        {/if}
      </span>
      <span class="t-caption t-num holiday-count">本月假日 {monthHolidayCount()} 天</span>
    </footer>

    {#if showSettings}
      <CalendarSettingsSheet
        globalSettings={suiteConfig.global}
        calendarConfig={suiteConfig.calendar}
        {visibleWidgets}
        {syncState}
        syncing={syncingSubs}
        onUpdateCalendar={(patch) => void updateCalendarConfig(patch)}
        onSyncSubscriptions={() => void runSubscriptionSync(true)}
        onOpenGlobalCenter={() => void openSettingsCenter()}
        onSetWidgetVisible={(id, visible) => void handleSetWidgetVisible(id, visible)}
        onClose={() => {
          showSettings = false;
          void syncWindowSize();
        }}
      />
    {/if}
  </div>
</main>

<style>
  .widget-root {
    width: 100%;
    height: 100%;
    display: flex;
  }

  .widget-root.browser-stage {
    align-items: center;
    justify-content: center;
    background: radial-gradient(circle at 20% 20%, #3b82f6 0%, #1e293b 45%, #0f172a 100%);
    padding: 24px;
  }

  .widget-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--surface-shell);
    border-radius: var(--radius-shell);
    border: 1px solid var(--border-outer);
    box-shadow: var(--shell-shadow);
    overflow: hidden;
  }

  .sheen-layer {
    position: absolute;
    inset: 0;
    background: var(--shell-sheen);
    pointer-events: none;
    z-index: 1;
  }

  .cal-header {
    position: relative;
    z-index: 10;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 8px 11px 3px;
    cursor: grab;
  }

  .cal-header:active,
  .month-nav-bar:active {
    cursor: grabbing;
  }

  .cal-header-left {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .year-title-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .year-main {
    font-family: var(--font-display);
    font-size: calc(0.84rem * var(--font-scale));
    font-weight: 650;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .roc-pill {
    font-size: var(--fs-micro);
    font-weight: 600;
    color: var(--accent-secondary);
    background: var(--accent-secondary-soft);
    padding: 1px 6px;
    border-radius: 999px;
    white-space: nowrap;
  }

  .header-actions {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .icon-btn.spinning svg {
    animation: spin-sync 900ms linear infinite;
  }

  @keyframes spin-sync {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }

  /* ── Month Navigation Bar: < 5月 >    [本月] ── */
  .month-nav-bar {
    position: relative;
    z-index: 9;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 2px 11px 5px;
    cursor: grab;
  }

  .month-nav-controls {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .month-stepper {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .step-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: 1px solid var(--border-inner);
    border-radius: 50%;
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 14px;
    font-weight: 650;
    line-height: 1;
    padding: 0 0 1px;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease, transform 90ms ease;
  }

  .step-btn:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .step-btn:active {
    transform: scale(0.92);
  }

  .month-label {
    text-align: left;
    font-family: var(--font-display);
    font-size: calc(1.08rem * var(--font-scale));
    font-weight: 700;
    color: var(--text-primary);
    letter-spacing: 0.01em;
    white-space: nowrap;
  }

  .this-month-btn {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 3px 10px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, color 130ms ease, border-color 130ms ease, transform 90ms ease;
  }

  .this-month-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
    border-color: var(--border-outer);
  }

  .this-month-btn.away {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent-primary) 45%, transparent);
    color: var(--accent-primary);
  }

  .this-month-btn.away:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .this-month-btn:active {
    transform: scale(0.94);
  }

  .cal-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    padding: 1px 11px 6px;
  }

  .content-measure {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .week-row {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    text-align: center;
    padding: 2px 0;
    cursor: grab;
  }

  .week-row:active,
  .cal-footer:active {
    cursor: grabbing;
  }

  .wk-cell {
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.04em;
  }

  .wk-cell.weekend {
    color: var(--calendar-holiday);
  }

  .days-grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 3px;
  }

  .day-cell {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 41px;
    padding: 2px 1px 4px;
    border-radius: calc(var(--radius-card) - 2px);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-primary);
    font-family: inherit;
    cursor: pointer;
    gap: 1px;
    transition: background 130ms ease, border-color 130ms ease, transform 100ms ease;
  }

  .day-cell:hover {
    background: var(--surface-hover);
  }

  .day-cell:active {
    transform: scale(0.95);
  }

  .day-cell.outside {
    opacity: 0.28;
  }

  .day-cell.outside.named-holiday {
    background: color-mix(in srgb, var(--calendar-holiday) 7%, transparent);
    border-color: transparent;
  }

  .day-cell.outside.holiday .day-num,
  .day-cell.outside .day-tag {
    opacity: 0.78;
  }

  .day-cell.holiday .day-num {
    color: var(--calendar-holiday);
    font-weight: 700;
  }

  .day-cell.named-holiday {
    background: var(--calendar-holiday-soft);
    border-color: var(--calendar-holiday-border);
  }

  .day-cell.makeup {
    background: var(--calendar-makeup-soft);
  }

  .day-cell.makeup .day-tag {
    color: var(--calendar-makeup);
  }

  .day-cell.selected {
    border-color: var(--accent-primary);
    background: var(--surface-hover);
  }

  .day-cell.today {
    background: var(--accent-primary);
    border-color: var(--accent-primary);
  }

  .day-cell.today .day-num,
  .day-cell.today .day-tag {
    color: var(--accent-contrast);
  }

  .day-num {
    font-size: var(--fs-body);
    font-weight: 600;
    line-height: 1.1;
  }

  .day-tag {
    font-size: calc(0.55rem * var(--font-scale));
    font-weight: 650;
    line-height: 1.05;
    color: var(--calendar-holiday);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .day-tag.solar-tag {
    color: var(--accent-primary);
  }

  .day-dots {
    position: absolute;
    bottom: 2px;
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }

  .day-dot {
    width: 4px;
    height: 4px;
    border-radius: 50%;
  }

  .day-cell.today .day-dot {
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.25);
  }

  /* ── Selected Day Detail + Reminders & Email Events ── */
  .holiday-strip {
    padding: 7px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .sel-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    cursor: grab;
  }

  .sel-left {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .sel-date {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .sel-badge {
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 1px 6px;
    border-radius: 999px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 108px;
  }

  .sel-badge.holiday {
    background: var(--calendar-holiday-soft);
    color: var(--calendar-holiday);
  }

  .sel-badge.makeup {
    background: var(--calendar-makeup-soft);
    color: var(--calendar-makeup);
  }

  .sel-badge.normal {
    background: var(--surface-pill);
    color: var(--text-secondary);
  }

  .sel-badge.solar {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .sel-badge.solar.exact {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .add-rem-btn {
    border: 1px solid var(--border-inner);
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 2px 8px;
    border-radius: 999px;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 120ms ease, color 120ms ease;
  }

  .add-rem-btn:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .rem-form {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-top: 4px;
    border-top: 1px solid var(--border-inner);
  }

  .rem-input {
    width: 100%;
    padding: 5px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    outline: none;
  }

  .rem-input:focus,
  .rem-time:focus,
  .rem-select:focus {
    border-color: var(--accent-primary);
  }

  .rem-row-2 {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .rem-time {
    width: 96px;
    padding: 4px 6px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-micro);
    outline: none;
  }

  .rem-select {
    flex: 1;
    min-width: 0;
    padding: 4px 6px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    outline: none;
  }

  .rem-select:disabled {
    opacity: 0.45;
  }

  .rem-sound-chk {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .rem-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 5px;
  }

  .rem-btn {
    border: 1px solid transparent;
    border-radius: 999px;
    padding: 3px 9px;
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    cursor: pointer;
  }

  .rem-btn.ghost {
    background: var(--surface-pill);
    border-color: var(--border-inner);
    color: var(--text-secondary);
  }

  .rem-btn.secondary {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent-primary) 40%, transparent);
    color: var(--accent-primary);
  }

  .rem-btn.primary {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .rem-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .day-events-scroll {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 112px;
    overflow-y: auto;
    padding-top: 4px;
    border-top: 1px solid var(--border-inner);
  }

  .event-row {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 3px 5px;
    border-radius: calc(var(--radius-card) - 4px);
    background: var(--surface-pill);
    font-size: var(--fs-micro);
  }

  .event-row.done {
    opacity: 0.55;
  }

  .event-row.done .ev-title {
    text-decoration: line-through;
  }

  .rem-check {
    width: 12px;
    height: 12px;
    margin: 0;
    accent-color: var(--accent-primary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .ev-color-bar {
    width: 3px;
    height: 12px;
    border-radius: 999px;
    flex-shrink: 0;
  }

  .ev-time {
    color: var(--accent-primary);
    font-weight: 650;
    flex-shrink: 0;
    font-size: 10px;
  }

  .ev-title {
    flex: 1;
    min-width: 0;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ev-source {
    font-size: 9.5px;
    color: var(--text-muted);
    max-width: 68px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .ev-icon-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
  }

  .ev-icon-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .ev-icon-btn.danger:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.22));
    color: var(--close-hover-fg, #fca5a5);
  }

  .countdown-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    border-top: 1px solid var(--border-inner);
    padding-top: 4px;
    cursor: grab;
  }

  .cd-label {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .cd-val {
    color: var(--text-secondary);
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cd-val strong {
    color: var(--calendar-holiday);
    font-weight: 650;
  }

  .cal-footer {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 5px 12px 6px;
    border-top: 1px solid var(--border-inner);
    cursor: grab;
  }

  .holiday-count {
    color: var(--calendar-holiday);
    font-weight: 600;
  }

  .close-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.2));
    color: var(--close-hover-fg, #fca5a5);
  }
</style>
