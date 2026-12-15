<script lang="ts">
  import { listCounties, listTownships } from '../api';
  import type { TownshipInfo } from '../types';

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
    <div class="sheet-header">
      <span class="t-title">選擇地區（臺灣 368 鄉鎮）</span>
      <button type="button" class="icon-btn" onclick={onClose} aria-label="關閉">
        <svg viewBox="0 0 18 18" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <line x1="5" y1="5" x2="13" y2="13" />
          <line x1="13" y1="5" x2="5" y2="13" />
        </svg>
      </button>
    </div>

    <input
      type="text"
      class="search-input"
      placeholder="篩選鄉鎮市區名稱（例如：東區、香山、竹北）..."
      bind:value={query}
    />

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
    gap: 10px;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .search-input {
    width: 100%;
    padding: 7px 10px;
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
</style>
