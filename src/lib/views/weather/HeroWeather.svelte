<script lang="ts">
  import {
    DEFAULT_VISIBLE_WEATHER_METRICS,
    type WeatherMetricId,
  } from '../../models/settings';
  import {
    computeSunTimes,
    type AqiInfo,
    type CurrentWeather,
    type TownshipInfo,
  } from '../../models/weather';
  import { getAqiColor, getWeatherSvg } from '../../weatherIcons';
  import WindArrow from '../shared/WindArrow.svelte';

  interface Props {
    location: TownshipInfo;
    current: CurrentWeather;
    aqi: AqiInfo | null;
    showExtraMetrics: boolean;
    visibleMetrics?: WeatherMetricId[];
    onOpenAqiUrl: (url: string) => void;
    onAqiExpandToggle?: () => void;
  }

  let {
    location,
    current,
    aqi,
    showExtraMetrics,
    visibleMetrics = DEFAULT_VISIBLE_WEATHER_METRICS,
    onOpenAqiUrl,
    onAqiExpandToggle,
  }: Props = $props();

  let aqiExpanded = $state(false);

  function toggleAqi() {
    aqiExpanded = !aqiExpanded;
    onAqiExpandToggle?.();
  }

  const isNight = $derived(() => {
    const h = new Date().getHours();
    return h < 6 || h >= 18;
  });

  const displayTemp = $derived(Math.round(current.temp));
  const displayFeels = $derived(Math.round(current.feelsLike));
  const sunTimes = $derived(computeSunTimes(location.lat, location.lon));

  const activeMetrics = $derived(
    visibleMetrics && visibleMetrics.length > 0 ? visibleMetrics : [],
  );

  const gridCols = $derived(() => {
    const n = activeMetrics.length;
    if (n <= 4) return Math.max(1, n);
    if (n <= 6) return 3;
    return 4;
  });

  const windTooltip = $derived(() => {
    const base = `${current.windDirection} ${current.windSpeed} m/s (${current.beaufort})`;
    if (current.windGust !== null && current.windGustBeaufort) {
      return `${base} · 陣風 ${current.windGust} m/s (${current.windGustBeaufort})`;
    }
    return base;
  });
</script>

<section class="hero-wrap">
  <div class="hero-main">
    <div class="hero-left hover-fade-layer">
      <div class="hero-icon" aria-hidden="true">
        {@html getWeatherSvg(current.weatherCode, isNight())}
      </div>
      <div class="hero-temp-block">
        <div class="temp-row">
          <span class="t-hero">{displayTemp}</span>
          <span class="deg">°</span>
        </div>
      </div>
    </div>

    <div class="hero-right">
      <div class="hero-right-info hover-fade-layer">
        <div class="cond-row">
          <span class="cond-text" title={current.obsStation ? `觀測測站：${current.obsStation}` : undefined}>
            {current.weather}
          </span>
        </div>
        <div class="hl-row t-sub t-num">
          <span>最高 {Math.round(current.highTemp)}°</span>
          <span class="sep">·</span>
          <span>最低 {Math.round(current.lowTemp)}°</span>
        </div>
        <div class="feels-row t-caption t-num">
          體感 {displayFeels}° · {current.comfort}
        </div>
      </div>

      {#if aqi}
        <button
          type="button"
          class="aqi-pill"
          class:expanded={aqiExpanded}
          data-hover-keep="true"
          onclick={toggleAqi}
          aria-expanded={aqiExpanded}
          title="點擊展開污染物詳情（最近測站：{aqi.siteName} {aqi.distanceKm}km）"
        >
          <span class="aqi-dot" style:background={getAqiColor(aqi.aqi)}></span>
          <span class="aqi-pill-label">AQI</span>
          <span class="aqi-pill-score t-num" style:color={getAqiColor(aqi.aqi)}>{aqi.aqi}</span>
          <span class="aqi-pill-status">{aqi.status}</span>
          <span class="aqi-chev" aria-hidden="true">{aqiExpanded ? '▴' : '▾'}</span>
        </button>
      {/if}
    </div>
  </div>

  {#if aqi && aqiExpanded}
    <div class="aqi-detail-card card-surface">
      <div class="aqi-subgrid t-caption t-num hover-fade-layer">
        <span>PM2.5 <strong>{aqi.pm25 ?? '—'}</strong> <small>μg/m³</small></span>
        <span>PM10 <strong>{aqi.pm10 ?? '—'}</strong> <small>μg/m³</small></span>
        <span>O₃ <strong>{aqi.o3 ?? '—'}</strong> <small>ppb</small></span>
      </div>
      <div class="aqi-foot">
        <span class="t-caption aqi-station hover-fade-layer">
          {aqi.county}{aqi.siteName}站 · {aqi.distanceKm}km{#if aqi.publishTime.slice(11, 16)} · {aqi.publishTime.slice(11, 16)}{/if}
        </span>
        <button
          type="button"
          class="aqi-link"
          data-hover-keep="true"
          onclick={() => onOpenAqiUrl(aqi.url)}
        >
          前往空品網 ↗
        </button>
      </div>
    </div>
  {/if}

  {#if showExtraMetrics && activeMetrics.length > 0}
    <div
      class="metrics-strip card-surface hover-fade-layer"
      style="--metric-cols: {gridCols()};"
      class:multi-row={activeMetrics.length > 4}
    >
      {#each activeMetrics as id, idx (id)}
        {@const cols = gridCols()}
        {@const hasLeftDivider = idx % cols !== 0}
        {@const hasTopDivider = idx >= cols}
        <div
          class="metric-item"
          class:div-left={hasLeftDivider}
          class:div-top={hasTopDivider}
          title={id === 'wind'
            ? windTooltip()
            : id === 'uv'
              ? (current.uvLevel ?? '紫外線指數')
              : id === 'sunrise' || id === 'sunset'
                ? `今日日出 ${sunTimes.sunrise} · 日落 ${sunTimes.sunset}`
                : undefined}
        >
          {#if id === 'rain'}
            <span class="m-label">降雨</span>
            <span
              class="m-val t-num"
              style:color={current.rainProb >= 40 ? 'var(--status-rain)' : 'var(--text-primary)'}
            >
              {current.rainProb}%
            </span>
          {:else if id === 'humidity'}
            <span class="m-label">濕度</span>
            <span class="m-val t-num">{current.humidity}%</span>
          {:else if id === 'wind'}
            <span class="m-label wind-label">
              <WindArrow
                deg={current.windDirectionDeg}
                directionLabel={current.windDirection}
                size={10}
              />
              <span>風力</span>
            </span>
            <span class="m-val wind-val t-num">
              <span>{current.beaufort}</span>
              {#if current.windGustBeaufort}
                <span class="m-gust">陣{current.windGustBeaufort.replace('級', '')}</span>
              {/if}
            </span>
          {:else if id === 'uv'}
            <span class="m-label">紫外線</span>
            <span class="m-val t-num">
              {#if current.uvIndex !== null}
                {current.uvIndex} <small>{current.uvLevel?.replace('量級', '') ?? ''}</small>
              {:else}
                —
              {/if}
            </span>
          {:else if id === 'sunrise'}
            <span class="m-label">日出</span>
            <span class="m-val t-num">{sunTimes.sunrise}</span>
          {:else if id === 'sunset'}
            <span class="m-label">日落</span>
            <span class="m-val t-num">{sunTimes.sunset}</span>
          {:else if id === 'feelsLike'}
            <span class="m-label">體感</span>
            <span class="m-val t-num">{displayFeels}°</span>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .hero-wrap {
    padding: 2px 14px 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .hero-main {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 1px 2px 0;
  }

  .hero-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .hero-icon {
    width: 46px;
    height: 46px;
    flex-shrink: 0;
    color: var(--text-primary);
    filter: drop-shadow(0 3px 8px rgba(0, 0, 0, 0.16));
  }

  .temp-row {
    display: flex;
    align-items: flex-start;
  }

  .deg {
    font-family: var(--font-display);
    font-size: calc(1.3rem * var(--font-scale));
    font-weight: 300;
    color: var(--text-secondary);
    margin-top: 3px;
    margin-left: 1px;
  }

  .hero-right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    text-align: right;
    gap: 3px;
    min-width: 0;
  }

  .hero-right-info {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1.5px;
    min-width: 0;
  }

  .cond-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .cond-text {
    font-size: calc(0.95rem * var(--font-scale));
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 176px;
  }

  .hl-row {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .sep {
    color: var(--text-muted);
  }

  .aqi-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    line-height: 1.25;
    cursor: pointer;
    transition: background 140ms ease, border-color 140ms ease, transform 110ms ease;
  }

  .aqi-pill:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
  }

  .aqi-pill:active {
    transform: scale(0.96);
  }

  .aqi-pill.expanded {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
  }

  .aqi-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .aqi-pill-label {
    font-weight: 650;
    color: var(--text-muted);
  }

  .aqi-pill-score {
    font-weight: 700;
  }

  .aqi-pill-status {
    font-weight: 550;
    color: var(--text-secondary);
    max-width: 72px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .aqi-chev {
    font-size: 0.9em;
    color: var(--text-muted);
    margin-left: 1px;
  }

  .aqi-detail-card {
    padding: 7px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .aqi-subgrid {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    color: var(--text-secondary);
  }

  .aqi-subgrid strong {
    color: var(--text-primary);
    font-weight: 650;
  }

  .aqi-subgrid small {
    font-size: 0.85em;
    color: var(--text-muted);
  }

  .aqi-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .aqi-station {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .aqi-link {
    border: none;
    background: transparent;
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    cursor: pointer;
    padding: 1px 4px;
    border-radius: var(--radius-pill);
    flex-shrink: 0;
  }

  .aqi-link:hover {
    text-decoration: underline;
  }

  /* ── Unified Sleek Divided Metrics Strip ── */
  .metrics-strip {
    display: grid;
    grid-template-columns: repeat(var(--metric-cols), minmax(0, 1fr));
    padding: 4px 2px;
    overflow: hidden;
  }

  .metric-item {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 2px 4px;
    gap: 1px;
    min-width: 0;
  }

  .metric-item.div-left::before {
    content: '';
    position: absolute;
    left: 0;
    top: 22%;
    bottom: 22%;
    width: 1px;
    background: var(--border-inner);
  }

  .metric-item.div-top {
    border-top: 1px solid var(--border-inner);
    padding-top: 5px;
    margin-top: 2px;
  }

  .m-label {
    font-size: calc(0.6rem * var(--font-scale));
    color: var(--text-muted);
    letter-spacing: 0.02em;
    line-height: 1.15;
  }

  .wind-label {
    display: inline-flex;
    align-items: center;
    gap: 2.5px;
  }

  .m-val {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--text-primary);
    white-space: nowrap;
    line-height: 1.25;
  }

  .wind-val {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .m-val small {
    font-size: 0.8em;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .m-gust {
    font-size: calc(0.54rem * var(--font-scale));
    font-weight: 650;
    color: var(--accent-secondary);
    background: var(--accent-secondary-soft);
    padding: 0 3.5px;
    border-radius: 999px;
    line-height: 1.3;
    white-space: nowrap;
  }
</style>
