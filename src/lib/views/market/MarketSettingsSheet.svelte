<script lang="ts">
  import { handleDragRegionMouseDown, saveGlobalSettings } from '../../controllers/ipc';
  import {
    ALL_MA_PERIODS,
    TIMEFRAME_OPTIONS,
    type ChartTimeframe,
    type MarketColorScheme,
    type MarketWidgetConfig,
  } from '../../models/market';
  import {
    resolveAppearance,
    type AppearanceOverrides,
    type GlobalSettings,
    type HoverFadeScope,
  } from '../../models/settings';
  import AppearanceControls from '../shared/AppearanceControls.svelte';

  interface Props {
    globalSettings: GlobalSettings;
    marketConfig: MarketWidgetConfig;
    visibleWidgets: string[];
    onUpdateMarket: (patch: Partial<MarketWidgetConfig>) => void;
    onOpenGlobalCenter: () => void;
    onSetWidgetVisible: (widgetId: string, visible: boolean) => void;
    onClose: () => void;
  }

  let {
    globalSettings,
    marketConfig,
    visibleWidgets,
    onUpdateMarket,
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

  const REFRESH_OPTIONS = [15, 30, 60, 120];

  const effectiveAppearance = $derived(
    resolveAppearance(globalSettings, marketConfig.overrides),
  );

  function toggleOverrides(enabled: boolean) {
    const nextOverrides: AppearanceOverrides = enabled
      ? {
          enabled: true,
          theme: marketConfig.overrides.theme ?? globalSettings.theme,
          backdropMode: marketConfig.overrides.backdropMode ?? globalSettings.backdropMode,
          cornerStyle: marketConfig.overrides.cornerStyle ?? globalSettings.cornerStyle,
          glassOpacity: marketConfig.overrides.glassOpacity ?? globalSettings.glassOpacity,
          glassBgColor: marketConfig.overrides.glassBgColor ?? globalSettings.glassBgColor ?? null,
          accentPrimary: marketConfig.overrides.accentPrimary ?? globalSettings.accentPrimary ?? null,
          accentSecondary:
            marketConfig.overrides.accentSecondary ?? globalSettings.accentSecondary ?? null,
          glowColor: marketConfig.overrides.glowColor ?? globalSettings.glowColor,
          glowStrength: marketConfig.overrides.glowStrength ?? globalSettings.glowStrength,
          widgetScale: marketConfig.overrides.widgetScale ?? globalSettings.widgetScale,
          fontScale: marketConfig.overrides.fontScale ?? globalSettings.fontScale,
          hoverFadeEnabled:
            marketConfig.overrides.hoverFadeEnabled ?? globalSettings.hoverFadeEnabled,
          hoverFadeOpacity:
            marketConfig.overrides.hoverFadeOpacity ?? globalSettings.hoverFadeOpacity,
          alwaysOnTop: marketConfig.overrides.alwaysOnTop ?? globalSettings.alwaysOnTop,
        }
      : { ...marketConfig.overrides, enabled: false };

    onUpdateMarket({ overrides: nextOverrides });
  }

  function updateOverrideFields(patch: Partial<AppearanceOverrides>) {
    onUpdateMarket({
      overrides: {
        ...marketConfig.overrides,
        enabled: true,
        ...patch,
      },
    });
  }

  function toggleMa(period: number) {
    const cur = marketConfig.visibleMas ?? [5, 20, 60, 240];
    const next = cur.includes(period)
      ? cur.filter((p) => p !== period)
      : [...cur, period].sort((a, b) => a - b);
    onUpdateMarket({ visibleMas: next });
  }

  function removeItem(listType: 'indices' | 'watchlist', symbol: string) {
    if (listType === 'indices') {
      onUpdateMarket({ indices: marketConfig.indices.filter((i) => i.symbol !== symbol) });
    } else {
      onUpdateMarket({ watchlist: marketConfig.watchlist.filter((i) => i.symbol !== symbol) });
    }
  }

  function moveItem(listType: 'indices' | 'watchlist', index: number, delta: -1 | 1) {
    const list = [...(listType === 'indices' ? marketConfig.indices : marketConfig.watchlist)];
    const target = index + delta;
    if (target < 0 || target >= list.length) return;
    [list[index], list[target]] = [list[target], list[index]];
    if (listType === 'indices') onUpdateMarket({ indices: list });
    else onUpdateMarket({ watchlist: list });
  }

  function handleChangeHoverFadeScope(scope: HoverFadeScope) {
    void saveGlobalSettings({ ...globalSettings, hoverFadeScope: scope });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="台美股看盤設定">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="sheet-header" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <span class="t-title">台美股看盤設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <button type="button" class="global-banner card-surface" onclick={onOpenGlobalCenter}>
        <div class="row-copy">
          <span class="row-title">開啟共用外觀與系統總設定</span>
          <span class="row-sub">統一管理所有桌面小工具外觀、個人存檔備份與更新</span>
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

      <div class="group-label">看盤與技術指標偏好</div>
      <div class="settings-group card-surface">
        <div class="seg-row stacked">
          <div class="row-copy">
            <span class="row-title">漲跌顏色習慣</span>
            <span class="row-sub">台股紅漲綠跌、美股綠漲紅跌，或依市場自動切換</span>
          </div>
          <div class="seg-pills three">
            {#each [
              { id: 'taiwan', label: '紅漲綠跌' },
              { id: 'auto', label: '依市場自動' },
              { id: 'us', label: '綠漲紅跌' },
            ] as opt (opt.id)}
              <button
                type="button"
                class="seg-pill"
                class:active={marketConfig.colorScheme === opt.id}
                onclick={() => onUpdateMarket({ colorScheme: opt.id as MarketColorScheme })}
              >
                {opt.label}
              </button>
            {/each}
          </div>
        </div>

        <div class="seg-row stacked">
          <span class="row-title">預設線圖模式</span>
          <div class="seg-pills five">
            {#each TIMEFRAME_OPTIONS as tf (tf.id)}
              <button
                type="button"
                class="seg-pill"
                class:active={marketConfig.defaultTimeframe === tf.id}
                onclick={() => onUpdateMarket({ defaultTimeframe: tf.id as ChartTimeframe })}
              >
                {tf.short}
              </button>
            {/each}
          </div>
        </div>

        <div class="seg-row stacked">
          <span class="row-title">K 線均線顯示（週 / 月 / 季 / 半年 / 年線）</span>
          <div class="ma-chip-row">
            {#each ALL_MA_PERIODS as m (m.period)}
              {@const active = (marketConfig.visibleMas ?? []).includes(m.period)}
              <button
                type="button"
                class="ma-chip"
                class:active
                onclick={() => toggleMa(m.period)}
              >
                <span class="ma-dot" style:background={m.color}></span>
                <span>{m.label} {m.period}</span>
              </button>
            {/each}
          </div>
        </div>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示成交量 (VOL) 副圖</span>
            <span class="row-sub">含 5 日均量線</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.showVolume}>
            <input
              type="checkbox"
              checked={marketConfig.showVolume}
              onchange={(e) => onUpdateMarket({ showVolume: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示 KD (9, 3, 3) 指標副圖</span>
            <span class="row-sub">台灣券商標準平滑公式，含 20 / 80 參考線</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.showKd}>
            <input
              type="checkbox"
              checked={marketConfig.showKd}
              onchange={(e) => onUpdateMarket({ showKd: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示 MACD (12, 26, 9) 指標副圖</span>
            <span class="row-sub">DIF 快線、DEA 慢線與 OSC 柱狀圖</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.showMacd}>
            <input
              type="checkbox"
              checked={marketConfig.showMacd}
              onchange={(e) => onUpdateMarket({ showMacd: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">單日分時顯示均價線 (VWAP)</span>
            <span class="row-sub">於單日曲線模式疊加當日成交量加權均價</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.showVwap}>
            <input
              type="checkbox"
              checked={marketConfig.showVwap}
              onchange={(e) => onUpdateMarket({ showVwap: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">穿透模式下 K 線／圖表區保持可操作</span>
            <span class="row-sub">開啟時即使滑鼠移入透明穿透，仍可於圖表區滾輪縮放、拖曳平移與十字查價</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.interactiveChartInHoverFade ?? true}>
            <input
              type="checkbox"
              checked={marketConfig.interactiveChartInHoverFade ?? true}
              onchange={(e) =>
                onUpdateMarket({ interactiveChartInHoverFade: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">獨立個股視窗啟用滑鼠移入透明穿透</span>
            <span class="row-sub">預設關閉，讓彈出的單一標的視窗隨時保持清晰並可自由縮放拖曳看圖</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.tickerWindowHoverFade ?? false}>
            <input
              type="checkbox"
              checked={marketConfig.tickerWindowHoverFade ?? false}
              onchange={(e) =>
                onUpdateMarket({ tickerWindowHoverFade: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">盤中報價變動動畫</span>
            <span class="row-sub">開盤期間價格跳動時顯示平滑滾動與漲跌色閃爍提示</span>
          </div>
          <span class="ios-switch" class:on={marketConfig.priceChangeAnimation ?? true}>
            <input
              type="checkbox"
              checked={marketConfig.priceChangeAnimation ?? true}
              onchange={(e) =>
                onUpdateMarket({ priceChangeAnimation: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <div class="seg-row">
          <div class="row-copy">
            <span class="row-title">盤中自動更新週期</span>
            <span class="row-sub">非交易時段自動降低頻率省流量</span>
          </div>
          <div class="seg-pills four">
            {#each REFRESH_OPTIONS as sec (sec)}
              <button
                type="button"
                class="seg-pill t-num"
                class:active={marketConfig.refreshSeconds === sec}
                onclick={() => onUpdateMarket({ refreshSeconds: sec })}
              >
                {sec}s
              </button>
            {/each}
          </div>
        </div>
      </div>

      <div class="group-label">管理大盤指數條（{marketConfig.indices.length}）</div>
      <div class="settings-group card-surface">
        {#each marketConfig.indices as item, idx (item.symbol)}
          <div class="manage-row">
            <div class="row-copy">
              <span class="row-title">{item.name}</span>
              <span class="row-sub t-num">{item.symbol}</span>
            </div>
            <div class="manage-btns">
              <button type="button" class="mini-btn" disabled={idx === 0} onclick={() => moveItem('indices', idx, -1)}>↑</button>
              <button type="button" class="mini-btn" disabled={idx === marketConfig.indices.length - 1} onclick={() => moveItem('indices', idx, 1)}>↓</button>
              <button type="button" class="mini-btn danger" onclick={() => removeItem('indices', item.symbol)}>✕</button>
            </div>
          </div>
        {/each}
      </div>

      <div class="group-label">管理自選股清單（{marketConfig.watchlist.length}）</div>
      <div class="settings-group card-surface">
        {#each marketConfig.watchlist as item, idx (item.symbol)}
          <div class="manage-row">
            <div class="row-copy">
              <span class="row-title">{item.name}</span>
              <span class="row-sub t-num">{item.symbol}</span>
            </div>
            <div class="manage-btns">
              <button type="button" class="mini-btn" disabled={idx === 0} onclick={() => moveItem('watchlist', idx, -1)}>↑</button>
              <button type="button" class="mini-btn" disabled={idx === marketConfig.watchlist.length - 1} onclick={() => moveItem('watchlist', idx, 1)}>↓</button>
              <button type="button" class="mini-btn danger" onclick={() => removeItem('watchlist', item.symbol)}>✕</button>
            </div>
          </div>
        {/each}
      </div>

      <div class="group-label">此小工具外觀（可獨立覆寫）</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">覆寫共用外觀設定</span>
            <span class="row-sub">
              {marketConfig.overrides.enabled
                ? '目前使用看盤小工具獨立主題與配色'
                : '關閉時自動跟隨「共用總設定」'}
            </span>
          </div>
          <span class="ios-switch" class:on={marketConfig.overrides.enabled}>
            <input
              type="checkbox"
              checked={marketConfig.overrides.enabled}
              onchange={(e) => toggleOverrides(e.currentTarget.checked)}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>

      {#if marketConfig.overrides.enabled}
        <AppearanceControls
          values={effectiveAppearance}
          hoverFadeScope={globalSettings.hoverFadeScope ?? 'single'}
          onChange={updateOverrideFields}
          onChangeHoverFadeScope={handleChangeHoverFadeScope}
          compact={true}
        />
      {/if}
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 40;
    background: var(--surface-elevated);
    display: flex;
    flex-direction: column;
  }

  .sheet-card {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 13px 8px;
    border-bottom: 1px solid var(--border-inner);
    cursor: grab;
    flex-shrink: 0;
  }

  .done-btn {
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 4px 12px;
    cursor: pointer;
  }

  .settings-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 10px 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .settings-scroll > :global(*) {
    flex-shrink: 0;
  }

  .global-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 11px;
    text-align: left;
    cursor: pointer;
    font-family: inherit;
    color: inherit;
  }

  .global-banner:hover {
    background: var(--surface-hover);
  }

  .banner-arrow {
    color: var(--accent-primary);
    font-weight: 700;
  }

  .group-label {
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 2px 2px 0;
  }

  .quick-launch-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  .quick-launch-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 6px 8px;
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .quick-launch-btn.on {
    border-color: var(--accent-primary);
    color: var(--text-primary);
    background: var(--accent-soft);
  }

  .q-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-muted);
  }

  .quick-launch-btn.on .q-dot {
    background: var(--accent-primary);
  }

  .settings-group {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .seg-row,
  .switch-row,
  .manage-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-inner);
  }

  .seg-row:last-child,
  .switch-row:last-child,
  .manage-row:last-child {
    border-bottom: none;
  }

  .seg-row.stacked {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }

  .switch-row {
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

  .seg-pills {
    display: grid;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .seg-pills.three {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .seg-pills.four {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .seg-pills.five {
    grid-template-columns: repeat(5, minmax(0, 1fr));
  }

  .seg-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
  }

  .seg-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .ma-chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }

  .ma-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    cursor: pointer;
  }

  .ma-chip.active {
    border-color: var(--accent-primary);
    background: var(--accent-soft);
    color: var(--text-primary);
  }

  .ma-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }

  .manage-btns {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .mini-btn {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    border-radius: 6px;
    width: 24px;
    height: 22px;
    font-size: 11px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .mini-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .mini-btn.danger:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.24));
    color: var(--close-hover-fg, #fca5a5);
  }

  .ios-switch {
    position: relative;
    width: 36px;
    height: 20px;
    flex-shrink: 0;
    border-radius: 999px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    transition: background 180ms ease;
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
    transition: transform 180ms ease;
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }
</style>
