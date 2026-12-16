<script lang="ts">
  import type { CalendarDayInfo } from '../../models/calendar';
  import { formatIsoDate } from '../../models/calendar';
  import {
    describeAlarmSchedule,
    formatAlarmTime,
    WEEKDAY_PILLS,
  } from '../../models/clock';
  import type { AlarmItem, AlarmRepeatMode, AmPmStyle } from '../../models/settings';

  interface Props {
    alarms: AlarmItem[];
    use24Hour: boolean;
    amPmStyle: AmPmStyle;
    calendarMap: Map<string, CalendarDayInfo>;
    now: Date;
    onChangeAlarms: (alarms: AlarmItem[]) => void;
  }

  let { alarms, use24Hour, amPmStyle, calendarMap, now, onChangeAlarms }: Props = $props();

  const REPEAT_PRESETS: Array<{ id: AlarmRepeatMode; label: string }> = [
    { id: 'once', label: '單次' },
    { id: 'daily', label: '每天' },
    { id: 'weekdays', label: '平日' },
    { id: 'weekends', label: '假日' },
    { id: 'custom', label: '自訂' },
  ];

  const SNOOZE_OPTIONS = [5, 10, 15] as const;

  let formOpen = $state(false);
  let editingId = $state<string | null>(null);
  let draftTime = $state('07:30');
  let draftLabel = $state('');
  let draftRepeat = $state<AlarmRepeatMode>('weekdays');
  let draftCustomDays = $state<number[]>([1, 2, 3, 4, 5]);
  let draftSkipHolidays = $state(true);
  let draftIncludeMakeup = $state(true);
  let draftSnooze = $state(5);
  let draftSound = $state(true);

  const enabledCount = $derived(alarms.filter((a) => a.enabled).length);

  const todayInfo = $derived(() => {
    const iso = formatIsoDate(now.getFullYear(), now.getMonth(), now.getDate());
    const calDay = calendarMap.get(iso);
    const dow = now.getDay();
    const isNationalHoliday = Boolean(
      calDay &&
        calDay.isHoliday &&
        !calDay.isMakeupWorkday &&
        (calDay.description.trim().length > 0 || (dow >= 1 && dow <= 5)),
    );
    return {
      isNationalHoliday,
      isMakeupWorkday: Boolean(calDay?.isMakeupWorkday),
      desc: calDay?.description?.trim() || '國定假日',
    };
  });

  function effectiveSelectedDays(mode: AlarmRepeatMode, custom: number[]): number[] {
    switch (mode) {
      case 'daily':
        return [0, 1, 2, 3, 4, 5, 6];
      case 'weekdays':
        return [1, 2, 3, 4, 5];
      case 'weekends':
        return [0, 6];
      case 'custom':
        return custom;
      default:
        return [];
    }
  }

  function openAddForm(preset?: { time?: string; label?: string; repeat?: AlarmRepeatMode }) {
    editingId = null;
    draftTime = preset?.time ?? '07:30';
    draftLabel = preset?.label ?? '';
    draftRepeat = preset?.repeat ?? 'weekdays';
    draftCustomDays = [1, 2, 3, 4, 5];
    draftSkipHolidays = true;
    draftIncludeMakeup = true;
    draftSnooze = 5;
    draftSound = true;
    formOpen = true;
  }

  function openEditForm(alarm: AlarmItem) {
    editingId = alarm.id;
    draftTime = `${String(alarm.hour).padStart(2, '0')}:${String(alarm.minute).padStart(2, '0')}`;
    draftLabel = alarm.label;
    draftRepeat = alarm.repeatMode;
    draftCustomDays =
      alarm.repeatMode === 'custom'
        ? [...alarm.customDays]
        : effectiveSelectedDays(alarm.repeatMode, alarm.customDays);
    draftSkipHolidays = alarm.skipTaiwanHolidays;
    draftIncludeMakeup = alarm.includeMakeupWorkdays;
    draftSnooze = alarm.snoozeMinutes || 5;
    draftSound = alarm.soundEnabled;
    formOpen = true;
  }

  function cancelForm() {
    formOpen = false;
    editingId = null;
  }

  function selectRepeatPreset(mode: AlarmRepeatMode) {
    draftRepeat = mode;
    if (mode === 'daily') draftCustomDays = [0, 1, 2, 3, 4, 5, 6];
    else if (mode === 'weekdays') draftCustomDays = [1, 2, 3, 4, 5];
    else if (mode === 'weekends') draftCustomDays = [0, 6];
  }

  function toggleWeekday(dow: number) {
    const base =
      draftRepeat === 'custom'
        ? [...draftCustomDays]
        : effectiveSelectedDays(draftRepeat, draftCustomDays);
    const next = base.includes(dow) ? base.filter((d) => d !== dow) : [...base, dow];
    draftRepeat = 'custom';
    draftCustomDays = next;
  }

  function saveForm() {
    const [hStr, mStr] = draftTime.split(':');
    const hour = Math.max(0, Math.min(23, Number.parseInt(hStr ?? '7', 10) || 0));
    const minute = Math.max(0, Math.min(59, Number.parseInt(mStr ?? '30', 10) || 0));
    const item: AlarmItem = {
      id: editingId ?? `alarm-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      label: draftLabel.trim(),
      hour,
      minute,
      enabled: true,
      repeatMode: draftRepeat,
      customDays: [...draftCustomDays].sort((a, b) => a - b),
      skipTaiwanHolidays: draftSkipHolidays,
      includeMakeupWorkdays: draftSkipHolidays ? draftIncludeMakeup : false,
      snoozeMinutes: draftSnooze,
      soundEnabled: draftSound,
    };

    const next = editingId
      ? alarms.map((a) => (a.id === editingId ? { ...item, enabled: a.enabled } : a))
      : [...alarms, item];

    // Sort by hour, minute for clean chronological readability
    next.sort((a, b) => a.hour * 60 + a.minute - (b.hour * 60 + b.minute));
    onChangeAlarms(next);
    formOpen = false;
    editingId = null;
  }

  function toggleAlarmEnabled(id: string, enabled: boolean) {
    onChangeAlarms(alarms.map((a) => (a.id === id ? { ...a, enabled } : a)));
  }

  function deleteAlarm(id: string) {
    if (editingId === id) cancelForm();
    onChangeAlarms(alarms.filter((a) => a.id !== id));
  }

  const activeDaySet = $derived(new Set(effectiveSelectedDays(draftRepeat, draftCustomDays)));
</script>

<div class="panel-root">
  <div class="panel-header">
    <div class="header-left">
      <span class="panel-title">鬧鐘</span>
      {#if alarms.length > 0}
        <span class="count-pill t-num">{enabledCount}/{alarms.length}</span>
      {/if}
    </div>
    <button
      type="button"
      class="add-btn"
      data-hover-keep="true"
      onclick={() => (formOpen && editingId === null ? cancelForm() : openAddForm())}
    >
      {formOpen && editingId === null ? '收合' : '+ 新增鬧鐘'}
    </button>
  </div>

  {#if todayInfo().isNationalHoliday}
    <div class="holiday-banner" role="status">
      <span class="hb-dot" aria-hidden="true"></span>
      <span>今日為臺灣國定假日（{todayInfo().desc}），已啟用避開假日的鬧鐘將自動略過</span>
    </div>
  {:else if todayInfo().isMakeupWorkday}
    <div class="makeup-banner" role="status">
      <span class="mb-dot" aria-hidden="true"></span>
      <span>今日為補行上班日，已開啟補班照響的平日鬧鐘將正常響鈴</span>
    </div>
  {/if}

  <div class="panel-scroll thin-scroll">
    {#if formOpen}
      <div class="alarm-form card-surface">
        <div class="form-row-top">
          <input
            type="time"
            class="time-input t-num"
            bind:value={draftTime}
            aria-label="鬧鐘時間"
          />
          <input
            type="text"
            class="label-input"
            bind:value={draftLabel}
            maxlength="28"
            placeholder="標籤（例：起床、會議）"
            aria-label="鬧鐘標籤"
          />
        </div>

        <div class="preset-row">
          {#each REPEAT_PRESETS as p (p.id)}
            <button
              type="button"
              class="preset-pill"
              class:active={draftRepeat === p.id}
              onclick={() => selectRepeatPreset(p.id)}
            >
              {p.label}
            </button>
          {/each}
        </div>

        <div class="weekday-row" role="group" aria-label="自訂星期">
          {#each WEEKDAY_PILLS as wd (wd.dow)}
            <button
              type="button"
              class="day-circle"
              class:active={activeDaySet.has(wd.dow)}
              aria-pressed={activeDaySet.has(wd.dow)}
              onclick={() => toggleWeekday(wd.dow)}
            >
              {wd.label}
            </button>
          {/each}
        </div>

        <div class="switch-block">
          <label class="mini-switch-row">
            <span class="sw-copy">
              <span class="sw-title">避開臺灣國定假日</span>
              <span class="sw-sub">依政府辦公日曆自動略過放假日</span>
            </span>
            <span class="ios-switch" class:on={draftSkipHolidays}>
              <input type="checkbox" bind:checked={draftSkipHolidays} />
              <span class="thumb"></span>
            </span>
          </label>

          {#if draftSkipHolidays}
            <label class="mini-switch-row sub">
              <span class="sw-copy">
                <span class="sw-title">補行上班日照常響鈴</span>
              </span>
              <span class="ios-switch" class:on={draftIncludeMakeup}>
                <input type="checkbox" bind:checked={draftIncludeMakeup} />
                <span class="thumb"></span>
              </span>
            </label>
          {/if}
        </div>

        <div class="extras-row">
          <div class="snooze-group">
            <span class="extra-label">貪睡</span>
            <div class="seg-mini">
              {#each SNOOZE_OPTIONS as mins (mins)}
                <button
                  type="button"
                  class="seg-mini-btn"
                  class:active={draftSnooze === mins}
                  onclick={() => (draftSnooze = mins)}
                >
                  {mins}分
                </button>
              {/each}
            </div>
          </div>

          <label class="sound-toggle">
            <span class="extra-label">鈴聲</span>
            <span class="ios-switch compact" class:on={draftSound}>
              <input type="checkbox" bind:checked={draftSound} />
              <span class="thumb"></span>
            </span>
          </label>
        </div>

        <div class="form-actions">
          <button type="button" class="btn-ghost" onclick={cancelForm}>取消</button>
          <button type="button" class="btn-primary" onclick={saveForm}>
            {editingId ? '更新鬧鐘' : '儲存鬧鐘'}
          </button>
        </div>
      </div>
    {/if}

    {#if alarms.length === 0 && !formOpen}
      <div class="empty-card card-surface">
        <span class="empty-title">尚未設定任何鬧鐘</span>
        <span class="empty-sub">支援臺灣國定假日自動避開與補班日照常響鈴</span>
        <button
          type="button"
          class="btn-primary"
          onclick={() => openAddForm({ time: '07:30', label: '平日上班', repeat: 'weekdays' })}
        >
          + 建立 07:30 平日鬧鐘
        </button>
      </div>
    {:else}
      <div class="alarm-list">
        {#each alarms as alarm (alarm.id)}
          {@const fmt = formatAlarmTime(alarm.hour, alarm.minute, use24Hour, amPmStyle)}
          <div class="alarm-card card-surface" class:disabled={!alarm.enabled}>
            <div class="alarm-main">
              <div class="alarm-time-row">
                <span class="alarm-time t-num">{fmt.main}</span>
                {#if fmt.tag}
                  <span class="alarm-ampm">{fmt.tag}</span>
                {/if}
                {#if !alarm.soundEnabled}
                  <span class="mute-tag" title="靜音（僅視覺提示）">靜音</span>
                {/if}
              </div>
              <div class="alarm-meta">
                {#if alarm.label}
                  <span class="alarm-label">{alarm.label}</span>
                  <span class="meta-dot">·</span>
                {/if}
                <span class="alarm-sched">{describeAlarmSchedule(alarm)}</span>
              </div>
            </div>

            <div class="alarm-controls">
              <label class="ios-switch compact" class:on={alarm.enabled} title={alarm.enabled ? '停用鬧鐘' : '啟用鬧鐘'}>
                <input
                  type="checkbox"
                  checked={alarm.enabled}
                  onchange={(e) => toggleAlarmEnabled(alarm.id, e.currentTarget.checked)}
                />
                <span class="thumb"></span>
              </label>
              <button
                type="button"
                class="mini-icon-btn"
                onclick={() => openEditForm(alarm)}
                title="編輯鬧鐘"
                aria-label="編輯鬧鐘"
              >
                <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M11.3 2.5a1.5 1.5 0 0 1 2.2 2.2L6.2 12l-3 .8.8-3 7.3-7.3Z" />
                </svg>
              </button>
              <button
                type="button"
                class="mini-icon-btn danger"
                onclick={() => deleteAlarm(alarm.id)}
                title="刪除鬧鐘"
                aria-label="刪除鬧鐘"
              >
                <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                  <path d="M3.5 4.5h9M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M5 4.5l.6 8.2a.8.8 0 0 0 .8.8h3.2a.8.8 0 0 0 .8-.8l.6-8.2" />
                </svg>
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .panel-root {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-height: 0;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-shrink: 0;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .panel-title {
    font-size: var(--fs-title);
    font-weight: 650;
    color: var(--text-primary);
  }

  .count-pill {
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .add-btn {
    border: 1px solid var(--border-outer);
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 4px 9px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, transform 110ms ease;
  }

  .add-btn:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .holiday-banner,
  .makeup-banner {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 8px;
    border-radius: var(--radius-card);
    font-size: var(--fs-micro);
    line-height: 1.35;
    flex-shrink: 0;
  }

  .holiday-banner {
    background: var(--calendar-holiday-soft);
    border: 1px solid var(--calendar-holiday-border);
    color: var(--text-primary);
  }

  .makeup-banner {
    background: var(--calendar-makeup-soft);
    border: 1px solid color-mix(in srgb, var(--calendar-makeup) 42%, transparent);
    color: var(--text-primary);
  }

  .hb-dot,
  .mb-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    margin-top: 4px;
    flex-shrink: 0;
  }

  .hb-dot {
    background: var(--calendar-holiday);
  }

  .mb-dot {
    background: var(--calendar-makeup);
  }

  .panel-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding-right: 2px;
  }

  .alarm-form {
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex-shrink: 0;
  }

  .form-row-top {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time-input {
    width: 106px;
    flex-shrink: 0;
    padding: 5px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-body);
    font-weight: 650;
    outline: none;
  }

  .label-input {
    flex: 1;
    min-width: 0;
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    outline: none;
  }

  .time-input:focus,
  .label-input:focus {
    border-color: var(--accent-primary);
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .preset-pill {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
  }

  .preset-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .weekday-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .day-circle {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 0;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
  }

  .day-circle.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .switch-block {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-top: 2px;
    border-top: 1px solid var(--border-inner);
  }

  .mini-switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    cursor: pointer;
    padding-top: 3px;
  }

  .mini-switch-row.sub {
    padding-left: 8px;
  }

  .sw-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .sw-title {
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--text-primary);
  }

  .sw-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
  }

  .extras-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-top: 4px;
    border-top: 1px solid var(--border-inner);
  }

  .snooze-group,
  .sound-toggle {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .sound-toggle {
    cursor: pointer;
  }

  .extra-label {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    font-weight: 600;
  }

  .seg-mini {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .seg-mini-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 2px 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
  }

  .seg-mini-btn.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    padding-top: 2px;
  }

  .btn-ghost,
  .btn-primary {
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 5px 11px;
    border-radius: 999px;
    cursor: pointer;
    border: 1px solid transparent;
  }

  .btn-ghost {
    background: var(--surface-pill);
    color: var(--text-secondary);
    border-color: var(--border-inner);
  }

  .btn-ghost:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .btn-primary {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .btn-primary:hover {
    filter: brightness(1.06);
  }

  .empty-card {
    padding: 18px 14px;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
  }

  .empty-title {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .empty-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .alarm-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .alarm-card {
    padding: 8px 10px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    transition: opacity 150ms ease, border-color 140ms ease;
  }

  .alarm-card.disabled {
    opacity: 0.56;
  }

  .alarm-main {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .alarm-time-row {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }

  .alarm-time {
    font-family: var(--font-display);
    font-size: calc(1.32rem * var(--font-scale));
    font-weight: 650;
    line-height: 1.1;
    color: var(--text-primary);
  }

  .alarm-ampm {
    font-size: var(--fs-micro);
    font-weight: 700;
    color: var(--accent-primary);
  }

  .mute-tag {
    font-size: 9px;
    font-weight: 650;
    padding: 1px 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    color: var(--text-muted);
  }

  .alarm-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 3px;
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    line-height: 1.25;
  }

  .alarm-label {
    font-weight: 600;
    color: var(--text-primary);
  }

  .meta-dot {
    color: var(--text-muted);
  }

  .alarm-sched {
    color: var(--text-muted);
  }

  .alarm-controls {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .mini-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 0;
    transition: background 120ms ease, color 120ms ease;
  }

  .mini-icon-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .mini-icon-btn.danger:hover {
    background: var(--close-hover-bg);
    color: var(--close-hover-fg);
  }

  .ios-switch {
    position: relative;
    width: 36px;
    height: 20px;
    flex-shrink: 0;
    border-radius: 999px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    transition: background 160ms ease, border-color 160ms ease;
    cursor: pointer;
  }

  .ios-switch.compact {
    width: 32px;
    height: 18px;
  }

  .ios-switch.on {
    background: var(--accent-primary);
    border-color: transparent;
  }

  .ios-switch input {
    position: absolute;
    opacity: 0;
    inset: 0;
    margin: 0;
    cursor: pointer;
  }

  .ios-switch .thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
    transition: transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .ios-switch.compact .thumb {
    width: 12px;
    height: 12px;
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }

  .ios-switch.compact.on .thumb {
    transform: translateX(14px);
  }
</style>
