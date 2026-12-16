<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    createHoverZoneReporter,
    type HoverZoneReporter,
  } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    getSuiteConfig,
    getTaiwanCalendarYear,
    getVisibleWidgets,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openSettingsCenter,
    resizeWidgetWindow,
    saveCalendarConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    compactHolidayLabel,
    formatIsoDate,
    toRocYear,
    type CalendarDayInfo,
    type CalendarYearData,
  } from '../../models/calendar';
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

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  const now = new Date();
  let viewYear = $state(now.getFullYear());
  let viewMonth = $state(now.getMonth()); // 0..11
  let todayIso = $state(formatIsoDate(now.getFullYear(), now.getMonth(), now.getDate()));
  let selectedIso = $state(formatIsoDate(now.getFullYear(), now.getMonth(), now.getDate()));

  let yearCache = $state<Record<number, CalendarYearData>>({});
  let loading = $state(false);
  let showSettings = $state(false);
  let hoverFaded = $state(false);
  let visibleWidgets = $state<string[]>(['calendar']);

  let rootEl = $state<HTMLElement | null>(null);
  let shellEl = $state<HTMLElement | null>(null);
  let contentMeasureEl = $state<HTMLElement | null>(null);
  let footerEl = $state<HTMLElement | null>(null);
  let viewportWidth = $state(BASE_WIDTH);
  let hoverReporter: HoverZoneReporter | null = null;

  const inBrowserPreview = !isTauriRuntime();
  const calConfig = $derived(suiteConfig.calendar);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.calendar.overrides));

  const effectiveUiScale = $derived(() => {
    const target = appearance.widgetScale;
    if (!isTauriRuntime()) return target;
    const fitWidthScale = viewportWidth / BASE_WIDTH;
    const clamped = Math.min(target, fitWidthScale);
    return Math.max(0.7, Math.min(1.25, clamped));
  });

  const rootStyle = $derived(buildAppearanceRootStyle(appearance, effectState));

  $effect(() => {
    const paused = showSettings;
    void appearance.hoverFadeEnabled;
    hoverReporter?.sync(paused);
    if (!appearance.hoverFadeEnabled) {
      hoverFaded = false;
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
    fullDesc: string;
    weekdayChar: string;
  }

  const monthCells = $derived(() => {
    const map = dayMap();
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
      const badge = isMakeup ? '補班' : compactHolidayLabel(fullDesc);

      cells.push({
        iso,
        day: d.getDate(),
        inMonth: d.getMonth() === viewMonth,
        isToday: iso === todayIso,
        isHoliday,
        isMakeup,
        badge,
        fullDesc,
        weekdayChar: info?.week || wkChars[dow],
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
    return {
      iso: selectedIso,
      display: `${y}/${String(m).padStart(2, '0')}/${String(d).padStart(2, '0')} (${info?.week || wk})`,
      description: info?.description || '',
      isHoliday,
      isMakeup,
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

  async function navigateMonth(delta: number) {
    const target = new Date(viewYear, viewMonth + delta, 1);
    viewYear = target.getFullYear();
    viewMonth = target.getMonth();
    await ensureYearLoaded(viewYear);
    if (viewMonth === 11) void ensureYearLoaded(viewYear + 1);
    void syncWindowSize();
  }

  async function jumpToToday() {
    const t = new Date();
    viewYear = t.getFullYear();
    viewMonth = t.getMonth();
    todayIso = formatIsoDate(t.getFullYear(), t.getMonth(), t.getDate());
    selectedIso = todayIso;
    await ensureYearLoaded(viewYear);
    void syncWindowSize();
  }

  function computeTargetHeight(): number {
    if (showSettings) return 540;
    const rows = monthCells().length / 7;
    const base = 114 + rows * 44 + (calConfig.showHolidayPanel ? 56 : 0);
    return base;
  }

  async function syncWindowSize() {
    const scale = appearance.widgetScale;
    if (showSettings) {
      void resizeWidgetWindow(BASE_WIDTH * scale, 540 * scale);
      return;
    }
    await tick();
    let targetH = computeTargetHeight();
    if (shellEl && contentMeasureEl && footerEl) {
      const headerEl = shellEl.querySelector('header');
      const headerH = headerEl ? headerEl.getBoundingClientRect().height : 42;
      const contentH = contentMeasureEl.offsetHeight;
      const footerH = footerEl.offsetHeight;
      const z = effectiveUiScale() || 1;
      const measured = Math.ceil(headerH / z + contentH + footerH + 2);
      if (measured >= 260 && measured <= 680) {
        targetH = measured;
      }
    }
    void resizeWidgetWindow(BASE_WIDTH * scale, targetH * scale);
  }

  async function updateCalendarConfig(patch: Partial<CalendarWidgetConfig>) {
    const next: CalendarWidgetConfig = { ...suiteConfig.calendar, ...patch };
    suiteConfig = { ...suiteConfig, calendar: next };
    effectState = await saveCalendarConfig(next);
    void syncWindowSize();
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
    if (e.key === 'Escape' && showSettings) {
      showSettings = false;
      void syncWindowSize();
    }
  }

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let ro: ResizeObserver | undefined;
    let midnightTimer: ReturnType<typeof setInterval> | undefined;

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

    hoverReporter = createHoverZoneReporter(
      () => shellEl,
      () => showSettings,
    );
    hoverReporter.sync(showSettings);

    (async () => {
      suiteConfig = await getSuiteConfig();
      visibleWidgets = await getVisibleWidgets();
      effectState = await applyWindowAppearance('calendar');
      await ensureYearLoaded(viewYear);
      // Preload next year when in Q4 so upcoming holiday countdown crosses New Year smoothly
      if (viewMonth >= 9) {
        void ensureYearLoaded(viewYear + 1);
      }
      void syncWindowSize();
      hoverReporter?.sync(showSettings);

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevScale = appearance.widgetScale;
          const prevFont = appearance.fontScale;
          suiteConfig = updated;
          void applyWindowAppearance('calendar').then((st) => {
            effectState = st;
          });
          const nextApp = resolveAppearance(updated.global, updated.calendar.overrides);
          if (
            Math.abs(nextApp.widgetScale - prevScale) > 0.001 ||
            Math.abs(nextApp.fontScale - prevFont) > 0.001
          ) {
            void syncWindowSize();
          }
          hoverReporter?.sync(showSettings);
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
        onTrayRefresh: () => void ensureYearLoaded(viewYear, true),
        onHoverFadeChanged: (hovered) => {
          hoverFaded = hovered;
        },
      });

      midnightTimer = setInterval(() => {
        const cur = new Date();
        const iso = formatIsoDate(cur.getFullYear(), cur.getMonth(), cur.getDate());
        if (iso !== todayIso) {
          todayIso = iso;
        }
      }, 60 * 1000);
    })();

    return () => {
      hoverReporter?.destroy();
      hoverReporter = null;
      ro?.disconnect();
      cleanupEvents?.();
      if (midnightTimer) clearInterval(midnightTimer);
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
    class:hover-faded={appearance.hoverFadeEnabled && hoverFaded && !showSettings}
    style="zoom: {effectiveUiScale()}; {inBrowserPreview ? `width: ${BASE_WIDTH}px; height: ${computeTargetHeight()}px;` : ''}"
    onmouseenter={() => {
      if (inBrowserPreview && appearance.hoverFadeEnabled && !showSettings) {
        hoverFaded = true;
      }
    }}
    onmouseleave={() => {
      if (inBrowserPreview) {
        hoverFaded = false;
      }
    }}
  >
    <div class="sheen-layer" aria-hidden="true"></div>

    <header class="cal-header glow-scope" data-tauri-drag-region="deep">
      <div class="cal-header-left">
        {#if appearance.hoverFadeEnabled}
          <HoverDragButton compact={true} />
        {/if}
        <div class="month-title-group hover-fade-layer">
          <span class="month-main t-num">{viewYear}年 {viewMonth + 1}月</span>
          {#if calConfig.showRocYear && toRocYear(viewYear) > 0}
            <span class="roc-pill t-num">民國{toRocYear(viewYear)}</span>
          {/if}
        </div>
      </div>

      <div class="header-actions">
        <div class="nav-pills">
          <button
            type="button"
            class="nav-btn"
            data-hover-keep="true"
            onclick={() => void navigateMonth(-1)}
            title="上個月"
            aria-label="上個月"
          >
            ‹
          </button>
          <button
            type="button"
            class="today-btn"
            data-hover-keep="true"
            onclick={() => void jumpToToday()}
            title="回到今天"
          >
            今
          </button>
          <button
            type="button"
            class="nav-btn"
            data-hover-keep="true"
            onclick={() => void navigateMonth(1)}
            title="下個月"
            aria-label="下個月"
          >
            ›
          </button>
        </div>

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
          title="臺灣行事曆設定"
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

    <div class="cal-body glow-scope hover-fade-layer">
      <div class="content-measure" bind:this={contentMeasureEl}>
        <div class="week-row" data-tauri-drag-region="deep">
          {#each weekdaysHeader as wk}
            <span class="wk-cell" class:weekend={wk.weekend}>{wk.label}</span>
          {/each}
        </div>

        <div class="days-grid" role="grid" aria-label="{viewYear}年{viewMonth + 1}月日曆">
          {#each monthCells() as cell (cell.iso)}
            <button
              type="button"
              class="day-cell"
              class:outside={!cell.inMonth}
              class:holiday={cell.isHoliday}
              class:named-holiday={cell.isHoliday && cell.badge !== ''}
              class:makeup={cell.isMakeup}
              class:today={cell.isToday}
              class:selected={cell.iso === selectedIso}
              onclick={() => (selectedIso = cell.iso)}
              title={cell.fullDesc ? `${cell.iso} · ${cell.fullDesc}` : cell.iso}
            >
              <span class="day-num t-num">{cell.day}</span>
              {#if cell.badge}
                <span class="day-tag">{cell.badge}</span>
              {/if}
            </button>
          {/each}
        </div>

        {#if calConfig.showHolidayPanel}
          <div class="holiday-strip card-surface" data-tauri-drag-region="deep">
            <div class="sel-row">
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
            </div>

            {#if nextHolidayInfo()}
              {@const next = nextHolidayInfo()!}
              <div class="countdown-row t-caption">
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

    <footer class="cal-footer glow-scope hover-fade-layer" bind:this={footerEl} data-tauri-drag-region="deep">
      <span class="t-caption">
        {#if loading}
          更新臺灣行事曆中...
        {:else if currentYearData}
          {currentYearData.source}
        {:else}
          臺灣行事曆
        {/if}
      </span>
      <span class="t-caption t-num holiday-count">本月紅字 {monthHolidayCount()} 天</span>
    </footer>

    {#if showSettings}
      <CalendarSettingsSheet
        globalSettings={suiteConfig.global}
        calendarConfig={suiteConfig.calendar}
        {visibleWidgets}
        onUpdateCalendar={(patch) => void updateCalendarConfig(patch)}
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
    padding: 9px 11px 6px;
    cursor: grab;
  }

  .cal-header:active {
    cursor: grabbing;
  }

  .cal-header-left {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .month-title-group {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .month-main {
    font-family: var(--font-display);
    font-size: calc(1rem * var(--font-scale));
    font-weight: 700;
    color: var(--text-primary);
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

  .nav-pills {
    display: inline-flex;
    align-items: center;
    gap: 1px;
    padding: 1px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
    margin-right: 3px;
  }

  .nav-btn,
  .today-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    height: 22px;
    padding: 0 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    transition: background 130ms ease, color 130ms ease;
  }

  .nav-btn:hover,
  .today-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .today-btn {
    font-size: var(--fs-micro);
    color: var(--accent-primary);
  }

  .cal-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    padding: 2px 11px 6px;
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
  .holiday-strip:active,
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
    min-height: 40px;
    padding: 3px 1px;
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
    opacity: 0.34;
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
    font-size: calc(0.56rem * var(--font-scale));
    font-weight: 650;
    line-height: 1.05;
    color: var(--calendar-holiday);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .holiday-strip {
    padding: 7px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    cursor: grab;
  }

  .sel-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .sel-date {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--text-primary);
  }

  .sel-badge {
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 1px 7px;
    border-radius: 999px;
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

  .countdown-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    border-top: 1px solid var(--border-inner);
    padding-top: 4px;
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
