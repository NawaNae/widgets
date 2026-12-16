<script module lang="ts">
  export interface StopwatchLap {
    index: number;
    totalMs: number;
    deltaMs: number;
  }

  export interface StopwatchRuntime {
    running: boolean;
    accumulatedMs: number;
    startedAtMs: number | null;
    laps: StopwatchLap[];
  }
</script>

<script lang="ts">
  import { formatStopwatchMs } from '../../models/clock';
  import type { StopwatchItem } from '../../models/settings';

  interface Props {
    stopwatches: StopwatchItem[];
    runtimes: Record<string, StopwatchRuntime>;
    nowMs: number;
    onAdd: () => void;
    onRename: (id: string, label: string) => void;
    onToggle: (id: string) => void;
    onLap: (id: string) => void;
    onReset: (id: string) => void;
    onDelete: (id: string) => void;
  }

  let {
    stopwatches,
    runtimes,
    nowMs,
    onAdd,
    onRename,
    onToggle,
    onLap,
    onReset,
    onDelete,
  }: Props = $props();

  let expandedLaps = $state<Record<string, boolean>>({});

  function getElapsedMs(id: string): number {
    const rt = runtimes[id];
    if (!rt) return 0;
    if (rt.running && rt.startedAtMs !== null) {
      return rt.accumulatedMs + Math.max(0, nowMs - rt.startedAtMs);
    }
    return rt.accumulatedMs;
  }

  function toggleLapsView(id: string) {
    expandedLaps = { ...expandedLaps, [id]: !expandedLaps[id] };
  }

  const runningCount = $derived(
    stopwatches.filter((sw) => runtimes[sw.id]?.running).length,
  );
</script>

<div class="panel-root">
  <div class="panel-header">
    <div class="header-left">
      <span class="panel-title">碼表</span>
      {#if runningCount > 0}
        <span class="count-pill running t-num">{runningCount} 計時中</span>
      {:else if stopwatches.length > 0}
        <span class="count-pill t-num">{stopwatches.length}</span>
      {/if}
    </div>
    <button type="button" class="add-btn" data-hover-keep="true" onclick={onAdd}>
      + 新增碼表
    </button>
  </div>

  <div class="panel-scroll thin-scroll">
    {#if stopwatches.length === 0}
      <div class="empty-card card-surface">
        <span class="empty-title">尚無碼表</span>
        <span class="empty-sub">支援多組獨立碼表與計圈紀錄，切換回時鐘仍持續計時</span>
        <button type="button" class="btn-primary" onclick={onAdd}>+ 新增碼表</button>
      </div>
    {:else}
      {#each stopwatches as sw (sw.id)}
        {@const rt = runtimes[sw.id]}
        {@const running = Boolean(rt?.running)}
        {@const elapsed = getElapsedMs(sw.id)}
        {@const laps = rt?.laps ?? []}
        {@const lapsOpen = Boolean(expandedLaps[sw.id])}

        <div class="sw-card card-surface" class:running>
          <div class="sw-top">
            <input
              type="text"
              class="sw-label-input"
              value={sw.label}
              maxlength="24"
              aria-label="碼表名稱"
              onchange={(e) => onRename(sw.id, e.currentTarget.value.trim() || '碼表')}
            />
            <button
              type="button"
              class="mini-icon-btn danger"
              onclick={() => onDelete(sw.id)}
              title="刪除碼表"
              aria-label="刪除碼表"
            >
              <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                <path d="M3.5 4.5h9M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M5 4.5l.6 8.2a.8.8 0 0 0 .8.8h3.2a.8.8 0 0 0 .8-.8l.6-8.2" />
              </svg>
            </button>
          </div>

          <div class="sw-display t-num" class:active={running}>
            {formatStopwatchMs(elapsed)}
          </div>

          <div class="sw-actions">
            <button
              type="button"
              class="act-btn primary"
              class:pause={running}
              onclick={() => onToggle(sw.id)}
            >
              {running ? '暫停' : elapsed > 0 ? '繼續' : '開始'}
            </button>
            <button
              type="button"
              class="act-btn"
              disabled={!running}
              onclick={() => {
                onLap(sw.id);
                if (!expandedLaps[sw.id]) {
                  expandedLaps = { ...expandedLaps, [sw.id]: true };
                }
              }}
            >
              計圈
            </button>
            <button
              type="button"
              class="act-btn"
              disabled={elapsed === 0 && laps.length === 0}
              onclick={() => onReset(sw.id)}
            >
              重設
            </button>
          </div>

          {#if laps.length > 0}
            <div class="laps-section">
              <button
                type="button"
                class="laps-toggle"
                onclick={() => toggleLapsView(sw.id)}
                aria-expanded={lapsOpen}
              >
                <span>計圈紀錄 ({laps.length})</span>
                <span class="chev">{lapsOpen ? '▲' : '▼'}</span>
              </button>

              {#if lapsOpen}
                <div class="laps-list thin-scroll">
                  {#each laps as lap (lap.index)}
                    <div class="lap-row t-num">
                      <span class="lap-idx">#{lap.index}</span>
                      <span class="lap-delta">+{formatStopwatchMs(lap.deltaMs)}</span>
                      <span class="lap-total">{formatStopwatchMs(lap.totalMs)}</span>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .panel-root {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-height: 0;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-shrink: 0;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .panel-title {
    font-size: var(--fs-title);
    font-weight: 650;
    color: var(--text-primary);
  }

  .count-pill {
    font-size: var(--fs-micro);
    font-weight: 650;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--surface-pill);
    color: var(--text-secondary);
  }

  .count-pill.running {
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .add-btn {
    border: 1px solid var(--border-outer);
    background: var(--accent-soft);
    color: var(--accent-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 4px 9px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 130ms ease;
  }

  .add-btn:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .panel-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding-right: 2px;
  }

  .empty-card {
    padding: 18px 14px;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
  }

  .empty-title {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
  }

  .empty-sub {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .btn-primary {
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 5px 12px;
    border-radius: 999px;
    border: none;
    background: var(--accent-primary);
    color: var(--accent-contrast);
    cursor: pointer;
  }

  .sw-card {
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex-shrink: 0;
    transition: border-color 140ms ease;
  }

  .sw-card.running {
    border-color: color-mix(in srgb, var(--accent-primary) 55%, var(--border-inner));
  }

  .sw-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .sw-label-input {
    flex: 1;
    min-width: 0;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 2px 5px;
    outline: none;
    transition: background 120ms ease, border-color 120ms ease, color 120ms ease;
  }

  .sw-label-input:hover {
    background: var(--surface-pill);
  }

  .sw-label-input:focus {
    background: var(--surface-pill);
    border-color: var(--accent-primary);
    color: var(--text-primary);
  }

  .mini-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
  }

  .mini-icon-btn.danger:hover {
    background: var(--close-hover-bg);
    color: var(--close-hover-fg);
  }

  .sw-display {
    font-family: var(--font-mono);
    font-size: calc(1.65rem * var(--font-scale));
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.05;
    text-align: center;
    color: var(--text-primary);
    padding: 2px 0;
  }

  .sw-display.active {
    color: var(--accent-primary);
  }

  .sw-actions {
    display: grid;
    grid-template-columns: 1.3fr 1fr 1fr;
    gap: 5px;
  }

  .act-btn {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 5px 6px;
    border-radius: var(--radius-pill);
    cursor: pointer;
    transition: background 120ms ease, opacity 120ms ease, transform 100ms ease;
  }

  .act-btn:hover:not(:disabled) {
    background: var(--surface-hover);
  }

  .act-btn:active:not(:disabled) {
    transform: scale(0.96);
  }

  .act-btn:disabled {
    opacity: 0.38;
    cursor: not-allowed;
  }

  .act-btn.primary {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .act-btn.primary.pause {
    background: var(--alert-orange-bg);
    color: var(--alert-orange-fg);
    border-color: var(--alert-orange-bd);
  }

  .laps-section {
    border-top: 1px solid var(--border-inner);
    padding-top: 5px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .laps-toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 2px 2px;
    cursor: pointer;
  }

  .laps-toggle:hover {
    color: var(--text-primary);
  }

  .chev {
    font-size: 9px;
  }

  .laps-list {
    max-height: 92px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .lap-row {
    display: grid;
    grid-template-columns: 32px 1fr 1fr;
    align-items: center;
    font-family: var(--font-mono);
    font-size: var(--fs-micro);
    padding: 2px 4px;
    border-radius: 5px;
    background: var(--surface-pill);
  }

  .lap-idx {
    color: var(--text-muted);
    font-weight: 650;
  }

  .lap-delta {
    color: var(--accent-primary);
    text-align: center;
  }

  .lap-total {
    color: var(--text-secondary);
    text-align: right;
  }
</style>
