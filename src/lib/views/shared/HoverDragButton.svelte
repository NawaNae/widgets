<script lang="ts">
  import { startWindowDrag } from '../../controllers/ipc';

  interface Props {
    disabled?: boolean;
    compact?: boolean;
    title?: string;
  }

  let {
    disabled = false,
    compact = false,
    title = '按住拖曳移動視窗（滑鼠移入透明模式專用）',
  }: Props = $props();

  function handleMouseDown(e: MouseEvent) {
    if (disabled || e.button !== 0) return;
    e.stopPropagation();
    void startWindowDrag();
  }
</script>

<button
  type="button"
  class="hover-drag-btn"
  class:compact
  {disabled}
  data-hover-keep="true"
  onmousedown={handleMouseDown}
  {title}
  aria-label="拖曳視窗"
>
  <svg viewBox="0 0 16 16" width={compact ? 12 : 13} height={compact ? 12 : 13} fill="currentColor" aria-hidden="true">
    <circle cx="5.5" cy="4" r="1.15" />
    <circle cx="10.5" cy="4" r="1.15" />
    <circle cx="5.5" cy="8" r="1.15" />
    <circle cx="10.5" cy="8" r="1.15" />
    <circle cx="5.5" cy="12" r="1.15" />
    <circle cx="10.5" cy="12" r="1.15" />
  </svg>
</button>

<style>
  .hover-drag-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-outer);
    background: var(--surface-elevated);
    color: var(--accent-primary);
    cursor: grab;
    flex-shrink: 0;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
    transition: transform 110ms ease, background 140ms ease, border-color 140ms ease;
  }

  .hover-drag-btn.compact {
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }

  .hover-drag-btn:hover {
    background: var(--accent-primary);
    color: var(--accent-contrast);
    border-color: var(--accent-primary);
  }

  .hover-drag-btn:active {
    cursor: grabbing;
    transform: scale(0.92);
  }

  .hover-drag-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
