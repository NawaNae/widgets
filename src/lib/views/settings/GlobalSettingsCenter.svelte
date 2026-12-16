<script lang="ts">
  import { onMount } from 'svelte';
  import {
    applyWindowAppearance,
    closeCurrentWindow,
    getSuiteConfig,
    getVisibleWidgets,
    isTauriRuntime,
    listWidgets,
    listenSuiteEvents,
    saveGlobalSettings,
    setClockClickThrough,
    setWidgetVisible,
  } from '../../controllers/ipc';
  import {
    DEFAULT_SUITE_CONFIG,
    type GlobalSettings,
    type SuiteConfig,
    type WidgetDescriptor,
    type WindowEffectState,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  let config = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let widgets = $state<WidgetDescriptor[]>([]);
  let visibleIds = $state<string[]>([]);
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  const inBrowserPreview = !isTauriRuntime();

  const nativeRadiusCss = $derived(
    effectState.nativeCornerRadiusPx !== null
      ? `--native-radius-shell: ${effectState.nativeCornerRadiusPx}px;`
      : '',
  );

  async function refreshVisible() {
    visibleIds = await getVisibleWidgets();
  }

  async function updateGlobal(patch: Partial<GlobalSettings>) {
    const nextGlobal: GlobalSettings = { ...config.global, ...patch };
    config = { ...config, global: nextGlobal };
    effectState = await saveGlobalSettings(nextGlobal);
  }

  async function handleSetWidgetVisible(widgetId: string, enabled: boolean) {
    visibleIds = await setWidgetVisible(widgetId, enabled);
  }

  async function handleDisableClockClickThrough() {
    await setClockClickThrough(false);
    config = { ...config, clock: { ...config.clock, clickThrough: false } };
  }

  function hasOverride(id: string): boolean {
    if (id === 'weather') return config.weather.overrides.enabled;
    if (id === 'calendar') return config.calendar.overrides.enabled;
    if (id === 'clock') return config.clock.overrides.enabled;
    return false;
  }

  onMount(() => {
    let cleanup: (() => void) | undefined;
    (async () => {
      config = await getSuiteConfig();
      widgets = await listWidgets();
      await refreshVisible();
      effectState = await applyWindowAppearance('settings-center');
      cleanup = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          config = updated;
          void refreshVisible();
          void applyWindowAppearance('settings-center').then((st) => {
            effectState = st;
          });
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleIds = ids;
        },
      });
    })();
    return () => cleanup?.();
  });
</script>

<main
  class="widget-root theme-{config.global.theme}"
  class:browser-stage={inBrowserPreview}
  style="--font-scale: 1; --glass-opacity: {Math.max(config.global.glassOpacity, 0.86)}; --glow-color: {config.global.glowColor}; --glow-strength: {config.global.glowStrength}; {nativeRadiusCss}"
>
  <div class="widget-shell" style={inBrowserPreview ? 'width: 420px; height: 600px;' : undefined}>
    <div class="sheen-layer" aria-hidden="true"></div>

    <header class="center-header" data-tauri-drag-region="deep">
      <div class="title-block">
        <span class="t-title">小工具共用總設定</span>
        <span class="t-caption">管理天氣、臺灣行事曆、桌面時鐘與統一風格</span>
      </div>
      <button
        type="button"
        class="icon-btn close-btn"
        onclick={() => void closeCurrentWindow()}
        aria-label="關閉設定視窗"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </header>

    <div class="center-scroll thin-scroll">
      <!-- Multi-Widget Direct Switches & Click-Through Recovery -->
      <div class="group-label">桌面小工具開關（即時顯示 / 隱藏）</div>
      <div class="settings-group card-surface">
        {#each widgets as w (w.id)}
          {@const isVisible = visibleIds.includes(w.id)}
          <div class="widget-row">
            <div class="row-copy">
              <div class="widget-title-line">
                <span class="row-title">{w.title}</span>
                <span class="status-badge" class:live={isVisible}>
                  {isVisible ? '顯示中' : '已關閉'}
                </span>
                {#if hasOverride(w.id)}
                  <span class="status-badge override">獨立覆寫</span>
                {/if}
              </div>
              <span class="row-sub">{w.description}</span>
            </div>

            <div class="widget-actions">
              {#if w.id === 'clock' && config.clock.clickThrough}
                <button
                  type="button"
                  class="action-btn warn"
                  onclick={() => void handleDisableClockClickThrough()}
                  title="解除桌面鐘滑鼠穿透"
                >
                  解除穿透
                </button>
              {/if}
              <label class="ios-switch" class:on={isVisible} title={isVisible ? `關閉 ${w.title}` : `開啟 ${w.title}`}>
                <input
                  type="checkbox"
                  checked={isVisible}
                  aria-label="開關 {w.title}"
                  onchange={(e) => void handleSetWidgetVisible(w.id, e.currentTarget.checked)}
                />
                <span class="thumb"></span>
              </label>
            </div>
          </div>
        {/each}
      </div>

      <AppearanceControls
        values={config.global}
        onChange={(patch) => void updateGlobal(patch)}
      />

      <div class="group-label">系統與多視窗共用行為</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">不在下方工作列顯示 (Skip Taskbar)</span>
            <span class="row-sub">常駐桌面與系統匣，不佔用工作列共用欄位</span>
          </div>
          <span class="ios-switch" class:on={config.global.hideFromTaskbar}>
            <input
              type="checkbox"
              checked={config.global.hideFromTaskbar}
              onchange={(e) => void updateGlobal({ hideFromTaskbar: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">預設視窗置頂 (Always on Top)</span>
            <span class="row-sub">讓所有繼承共用設定的小工具保持在最上層</span>
          </div>
          <span class="ios-switch" class:on={config.global.alwaysOnTop}>
            <input
              type="checkbox"
              checked={config.global.alwaysOnTop}
              onchange={(e) => void updateGlobal({ alwaysOnTop: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">開機自動啟動</span>
            <span class="row-sub">登入作業系統時自動啟動小工具套件</span>
          </div>
          <span class="ios-switch" class:on={config.global.autostart}>
            <input
              type="checkbox"
              checked={config.global.autostart}
              onchange={(e) => void updateGlobal({ autostart: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">關閉視窗時隱藏至系統匣</span>
            <span class="row-sub">點擊 ✕ 隱藏而不結束背景常駐程式</span>
          </div>
          <span class="ios-switch" class:on={config.global.closeToTray}>
            <input
              type="checkbox"
              checked={config.global.closeToTray}
              onchange={(e) => void updateGlobal({ closeToTray: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>
    </div>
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

  .center-header {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--border-inner);
    cursor: grab;
  }

  .title-block {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .center-scroll {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .group-label {
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .settings-group {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .switch-row,
  .widget-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .switch-row:last-child,
  .widget-row:last-child {
    border-bottom: none;
  }

  .switch-row {
    cursor: pointer;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .widget-title-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .row-title {
    font-size: var(--fs-sub);
    font-weight: 600;
    color: var(--text-primary);
  }

  .row-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .status-badge {
    flex-shrink: 0;
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--surface-pill);
    color: var(--text-muted);
  }

  .status-badge.live {
    background: rgba(52, 211, 153, 0.16);
    color: var(--status-good);
  }

  .status-badge.override {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .widget-actions {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .action-btn {
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 4px 10px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease, border-color 130ms ease;
  }

  .action-btn:hover {
    background: var(--surface-hover);
    border-color: var(--accent-primary);
  }

  .action-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .action-btn.warn {
    background: var(--alert-orange-bg);
    border-color: var(--alert-orange-bd);
    color: var(--alert-orange-fg);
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

  .close-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.2));
    color: var(--close-hover-fg, #fca5a5);
  }
</style>
