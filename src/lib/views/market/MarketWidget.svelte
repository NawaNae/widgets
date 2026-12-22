<script lang="ts">
  import { onMount } from 'svelte';
  import {
    createHoverZoneReporter,
    type HoverZoneReporter,
  } from '../../controllers/hoverFade';
  import {
    applyWindowAppearance,
    createCoalescedSaver,
    getMarketOverview,
    getSuiteConfig,
    getTickerChart,
    getVisibleWidgets,
    handleDragRegionMouseDown,
    hideToTray,
    isTauriRuntime,
    listenSuiteEvents,
    openSettingsCenter,
    openTickerWindow,
    saveMarketConfig,
    setWidgetAlwaysOnTop,
    setWidgetVisible,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import {
    ALL_MA_PERIODS,
    TIMEFRAME_OPTIONS,
    formatSignedPercent,
    formatSignedPoints,
    formatVolumeCompact,
    getQuoteTone,
    shortTickerCode,
    type ChartTimeframe,
    type MarketOverviewBundle,
    type MarketWidgetConfig,
    type QuoteSnapshot,
    type TickerChartBundle,
    type WatchlistItem,
  } from '../../models/market';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';
  import HoverDragButton from '../shared/HoverDragButton.svelte';
  import AnimatedPrice from './AnimatedPrice.svelte';
  import IndexStrip from './IndexStrip.svelte';
  import MarketSettingsSheet from './MarketSettingsSheet.svelte';
  import StockChartCanvas from './StockChartCanvas.svelte';
  import TickerSearchModal from './TickerSearchModal.svelte';
  import WatchlistRow from './WatchlistRow.svelte';

  type FilterTab = 'all' | 'tw' | 'us' | 'index';

  const BASE_WIDTH = 380;

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });

  let overview = $state<MarketOverviewBundle | null>(null);
  let loadingOverview = $state(true);
  let overviewError = $state<string | null>(null);

  let activeFilter = $state<FilterTab>('all');
  let selectedQuote = $state<QuoteSnapshot | null>(null);
  let activeTimeframe = $state<ChartTimeframe>('intraday');
  let chartBundle = $state<TickerChartBundle | null>(null);
  let loadingChart = $state(false);
  let chartError = $state<string | null>(null);

  let showSearch = $state(false);
  let showSettings = $state(false);
  let isHovering = $state(false);
  let hoverFaded = $state(false);
  let hoverFadeDirect = $state(false);
  let visibleWidgets = $state<string[]>(['market']);

  let rootEl = $state<HTMLElement | null>(null);
  let shellEl = $state<HTMLElement | null>(null);
  let viewportWidth = $state(BASE_WIDTH);
  let hoverReporter: HoverZoneReporter | null = null;

  const inBrowserPreview = !isTauriRuntime();
  const market = $derived(suiteConfig.market);
  const appearance = $derived(resolveAppearance(suiteConfig.global, suiteConfig.market.overrides));
  const isModalOpen = $derived(showSearch || showSettings);
  const isWideDashboard = $derived(viewportWidth >= 610);

  const effectiveUiScale = $derived(() => {
    const target = appearance.widgetScale;
    if (!isTauriRuntime() || isWideDashboard) return target;
    const fitWidthScale = viewportWidth / BASE_WIDTH;
    return Math.max(0.75, Math.min(1.25, Math.min(target, fitWidthScale)));
  });

  const rootStyle = $derived(buildAppearanceRootStyle(appearance, effectState));
  const themeKey = $derived(
    `${appearance.theme}:${appearance.glassBgColor ?? ''}:${appearance.accentPrimary ?? ''}:${market.colorScheme}`,
  );

  const marketSaver = createCoalescedSaver(
    saveMarketConfig,
    (st) => {
      effectState = st;
    },
    110,
  );

  const filteredWatchlist = $derived.by(() => {
    const all = overview?.watchlist ?? [];
    if (activeFilter === 'tw') return all.filter((q) => q.region === 'TW');
    if (activeFilter === 'us') return all.filter((q) => q.region === 'US');
    if (activeFilter === 'index') return overview?.indices ?? [];
    return all;
  });

  const marketStatusPill = $derived.by(() => {
    if (!overview) return { label: '連線中', live: false };
    if (overview.twMarketOpen && overview.usMarketOpen) return { label: '台美盤中', live: true };
    if (overview.twMarketOpen) return { label: '台股開盤', live: true };
    if (overview.usMarketOpen) return { label: '美股盤中', live: true };
    return { label: '休市', live: false };
  });

  // In wide two-column mode, automatically keep one ticker selected on the right pane
  $effect(() => {
    if (isWideDashboard && !selectedQuote && overview) {
      const first = overview.watchlist[0] ?? overview.indices[0] ?? null;
      if (first) {
        void selectTickerForChart(first);
      }
    }
  });

  $effect(() => {
    const paused = isModalOpen;
    void appearance.hoverFadeEnabled;
    void market.interactiveChartInHoverFade;
    void hoverFaded;
    void activeFilter;
    void selectedQuote;
    void chartBundle;
    void isWideDashboard;
    hoverReporter?.sync(paused);
    if (!appearance.hoverFadeEnabled) {
      hoverFaded = false;
      hoverFadeDirect = false;
    }
  });

  function updateMarketConfig(patch: Partial<MarketWidgetConfig>, immediate = false) {
    const next: MarketWidgetConfig = { ...suiteConfig.market, ...patch };
    suiteConfig = { ...suiteConfig, market: next };
    marketSaver.schedule(next, immediate);
  }

  async function refreshOverview(force = false) {
    loadingOverview = true;
    overviewError = null;
    try {
      const data = await getMarketOverview(force);
      overview = data;
      // Keep selected quote price in sync
      if (selectedQuote) {
        const refreshed = [...data.indices, ...data.watchlist].find(
          (q) => q.symbol === selectedQuote?.symbol,
        );
        if (refreshed) selectedQuote = refreshed;
      }
    } catch (err) {
      overviewError = err instanceof Error ? err.message : String(err);
    } finally {
      loadingOverview = false;
    }
  }

  async function loadChartFor(quote: QuoteSnapshot, tf: ChartTimeframe, force = false) {
    loadingChart = true;
    chartError = null;
    try {
      const res = await getTickerChart({
        symbol: quote.symbol,
        name: quote.name,
        region: quote.region,
        isIndex: quote.isIndex,
        timeframe: tf,
        forceRefresh: force,
      });
      if (selectedQuote?.symbol === quote.symbol && activeTimeframe === tf) {
        chartBundle = res;
        selectedQuote = res.quote;
      }
    } catch (err) {
      if (selectedQuote?.symbol === quote.symbol) {
        chartError = err instanceof Error ? err.message : String(err);
      }
    } finally {
      loadingChart = false;
    }
  }

  async function selectTickerForChart(quote: QuoteSnapshot) {
    // Clicking the already-expanded ticker in narrow mode collapses it back to compact overview
    if (!isWideDashboard && selectedQuote?.symbol === quote.symbol) {
      selectedQuote = null;
      chartBundle = null;
      return;
    }
    selectedQuote = quote;
    await loadChartFor(quote, activeTimeframe, false);
  }

  async function switchTimeframe(tf: ChartTimeframe) {
    activeTimeframe = tf;
    if (selectedQuote) {
      await loadChartFor(selectedQuote, tf, false);
    }
  }

  function handleToggleMa(period: number) {
    const cur = market.visibleMas ?? [5, 20, 60, 240];
    const next = cur.includes(period)
      ? cur.filter((p) => p !== period)
      : [...cur, period].sort((a, b) => a - b);
    updateMarketConfig({ visibleMas: next });
  }

  function handleAddTicker(item: WatchlistItem, target: 'index' | 'watchlist') {
    const upper = item.symbol.toUpperCase();
    if (target === 'index') {
      if (market.indices.some((i) => i.symbol.toUpperCase() === upper)) return;
      updateMarketConfig({ indices: [...market.indices, { ...item, isIndex: true }] }, true);
    } else {
      if (market.watchlist.some((i) => i.symbol.toUpperCase() === upper)) return;
      updateMarketConfig({ watchlist: [...market.watchlist, item] }, true);
    }
    setTimeout(() => void refreshOverview(true), 120);
  }

  function handlePopoutQuote(q: {
    symbol: string;
    name: string;
    region: QuoteSnapshot['region'];
    isIndex: boolean;
  }) {
    void openTickerWindow({
      symbol: q.symbol,
      name: q.name,
      region: q.region,
      isIndex: q.isIndex,
      compact: false,
    });
  }

  async function handleTogglePin() {
    const nextPin = !appearance.alwaysOnTop;
    await setWidgetAlwaysOnTop('market', nextPin);
    if (suiteConfig.market.overrides.enabled) {
      suiteConfig = {
        ...suiteConfig,
        market: {
          ...suiteConfig.market,
          overrides: { ...suiteConfig.market.overrides, alwaysOnTop: nextPin },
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
    if (e.key === 'Escape') {
      if (showSearch) showSearch = false;
      else if (showSettings) showSettings = false;
      else if (!isWideDashboard && selectedQuote) {
        selectedQuote = null;
        chartBundle = null;
      }
    }
  }

  onMount(() => {
    let cleanupEvents: (() => void) | undefined;
    let pollTimer: ReturnType<typeof setInterval> | undefined;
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
      activeTimeframe = suiteConfig.market.defaultTimeframe ?? 'intraday';
      visibleWidgets = await getVisibleWidgets();
      effectState = await applyWindowAppearance('market');
      hoverReporter?.sync(isModalOpen);
      await refreshOverview(false);

      cleanupEvents = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          const prevApp = appearance;
          if (marketSaver.isBusy()) {
            suiteConfig = { ...updated, market: suiteConfig.market };
            return;
          }
          const prevWatchLen = suiteConfig.market.watchlist.length;
          const prevIdxLen = suiteConfig.market.indices.length;
          suiteConfig = updated;
          const nextApp = resolveAppearance(updated.global, updated.market.overrides);
          if (
            nextApp.theme !== prevApp.theme ||
            nextApp.backdropMode !== prevApp.backdropMode ||
            nextApp.cornerStyle !== prevApp.cornerStyle
          ) {
            void applyWindowAppearance('market').then((st) => {
              effectState = st;
            });
          }
          if (
            updated.market.watchlist.length !== prevWatchLen ||
            updated.market.indices.length !== prevIdxLen
          ) {
            void refreshOverview(false);
          }
          hoverReporter?.sync(isModalOpen);
        },
        onWidgetsVisibilityChanged: (ids) => {
          visibleWidgets = ids;
        },
        onTrayRefresh: () => {
          void refreshOverview(true);
          if (selectedQuote) void loadChartFor(selectedQuote, activeTimeframe, true);
        },
        onHoverFadeChanged: ({ faded, direct }) => {
          hoverFaded = faded;
          hoverFadeDirect = direct;
        },
      });

      let tickCounter = 0;
      pollTimer = setInterval(() => {
        tickCounter += 1;
        const intervalSec = Math.max(15, suiteConfig.market.refreshSeconds || 30);
        const anyOpen = (overview?.twMarketOpen || overview?.usMarketOpen) ?? true;
        const effectiveEvery = anyOpen ? intervalSec : Math.max(180, intervalSec * 4);
        if ((tickCounter * 15) % effectiveEvery === 0) {
          void refreshOverview(false);
          if (selectedQuote && activeTimeframe === 'intraday') {
            void loadChartFor(selectedQuote, 'intraday', false);
          }
        }
      }, 15_000);
    })();

    return () => {
      marketSaver.cancel();
      hoverReporter?.destroy();
      hoverReporter = null;
      ro?.disconnect();
      cleanupEvents?.();
      if (pollTimer) clearInterval(pollTimer);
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
    class:wide-dashboard={isWideDashboard}
    class:controls-visible={isHovering || hoverFadeDirect}
    class:hover-faded={appearance.hoverFadeEnabled && hoverFaded && !isModalOpen}
    class:hover-faded-peer={appearance.hoverFadeEnabled && hoverFaded && !hoverFadeDirect && !isModalOpen}
    style="zoom: {effectiveUiScale()}; {inBrowserPreview ? 'width: 400px; height: 520px;' : ''}"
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

    <!-- Header -->
    <header
      class="market-header glow-scope"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <div class="hdr-left">
        {#if appearance.hoverFadeEnabled}
          <span class="hover-reveal-controls">
            <HoverDragButton compact={true} />
          </span>
        {/if}
        <span class="status-pill" class:live={marketStatusPill.live} data-hover-keep="true">
          <span class="status-dot"></span>
          <span>{marketStatusPill.label}</span>
        </span>
        <div class="filter-pills" role="tablist" aria-label="市場篩選">
          {#each [
            { id: 'all', label: '全部' },
            { id: 'tw', label: '台股' },
            { id: 'us', label: '美股' },
            { id: 'index', label: '指數' },
          ] as tab (tab.id)}
            <button
              type="button"
              role="tab"
              class="f-pill"
              class:active={activeFilter === tab.id}
              aria-selected={activeFilter === tab.id}
              data-hover-keep="true"
              onclick={() => (activeFilter = tab.id as FilterTab)}
            >
              {tab.label}
            </button>
          {/each}
        </div>
      </div>

      <div class="hdr-right hover-reveal-controls">
        <button
          type="button"
          class="icon-btn"
          data-hover-keep="true"
          onclick={() => (showSearch = true)}
          title="新增台美股或指數"
          aria-label="新增標的"
        >
          <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
            <line x1="9" y1="4" x2="9" y2="14" />
            <line x1="4" y1="9" x2="14" y2="9" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn"
          class:active={appearance.alwaysOnTop}
          data-hover-keep="true"
          onclick={() => void handleTogglePin()}
          title={appearance.alwaysOnTop ? '取消視窗置頂' : '視窗置頂 (Always on Top)'}
          aria-label="切換視窗置頂"
        >
          <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={appearance.alwaysOnTop ? 'currentColor' : 'none'} />
            <line x1="9" y1="11.2" x2="9" y2="15.2" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn"
          data-hover-keep="true"
          disabled={loadingOverview}
          onclick={() => {
            void refreshOverview(true);
            if (selectedQuote) void loadChartFor(selectedQuote, activeTimeframe, true);
          }}
          title="立即重新整理報價"
          aria-label="重新整理"
        >
          <svg class:spin={loadingOverview} viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M14.5 9a5.5 5.5 0 1 1-1.4-3.7" />
            <path d="M14.5 3.5v2.6h-2.6" />
          </svg>
        </button>

        <button
          type="button"
          class="icon-btn"
          data-hover-keep="true"
          onclick={() => (showSettings = true)}
          title="台美股看盤設定"
          aria-label="設定"
        >
          <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round">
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
          <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
            <line x1="5" y1="5" x2="13" y2="13" />
            <line x1="13" y1="5" x2="5" y2="13" />
          </svg>
        </button>
      </div>
    </header>

    <!-- Body: Responsive Single Column (Overview + Inline Expand) OR Wide Two-Column Dashboard -->
    <div class="market-body glow-scope" class:two-col={isWideDashboard}>
      <div class="list-pane thin-scroll">
        {#if overviewError && !overview}
          <div class="error-box card-surface">
            <span class="t-sub">無法取得股市報價</span>
            <span class="t-caption">{overviewError}</span>
            <button type="button" class="retry-btn" data-hover-keep="true" onclick={() => void refreshOverview(true)}>
              重新連線
            </button>
          </div>
        {:else if !overview}
          <div class="skeleton-stack">
            <div class="sk-strip"></div>
            <div class="sk-row"></div>
            <div class="sk-row"></div>
            <div class="sk-row"></div>
          </div>
        {:else}
          <!-- Top Bento Index Strip -->
          {#if activeFilter !== 'index' && overview.indices.length > 0}
            <IndexStrip
              indices={overview.indices}
              selectedSymbol={selectedQuote?.symbol ?? null}
              colorScheme={market.colorScheme}
              animatePrice={market.priceChangeAnimation ?? true}
              onSelect={(q) => void selectTickerForChart(q)}
              onPopout={(q) => handlePopoutQuote(q)}
            />
          {/if}

          <!-- Level 2 Inline Focus Chart (in narrow single-column mode) -->
          {#if !isWideDashboard && selectedQuote}
            {@const selTone = getQuoteTone(selectedQuote.change, selectedQuote.region, market.colorScheme)}
            <section class="inline-chart-card card-surface">
              <div class="focus-head">
                <div class="focus-title-col">
                  <div class="focus-name-row">
                    <span class="focus-code t-num">{shortTickerCode(selectedQuote.symbol)}</span>
                    <span class="focus-name">{selectedQuote.name}</span>
                  </div>
                  <div class="focus-price-row tone-{selTone} t-num">
                    <span class="focus-price">
                      <AnimatedPrice
                        price={selectedQuote.price}
                        symbol={selectedQuote.symbol}
                        region={selectedQuote.region}
                        isIndex={selectedQuote.isIndex}
                        colorScheme={market.colorScheme}
                        marketState={selectedQuote.marketState}
                        enabled={market.priceChangeAnimation ?? true}
                      />
                    </span>
                    <span class="focus-chg">
                      {formatSignedPoints(selectedQuote.change, selectedQuote.region, selectedQuote.isIndex)}
                      ({formatSignedPercent(selectedQuote.changePercent)})
                    </span>
                  </div>
                </div>
                <div class="focus-actions">
                  <button
                    type="button"
                    class="mini-tool-btn accent"
                    data-hover-keep="true"
                    onclick={() => selectedQuote && handlePopoutQuote(selectedQuote)}
                    title="開獨立視窗專看此標的"
                  >
                    ↗ 獨立窗
                  </button>
                  <button
                    type="button"
                    class="mini-tool-btn"
                    data-hover-keep="true"
                    onclick={() => {
                      selectedQuote = null;
                      chartBundle = null;
                    }}
                    title="收合圖表"
                    aria-label="收合圖表"
                  >
                    ✕
                  </button>
                </div>
              </div>

              <div class="chart-toolbar">
                <div class="tf-pills">
                  {#each TIMEFRAME_OPTIONS as tf (tf.id)}
                    <button
                      type="button"
                      class="tf-pill"
                      class:active={activeTimeframe === tf.id}
                      data-hover-keep="true"
                      onclick={() => void switchTimeframe(tf.id)}
                    >
                      {tf.short}
                    </button>
                  {/each}
                </div>
                <div class="ind-pills">
                  {#if activeTimeframe === 'intraday'}
                    <button
                      type="button"
                      class="ind-pill"
                      class:active={market.showVwap}
                      data-hover-keep="true"
                      onclick={() => updateMarketConfig({ showVwap: !market.showVwap })}
                    >
                      均價
                    </button>
                  {:else}
                    <button
                      type="button"
                      class="ind-pill"
                      class:active={market.showKd}
                      data-hover-keep="true"
                      onclick={() => updateMarketConfig({ showKd: !market.showKd })}
                    >
                      KD
                    </button>
                    <button
                      type="button"
                      class="ind-pill"
                      class:active={market.showMacd}
                      data-hover-keep="true"
                      onclick={() => updateMarketConfig({ showMacd: !market.showMacd })}
                    >
                      MACD
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="ind-pill"
                    class:active={market.showVolume}
                    data-hover-keep="true"
                    onclick={() => updateMarketConfig({ showVolume: !market.showVolume })}
                  >
                    量
                  </button>
                </div>
              </div>

              {#if activeTimeframe !== 'intraday'}
                <div class="ma-quick-bar">
                  {#each ALL_MA_PERIODS as m (m.period)}
                    {@const on = (market.visibleMas ?? []).includes(m.period)}
                    <button
                      type="button"
                      class="ma-quick-pill t-num"
                      class:active={on}
                      data-hover-keep="true"
                      onclick={() => handleToggleMa(m.period)}
                    >
                      <span class="dot" style:background={m.color}></span>
                      <span>{m.period}</span>
                    </button>
                  {/each}
                </div>
              {/if}

              {#if chartError}
                <div class="chart-err">{chartError}</div>
              {/if}

              <div class="inline-canvas-box">
                <StockChartCanvas
                  bundle={chartBundle}
                  loading={loadingChart}
                  colorScheme={market.colorScheme}
                  visibleMas={market.visibleMas ?? [5, 20, 60, 240]}
                  showVolume={market.showVolume}
                  showKd={market.showKd}
                  showMacd={market.showMacd}
                  showVwap={market.showVwap}
                  keepInteractive={market.interactiveChartInHoverFade ?? true}
                  {themeKey}
                />
              </div>
            </section>
          {/if}

          <!-- Watchlist Rows -->
          <div class="wl-card card-surface">
            {#if filteredWatchlist.length === 0}
              <div class="empty-wl">
                <span>尚無此分類追蹤標的</span>
                <button type="button" class="mini-tool-btn accent" data-hover-keep="true" onclick={() => (showSearch = true)}>
                  + 新增股票
                </button>
              </div>
            {:else}
              {#each filteredWatchlist as q (q.symbol)}
                <WatchlistRow
                  quote={q}
                  selected={selectedQuote?.symbol === q.symbol}
                  colorScheme={market.colorScheme}
                  showPercentChange={market.showPercentChange}
                  animatePrice={market.priceChangeAnimation ?? true}
                  compactRow={isWideDashboard}
                  onSelect={() => void selectTickerForChart(q)}
                  onPopout={() => handlePopoutQuote(q)}
                  onToggleChangeMode={() =>
                    updateMarketConfig({ showPercentChange: !market.showPercentChange })}
                />
              {/each}
            {/if}
          </div>
        {/if}
      </div>

      <!-- Wide Two-Column Right Chart Pane (when window width >= 610px) -->
      {#if isWideDashboard}
        <section class="wide-chart-pane card-surface">
          {#if selectedQuote}
            {@const selTone = getQuoteTone(selectedQuote.change, selectedQuote.region, market.colorScheme)}
            <div class="focus-head">
              <div class="focus-title-col">
                <div class="focus-name-row">
                  <span class="focus-code t-num">{selectedQuote.symbol}</span>
                  <span class="focus-name">{selectedQuote.name}</span>
                  {#if selectedQuote.volume > 0}
                    <span class="vol-tag t-num">量 {formatVolumeCompact(selectedQuote.volume, selectedQuote.region)}</span>
                  {/if}
                </div>
                <div class="focus-price-row tone-{selTone} t-num">
                  <span class="focus-price large">
                    <AnimatedPrice
                      price={selectedQuote.price}
                      symbol={selectedQuote.symbol}
                      region={selectedQuote.region}
                      isIndex={selectedQuote.isIndex}
                      colorScheme={market.colorScheme}
                      marketState={selectedQuote.marketState}
                      enabled={market.priceChangeAnimation ?? true}
                    />
                  </span>
                  <span class="focus-chg">
                    {formatSignedPoints(selectedQuote.change, selectedQuote.region, selectedQuote.isIndex)}
                    ({formatSignedPercent(selectedQuote.changePercent)})
                  </span>
                </div>
              </div>
              <div class="focus-actions">
                <button
                  type="button"
                  class="mini-tool-btn accent"
                  data-hover-keep="true"
                  onclick={() => selectedQuote && handlePopoutQuote(selectedQuote)}
                  title="將此標的彈出為獨立浮動視窗"
                >
                  ↗ 獨立視窗
                </button>
              </div>
            </div>

            <div class="chart-toolbar">
              <div class="tf-pills">
                {#each TIMEFRAME_OPTIONS as tf (tf.id)}
                  <button
                    type="button"
                    class="tf-pill"
                    class:active={activeTimeframe === tf.id}
                    data-hover-keep="true"
                    onclick={() => void switchTimeframe(tf.id)}
                  >
                    {tf.short}
                  </button>
                {/each}
              </div>
              <div class="ind-pills">
                {#if activeTimeframe === 'intraday'}
                  <button
                    type="button"
                    class="ind-pill"
                    class:active={market.showVwap}
                    data-hover-keep="true"
                    onclick={() => updateMarketConfig({ showVwap: !market.showVwap })}
                  >
                    均價線
                  </button>
                {:else}
                  <button
                    type="button"
                    class="ind-pill"
                    class:active={market.showKd}
                    data-hover-keep="true"
                    onclick={() => updateMarketConfig({ showKd: !market.showKd })}
                  >
                    KD
                  </button>
                  <button
                    type="button"
                    class="ind-pill"
                    class:active={market.showMacd}
                    data-hover-keep="true"
                    onclick={() => updateMarketConfig({ showMacd: !market.showMacd })}
                  >
                    MACD
                  </button>
                {/if}
                <button
                  type="button"
                  class="ind-pill"
                  class:active={market.showVolume}
                  data-hover-keep="true"
                  onclick={() => updateMarketConfig({ showVolume: !market.showVolume })}
                >
                  成交量
                </button>
              </div>
            </div>

            {#if activeTimeframe !== 'intraday'}
              <div class="ma-quick-bar">
                {#each ALL_MA_PERIODS as m (m.period)}
                  {@const on = (market.visibleMas ?? []).includes(m.period)}
                  <button
                    type="button"
                    class="ma-quick-pill t-num"
                    class:active={on}
                    data-hover-keep="true"
                    onclick={() => handleToggleMa(m.period)}
                  >
                    <span class="dot" style:background={m.color}></span>
                    <span>{m.label}({m.period})</span>
                  </button>
                {/each}
              </div>
            {/if}

            <div class="wide-canvas-box">
              <StockChartCanvas
                bundle={chartBundle}
                loading={loadingChart}
                colorScheme={market.colorScheme}
                visibleMas={market.visibleMas ?? [5, 20, 60, 240]}
                showVolume={market.showVolume}
                showKd={market.showKd}
                showMacd={market.showMacd}
                showVwap={market.showVwap}
                keepInteractive={market.interactiveChartInHoverFade ?? true}
                {themeKey}
              />
            </div>
          {:else}
            <div class="empty-wl">點選左側任一指數或個股檢視技術線圖</div>
          {/if}
        </section>
      {/if}
    </div>

    <!-- Footer -->
    <footer class="market-footer hover-fade-layer">
      <span class="t-caption t-num">
        {#if overview}
          更新 {overview.updatedAt} · 單擊展開線圖 / 雙擊獨立開窗
        {:else}
          台美股即時看盤
        {/if}
      </span>
      <button
        type="button"
        class="scheme-toggle"
        data-hover-keep="true"
        onclick={() => {
          const order = ['taiwan', 'auto', 'us'] as const;
          const next = order[(order.indexOf(market.colorScheme) + 1) % order.length];
          updateMarketConfig({ colorScheme: next }, true);
        }}
        title="點擊快速切換漲跌顏色習慣"
      >
        {market.colorScheme === 'taiwan'
          ? '紅漲綠跌'
          : market.colorScheme === 'us'
            ? '綠漲紅跌'
            : '自動紅綠'}
      </button>
    </footer>

    {#if showSearch}
      <TickerSearchModal
        existingIndices={market.indices}
        existingWatchlist={market.watchlist}
        onAddTicker={handleAddTicker}
        onPopoutTicker={(item) => handlePopoutQuote(item)}
        onClose={() => (showSearch = false)}
      />
    {/if}

    {#if showSettings}
      <MarketSettingsSheet
        globalSettings={suiteConfig.global}
        marketConfig={market}
        {visibleWidgets}
        onUpdateMarket={(patch) => updateMarketConfig(patch)}
        onOpenGlobalCenter={() => void openSettingsCenter()}
        onSetWidgetVisible={(id, vis) => void handleSetWidgetVisible(id, vis)}
        onClose={() => (showSettings = false)}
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

  .market-header {
    position: relative;
    z-index: 15;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 8px 10px 5px;
    cursor: grab;
    flex-shrink: 0;
  }

  .hdr-left,
  .hdr-right {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
    font-size: 10px;
    font-weight: 650;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .status-pill.live {
    color: var(--status-good);
    border-color: color-mix(in srgb, var(--status-good) 38%, transparent);
    background: color-mix(in srgb, var(--status-good) 12%, transparent);
  }

  .status-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: currentColor;
  }

  .filter-pills {
    display: inline-flex;
    align-items: center;
    gap: 1px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .f-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
    transition: background 120ms ease, color 120ms ease;
  }

  .f-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .market-body {
    position: relative;
    z-index: 2;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 2px 10px 4px;
    gap: 7px;
  }

  .market-body.two-col {
    flex-direction: row;
    gap: 8px;
  }

  .list-pane {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .two-col .list-pane {
    flex: 0 0 246px;
    max-width: 246px;
  }

  .list-pane > :global(*) {
    flex-shrink: 0;
  }

  .wl-card {
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .inline-chart-card {
    padding: 8px 9px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wide-chart-pane {
    flex: 1;
    min-width: 0;
    min-height: 0;
    padding: 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .focus-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
    flex-shrink: 0;
  }

  .focus-title-col {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .focus-name-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .focus-code {
    font-family: var(--font-mono);
    font-size: var(--fs-sub);
    font-weight: 700;
    color: var(--accent-primary);
  }

  .focus-name {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .vol-tag {
    font-size: 10px;
    color: var(--text-muted);
    background: var(--surface-pill);
    padding: 1px 6px;
    border-radius: 5px;
  }

  .focus-price-row {
    display: flex;
    align-items: baseline;
    gap: 7px;
    font-family: var(--font-mono);
  }

  .focus-price {
    font-size: 1.05rem;
    font-weight: 700;
    color: var(--text-primary);
  }

  .focus-price.large {
    font-size: 1.28rem;
  }

  .focus-chg {
    font-size: var(--fs-caption);
    font-weight: 650;
  }

  .tone-red .focus-chg {
    color: var(--market-red);
  }

  .tone-green .focus-chg {
    color: var(--market-green);
  }

  .tone-flat .focus-chg {
    color: var(--text-muted);
  }

  .focus-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .mini-tool-btn {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    white-space: nowrap;
  }

  .mini-tool-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .mini-tool-btn.accent {
    border-color: color-mix(in srgb, var(--accent-primary) 42%, transparent);
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .chart-toolbar {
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
    font-size: 10px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
  }

  .tf-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .ind-pill.active {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .ma-quick-bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    flex-shrink: 0;
  }

  .ma-quick-pill {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 6px;
    border-radius: 5px;
    border: 1px solid var(--border-inner);
    background: transparent;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 9.5px;
    font-weight: 600;
    cursor: pointer;
    opacity: 0.6;
  }

  .ma-quick-pill.active {
    opacity: 1;
    background: var(--surface-pill);
    color: var(--text-primary);
  }

  .ma-quick-pill .dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
  }

  .inline-canvas-box {
    height: 224px;
    width: 100%;
    flex-shrink: 0;
  }

  .wide-canvas-box {
    flex: 1;
    min-height: 210px;
    width: 100%;
  }

  .chart-err {
    font-size: var(--fs-micro);
    color: var(--alert-red-fg);
    padding: 3px 6px;
    border-radius: 6px;
    background: var(--alert-red-bg);
  }

  .market-footer {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 11px 7px;
    flex-shrink: 0;
  }

  .scheme-toggle {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    cursor: pointer;
  }

  .scheme-toggle:hover {
    color: var(--accent-primary);
    border-color: var(--accent-primary);
  }

  .error-box,
  .empty-wl {
    padding: 18px 12px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 7px;
    text-align: center;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }

  .retry-btn {
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 5px 12px;
    cursor: pointer;
  }

  .skeleton-stack {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .sk-strip {
    height: 60px;
    border-radius: var(--radius-card);
    background: var(--surface-card);
  }

  .sk-row {
    height: 40px;
    border-radius: var(--radius-card);
    background: var(--surface-card);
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
