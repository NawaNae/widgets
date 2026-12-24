<script module lang="ts">
  export interface TimerRuntime {
    running: boolean;
    remainingMs: number;
    endAtMs: number | null;
    totalDurationMs: number;
    completed: boolean;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { formatCountdownSecs, parseQuickCountdownInput } from '../../models/clock';
  import type { CountdownItem } from '../../models/settings';

  interface Props {
    timers: CountdownItem[];
    runtimes: Record<string, TimerRuntime>;
    nowMs: number;
    onAdd: (item: { label: string; durationSecs: number }) => void;
    onUpdate: (id: string, patch: { label: string; durationSecs: number }) => void;
    onToggle: (id: string) => void;
    onAddMinute: (id: string) => void;
    onReset: (id: string) => void;
    onDelete: (id: string) => void;
  }

  let {
    timers,
    runtimes,
    nowMs,
    onAdd,
    onUpdate,
    onToggle,
    onAddMinute,
    onReset,
    onDelete,
  }: Props = $props();

  const QUICK_PRESETS: Array<{ label: string; name: string; secs: number }> = [
    { label: '1分', name: '1 分鐘計時', secs: 60 },
    { label: '3分', name: '泡麵 3 分鐘', secs: 180 },
    { label: '5分', name: '休息 5 分鐘', secs: 300 },
    { label: '10分', name: '10 分鐘計時', secs: 600 },
    { label: '15分', name: '午休 15 分鐘', secs: 900 },
    { label: '25分 番茄鐘', name: '番茄鐘', secs: 1500 },
    { label: '1小時', name: '專注 1 小時', secs: 3600 },
  ];

  let formOpen = $state(false);
  let draftHours = $state(0);
  let draftMins = $state(5);
  let draftSecs = $state(0);
  let draftLabel = $state('');

  // Inline quick-edit state for an existing timer card
  let editingId = $state<string | null>(null);
  let editTimeText = $state('');
  let editLabel = $state('');
  let editInputEl = $state<HTMLInputElement | null>(null);

  const editParsedSecs = $derived(parseQuickCountdownInput(editTimeText));

  const draftTotalSecs = $derived(
    Math.max(0, Math.floor(draftHours) * 3600 + Math.floor(draftMins) * 60 + Math.floor(draftSecs)),
  );

  const runningCount = $derived(timers.filter((t) => runtimes[t.id]?.running).length);

  function applyPreset(p: { name: string; secs: number }) {
    draftHours = Math.floor(p.secs / 3600);
    draftMins = Math.floor((p.secs % 3600) / 60);
    draftSecs = p.secs % 60;
    draftLabel = p.name;
  }

  function submitAdd() {
    if (draftTotalSecs <= 0) return;
    const label = draftLabel.trim() || `倒數 ${formatCountdownSecs(draftTotalSecs)}`;
    onAdd({ label, durationSecs: draftTotalSecs });
    draftLabel = '';
    formOpen = false;
  }

  async function startInlineEdit(item: CountdownItem) {
    editingId = item.id;
    editTimeText = formatCountdownSecs(item.durationSecs);
    editLabel = item.label;
    await tick();
    editInputEl?.focus();
    editInputEl?.select();
  }

  function cancelInlineEdit() {
    editingId = null;
  }

  function commitInlineEdit(item: CountdownItem) {
    const secs = parseQuickCountdownInput(editTimeText);
    if (!secs) return;
    const label = editLabel.trim() || `倒數 ${formatCountdownSecs(secs)}`;
    onUpdate(item.id, { label, durationSecs: secs });
    editingId = null;
  }

  function applyInlinePreset(secs: number) {
    editTimeText = formatCountdownSecs(secs);
    editInputEl?.focus();
    editInputEl?.select();
  }

  function handleInlineKeydown(e: KeyboardEvent, item: CountdownItem) {
    if (e.key === 'Enter') {
      e.preventDefault();
      commitInlineEdit(item);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      cancelInlineEdit();
    }
  }

  function getRemainingMs(item: CountdownItem): number {
    const rt = runtimes[item.id];
    if (!rt) return item.durationSecs * 1000;
    if (rt.running && rt.endAtMs !== null) {
      return Math.max(0, Math.min(rt.totalDurationMs, rt.endAtMs - nowMs));
    }
    return Math.max(0, rt.remainingMs);
  }

  function getProgressPct(item: CountdownItem, remMs: number): number {
    const total = runtimes[item.id]?.totalDurationMs || item.durationSecs * 1000;
    if (total <= 0) return 0;
    return Math.max(0, Math.min(100, (remMs / total) * 100));
  }
</script>

<div class="panel-root">
  <div class="panel-header">
    <div class="header-left">
      <span class="panel-title">倒數計時</span>
      {#if runningCount > 0}
        <span class="count-pill running t-num">{runningCount} 進行中</span>
      {:else if timers.length > 0}
        <span class="count-pill t-num">{timers.length}</span>
      {/if}
    </div>
    <button
      type="button"
      class="add-btn"
      data-hover-keep="true"
      onclick={() => (formOpen = !formOpen)}
    >
      {formOpen ? '收合' : '+ 新增倒數'}
    </button>
  </div>

  <div class="panel-scroll thin-scroll">
    {#if formOpen}
      <div class="timer-form card-surface">
        <div class="preset-chips">
          {#each QUICK_PRESETS as p (p.secs)}
            <button
              type="button"
              class="preset-chip"
              class:active={draftTotalSecs === p.secs}
              onclick={() => applyPreset(p)}
            >
              {p.label}
            </button>
          {/each}
        </div>

        <div class="hms-row">
          <label class="hms-box">
            <input
              type="number"
              min="0"
              max="99"
              class="hms-input t-num"
              bind:value={draftHours}
            />
            <span class="hms-unit">時</span>
          </label>
          <span class="hms-colon">:</span>
          <label class="hms-box">
            <input
              type="number"
              min="0"
              max="59"
              class="hms-input t-num"
              bind:value={draftMins}
            />
            <span class="hms-unit">分</span>
          </label>
          <span class="hms-colon">:</span>
          <label class="hms-box">
            <input
              type="number"
              min="0"
              max="59"
              class="hms-input t-num"
              bind:value={draftSecs}
            />
            <span class="hms-unit">秒</span>
          </label>
        </div>

        <input
          type="text"
          class="label-input"
          bind:value={draftLabel}
          maxlength="28"
          placeholder="標籤（例：番茄鐘、泡茶、午休）"
          aria-label="倒數計時標籤"
        />

        <div class="form-actions">
          <button type="button" class="btn-ghost" onclick={() => (formOpen = false)}>取消</button>
          <button
            type="button"
            class="btn-primary"
            disabled={draftTotalSecs <= 0}
            onclick={submitAdd}
          >
            建立倒數
          </button>
        </div>
      </div>
    {/if}

    {#if timers.length === 0 && !formOpen}
      <div class="empty-card card-surface">
        <span class="empty-title">尚無倒數計時器</span>
        <span class="empty-sub">支援多組獨立倒數與到期鈴聲，切換回時鐘仍持續倒數</span>
        <button type="button" class="btn-primary" onclick={() => (formOpen = true)}>
          + 新增倒數
        </button>
      </div>
    {:else}
      {#each timers as item (item.id)}
        {@const rt = runtimes[item.id]}
        {@const running = Boolean(rt?.running)}
        {@const remMs = getRemainingMs(item)}
        {@const pct = getProgressPct(item, remMs)}
        {@const completed = Boolean(rt?.completed) || remMs === 0}

        {@const isEditing = editingId === item.id}

        <div class="timer-card card-surface" class:running class:completed class:editing={isEditing}>
          <div class="timer-top">
            <div class="timer-title-wrap">
              {#if isEditing}
                <input
                  type="text"
                  class="inline-label-input"
                  bind:value={editLabel}
                  maxlength="28"
                  placeholder="標籤"
                  aria-label="編輯倒數標籤"
                  onkeydown={(e) => handleInlineKeydown(e, item)}
                />
              {:else}
                <span class="timer-label">{item.label}</span>
                <span class="timer-orig t-num">預設 {formatCountdownSecs(item.durationSecs)}</span>
              {/if}
            </div>
            <div class="timer-top-actions">
              {#if !isEditing}
                <button
                  type="button"
                  class="mini-icon-btn"
                  onclick={() => void startInlineEdit(item)}
                  title="快速編輯時間與標籤"
                  aria-label="編輯倒數"
                >
                  <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M11.3 2.5a1.5 1.5 0 0 1 2.2 2.2L6 12.2l-3 .8.8-3 7.5-7.5Z" />
                  </svg>
                </button>
              {/if}
              <button
                type="button"
                class="mini-icon-btn danger"
                onclick={() => onDelete(item.id)}
                title="刪除倒數"
                aria-label="刪除倒數"
              >
                <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                  <path d="M3.5 4.5h9M6.2 4.5V3.3a.8.8 0 0 1 .8-.8h2a.8.8 0 0 1 .8.8v1.2M5 4.5l.6 8.2a.8.8 0 0 0 .8.8h3.2a.8.8 0 0 0 .8-.8l.6-8.2" />
                </svg>
              </button>
            </div>
          </div>

          {#if isEditing}
            <div class="inline-edit-body">
              <input
                bind:this={editInputEl}
                type="text"
                class="inline-time-input t-num"
                class:invalid={editParsedSecs === null}
                bind:value={editTimeText}
                placeholder="5 或 1:30 或 45s"
                aria-label="快速輸入倒數時間"
                onkeydown={(e) => handleInlineKeydown(e, item)}
              />
              <div class="inline-hint" class:invalid={editParsedSecs === null}>
                {#if editParsedSecs !== null}
                  <span>將設為 <strong class="t-num">{formatCountdownSecs(editParsedSecs)}</strong> · Enter 儲存</span>
                {:else}
                  <span>格式：5 (5分)、1:30、45s、1h20m</span>
                {/if}
              </div>
              <div class="preset-chips">
                {#each QUICK_PRESETS as p (p.secs)}
                  <button
                    type="button"
                    class="preset-chip"
                    class:active={editParsedSecs === p.secs}
                    onclick={() => applyInlinePreset(p.secs)}
                  >
                    {p.label}
                  </button>
                {/each}
              </div>
              <div class="form-actions">
                <button type="button" class="btn-ghost" onclick={cancelInlineEdit}>取消</button>
                <button
                  type="button"
                  class="btn-primary"
                  disabled={editParsedSecs === null}
                  onclick={() => commitInlineEdit(item)}
                >
                  儲存
                </button>
              </div>
            </div>
          {:else}
            <button
              type="button"
              class="timer-display t-num"
              class:active={running}
              class:done={completed}
              onclick={() => void startInlineEdit(item)}
              title="點擊數字快速編輯時間（支援 5、1:30、45s）"
              aria-label="點擊快速編輯倒數時間"
            >
              {formatCountdownSecs(remMs / 1000)}
            </button>

            <div class="progress-track" aria-hidden="true">
              <div class="progress-fill" class:running style:width="{pct}%"></div>
            </div>

            <div class="timer-actions">
              <button
                type="button"
                class="act-btn primary"
                class:pause={running}
                onclick={() => onToggle(item.id)}
              >
                {running ? '暫停' : completed ? '再計一次' : remMs < item.durationSecs * 1000 ? '繼續' : '開始'}
              </button>
              <button type="button" class="act-btn" onclick={() => onAddMinute(item.id)}>
                +1分
              </button>
              <button type="button" class="act-btn" onclick={() => onReset(item.id)}>
                重設
              </button>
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

  .timer-form {
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex-shrink: 0;
  }

  .preset-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .preset-chip {
    border: 1px solid var(--border-inner);
    background: var(--surface-pill);
    color: var(--text-secondary);
    font-family: inherit;
    font-size: var(--fs-micro);
    font-weight: 600;
    padding: 3px 7px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }

  .preset-chip.active {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .hms-row {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
  }

  .hms-box {
    display: flex;
    align-items: center;
    gap: 3px;
    background: var(--surface-pill);
    border: 1px solid var(--border-outer);
    border-radius: var(--radius-pill);
    padding: 4px 6px;
  }

  .hms-input {
    width: 36px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: var(--fs-body);
    font-weight: 650;
    text-align: center;
    outline: none;
  }

  .hms-unit {
    font-size: var(--fs-micro);
    color: var(--text-muted);
  }

  .hms-colon {
    font-family: var(--font-mono);
    font-weight: 700;
    color: var(--text-muted);
  }

  .label-input {
    width: 100%;
    padding: 6px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    outline: none;
  }

  .label-input:focus {
    border-color: var(--accent-primary);
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .btn-ghost,
  .btn-primary {
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 650;
    padding: 5px 11px;
    border-radius: 999px;
    cursor: pointer;
    border: 1px solid transparent;
  }

  .btn-ghost {
    background: var(--surface-pill);
    color: var(--text-secondary);
    border-color: var(--border-inner);
  }

  .btn-primary {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .btn-primary:disabled {
    opacity: 0.45;
    cursor: not-allowed;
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

  .timer-card {
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;
    transition: border-color 140ms ease;
  }

  .timer-card.running {
    border-color: color-mix(in srgb, var(--accent-primary) 55%, var(--border-inner));
  }

  .timer-card.completed {
    border-color: var(--alert-red-bd);
  }

  .timer-card.editing {
    border-color: color-mix(in srgb, var(--accent-primary) 70%, var(--border-inner));
  }

  .timer-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .timer-top-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .timer-title-wrap {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }

  .inline-label-input {
    width: 100%;
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 600;
    outline: none;
  }

  .inline-label-input:focus {
    border-color: var(--accent-primary);
  }

  .inline-edit-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .inline-time-input {
    width: 100%;
    padding: 5px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--accent-primary);
    background: var(--surface-pill);
    color: var(--text-primary);
    font-family: var(--font-mono);
    font-size: calc(1.42rem * var(--font-scale));
    font-weight: 600;
    letter-spacing: -0.02em;
    text-align: center;
    outline: none;
  }

  .inline-time-input.invalid {
    border-color: var(--alert-red-bd);
  }

  .inline-hint {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    text-align: center;
  }

  .inline-hint.invalid {
    color: var(--alert-red-fg);
  }

  .timer-label {
    font-size: var(--fs-sub);
    font-weight: 650;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .timer-orig {
    font-size: var(--fs-micro);
    color: var(--text-muted);
    flex-shrink: 0;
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
    transition: background 120ms ease, color 120ms ease;
  }

  .mini-icon-btn:hover {
    background: var(--surface-hover);
    color: var(--text-primary);
  }

  .mini-icon-btn.danger:hover {
    background: var(--close-hover-bg);
    color: var(--close-hover-fg);
  }

  .timer-display {
    width: 100%;
    border: none;
    background: transparent;
    padding: 2px 6px;
    border-radius: var(--radius-pill);
    font-family: var(--font-mono);
    font-size: calc(1.68rem * var(--font-scale));
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.05;
    text-align: center;
    color: var(--text-primary);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }

  .timer-display:hover {
    background: var(--surface-hover);
  }

  .timer-display.active {
    color: var(--accent-primary);
  }

  .timer-display.done {
    color: var(--alert-red-fg);
  }

  .progress-track {
    width: 100%;
    height: 5px;
    border-radius: 999px;
    background: var(--surface-pill);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--accent-primary);
    transition: width 220ms linear;
  }

  .progress-fill.running {
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent-primary) 70%, transparent);
  }

  .timer-actions {
    display: grid;
    grid-template-columns: 1.35fr 1fr 1fr;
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
    transition: background 120ms ease, transform 100ms ease;
  }

  .act-btn:hover {
    background: var(--surface-hover);
  }

  .act-btn:active {
    transform: scale(0.96);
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
</style>
