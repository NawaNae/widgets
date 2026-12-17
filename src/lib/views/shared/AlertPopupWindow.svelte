<script lang="ts">
  import { onMount } from 'svelte';
  import {
    applyWindowAppearance,
    getActiveAlert,
    getSuiteConfig,
    handleDragRegionMouseDown,
    listenSuiteEvents,
    respondAlert,
  } from '../../controllers/ipc';
  import { buildAppearanceRootStyle } from '../../models/appearance';
  import type { AlarmAlertPayload, AlertActionPayload } from '../../models/calendar';
  import {
    DEFAULT_SUITE_CONFIG,
    resolveAppearance,
    type SuiteConfig,
    type WindowEffectState,
  } from '../../models/settings';

  let suiteConfig = $state<SuiteConfig>(structuredClone(DEFAULT_SUITE_CONFIG));
  let effectState = $state<WindowEffectState>({
    nativeCornerRadiusPx: null,
    supportsNativeRound: true,
  });
  let alertData = $state<AlarmAlertPayload | null>(null);

  const appearance = $derived(() => {
    const base = resolveAppearance(suiteConfig.global);
    return {
      ...base,
      backdropMode: base.backdropMode === 'transparent-glow' ? 'pure-glass' : base.backdropMode,
    };
  });

  const rootStyle = $derived(buildAppearanceRootStyle(appearance(), effectState));

  const kindLabel = $derived(() => {
    if (!alertData) return '提醒通知';
    if (alertData.kind === 'alarm') return '鬧鐘響鈴';
    if (alertData.kind === 'timer') return '倒數計時完成';
    return '行事曆提醒';
  });

  async function handleAction(action: AlertActionPayload['action']) {
    await respondAlert(action);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      void handleAction('dismiss');
    }
  }

  onMount(() => {
    let cleanup: (() => void) | undefined;

    (async () => {
      suiteConfig = await getSuiteConfig();
      effectState = await applyWindowAppearance('alert-popup');
      alertData = await getActiveAlert();

      cleanup = await listenSuiteEvents({
        onConfigUpdated: (updated) => {
          suiteConfig = updated;
          void applyWindowAppearance('alert-popup').then((st) => {
            effectState = st;
          });
        },
        onAlertPayload: (payload) => {
          alertData = payload;
        },
      });
    })();

    return () => {
      cleanup?.();
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<main class="alert-root theme-{appearance().theme}" style={rootStyle}>
  <div class="alert-shell" role="alertdialog" aria-modal="true" aria-label={alertData?.title ?? '提醒通知'}>
    <div class="sheen-layer" aria-hidden="true"></div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="alert-top" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <span class="kind-pill" class:reminder={alertData?.kind === 'reminder'}>
        {kindLabel()}
      </span>
      <button
        type="button"
        class="close-x"
        onclick={() => void handleAction('dismiss')}
        title="關閉提醒 (Esc)"
        aria-label="關閉提醒"
      >
        <svg viewBox="0 0 16 16" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <line x1="4" y1="4" x2="12" y2="12" />
          <line x1="12" y1="4" x2="4" y2="12" />
        </svg>
      </button>
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="alert-body" data-tauri-drag-region onmousedown={handleDragRegionMouseDown}>
      <div class="ring-icon" class:reminder={alertData?.kind === 'reminder'} aria-hidden="true">
        {#if alertData?.kind === 'timer'}
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="13" r="8" />
            <path d="M12 9v4l2.5 1.5" />
            <path d="M9 2h6" />
          </svg>
        {:else if alertData?.kind === 'reminder'}
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="4" width="18" height="18" rx="3" />
            <line x1="16" y1="2" x2="16" y2="6" />
            <line x1="8" y1="2" x2="8" y2="6" />
            <line x1="3" y1="10" x2="21" y2="10" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
            <path d="M13.73 21a2 2 0 0 1-3.46 0" />
          </svg>
        {/if}
      </div>

      <div class="ring-title">{alertData?.title ?? '提醒通知'}</div>
      {#if alertData?.subtitle}
        <div class="ring-sub t-num">{alertData.subtitle}</div>
      {/if}
    </div>

    <div class="ring-actions">
      {#if alertData?.kind === 'alarm'}
        <button
          type="button"
          class="ring-btn secondary"
          onclick={() => void handleAction('snooze')}
        >
          貪睡 {alertData.snoozeMinutes ?? 5} 分鐘
        </button>
        <button
          type="button"
          class="ring-btn stop"
          onclick={() => void handleAction('dismiss')}
        >
          停止響鈴
        </button>
      {:else if alertData?.kind === 'timer'}
        <button
          type="button"
          class="ring-btn secondary"
          onclick={() => void handleAction('restart')}
        >
          再計一次
        </button>
        <button
          type="button"
          class="ring-btn stop"
          onclick={() => void handleAction('dismiss')}
        >
          停止響鈴
        </button>
      {:else}
        <button
          type="button"
          class="ring-btn secondary"
          onclick={() => void handleAction('snooze')}
        >
          5 分後提醒
        </button>
        <button
          type="button"
          class="ring-btn primary"
          onclick={() => void handleAction('complete')}
        >
          標記完成
        </button>
        <button
          type="button"
          class="ring-btn stop"
          onclick={() => void handleAction('dismiss')}
        >
          知道了
        </button>
      {/if}
    </div>
  </div>
</main>

<style>
  .alert-root {
    width: 100%;
    height: 100%;
    display: flex;
  }

  .alert-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 12px 16px 14px;
    background: var(--surface-elevated);
    border-radius: var(--radius-shell);
    border: 1.5px solid var(--accent-primary);
    box-shadow:
      0 14px 36px rgba(0, 0, 0, 0.55),
      0 0 24px color-mix(in srgb, var(--accent-primary) 32%, transparent);
    overflow: hidden;
  }

  .sheen-layer {
    position: absolute;
    inset: 0;
    background: var(--shell-sheen);
    pointer-events: none;
    z-index: 1;
  }

  .alert-top {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: grab;
  }

  .alert-top:active {
    cursor: grabbing;
  }

  .kind-pill {
    font-size: var(--fs-micro);
    font-weight: 700;
    letter-spacing: 0.04em;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-primary);
  }

  .kind-pill.reminder {
    background: color-mix(in srgb, var(--accent-secondary) 20%, transparent);
    color: var(--accent-secondary);
  }

  .close-x {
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
    transition: background 120ms ease, color 120ms ease;
  }

  .close-x:hover {
    background: var(--close-hover-bg, rgba(239, 68, 68, 0.22));
    color: var(--close-hover-fg, #fca5a5);
  }

  .alert-body {
    position: relative;
    z-index: 2;
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 6px;
    cursor: grab;
  }

  .ring-icon {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-soft);
    color: var(--accent-primary);
    animation: bell-pulse 900ms ease-in-out infinite;
  }

  .ring-icon.reminder {
    background: color-mix(in srgb, var(--accent-secondary) 20%, transparent);
    color: var(--accent-secondary);
  }

  @keyframes bell-pulse {
    0%,
    100% {
      transform: scale(1) rotate(0deg);
    }
    25% {
      transform: scale(1.08) rotate(-10deg);
    }
    75% {
      transform: scale(1.08) rotate(10deg);
    }
  }

  .ring-title {
    font-size: calc(1.05rem * var(--font-scale));
    font-weight: 700;
    color: var(--text-primary);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ring-sub {
    font-size: var(--fs-caption);
    color: var(--text-secondary);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ring-actions {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding-top: 4px;
  }

  .ring-btn {
    flex: 1;
    border: 1px solid transparent;
    border-radius: 999px;
    padding: 7px 10px;
    font-family: inherit;
    font-size: var(--fs-caption);
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
    transition: transform 100ms ease, filter 120ms ease, background 120ms ease;
  }

  .ring-btn:active {
    transform: scale(0.96);
  }

  .ring-btn.secondary {
    background: var(--surface-pill);
    border-color: var(--border-outer);
    color: var(--text-primary);
  }

  .ring-btn.secondary:hover {
    background: var(--surface-hover);
  }

  .ring-btn.primary {
    background: var(--accent-primary);
    color: var(--accent-contrast);
  }

  .ring-btn.stop {
    background: #ef4444;
    color: #ffffff;
  }

  .ring-btn.stop:hover,
  .ring-btn.primary:hover {
    filter: brightness(1.08);
  }
</style>
