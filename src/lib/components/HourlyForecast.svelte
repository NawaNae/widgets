<script lang="ts">
  import type { HourlyPoint } from '../types';
  import { getWeatherSvg } from '../weatherIcons';

  interface Props {
    hourly: HourlyPoint[];
    compact?: boolean;
  }

  let { hourly, compact = false }: Props = $props();

  const visible = $derived(compact ? hourly.slice(0, 6) : hourly.slice(0, 12));

  function isNightSlot(iso: string): boolean {
    const m = iso.match(/T(\d{2}):/);
    if (!m) return false;
    const h = parseInt(m[1], 10);
    return h < 6 || h >= 18;
  }

  // Compute clean SVG sparkline coordinates for expanded hourly view
  const spark = $derived(() => {
    const pts = visible;
    if (pts.length < 2) return null;
    const minT = Math.min(...pts.map((p) => p.temp));
    const maxT = Math.max(...pts.map((p) => p.temp));
    const span = Math.max(maxT - minT, 3);
    const colW = 52;
    const w = pts.length * colW;
    const h = 34;
    const coords = pts.map((p, i) => {
      const x = i * colW + colW / 2;
      const y = h - 7 - ((p.temp - minT) / span) * (h - 14);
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

<div class="hourly-box card-surface" class:compact-box={compact}>
  {#if compact}
    <div class="slots-grid">
      {#each visible as h, i (h.time)}
        <div
          class="slot grid-slot"
          class:now={i === 0}
          title="{h.label} · {h.weather} · 體感 {Math.round(h.feelsLike)}° · {h.windDirection} {h.windSpeed}m/s"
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
        </div>
      {/each}
    </div>
  {:else}
    <div class="hourly-scroll thin-scroll">
      <div class="hourly-track" style:min-width="{visible.length * 52}px">
        {#if spark()}
          {@const s = spark()!}
          <svg class="sparkline" width={s.w} height={s.h} viewBox="0 0 {s.w} {s.h}" fill="none">
            <path d={s.d} stroke="var(--accent-primary)" stroke-width="2" stroke-linecap="round" opacity="0.85" />
            {#each s.coords as pt}
              <circle cx={pt.x} cy={pt.y} r="2.6" fill="var(--accent-primary)" />
            {/each}
          </svg>
        {/if}

        <div class="slots-row">
          {#each visible as h, i (h.time)}
            <div
              class="slot"
              class:now={i === 0}
              title="{h.label} · {h.weather} · 體感 {Math.round(h.feelsLike)}° · {h.windDirection} {h.windSpeed}m/s"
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
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .hourly-box {
    padding: 8px 6px 6px;
    overflow: hidden;
  }

  .hourly-scroll {
    overflow-x: auto;
    overflow-y: hidden;
    padding-bottom: 2px;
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

  .slots-grid {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 2px;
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
    gap: 4px;
    padding: 5px 2px;
    border-radius: calc(var(--radius-card) - 3px);
    transition: background 140ms ease;
  }

  .slot.grid-slot {
    width: auto;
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
</style>
