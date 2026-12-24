<script lang="ts">
  import { onMount } from 'svelte';
  import { createHoverZoneReporter, type HoverZoneReporter } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    createCoalescedSaver,
    getSuiteConfig,
    getTaiwanCalendarYear,
    getVisibleWidgets,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openSettingsCenter,
    resizeWidgetWindow,
    respondAlert,
    saveClockConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
    showAlertWindow,
    startWindowDrag,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import type { CalendarDayInfo } from '../../models/calendar';
  import { startRepeatingChime, stopRepeatingChime } from '../../models/chime';
  import { getSolarTermForDate } from '../../models/solarTerms';
  import {
    computeDirectionalShadow,
    formatAlarmTime,
    formatClockPattern,
    formatCountdownSecs,
    getAmPmLabel,
    hexToRgba,
    resolveClockFontCss,
    shouldAlarmTriggerAt,
  } from '../../models/clock';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type AlarmItem,
    type ClockStyle,
    type ClockWidgetConfig,
    type CountdownItem,
    type StopwatchItem,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import HoverDragButton from '../shared/HoverDragButton.svelte';
  import AlarmPanel from './AlarmPanel.svelte';
  import AnalogClockFace from './AnalogClockFace.svelte';
  import ClockSettingsSheet from './ClockSettingsSheet.svelte';
  import SevenSegmentClock from './SevenSegmentClock.svelte';
  import StopwatchPanel, { type StopwatchRuntime } from './StopwatchPanel.svelte';
  import TimerPanel, { type TimerRuntime } from './TimerPanel.svelte';

  type ClockMode = 'clock' | 'alarm' | 'stopwatch' | 'timer';

  interface RingingAlert {
    kind: 'alarm' | 'timer';
    id: string;
    title: string;
    subtitle: string;
    snoozeMinutes?: number;
    durationSecs?: number;
    soundEnabled: boolean;
  }

  interface SnoozeEntry {
    alarmId: string;
    triggerAtMs: number;
    title: string;
    snoozeMinutes: number;
    soundEnabled: boolean;
  }

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  let rootEl = $state<HTMLElement | null>(null);
  let hoverReporter: HoverZoneReporter | null = null;
  let hoverFaded = $state(false);
  let hoverFadeDirect = $state(false);

  let now = $state(new Date());
  let nowMs = $state(Date.now());
  let activeMode = $state<ClockMode>('clock');
  let showControls = $state(false);
  let showSettings = $state(false);
  let isHovering = $state(false);
  let visibleWidgets = $state<string[]>(['clock']);

  // Taiwan government calendar cache for alarm national-holiday avoidance
  let calendarMap = $state<Map<string, CalendarDayInfo>>(new Map());
  let loadedCalendarYear = $state<number | null>(null);

  // Persistent runtime state for multiple stopwatches & countdowns (survives tab switching)
  let stopwatchRuntimes = $state<Record<string, StopwatchRuntime>>({});
  let timerRuntimes = $state<Record<string, TimerRuntime>>({});

  // Alarm deduplication, snooze queue, and active ringing state
  const triggeredAlarmKeys = new Set<string>();
  let snoozeQueue = $state<SnoozeEntry[]>([]);
  let activeRinging = $state<RingingAlert | null>(null);
  let usingExternalAlertWindow = $state(false);

  const inBrowserPreview = !isTauriRuntime();
  const clock = $derived(suiteConfig.clock);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.clock.overrides));

  const isAnalog = $derived(
    clock.style === 'analog-realistic' || clock.style === 'analog-glass',
  );
  const isTransparentGlow = $derived(appearance.backdropMode === 'transparent-glow');
  const isCircularFrameless = $derived(
    isAnalog &&
      (clock.hideAnalogFrame ?? true) &&
      activeMode === 'clock' &&
      !showSettings &&
      activeRinging === null,
  );
  const effectiveLedColor = $derived(
    clock.useCustomElectronicColor ? clock.electronicColor : 'var(--accent-primary)',
  );

  const STYLE_CYCLE: Array<{ id: ClockStyle; label: string }> = [
    { id: 'analog-realistic', label: '寫實' },
    { id: 'analog-glass', label: '玻璃' },
    { id: 'digital-electronic', label: '電子' },
    { id: 'digital-minimal', label: '數字' },
  ];

  const currentStyleLabel = $derived(
    STYLE_CYCLE.find((s) => s.id === clock.style)?.label ?? '樣式',
  );

  function cycleClockStyle() {
    const idx = STYLE_CYCLE.findIndex((s) => s.id === clock.style);
    const next = STYLE_CYCLE[(idx + 1) % STYLE_CYCLE.length];
    switchStyle(next.id);
  }

  const rootAppearanceStyle = $derived(buildAppearanceRootStyle(appearance, effectState));

  const enabledAlarmCount = $derived((clock.alarms ?? []).filter((a) => a.enabled).length);
  const runningStopwatchCount = $derived(
    (clock.stopwatches ?? []).filter((sw) => stopwatchRuntimes[sw.id]?.running).length,
  );
  const runningTimerCount = $derived(
    (clock.timers ?? []).filter((t) => timerRuntimes[t.id]?.running).length,
  );

  // Custom background support (WPF-Desktop-Clock style) when user enables custom bg color and not in transparent-glow or circular frameless
  const shellCustomBgStyle = $derived(() => {
    if (isTransparentGlow || isCircularFrameless) return '';
    if (clock.useCustomBgColor && activeMode === 'clock') {
      return `background: ${hexToRgba(clock.bgColor, clock.bgOpacity)};`;
    }
    return '';
  });

  const minimalTextStyle = $derived(() => {
    const parts: string[] = [
      `font-family: ${resolveClockFontCss(clock.fontFamily)}`,
      `font-size: ${Math.round(clock.fontSize * appearance.fontScale)}px`,
      `font-weight: ${clock.fontBold ? 700 : 300}`,
      `font-style: ${clock.fontItalic ? 'italic' : 'normal'}`,
    ];

    if (clock.useCustomTextColor) {
      parts.push(`color: ${hexToRgba(clock.textColor, clock.textOpacity)}`);
    }

    const shadows: string[] = [];
    if (clock.shadowEnabled) {
      shadows.push(
        computeDirectionalShadow(
          clock.shadowAngle,
          clock.shadowDepth,
          clock.shadowBlur,
          clock.shadowColor,
        ),
      );
    }
    if (isTransparentGlow && appearance.glowStrength > 0) {
      const r1 = (12 * appearance.glowStrength).toFixed(1);
      const r2 = (26 * appearance.glowStrength).toFixed(1);
      shadows.push(`0 0 ${r1}px ${appearance.glowColor}`);
      shadows.push(`0 0 ${r2}px ${hexToRgba(appearance.glowColor, 0.55)}`);
    }
    if (shadows.length > 0) {
      parts.push(`text-shadow: ${shadows.join(', ')}`);
    }
    return parts.join('; ');
  });

  const minimalAmPmStyle = $derived(() => {
    const size = Math.max(10, Math.round(clock.fontSize * 0.21 * appearance.fontScale));
    const parts: string[] = [
      `font-family: ${resolveClockFontCss(clock.fontFamily)}`,
      `font-size: ${size}px`,
      `font-weight: ${clock.fontBold ? 700 : 600}`,
      `font-style: ${clock.fontItalic ? 'italic' : 'normal'}`,
    ];
    if (clock.useCustomTextColor) {
      parts.push(`color: ${hexToRgba(clock.textColor, Math.max(0.25, clock.textOpacity * 0.88))}`);
    }
    if (isTransparentGlow && appearance.glowStrength > 0) {
      parts.push(`text-shadow: 0 0 ${(9 * appearance.glowStrength).toFixed(1)}px ${appearance.glowColor}`);
    }
    return parts.join('; ');
  });

  const minimalDateStyle = $derived(() => {
    const size = Math.max(12, Math.round(clock.fontSize * 0.3 * appearance.fontScale));
    const parts: string[] = [
      `font-family: ${resolveClockFontCss(clock.fontFamily)}`,
      `font-size: ${size}px`,
      `font-weight: ${clock.fontBold ? 600 : 450}`,
      `font-style: ${clock.fontItalic ? 'italic' : 'normal'}`,
    ];
    if (clock.useCustomTextColor) {
      parts.push(`color: ${hexToRgba(clock.textColor, Math.max(0.2, clock.textOpacity * 0.85))}`);
    }
    const shadows: string[] = [];
    if (clock.shadowEnabled) {
      shadows.push(
        computeDirectionalShadow(
          clock.shadowAngle,
          Math.max(1, clock.shadowDepth * 0.65),
          Math.max(2, clock.shadowBlur * 0.7),
          clock.shadowColor,
        ),
      );
    }
    if (isTransparentGlow && appearance.glowStrength > 0) {
      shadows.push(`0 0 ${(9 * appearance.glowStrength).toFixed(1)}px ${appearance.glowColor}`);
    }
    if (shadows.length > 0) {
      parts.push(`text-shadow: ${shadows.join(', ')}`);
    }
    return parts.join('; ');
  });

  const formattedTime = $derived(
    formatClockPattern(now, clock.timeFormat, {
      use24Hour: clock.use24Hour,
      showAmPm: clock.showAmPm,
      amPmStyle: clock.amPmStyle,
    }),
  );

  const showMinimalStandaloneAmPm = $derived(
    clock.showAmPm && !/\b(AM|PM)\b|上午|下午/.test(formattedTime),
  );

  const minimalAmPmLabel = $derived(getAmPmLabel(now, clock.amPmStyle));

  const formattedDate = $derived(
    clock.showDate && clock.dateFormat.trim()
      ? formatClockPattern(now, clock.dateFormat)
      : '',
  );

  // Recompute 24 solar term only when the local calendar day changes
  const todayDayKey = $derived(`${now.getFullYear()}-${now.getMonth()}-${now.getDate()}`);
  const todaySolarTerm = $derived.by(() => {
    void todayDayKey;
    return getSolarTermForDate(now);
  });
  const shouldShowSolarTerm = $derived(
    clock.showSolarTerm && (clock.showSolarTermPeriod || todaySolarTerm.isExactDay),
  );

  const hoverFadePaused = $derived(
    !appearance.hoverFadeEnabled ||
      showSettings ||
      activeRinging !== null ||
      activeMode !== 'clock',
  );

  const isHoverFadedActive = $derived(hoverFaded && !hoverFadePaused);
  const isHoverFadedPeer = $derived(hoverFaded && !hoverFadeDirect && !hoverFadePaused);

  // Sync native OS circular window mask whenever analog frameless state changes
  let lastSyncedCircular: boolean | null = null;
  $effect(() => {
    const wantMask = isCircularFrameless;
    if (lastSyncedCircular === wantMask) return;
    lastSyncedCircular = wantMask;
    void applyWindowAppearance('clock', wantMask).then((st) => {
      effectState = st;
    });
  });

  // Keep hover interactive rects synced whenever UI state changes
  $effect(() => {
    const paused = hoverFadePaused;
    // Reference reactive states that change layout/visibility of [data-hover-keep] buttons
    void showControls;
    void isHovering;
    void hoverFaded;
    void activeMode;
    void clock.style;
    void isCircularFrameless;
    hoverReporter?.sync(paused);
  });

  // Sync runtime dictionaries when stopwatch / timer definitions change
  $effect(() => {
    const sws = clock.stopwatches ?? [];
    let swChanged = false;
    const nextSw: Record<string, StopwatchRuntime> = { ...stopwatchRuntimes };
    for (const sw of sws) {
      if (!nextSw[sw.id]) {
        nextSw[sw.id] = { running: false, accumulatedMs: 0, startedAtMs: null, laps: [] };
        swChanged = true;
      }
    }
    for (const id of Object.keys(nextSw)) {
      if (!sws.some((s) => s.id === id)) {
        delete nextSw[id];
        swChanged = true;
      }
    }
    if (swChanged) stopwatchRuntimes = nextSw;
  });

  $effect(() => {
    const ts = clock.timers ?? [];
    let tChanged = false;
    const nextT: Record<string, TimerRuntime> = { ...timerRuntimes };
    for (const t of ts) {
      if (!nextT[t.id]) {
        const durMs = Math.max(1000, t.durationSecs * 1000);
        nextT[t.id] = {
          running: false,
          remainingMs: durMs,
          endAtMs: null,
          totalDurationMs: durMs,
          completed: false,
        };
        tChanged = true;
      }
    }
    for (const id of Object.keys(nextT)) {
      if (!ts.some((t) => t.id === id)) {
        delete nextT[id];
        tChanged = true;
      }
    }
    if (tChanged) timerRuntimes = nextT;
  });

  async function loadCalendarForYear(year: number) {
    if (loadedCalendarYear === year) return;
    loadedCalendarYear = year;
    try {
      const data = await getTaiwanCalendarYear(year);
      const map = new Map<string, CalendarDayInfo>();
      for (const day of data.days) {
        map.set(day.date, day);
      }
      calendarMap = map;
    } catch {
      // Allow retry later if transient error
      loadedCalendarYear = null;
    }
  }

  function computeRecommendedSize(): { w: number; h: number } {
    if (showSettings) {
      return { w: 380, h: 560 };
    }
    const scale = appearance.widgetScale;
    if (activeMode !== 'clock') {
      return {
        w: Math.max(288, Math.round(328 * scale)),
        h: Math.max(380, Math.round(430 * scale)),
      };
    }
    if (isAnalog) {
      const side = Math.round(272 * scale);
      return { w: side, h: side };
    }
    if (clock.style === 'digital-electronic') {
      const hasSubRow = clock.showDate || shouldShowSolarTerm;
      const baseW = clock.showSeconds
        ? clock.showAmPm
          ? 344
          : 324
        : clock.showAmPm
          ? 284
          : 262;
      const w = Math.round(baseW * scale);
      const h = Math.round((hasSubRow ? 152 : 124) * scale);
      return { w, h };
    }
    // digital-minimal: scale comfortably with configured fontSize (compact balanced left AM/PM)
    const fs = clock.fontSize * appearance.fontScale;
    const hasSubRow = Boolean(formattedDate) || shouldShowSolarTerm;
    const extraAmPm = showMinimalStandaloneAmPm ? 0.65 : 0;
    const lenFactor = Math.max(5.2, formattedTime.length * 0.62 + extraAmPm);
    const w = Math.min(740, Math.max(220, Math.round((fs * lenFactor + 44) * scale)));
    const h = Math.min(
      360,
      Math.max(108, Math.round((fs * (hasSubRow ? 1.95 : 1.45) + 42) * scale)),
    );
    return { w, h };
  }

  function syncWindowSize() {
    const { w, h } = computeRecommendedSize();
    void resizeWidgetWindow(w, h);
  }

  function switchMode(mode: ClockMode) {
    if (activeMode === mode) return;
    activeMode = mode;
    syncWindowSize();
  }

  const clockSaver = createCoalescedSaver(
    saveClockConfig,
    (st) => {
      effectState = st;
    },
    110,
  );

  async function updateClockConfig(patch: Partial<ClockWidgetConfig>, resize = false) {
    const prevStyle = suiteConfig.clock.style;
    const next: ClockWidgetConfig = { ...suiteConfig.clock, ...patch };
    suiteConfig = { ...suiteConfig, clock: next };
    const immediate =
      patch.alarms !== undefined ||
      patch.timers !== undefined ||
      patch.stopwatches !== undefined ||
      patch.clickThrough !== undefined ||
      patch.style !== undefined;
    clockSaver.schedule(next, immediate);
    if (
      resize ||
      (patch.style !== undefined && patch.style !== prevStyle) ||
      patch.fontSize !== undefined ||
      patch.showDate !== undefined ||
      patch.showSolarTerm !== undefined ||
      patch.showSolarTermPeriod !== undefined ||
      patch.showSeconds !== undefined ||
      patch.showAmPm !== undefined ||
      patch.use24Hour !== undefined
    ) {
      syncWindowSize();
    }
  }

  function switchStyle(style: ClockStyle) {
    void updateClockConfig({ style }, true);
  }

  // ── Alarm / Stopwatch / Timer Actions ──────────────────────────────────────

  function handleChangeAlarms(alarms: AlarmItem[]) {
    void updateClockConfig({ alarms });
  }

  function handleAddStopwatch() {
    const existing = clock.stopwatches ?? [];
    const nextItem: StopwatchItem = {
      id: `sw-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
      label: `碼表 ${existing.length + 1}`,
    };
    void updateClockConfig({ stopwatches: [...existing, nextItem] });
  }

  function handleRenameStopwatch(id: string, label: string) {
    const next = (clock.stopwatches ?? []).map((s) => (s.id === id ? { ...s, label } : s));
    void updateClockConfig({ stopwatches: next });
  }

  function handleToggleStopwatch(id: string) {
    const cur = stopwatchRuntimes[id] ?? {
      running: false,
      accumulatedMs: 0,
      startedAtMs: null,
      laps: [],
    };
    const t = Date.now();
    if (cur.running) {
      const acc = cur.accumulatedMs + (cur.startedAtMs !== null ? Math.max(0, t - cur.startedAtMs) : 0);
      stopwatchRuntimes = {
        ...stopwatchRuntimes,
        [id]: { ...cur, running: false, accumulatedMs: acc, startedAtMs: null },
      };
    } else {
      stopwatchRuntimes = {
        ...stopwatchRuntimes,
        [id]: { ...cur, running: true, startedAtMs: t },
      };
    }
  }

  function handleLapStopwatch(id: string) {
    const cur = stopwatchRuntimes[id];
    if (!cur || !cur.running || cur.startedAtMs === null) return;
    const totalMs = cur.accumulatedMs + Math.max(0, Date.now() - cur.startedAtMs);
    const prevTotal = cur.laps.length > 0 ? cur.laps[0].totalMs : 0;
    const lap = {
      index: cur.laps.length + 1,
      totalMs,
      deltaMs: Math.max(0, totalMs - prevTotal),
    };
    stopwatchRuntimes = {
      ...stopwatchRuntimes,
      [id]: { ...cur, laps: [lap, ...cur.laps] },
    };
  }

  function handleResetStopwatch(id: string) {
    stopwatchRuntimes = {
      ...stopwatchRuntimes,
      [id]: { running: false, accumulatedMs: 0, startedAtMs: null, laps: [] },
    };
  }

  function handleDeleteStopwatch(id: string) {
    const next = (clock.stopwatches ?? []).filter((s) => s.id !== id);
    const nextRt = { ...stopwatchRuntimes };
    delete nextRt[id];
    stopwatchRuntimes = nextRt;
    void updateClockConfig({ stopwatches: next });
  }

  function handleAddTimer(input: { label: string; durationSecs: number }) {
    const existing = clock.timers ?? [];
    const item: CountdownItem = {
      id: `timer-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
      label: input.label,
      durationSecs: input.durationSecs,
    };
    const durMs = input.durationSecs * 1000;
    timerRuntimes = {
      ...timerRuntimes,
      [item.id]: {
        running: false,
        remainingMs: durMs,
        endAtMs: null,
        totalDurationMs: durMs,
        completed: false,
      },
    };
    void updateClockConfig({ timers: [...existing, item] });
  }

  function handleToggleTimer(id: string) {
    const def = (clock.timers ?? []).find((t) => t.id === id);
    if (!def) return;
    const baseDurMs = Math.max(1000, def.durationSecs * 1000);
    const cur = timerRuntimes[id] ?? {
      running: false,
      remainingMs: baseDurMs,
      endAtMs: null,
      totalDurationMs: baseDurMs,
      completed: false,
    };
    const t = Date.now();
    nowMs = t;
    if (cur.running) {
      const rem = cur.endAtMs !== null ? Math.max(0, cur.endAtMs - t) : cur.remainingMs;
      timerRuntimes = {
        ...timerRuntimes,
        [id]: { ...cur, running: false, remainingMs: rem, endAtMs: null },
      };
    } else {
      const rem = cur.completed || cur.remainingMs <= 0 ? baseDurMs : cur.remainingMs;
      const total = cur.completed || cur.remainingMs <= 0 ? baseDurMs : cur.totalDurationMs;
      timerRuntimes = {
        ...timerRuntimes,
        [id]: {
          running: true,
          remainingMs: rem,
          endAtMs: t + rem,
          totalDurationMs: total,
          completed: false,
        },
      };
    }
  }

  function handleUpdateTimer(id: string, patch: { label: string; durationSecs: number }) {
    const durSecs = Math.max(1, Math.round(patch.durationSecs));
    const durMs = durSecs * 1000;
    const nextTimers = (clock.timers ?? []).map((t) =>
      t.id === id ? { ...t, label: patch.label, durationSecs: durSecs } : t,
    );
    nowMs = Date.now();
    timerRuntimes = {
      ...timerRuntimes,
      [id]: {
        running: false,
        remainingMs: durMs,
        endAtMs: null,
        totalDurationMs: durMs,
        completed: false,
      },
    };
    void updateClockConfig({ timers: nextTimers });
  }

  function handleAddMinuteTimer(id: string) {
    const def = (clock.timers ?? []).find((t) => t.id === id);
    if (!def) return;
    const cur = timerRuntimes[id] ?? {
      running: false,
      remainingMs: def.durationSecs * 1000,
      endAtMs: null,
      totalDurationMs: def.durationSecs * 1000,
      completed: false,
    };
    const addMs = 60_000;
    const t = Date.now();
    nowMs = t;
    if (cur.running && cur.endAtMs !== null) {
      const nextEnd = cur.endAtMs + addMs;
      const nextRem = Math.max(0, nextEnd - t);
      timerRuntimes = {
        ...timerRuntimes,
        [id]: {
          ...cur,
          endAtMs: nextEnd,
          remainingMs: nextRem,
          totalDurationMs: Math.max(cur.totalDurationMs, nextRem),
          completed: false,
        },
      };
    } else {
      const nextRem = cur.remainingMs + addMs;
      timerRuntimes = {
        ...timerRuntimes,
        [id]: {
          ...cur,
          remainingMs: nextRem,
          totalDurationMs: Math.max(cur.totalDurationMs, nextRem),
          completed: false,
        },
      };
    }
  }

  function handleResetTimer(id: string) {
    const def = (clock.timers ?? []).find((t) => t.id === id);
    if (!def) return;
    const durMs = Math.max(1000, def.durationSecs * 1000);
    timerRuntimes = {
      ...timerRuntimes,
      [id]: {
        running: false,
        remainingMs: durMs,
        endAtMs: null,
        totalDurationMs: durMs,
        completed: false,
      },
    };
  }

  function handleDeleteTimer(id: string) {
    const next = (clock.timers ?? []).filter((t) => t.id !== id);
    const nextRt = { ...timerRuntimes };
    delete nextRt[id];
    timerRuntimes = nextRt;
    void updateClockConfig({ timers: next });
  }

  // ── Ringing Alert Controls ─────────────────────────────────────────────────

  function triggerRinging(alert: RingingAlert) {
    activeRinging = alert;
    if (alert.soundEnabled) {
      startRepeatingChime(alert.kind);
    }
    if (isTauriRuntime()) {
      usingExternalAlertWindow = true;
      void showAlertWindow({
        kind: alert.kind,
        id: alert.id,
        title: alert.title,
        subtitle: alert.subtitle,
        snoozeMinutes: alert.snoozeMinutes ?? null,
        durationSecs: alert.durationSecs ?? null,
        soundEnabled: alert.soundEnabled,
        sourceWidget: 'clock',
      }).catch(() => {
        // Fallback to inline overlay if popup window failed to spawn
        usingExternalAlertWindow = false;
        const rec = computeRecommendedSize();
        void resizeWidgetWindow(Math.max(rec.w, 304), Math.max(rec.h, 212));
      });
    } else {
      usingExternalAlertWindow = false;
    }
  }

  function dismissRinging(fromExternal = false) {
    stopRepeatingChime();
    const wasExternal = usingExternalAlertWindow;
    activeRinging = null;
    usingExternalAlertWindow = false;
    if (wasExternal && !fromExternal) {
      void respondAlert('dismiss');
    } else if (!wasExternal && isTauriRuntime()) {
      syncWindowSize();
    }
  }

  function snoozeRinging(fromExternal = false) {
    const cur = activeRinging;
    const wasExternal = usingExternalAlertWindow;
    stopRepeatingChime();
    activeRinging = null;
    usingExternalAlertWindow = false;
    if (wasExternal && !fromExternal) {
      void respondAlert('snooze');
    } else if (!wasExternal && isTauriRuntime()) {
      syncWindowSize();
    }
    if (!cur || cur.kind !== 'alarm') return;
    const mins = Math.max(1, cur.snoozeMinutes ?? 5);
    snoozeQueue = [
      ...snoozeQueue,
      {
        alarmId: cur.id,
        triggerAtMs: Date.now() + mins * 60_000,
        title: `${cur.title}（貪睡）`,
        snoozeMinutes: mins,
        soundEnabled: cur.soundEnabled,
      },
    ];
  }

  function restartRingingTimer(fromExternal = false) {
    const cur = activeRinging;
    const wasExternal = usingExternalAlertWindow;
    stopRepeatingChime();
    activeRinging = null;
    usingExternalAlertWindow = false;
    if (wasExternal && !fromExternal) {
      void respondAlert('restart');
    } else if (!wasExternal && isTauriRuntime()) {
      syncWindowSize();
    }
    if (!cur || cur.kind !== 'timer') return;
    const def = (clock.timers ?? []).find((t) => t.id === cur.id);
    if (!def) return;
    const durMs = Math.max(1000, def.durationSecs * 1000);
    const t = Date.now();
    nowMs = t;
    timerRuntimes = {
      ...timerRuntimes,
      [def.id]: {
        running: true,
        remainingMs: durMs,
        endAtMs: t + durMs,
        totalDurationMs: durMs,
        completed: false,
      },
    };
  }

  // Periodic scheduler: checks alarms, snoozes, countdown timers, and year rollover
  function evaluateSchedules(currentDate: Date, currentMs: number) {
    // Reload Taiwan calendar if year rolled over
    if (loadedCalendarYear !== null && currentDate.getFullYear() !== loadedCalendarYear) {
      void loadCalendarForYear(currentDate.getFullYear());
    }

    // 1. Check snoozed alarms
    if (snoozeQueue.length > 0) {
      const due = snoozeQueue.find((s) => currentMs >= s.triggerAtMs);
      if (due) {
        snoozeQueue = snoozeQueue.filter((s) => s !== due);
        triggerRinging({
          kind: 'alarm',
          id: due.alarmId,
          title: due.title,
          subtitle: formatClockPattern(currentDate, clock.use24Hour ? 'HH:mm' : 'TT hh:mm', {
            use24Hour: clock.use24Hour,
            showAmPm: !clock.use24Hour,
            amPmStyle: clock.amPmStyle,
          }),
          snoozeMinutes: due.snoozeMinutes,
          soundEnabled: due.soundEnabled,
        });
      }
    }

    // 2. Check configured alarms
    const minuteTag = `${currentDate.getFullYear()}-${currentDate.getMonth() + 1}-${currentDate.getDate()}-${currentDate.getHours()}-${currentDate.getMinutes()}`;
    const alarms = suiteConfig.clock.alarms ?? [];
    let onceAlarmDisabled = false;
    let updatedAlarms: AlarmItem[] | null = null;

    for (const alarm of alarms) {
      if (!alarm.enabled) continue;
      const key = `${alarm.id}:${minuteTag}`;
      if (triggeredAlarmKeys.has(key)) continue;
      if (shouldAlarmTriggerAt(alarm, currentDate, calendarMap)) {
        triggeredAlarmKeys.add(key);
        if (triggeredAlarmKeys.size > 120) {
          const oldest = triggeredAlarmKeys.values().next().value;
          if (oldest) triggeredAlarmKeys.delete(oldest);
        }

        const fmt = formatAlarmTime(
          alarm.hour,
          alarm.minute,
          suiteConfig.clock.use24Hour,
          suiteConfig.clock.amPmStyle,
        );
        triggerRinging({
          kind: 'alarm',
          id: alarm.id,
          title: alarm.label || '鬧鐘響鈴',
          subtitle: fmt.tag ? `${fmt.tag} ${fmt.main}` : fmt.main,
          snoozeMinutes: alarm.snoozeMinutes || 5,
          soundEnabled: alarm.soundEnabled,
        });

        if (alarm.repeatMode === 'once') {
          onceAlarmDisabled = true;
          updatedAlarms = (updatedAlarms ?? alarms).map((a) =>
            a.id === alarm.id ? { ...a, enabled: false } : a,
          );
        }
      }
    }

    if (onceAlarmDisabled && updatedAlarms) {
      void updateClockConfig({ alarms: updatedAlarms });
    }

    // 3. Check running countdown timers for completion
    let finishedTimer: CountdownItem | null = null;
    let nextTimerRts: Record<string, TimerRuntime> | null = null;

    for (const item of suiteConfig.clock.timers ?? []) {
      const rt = timerRuntimes[item.id];
      if (!rt || !rt.running || rt.endAtMs === null) continue;
      if (currentMs >= rt.endAtMs) {
        if (!nextTimerRts) nextTimerRts = { ...timerRuntimes };
        nextTimerRts[item.id] = {
          ...rt,
          running: false,
          remainingMs: 0,
          endAtMs: null,
          completed: true,
        };
        finishedTimer = item;
      }
    }

    if (nextTimerRts) {
      timerRuntimes = nextTimerRts;
    }
    if (finishedTimer) {
      triggerRinging({
        kind: 'timer',
        id: finishedTimer.id,
        title: finishedTimer.label || '倒數計時結束',
        subtitle: `計時 ${formatCountdownSecs(finishedTimer.durationSecs)} 已完成`,
        durationSecs: finishedTimer.durationSecs,
        soundEnabled: true,
      });
    }
  }

  // ── Window Chrome & Interactions ───────────────────────────────────────────

  async function handleTogglePin() {
    const nextPin = !appearance.alwaysOnTop;
    await setWidgetAlwaysOnTop('clock', nextPin);
    if (suiteConfig.clock.overrides.enabled) {
      suiteConfig = {
        ...suiteConfig,
        clock: {
          ...suiteConfig.clock,
          overrides: { ...suiteConfig.clock.overrides, alwaysOnTop: nextPin },
        },
      };
    } else {
      suiteConfig = {
        ...suiteConfig,
        global: { ...suiteConfig.global, alwaysOnTop: nextPin },
      };
    }
  }

  function handleSurfaceMouseDown(e: MouseEvent) {
    if (e.button !== 0 || showSettings || clock.lockPosition || clock.clickThrough) return;
    const target = e.target as HTMLElement | null;
    if (
      target?.closest(
        'button, input, select, textarea, label, .top-action-pill, .bottom-mode-dock, .panel-scroll, .ringing-overlay',
      )
    ) {
      return;
    }
    void startWindowDrag();
  }

  function handleDoubleClick(e: MouseEvent) {
    if (showSettings || activeMode !== 'clock') return;
    const target = e.target as HTMLElement | null;
    if (
      target?.closest(
        'button, input, select, textarea, label, .top-action-pill, .bottom-mode-dock, .ringing-overlay',
      )
    ) {
      return;
    }
    showControls = !showControls;
  }

  function handleContextMenu(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest('input, textarea, select')) return;
    e.preventDefault();
    if (showSettings) closeSettings();
    else openSettings();
  }

  function openSettings() {
    showSettings = true;
    showControls = false;
    syncWindowSize();
  }

  function closeSettings() {
    showSettings = false;
    syncWindowSize();
  }

  async function handleSetWidgetVisible(widgetId: string, visible: boolean) {
    visibleWidgets = await setWidgetVisible(widgetId, visible);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (activeRinging) dismissRinging();
      else if (showSettings) closeSettings();
      else if (showControls) showControls = false;
    }
  }

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let rafId: number | undefined;
    let intervalId: ReturnType<typeof setInterval> | undefined;
    let lastScheduleCheckMs = 0;

    hoverReporter = createHoverZoneReporter(
      () => rootEl,
      () => hoverFadePaused,
    );

    const needsHighFreq = () => {
      const analogSweep =
        activeMode === 'clock' &&
        (suiteConfig.clock.style === 'analog-realistic' ||
          suiteConfig.clock.style === 'analog-glass') &&
        suiteConfig.clock.showSeconds &&
        suiteConfig.clock.smoothSweep;
      const swRunning =
        activeMode === 'stopwatch' &&
        Object.values(stopwatchRuntimes).some((r) => r.running);
      return analogSweep || swRunning;
    };

    const tickSchedulesThrottled = (d: Date, ms: number) => {
      if (ms - lastScheduleCheckMs >= 250) {
        lastScheduleCheckMs = ms;
        evaluateSchedules(d, ms);
      }
    };

    const startTicker = () => {
      if (rafId !== undefined) cancelAnimationFrame(rafId);
      if (intervalId !== undefined) clearInterval(intervalId);

      const loop = () => {
        const d = new Date();
        const ms = d.getTime();
        now = d;
        nowMs = ms;
        tickSchedulesThrottled(d, ms);
        if (needsHighFreq()) {
          rafId = requestAnimationFrame(loop);
        } else {
          rafId = undefined;
        }
      };

      intervalId = setInterval(() => {
        if (rafId === undefined) {
          const d = new Date();
          const ms = d.getTime();
          now = d;
          nowMs = ms;
          tickSchedulesThrottled(d, ms);
          if (needsHighFreq()) {
            rafId = requestAnimationFrame(loop);
          }
        }
      }, 250);

      loop();
    };

    startTicker();
    void loadCalendarForYear(new Date().getFullYear());

    (async () => {
      suiteConfig = await getSuiteConfig();
      visibleWidgets = await getVisibleWidgets();
      const initCircular =
        (suiteConfig.clock.style === 'analog-realistic' ||
          suiteConfig.clock.style === 'analog-glass') &&
        (suiteConfig.clock.hideAnalogFrame ?? true);
      lastSyncedCircular = initCircular;
      effectState = await applyWindowAppearance('clock', initCircular);
      syncWindowSize();
      hoverReporter?.sync(hoverFadePaused);

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevApp = appearance;
          const prevStyle = suiteConfig.clock.style;
          const prevCircular = lastSyncedCircular;
          if (clockSaver.isBusy()) {
            suiteConfig = { ...updated, clock: suiteConfig.clock };
            return;
          }
          suiteConfig = updated;
          const nextCircular =
            (updated.clock.style === 'analog-realistic' ||
              updated.clock.style === 'analog-glass') &&
            (updated.clock.hideAnalogFrame ?? true) &&
            activeMode === 'clock' &&
            !showSettings &&
            activeRinging === null;
          lastSyncedCircular = nextCircular;
          const nextApp = resolveAppearance(updated.global, updated.clock.overrides);
          if (
            nextApp.theme !== prevApp.theme ||
            nextApp.backdropMode !== prevApp.backdropMode ||
            nextApp.cornerStyle !== prevApp.cornerStyle ||
            nextCircular !== prevCircular
          ) {
            void applyWindowAppearance('clock', nextCircular).then((st) => {
              effectState = st;
            });
          }
          if (
            Math.abs(nextApp.widgetScale - prevApp.widgetScale) > 0.001 ||
            updated.clock.style !== prevStyle
          ) {
            syncWindowSize();
          }
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
        onHoverFadeChanged: ({ faded, direct }) => {
          hoverFaded = faded;
          hoverFadeDirect = direct;
        },
        onAlertAction: (ev) => {
          if (ev.sourceWidget !== 'clock') return;
          if (ev.action === 'snooze') snoozeRinging(true);
          else if (ev.action === 'restart') restartRingingTimer(true);
          else dismissRinging(true);
        },
      });
    })();

    return () => {
      clockSaver.cancel();
      stopRepeatingChime();
      hoverReporter?.destroy();
      hoverReporter = null;
      cleanupEvents?.();
      if (rafId !== undefined) cancelAnimationFrame(rafId);
      if (intervalId !== undefined) clearInterval(intervalId);
    };
  });

  const controlsVisible = $derived(
    !showSettings && (showControls || isHovering || hoverFadeDirect || activeMode !== 'clock'),
  );
</script>

<svelte:window onkeydown={handleKeydown} />

<main
  bind:this={rootEl}
  class="widget-root theme-{appearance.theme}"
  class:backdrop-transparent-glow={isTransparentGlow}
  class:browser-stage={inBrowserPreview}
  style={rootAppearanceStyle}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="widget-shell clock-shell"
    class:locked={clock.lockPosition}
    class:analog-frame={isAnalog && activeMode === 'clock'}
    class:circular-frameless={isCircularFrameless}
    class:controls-visible={controlsVisible}
    class:hover-faded={isHoverFadedActive}
    class:hover-faded-peer={isHoverFadedPeer}
    style="{shellCustomBgStyle()} {inBrowserPreview ? `width: ${computeRecommendedSize().w}px; height: ${computeRecommendedSize().h}px;` : ''}"
    onmousedown={handleSurfaceMouseDown}
    ondblclick={handleDoubleClick}
    oncontextmenu={handleContextMenu}
    onmouseenter={() => (isHovering = true)}
    onmouseleave={() => (isHovering = false)}
  >
    {#if (!clock.useCustomBgColor || activeMode !== 'clock') && !isCircularFrameless}
      <div class="sheen-layer" aria-hidden="true"></div>
    {/if}

    <!-- Zone 1: Top Compact Action Pill (unified hover-reveal; centered inside circular dial) -->
    {#if !showSettings}
      <div class="top-action-pill hover-reveal-controls" role="toolbar" aria-label="桌面時鐘視窗控制">
        {#if appearance.hoverFadeEnabled}
          <HoverDragButton compact={true} disabled={clock.lockPosition} />
        {/if}

        {#if activeMode === 'clock'}
          <button
            type="button"
            class="tb-style-cycle"
            data-hover-keep="true"
            onclick={cycleClockStyle}
            title="切換時鐘樣式（寫實 / 玻璃 / 電子 / 數字）"
          >
            <span>{currentStyleLabel}</span>
            <span class="cycle-ico" aria-hidden="true">↻</span>
          </button>
        {/if}

        <button
          type="button"
          class="tb-icon"
          class:active={clock.lockPosition}
          data-hover-keep="true"
          onclick={() => void updateClockConfig({ lockPosition: !clock.lockPosition })}
          title={clock.lockPosition ? '已鎖定位置（點擊解除禁止拖曳）' : '禁止拖曳（鎖定位置）'}
          aria-label="切換鎖定位置"
        >
          <svg viewBox="0 0 16 16" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
            {#if clock.lockPosition}
              <rect x="3.5" y="7" width="9" height="6.5" rx="1.5" />
              <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
            {:else}
              <rect x="3.5" y="7" width="9" height="6.5" rx="1.5" />
              <path d="M5.5 7V5a2.5 2.5 0 0 1 4.8-1" />
            {/if}
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon"
          class:active={clock.clickThrough}
          data-hover-keep="true"
          onclick={() => void updateClockConfig({ clickThrough: true })}
          title="啟用滑鼠穿透（看得到點不到；可從系統匣解除）"
          aria-label="啟用滑鼠穿透"
        >
          <svg viewBox="0 0 16 16" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
            <circle cx="8" cy="8" r="5" stroke-dasharray="2.5 2" />
            <path d="M5 11L11 5" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon"
          class:active={appearance.alwaysOnTop}
          data-hover-keep="true"
          onclick={() => void handleTogglePin()}
          title={appearance.alwaysOnTop ? '取消置頂' : '視窗置頂'}
          aria-label="切換視窗置頂"
        >
          <svg viewBox="0 0 18 18" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={appearance.alwaysOnTop ? 'currentColor' : 'none'} />
            <line x1="9" y1="11.2" x2="9" y2="15.2" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon"
          data-hover-keep="true"
          onclick={openSettings}
          title="時鐘詳細設定（右鍵亦可開啟）"
          aria-label="時鐘設定"
        >
          <svg viewBox="0 0 18 18" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="9" cy="9" r="2.4" />
            <path d="M9 2.6v1.6M9 13.8v1.6M2.6 9h1.6M13.8 9h1.6M4.5 4.5l1.1 1.1M12.4 12.4l1.1 1.1M13.5 4.5l-1.1 1.1M5.6 12.4l-1.1 1.1" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon close"
          data-hover-keep="true"
          onclick={() => void hideToTray()}
          title="隱藏至系統匣"
          aria-label="隱藏至系統匣"
        >
          <svg viewBox="0 0 18 18" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
            <line x1="5" y1="5" x2="13" y2="13" />
            <line x1="13" y1="5" x2="5" y2="13" />
          </svg>
        </button>
      </div>
    {/if}

    <!-- Main Body: Clock Face (hover-fade-layer) OR Functional Panel -->
    {#if activeMode === 'clock'}
      <div class="clock-body hover-fade-layer">
        {#if clock.style === 'analog-realistic' || clock.style === 'analog-glass'}
          <AnalogClockFace
            mode={clock.style}
            {now}
            showSeconds={clock.showSeconds}
            showDate={clock.showDate}
            showSolarTerm={shouldShowSolarTerm}
            solarTerm={todaySolarTerm}
            showAmPm={clock.showAmPm}
            amPmStyle={clock.amPmStyle}
            smoothSweep={clock.smoothSweep}
            numerals={clock.dialNumerals}
            theme={appearance.theme}
            backdropMode={appearance.backdropMode}
            accentPrimary={appearance.accentPrimary}
            glowColor={appearance.glowColor}
            glowStrength={appearance.glowStrength}
            customTextColor={clock.useCustomTextColor ? hexToRgba(clock.textColor, clock.textOpacity) : null}
            framelessGlass={isCircularFrameless && !isTransparentGlow}
          />
        {:else if clock.style === 'digital-electronic'}
          <SevenSegmentClock
            {now}
            showSeconds={clock.showSeconds}
            showDate={clock.showDate}
            showSolarTerm={shouldShowSolarTerm}
            solarTerm={todaySolarTerm}
            dateFormat={clock.dateFormat}
            ledColor={effectiveLedColor}
            glowStrength={appearance.glowStrength}
            use24Hour={clock.use24Hour}
            showAmPm={clock.showAmPm}
            amPmStyle={clock.amPmStyle}
          />
        {:else}
          <div class="minimal-stage">
            <div class="minimal-time-row">
              {#if showMinimalStandaloneAmPm}
                <span class="minimal-ampm" style={minimalAmPmStyle()}>
                  {minimalAmPmLabel}
                </span>
              {/if}
              <span class="minimal-time t-num" style={minimalTextStyle()}>
                {formattedTime}
              </span>
            </div>
            {#if formattedDate || shouldShowSolarTerm}
              <div class="minimal-date-row">
                {#if formattedDate}
                  <span class="minimal-date t-num" style={minimalDateStyle()}>
                    {formattedDate}
                  </span>
                {/if}
                {#if shouldShowSolarTerm}
                  <span
                    class="minimal-solar-pill"
                    class:exact={todaySolarTerm.isExactDay}
                    title={todaySolarTerm.tooltip}
                  >
                    {todaySolarTerm.name}
                  </span>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {:else}
      <div class="panel-stage">
        {#if activeMode === 'alarm'}
          <AlarmPanel
            alarms={clock.alarms ?? []}
            use24Hour={clock.use24Hour}
            amPmStyle={clock.amPmStyle}
            {calendarMap}
            {now}
            onChangeAlarms={handleChangeAlarms}
          />
        {:else if activeMode === 'stopwatch'}
          <StopwatchPanel
            stopwatches={clock.stopwatches ?? []}
            runtimes={stopwatchRuntimes}
            {nowMs}
            onAdd={handleAddStopwatch}
            onRename={handleRenameStopwatch}
            onToggle={handleToggleStopwatch}
            onLap={handleLapStopwatch}
            onReset={handleResetStopwatch}
            onDelete={handleDeleteStopwatch}
          />
        {:else}
          <TimerPanel
            timers={clock.timers ?? []}
            runtimes={timerRuntimes}
            {nowMs}
            onAdd={handleAddTimer}
            onUpdate={handleUpdateTimer}
            onToggle={handleToggleTimer}
            onAddMinute={handleAddMinuteTimer}
            onReset={handleResetTimer}
            onDelete={handleDeleteTimer}
          />
        {/if}
      </div>
    {/if}

    <!-- Zone 2: Bottom Compact Mode & Style Dock (unified hover-reveal; single-row on short windows) -->
    {#if !showSettings}
      <div
        class="bottom-mode-dock hover-reveal-controls"
        class:panel-dock={activeMode !== 'clock'}
        role="navigation"
        aria-label="時鐘模式與樣式切換"
      >
        {#if activeMode === 'clock'}
          <div class="style-chip-row">
            <button
              type="button"
              class="dock-chip"
              class:active={clock.style === 'analog-realistic'}
              data-hover-keep="true"
              onclick={() => switchStyle('analog-realistic')}
              title="寫實實體鐘"
            >
              寫實
            </button>
            <button
              type="button"
              class="dock-chip"
              class:active={clock.style === 'analog-glass'}
              data-hover-keep="true"
              onclick={() => switchStyle('analog-glass')}
              title="實體鐘 + 玻璃特效"
            >
              玻璃
            </button>
            <button
              type="button"
              class="dock-chip"
              class:active={clock.style === 'digital-electronic'}
              data-hover-keep="true"
              onclick={() => switchStyle('digital-electronic')}
              title="電子鐘"
            >
              電子
            </button>
            <button
              type="button"
              class="dock-chip"
              class:active={clock.style === 'digital-minimal'}
              data-hover-keep="true"
              onclick={() => switchStyle('digital-minimal')}
              title="純數字鐘"
            >
              數字
            </button>
          </div>
        {/if}

        <div class="mode-tab-row">
          <button
            type="button"
            class="mode-tab"
            class:active={activeMode === 'clock'}
            data-hover-keep="true"
            onclick={() => switchMode('clock')}
          >
            時鐘
          </button>
          <button
            type="button"
            class="mode-tab"
            class:active={activeMode === 'alarm'}
            data-hover-keep="true"
            onclick={() => switchMode('alarm')}
          >
            <span>鬧鐘</span>
            {#if enabledAlarmCount > 0}
              <span class="tab-badge t-num">{enabledAlarmCount}</span>
            {/if}
          </button>
          <button
            type="button"
            class="mode-tab"
            class:active={activeMode === 'stopwatch'}
            data-hover-keep="true"
            onclick={() => switchMode('stopwatch')}
          >
            <span>碼表</span>
            {#if runningStopwatchCount > 0}
              <span class="tab-badge live t-num">{runningStopwatchCount}</span>
            {/if}
          </button>
          <button
            type="button"
            class="mode-tab"
            class:active={activeMode === 'timer'}
            data-hover-keep="true"
            onclick={() => switchMode('timer')}
          >
            <span>倒數</span>
            {#if runningTimerCount > 0}
              <span class="tab-badge live t-num">{runningTimerCount}</span>
            {/if}
          </button>
        </div>
      </div>
    {/if}

    <!-- Inline Ringing Overlay (browser preview or fallback only; Tauri uses unclipped floating alert window) -->
    {#if activeRinging && !usingExternalAlertWindow}
      <div class="ringing-overlay" role="alertdialog" aria-modal="true" aria-label={activeRinging.title}>
        <div class="ringing-card">
          <div class="ring-icon" aria-hidden="true">
            {#if activeRinging.kind === 'alarm'}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
                <path d="M13.73 21a2 2 0 0 1-3.46 0" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="12" cy="13" r="8" />
                <path d="M12 9v4l2.5 1.5" />
                <path d="M9 2h6" />
              </svg>
            {/if}
          </div>
          <div class="ring-title">{activeRinging.title}</div>
          <div class="ring-sub t-num">{activeRinging.subtitle}</div>
          <div class="ring-actions">
            {#if activeRinging.kind === 'alarm'}
              <button
                type="button"
                class="ring-btn secondary"
                data-hover-keep="true"
                onclick={() => snoozeRinging()}
              >
                貪睡 {activeRinging.snoozeMinutes ?? 5} 分鐘
              </button>
            {:else}
              <button
                type="button"
                class="ring-btn secondary"
                data-hover-keep="true"
                onclick={() => restartRingingTimer()}
              >
                再計一次
              </button>
            {/if}
            <button
              type="button"
              class="ring-btn stop"
              data-hover-keep="true"
              onclick={() => dismissRinging()}
            >
              停止響鈴
            </button>
          </div>
        </div>
      </div>
    {/if}

    {#if showSettings}
      <ClockSettingsSheet
        globalSettings={suiteConfig.global}
        clockConfig={suiteConfig.clock}
        {visibleWidgets}
        onUpdateClock={(patch) => void updateClockConfig(patch)}
        onOpenGlobalCenter={() => void openSettingsCenter()}
        onSetWidgetVisible={(id, visible) => void handleSetWidgetVisible(id, visible)}
        onClose={closeSettings}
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
    cursor: grab;
    container-type: size;
  }

  .widget-shell.circular-frameless {
    background: transparent;
    border-color: transparent;
    box-shadow: none;
    overflow: visible;
  }

  .widget-shell:active {
    cursor: grabbing;
  }

  .widget-shell.locked {
    cursor: default;
  }

  .sheen-layer {
    position: absolute;
    inset: 0;
    background: var(--shell-sheen);
    pointer-events: none;
    z-index: 1;
  }

  /* ── Zone 1: Top Compact Action Pill (zero vertical overlap & zero clipping) ── */
  .top-action-pill {
    position: absolute;
    top: 6px;
    right: 6px;
    z-index: 32;
    display: inline-flex;
    flex-wrap: nowrap;
    align-items: center;
    justify-content: center;
    gap: 2px;
    padding: 2px 4px;
    border-radius: 999px;
    background: rgba(16, 22, 32, 0.86);
    border: 1px solid rgba(255, 255, 255, 0.18);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.42);
    backdrop-filter: blur(12px);
    max-width: calc(100% - 12px);
  }

  .circular-frameless .top-action-pill {
    top: 22px;
    left: 50%;
    right: auto;
    transform: translateX(-50%);
    max-width: 72%;
  }

  .tb-style-cycle {
    display: none;
    align-items: center;
    gap: 3px;
    border: none;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: 10px;
    font-weight: 700;
    padding: 2px 7px;
    cursor: pointer;
    white-space: nowrap;
    margin-right: 2px;
    transition: background 120ms ease, color 120ms ease;
  }

  .tb-style-cycle:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .cycle-ico {
    font-size: 10px;
    line-height: 1;
  }

  .tb-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 21px;
    height: 21px;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: rgba(235, 242, 252, 0.84);
    cursor: pointer;
    flex-shrink: 0;
    padding: 0;
    transition: background 120ms ease, color 120ms ease;
  }

  .tb-icon:hover {
    background: rgba(255, 255, 255, 0.16);
    color: #ffffff;
  }

  .tb-icon.active {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .tb-icon.close:hover {
    background: rgba(239, 68, 68, 0.36);
    color: #fecaca;
  }

  /* ── Zone 2: Bottom Compact Mode & Style Dock ── */
  .bottom-mode-dock {
    position: absolute;
    bottom: 6px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 30;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    max-width: calc(100% - 12px);
  }

  .circular-frameless .bottom-mode-dock {
    bottom: 20px;
    max-width: 78%;
  }

  .bottom-mode-dock.panel-dock {
    width: calc(100% - 16px);
  }

  .style-chip-row,
  .mode-tab-row {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    justify-content: center;
    gap: 2px;
    padding: 2px 4px;
    border-radius: 999px;
    background: rgba(16, 22, 32, 0.86);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow: 0 5px 18px rgba(0, 0, 0, 0.42);
    backdrop-filter: blur(12px);
    max-width: 100%;
  }

  /* Short digital clocks: hide stacked style row & show inline style-cycle button in top bar */
  @container (max-height: 164px) {
    .top-action-pill {
      top: 4px;
      right: 6px;
    }

    .bottom-mode-dock {
      bottom: 4px;
      gap: 0;
    }

    .style-chip-row {
      display: none;
    }

    .tb-style-cycle {
      display: inline-flex;
    }
  }

  /* Compact scaled circular dials (e.g. 75% scale): keep pills comfortably inside the arc */
  @container (max-width: 235px) {
    .circular-frameless .top-action-pill {
      top: 18px;
      padding: 1.5px 3px;
      gap: 1px;
    }

    .circular-frameless .bottom-mode-dock {
      bottom: 16px;
      gap: 3px;
    }

    .tb-icon {
      width: 19px;
      height: 19px;
    }

    .dock-chip,
    .mode-tab {
      font-size: 9.5px;
      padding: 2.5px 5.5px;
    }
  }

  .panel-dock .mode-tab-row {
    width: 100%;
    justify-content: space-between;
    padding: 3px 4px;
  }

  .dock-chip,
  .mode-tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    border: none;
    background: transparent;
    color: rgba(235, 242, 252, 0.78);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    padding: 3px 7px;
    border-radius: 999px;
    cursor: pointer;
    white-space: nowrap;
    transition: background 120ms ease, color 120ms ease;
  }

  .panel-dock .mode-tab {
    flex: 1;
    font-size: 11px;
    padding: 4px 6px;
  }

  .dock-chip:hover,
  .mode-tab:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #ffffff;
  }

  .dock-chip.active,
  .mode-tab.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .tab-badge {
    font-size: 9px;
    font-weight: 700;
    line-height: 1;
    padding: 1.5px 4px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.18);
    color: #ffffff;
  }

  .mode-tab.active .tab-badge {
    background: rgba(0, 0, 0, 0.24);
    color: var(--accent-contrast);
  }

  .tab-badge.live {
    background: var(--status-good);
    color: #062116;
  }

  /* ── Clock Face Body & Panels ── */
  .clock-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .panel-stage {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 34px 12px 46px;
    cursor: default;
  }

  .minimal-stage {
    width: 100%;
    height: 100%;
    padding: 10px 14px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    text-align: center;
  }

  .minimal-time-row {
    display: inline-flex;
    align-items: baseline;
    justify-content: center;
    gap: 4px;
  }

  .minimal-time {
    line-height: 1.05;
    letter-spacing: -0.02em;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .minimal-ampm {
    line-height: 1;
    letter-spacing: 0.03em;
    color: var(--accent-primary);
    white-space: nowrap;
    opacity: 0.88;
  }

  .minimal-date-row {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    flex-wrap: nowrap;
  }

  .minimal-date {
    line-height: 1.25;
    letter-spacing: 0.04em;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .minimal-solar-pill {
    font-size: calc(0.72rem * var(--font-scale));
    font-weight: 650;
    letter-spacing: 0.06em;
    line-height: 1.15;
    padding: 1.5px 7px;
    border-radius: 999px;
    color: var(--accent-primary);
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent-primary) 34%, transparent);
    white-space: nowrap;
  }

  .minimal-solar-pill.exact {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  /* ── Ringing Alert Overlay ── */
  .ringing-overlay {
    position: absolute;
    inset: 0;
    z-index: 80;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 12px;
    background: rgba(8, 12, 20, 0.82);
    backdrop-filter: blur(14px);
    animation: ring-fade 180ms ease;
  }

  @keyframes ring-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  .ringing-card {
    width: 100%;
    max-width: 268px;
    padding: 14px 14px 12px;
    border-radius: var(--radius-card);
    background: var(--surface-elevated);
    border: 1.5px solid var(--accent-primary);
    box-shadow:
      0 10px 30px rgba(0, 0, 0, 0.55),
      0 0 22px color-mix(in srgb, var(--accent-primary) 35%, transparent);
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
  }

  .ring-icon {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-soft);
    color: var(--accent-primary);
    animation: bell-pulse 900ms ease-in-out infinite;
  }

  @keyframes bell-pulse {
    0%,
    100% {
      transform: scale(1) rotate(0deg);
    }
    25% {
      transform: scale(1.08) rotate(-10deg);
    }
    75% {
      transform: scale(1.08) rotate(10deg);
    }
  }

  .ring-title {
    font-size: var(--fs-title);
    font-weight: 700;
    color: var(--text-primary);
  }

  .ring-sub {
    font-size: var(--fs-caption);
    color: var(--text-secondary);
    margin-bottom: 4px;
  }

  .ring-actions {
    width: 100%;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
  }

  .ring-btn {
    flex: 1;
    min-width: 88px;
    border: 1px solid transparent;
    border-radius: 999px;
    padding: 7px 10px;
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 700;
    cursor: pointer;
    transition: transform 100ms ease, filter 120ms ease;
  }

  .ring-btn:active {
    transform: scale(0.95);
  }

  .ring-btn.secondary {
    background: var(--surface-pill);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .ring-btn.stop {
    background: #ef4444;
    color: #ffffff;
  }

  .ring-btn.stop:hover {
    filter: brightness(1.08);
  }
</style>
