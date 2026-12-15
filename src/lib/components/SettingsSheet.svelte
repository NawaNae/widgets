<script lang="ts">
  import { THEMES, type AppSettings, type ThemeId } from '../types';

  interface Props {
    settings: AppSettings;
    onUpdate: (patch: Partial<AppSettings>) => void;
    onClose: () => void;
  }

  let { settings, onUpdate, onClose }: Props = $props();

  let showApiKeys = $state(false);

  function setTheme(id: ThemeId) {
    onUpdate({ theme: id });
  }
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="小工具設定">
  <div class="sheet-card">
    <div class="sheet-header">
      <span class="t-title">設定</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="settings-scroll thin-scroll">
      <!-- Group 1: Visual Theme Picker -->
      <div class="group-label">主題風格</div>
      <div class="theme-grid">
        {#each THEMES as th (th.id)}
          <button
            type="button"
            class="theme-card"
            class:selected={settings.theme === th.id}
            onclick={() => setTheme(th.id)}
          >
            <span class="swatch" style:background={th.swatchBg}>
              <span class="swatch-dot" style:background={th.swatchAccent}></span>
              <span class="swatch-aa" style:color={th.swatchText}>Aa</span>
            </span>
            <span class="th-name">{th.name}</span>
          </button>
        {/each}
      </div>

      <!-- Group 2: Mobile-Style Range Sliders (Bars) -->
      <div class="group-label">顯示與尺寸</div>
      <div class="settings-group card-surface">
        <div class="slider-row">
          <div class="slider-top">
            <span class="row-title">毛玻璃不透明度</span>
            <span class="row-val t-num">{Math.round(settings.glassOpacity * 100)}%</span>
          </div>
          <input
            type="range"
            min="0.45"
            max="0.98"
            step="0.02"
            value={settings.glassOpacity}
            oninput={(e) => onUpdate({ glassOpacity: parseFloat(e.currentTarget.value) })}
          />
        </div>

        <div class="slider-row">
          <div class="slider-top">
            <span class="row-title">字體大小</span>
            <span class="row-val t-num">{Math.round(settings.fontScale * 100)}%</span>
          </div>
          <input
            type="range"
            min="0.85"
            max="1.25"
            step="0.05"
            value={settings.fontScale}
            oninput={(e) => onUpdate({ fontScale: parseFloat(e.currentTarget.value) })}
          />
        </div>

        <div class="slider-row">
          <div class="slider-top">
            <span class="row-title">介面縮放</span>
            <span class="row-val t-num">{Math.round(settings.widgetScale * 100)}%</span>
          </div>
          <input
            type="range"
            min="0.85"
            max="1.2"
            step="0.05"
            value={settings.widgetScale}
            oninput={(e) => onUpdate({ widgetScale: parseFloat(e.currentTarget.value) })}
          />
        </div>
      </div>

      <!-- Group 3: Mobile-Style Switch Toggles -->
      <div class="group-label">視窗與系統</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">視窗置頂 (Always on Top)</span>
            <span class="row-sub">讓天氣小工具保持顯示在最上層</span>
          </div>
          <span class="ios-switch" class:on={settings.alwaysOnTop}>
            <input
              type="checkbox"
              checked={settings.alwaysOnTop}
              onchange={(e) => onUpdate({ alwaysOnTop: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">開機自動啟動</span>
            <span class="row-sub">登入系統時於背景自動啟動</span>
          </div>
          <span class="ios-switch" class:on={settings.autostart}>
            <input
              type="checkbox"
              checked={settings.autostart}
              onchange={(e) => onUpdate({ autostart: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">關閉時常駐系統匣</span>
            <span class="row-sub">點擊 ✕ 隱藏至工作列右下角圖示</span>
          </div>
          <span class="ios-switch" class:on={settings.closeToTray}>
            <input
              type="checkbox"
              checked={settings.closeToTray}
              onchange={(e) => onUpdate({ closeToTray: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>
      </div>

      <!-- Group 4: Weather & API Behavior -->
      <div class="group-label">氣象資料</div>
      <div class="settings-group card-surface">
        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">優先顯示最近即時測站</span>
            <span class="row-sub">混用氣象署 10 分鐘觀測站氣溫與濕度</span>
          </div>
          <span class="ios-switch" class:on={settings.useLiveObs}>
            <input
              type="checkbox"
              checked={settings.useLiveObs}
              onchange={(e) => onUpdate({ useLiveObs: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <label class="switch-row">
          <div class="row-copy">
            <span class="row-title">顯示詳細氣象指標</span>
            <span class="row-sub">降雨機率、濕度、風力與紫外線格</span>
          </div>
          <span class="ios-switch" class:on={settings.showExtraMetrics}>
            <input
              type="checkbox"
              checked={settings.showExtraMetrics}
              onchange={(e) => onUpdate({ showExtraMetrics: e.currentTarget.checked })}
            />
            <span class="thumb"></span>
          </span>
        </label>

        <div class="slider-row">
          <div class="slider-top">
            <span class="row-title">自動更新頻率</span>
            <span class="row-val t-num">每 {settings.refreshMinutes} 分鐘</span>
          </div>
          <input
            type="range"
            min="5"
            max="60"
            step="5"
            value={settings.refreshMinutes}
            oninput={(e) => onUpdate({ refreshMinutes: parseInt(e.currentTarget.value, 10) })}
          />
        </div>
      </div>

      <!-- Optional API Keys -->
      <button
        type="button"
        class="api-toggle"
        onclick={() => (showApiKeys = !showApiKeys)}
      >
        <span>進階：自訂 API 金鑰（選填，預設免申請即可使用）</span>
        <span>{showApiKeys ? '▴' : '▾'}</span>
      </button>

      {#if showApiKeys}
        <div class="settings-group card-surface api-fields">
          <label class="field-item">
            <span class="row-sub">環境部 MOENV AQI API Key（留空使用免費公開金鑰）</span>
            <input
              type="text"
              class="text-input"
              placeholder="選填..."
              value={settings.moenvApiKey}
              onchange={(e) => onUpdate({ moenvApiKey: e.currentTarget.value.trim() })}
            />
          </label>
          <label class="field-item">
            <span class="row-sub">氣象署 CWA OpenData Key（留空使用官方 AWS S3 免金鑰源）</span>
            <input
              type="text"
              class="text-input"
              placeholder="選填..."
              value={settings.cwaApiKey}
              onchange={(e) => onUpdate({ cwaApiKey: e.currentTarget.value.trim() })}
            />
          </label>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 50;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    overflow: hidden;
  }

  .sheet-card {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 12px 14px;
    gap: 8px;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 2px;
  }

  .done-btn {
    border: none;
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-sub);
    font-weight: 650;
    padding: 4px 12px;
    border-radius: 999px;
    cursor: pointer;
    transition: filter 130ms ease, transform 100ms ease;
  }

  .done-btn:hover {
    filter: brightness(1.1);
  }
  .done-btn:active {
    transform: scale(0.95);
  }

  .settings-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-right: 4px;
    padding-bottom: 10px;
  }

  .group-label {
    flex-shrink: 0;
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.05em;
    padding: 4px 2px 0;
  }

  .theme-grid {
    flex-shrink: 0;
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
    transition: border-color 140ms ease, transform 120ms ease, background 140ms ease;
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
    height: 30px;
    border-radius: calc(var(--radius-card) - 4px);
    border: 1px solid rgba(255, 255, 255, 0.2);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 7px;
  }

  .swatch-dot {
    width: 8px;
    height: 8px;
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

  .switch-row,
  .slider-row {
    padding: 9px 11px;
    border-bottom: 1px solid var(--border-inner);
  }

  .switch-row:last-child,
  .slider-row:last-child {
    border-bottom: none;
  }

  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    cursor: pointer;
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

  /* Tactile Mobile-Style Pill Switch */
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

  /* Mobile-Style Range Slider Bar */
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
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--accent-primary);
    border: 2px solid var(--surface-elevated);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35);
    cursor: pointer;
    transition: transform 120ms ease;
  }

  input[type='range']::-webkit-slider-thumb:hover {
    transform: scale(1.12);
  }

  .api-toggle {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 8px 6px;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    cursor: pointer;
  }

  .api-toggle:hover {
    color: var(--text-secondary);
  }

  .api-fields {
    padding: 10px 11px;
    gap: 8px;
  }

  .field-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .text-input {
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-caption);
    outline: none;
  }

  .text-input:focus {
    border-color: var(--accent-primary);
  }
</style>
