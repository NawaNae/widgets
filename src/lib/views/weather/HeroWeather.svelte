<script lang="ts">
  import type { AqiInfo, CurrentWeather } from '../../models/weather';
  import { getAqiColor, getWeatherSvg } from '../../weatherIcons';
  import WindArrow from '../shared/WindArrow.svelte';

  interface Props {
    current: CurrentWeather;
    aqi: AqiInfo | null;
    showExtraMetrics: boolean;
    onOpenAqiUrl: (url: string) => void;
  }

  let { current, aqi, showExtraMetrics, onOpenAqiUrl }: Props = $props();

  let aqiExpanded = $state(false);

  const isNight = $derived(() => {
    const h = new Date().getHours();
    return h < 6 || h >= 18;
  });

  const displayTemp = $derived(Math.round(current.temp));
  const displayFeels = $derived(Math.round(current.feelsLike));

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
    <div class="hero-left">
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
      <div class="cond-row">
        <span class="cond-text">{current.weather}</span>
        {#if current.isLiveObs}
          <span class="live-tag" title="即時觀測測站：{current.obsStation} ({current.obsTime})">
            <span class="live-dot"></span>即時
          </span>
        {/if}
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
  </div>

  {#if showExtraMetrics}
    <div class="metrics-grid">
      <div class="metric-cell card-surface">
        <span class="m-label">降雨</span>
        <span class="m-val t-num" style:color={current.rainProb >= 40 ? 'var(--status-rain)' : 'var(--text-primary)'}>
          {current.rainProb}%
        </span>
      </div>

      <div class="metric-cell card-surface">
        <span class="m-label">濕度</span>
        <span class="m-val t-num">{current.humidity}%</span>
      </div>

      <div class="metric-cell card-surface wind-cell" title={windTooltip()}>
        <span class="m-label wind-label">
          <WindArrow
            deg={current.windDirectionDeg}
            directionLabel={current.windDirection}
            size={11}
          />
          <span>風力</span>
        </span>
        <span class="m-val t-num">{current.beaufort}</span>
        {#if current.windGustBeaufort}
          <span class="m-gust t-num">陣 {current.windGustBeaufort}</span>
        {/if}
      </div>

      <div class="metric-cell card-surface" title={current.uvLevel ?? '紫外線指數'}>
        <span class="m-label">紫外線</span>
        <span class="m-val t-num">
          {#if current.uvIndex !== null}
            {current.uvIndex} <small>{current.uvLevel?.replace('量級', '') ?? ''}</small>
          {:else}
            —
          {/if}
        </span>
      </div>
    </div>
  {/if}

  {#if aqi}
    <div class="aqi-card card-surface">
      <button
        type="button"
        class="aqi-row"
        onclick={() => (aqiExpanded = !aqiExpanded)}
        title="點擊展開污染物詳情（最近測站：{aqi.siteName}）"
      >
        <div class="aqi-left">
          <span class="aqi-dot" style:background={getAqiColor(aqi.aqi)}></span>
          <span class="aqi-label">AQI</span>
          <span class="aqi-score t-num" style:color={getAqiColor(aqi.aqi)}>{aqi.aqi}</span>
          <span class="aqi-status">{aqi.status}</span>
        </div>
        <div class="aqi-right t-caption t-num">
          {#if aqi.pm25 !== null}
            <span class="pm-chip">PM2.5 {aqi.pm25}</span>
          {/if}
          <span class="site-tag">{aqi.siteName} · {aqi.distanceKm}km</span>
        </div>
      </button>

      {#if aqiExpanded}
        <div class="aqi-detail">
          <div class="aqi-subgrid t-caption t-num">
            <span>PM2.5: <strong>{aqi.pm25 ?? '—'}</strong> μg/m³</span>
            <span>PM10: <strong>{aqi.pm10 ?? '—'}</strong> μg/m³</span>
            <span>O₃: <strong>{aqi.o3 ?? '—'}</strong> ppb</span>
          </div>
          <div class="aqi-foot">
            <span class="t-caption">環境部 {aqi.county}{aqi.siteName}站 · {aqi.publishTime.slice(11, 16) || '即時'}</span>
            <button
              type="button"
              class="aqi-link"
              onclick={() => onOpenAqiUrl(aqi.url)}
            >
              前往空品網 ↗
            </button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .hero-wrap {
    padding: 3px 14px 7px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .hero-main {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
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
    gap: 2px;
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
    max-width: 142px;
  }

  .live-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--surface-pill);
    color: var(--text-secondary);
    border: 1px solid var(--border-inner);
  }

  .live-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--status-good);
  }

  .hl-row {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .sep {
    color: var(--text-muted);
  }

  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
  }

  .metric-cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 5px 4px;
    gap: 1.5px;
  }

  .m-label {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    letter-spacing: 0.02em;
  }

  .wind-label {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .m-val {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
    white-space: nowrap;
    line-height: 1.2;
  }

  .m-val small {
    font-size: 0.78em;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .m-gust {
    font-size: calc(0.58rem * var(--font-scale));
    font-weight: 600;
    color: var(--accent-primary);
    line-height: 1.1;
    white-space: nowrap;
  }

  .aqi-card {
    overflow: hidden;
  }

  .aqi-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font-family: inherit;
    transition: background 140ms ease;
  }

  .aqi-row:hover {
    background: var(--surface-hover);
  }

  .aqi-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .aqi-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .aqi-label {
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--text-muted);
  }

  .aqi-score {
    font-size: var(--fs-body);
    font-weight: 700;
  }

  .aqi-status {
    font-size: var(--fs-caption);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .aqi-right {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .pm-chip {
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--surface-pill);
    color: var(--text-secondary);
  }

  .site-tag {
    color: var(--text-muted);
    white-space: nowrap;
  }

  .aqi-detail {
    padding: 7px 10px 8px;
    border-top: 1px solid var(--border-inner);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .aqi-subgrid {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    color: var(--text-secondary);
  }

  .aqi-subgrid strong {
    color: var(--text-primary);
    font-weight: 600;
  }

  .aqi-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .aqi-link {
    border: none;
    background: transparent;
    color: var(--accent-primary);
    font-size: var(--fs-caption);
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }

  .aqi-link:hover {
    text-decoration: underline;
  }
</style>
