<script lang="ts">
  import { onMount } from 'svelte';
  import {
    applyWindowAppearance,
    getSuiteConfig,
    getVisibleWidgets,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openSettingsCenter,
    resizeWidgetWindow,
    saveClockConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
    startWindowDrag,
  } from '../../controllers/ipc';
  import {
    computeDirectionalShadow,
    formatClockPattern,
    hexToRgba,
    resolveClockFontCss,
  } from '../../models/clock';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type ClockStyle,
    type ClockWidgetConfig,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import AnalogClockFace from './AnalogClockFace.svelte';
  import ClockSettingsSheet from './ClockSettingsSheet.svelte';
  import SevenSegmentClock from './SevenSegmentClock.svelte';

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  let now = $state(new Date());
  let showControls = $state(false);
  let showSettings = $state(false);
  let isHovering = $state(false);
  let visibleWidgets = $state<string[]>(['clock']);

  const inBrowserPreview = !isTauriRuntime();
  const clock = $derived(suiteConfig.clock);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.clock.overrides));

  const isAnalog = $derived(
    clock.style === 'analog-realistic' || clock.style === 'analog-glass',
  );
  const isTransparentGlow = $derived(appearance.backdropMode === 'transparent-glow');

  const nativeRadiusCss = $derived(
    effectState.nativeCornerRadiusPx !== null
      ? `--native-radius-shell: ${effectState.nativeCornerRadiusPx}px;`
      : '',
  );

  // Custom background support (WPF-Desktop-Clock style) when user enables custom bg color and not in transparent-glow
  const shellCustomBgStyle = $derived(() => {
    if (isTransparentGlow) return '';
    if (clock.useCustomBgColor) {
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

  const formattedTime = $derived(formatClockPattern(now, clock.timeFormat));
  const formattedDate = $derived(
    clock.showDate && clock.dateFormat.trim()
      ? formatClockPattern(now, clock.dateFormat)
      : '',
  );

  function computeRecommendedSize(): { w: number; h: number } {
    if (showSettings) {
      return { w: 380, h: 560 };
    }
    const scale = appearance.widgetScale;
    if (isAnalog) {
      const side = Math.round(272 * scale);
      return { w: side, h: side };
    }
    if (clock.style === 'digital-electronic') {
      const w = Math.round((clock.showSeconds ? 336 : 272) * scale);
      const h = Math.round((clock.showDate ? 148 : 118) * scale);
      return { w, h };
    }
    // digital-minimal: scale comfortably with configured fontSize
    const fs = clock.fontSize * appearance.fontScale;
    const lenFactor = Math.max(5.2, formattedTime.length * 0.64);
    const w = Math.min(720, Math.max(220, Math.round((fs * lenFactor + 48) * scale)));
    const h = Math.min(
      360,
      Math.max(88, Math.round((fs * (formattedDate ? 1.95 : 1.45) + 34) * scale)),
    );
    return { w, h };
  }

  function syncWindowSize() {
    const { w, h } = computeRecommendedSize();
    void resizeWidgetWindow(w, h);
  }

  async function updateClockConfig(patch: Partial<ClockWidgetConfig>, resize = false) {
    const prevStyle = suiteConfig.clock.style;
    const next: ClockWidgetConfig = { ...suiteConfig.clock, ...patch };
    suiteConfig = { ...suiteConfig, clock: next };
    effectState = await saveClockConfig(next);
    if (
      resize ||
      (patch.style !== undefined && patch.style !== prevStyle) ||
      patch.fontSize !== undefined ||
      patch.showDate !== undefined ||
      patch.showSeconds !== undefined
    ) {
      syncWindowSize();
    }
  }

  function switchStyle(style: ClockStyle) {
    void updateClockConfig({ style }, true);
  }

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
    if (target?.closest('button, input, select, .floating-toolbar')) return;
    void startWindowDrag();
  }

  function handleDoubleClick(e: MouseEvent) {
    if (showSettings) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, select, .floating-toolbar')) return;
    showControls = !showControls;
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
      if (showSettings) closeSettings();
      else if (showControls) showControls = false;
    }
  }

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let rafId: number | undefined;
    let intervalId: ReturnType<typeof setInterval> | undefined;

    const startTicker = () => {
      if (rafId !== undefined) cancelAnimationFrame(rafId);
      if (intervalId !== undefined) clearInterval(intervalId);

      // Smooth 60fps loop only for analog sweeping second hand; lightweight 250ms timer otherwise
      const loop = () => {
        now = new Date();
        if (
          (suiteConfig.clock.style === 'analog-realistic' ||
            suiteConfig.clock.style === 'analog-glass') &&
          suiteConfig.clock.showSeconds &&
          suiteConfig.clock.smoothSweep
        ) {
          rafId = requestAnimationFrame(loop);
        } else {
          rafId = undefined;
        }
      };

      intervalId = setInterval(() => {
        if (rafId === undefined) {
          now = new Date();
          if (
            (suiteConfig.clock.style === 'analog-realistic' ||
              suiteConfig.clock.style === 'analog-glass') &&
            suiteConfig.clock.showSeconds &&
            suiteConfig.clock.smoothSweep
          ) {
            rafId = requestAnimationFrame(loop);
          }
        }
      }, 250);

      loop();
    };

    startTicker();

    (async () => {
      suiteConfig = await getSuiteConfig();
      visibleWidgets = await getVisibleWidgets();
      effectState = await applyWindowAppearance('clock');
      syncWindowSize();

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevScale = appearance.widgetScale;
          const prevStyle = suiteConfig.clock.style;
          suiteConfig = updated;
          void applyWindowAppearance('clock').then((st) => {
            effectState = st;
          });
          const nextScale = resolveAppearance(updated.global, updated.clock.overrides).widgetScale;
          if (Math.abs(nextScale - prevScale) > 0.001 || updated.clock.style !== prevStyle) {
            syncWindowSize();
          }
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
      });
    })();

    return () => {
      cleanupEvents?.();
      if (rafId !== undefined) cancelAnimationFrame(rafId);
      if (intervalId !== undefined) clearInterval(intervalId);
    };
  });

  const toolbarVisible = $derived(!showSettings && (showControls || isHovering));
</script>

<svelte:window onkeydown={handleKeydown} />

<main
  class="widget-root theme-{appearance.theme}"
  class:backdrop-transparent-glow={isTransparentGlow}
  class:browser-stage={inBrowserPreview}
  style="--font-scale: {appearance.fontScale}; --glass-opacity: {appearance.glassOpacity}; --glow-color: {appearance.glowColor}; --glow-strength: {appearance.glowStrength}; {nativeRadiusCss}"
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="widget-shell clock-shell"
    class:locked={clock.lockPosition}
    class:analog-frame={isAnalog}
    style="{shellCustomBgStyle()} {inBrowserPreview ? `width: ${computeRecommendedSize().w}px; height: ${computeRecommendedSize().h}px;` : ''}"
    onmousedown={handleSurfaceMouseDown}
    ondblclick={handleDoubleClick}
    onmouseenter={() => (isHovering = true)}
    onmouseleave={() => (isHovering = false)}
  >
    {#if !clock.useCustomBgColor}
      <div class="sheen-layer" aria-hidden="true"></div>
    {/if}

    <!-- Subtle Floating Control Pill (hover or double-click, zero permanent chrome) -->
    {#if toolbarVisible}
      <div class="floating-toolbar" role="toolbar" aria-label="桌面時鐘快捷控制">
        <button
          type="button"
          class="tb-chip"
          class:active={clock.style === 'analog-realistic'}
          onclick={() => switchStyle('analog-realistic')}
          title="寫實實體鐘"
        >
          寫實
        </button>
        <button
          type="button"
          class="tb-chip"
          class:active={clock.style === 'analog-glass'}
          onclick={() => switchStyle('analog-glass')}
          title="實體鐘 + 玻璃特效"
        >
          玻璃
        </button>
        <button
          type="button"
          class="tb-chip"
          class:active={clock.style === 'digital-electronic'}
          onclick={() => switchStyle('digital-electronic')}
          title="電子鐘"
        >
          電子
        </button>
        <button
          type="button"
          class="tb-chip"
          class:active={clock.style === 'digital-minimal'}
          onclick={() => switchStyle('digital-minimal')}
          title="純數字鐘"
        >
          數字
        </button>

        <span class="tb-sep"></span>

        <button
          type="button"
          class="tb-icon"
          class:active={clock.lockPosition}
          onclick={() => void updateClockConfig({ lockPosition: !clock.lockPosition })}
          title={clock.lockPosition ? '已鎖定位置（點擊解除禁止拖曳）' : '禁止拖曳（鎖定位置）'}
          aria-label="切換鎖定位置"
        >
          <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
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
          onclick={() => void updateClockConfig({ clickThrough: true })}
          title="啟用滑鼠穿透（看得到點不到；可從系統匣解除）"
          aria-label="啟用滑鼠穿透"
        >
          <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
            <circle cx="8" cy="8" r="5" stroke-dasharray="2.5 2" />
            <path d="M5 11L11 5" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon"
          class:active={appearance.alwaysOnTop}
          onclick={() => void handleTogglePin()}
          title={appearance.alwaysOnTop ? '取消置頂' : '視窗置頂'}
          aria-label="切換視窗置頂"
        >
          <svg viewBox="0 0 18 18" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={appearance.alwaysOnTop ? 'currentColor' : 'none'} />
            <line x1="9" y1="11.2" x2="9" y2="15.2" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon"
          onclick={openSettings}
          title="時鐘詳細設定"
          aria-label="時鐘設定"
        >
          <svg viewBox="0 0 18 18" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="9" cy="9" r="2.4" />
            <path d="M9 2.6v1.6M9 13.8v1.6M2.6 9h1.6M13.8 9h1.6M4.5 4.5l1.1 1.1M12.4 12.4l1.1 1.1M13.5 4.5l-1.1 1.1M5.6 12.4l-1.1 1.1" />
          </svg>
        </button>

        <button
          type="button"
          class="tb-icon close"
          onclick={() => void hideToTray()}
          title="隱藏至系統匣"
          aria-label="隱藏至系統匣"
        >
          <svg viewBox="0 0 18 18" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
            <line x1="5" y1="5" x2="13" y2="13" />
            <line x1="13" y1="5" x2="5" y2="13" />
          </svg>
        </button>
      </div>
    {/if}

    <!-- Clock Face Body -->
    <div class="clock-body">
      {#if clock.style === 'analog-realistic' || clock.style === 'analog-glass'}
        <AnalogClockFace
          mode={clock.style}
          {now}
          showSeconds={clock.showSeconds}
          showDate={clock.showDate}
          smoothSweep={clock.smoothSweep}
          numerals={clock.dialNumerals}
          theme={appearance.theme}
          backdropMode={appearance.backdropMode}
          glowColor={appearance.glowColor}
          glowStrength={appearance.glowStrength}
          customTextColor={clock.useCustomTextColor ? hexToRgba(clock.textColor, clock.textOpacity) : null}
        />
      {:else if clock.style === 'digital-electronic'}
        <SevenSegmentClock
          {now}
          showSeconds={clock.showSeconds}
          showDate={clock.showDate}
          dateFormat={clock.dateFormat}
          ledColor={clock.electronicColor}
          glowStrength={appearance.glowStrength}
          is12Hour={clock.timeFormat.includes('hh')}
        />
      {:else}
        <div class="minimal-stage">
          <div class="minimal-time t-num" style={minimalTextStyle()}>
            {formattedTime}
          </div>
          {#if formattedDate}
            <div class="minimal-date t-num" style={minimalDateStyle()}>
              {formattedDate}
            </div>
          {/if}
        </div>
      {/if}
    </div>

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

  .floating-toolbar {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 30;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 3px 5px;
    border-radius: 999px;
    background: rgba(16, 22, 32, 0.86);
    border: 1px solid rgba(255, 255, 255, 0.18);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(12px);
    max-width: calc(100% - 12px);
    overflow-x: auto;
    scrollbar-width: none;
    animation: fade-in-bar 140ms ease;
  }

  .floating-toolbar::-webkit-scrollbar {
    display: none;
  }

  @keyframes fade-in-bar {
    from {
      opacity: 0;
      transform: translate(-50%, -4px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }

  .tb-chip {
    border: none;
    background: transparent;
    color: rgba(235, 242, 252, 0.78);
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 3px 6px;
    border-radius: 999px;
    cursor: pointer;
    white-space: nowrap;
    transition: background 120ms ease, color 120ms ease;
  }

  .tb-chip:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #ffffff;
  }

  .tb-chip.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .tb-sep {
    width: 1px;
    height: 12px;
    background: rgba(255, 255, 255, 0.18);
    margin: 0 2px;
    flex-shrink: 0;
  }

  .tb-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: rgba(235, 242, 252, 0.82);
    cursor: pointer;
    flex-shrink: 0;
    padding: 0;
    transition: background 120ms ease, color 120ms ease;
  }

  .tb-icon:hover {
    background: rgba(255, 255, 255, 0.15);
    color: #ffffff;
  }

  .tb-icon.active {
    background: rgba(96, 205, 255, 0.25);
    color: #60cdff;
  }

  .tb-icon.close:hover {
    background: rgba(239, 68, 68, 0.35);
    color: #fecaca;
  }

  .clock-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .minimal-stage {
    width: 100%;
    height: 100%;
    padding: 10px 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    text-align: center;
  }

  .minimal-time {
    line-height: 1.05;
    letter-spacing: -0.02em;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .minimal-date {
    line-height: 1.25;
    letter-spacing: 0.04em;
    color: var(--text-secondary);
    white-space: nowrap;
  }
</style>
