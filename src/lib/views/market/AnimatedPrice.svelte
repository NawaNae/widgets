<script lang="ts">
  import { untrack } from 'svelte';
  import {
    formatQuotePrice,
    getQuoteTone,
    type MarketColorScheme,
    type MarketRegion,
    type QuoteTone,
  } from '../../models/market';

  interface Props {
    price: number;
    symbol: string;
    region: MarketRegion;
    isIndex?: boolean;
    colorScheme: MarketColorScheme;
    marketState?: string;
    enabled: boolean;
  }

  let {
    price,
    symbol,
    region,
    isIndex = false,
    colorScheme,
    marketState = 'REGULAR',
    enabled,
  }: Props = $props();

  let displayPrice = $state(untrack(() => price));
  let flashTone = $state<QuoteTone | null>(null);
  let tickDir = $state<'up' | 'down' | null>(null);
  let flashSeq = $state(0);

  let prevSymbol = untrack(() => symbol);
  let prevPrice = untrack(() => price);
  let rafId = 0;
  let clearTimer: ReturnType<typeof setTimeout> | undefined;

  function cancelAnim() {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    if (clearTimer) {
      clearTimeout(clearTimer);
      clearTimer = undefined;
    }
  }

  $effect(() => {
    const nextPrice = price;
    const nextSymbol = symbol;
    const nextRegion = region;
    const nextScheme = colorScheme;
    const isOpen = (marketState || 'REGULAR').toUpperCase() !== 'CLOSED';
    const shouldAnimate = enabled && isOpen;

    if (nextSymbol !== prevSymbol) {
      cancelAnim();
      prevSymbol = nextSymbol;
      prevPrice = nextPrice;
      displayPrice = nextPrice;
      flashTone = null;
      tickDir = null;
      return;
    }

    const delta = nextPrice - prevPrice;
    const startPrice = prevPrice;
    prevPrice = nextPrice;

    if (
      !shouldAnimate ||
      !Number.isFinite(startPrice) ||
      !Number.isFinite(nextPrice) ||
      startPrice <= 0 ||
      nextPrice <= 0 ||
      Math.abs(delta) < 1e-6
    ) {
      cancelAnim();
      displayPrice = nextPrice;
      return;
    }

    cancelAnim();

    const tone = getQuoteTone(delta, nextRegion, nextScheme);
    flashTone = tone === 'flat' ? null : tone;
    tickDir = delta > 0 ? 'up' : 'down';
    flashSeq += 1;

    const reducedMotion =
      typeof window !== 'undefined' &&
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

    if (reducedMotion || typeof requestAnimationFrame === 'undefined') {
      displayPrice = nextPrice;
    } else {
      const durationMs = 380;
      const startTs = performance.now();
      const step = (now: number) => {
        const t = Math.min(1, (now - startTs) / durationMs);
        const eased = 1 - Math.pow(1 - t, 3);
        displayPrice = startPrice + delta * eased;
        if (t < 1) {
          rafId = requestAnimationFrame(step);
        } else {
          rafId = 0;
          displayPrice = nextPrice;
        }
      };
      rafId = requestAnimationFrame(step);
    }

    clearTimer = setTimeout(() => {
      flashTone = null;
      tickDir = null;
      clearTimer = undefined;
    }, 760);

    return () => {
      cancelAnim();
    };
  });
</script>

{#key flashSeq}
  <span
    class="anim-price t-num"
    class:flash-red={flashTone === 'red'}
    class:flash-green={flashTone === 'green'}
    class:tick-up={tickDir === 'up'}
    class:tick-down={tickDir === 'down'}
  >
    {formatQuotePrice(displayPrice, region, isIndex)}
  </span>
{/key}

<style>
  .anim-price {
    display: inline-block;
    border-radius: 5px;
    padding: 0 2px;
    margin: 0 -2px;
    will-change: transform, color, background-color;
  }

  .anim-price.flash-red {
    animation: price-flash-red 740ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .anim-price.flash-green {
    animation: price-flash-green 740ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .anim-price.flash-red.tick-up {
    animation-name: price-flash-red-up;
  }

  .anim-price.flash-red.tick-down {
    animation-name: price-flash-red-down;
  }

  .anim-price.flash-green.tick-up {
    animation-name: price-flash-green-up;
  }

  .anim-price.flash-green.tick-down {
    animation-name: price-flash-green-down;
  }

  @keyframes price-flash-red-up {
    0% {
      color: var(--market-red);
      background-color: var(--market-red-soft);
      transform: translateY(2px);
    }
    30% {
      color: var(--market-red);
      background-color: var(--market-red-soft);
      transform: translateY(-1px);
    }
    100% {
      color: inherit;
      background-color: transparent;
      transform: translateY(0);
    }
  }

  @keyframes price-flash-red-down {
    0% {
      color: var(--market-red);
      background-color: var(--market-red-soft);
      transform: translateY(-2px);
    }
    30% {
      color: var(--market-red);
      background-color: var(--market-red-soft);
      transform: translateY(1px);
    }
    100% {
      color: inherit;
      background-color: transparent;
      transform: translateY(0);
    }
  }

  @keyframes price-flash-green-up {
    0% {
      color: var(--market-green);
      background-color: var(--market-green-soft);
      transform: translateY(2px);
    }
    30% {
      color: var(--market-green);
      background-color: var(--market-green-soft);
      transform: translateY(-1px);
    }
    100% {
      color: inherit;
      background-color: transparent;
      transform: translateY(0);
    }
  }

  @keyframes price-flash-green-down {
    0% {
      color: var(--market-green);
      background-color: var(--market-green-soft);
      transform: translateY(-2px);
    }
    30% {
      color: var(--market-green);
      background-color: var(--market-green-soft);
      transform: translateY(1px);
    }
    100% {
      color: inherit;
      background-color: transparent;
      transform: translateY(0);
    }
  }

  @keyframes price-flash-red {
    0% {
      color: var(--market-red);
      background-color: var(--market-red-soft);
    }
    100% {
      color: inherit;
      background-color: transparent;
    }
  }

  @keyframes price-flash-green {
    0% {
      color: var(--market-green);
      background-color: var(--market-green-soft);
    }
    100% {
      color: inherit;
      background-color: transparent;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .anim-price.flash-red.tick-up,
    .anim-price.flash-red.tick-down {
      animation-name: price-flash-red;
    }

    .anim-price.flash-green.tick-up,
    .anim-price.flash-green.tick-down {
      animation-name: price-flash-green;
    }
  }
</style>
