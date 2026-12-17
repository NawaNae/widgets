<script lang="ts">
  import { handleDragRegionMouseDown } from '../../controllers/ipc';
  import type { WeatherAlert } from '../../models/weather';
  import { getAlertSvg } from '../../weatherIcons';

  interface Props {
    selectedAlert: WeatherAlert | null;
    matchedAlerts: WeatherAlert[];
    allActiveAlerts: WeatherAlert[];
    locationLabel: string;
    onClose: () => void;
    onOpenUrl: (url: string) => void;
  }

  let {
    selectedAlert,
    matchedAlerts,
    allActiveAlerts,
    locationLabel,
    onClose,
    onOpenUrl,
  }: Props = $props();

  let scope = $state<'local' | 'all'>('local');
  let activeId = $state<string | null>(null);

  $effect(() => {
    if (selectedAlert) {
      scope = selectedAlert.matchedReason ? 'local' : 'all';
      activeId = selectedAlert.id;
    } else if (matchedAlerts.length > 0) {
      scope = 'local';
      activeId = matchedAlerts[0].id;
    } else {
      scope = 'all';
      activeId = allActiveAlerts[0]?.id ?? null;
    }
  });

  const list = $derived(scope === 'local' ? matchedAlerts : allActiveAlerts);
  const current = $derived(
    list.find((a) => a.id === activeId) ?? list[0] ?? null,
  );
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="氣象警特報詳情">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <div class="sheet-title-group">
        <span class="t-title">氣象警特報</span>
        <span class="t-caption">{locationLabel}</span>
      </div>
      <button type="button" class="icon-btn" onclick={onClose} aria-label="關閉">
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </div>

    <div class="seg-row">
      <button
        type="button"
        class="seg-btn"
        class:active={scope === 'local'}
        onclick={() => (scope = 'local')}
      >
        目前地區 ({matchedAlerts.length})
      </button>
      <button
        type="button"
        class="seg-btn"
        class:active={scope === 'all'}
        onclick={() => (scope = 'all')}
      >
        全臺生效 ({allActiveAlerts.length})
      </button>
    </div>

    <div class="sheet-body thin-scroll">
      {#if list.length === 0}
        <div class="empty-state">
          <div class="empty-ico">✓</div>
          <div class="t-body">目前所在地無生效中的警特報</div>
          <div class="t-caption">系統已自動依鄉鎮代碼與沿海／平地／山區範圍精準比對</div>
        </div>
      {:else}
        {#if list.length > 1}
          <div class="alert-tabs thin-scroll">
            {#each list as item (item.id)}
              <button
                type="button"
                class="alert-tab sev-{item.severity}"
                class:selected={current?.id === item.id}
                onclick={() => (activeId = item.id)}
              >
                {item.event}
              </button>
            {/each}
          </div>
        {/if}

        {#if current}
          <div class="alert-detail">
            <div class="ad-head">
              <span class="ad-icon sev-{current.severity}">
                {@html getAlertSvg(current.headline + current.event)}
              </span>
              <div>
                <div class="ad-title">{current.headline}</div>
                <div class="ad-meta t-caption">
                  {current.severityLabel} · {current.effective} ～ {current.expires}
                </div>
              </div>
            </div>

            {#if current.matchedReason}
              <div class="match-pill">{current.matchedReason}</div>
            {:else}
              <div class="nomatch-pill">未涵蓋 {locationLabel}（僅供全臺參考）</div>
            {/if}

            <div class="ad-section">
              <div class="sec-label">特報內容</div>
              <p class="sec-text">{current.description}</p>
            </div>

            {#if current.instruction}
              <div class="ad-section">
                <div class="sec-label">防範注意</div>
                <p class="sec-text">{current.instruction}</p>
              </div>
            {/if}

            {#if current.affectedAreas.length > 0}
              <div class="ad-section">
                <div class="sec-label">警戒涵蓋範圍 ({current.affectedAreas.length})</div>
                <div class="area-chips">
                  {#each current.affectedAreas.slice(0, 18) as area}
                    <span class="area-chip">{area}</span>
                  {/each}
                  {#if current.affectedAreas.length > 18}
                    <span class="area-chip muted">+{current.affectedAreas.length - 18} 區</span>
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      {/if}
    </div>

    {#if current}
      <div class="sheet-footer">
        <span class="t-caption">{current.source}</span>
        <button
          type="button"
          class="primary-btn"
          onclick={() => onOpenUrl(current.webUrl)}
        >
          前往氣象署網頁 ↗
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 40;
    display: flex;
    flex-direction: column;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    overflow: hidden;
  }

  .sheet-card {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 12px 14px;
    gap: 10px;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: grab;
  }

  .sheet-header:active {
    cursor: grabbing;
  }

  .sheet-title-group {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .seg-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 3px;
    background: var(--surface-card);
    border: 1px solid var(--border-inner);
    border-radius: var(--radius-pill);
  }

  .seg-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    padding: 5px 8px;
    border-radius: calc(var(--radius-pill) - 2px);
    cursor: pointer;
    transition: background 140ms ease, color 140ms ease;
  }

  .seg-btn.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .sheet-body {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-right: 2px;
  }

  .empty-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 6px;
    padding: 24px 12px;
  }

  .empty-ico {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(52, 211, 153, 0.16);
    color: var(--status-good);
    font-weight: 700;
  }

  .alert-tabs {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    padding-bottom: 2px;
  }

  .alert-tab {
    border: 1px solid var(--border-inner);
    background: var(--surface-card);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 999px;
    cursor: pointer;
    white-space: nowrap;
  }

  .alert-tab.selected {
    border-color: currentColor;
  }

  .ad-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .ad-icon {
    width: 34px;
    height: 34px;
    border-radius: var(--radius-card);
    border: 1px solid transparent;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .ad-icon :global(svg) {
    width: 19px;
    height: 19px;
  }

  .sev-yellow {
    background: var(--alert-yellow-bg);
    color: var(--alert-yellow-fg);
    border-color: var(--alert-yellow-bd);
  }
  .sev-orange {
    background: var(--alert-orange-bg);
    color: var(--alert-orange-fg);
    border-color: var(--alert-orange-bd);
  }
  .sev-red {
    background: var(--alert-red-bg);
    color: var(--alert-red-fg);
    border-color: var(--alert-red-bd);
  }
  .sev-info {
    background: var(--alert-info-bg);
    color: var(--alert-info-fg);
    border-color: var(--alert-info-bd);
  }

  .ad-title {
    font-size: var(--fs-title);
    font-weight: 650;
    color: var(--text-primary);
  }

  .match-pill,
  .nomatch-pill {
    margin-top: 8px;
    font-size: var(--fs-caption);
    font-weight: 600;
    padding: 5px 9px;
    border-radius: var(--radius-pill);
  }

  .match-pill {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .nomatch-pill {
    background: var(--surface-card);
    color: var(--text-muted);
  }

  .ad-section {
    margin-top: 10px;
  }

  .sec-label {
    font-size: var(--fs-micro);
    font-weight: 650;
    color: var(--text-muted);
    letter-spacing: 0.04em;
    margin-bottom: 4px;
  }

  .sec-text {
    margin: 0;
    font-size: var(--fs-sub);
    color: var(--text-secondary);
    line-height: 1.55;
    white-space: pre-line;
  }

  .area-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .area-chip {
    font-size: var(--fs-micro);
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--surface-pill);
    color: var(--text-secondary);
  }

  .area-chip.muted {
    color: var(--text-muted);
  }

  .sheet-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 8px;
    border-top: 1px solid var(--border-inner);
  }

  .primary-btn {
    border: none;
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 6px 12px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    transition: filter 140ms ease, transform 110ms ease;
  }

  .primary-btn:hover {
    filter: brightness(1.08);
  }

  .primary-btn:active {
    transform: scale(0.96);
  }
</style>
