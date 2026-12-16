<script lang="ts">
  interface Props {
    deg: number | null;
    directionLabel: string;
    size?: number;
  }

  let { deg, directionLabel, size = 14 }: Props = $props();

  function inferDegFromLabel(label: string): number | null {
    if (label.includes('東北')) return 45;
    if (label.includes('東南')) return 135;
    if (label.includes('西南')) return 225;
    if (label.includes('西北')) return 315;
    if (label.includes('北')) return 0;
    if (label.includes('東')) return 90;
    if (label.includes('南')) return 180;
    if (label.includes('西')) return 270;
    return null;
  }

  const effectiveDeg = $derived(deg ?? inferDegFromLabel(directionLabel));
  // Meteorological convention: deg is where wind blows FROM; arrow points where wind blows TO.
  const rotation = $derived(effectiveDeg !== null ? (effectiveDeg + 180) % 360 : 0);
</script>

{#if effectiveDeg !== null}
  <svg
    class="wind-arrow"
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    aria-label={directionLabel}
    style:transform="rotate({rotation}deg)"
  >
    <path
      d="M8 2.2 12.2 12.8 8 10.4 3.8 12.8 8 2.2Z"
      fill="currentColor"
      stroke="currentColor"
      stroke-width="0.9"
      stroke-linejoin="round"
    />
  </svg>
{:else}
  <svg
    class="wind-calm"
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    aria-label={directionLabel}
  >
    <circle cx="8" cy="8" r="3.5" stroke="currentColor" stroke-width="1.5" />
  </svg>
{/if}

<style>
  .wind-arrow {
    display: inline-block;
    flex-shrink: 0;
    color: var(--accent-primary);
    transition: transform 240ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .wind-calm {
    display: inline-block;
    flex-shrink: 0;
    color: var(--text-muted);
  }
</style>
