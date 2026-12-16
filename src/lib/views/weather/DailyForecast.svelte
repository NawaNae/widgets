<script lang="ts">
  import type { DailyPoint } from '../../models/weather';
  import { getWeatherSvg } from '../../weatherIcons';

  interface Props {
    daily: DailyPoint[];
  }

  let { daily }: Props = $props();

  const bounds = $derived(() => {
    if (daily.length === 0) return { min: 10, max: 30, span: 20 };
    const min = Math.min(...daily.map((d) => d.tempMin));
    const max = Math.max(...daily.map((d) => d.tempMax));
    return { min, max, span: Math.max(max - min, 4) };
  });

  function barStyle(d: DailyPoint): string {
    const b = bounds();
    const left = ((d.tempMin - b.min) / b.span) * 100;
    const width = Math.max(((d.tempMax - d.tempMin) / b.span) * 100, 14);
    return `left:${left.toFixed(1)}%;width:${Math.min(width, 100 - left).toFixed(1)}%`;
  }
</script>

<div class="daily-box card-surface">
  {#each daily as d, idx (d.date)}
    <div
      class="day-row"
      class:today={idx === 0}
      title="{d.dayLabel} · 日間：{d.dayWeather} / 夜間：{d.nightWeather} · 濕度 {d.humidity}% · {d.windDirection}"
    >
      <span class="d-label">{d.dayLabel}</span>

      <div class="d-wx">
        <span class="d-ico">{@html getWeatherSvg(d.dayCode, false)}</span>
        <span class="d-pop t-num" class:wet={d.rainProb >= 30}>
          {d.rainProb > 0 ? `${d.rainProb}%` : ''}
        </span>
      </div>

      <div class="d-range">
        <span class="t-lo t-num">{Math.round(d.tempMin)}°</span>
        <div class="bar-track">
          <div class="bar-fill" style={barStyle(d)}></div>
        </div>
        <span class="t-hi t-num">{Math.round(d.tempMax)}°</span>
      </div>
    </div>
  {/each}
</div>

<style>
  .daily-box {
    padding: 4px 10px;
    display: flex;
    flex-direction: column;
  }

  .day-row {
    display: grid;
    grid-template-columns: 74px 62px 1fr;
    align-items: center;
    gap: 6px;
    padding: 5.5px 2px;
    border-bottom: 1px solid var(--border-inner);
  }

  .day-row:last-child {
    border-bottom: none;
  }

  .d-label {
    font-size: var(--fs-sub);
    font-weight: 500;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .day-row.today .d-label {
    color: var(--text-primary);
    font-weight: 650;
  }

  .d-wx {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .d-ico {
    width: 21px;
    height: 21px;
    flex-shrink: 0;
    color: var(--text-primary);
  }

  .d-pop {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    min-width: 26px;
  }

  .d-pop.wet {
    color: var(--status-rain);
    font-weight: 600;
  }

  .d-range {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .t-lo {
    width: 26px;
    text-align: right;
    font-size: var(--fs-sub);
    color: var(--text-muted);
  }

  .t-hi {
    width: 26px;
    text-align: left;
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .bar-track {
    position: relative;
    flex: 1;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    overflow: hidden;
  }

  .bar-fill {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 999px;
    background: linear-gradient(90deg, #60a5fa 0%, #34d399 45%, #fbbf24 100%);
  }
</style>
