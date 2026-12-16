<script lang="ts">
  import {
    THEMES,
    type BackdropMode,
    type CornerStyle,
    type ThemeId,
  } from '../../models/settings';

  interface AppearanceValues {
    theme: ThemeId;
    backdropMode: BackdropMode;
    cornerStyle: CornerStyle;
    glassOpacity: number;
    glowColor: string;
    glowStrength: number;
    widgetScale: number;
    fontScale: number;
  }

  interface Props {
    values: AppearanceValues;
    onChange: (patch: Partial<AppearanceValues>) => void;
    compact?: boolean;
  }

  let { values, onChange, compact = false }: Props = $props();

  const GLOW_PRESETS = ['#60cdff', '#38f2b8', '#fbbf24', '#f472b6', '#c084fc', '#ffffff'];
</script>

<div class="appearance-wrap" class:compact>
  <div class="group-label">主題風格</div>
  <div class="theme-grid">
    {#each THEMES as th (th.id)}
      <button
        type="button"
        class="theme-card"
        class:selected={values.theme === th.id}
        onclick={() => onChange({ theme: th.id })}
      >
        <span class="swatch" style:background={th.swatchBg}>
          <span class="swatch-dot" style:background={th.swatchAccent}></span>
          <span class="swatch-aa" style:color={th.swatchText}>Aa</span>
        </span>
        <span class="th-name">{th.name}</span>
      </button>
    {/each}
  </div>

  <div class="group-label">背景模式與邊角</div>
  <div class="settings-group card-surface">
    <div class="seg-setting-row stacked">
      <div class="row-copy">
        <span class="row-title">底層背景模式</span>
        <span class="row-sub">系統霧面毛玻璃、純半透明，或完全透明搭配發光光暈</span>
      </div>
      <div class="seg-pills full">
        <button
          type="button"
          class="seg-pill"
          class:active={values.backdropMode === 'acrylic'}
          onclick={() => onChange({ backdropMode: 'acrylic' })}
        >
          毛玻璃
        </button>
        <button
          type="button"
          class="seg-pill"
          class:active={values.backdropMode === 'pure-glass'}
          onclick={() => onChange({ backdropMode: 'pure-glass' })}
        >
          半透明
        </button>
        <button
          type="button"
          class="seg-pill"
          class:active={values.backdropMode === 'transparent-glow'}
          onclick={() => onChange({ backdropMode: 'transparent-glow' })}
        >
          全透明+光暈
        </button>
      </div>
    </div>

    {#if values.backdropMode === 'transparent-glow'}
      <div class="glow-row">
        <span class="row-title">光暈色彩</span>
        <div class="swatches">
          {#each GLOW_PRESETS as col}
            <button
              type="button"
              class="color-dot"
              class:active={values.glowColor.toLowerCase() === col}
              style:background={col}
              onclick={() => onChange({ glowColor: col })}
              aria-label="選擇光暈色 {col}"
            ></button>
          {/each}
          <input
            type="color"
            class="color-picker"
            value={values.glowColor}
            oninput={(e) => onChange({ glowColor: e.currentTarget.value })}
            title="自訂光暈色彩"
          />
        </div>
      </div>

      <div class="slider-row">
        <div class="slider-top">
          <span class="row-title">光暈強度</span>
          <span class="row-val t-num">{Math.round(values.glowStrength * 100)}%</span>
        </div>
        <input
          type="range"
          min="0"
          max="1.5"
          step="0.05"
          value={values.glowStrength}
          oninput={(e) => onChange({ glowStrength: parseFloat(e.currentTarget.value) })}
        />
      </div>
    {/if}

    {#if values.backdropMode !== 'transparent-glow'}
      <div class="seg-setting-row">
        <div class="row-copy">
          <span class="row-title">視窗邊角</span>
          <span class="row-sub">與系統視窗外框精準對齊，避免毛玻璃凸角</span>
        </div>
        <div class="seg-pills">
          <button
            type="button"
            class="seg-pill"
            class:active={values.cornerStyle === 'rounded'}
            onclick={() => onChange({ cornerStyle: 'rounded' })}
          >
            圓角
          </button>
          <button
            type="button"
            class="seg-pill"
            class:active={values.cornerStyle === 'square'}
            onclick={() => onChange({ cornerStyle: 'square' })}
          >
            直角邊
          </button>
        </div>
      </div>
    {/if}
  </div>

  <div class="group-label">透明度與等比縮放</div>
  <div class="settings-group card-surface">
    {#if values.backdropMode !== 'transparent-glow'}
      <div class="slider-row">
        <div class="slider-top">
          <span class="row-title">背景不透明度</span>
          <span class="row-val t-num">{Math.round(values.glassOpacity * 100)}%</span>
        </div>
        <input
          type="range"
          min="0.0"
          max="0.98"
          step="0.02"
          value={values.glassOpacity}
          oninput={(e) => onChange({ glassOpacity: parseFloat(e.currentTarget.value) })}
        />
      </div>
    {/if}

    <div class="slider-row">
      <div class="slider-top">
        <span class="row-title">整體介面縮放（文字圖示同步）</span>
        <span class="row-val t-num">{Math.round(values.widgetScale * 100)}%</span>
      </div>
      <input
        type="range"
        min="0.75"
        max="1.25"
        step="0.05"
        value={values.widgetScale}
        oninput={(e) => onChange({ widgetScale: parseFloat(e.currentTarget.value) })}
      />
    </div>

    <div class="slider-row">
      <div class="slider-top">
        <span class="row-title">額外字體微調</span>
        <span class="row-val t-num">{Math.round(values.fontScale * 100)}%</span>
      </div>
      <input
        type="range"
        min="0.85"
        max="1.25"
        step="0.05"
        value={values.fontScale}
        oninput={(e) => onChange({ fontScale: parseFloat(e.currentTarget.value) })}
      />
    </div>
  </div>
</div>

<style>
  .appearance-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 2px 2px 0;
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 6px;
    border-radius: var(--radius-card);
    border: 1.5px solid var(--border-inner);
    background: var(--surface-card);
    color: var(--text-secondary);
    cursor: pointer;
    font-family: inherit;
    transition: border-color 140ms ease, background 140ms ease;
  }

  .theme-card:hover {
    background: var(--surface-hover);
  }

  .theme-card.selected {
    border-color: var(--accent-primary);
    color: var(--text-primary);
  }

  .swatch {
    width: 100%;
    height: 28px;
    border-radius: calc(var(--radius-card) - 4px);
    border: 1px solid rgba(255, 255, 255, 0.2);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 7px;
  }

  .swatch-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }

  .swatch-aa {
    font-size: 11px;
    font-weight: 700;
  }

  .th-name {
    font-size: var(--fs-micro);
    font-weight: 600;
    white-space: nowrap;
  }

  .settings-group {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .seg-setting-row,
  .slider-row,
  .glow-row {
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .seg-setting-row:last-child,
  .slider-row:last-child,
  .glow-row:last-child {
    border-bottom: none;
  }

  .seg-setting-row,
  .glow-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .seg-setting-row.stacked {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .row-title {
    font-size: var(--fs-sub);
    font-weight: 550;
    color: var(--text-primary);
  }

  .row-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    line-height: 1.3;
  }

  .seg-pills {
    display: inline-flex;
    flex-shrink: 0;
    gap: 2px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .seg-pills.full {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .seg-pill {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 8px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    white-space: nowrap;
    transition: background 140ms ease, color 140ms ease;
  }

  .seg-pill.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .swatches {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .color-dot {
    width: 17px;
    height: 17px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    padding: 0;
  }

  .color-dot.active {
    border-color: #ffffff;
    box-shadow: 0 0 0 1.5px var(--accent-primary);
  }

  .color-picker {
    width: 24px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--border-outer);
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .slider-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .slider-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .row-val {
    font-size: var(--fs-caption);
    font-weight: 650;
    color: var(--accent-primary);
  }

  input[type='range'] {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    outline: none;
    cursor: pointer;
  }

  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--accent-primary);
    border: 2px solid var(--surface-elevated);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    cursor: pointer;
  }

  .compact .swatch {
    height: 24px;
  }
</style>
