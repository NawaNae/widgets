<script lang="ts">
  import { onMount } from 'svelte';
  import {
    createHoverZoneReporter,
    type HoverZoneReporter,
  } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    closeCurrentWindow,
    getSuiteConfig,
    getTickerChart,
    handleDragRegionMouseDown,
    isTauriRuntime,
    listenSuiteEvents,
    resizeWidgetWindow,
    setTickerWindowPinned,
    setWidgetAlwaysOnTop,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    ALL_MA_PERIODS,
    TIMEFRAME_OPTIONS,
    formatQuotePrice,
    formatSignedPercent,
    formatSignedPoints,
    formatVolumeCompact,
    getQuoteTone,
    shortTickerCode,
    type ChartTimeframe,
    type MarketRegion,
    type TickerChartBundle,
  } from '../../models/market';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import HoverDragButton from '../shared/HoverDragButton.svelte';
  import AnimatedPrice from './AnimatedPrice.svelte';
  import StockChartCanvas from './StockChartCanvas.svelte';

  const params =
    typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : new URLSearchParams();
  const symbol = params.get('symbol') || '2330.TW';
  const initialName = params.get('name') || symbol;
  const region = ((params.get('region') || 'TW').toUpperCase() as MarketRegion) || 'TW';
  const isIndex = params.get('isIndex') === '1';

  let compactMode = $state(params.get('compact') === '1');
  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  let timeframe = $state<ChartTimeframe>('intraday');
  let localMas = $state<number[]>([5, 20, 60, 240]);
  let showVolume = $state(true);
  let showKd = $state(true);
  let showMacd = $state(false);
  let showVwap = $state(true);
  let localAlwaysOnTop = $state(false);

  let bundle = $state<TickerChartBundle | null>(null);
  let loading = $state(true);
  let errorMsg = $state<string | null>(null);

  let isHovering = $state(false);
  let hoverFaded = $state(false);
  let hoverFadeDirect = $state(false);
  let shellEl = $state<HTMLElement | null>(null);
  let hoverReporter: HoverZoneReporter | null = null;

  const inBrowserPreview = !isTauriRuntime();
  const market = $derived(suiteConfig.market);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.market.overrides));
  const effectiveHoverFade = $derived(
    appearance.hoverFadeEnabled && (market.tickerWindowHoverFade ?? false),
  );
  const rootStyle = $derived(buildAppearanceRootStyle(appearance, effectState));
  const themeKey = $derived(
    `${appearance.theme}:${appearance.glassBgColor ?? ''}:${appearance.accentPrimary ?? ''}:${market.colorScheme}`,
  );

  const displayName = $derived(bundle?.quote.name || initialName);
  const isMarketOpen = $derived(bundle?.quote.marketState === 'REGULAR');
  const isPinnedToStartup = $derived(
    (market.pinnedTickers ?? []).some((p) => p.symbol.toUpperCase() === symbol.toUpperCase()),
  );
  const quoteTone = $derived(
    bundle
      ? getQuoteTone(bundle.quote.change, bundle.quote.region, market.colorScheme)
      : 'flat',
  );

  $effect(() => {
    void effectiveHoverFade;
    void market.interactiveChartInHoverFade;
    void hoverFaded;
    void compactMode;
    void bundle;
    hoverReporter?.sync(!effectiveHoverFade);
    if (!effectiveHoverFade) {
      hoverFaded = false;
      hoverFadeDirect = false;
    }
  });

  async function loadData(tf = timeframe, force = false) {
    loading = true;
    errorMsg = null;
    try {
      bundle = await getTickerChart({
        symbol,
        name: initialName,
        region,
        isIndex,
        timeframe: tf,
        forceRefresh: force,
      });
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function toggleCompactMode() {
    compactMode = !compactMode;
    const scale = appearance.widgetScale;
    if (compactMode) {
      void resizeWidgetWindow(292 * scale, 186 * scale);
    } else {
      void resizeWidgetWindow(580 * scale, 468 * scale);
    }
    if (isPinnedToStartup) {
      await setTickerWindowPinned(
        { symbol, name: displayName, region, isIndex, compact: compactMode },
        true,
      );
    }
  }

  async function handleToggleStartupPin() {
    const nextPinned = !isPinnedToStartup;
    const updated = await setTickerWindowPinned(
      { symbol, name: displayName, region, isIndex, compact: compactMode },
      nextPinned,
    );
    suiteConfig = {
      ...suiteConfig,
      market: { ...suiteConfig.market, pinnedTickers: updated },
    };
  }

  async function handleToggleAlwaysOnTop() {
    localAlwaysOnTop = !localAlwaysOnTop;
    await setWidgetAlwaysOnTop('ticker', localAlwaysOnTop);
  }

  function toggleMa(period: number) {
    localMas = localMas.includes(period)
      ? localMas.filter((p) => p !== period)
      : [...localMas, period].sort((a, b) => a - b);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === '1') {
      timeframe = 'intraday';
      void loadData('intraday');
    } else if (e.key === '2') {
      timeframe = 'd1';
      void loadData('d1');
    } else if (e.key === '3') {
      timeframe = 'w1';
      void loadData('w1');
    } else if (e.key === '4') {
      timeframe = 'mo1';
      void loadData('mo1');
    }
  }

  onMount(() => {
    let cleanup: (() => void) | undefined;
    let timer: ReturnType<typeof setInterval> | undefined;

    hoverReporter = createHoverZoneReporter(
      () => shellEl,
      () => false,
    );

    (async () => {
      suiteConfig = await getSuiteConfig();
      localMas = [...(suiteConfig.market.visibleMas ?? [5, 20, 60, 240])];
      showVolume = suiteConfig.market.showVolume ?? true;
      showKd = suiteConfig.market.showKd ?? true;
      showMacd = suiteConfig.market.showMacd ?? false;
      showVwap = suiteConfig.market.showVwap ?? true;
      timeframe = compactMode ? 'intraday' : (suiteConfig.market.defaultTimeframe ?? 'd1');
      localAlwaysOnTop = resolveAppearance(suiteConfig.global, suiteConfig.market.overrides).alwaysOnTop;
      effectState = await applyWindowAppearance('ticker');
      await loadData(timeframe, false);

      cleanup = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevApp = appearance;
          suiteConfig = updated;
          const nextApp = resolveAppearance(updated.global, updated.market.overrides);
          if (
            nextApp.theme !== prevApp.theme ||
            nextApp.backdropMode !== prevApp.backdropMode ||
            nextApp.cornerStyle !== prevApp.cornerStyle
          ) {
            void applyWindowAppearance('ticker').then((st) => {
              effectState = st;
            });
          }
        },
        onTrayRefresh: () => void loadData(timeframe, true),
        onHoverFadeChanged: ({ faded, direct }) => {
          hoverFaded = faded;
          hoverFadeDirect = direct;
        },
      });

      timer = setInterval(() => {
        if (timeframe === 'intraday') {
          void loadData('intraday', false);
        }
      }, Math.max(20, suiteConfig.market.refreshSeconds || 30) * 1000);
    })();

    return () => {
      hoverReporter?.destroy();
      hoverReporter = null;
      cleanup?.();
      if (timer) clearInterval(timer);
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<main
  class="widget-root theme-{appearance.theme}"
  class:backdrop-transparent-glow={appearance.backdropMode === 'transparent-glow'}
  class:browser-stage={inBrowserPreview}
  style={rootStyle}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={shellEl}
    class="widget-shell"
    class:compact={compactMode}
    class:controls-visible={isHovering || hoverFadeDirect}
    class:hover-faded={effectiveHoverFade && hoverFaded}
    class:hover-faded-peer={effectiveHoverFade && hoverFaded && !hoverFadeDirect}
    style={inBrowserPreview ? (compactMode ? 'width: 292px; height: 186px;' : 'width: 580px; height: 468px;') : undefined}
    onmouseenter={() => (isHovering = true)}
    onmouseleave={() => (isHovering = false)}
  >
    <div class="sheen-layer" aria-hidden="true"></div>

    <header
      class="tk-header glow-scope"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <div class="tk-title">
        {#if effectiveHoverFade}
          <span class="hover-reveal-controls">
            <HoverDragButton compact={true} />
          </span>
        {/if}
        <span class="tk-code t-num">{shortTickerCode(symbol)}</span>
        <span class="tk-name">{displayName}</span>
        {#if isMarketOpen}
          <span class="tk-live-dot" title="盤中交易中" aria-label="盤中交易中"></span>
        {/if}
        {#if !compactMode}
          <span class="tk-region">{region}</span>
        {/if}
      </div>

      <div class="tk-controls hover-reveal-controls">
        <button
          type="button"
          class="pill-btn"
          class:active={compactMode}
          data-hover-keep="true"
          onclick={() => void toggleCompactMode()}
          title={compactMode ? '展開完整技術分析視窗' : '切換為迷你盯盤卡'}
        >
          {compactMode ? '完整圖' : '迷你卡'}
        </button>

        <button
          type="button"
          class="pill-btn"
          class:active={isPinnedToStartup}
          data-hover-keep="true"
          onclick={() => void handleToggleStartupPin()}
          title={isPinnedToStartup ? '取消開機自動還原此獨立視窗' : '記憶此獨立視窗，下次啟動自動還原'}
        >
          {isPinnedToStartup ? '已記憶' : '記憶'}
        </button>

        <button
          type="button"
          class="icon-btn"
          class:active={localAlwaysOnTop}
          data-hover-keep="true"
          onclick={() => void handleToggleAlwaysOnTop()}
          title={localAlwaysOnTop ? '取消置頂' : '此視窗置頂'}
          aria-label="置頂"
        >
          <svg viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={localAlwaysOnTop ? 'currentColor' : 'none'} />
            <line x1="9" y1="11.2" x2="9" y2="15.2" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn"
          data-hover-keep="true"
          disabled={loading}
          onclick={() => void loadData(timeframe, true)}
          title="立即更新"
          aria-label="重新整理"
        >
          <svg class:spin={loading} viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M14.5 9a5.5 5.5 0 1 1-1.4-3.7" />
            <path d="M14.5 3.5v2.6h-2.6" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn close-btn"
          data-hover-keep="true"
          onclick={() => void closeCurrentWindow()}
          title="關閉獨立視窗"
          aria-label="關閉視窗"
        >
          <svg viewBox="0 0 18 18" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
            <line x1="5" y1="5" x2="13" y2="13" />
            <line x1="13" y1="5" x2="5" y2="13" />
          </svg>
        </button>
      </div>
    </header>

    <div class="tk-body glow-scope">
      {#if bundle}
        <div class="quote-hero tone-{quoteTone}">
          <div class="price-group t-num">
            <span class="hero-price">
              <AnimatedPrice
                price={bundle.quote.price}
                symbol={bundle.quote.symbol}
                region={bundle.quote.region}
                isIndex={bundle.quote.isIndex}
                colorScheme={market.colorScheme}
                marketState={bundle.quote.marketState}
                enabled={market.priceChangeAnimation ?? true}
              />
            </span>
            <span class="hero-chg">
              {formatSignedPoints(bundle.quote.change, bundle.quote.region, bundle.quote.isIndex)}
              ({formatSignedPercent(bundle.quote.changePercent)})
            </span>
          </div>

          {#if !compactMode}
            <div class="quote-stats t-num">
              {#if bundle.quote.open}
                <span>開 {formatQuotePrice(bundle.quote.open, bundle.quote.region, bundle.quote.isIndex)}</span>
              {/if}
              {#if bundle.quote.dayHigh}
                <span>高 {formatQuotePrice(bundle.quote.dayHigh, bundle.quote.region, bundle.quote.isIndex)}</span>
              {/if}
              {#if bundle.quote.dayLow}
                <span>低 {formatQuotePrice(bundle.quote.dayLow, bundle.quote.region, bundle.quote.isIndex)}</span>
              {/if}
              {#if bundle.quote.volume > 0}
                <span>量 {formatVolumeCompact(bundle.quote.volume, bundle.quote.region)}</span>
              {/if}
            </div>
          {/if}
        </div>
      {/if}

      {#if !compactMode}
        <div class="tk-toolbar">
          <div class="tf-pills">
            {#each TIMEFRAME_OPTIONS as tf (tf.id)}
              <button
                type="button"
                class="tf-pill"
                class:active={timeframe === tf.id}
                data-hover-keep="true"
                onclick={() => {
                  timeframe = tf.id;
                  void loadData(tf.id);
                }}
              >
                {tf.short}
              </button>
            {/each}
          </div>

          <div class="ind-pills">
            {#if timeframe === 'intraday'}
              <button
                type="button"
                class="ind-pill"
                class:active={showVwap}
                data-hover-keep="true"
                onclick={() => (showVwap = !showVwap)}
              >
                均價線
              </button>
            {:else}
              <button
                type="button"
                class="ind-pill"
                class:active={showKd}
                data-hover-keep="true"
                onclick={() => (showKd = !showKd)}
              >
                KD
              </button>
              <button
                type="button"
                class="ind-pill"
                class:active={showMacd}
                data-hover-keep="true"
                onclick={() => (showMacd = !showMacd)}
              >
                MACD
              </button>
            {/if}
            <button
              type="button"
              class="ind-pill"
              class:active={showVolume}
              data-hover-keep="true"
              onclick={() => (showVolume = !showVolume)}
            >
              量
            </button>
          </div>
        </div>

        {#if timeframe !== 'intraday'}
          <div class="ma-bar">
            {#each ALL_MA_PERIODS as m (m.period)}
              <button
                type="button"
                class="ma-btn t-num"
                class:active={localMas.includes(m.period)}
                data-hover-keep="true"
                onclick={() => toggleMa(m.period)}
              >
                <span class="dot" style:background={m.color}></span>
                <span>{m.label}({m.period})</span>
              </button>
            {/each}
          </div>
        {/if}
      {/if}

      {#if errorMsg}
        <div class="err-banner">{errorMsg}</div>
      {/if}

      <div class="tk-chart-area">
        <StockChartCanvas
          {bundle}
          {loading}
          colorScheme={market.colorScheme}
          visibleMas={localMas}
          {showVolume}
          {showKd}
          {showMacd}
          {showVwap}
          compact={compactMode}
          keepInteractive={market.interactiveChartInHoverFade ?? true}
          {themeKey}
        />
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
    background: #0f172a;
    padding: 20px;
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

  .tk-header {
    position: relative;
    z-index: 10;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 7px 10px 4px;
    cursor: grab;
    flex-shrink: 0;
  }

  .tk-title,
  .tk-controls {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .tk-code {
    font-family: var(--font-mono);
    font-size: var(--fs-sub);
    font-weight: 750;
    color: var(--accent-primary);
    flex-shrink: 0;
  }

  .tk-name {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tk-live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
    background: var(--status-good);
    box-shadow: 0 0 7px var(--status-good);
    animation: live-dot-pulse 2.2s ease-in-out infinite;
  }

  @keyframes live-dot-pulse {
    0%,
    100% {
      opacity: 1;
      box-shadow: 0 0 6px var(--status-good);
    }
    50% {
      opacity: 0.48;
      box-shadow: 0 0 2px var(--status-good);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .tk-live-dot {
      animation: none;
    }
  }

  .compact .tk-header {
    gap: 0;
  }

  .compact .tk-title {
    flex: 1 1 auto;
    min-width: 0;
  }

  .compact .tk-title > .hover-reveal-controls {
    flex: 0 0 auto;
    max-width: 0;
    overflow: hidden;
    transition: opacity 170ms ease, max-width 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .compact.controls-visible .tk-title > .hover-reveal-controls,
  .compact:hover .tk-title > .hover-reveal-controls,
  .compact:has(:focus-visible) .tk-title > .hover-reveal-controls {
    max-width: 30px;
  }

  .compact .tk-controls {
    flex: 0 0 auto;
    max-width: 0;
    overflow: hidden;
    margin-left: 0;
    gap: 4px;
    transition:
      opacity 170ms ease,
      max-width 200ms cubic-bezier(0.22, 1, 0.36, 1),
      margin-left 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .compact:not(.controls-visible):not(:hover):not(:has(:focus-visible)) .tk-controls {
    opacity: 0;
    pointer-events: none;
  }

  .compact.controls-visible .tk-controls,
  .compact:hover .tk-controls,
  .compact:has(:focus-visible) .tk-controls {
    max-width: 230px;
    margin-left: 6px;
  }

  .tk-region {
    font-size: 9.5px;
    font-weight: 700;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--surface-pill);
    color: var(--text-muted);
  }

  .pill-btn {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    white-space: nowrap;
  }

  .pill-btn.active {
    border-color: var(--accent-primary);
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .tk-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 2px 11px 9px;
  }

  .quote-hero {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 10px;
    flex-shrink: 0;
  }

  .price-group {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-family: var(--font-mono);
  }

  .hero-price {
    font-size: 1.42rem;
    font-weight: 750;
    color: var(--text-primary);
    line-height: 1.1;
  }

  .compact .hero-price {
    font-size: 1.24rem;
  }

  .hero-chg {
    font-size: var(--fs-caption);
    font-weight: 700;
  }

  .tone-red .hero-chg {
    color: var(--market-red);
  }

  .tone-green .hero-chg {
    color: var(--market-green);
  }

  .tone-flat .hero-chg {
    color: var(--text-muted);
  }

  .quote-stats {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .tk-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }

  .tf-pills,
  .ind-pills {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .tf-pill,
  .ind-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
  }

  .tf-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .ind-pill.active {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .ma-bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    flex-shrink: 0;
  }

  .ma-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 5px;
    border: 1px solid var(--border-inner);
    background: transparent;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 600;
    cursor: pointer;
    opacity: 0.58;
  }

  .ma-btn.active {
    opacity: 1;
    background: var(--surface-pill);
    color: var(--text-primary);
  }

  .ma-btn .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  .err-banner {
    font-size: var(--fs-micro);
    color: var(--alert-red-fg);
    background: var(--alert-red-bg);
    padding: 4px 8px;
    border-radius: 6px;
    flex-shrink: 0;
  }

  .tk-chart-area {
    flex: 1;
    min-height: 76px;
    width: 100%;
  }

  .close-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.24));
    color: var(--close-hover-fg, #fca5a5);
  }

  .spin {
    animation: spin 850ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
