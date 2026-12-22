<script lang="ts">
  import type { TempBarColorMode } from '../../models/settings';
  import type { DailyPoint } from '../../models/weather';
  import { getWeatherSvg } from '../../weatherIcons';

  interface Props {
    daily: DailyPoint[];
    tempBarColorMode?: TempBarColorMode;
  }

  let { daily, tempBarColorMode = 'temperature' }: Props = $props();

  // Fixed absolute temperature (°C) color stops, matching Apple Weather style
  const TEMP_STOPS: ReadonlyArray<{ temp: number; rgb: [number, number, number] }> = [
    { temp: 0, rgb: [59, 130, 246] },   // #3b82f6 freezing blue
    { temp: 8, rgb: [56, 189, 248] },   // #38bdf8 cold sky blue
    { temp: 14, rgb: [34, 211, 238] },  // #22d3ee cool cyan
    { temp: 20, rgb: [52, 211, 153] },  // #34d399 mild emerald
    { temp: 25, rgb: [250, 204, 21] },  // #facc15 warm yellow
    { temp: 30, rgb: [251, 146, 60] },  // #fb923c hot orange
    { temp: 36, rgb: [239, 68, 68] },   // #ef4444 scorching red
  ];

  function rgbStr(rgb: [number, number, number]): string {
    return `rgb(${Math.round(rgb[0])}, ${Math.round(rgb[1])}, ${Math.round(rgb[2])})`;
  }

  function sampleTempColor(temp: number): string {
    if (temp <= TEMP_STOPS[0].temp) return rgbStr(TEMP_STOPS[0].rgb);
    const last = TEMP_STOPS[TEMP_STOPS.length - 1];
    if (temp >= last.temp) return rgbStr(last.rgb);
    for (let i = 0; i < TEMP_STOPS.length - 1; i++) {
      const a = TEMP_STOPS[i];
      const b = TEMP_STOPS[i + 1];
      if (temp >= a.temp && temp <= b.temp) {
        const t = (temp - a.temp) / (b.temp - a.temp);
        return rgbStr([
          a.rgb[0] + (b.rgb[0] - a.rgb[0]) * t,
          a.rgb[1] + (b.rgb[1] - a.rgb[1]) * t,
          a.rgb[2] + (b.rgb[2] - a.rgb[2]) * t,
        ]);
      }
    }
    return rgbStr(last.rgb);
  }

  function tempGradient(tempMin: number, tempMax: number): string {
    if (tempMax <= tempMin) return sampleTempColor(tempMin);
    const span = tempMax - tempMin;
    const stops: string[] = [`${sampleTempColor(tempMin)} 0%`];
    for (const s of TEMP_STOPS) {
      if (s.temp > tempMin && s.temp < tempMax) {
        const pct = ((s.temp - tempMin) / span) * 100;
        stops.push(`${rgbStr(s.rgb)} ${pct.toFixed(1)}%`);
      }
    }
    stops.push(`${sampleTempColor(tempMax)} 100%`);
    return `linear-gradient(90deg, ${stops.join(', ')})`;
  }

  function monochromeGradient(tempMin: number, tempMax: number, minBound: number, span: number): string {
    const lo = Math.max(0, Math.min(1, (tempMin - minBound) / span));
    const hi = Math.max(lo, Math.min(1, (tempMax - minBound) / span));
    const startPct = Math.round(36 + lo * 64);
    const endPct = Math.round(36 + hi * 64);
    return `linear-gradient(90deg, color-mix(in srgb, var(--accent-primary) ${startPct}%, transparent) 0%, color-mix(in srgb, var(--accent-primary) ${endPct}%, transparent) 100%)`;
  }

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
    const bg =
      tempBarColorMode === 'monochrome'
        ? monochromeGradient(d.tempMin, d.tempMax, b.min, b.span)
        : tempGradient(d.tempMin, d.tempMax);
    return `left:${left.toFixed(1)}%;width:${Math.min(width, 100 - left).toFixed(1)}%;background:${bg}`;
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
    background: var(--accent-primary);
  }
</style>
