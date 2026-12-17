<script lang="ts">
  import { onMount } from 'svelte';
  import { handleDragRegionMouseDown, searchTickers } from '../../controllers/ipc';
  import type { TickerSearchItem, WatchlistItem } from '../../models/market';

  interface Props {
    existingIndices: WatchlistItem[];
    existingWatchlist: WatchlistItem[];
    onAddTicker: (item: WatchlistItem, target: 'index' | 'watchlist') => void;
    onPopoutTicker: (item: WatchlistItem) => void;
    onClose: () => void;
  }

  let {
    existingIndices,
    existingWatchlist,
    onAddTicker,
    onPopoutTicker,
    onClose,
  }: Props = $props();

  let query = $state('');
  let results = $state<TickerSearchItem[]>([]);
  let searching = $state(false);
  let targetGroup = $state<'watchlist' | 'index'>('watchlist');
  let inputEl = $state<HTMLInputElement | null>(null);
  let debounceTimer: ReturnType<typeof setTimeout> | undefined;

  async function runSearch(q: string) {
    searching = true;
    try {
      results = await searchTickers(q);
    } finally {
      searching = false;
    }
  }

  function handleInput() {
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      void runSearch(query);
    }, 200);
  }

  function isAlreadyAdded(symbol: string, target: 'watchlist' | 'index'): boolean {
    const list = target === 'index' ? existingIndices : existingWatchlist;
    const upper = symbol.toUpperCase();
    return list.some((i) => i.symbol.toUpperCase() === upper);
  }

  function handlePick(item: TickerSearchItem) {
    const dest: 'index' | 'watchlist' = item.isIndex && targetGroup === 'index' ? 'index' : targetGroup;
    onAddTicker(
      {
        symbol: item.symbol,
        name: item.name,
        region: item.region,
        isIndex: item.isIndex,
      },
      dest,
    );
  }

  onMount(() => {
    void runSearch('');
    inputEl?.focus();
    return () => {
      if (debounceTimer) clearTimeout(debounceTimer);
    };
  });
</script>

<div class="sheet-backdrop" role="dialog" aria-modal="true" aria-label="搜尋新增台美股或指數">
  <div class="sheet-card">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="sheet-header" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <span class="t-title">新增台美股與指數</span>
      <button type="button" class="done-btn" onclick={onClose}>完成</button>
    </div>

    <div class="search-controls">
      <input
        bind:this={inputEl}
        type="text"
        class="search-input"
        bind:value={query}
        oninput={handleInput}
        placeholder="輸入代號或名稱（例：2330、台積電、0050、NVDA、^SOX）"
      />
      <div class="target-seg" role="group" aria-label="加入位置">
        <button
          type="button"
          class="seg-btn"
          class:active={targetGroup === 'watchlist'}
          onclick={() => (targetGroup = 'watchlist')}
        >
          加入自選清單
        </button>
        <button
          type="button"
          class="seg-btn"
          class:active={targetGroup === 'index'}
          onclick={() => (targetGroup = 'index')}
        >
          加入頂部指數條
        </button>
      </div>
    </div>

    <div class="results-scroll thin-scroll">
      {#if searching && results.length === 0}
        <div class="empty-msg">搜尋中...</div>
      {:else if results.length === 0}
        <div class="empty-msg">找不到相符標的，台股可試著輸入 4 碼代號（如 2330）或完整美股代號</div>
      {:else}
        {#each results as item (item.symbol)}
          {@const added = isAlreadyAdded(item.symbol, targetGroup)}
          <div class="res-row">
            <div class="res-info">
              <div class="res-top">
                <span class="res-sym t-num">{item.symbol}</span>
                <span class="res-tag">{item.exchange}</span>
                {#if item.isIndex}
                  <span class="res-tag idx">指數</span>
                {/if}
              </div>
              <span class="res-name">{item.name}</span>
            </div>

            <div class="res-actions">
              <button
                type="button"
                class="pop-chip"
                onclick={() =>
                  onPopoutTicker({
                    symbol: item.symbol,
                    name: item.name,
                    region: item.region,
                    isIndex: item.isIndex,
                  })}
                title="直接開獨立視窗看 {item.name}"
              >
                ↗
              </button>
              <button
                type="button"
                class="add-chip"
                class:added
                disabled={added}
                onclick={() => handlePick(item)}
              >
                {added ? '已加入' : '+ 加入'}
              </button>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .sheet-backdrop {
    position: absolute;
    inset: 0;
    z-index: 40;
    background: var(--surface-elevated);
    display: flex;
    flex-direction: column;
  }

  .sheet-card {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .sheet-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 13px 8px;
    border-bottom: 1px solid var(--border-inner);
    cursor: grab;
    flex-shrink: 0;
  }

  .done-btn {
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent-primary);
    color: var(--accent-contrast);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 4px 11px;
    cursor: pointer;
  }

  .search-controls {
    padding: 9px 12px 7px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    border-bottom: 1px solid var(--border-inner);
    flex-shrink: 0;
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
    user-select: text;
  }

  .search-input:focus {
    border-color: var(--accent-primary);
  }

  .target-seg {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 3px;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    border: 1px solid var(--border-inner);
  }

  .seg-btn {
    border: none;
    border-radius: calc(var(--radius-pill) - 2px);
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 8px;
    cursor: pointer;
  }

  .seg-btn.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .results-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .empty-msg {
    padding: 22px 12px;
    text-align: center;
    font-size: var(--fs-caption);
    color: var(--text-muted);
  }

  .res-row {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 9px;
    border-radius: calc(var(--radius-card) - 2px);
    background: var(--surface-card);
    border: 1px solid var(--border-inner);
  }

  .res-info {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .res-top {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .res-sym {
    font-family: var(--font-mono);
    font-size: var(--fs-sub);
    font-weight: 700;
    color: var(--text-primary);
  }

  .res-tag {
    font-size: 9.5px;
    font-weight: 650;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--surface-pill);
    color: var(--text-muted);
  }

  .res-tag.idx {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .res-name {
    font-size: var(--fs-micro);
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .res-actions {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }

  .pop-chip,
  .add-chip {
    border: 1px solid var(--border-outer);
    border-radius: var(--radius-pill);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 4px 8px;
    cursor: pointer;
  }

  .add-chip:hover:not(:disabled),
  .pop-chip:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .add-chip.added {
    opacity: 0.55;
    cursor: default;
  }
</style>
