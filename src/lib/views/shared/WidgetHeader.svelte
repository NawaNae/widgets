<script lang="ts">
  import { handleDragRegionMouseDown } from '../../controllers/ipc';
  import type { WeatherAlert } from '../../models/weather';
  import { getAlertSvg } from '../../weatherIcons';
  import HoverDragButton from './HoverDragButton.svelte';

  interface Props {
    county: string;
    township: string;
    alerts: WeatherAlert[];
    allActiveAlerts: WeatherAlert[];
    alwaysOnTop: boolean;
    hoverFadeEnabled?: boolean;
    loading: boolean;
    onOpenLocation: () => void;
    onSelectAlert: (alert: WeatherAlert) => void;
    onOpenAllAlerts: () => void;
    onTogglePin: () => void;
    onRefresh: () => void;
    onOpenSettings: () => void;
    onHide: () => void;
  }

  let {
    county,
    township,
    alerts,
    allActiveAlerts,
    alwaysOnTop,
    hoverFadeEnabled = false,
    loading,
    onOpenLocation,
    onSelectAlert,
    onOpenAllAlerts,
    onTogglePin,
    onRefresh,
    onOpenSettings,
    onHide,
  }: Props = $props();

  let hoveredAlert = $state<WeatherAlert | null>(null);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="header" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
  <div class="header-left">
    {#if hoverFadeEnabled}
      <span class="hover-reveal-controls">
        <HoverDragButton compact={true} />
      </span>
    {/if}
    <button
      type="button"
      class="loc-btn"
      data-hover-keep="true"
      onclick={onOpenLocation}
      title="切換臺灣縣市與鄉鎮市區（支援自動定位）"
    >
      <svg class="loc-pin" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
        <path d="M8 14s4.5-4.1 4.5-7.6A4.5 4.5 0 1 0 3.5 6.4C3.5 9.9 8 14 8 14Z" />
        <circle cx="8" cy="6.4" r="1.5" fill="currentColor" stroke="none" />
      </svg>
      <span class="loc-text">
        <span class="loc-county">{county}</span>
        <span class="loc-dot">·</span>
        <span class="loc-town">{township}</span>
      </span>
      <svg class="chev" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6">
        <path d="M3 4.5 6 7.5 9 4.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>
  </div>

  <div class="header-right">
    {#if alerts.length > 0}
      <div class="alert-group">
        {#each alerts.slice(0, 3) as alert (alert.id)}
          <div
            class="alert-wrap"
            role="presentation"
            onmouseenter={() => (hoveredAlert = alert)}
            onmouseleave={() => {
              if (hoveredAlert?.id === alert.id) hoveredAlert = null;
            }}
          >
            <button
              type="button"
              class="alert-badge sev-{alert.severity}"
              data-hover-keep="true"
              onclick={() => onSelectAlert(alert)}
              aria-label={alert.headline}
            >
              <span class="alert-ico">{@html getAlertSvg(alert.headline + alert.event)}</span>
              {#if alert.severity === 'red' || alert.severity === 'orange'}
                <span class="pulse-ring"></span>
              {/if}
            </button>

            {#if hoveredAlert?.id === alert.id}
              <div class="alert-tooltip" role="tooltip">
                <div class="tt-head">
                  <span class="tt-pill sev-{alert.severity}">{alert.severityLabel}</span>
                  <span class="tt-title">{alert.headline}</span>
                </div>
                {#if alert.matchedReason}
                  <div class="tt-reason">{alert.matchedReason}</div>
                {/if}
                <p class="tt-desc">{alert.description}</p>
                <div class="tt-foot">點擊檢視完整特報或前往氣象署網頁</div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {:else if allActiveAlerts.length > 0}
      <button
        type="button"
        class="icon-btn national-btn hover-reveal-controls"
        data-hover-keep="true"
        onclick={onOpenAllAlerts}
        title="目前所在地無警特報（全臺現有 {allActiveAlerts.length} 則特報，點擊檢視）"
        aria-label="檢視全臺即時警特報"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6">
          <path d="M9 2.5 14.5 5v4.3c0 3.4-2.3 5.7-5.5 6.7-3.2-1-5.5-3.3-5.5-6.7V5L9 2.5Z" stroke-linejoin="round" />
          <path d="M6.8 9.2 8.3 10.7 11.4 7.5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
    {/if}

    <div class="controls hover-reveal-controls">
      <button
        type="button"
        class="icon-btn"
        class:active={alwaysOnTop}
        data-hover-keep="true"
        onclick={onTogglePin}
        title={alwaysOnTop ? '取消視窗置頂' : '視窗置頂 (Always on Top)'}
        aria-label="切換視窗置頂"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M6.5 3.5h5l-.8 4.2 2.3 2.3v1.2H5v-1.2l2.3-2.3-.8-4.2Z" fill={alwaysOnTop ? 'currentColor' : 'none'} />
          <line x1="9" y1="11.2" x2="9" y2="15.2" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-btn"
        data-hover-keep="true"
        onclick={onRefresh}
        disabled={loading}
        title="重新整理氣象與空品資料"
        aria-label="立即更新"
      >
        <svg
          class:spin={loading}
          viewBox="0 0 18 18"
          width="14"
          height="14"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M14.5 9a5.5 5.5 0 1 1-1.4-3.7" />
          <path d="M14.5 3.5v2.6h-2.6" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-btn"
        data-hover-keep="true"
        onclick={onOpenSettings}
        title="開啟天氣小工具設定"
        aria-label="設定"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="9" cy="9" r="2.4" />
          <path d="M9 2.6v1.6M9 13.8v1.6M2.6 9h1.6M13.8 9h1.6M4.5 4.5l1.1 1.1M12.4 12.4l1.1 1.1M13.5 4.5l-1.1 1.1M5.6 12.4l-1.1 1.1" />
        </svg>
      </button>

      <button
        type="button"
        class="icon-btn close-btn"
        data-hover-keep="true"
        onclick={onHide}
        title="隱藏至系統匣"
        aria-label="隱藏至系統匣"
      >
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </div>
  </div>
</header>

<style>
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 9px 11px 5px;
    cursor: grab;
    position: relative;
    z-index: 20;
  }

  .header:active {
    cursor: grabbing;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  .loc-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    padding: 4px 8px 4px 6px;
    border: 1px solid transparent;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-primary);
    font-family: var(--font-display);
    font-size: var(--fs-title);
    font-weight: 600;
    cursor: pointer;
    transition: background 140ms ease, border-color 140ms ease;
  }

  .loc-btn:hover {
    background: var(--surface-hover);
    border-color: var(--border-inner);
  }

  .loc-pin {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    color: var(--accent-primary);
  }

  .loc-text {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .loc-county {
    font-weight: 500;
    color: var(--text-secondary);
    font-size: 0.9em;
  }

  .loc-dot {
    color: var(--text-muted);
    font-weight: 400;
  }

  .loc-town {
    font-weight: 650;
    color: var(--text-primary);
  }

  .chev {
    width: 11px;
    height: 11px;
    flex-shrink: 0;
    color: var(--text-muted);
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .alert-group {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-right: 2px;
  }

  .alert-wrap {
    position: relative;
  }

  .alert-badge {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    cursor: pointer;
    padding: 0;
    transition: transform 120ms ease, filter 140ms ease;
  }

  .alert-badge:hover {
    transform: translateY(-1px);
    filter: brightness(1.1);
  }

  .alert-badge:active {
    transform: scale(0.93);
  }

  .alert-ico {
    width: 15px;
    height: 15px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .alert-badge.sev-yellow,
  .tt-pill.sev-yellow {
    background: var(--alert-yellow-bg);
    color: var(--alert-yellow-fg);
    border-color: var(--alert-yellow-bd);
  }

  .alert-badge.sev-orange,
  .tt-pill.sev-orange {
    background: var(--alert-orange-bg);
    color: var(--alert-orange-fg);
    border-color: var(--alert-orange-bd);
  }

  .alert-badge.sev-red,
  .tt-pill.sev-red {
    background: var(--alert-red-bg);
    color: var(--alert-red-fg);
    border-color: var(--alert-red-bd);
  }

  .alert-badge.sev-info,
  .tt-pill.sev-info {
    background: var(--alert-info-bg);
    color: var(--alert-info-fg);
    border-color: var(--alert-info-bd);
  }

  .pulse-ring {
    position: absolute;
    inset: -2px;
    border-radius: inherit;
    border: 1.5px solid currentColor;
    opacity: 0.55;
    animation: pulse-alert 2.2s ease-out infinite;
    pointer-events: none;
  }

  @keyframes pulse-alert {
    0% {
      transform: scale(0.95);
      opacity: 0.65;
    }
    70% {
      transform: scale(1.22);
      opacity: 0;
    }
    100% {
      transform: scale(1.22);
      opacity: 0;
    }
  }

  .alert-tooltip {
    position: absolute;
    top: calc(100% + 8px);
    right: -32px;
    width: 248px;
    padding: 10px 12px;
    border-radius: var(--radius-card);
    background: var(--surface-elevated);
    border: 1px solid var(--border-outer);
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.52);
    z-index: 60;
    pointer-events: none;
    text-align: left;
  }

  .tt-head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-bottom: 4px;
  }

  .tt-pill {
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid transparent;
  }

  .tt-title {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .tt-reason {
    font-size: var(--fs-micro);
    color: var(--accent-primary);
    margin-bottom: 5px;
  }

  .tt-desc {
    margin: 0;
    font-size: var(--fs-caption);
    color: var(--text-secondary);
    line-height: 1.45;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .tt-foot {
    margin-top: 6px;
    font-size: var(--fs-micro);
    color: var(--text-muted);
  }

  .national-btn {
    color: var(--status-good);
    opacity: 0.85;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 1px;
  }

  .close-btn:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.2));
    color: var(--close-hover-fg, #fca5a5);
  }

  .spin {
    animation: spin 0.85s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
