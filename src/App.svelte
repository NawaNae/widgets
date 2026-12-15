<script lang="ts">
  import { onMount } from 'svelte';
  import './lib/themes.css';
  import {
    applyThemeEffect,
    getSettings,
    getWeatherBundle,
    hideToTray,
    isTauriRuntime,
    listenTrayEvents,
    openExternalUrl,
    resizeWidgetWindow,
    saveSettings,
    setAlwaysOnTop,
    setAutostart,
  } from './lib/api';
  import {
    DEFAULT_SETTINGS,
    type AppSettings,
    type WeatherAlert,
    type WeatherBundle,
  } from './lib/types';
  import WidgetHeader from './lib/components/WidgetHeader.svelte';
  import HeroWeather from './lib/components/HeroWeather.svelte';
  import HourlyForecast from './lib/components/HourlyForecast.svelte';
  import DailyForecast from './lib/components/DailyForecast.svelte';
  import AlertModal from './lib/components/AlertModal.svelte';
  import LocationPicker from './lib/components/LocationPicker.svelte';
  import SettingsSheet from './lib/components/SettingsSheet.svelte';

  type ActiveTab = 'overview' | 'hourly' | 'daily';

  let settings = $state<AppSettings>({ ...DEFAULT_SETTINGS });
  let bundle = $state<WeatherBundle | null>(null);
  let loading = $state(true);
  let errorMsg = $state<string | null>(null);

  let activeTab = $state<ActiveTab>('overview');
  let showLocation = $state(false);
  let showSettings = $state(false);
  let activeAlertModal = $state<{ open: boolean; alert: WeatherAlert | null }>({
    open: false,
    alert: null,
  });

  async function refreshWeather(force = false) {
    loading = true;
    errorMsg = null;
    try {
      bundle = await getWeatherBundle(settings.county, settings.township, force);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  function computeTargetHeight(): number {
    if (showSettings || showLocation || activeAlertModal.open) {
      return 540;
    }
    if (activeTab === 'daily') {
      return 556;
    }
    if (activeTab === 'hourly') {
      return 436;
    }
    return settings.showExtraMetrics ? 406 : 346;
  }

  function syncWindowSize() {
    const scale = settings.widgetScale;
    void resizeWidgetWindow(360 * scale, computeTargetHeight() * scale);
  }

  async function updateSettings(patch: Partial<AppSettings>) {
    const prev = settings;
    settings = { ...settings, ...patch };

    if (patch.alwaysOnTop !== undefined && patch.alwaysOnTop !== prev.alwaysOnTop) {
      await setAlwaysOnTop(patch.alwaysOnTop);
    }
    if (patch.autostart !== undefined && patch.autostart !== prev.autostart) {
      await setAutostart(patch.autostart);
    }
    if (patch.theme !== undefined && patch.theme !== prev.theme) {
      await applyThemeEffect(patch.theme);
    }

    await saveSettings(settings);

    const needsRefetch =
      patch.county !== undefined ||
      patch.township !== undefined ||
      patch.useLiveObs !== undefined ||
      patch.moenvApiKey !== undefined;

    if (needsRefetch) {
      await refreshWeather(patch.moenvApiKey !== undefined);
    }
    syncWindowSize();
  }

  async function handleSelectLocation(county: string, township: string) {
    showLocation = false;
    await updateSettings({ county, township });
  }

  async function handleTogglePin() {
    await updateSettings({ alwaysOnTop: !settings.alwaysOnTop });
  }

  function setTab(tab: ActiveTab) {
    activeTab = tab;
    syncWindowSize();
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

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      if (showSettings) closeSettings();
      else if (showLocation) closeLocation();
      else if (activeAlertModal.open) closeAlertDetail();
    }
  }

  const inBrowserPreview = !isTauriRuntime();

  onMount(() => {
    let cleanupTray: (() => void) | undefined;
    let timer: ReturnType<typeof setInterval> | undefined;

    (async () => {
      const loaded = await getSettings();
      settings = loaded;
      await applyThemeEffect(loaded.theme);
      syncWindowSize();
      await refreshWeather(false);

      cleanupTray = await listenTrayEvents(
        () => void refreshWeather(true),
        () => void handleTogglePin(),
      );

      timer = setInterval(
        () => void refreshWeather(false),
        Math.max(5, settings.refreshMinutes) * 60 * 1000,
      );
    })();

    return () => {
      cleanupTray?.();
      if (timer) clearInterval(timer);
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<main
  class="widget-root theme-{settings.theme}"
  class:browser-stage={inBrowserPreview}
  style="--font-scale: {settings.fontScale}; --glass-opacity: {settings.glassOpacity};"
>
  <div
    class="widget-shell"
    style={inBrowserPreview ? `width: 360px; height: ${computeTargetHeight()}px;` : undefined}
  >
    <div class="sheen-layer" aria-hidden="true"></div>

    <WidgetHeader
      county={settings.county}
      township={settings.township}
      alerts={bundle?.alerts ?? []}
      allActiveAlerts={bundle?.allActiveAlerts ?? []}
      alwaysOnTop={settings.alwaysOnTop}
      {loading}
      onOpenLocation={openLocation}
      onSelectAlert={(a) => openAlertDetail(a)}
      onOpenAllAlerts={() => openAlertDetail(null)}
      onTogglePin={handleTogglePin}
      onRefresh={() => refreshWeather(true)}
      onOpenSettings={openSettings}
      onHide={() => void hideToTray()}
    />

    <div class="widget-content thin-scroll">
      {#if errorMsg && !bundle}
        <div class="error-box card-surface">
          <div class="t-body">無法取得氣象資料</div>
          <div class="t-caption">{errorMsg}</div>
          <button type="button" class="retry-btn" onclick={() => refreshWeather(true)}>
            重新連線
          </button>
        </div>
      {:else if !bundle}
        <!-- Clean Skeleton Loader -->
        <div class="skeleton-wrap">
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
          current={bundle.current}
          aqi={bundle.aqi}
          showExtraMetrics={settings.showExtraMetrics}
          onOpenAqiUrl={(u) => void openExternalUrl(u)}
        />

        <!-- Clean Segmented View Switcher -->
        <div class="tab-bar-wrap">
          <div class="tab-bar" role="tablist" aria-label="預報檢視模式">
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'overview'}
              class="tab-pill"
              class:active={activeTab === 'overview'}
              onclick={() => setTab('overview')}
            >
              精簡概覽
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === 'hourly'}
              class="tab-pill"
              class:active={activeTab === 'hourly'}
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
              onclick={() => setTab('daily')}
            >
              7日預報
            </button>
          </div>
        </div>

        <div class="forecast-section">
          {#if activeTab === 'overview'}
            <HourlyForecast hourly={bundle.hourly} compact={true} />
          {:else if activeTab === 'hourly'}
            <HourlyForecast hourly={bundle.hourly} compact={false} />
          {:else}
            <DailyForecast daily={bundle.daily} />
          {/if}
        </div>
      {/if}
    </div>

    <!-- Subtle Status Footer -->
    <footer class="widget-footer">
      <span class="t-caption">
        {#if bundle}
          更新於 {bundle.updatedAt} · {bundle.current.obsStation ? `測站 ${bundle.current.obsStation}` : '氣象署鄉鎮預報'}
        {:else}
          連線臺灣中央氣象署中...
        {/if}
      </span>
      {#if bundle && bundle.alerts.length > 0}
        <button
          type="button"
          class="footer-alert-link"
          onclick={() => openAlertDetail(bundle!.alerts[0])}
        >
          {bundle.alerts.length} 則地區特報 ▸
        </button>
      {/if}
    </footer>

    <!-- Overlay Modals -->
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
        currentCounty={settings.county}
        currentTownship={settings.township}
        onSelect={handleSelectLocation}
        onClose={closeLocation}
      />
    {/if}

    {#if showSettings}
      <SettingsSheet
        {settings}
        onUpdate={updateSettings}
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

  .widget-root.browser-stage .widget-shell {
    transition: height 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .widget-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--surface-shell);
    backdrop-filter: blur(var(--glass-blur)) saturate(var(--glass-saturate));
    -webkit-backdrop-filter: blur(var(--glass-blur)) saturate(var(--glass-saturate));
    border-radius: var(--radius-shell);
    border: 1px solid var(--border-outer);
    box-shadow: var(--shell-shadow), inset 0 1px 0 var(--border-specular);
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

  .tab-bar-wrap {
    padding: 0 14px 8px;
  }

  .tab-bar {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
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

  .forecast-section {
    padding: 0 14px 6px;
  }

  .widget-footer {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 14px 9px;
    border-top: 1px solid var(--border-inner);
  }

  .footer-alert-link {
    border: none;
    background: transparent;
    color: var(--alert-yellow-fg);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    cursor: pointer;
    padding: 0;
  }

  .footer-alert-link:hover {
    text-decoration: underline;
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
    height: 68px;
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
