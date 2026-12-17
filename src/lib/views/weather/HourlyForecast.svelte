<script lang="ts">
  import { beaufortScaleFromMs, type HourlyPoint } from '../../models/weather';
  import { getWeatherSvg } from '../../weatherIcons';
  import WindArrow from '../shared/WindArrow.svelte';

  interface Props {
    hourly: HourlyPoint[];
    showChart: boolean;
  }

  let { hourly, showChart }: Props = $props();

  let scrollerEl = $state<HTMLDivElement | null>(null);
  const visible = $derived(hourly.slice(0, 12));
  const COL_WIDTH = 52;

  function isNightSlot(iso: string): boolean {
    const m = iso.match(/T(\d{2}):/);
    if (!m) return false;
    const h = parseInt(m[1], 10);
    return h < 6 || h >= 18;
  }

  function handleWheel(e: WheelEvent) {
    if (!scrollerEl || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
    if (scrollerEl.scrollWidth > scrollerEl.clientWidth) {
      e.preventDefault();
      scrollerEl.scrollLeft += e.deltaY * 0.85;
    }
  }

  const spark = $derived(() => {
    const pts = visible;
    if (!showChart || pts.length < 2) return null;
    const minT = Math.min(...pts.map((p) => p.temp));
    const maxT = Math.max(...pts.map((p) => p.temp));
    const span = Math.max(maxT - minT, 3);
    const w = pts.length * COL_WIDTH;
    const h = 32;
    const coords = pts.map((p, i) => {
      const x = i * COL_WIDTH + COL_WIDTH / 2;
      const y = h - 6 - ((p.temp - minT) / span) * (h - 12);
      return { x, y };
    });
    const d = coords
      .map((c, i) => {
        if (i === 0) return `M ${c.x} ${c.y}`;
        const prev = coords[i - 1];
        const cx = (prev.x + c.x) / 2;
        return `C ${cx} ${prev.y}, ${cx} ${c.y}, ${c.x} ${c.y}`;
      })
      .join(' ');
    return { w, h, d, coords };
  });
</script>

<div class="hourly-box card-surface">
  <div
    class="hourly-scroll"
    bind:this={scrollerEl}
    onwheel={handleWheel}
    title="滾動滑鼠滾輪可橫向檢視更多逐時預報"
  >
    <div class="hourly-track" style:width="{visible.length * COL_WIDTH}px">
      {#if spark()}
        {@const s = spark()!}
        <svg class="sparkline" width={s.w} height={s.h} viewBox="0 0 {s.w} {s.h}" fill="none">
          <path
            d={s.d}
            stroke="var(--accent-primary)"
            stroke-width="2"
            stroke-linecap="round"
            opacity="0.88"
          />
          {#each s.coords as pt}
            <circle cx={pt.x} cy={pt.y} r="2.5" fill="var(--accent-primary)" />
          {/each}
        </svg>
      {/if}

      <div class="slots-row">
        {#each visible as h, i (h.time)}
          {@const bft = beaufortScaleFromMs(h.windSpeed)}
          <div
            class="slot"
            class:now={i === 0}
            title="{h.label} · {h.weather} · 體感 {Math.round(h.feelsLike)}° · {h.windDirection} {bft}級 ({h.windSpeed}m/s)"
          >
            <span class="s-time">{h.label}</span>
            <span class="s-ico">{@html getWeatherSvg(h.weatherCode, isNightSlot(h.time))}</span>
            <span class="s-temp t-num">{Math.round(h.temp)}°</span>
            <span class="s-rain t-num" class:wet={h.rainProb >= 30}>
              {#if h.rainProb > 0}
                {h.rainProb}%
              {:else}
                <span class="dry-dash">—</span>
              {/if}
            </span>
            <span class="s-wind t-num" class:strong={bft >= 5}>
              <WindArrow deg={null} directionLabel={h.windDirection} size={10} />
              <span>{bft}</span>
            </span>
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .hourly-box {
    padding: 7px 8px 6px;
    overflow: hidden;
  }

  .hourly-scroll {
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .hourly-scroll::-webkit-scrollbar {
    display: none;
  }

  .hourly-track {
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .sparkline {
    display: block;
    margin-bottom: 2px;
  }

  .slots-row {
    display: flex;
    align-items: stretch;
  }

  .slot {
    width: 52px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 4px 2px;
    border-radius: calc(var(--radius-card) - 3px);
    transition: background 140ms ease;
  }

  .slot.now {
    background: var(--surface-pill);
  }

  .slot:hover {
    background: var(--surface-hover);
  }

  .s-time {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    font-weight: 500;
  }

  .slot.now .s-time {
    color: var(--accent-primary);
    font-weight: 650;
  }

  .s-ico {
    width: 22px;
    height: 22px;
    color: var(--text-primary);
  }

  .s-temp {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .s-rain {
    font-size: var(--fs-micro);
    color: var(--text-muted);
  }

  .s-rain.wet {
    color: var(--status-rain);
    font-weight: 600;
  }

  .dry-dash {
    opacity: 0.4;
  }

  .s-wind {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    font-size: var(--fs-micro);
    line-height: 1.1;
    color: var(--text-muted);
  }

  .s-wind.strong {
    color: var(--status-moderate);
    font-weight: 650;
  }
</style>
