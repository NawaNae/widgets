<script lang="ts">
  import {
    resolveAppearance,
    type AppearanceOverrides,
    type CalendarWidgetConfig,
    type GlobalSettings,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  interface Props {
    globalSettings: GlobalSettings;
    calendarConfig: CalendarWidgetConfig;
    visibleWidgets: string[];
    onUpdateCalendar: (patch: Partial<CalendarWidgetConfig>) => void;
    onOpenGlobalCenter: () => void;
    onSetWidgetVisible: (widgetId: string, visible: boolean) => void;
    onClose: () => void;
  }

  let {
    globalSettings,
    calendarConfig,
    visibleWidgets,
    onUpdateCalendar,
    onOpenGlobalCenter,
    onSetWidgetVisible,
    onClose,
  }: Props = $props();

  const SUITE_WIDGETS = [
    { id: 'weather', label: '臺灣天氣' },
    { id: 'calendar', label: '臺灣行事曆' },
    { id: 'clock', label: '桌面時鐘' },
  ] as const;

  const effectiveAppearance = $derived(
    resolveAppearance(globalSettings, calendarConfig.overrides),
  );

  function toggleOverrides(enabled: boolean) {
    const nextOverrides: AppearanceOverrides = enabled
      ? {
          enabled: true,
          theme: calendarConfig.overrides.theme ?? globalSettings.theme,
          backdropMode: calendarConfig.overrides.backdropMode ?? globalSettings.backdropMode,
          cornerStyle: calendarConfig.overrides.cornerStyle ?? globalSettings.cornerStyle,
          glassOpacity: calendarConfig.overrides.glassOpacity ?? globalSettings.glassOpacity,
          glassBgColor: calendarConfig.overrides.glassBgColor ?? globalSettings.glassBgColor ?? null,
          accentPrimary: calendarConfig.overrides.accentPrimary ?? globalSettings.accentPrimary ?? null,
          accentSecondary: calendarConfig.overrides.accentSecondary ?? globalSettings.accentSecondary ?? null,
          glowColor: calendarConfig.overrides.glowColor ?? globalSettings.glowColor,
          glowStrength: calendarConfig.overrides.glowStrength ?? globalSettings.glowStrength,
          widgetScale: calendarConfig.overrides.widgetScale ?? globalSettings.widgetScale,
          fontScale: calendarConfig.overrides.fontScale ?? globalSettings.fontScale,
          hoverFadeEnabled: calendarConfig.overrides.hoverFadeEnabled ?? globalSettings.hoverFadeEnabled,
          hoverFadeOpacity: calendarConfig.overrides.hoverFadeOpacity ?? globalSettings.hoverFadeOpacity,
          alwaysOnTop: calendarConfig.overrides.alwaysOnTop ?? globalSettings.alwaysOnTop,
        }
      : { ...calendarConfig.overrides, enabled: false };

    onUpdateCalendar({ overrides: nextOverrides });
  }

  function updateOverrideFields(patch: Partial<AppearanceOverrides>) {
    onUpdateCalendar({
      overrides: {
        ...calendarConfig.overrides,
        enabled: true,
        ...patch,
      },
    });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="臺灣行事曆設定">
  <div class="sheet-card">
    <div class="sheet-header" data-tauri-drag-region="deep">
      <span class="t-title">臺灣行事曆設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <button type="button" class="global-banner card-surface" onclick={onOpenGlobalCenter}>
        <div class="row-copy">
          <span class="row-title">開啟共用外觀與系統總設定</span>
          <span class="row-sub">統一調整三款小工具的主題、全透明光暈與系統行為</span>
        </div>
        <span class="banner-arrow">↗</span>
      </button>

      <div class="group-label">快速開關桌面小工具</div>
      <div class="quick-launch-row">
        {#each SUITE_WIDGETS as sw (sw.id)}
          {@const on = visibleWidgets.includes(sw.id)}
          <button
            type="button"
            class="quick-launch-btn card-surface"
            class:on
            aria-pressed={on}
            onclick={() => onSetWidgetVisible(sw.id, !on)}
          >
            <span class="q-dot" aria-hidden="true"></span>
            <span>{sw.label}</span>
          </button>
        {/each}
      </div>

      <div class="group-label">此小工具外觀（可獨立覆寫）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">覆寫共用外觀設定</span>
            <span class="row-sub">
              {calendarConfig.overrides.enabled
                ? '目前使用行事曆獨立主題與透明光暈設定'
                : '關閉時自動跟隨「共用總設定」'}
            </span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.overrides.enabled}>
            <input
              type="checkbox"
              checked={calendarConfig.overrides.enabled}
              onchange={(e) => toggleOverrides(e.currentTarget.checked)}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if calendarConfig.overrides.enabled}
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">此視窗獨立置頂</span>
              <span class="row-sub">僅覆寫臺灣行事曆的置頂狀態</span>
            </div>
            <span class="ios-switch" class:on={effectiveAppearance.alwaysOnTop}>
              <input
                type="checkbox"
                checked={effectiveAppearance.alwaysOnTop}
                onchange={(e) => updateOverrideFields({ alwaysOnTop: e.currentTarget.checked })}
              />
              <span class="thumb"></span>
            </span>
          </label>
        {/if}
      </div>

      {#if calendarConfig.overrides.enabled}
        <AppearanceControls
          values={effectiveAppearance}
          compact={true}
          onChange={(patch) => updateOverrideFields(patch)}
        />
      {/if}

      <div class="group-label">行事曆顯示偏好</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">週日為每週第一天</span>
            <span class="row-sub">開啟為「日～六」（臺灣傳統月曆），關閉為「一～日」</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.weekStartSunday}>
            <input
              type="checkbox"
              checked={calendarConfig.weekStartSunday}
              onchange={(e) => onUpdateCalendar({ weekStartSunday: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示民國年份</span>
            <span class="row-sub">標題同步顯示民國紀年（例：民國 115 年）</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.showRocYear}>
            <input
              type="checkbox"
              checked={calendarConfig.showRocYear}
              onchange={(e) => onUpdateCalendar({ showRocYear: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示節日詳情與倒數列</span>
            <span class="row-sub">顯示所選日期說明與下一個國定假日倒數天數</span>
          </div>
          <span class="ios-switch" class:on={calendarConfig.showHolidayPanel}>
            <input
              type="checkbox"
              checked={calendarConfig.showHolidayPanel}
              onchange={(e) => onUpdateCalendar({ showHolidayPanel: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 50;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    overflow: hidden;
  }

  .sheet-card {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 12px 14px;
    gap: 8px;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 2px;
    cursor: grab;
  }

  .sheet-header:active {
    cursor: grabbing;
  }

  .done-btn {
    border: none;
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-sub);
    font-weight: 650;
    padding: 4px 12px;
    border-radius: 999px;
    cursor: pointer;
  }

  .settings-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-right: 4px;
    padding-bottom: 10px;
  }

  .global-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 9px 11px;
    text-align: left;
    font-family: inherit;
    cursor: pointer;
    border-color: var(--border-outer);
    transition: background 140ms ease;
  }

  .global-banner:hover {
    background: var(--surface-hover);
  }

  .banner-arrow {
    color: var(--accent-primary);
    font-weight: 700;
  }

  .quick-launch-row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 5px;
    flex-shrink: 0;
  }

  .quick-launch-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 7px 6px;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    cursor: pointer;
    transition: background 140ms ease, border-color 140ms ease, color 140ms ease;
  }

  .quick-launch-btn:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .quick-launch-btn.on {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--text-primary);
  }

  .q-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-muted);
    opacity: 0.45;
    flex-shrink: 0;
  }

  .quick-launch-btn.on .q-dot {
    background: var(--status-good);
    opacity: 1;
    box-shadow: 0 0 6px var(--status-good);
  }

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .settings-group {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
    cursor: pointer;
  }

  .switch-row:last-child {
    border-bottom: none;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .row-title {
    font-size: var(--fs-sub);
    font-weight: 550;
    color: var(--text-primary);
  }

  .row-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .ios-switch {
    position: relative;
    width: 38px;
    height: 22px;
    flex-shrink: 0;
    border-radius: 999px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    transition: background 180ms ease, border-color 180ms ease;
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
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
    transition: transform 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }
</style>
