<script lang="ts">
  import {
    formatSignedPercent,
    getQuoteTone,
    type MarketColorScheme,
    type QuoteSnapshot,
  } from '../../models/market';
  import AnimatedPrice from './AnimatedPrice.svelte';

  interface Props {
    indices: QuoteSnapshot[];
    selectedSymbol: string | null;
    colorScheme: MarketColorScheme;
    animatePrice?: boolean;
    onSelect: (q: QuoteSnapshot) => void;
    onPopout: (q: QuoteSnapshot) => void;
  }

  let {
    indices,
    selectedSymbol,
    colorScheme,
    animatePrice = true,
    onSelect,
    onPopout,
  }: Props = $props();

  let scrollerEl = $state<HTMLDivElement | null>(null);

  function handleWheel(e: WheelEvent) {
    if (!scrollerEl || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    if (scrollerEl.scrollWidth > scrollerEl.clientWidth) {
      e.preventDefault();
      scrollerEl.scrollLeft += e.deltaY * 0.85;
    }
  }

  function buildMiniPath(points: number[]): string {
    if (points.length < 2) return '';
    const min = Math.min(...points);
    const max = Math.max(...points);
    const span = Math.max(max - min, 1e-6);
    const w = 52;
    const h = 14;
    return points
      .map((p, i) => {
        const x = (i / (points.length - 1)) * w;
        const y = h - 1.5 - ((p - min) / span) * (h - 3);
        return `${i === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
  }
</script>

{#if indices.length > 0}
  <div
    class="index-strip"
    bind:this={scrollerEl}
    onwheel={handleWheel}
    role="list"
    aria-label="台美大盤指數"
  >
    {#each indices as q (q.symbol)}
      {@const tone = getQuoteTone(q.change, q.region, colorScheme)}
      {@const selected = selectedSymbol === q.symbol}
      {@const path = buildMiniPath(q.sparkline)}
      <div
        class="index-card card-surface tone-{tone}"
        class:selected
        role="listitem"
      >
        <button
          type="button"
          class="index-main-btn"
          data-hover-keep="true"
          onclick={() => onSelect(q)}
          ondblclick={() => onPopout(q)}
          title="{q.name} ({q.symbol}) · 單擊展開線圖、雙擊開獨立視窗"
        >
          <div class="idx-top">
            <span class="idx-name">{q.name}</span>
            {#if path}
              <svg class="idx-spark" viewBox="0 0 52 14" width="36" height="11" fill="none">
                <path d={path} stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
              </svg>
            {/if}
          </div>
          <div class="idx-price t-num">
            <AnimatedPrice
              price={q.price}
              symbol={q.symbol}
              region={q.region}
              isIndex={true}
              {colorScheme}
              marketState={q.marketState}
              enabled={animatePrice}
            />
          </div>
          <div class="idx-chg t-num">
            <span>{q.change > 0 ? '▲' : q.change < 0 ? '▼' : '–'}</span>
            <span>{formatSignedPercent(q.changePercent)}</span>
          </div>
        </button>

        <button
          type="button"
          class="idx-pop-btn"
          data-hover-keep="true"
          onclick={(e) => {
            e.stopPropagation();
            onPopout(q);
          }}
          title="在獨立視窗檢視 {q.name}"
          aria-label="在獨立視窗檢視 {q.name}"
        >
          ↗
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .index-strip {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
    padding: 1px 0;
    flex-shrink: 0;
  }

  .index-strip::-webkit-scrollbar {
    display: none;
  }

  .index-card {
    position: relative;
    flex: 1 0 104px;
    min-width: 104px;
    border-radius: var(--radius-card);
    overflow: hidden;
    transition: border-color 140ms ease, background 140ms ease, transform 120ms ease;
  }

  .index-card:hover {
    background: var(--surface-hover);
  }

  .index-card.selected {
    border-color: var(--accent-primary);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent-primary) 45%, transparent);
  }

  .index-card.tone-red {
    background: linear-gradient(165deg, var(--market-red-soft) 0%, var(--surface-card) 72%);
  }

  .index-card.tone-green {
    background: linear-gradient(165deg, var(--market-green-soft) 0%, var(--surface-card) 72%);
  }

  .index-main-btn {
    width: 100%;
    border: none;
    background: transparent;
    color: inherit;
    font-family: inherit;
    text-align: left;
    padding: 7px 8px 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    cursor: pointer;
  }

  .idx-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .idx-name {
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .idx-spark {
    flex-shrink: 0;
    opacity: 0.82;
  }

  .tone-red .idx-spark,
  .tone-red .idx-chg {
    color: var(--market-red);
  }

  .tone-green .idx-spark,
  .tone-green .idx-chg {
    color: var(--market-green);
  }

  .tone-flat .idx-spark,
  .tone-flat .idx-chg {
    color: var(--text-muted);
  }

  .idx-price {
    font-family: var(--font-mono);
    font-size: var(--fs-body);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.2;
  }

  .idx-chg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 650;
    line-height: 1.2;
  }

  .idx-pop-btn {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 5px;
    background: var(--surface-elevated);
    color: var(--text-secondary);
    font-size: 10px;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    transition: opacity 130ms ease, color 130ms ease, background 130ms ease;
  }

  .index-card:hover .idx-pop-btn,
  .idx-pop-btn:focus-visible {
    opacity: 1;
  }

  .idx-pop-btn:hover {
    color: var(--accent-primary);
    background: var(--surface-hover);
  }
</style>
