<script lang="ts">
  import { handleDragRegionMouseDown, saveGlobalSettings } from '../../controllers/ipc';
  import {
    DEFAULT_VISIBLE_WEATHER_METRICS,
    resolveAppearance,
    type AppearanceOverrides,
    type GlobalSettings,
    type HoverFadeScope,
    type TempBarColorMode,
    type WeatherMetricId,
    type WeatherWidgetConfig,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  interface Props {
    globalSettings: GlobalSettings;
    weatherConfig: WeatherWidgetConfig;
    visibleWidgets: string[];
    onUpdateWeather: (patch: Partial<WeatherWidgetConfig>) => void;
    onOpenGlobalCenter: () => void;
    onSetWidgetVisible: (widgetId: string, visible: boolean) => void;
    onClose: () => void;
  }

  let {
    globalSettings,
    weatherConfig,
    visibleWidgets,
    onUpdateWeather,
    onOpenGlobalCenter,
    onSetWidgetVisible,
    onClose,
  }: Props = $props();

  const SUITE_WIDGETS = [
    { id: 'weather', label: '臺灣天氣' },
    { id: 'calendar', label: '臺灣行事曆' },
    { id: 'clock', label: '桌面時鐘' },
    { id: 'market', label: '台美股看盤' },
  ] as const;

  const METRIC_OPTIONS: Array<{ id: WeatherMetricId; label: string }> = [
    { id: 'rain', label: '降雨機率' },
    { id: 'humidity', label: '濕度' },
    { id: 'wind', label: '風力陣風' },
    { id: 'uv', label: '紫外線' },
    { id: 'sunrise', label: '日出' },
    { id: 'sunset', label: '日落' },
    { id: 'feelsLike', label: '體感溫度' },
  ];

  const TEMP_BAR_COLOR_MODES: ReadonlyArray<{ id: TempBarColorMode; label: string }> = [
    { id: 'temperature', label: '依溫度色階' },
    { id: 'monochrome', label: '同色系漸層' },
  ];

  const activeTempBarColorMode = $derived(
    weatherConfig.tempBarColorMode ?? 'temperature',
  );

  const activeMetrics = $derived(
    weatherConfig.visibleMetrics ?? DEFAULT_VISIBLE_WEATHER_METRICS,
  );

  function toggleMetric(id: WeatherMetricId) {
    const exists = activeMetrics.includes(id);
    const next = exists
      ? activeMetrics.filter((m) => m !== id)
      : METRIC_OPTIONS.map((o) => o.id).filter(
          (m) => m === id || activeMetrics.includes(m),
        );
    onUpdateWeather({ visibleMetrics: next });
  }

  let showApiKeys = $state(false);

  const effectiveAppearance = $derived(
    resolveAppearance(globalSettings, weatherConfig.overrides),
  );

  function toggleOverrides(enabled: boolean) {
    const nextOverrides: AppearanceOverrides = enabled
      ? {
          enabled: true,
          theme: weatherConfig.overrides.theme ?? globalSettings.theme,
          backdropMode: weatherConfig.overrides.backdropMode ?? globalSettings.backdropMode,
          cornerStyle: weatherConfig.overrides.cornerStyle ?? globalSettings.cornerStyle,
          glassOpacity: weatherConfig.overrides.glassOpacity ?? globalSettings.glassOpacity,
          glassBgColor: weatherConfig.overrides.glassBgColor ?? globalSettings.glassBgColor ?? null,
          accentPrimary: weatherConfig.overrides.accentPrimary ?? globalSettings.accentPrimary ?? null,
          accentSecondary: weatherConfig.overrides.accentSecondary ?? globalSettings.accentSecondary ?? null,
          glowColor: weatherConfig.overrides.glowColor ?? globalSettings.glowColor,
          glowStrength: weatherConfig.overrides.glowStrength ?? globalSettings.glowStrength,
          widgetScale: weatherConfig.overrides.widgetScale ?? globalSettings.widgetScale,
          fontScale: weatherConfig.overrides.fontScale ?? globalSettings.fontScale,
          hoverFadeEnabled: weatherConfig.overrides.hoverFadeEnabled ?? globalSettings.hoverFadeEnabled,
          hoverFadeOpacity: weatherConfig.overrides.hoverFadeOpacity ?? globalSettings.hoverFadeOpacity,
          alwaysOnTop: weatherConfig.overrides.alwaysOnTop ?? globalSettings.alwaysOnTop,
        }
      : { ...weatherConfig.overrides, enabled: false };

    onUpdateWeather({ overrides: nextOverrides });
  }

  function updateOverrideFields(patch: Partial<AppearanceOverrides>) {
    onUpdateWeather({
      overrides: {
        ...weatherConfig.overrides,
        enabled: true,
        ...patch,
      },
    });
  }
  function handleChangeHoverFadeScope(scope: HoverFadeScope) {
    void saveGlobalSettings({ ...globalSettings, hoverFadeScope: scope });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="天氣小工具設定">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <span class="t-title">天氣小工具設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <!-- Entry point to Shared Suite Settings Center + Quick launch other widgets -->
      <button type="button" class="global-banner card-surface" onclick={onOpenGlobalCenter}>
        <div class="row-copy">
          <span class="row-title">開啟共用外觀與系統總設定</span>
          <span class="row-sub">統一調整三款小工具的主題、全透明光暈、縮放與系統行為</span>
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

      <!-- Per-widget independent appearance override toggle -->
      <div class="group-label">此小工具外觀（可獨立覆寫）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">覆寫共用外觀設定</span>
            <span class="row-sub">
              {weatherConfig.overrides.enabled
                ? '目前使用此小工具獨立主題與尺寸'
                : '關閉時自動跟隨「共用總設定」'}
            </span>
          </div>
          <span class="ios-switch" class:on={weatherConfig.overrides.enabled}>
            <input
              type="checkbox"
              checked={weatherConfig.overrides.enabled}
              onchange={(e) => toggleOverrides(e.currentTarget.checked)}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if weatherConfig.overrides.enabled}
          <label class="switch-row">
            <div class="row-copy">
              <span class="row-title">此視窗獨立置頂</span>
              <span class="row-sub">僅覆寫天氣小工具的置頂狀態</span>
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

      {#if weatherConfig.overrides.enabled}
        <AppearanceControls
          values={effectiveAppearance}
          hoverFadeScope={globalSettings.hoverFadeScope ?? 'single'}
          compact={true}
          onChange={(patch) => updateOverrideFields(patch)}
          onChangeHoverFadeScope={handleChangeHoverFadeScope}
        />
      {/if}

      <!-- Weather-Specific Settings -->
      <div class="group-label">氣象與預報顯示</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示下方預報區塊（逐時 / 7日）</span>
            <span class="row-sub">關閉時隱藏預報分頁並自動縮小視窗高度</span>
          </div>
          <span class="ios-switch" class:on={weatherConfig.showForecast}>
            <input
              type="checkbox"
              checked={weatherConfig.showForecast}
              onchange={(e) => onUpdateWeather({ showForecast: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示逐時溫度曲線</span>
            <span class="row-sub">在逐時預報上方繪製平滑溫度趨勢線</span>
          </div>
          <span class="ios-switch" class:on={weatherConfig.showHourlyChart}>
            <input
              type="checkbox"
              checked={weatherConfig.showHourlyChart}
              onchange={(e) => onUpdateWeather({ showHourlyChart: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <div class="metrics-picker-row">
          <div class="row-copy">
            <span class="row-title">7日溫度條配色</span>
            <span class="row-sub">依絕對溫度固定色階（冷藍至酷熱紅），或改以主題同色系深淺漸層</span>
          </div>
          <div class="metric-chips">
            {#each TEMP_BAR_COLOR_MODES as mode (mode.id)}
              {@const on = activeTempBarColorMode === mode.id}
              <button
                type="button"
                class="metric-chip"
                class:on
                aria-pressed={on}
                onclick={() => onUpdateWeather({ tempBarColorMode: mode.id })}
              >
                {mode.label}
              </button>
            {/each}
          </div>
        </div>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">優先顯示最近即時測站</span>
            <span class="row-sub">混用氣象署即時氣溫、濕度、風向與陣風觀測</span>
          </div>
          <span class="ios-switch" class:on={weatherConfig.useLiveObs}>
            <input
              type="checkbox"
              checked={weatherConfig.useLiveObs}
              onchange={(e) => onUpdateWeather({ useLiveObs: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示詳細氣象指標列</span>
            <span class="row-sub">以精簡分隔框顯示自選指標（可自由開關各項目）</span>
          </div>
          <span class="ios-switch" class:on={weatherConfig.showExtraMetrics}>
            <input
              type="checkbox"
              checked={weatherConfig.showExtraMetrics}
              onchange={(e) => onUpdateWeather({ showExtraMetrics: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        {#if weatherConfig.showExtraMetrics}
          <div class="metrics-picker-row">
            <span class="row-sub">自訂顯示項目（點擊開關）</span>
            <div class="metric-chips">
              {#each METRIC_OPTIONS as opt (opt.id)}
                {@const on = activeMetrics.includes(opt.id)}
                <button
                  type="button"
                  class="metric-chip"
                  class:on
                  aria-pressed={on}
                  onclick={() => toggleMetric(opt.id)}
                >
                  {opt.label}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <div class="slider-row">
          <div class="slider-top">
            <span class="row-title">自動更新頻率</span>
            <span class="row-val t-num">每 {weatherConfig.refreshMinutes} 分鐘</span>
          </div>
          <input
            type="range"
            min="5"
            max="60"
            step="5"
            value={weatherConfig.refreshMinutes}
            oninput={(e) =>
              onUpdateWeather({ refreshMinutes: parseInt(e.currentTarget.value, 10) })}
          />
        </div>
      </div>

      <!-- Optional API Keys -->
      <button
        type="button"
        class="api-toggle"
        onclick={() => (showApiKeys = !showApiKeys)}
      >
        <span>進階：自訂 API 金鑰（選填，預設免申請即可使用）</span>
        <span>{showApiKeys ? '▴' : '▾'}</span>
      </button>

      {#if showApiKeys}
        <div class="settings-group card-surface api-fields">
          <label class="field-item">
            <span class="row-sub">環境部 MOENV AQI API Key（留空使用免費公開金鑰）</span>
            <input
              type="text"
              class="text-input"
              placeholder="選填..."
              value={weatherConfig.moenvApiKey}
              onchange={(e) => onUpdateWeather({ moenvApiKey: e.currentTarget.value.trim() })}
            />
          </label>
          <label class="field-item">
            <span class="row-sub">氣象署 CWA OpenData Key（留空使用官方 AWS S3 免金鑰源）</span>
            <input
              type="text"
              class="text-input"
              placeholder="選填..."
              value={weatherConfig.cwaApiKey}
              onchange={(e) => onUpdateWeather({ cwaApiKey: e.currentTarget.value.trim() })}
            />
          </label>
        </div>
      {/if}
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
    font-size: var(--fs-title);
    font-weight: 700;
  }

  .quick-launch-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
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

  .switch-row,
  .slider-row,
  .metrics-picker-row {
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .switch-row:last-child,
  .slider-row:last-child,
  .metrics-picker-row:last-child {
    border-bottom: none;
  }

  .metrics-picker-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .metric-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .metric-chip {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, color 130ms ease, border-color 130ms ease;
  }

  .metric-chip:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .metric-chip.on {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    cursor: pointer;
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

  .slider-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .slider-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .row-val {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--accent-primary);
  }

  input[type='range'] {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    outline: none;
    cursor: pointer;
  }

  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--accent-primary);
    border: 2px solid var(--surface-elevated);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    cursor: pointer;
  }

  .api-toggle {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 8px 6px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    cursor: pointer;
  }

  .api-fields {
    padding: 10px 11px;
    gap: 8px;
  }

  .field-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .text-input {
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    outline: none;
  }

  .text-input:focus {
    border-color: var(--accent-primary);
  }
</style>
