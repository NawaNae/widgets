<script lang="ts">
  import {
    formatSignedPercent,
    formatSignedPoints,
    getQuoteTone,
    shortTickerCode,
    type MarketColorScheme,
    type QuoteSnapshot,
  } from '../../models/market';
  import AnimatedPrice from './AnimatedPrice.svelte';

  interface Props {
    quote: QuoteSnapshot;
    selected: boolean;
    colorScheme: MarketColorScheme;
    showPercentChange: boolean;
    animatePrice?: boolean;
    compactRow?: boolean;
    onSelect: () => void;
    onPopout: () => void;
    onToggleChangeMode: () => void;
  }

  let {
    quote,
    selected,
    colorScheme,
    showPercentChange,
    animatePrice = true,
    compactRow = false,
    onSelect,
    onPopout,
    onToggleChangeMode,
  }: Props = $props();

  const tone = $derived(getQuoteTone(quote.change, quote.region, colorScheme));
  const code = $derived(shortTickerCode(quote.symbol));

  const sparkSvg = $derived.by(() => {
    const pts = quote.sparkline;
    if (!pts || pts.length < 2) return null;
    const ref = quote.previousClose > 0 ? quote.previousClose : pts[0];
    const min = Math.min(...pts, ref);
    const max = Math.max(...pts, ref);
    const span = Math.max(max - min, 1e-6);
    const w = 58;
    const h = 22;
    const yOf = (v: number) => h - 2.5 - ((v - min) / span) * (h - 5);
    const d = pts
      .map((v, i) => {
        const x = (i / (pts.length - 1)) * w;
        return `${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${yOf(v).toFixed(1)}`;
      })
      .join(' ');
    const refY = yOf(ref);
    return { w, h, d, refY };
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="wl-row tone-{tone}"
  class:selected
  class:compact-row={compactRow}
  data-hover-keep="true"
  onclick={onSelect}
  ondblclick={onPopout}
  onkeydown={(e) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onSelect();
    }
  }}
  role="button"
  tabindex="0"
  title="{quote.name} ({quote.symbol}) · 單擊展開線圖、雙擊開獨立視窗"
>
  <div class="wl-left">
    <div class="wl-sym-line">
      <span class="wl-code t-num">{code}</span>
      <span class="wl-region">{quote.region}</span>
    </div>
    <span class="wl-name">{quote.name}</span>
  </div>

  {#if !compactRow && sparkSvg}
    <div class="wl-spark" aria-hidden="true">
      <svg viewBox="0 0 {sparkSvg.w} {sparkSvg.h}" width={sparkSvg.w} height={sparkSvg.h} fill="none">
        <line
          x1="0"
          y1={sparkSvg.refY}
          x2={sparkSvg.w}
          y2={sparkSvg.refY}
          stroke="var(--border-outer)"
          stroke-width="0.9"
          stroke-dasharray="2.5 2"
        />
        <path
          d={sparkSvg.d}
          stroke="currentColor"
          stroke-width="1.55"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
    </div>
  {/if}

  <div class="wl-right">
    <span class="wl-price t-num">
      <AnimatedPrice
        price={quote.price}
        symbol={quote.symbol}
        region={quote.region}
        isIndex={quote.isIndex}
        {colorScheme}
        marketState={quote.marketState}
        enabled={animatePrice}
      />
    </span>
    <button
      type="button"
      class="chg-pill t-num"
      onclick={(e) => {
        e.stopPropagation();
        onToggleChangeMode();
      }}
      title="點擊切換 漲跌幅 % / 漲跌點數"
    >
      {showPercentChange
        ? formatSignedPercent(quote.changePercent)
        : formatSignedPoints(quote.change, quote.region, quote.isIndex)}
    </button>
    <button
      type="button"
      class="pop-btn"
      onclick={(e) => {
        e.stopPropagation();
        onPopout();
      }}
      title="獨立視窗檢視 {quote.name}"
      aria-label="獨立視窗檢視 {quote.name}"
    >
      ↗
    </button>
  </div>
</div>

<style>
  .wl-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: calc(var(--radius-card) - 2px);
    border: 1px solid transparent;
    cursor: pointer;
    transition: background 130ms ease, border-color 130ms ease;
    flex-shrink: 0;
  }

  .wl-row:hover {
    background: var(--surface-hover);
  }

  .wl-row.selected {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent-primary) 55%, transparent);
  }

  .wl-left {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }

  .wl-sym-line {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .wl-code {
    font-family: var(--font-mono);
    font-size: var(--fs-sub);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.15;
  }

  .wl-region {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.03em;
    padding: 0 4px;
    border-radius: 4px;
    background: var(--surface-pill);
    color: var(--text-muted);
    line-height: 1.4;
  }

  .wl-name {
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .wl-spark {
    flex-shrink: 0;
    display: flex;
    align-items: center;
  }

  .tone-red .wl-spark {
    color: var(--market-red);
  }

  .tone-green .wl-spark {
    color: var(--market-green);
  }

  .tone-flat .wl-spark {
    color: var(--text-muted);
  }

  .wl-right {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .wl-price {
    font-family: var(--font-mono);
    font-size: var(--fs-sub);
    font-weight: 700;
    color: var(--text-primary);
    min-width: 54px;
    text-align: right;
  }

  .chg-pill {
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 6px;
    min-width: 60px;
    text-align: right;
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 700;
    cursor: pointer;
    transition: filter 120ms ease;
  }

  .chg-pill:hover {
    filter: brightness(1.12);
  }

  .tone-red .chg-pill {
    background: var(--market-red-soft);
    border-color: var(--market-red-border);
    color: var(--market-red);
  }

  .tone-green .chg-pill {
    background: var(--market-green-soft);
    border-color: var(--market-green-border);
    color: var(--market-green);
  }

  .tone-flat .chg-pill {
    background: var(--surface-pill);
    border-color: var(--border-inner);
    color: var(--text-muted);
  }

  .pop-btn {
    width: 20px;
    height: 20px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    font-size: 11px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0.45;
    transition: opacity 130ms ease, background 130ms ease, color 130ms ease, border-color 130ms ease;
  }

  .wl-row:hover .pop-btn,
  .wl-row.selected .pop-btn,
  .pop-btn:focus-visible {
    opacity: 1;
  }

  .pop-btn:hover {
    background: var(--surface-pill);
    border-color: var(--border-inner);
    color: var(--accent-primary);
  }
</style>
