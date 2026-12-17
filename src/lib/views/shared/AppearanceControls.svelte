<script lang="ts">
  import { COLOR_PALETTE_PRESETS, type ColorPalettePreset } from '../../models/appearance';
  import {
    THEMES,
    type BackdropMode,
    type CornerStyle,
    type HoverFadeScope,
    type ThemeId,
  } from '../../models/settings';

  interface AppearanceValues {
    theme: ThemeId;
    backdropMode: BackdropMode;
    cornerStyle: CornerStyle;
    glassOpacity: number;
    glassBgColor?: string | null;
    accentPrimary?: string | null;
    accentSecondary?: string | null;
    glowColor: string;
    glowStrength: number;
    widgetScale: number;
    fontScale: number;
    hoverFadeEnabled: boolean;
    hoverFadeOpacity: number;
  }

  interface Props {
    values: AppearanceValues;
    onChange: (patch: Partial<AppearanceValues>) => void;
    hoverFadeScope?: HoverFadeScope;
    onChangeHoverFadeScope?: (scope: HoverFadeScope) => void;
    extraPalettes?: ColorPalettePreset[];
    compact?: boolean;
  }

  let {
    values,
    onChange,
    hoverFadeScope = 'single',
    onChangeHoverFadeScope,
    extraPalettes = [],
    compact = false,
  }: Props = $props();

  const allPalettes = $derived.by(() => {
    const seen = new Set(COLOR_PALETTE_PRESETS.map((p) => p.id));
    const extras = extraPalettes.filter((p) => p.id && !seen.has(p.id));
    return [...COLOR_PALETTE_PRESETS, ...extras];
  });

  const GLOW_PRESETS = ['#60cdff', '#38f2b8', '#fbbf24', '#f472b6', '#c084fc', '#ffffff'];
  const PRIMARY_SWATCHES = ['#60cdff', '#34d399', '#f472b6', '#fbbf24', '#a78bfa', '#2563eb'];
  const SECONDARY_SWATCHES = ['#a78bfa', '#38bdf8', '#c084fc', '#fb923c', '#34d399', '#81a1c1'];

  function normHex(v?: string | null): string | null {
    const t = v?.trim().toLowerCase();
    return t && t.length > 0 ? t : null;
  }

  function isPaletteActive(preset: ColorPalettePreset): boolean {
    return (
      normHex(values.glassBgColor) === normHex(preset.glassBgColor) &&
      normHex(values.accentPrimary) === normHex(preset.accentPrimary) &&
      normHex(values.accentSecondary) === normHex(preset.accentSecondary)
    );
  }

  function applyPalette(preset: ColorPalettePreset) {
    onChange({
      glassBgColor: preset.glassBgColor,
      accentPrimary: preset.accentPrimary,
      accentSecondary: preset.accentSecondary,
    });
  }

  const glassDisabled = $derived(values.backdropMode === 'transparent-glow');
  const activeGlassHex = $derived(normHex(values.glassBgColor));
  const activePrimaryHex = $derived(normHex(values.accentPrimary));
  const activeSecondaryHex = $derived(normHex(values.accentSecondary));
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

  <div class="group-label">配色群組與自訂色彩</div>
  <div class="settings-group card-surface">
    <div class="palette-section">
      <div class="row-copy">
        <span class="row-title">精選配色群組</span>
        <span class="row-sub">一鍵套用毛玻璃底色、主色與副色組合</span>
      </div>
      <div class="palette-grid">
        {#each allPalettes as preset (preset.id)}
          {@const selected = isPaletteActive(preset)}
          <button
            type="button"
            class="palette-chip"
            class:selected
            onclick={() => applyPalette(preset)}
            title={preset.name}
          >
            <span class="palette-dots" aria-hidden="true">
              <span
                class="p-dot bg-dot"
                style:background={preset.glassBgColor ?? 'linear-gradient(135deg, #273449, #60cdff)'}
              ></span>
              <span
                class="p-dot"
                style:background={preset.accentPrimary ?? 'var(--accent-primary)'}
              ></span>
              <span
                class="p-dot"
                style:background={preset.accentSecondary ?? 'var(--accent-secondary)'}
              ></span>
            </span>
            <span class="palette-name">{preset.name}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="color-row" class:disabled-row={glassDisabled}>
      <div class="row-copy">
        <span class="row-title">毛玻璃背景底色</span>
        <span class="row-sub">
          {#if glassDisabled}
            全透明+光暈模式下不套用底色
          {:else if activeGlassHex}
            自訂色 <span class="hex-tag t-num">{activeGlassHex.toUpperCase()}</span>
          {:else}
            跟隨目前主題預設底色
          {/if}
        </span>
      </div>
      <div class="color-controls">
        <input
          type="color"
          class="color-picker"
          disabled={glassDisabled}
          value={activeGlassHex ?? '#141a24'}
          oninput={(e) => onChange({ glassBgColor: e.currentTarget.value })}
          aria-label="選擇毛玻璃背景底色"
          title="自訂毛玻璃背景底色"
        />
        <button
          type="button"
          class="reset-btn"
          disabled={glassDisabled || !activeGlassHex}
          onclick={() => onChange({ glassBgColor: null })}
        >
          還原
        </button>
      </div>
    </div>

    <div class="color-row stacked-color">
      <div class="color-row-top">
        <div class="row-copy">
          <span class="row-title">主色 (Accent Primary)</span>
          <span class="row-sub">
            {#if activePrimaryHex}
              自訂色 <span class="hex-tag t-num">{activePrimaryHex.toUpperCase()}</span>
            {:else}
              按鈕、開關與重點數值跟隨主題預設
            {/if}
          </span>
        </div>
        <button
          type="button"
          class="reset-btn"
          disabled={!activePrimaryHex}
          onclick={() => onChange({ accentPrimary: null })}
        >
          還原
        </button>
      </div>
      <div class="swatches">
        {#each PRIMARY_SWATCHES as col (col)}
          <button
            type="button"
            class="color-dot"
            class:active={activePrimaryHex === col}
            style:background={col}
            onclick={() => onChange({ accentPrimary: col })}
            aria-label="選擇主色 {col}"
          ></button>
        {/each}
        <input
          type="color"
          class="color-picker"
          value={activePrimaryHex ?? '#60cdff'}
          oninput={(e) => onChange({ accentPrimary: e.currentTarget.value })}
          aria-label="自訂主色"
          title="自訂主色"
        />
      </div>
    </div>

    <div class="color-row stacked-color">
      <div class="color-row-top">
        <div class="row-copy">
          <span class="row-title">副色 (Accent Secondary)</span>
          <span class="row-sub">
            {#if activeSecondaryHex}
              自訂色 <span class="hex-tag t-num">{activeSecondaryHex.toUpperCase()}</span>
            {:else}
              輔助標籤、曲線與次重點跟隨主題預設
            {/if}
          </span>
        </div>
        <button
          type="button"
          class="reset-btn"
          disabled={!activeSecondaryHex}
          onclick={() => onChange({ accentSecondary: null })}
        >
          還原
        </button>
      </div>
      <div class="swatches">
        {#each SECONDARY_SWATCHES as col (col)}
          <button
            type="button"
            class="color-dot"
            class:active={activeSecondaryHex === col}
            style:background={col}
            onclick={() => onChange({ accentSecondary: col })}
            aria-label="選擇副色 {col}"
          ></button>
        {/each}
        <input
          type="color"
          class="color-picker"
          value={activeSecondaryHex ?? '#a78bfa'}
          oninput={(e) => onChange({ accentSecondary: e.currentTarget.value })}
          aria-label="自訂副色"
          title="自訂副色"
        />
      </div>
    </div>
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
          {#each GLOW_PRESETS as col (col)}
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

  <div class="group-label">滑鼠移入透明與自動穿透</div>
  <div class="settings-group card-surface">
    <label class="switch-row">
      <div class="row-copy">
        <span class="row-title">滑鼠移入變透明並自動穿透非按鈕區</span>
        <span class="row-sub">按鈕保持原色可點擊，並顯示專屬拖曳按鈕</span>
      </div>
      <span class="ios-switch" class:on={values.hoverFadeEnabled}>
        <input
          type="checkbox"
          checked={values.hoverFadeEnabled}
          onchange={(e) => onChange({ hoverFadeEnabled: e.currentTarget.checked })}
        />
        <span class="thumb"></span>
      </span>
    </label>

    {#if values.hoverFadeEnabled}
      {#if onChangeHoverFadeScope}
        <div class="seg-setting-row">
          <div class="row-copy">
            <span class="row-title">透明作用範圍</span>
            <span class="row-sub">
              {hoverFadeScope === 'all'
                ? '移入任一小工具時，全部小工具同步變透明並關閉模糊'
                : '僅讓目前滑鼠移入的單一小工具變透明並關閉模糊'}
            </span>
          </div>
          <div class="seg-pills">
            <button
              type="button"
              class="seg-pill"
              class:active={hoverFadeScope === 'single'}
              onclick={() => onChangeHoverFadeScope('single')}
            >
              單一視窗
            </button>
            <button
              type="button"
              class="seg-pill"
              class:active={hoverFadeScope === 'all'}
              onclick={() => onChangeHoverFadeScope('all')}
            >
              全部視窗
            </button>
          </div>
        </div>
      {/if}

      <div class="slider-row">
        <div class="slider-top">
          <span class="row-title">滑鼠移入時透明度</span>
          <span class="row-val t-num">{Math.round(values.hoverFadeOpacity * 100)}%</span>
        </div>
        <input
          type="range"
          min="0"
          max="0.85"
          step="0.05"
          value={values.hoverFadeOpacity}
          oninput={(e) => onChange({ hoverFadeOpacity: parseFloat(e.currentTarget.value) })}
        />
      </div>
    {/if}
  </div>
</div>

<style>
  .appearance-wrap {
    flex-shrink: 0;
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
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .palette-section,
  .color-row,
  .seg-setting-row,
  .slider-row,
  .glow-row,
  .switch-row {
    padding: 8px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .palette-section:last-child,
  .color-row:last-child,
  .seg-setting-row:last-child,
  .slider-row:last-child,
  .glow-row:last-child,
  .switch-row:last-child {
    border-bottom: none;
  }

  .palette-section {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .palette-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 5px;
  }

  .compact .palette-grid {
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
  }

  .palette-chip {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    cursor: pointer;
    transition: border-color 140ms ease, background 140ms ease, color 140ms ease;
    min-width: 0;
  }

  .palette-chip:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .palette-chip.selected {
    border-color: var(--accent-primary);
    background: var(--accent-soft);
    color: var(--text-primary);
  }

  .palette-dots {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  .p-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.35);
    margin-left: -3px;
  }

  .p-dot:first-child {
    margin-left: 0;
  }

  .p-dot.bg-dot {
    border-color: rgba(255, 255, 255, 0.48);
  }

  .palette-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .color-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .color-row.stacked-color {
    flex-direction: column;
    align-items: stretch;
    gap: 7px;
  }

  .color-row-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .color-row.disabled-row {
    opacity: 0.52;
  }

  .color-controls {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .hex-tag {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-secondary);
    background: var(--surface-pill);
    padding: 0 5px;
    border-radius: 4px;
    margin-left: 2px;
  }

  .reset-btn {
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 8px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    flex-shrink: 0;
    transition: background 130ms ease, color 130ms ease, border-color 130ms ease, opacity 130ms ease;
  }

  .reset-btn:hover:not(:disabled) {
    background: var(--surface-hover);
    border-color: var(--accent-primary);
    color: var(--text-primary);
  }

  .reset-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .seg-setting-row,
  .glow-row,
  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .switch-row {
    cursor: pointer;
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
    flex-wrap: wrap;
    gap: 6px;
  }

  .color-dot {
    width: 17px;
    height: 17px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    padding: 0;
    transition: transform 110ms ease, border-color 120ms ease;
  }

  .color-dot:hover {
    transform: scale(1.1);
  }

  .color-dot.active {
    border-color: #ffffff;
    box-shadow: 0 0 0 1.5px var(--accent-primary);
  }

  .color-picker {
    width: 26px;
    height: 22px;
    padding: 0;
    border: 1px solid var(--border-outer);
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
  }

  .color-picker:disabled {
    cursor: not-allowed;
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

  .ios-switch {
    position: relative;
    width: 38px;
    height: 22px;
    flex-shrink: 0;
    border-radius: 999px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    transition: background 180ms ease, border-color 180ms ease;
  }

  .ios-switch.on {
    background: var(--accent-primary);
    border-color: transparent;
  }

  .ios-switch input {
    position: absolute;
    opacity: 0;
    inset: 0;
    margin: 0;
    cursor: pointer;
  }

  .ios-switch .thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
    transition: transform 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .ios-switch.on .thumb {
    transform: translateX(16px);
  }

  .compact .swatch {
    height: 24px;
  }
</style>
