<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    createHoverZoneReporter,
    type HoverZoneReporter,
  } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    createCoalescedSaver,
    getSuiteConfig,
    getVisibleWidgets,
    getWeatherBundle,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openExternalUrl,
    openSettingsCenter,
    resizeWidgetWindow,
    saveWeatherConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    DEFAULT_SUITE_CONFIG,
    DEFAULT_VISIBLE_WEATHER_METRICS,
    resolveAppearance,
    type SuiteConfig,
    type WeatherWidgetConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import type { WeatherAlert, WeatherBundle } from '../../models/weather';
  import WidgetHeader from '../shared/WidgetHeader.svelte';
  import HeroWeather from './HeroWeather.svelte';
  import HourlyForecast from './HourlyForecast.svelte';
  import DailyForecast from './DailyForecast.svelte';
  import AlertModal from './AlertModal.svelte';
  import LocationPicker from './LocationPicker.svelte';
  import WeatherSettingsSheet from './WeatherSettingsSheet.svelte';

  type ActiveTab = 'hourly' | 'daily';

  const BASE_WIDTH = 360;

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });
  let bundle = $state<WeatherBundle | null>(null);
  let loading = $state(true);
  let errorMsg = $state<string | null>(null);

  let activeTab = $state<ActiveTab>('hourly');
  let showLocation = $state(false);
  let showSettings = $state(false);
  let isHovering = $state(false);
  let hoverFaded = $state(false);
  let hoverFadeDirect = $state(false);
  let visibleWidgets = $state<string[]>(['weather']);
  let activeAlertModal = $state<{ open: boolean; alert: WeatherAlert | null }>({
    open: false,
    alert: null,
  });

  // Live viewport width tracking so shrinking the window manually scales typography/UI smoothly
  let rootEl = $state<HTMLElement | null>(null);
  let shellEl = $state<HTMLElement | null>(null);
  let contentMeasureEl = $state<HTMLElement | null>(null);
  let footerEl = $state<HTMLElement | null>(null);
  let viewportWidth = $state(BASE_WIDTH);
  let hoverReporter: HoverZoneReporter | null = null;

  const weather = $derived(suiteConfig.weather);
  const showForecast = $derived(weather.showForecast ?? true);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.weather.overrides));
  const isModalOpen = $derived(showSettings || showLocation || activeAlertModal.open);

  const effectiveUiScale = $derived(() => {
    const target = appearance.widgetScale;
    if (!isTauriRuntime()) return target;
    // If user manually dragged window narrower than configured scale, shrink proportionally
    const fitWidthScale = viewportWidth / BASE_WIDTH;
    const clamped = Math.min(target, fitWidthScale);
    return Math.max(0.68, Math.min(1.25, clamped));
  });

  const rootStyle = $derived(buildAppearanceRootStyle(appearance, effectState));

  $effect(() => {
    const paused = isModalOpen;
    void appearance.hoverFadeEnabled;
    void showForecast;
    void activeTab;
    void bundle;
    void hoverFaded;
    void weather.showExtraMetrics;
    void weather.visibleMetrics;
    hoverReporter?.sync(paused);
    if (!appearance.hoverFadeEnabled) {
      hoverFaded = false;
      hoverFadeDirect = false;
    }
  });

  async function refreshWeather(force = false) {
    loading = true;
    errorMsg = null;
    try {
      bundle = await getWeatherBundle(weather.county, weather.township, force);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
      void syncWindowSize();
    }
  }

  function computeTargetHeight(): number {
    if (showSettings || showLocation || activeAlertModal.open) {
      return 540;
    }
    const metricCount = weather.showExtraMetrics
      ? (weather.visibleMetrics ?? DEFAULT_VISIBLE_WEATHER_METRICS).length
      : 0;
    const metricExtra = metricCount === 0 ? 0 : metricCount > 4 ? 76 : 42;
    if (!showForecast) {
      return 140 + metricExtra;
    }
    if (activeTab === 'daily') {
      return 446 + metricExtra;
    }
    const base = 294 + metricExtra;
    return weather.showHourlyChart ? base + 34 : base;
  }

  async function syncWindowSize() {
    const scale = appearance.widgetScale;
    if (showSettings || showLocation || activeAlertModal.open) {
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
      // Normalize measured heights against current zoom so we get unscaled logical pixels
      const z = effectiveUiScale() || 1;
      const measured = Math.ceil(headerH / z + contentH + footerH + 2);
      if (measured >= 110 && measured <= 680) {
        targetH = measured;
      }
    }
    void resizeWidgetWindow(BASE_WIDTH * scale, targetH * scale);
  }

  const weatherSaver = createCoalescedSaver(
    saveWeatherConfig,
    (st) => {
      effectState = st;
    },
    110,
  );

  async function updateWeatherConfig(patch: Partial<WeatherWidgetConfig>) {
    const prev = suiteConfig.weather;
    const prevApp = appearance;
    const nextWeather: WeatherWidgetConfig = { ...prev, ...patch };
    suiteConfig = { ...suiteConfig, weather: nextWeather };

    const needsRefetch =
      patch.county !== undefined ||
      patch.township !== undefined ||
      patch.useLiveObs !== undefined ||
      patch.moenvApiKey !== undefined;

    const nextApp = resolveAppearance(suiteConfig.global, nextWeather.overrides);
    const needsResize =
      patch.showForecast !== undefined ||
      patch.showExtraMetrics !== undefined ||
      patch.visibleMetrics !== undefined ||
      patch.showHourlyChart !== undefined ||
      Math.abs(nextApp.widgetScale - prevApp.widgetScale) > 0.001 ||
      Math.abs(nextApp.fontScale - prevApp.fontScale) > 0.001;

    weatherSaver.schedule(nextWeather, needsRefetch);

    if (needsRefetch) {
      await refreshWeather(patch.moenvApiKey !== undefined);
    }
    if (needsResize) {
      syncWindowSize();
    }
  }

  async function handleSelectLocation(county: string, township: string) {
    showLocation = false;
    await updateWeatherConfig({ county, township });
  }

  async function handleTogglePin() {
    const nextPin = !appearance.alwaysOnTop;
    await setWidgetAlwaysOnTop('weather', nextPin);
    if (suiteConfig.weather.overrides.enabled) {
      suiteConfig = {
        ...suiteConfig,
        weather: {
          ...suiteConfig.weather,
          overrides: { ...suiteConfig.weather.overrides, alwaysOnTop: nextPin },
        },
      };
    } else {
      suiteConfig = {
        ...suiteConfig,
        global: { ...suiteConfig.global, alwaysOnTop: nextPin },
      };
    }
  }

  function setTab(tab: ActiveTab) {
    activeTab = tab;
    syncWindowSize();
  }

  function toggleHourlyChart() {
    void updateWeatherConfig({ showHourlyChart: !weather.showHourlyChart });
  }

  function toggleForecast() {
    void updateWeatherConfig({ showForecast: !showForecast });
  }

  function openSettings() {
    showSettings = true;
    syncWindowSize();
  }

  function closeSettings() {
    showSettings = false;
    syncWindowSize();
  }

  function openLocation() {
    showLocation = true;
    syncWindowSize();
  }

  function closeLocation() {
    showLocation = false;
    syncWindowSize();
  }

  function openAlertDetail(alert: WeatherAlert | null) {
    activeAlertModal = { open: true, alert };
    syncWindowSize();
  }

  function closeAlertDetail() {
    activeAlertModal = { open: false, alert: null };
    syncWindowSize();
  }

  async function handleSetWidgetVisible(widgetId: string, visible: boolean) {
    visibleWidgets = await setWidgetVisible(widgetId, visible);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (showSettings) closeSettings();
      else if (showLocation) closeLocation();
      else if (activeAlertModal.open) closeAlertDetail();
    }
  }

  const inBrowserPreview = !isTauriRuntime();

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let timer: ReturnType<typeof setInterval> | undefined;
    let ro: ResizeObserver | undefined;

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
      () => isModalOpen,
    );
    hoverReporter.sync(isModalOpen);

    (async () => {
      suiteConfig = await getSuiteConfig();
      visibleWidgets = await getVisibleWidgets();
      effectState = await applyWindowAppearance('weather');
      syncWindowSize();
      hoverReporter?.sync(isModalOpen);
      await refreshWeather(false);

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevApp = appearance;
          const prevForecast = weather.showForecast;
          const prevExtra = weather.showExtraMetrics;
          const prevMetricsLen = (weather.visibleMetrics ?? DEFAULT_VISIBLE_WEATHER_METRICS).length;
          const prevChart = weather.showHourlyChart;
          if (weatherSaver.isBusy()) {
            suiteConfig = { ...updated, weather: suiteConfig.weather };
            return;
          }
          suiteConfig = updated;
          const nextApp = resolveAppearance(updated.global, updated.weather.overrides);
          if (
            nextApp.theme !== prevApp.theme ||
            nextApp.backdropMode !== prevApp.backdropMode ||
            nextApp.cornerStyle !== prevApp.cornerStyle
          ) {
            void applyWindowAppearance('weather').then((st) => {
              effectState = st;
            });
          }
          if (
            Math.abs(nextApp.widgetScale - prevApp.widgetScale) > 0.001 ||
            Math.abs(nextApp.fontScale - prevApp.fontScale) > 0.001 ||
            updated.weather.showForecast !== prevForecast ||
            updated.weather.showExtraMetrics !== prevExtra ||
            (updated.weather.visibleMetrics ?? DEFAULT_VISIBLE_WEATHER_METRICS).length !== prevMetricsLen ||
            updated.weather.showHourlyChart !== prevChart
          ) {
            void syncWindowSize();
          }
          hoverReporter?.sync(isModalOpen);
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
        onTrayRefresh: () => void refreshWeather(true),
        onTrayTogglePin: () => void handleTogglePin(),
        onHoverFadeChanged: ({ faded, direct }) => {
          hoverFaded = faded;
          hoverFadeDirect = direct;
        },
      });

      timer = setInterval(
        () => void refreshWeather(false),
        Math.max(5, suiteConfig.weather.refreshMinutes) * 60 * 1000,
      );
    })();

    return () => {
      weatherSaver.cancel();
      hoverReporter?.destroy();
      hoverReporter = null;
      ro?.disconnect();
      cleanupEvents?.();
      if (timer) clearInterval(timer);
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
    class:hover-faded={appearance.hoverFadeEnabled && hoverFaded && !isModalOpen}
    class:hover-faded-peer={appearance.hoverFadeEnabled && hoverFaded && !hoverFadeDirect && !isModalOpen}
    style="zoom: {effectiveUiScale()}; {inBrowserPreview ? `width: ${BASE_WIDTH}px; height: ${computeTargetHeight()}px;` : ''}"
    onmouseenter={() => {
      isHovering = true;
      if (inBrowserPreview && appearance.hoverFadeEnabled && !isModalOpen) {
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

    <div class="glow-scope">
      <WidgetHeader
        county={weather.county}
        township={weather.township}
        alerts={bundle?.alerts ?? []}
        allActiveAlerts={bundle?.allActiveAlerts ?? []}
        alwaysOnTop={appearance.alwaysOnTop}
        hoverFadeEnabled={appearance.hoverFadeEnabled}
        {loading}
        onOpenLocation={openLocation}
        onSelectAlert={(a) => openAlertDetail(a)}
        onOpenAllAlerts={() => openAlertDetail(null)}
        onTogglePin={handleTogglePin}
        onRefresh={() => refreshWeather(true)}
        onOpenSettings={openSettings}
        onHide={() => void hideToTray()}
      />
    </div>

    <div class="widget-content thin-scroll glow-scope">
      <div class="content-measure" bind:this={contentMeasureEl}>
      {#if errorMsg && !bundle}
        <div class="error-box card-surface">
          <div class="t-body hover-fade-layer">無法取得氣象資料</div>
          <div class="t-caption hover-fade-layer">{errorMsg}</div>
          <button
            type="button"
            class="retry-btn"
            data-hover-keep="true"
            onclick={() => refreshWeather(true)}
          >
            重新連線
          </button>
        </div>
      {:else if !bundle}
        <div class="skeleton-wrap hover-fade-layer">
          <div class="sk-hero"></div>
          <div class="sk-grid">
            <div class="sk-box"></div>
            <div class="sk-box"></div>
            <div class="sk-box"></div>
            <div class="sk-box"></div>
          </div>
          <div class="sk-bar"></div>
        </div>
      {:else}
        <HeroWeather
          location={bundle.location}
          current={bundle.current}
          aqi={bundle.aqi}
          showExtraMetrics={weather.showExtraMetrics}
          visibleMetrics={weather.visibleMetrics ?? DEFAULT_VISIBLE_WEATHER_METRICS}
          onOpenAqiUrl={(u) => void openExternalUrl(u)}
          onAqiExpandToggle={() => void syncWindowSize()}
        />

        {#if showForecast}
          <!-- Streamlined 2-Tab Bar + Inline Curve Toggle + Collapse Forecast -->
          <div class="tab-bar-wrap">
            <div class="tab-bar" role="tablist" aria-label="預報檢視模式">
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === 'hourly'}
                class="tab-pill"
                class:active={activeTab === 'hourly'}
                data-hover-keep="true"
                onclick={() => setTab('hourly')}
              >
                逐時預報
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === 'daily'}
                class="tab-pill"
                class:active={activeTab === 'daily'}
                data-hover-keep="true"
                onclick={() => setTab('daily')}
              >
                7日預報
              </button>
            </div>

            {#if activeTab === 'hourly'}
              <button
                type="button"
                class="curve-toggle"
                class:active={weather.showHourlyChart}
                data-hover-keep="true"
                onclick={toggleHourlyChart}
                aria-pressed={weather.showHourlyChart}
                title={weather.showHourlyChart ? '隱藏溫度趨勢曲線' : '顯示溫度趨勢曲線'}
              >
                <svg viewBox="0 0 16 12" width="13" height="10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
                  <path d="M1.5 9.5 C4.5 9.5, 5 2.5, 8 4.5 C11 6.5, 11.5 2, 14.5 2.5" />
                </svg>
                <span>曲線</span>
              </button>
            {/if}

            <button
              type="button"
              class="collapse-forecast-btn hover-reveal-controls"
              data-hover-keep="true"
              onclick={toggleForecast}
              title="收合下方預報區塊"
              aria-label="收合下方預報區塊"
            >
              ▴
            </button>
          </div>

          <div class="forecast-section hover-fade-layer">
            {#if activeTab === 'hourly'}
              <HourlyForecast hourly={bundle.hourly} showChart={weather.showHourlyChart} />
            {:else}
              <DailyForecast
                daily={bundle.daily}
                tempBarColorMode={weather.tempBarColorMode ?? 'temperature'}
              />
            {/if}
          </div>
        {/if}
      {/if}
      </div>
    </div>

    <footer class="widget-footer glow-scope" bind:this={footerEl}>
      <span class="t-caption footer-meta hover-fade-layer">
        {#if bundle}
          更新於 {bundle.updatedAt} · {bundle.current.obsStation ? `測站 ${bundle.current.obsStation}` : '氣象署鄉鎮預報'}
        {:else}
          連線臺灣中央氣象署中...
        {/if}
      </span>
      <div class="footer-actions">
        {#if bundle && bundle.alerts.length > 0}
          <button
            type="button"
            class="footer-alert-link"
            data-hover-keep="true"
            onclick={() => openAlertDetail(bundle!.alerts[0])}
          >
            {bundle.alerts.length} 則地區特報 ▸
          </button>
        {/if}
        {#if bundle && !showForecast}
          <button
            type="button"
            class="expand-forecast-btn hover-reveal-controls"
            data-hover-keep="true"
            onclick={toggleForecast}
            title="展開逐時 / 7日預報"
          >
            預報 ▾
          </button>
        {/if}
      </div>
    </footer>

    {#if activeAlertModal.open && bundle}
      <AlertModal
        selectedAlert={activeAlertModal.alert}
        matchedAlerts={bundle.alerts}
        allActiveAlerts={bundle.allActiveAlerts}
        locationLabel="{bundle.location.county} {bundle.location.township}"
        onClose={closeAlertDetail}
        onOpenUrl={(u) => void openExternalUrl(u)}
      />
    {/if}

    {#if showLocation}
      <LocationPicker
        currentCounty={weather.county}
        currentTownship={weather.township}
        onSelect={handleSelectLocation}
        onClose={closeLocation}
      />
    {/if}

    {#if showSettings}
      <WeatherSettingsSheet
        globalSettings={suiteConfig.global}
        weatherConfig={suiteConfig.weather}
        {visibleWidgets}
        onUpdateWeather={(patch) => void updateWeatherConfig(patch)}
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
    padding: 0;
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

  .widget-content {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .content-measure {
    display: flex;
    flex-direction: column;
  }

  .tab-bar-wrap {
    padding: 0 14px 7px;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tab-bar {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 3px;
    padding: 3px;
    background: var(--surface-card);
    border: 1px solid var(--border-inner);
    border-radius: var(--radius-pill);
  }

  .tab-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    padding: 5px 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    transition: background 150ms ease, color 150ms ease;
  }

  .tab-pill:hover {
    color: var(--text-primary);
  }

  .tab-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .curve-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    padding: 6px 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-inner);
    background: var(--surface-card);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    cursor: pointer;
    transition: background 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .curve-toggle:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .curve-toggle.active {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .collapse-forecast-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    flex-shrink: 0;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-inner);
    background: var(--surface-card);
    color: var(--text-muted);
    font-family: inherit;
    font-size: var(--fs-caption);
    cursor: pointer;
    transition: background 140ms ease, color 140ms ease, border-color 140ms ease;
  }

  .collapse-forecast-btn:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .forecast-section {
    padding: 0 14px 6px;
  }

  .widget-footer {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 14px 6px;
    border-top: 1px solid var(--border-inner);
  }

  .footer-meta {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .footer-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .footer-alert-link {
    border: none;
    background: transparent;
    color: var(--alert-yellow-fg);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    cursor: pointer;
    padding: 1px 4px;
    border-radius: var(--radius-pill);
  }

  .footer-alert-link:hover {
    text-decoration: underline;
  }

  .expand-forecast-btn {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    cursor: pointer;
    transition: background 140ms ease, border-color 140ms ease;
  }

  .expand-forecast-btn:hover {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
  }

  .widget-shell.hover-faded:not(.hover-faded-peer) .tab-pill.active {
    background-color: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .error-box {
    margin: 24px 14px;
    padding: 18px 14px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .retry-btn {
    border: none;
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 6px 14px;
    border-radius: var(--radius-pill);
    cursor: pointer;
  }

  .skeleton-wrap {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .sk-hero,
  .sk-box,
  .sk-bar {
    border-radius: var(--radius-card);
    background: var(--surface-card);
    animation: sk-pulse 1.5s ease-in-out infinite;
  }

  .sk-hero {
    height: 64px;
  }

  .sk-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }

  .sk-box {
    height: 44px;
  }

  .sk-bar {
    height: 36px;
  }

  @keyframes sk-pulse {
    0%,
    100% {
      opacity: 0.45;
    }
    50% {
      opacity: 0.85;
    }
  }
</style>
