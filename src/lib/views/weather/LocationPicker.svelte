<script lang="ts">
  import {
    autoDetectLocation,
    handleDragRegionMouseDown,
    listCounties,
    listTownships,
  } from '../../controllers/ipc';
  import type { TownshipInfo } from '../../models/weather';

  interface Props {
    currentCounty: string;
    currentTownship: string;
    onSelect: (county: string, township: string) => void;
    onClose: () => void;
  }

  let { currentCounty, currentTownship, onSelect, onClose }: Props = $props();

  let counties = $state<string[]>([]);
  let selectedCounty = $state('');
  let townships = $state<TownshipInfo[]>([]);
  let loadingTowns = $state(false);
  let query = $state('');

  let locating = $state(false);
  let locateFeedback = $state<{ ok: boolean; text: string } | null>(null);

  $effect(() => {
    if (!selectedCounty) {
      selectedCounty = currentCounty;
    }
  });

  $effect(() => {
    listCounties().then((c) => {
      counties = c;
    });
  });

  $effect(() => {
    const c = selectedCounty || currentCounty;
    loadingTowns = true;
    listTownships(c)
      .then((list) => {
        townships = list;
      })
      .finally(() => {
        loadingTowns = false;
      });
  });

  async function handleAutoLocate() {
    locating = true;
    locateFeedback = null;
    try {
      const detected = await autoDetectLocation();
      selectedCounty = detected.county;
      locateFeedback = {
        ok: true,
        text: `已定位：${detected.county} ${detected.township}（${detected.note}）`,
      };
      onSelect(detected.county, detected.township);
    } catch (err) {
      locateFeedback = {
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      };
    } finally {
      locating = false;
    }
  }

  const filteredTowns = $derived(() => {
    const q = query.trim().replace(/台/g, '臺');
    if (!q) return townships;
    return townships.filter((t) =>
      `${t.county}${t.township}`.replace(/台/g, '臺').includes(q),
    );
  });
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="選擇臺灣鄉鎮市區">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="sheet-header"
      data-tauri-drag-region
      onmousedown={handleDragRegionMouseDown}
    >
      <span class="t-title">選擇地區（臺灣 368 鄉鎮）</span>
      <button type="button" class="icon-btn" onclick={onClose} aria-label="關閉">
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </div>

    <div class="search-row">
      <input
        type="text"
        class="search-input"
        placeholder="篩選鄉鎮市區名稱（如：東區、竹北）..."
        bind:value={query}
      />
      <button
        type="button"
        class="locate-btn"
        onclick={handleAutoLocate}
        disabled={locating}
        title="嘗試依網路 IP 自動比對最近臺灣鄉鎮"
      >
        <svg
          class:spin={locating}
          viewBox="0 0 16 16"
          width="13"
          height="13"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <circle cx="8" cy="8" r="3.5" />
          <path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2" />
        </svg>
        <span>{locating ? '定位中' : '自動定位'}</span>
      </button>
    </div>

    {#if locateFeedback}
      <div class="locate-msg" class:ok={locateFeedback.ok} class:err={!locateFeedback.ok}>
        {locateFeedback.text}
      </div>
    {/if}

    <div class="picker-cols">
      <div class="col-counties thin-scroll">
        {#each counties as c (c)}
          <button
            type="button"
            class="county-item"
            class:active={c === selectedCounty}
            onclick={() => {
              selectedCounty = c;
              query = '';
            }}
          >
            {c}
          </button>
        {/each}
      </div>

      <div class="col-towns thin-scroll">
        {#if loadingTowns}
          <div class="loading-txt t-caption">載入 {selectedCounty} 鄉鎮清單中...</div>
        {:else if filteredTowns().length === 0}
          <div class="loading-txt t-caption">找不到符合的鄉鎮</div>
        {:else}
          <div class="town-grid">
            {#each filteredTowns() as t (t.geocode + t.township)}
              <button
                type="button"
                class="town-item"
                class:active={t.county === currentCounty && t.township === currentTownship}
                onclick={() => onSelect(t.county, t.township)}
              >
                {t.township}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 45;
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
    cursor: grab;
  }

  .sheet-header:active {
    cursor: grabbing;
  }

  .search-row {
    display: flex;
    gap: 6px;
    align-items: stretch;
  }

  .search-input {
    flex: 1;
    min-width: 0;
    padding: 6px 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-card);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-sub);
    outline: none;
  }

  .search-input:focus {
    border-color: var(--accent-primary);
  }

  .locate-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    padding: 0 9px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    cursor: pointer;
    transition: filter 130ms ease, transform 100ms ease;
  }

  .locate-btn:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .locate-btn:disabled {
    opacity: 0.65;
    cursor: wait;
  }

  .locate-msg {
    font-size: var(--fs-micro);
    padding: 5px 8px;
    border-radius: var(--radius-pill);
    line-height: 1.35;
  }

  .locate-msg.ok {
    background: rgba(52, 211, 153, 0.14);
    color: var(--status-good);
  }

  .locate-msg.err {
    background: var(--alert-red-bg);
    color: var(--alert-red-fg);
  }

  .picker-cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 92px 1fr;
    gap: 8px;
  }

  .col-counties,
  .col-towns {
    overflow-y: auto;
    padding-right: 2px;
  }

  .col-counties {
    display: flex;
    flex-direction: column;
    gap: 2px;
    border-right: 1px solid var(--border-inner);
    padding-right: 6px;
  }

  .county-item {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-sub);
    text-align: left;
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }

  .county-item:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .county-item.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-weight: 650;
  }

  .town-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  .town-item {
    border: 1px solid var(--border-inner);
    background: var(--surface-card);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-sub);
    padding: 7px 6px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    transition: background 120ms ease, border-color 120ms ease;
  }

  .town-item:hover {
    background: var(--surface-hover);
    border-color: var(--border-outer);
  }

  .town-item.active {
    background: var(--accent-soft);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    font-weight: 650;
  }

  .loading-txt {
    padding: 16px 8px;
    text-align: center;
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
