<script lang="ts">
  import { formatClockPattern, getAmPmLabel } from '../../models/clock';
  import type { AmPmStyle } from '../../models/settings';

  interface Props {
    now: Date;
    showSeconds: boolean;
    showDate: boolean;
    dateFormat: string;
    ledColor: string;
    glowStrength: number;
    use24Hour?: boolean;
    showAmPm?: boolean;
    amPmStyle?: AmPmStyle;
  }

  let {
    now,
    showSeconds,
    showDate,
    dateFormat,
    ledColor,
    glowStrength,
    use24Hour = true,
    showAmPm = true,
    amPmStyle = 'en',
  }: Props = $props();

  // Segment bitmask: a(top), b(tr), c(br), d(bot), e(bl), f(tl), g(mid)
  const SEG_MAP: Record<string, string[]> = {
    '0': ['a', 'b', 'c', 'd', 'e', 'f'],
    '1': ['b', 'c'],
    '2': ['a', 'b', 'g', 'e', 'd'],
    '3': ['a', 'b', 'g', 'c', 'd'],
    '4': ['f', 'g', 'b', 'c'],
    '5': ['a', 'f', 'g', 'c', 'd'],
    '6': ['a', 'f', 'e', 'd', 'c', 'g'],
    '7': ['a', 'b', 'c'],
    '8': ['a', 'b', 'c', 'd', 'e', 'f', 'g'],
    '9': ['a', 'b', 'c', 'd', 'f', 'g'],
  };

  // Crisp beveled chamfer polygons in 0..40 x 0..72 coordinate space
  const SEG_POLYS: Record<string, string> = {
    a: '7,4 33,4 29,10 11,10',
    b: '35,6 35,34 30,31 30,11',
    c: '35,38 35,66 30,61 30,41',
    d: '7,68 33,68 29,62 11,62',
    e: '5,38 10,41 10,61 5,66',
    f: '5,6 10,11 10,31 5,34',
    g: '8,36 12,32.5 28,32.5 32,36 28,39.5 12,39.5',
  };

  const ALL_SEGS = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];

  const rawHour = $derived(now.getHours());
  const displayHour = $derived(use24Hour ? rawHour : rawHour % 12 === 0 ? 12 : rawHour % 12);
  const hh = $derived(String(displayHour).padStart(2, '0'));
  const mm = $derived(String(now.getMinutes()).padStart(2, '0'));
  const ss = $derived(String(now.getSeconds()).padStart(2, '0'));
  const colonLit = $derived(now.getMilliseconds() < 550);
  const ampm = $derived(getAmPmLabel(now, amPmStyle));
  const dateText = $derived(formatClockPattern(now, dateFormat || 'yyyy/MM/dd dddd'));

  function isLit(digit: string, seg: string): boolean {
    return (SEG_MAP[digit] ?? []).includes(seg);
  }
</script>

<div
  class="electronic-wrap"
  style="--led-color: {ledColor}; --led-glow: {Math.max(0.2, glowStrength)};"
>
  <div class="digits-row">
    <!-- Hours -->
    {#each [hh[0], hh[1]] as ch}
      <svg class="seg-digit" viewBox="0 0 40 72" aria-hidden="true">
        {#each ALL_SEGS as seg}
          <polygon
            points={SEG_POLYS[seg]}
            class="seg"
            class:lit={isLit(ch, seg)}
          />
        {/each}
      </svg>
    {/each}

    <!-- Colon -->
    <div class="colon" class:dim={!colonLit} aria-hidden="true">
      <span class="dot"></span>
      <span class="dot"></span>
    </div>

    <!-- Minutes -->
    {#each [mm[0], mm[1]] as ch}
      <svg class="seg-digit" viewBox="0 0 40 72" aria-hidden="true">
        {#each ALL_SEGS as seg}
          <polygon
            points={SEG_POLYS[seg]}
            class="seg"
            class:lit={isLit(ch, seg)}
          />
        {/each}
      </svg>
    {/each}

    {#if showSeconds}
      <div class="sec-group" class:no-ampm={!showAmPm}>
        {#if showAmPm}
          <span class="ampm-tag" class:zh={amPmStyle === 'zh'}>{ampm}</span>
        {/if}
        <div class="sec-digits">
          {#each [ss[0], ss[1]] as ch}
            <svg class="seg-digit sec" viewBox="0 0 40 72" aria-hidden="true">
              {#each ALL_SEGS as seg}
                <polygon
                  points={SEG_POLYS[seg]}
                  class="seg"
                  class:lit={isLit(ch, seg)}
                />
              {/each}
            </svg>
          {/each}
        </div>
      </div>
    {:else if showAmPm}
      <div class="ampm-standalone">
        <span class="ampm-tag standalone" class:zh={amPmStyle === 'zh'}>{ampm}</span>
      </div>
    {/if}
  </div>

  {#if showDate && dateText}
    <div class="electronic-date t-num">{dateText}</div>
  {/if}
</div>

<style>
  .electronic-wrap {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px 16px;
  }

  .digits-row {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 5px;
  }

  .seg-digit {
    width: 36px;
    height: 64px;
    overflow: visible;
  }

  .seg-digit.sec {
    width: 21px;
    height: 38px;
  }

  .seg {
    fill: var(--led-color);
    opacity: 0.09;
    transition: opacity 90ms ease;
  }

  .seg.lit {
    opacity: 1;
    filter: drop-shadow(0 0 calc(5px * var(--led-glow)) var(--led-color))
      drop-shadow(0 0 calc(11px * var(--led-glow)) color-mix(in srgb, var(--led-color) 60%, transparent));
  }

  .colon {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 14px;
    height: 64px;
    padding: 0 2px;
    transition: opacity 120ms ease;
  }

  .colon.dim {
    opacity: 0.22;
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 2px;
    background: var(--led-color);
    box-shadow:
      0 0 calc(7px * var(--led-glow)) var(--led-color),
      0 0 calc(14px * var(--led-glow)) color-mix(in srgb, var(--led-color) 55%, transparent);
  }

  .sec-group {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: space-between;
    height: 64px;
    margin-left: 4px;
  }

  .sec-group.no-ampm {
    justify-content: flex-end;
  }

  .ampm-standalone {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    height: 64px;
    margin-left: 4px;
    padding-bottom: 5px;
  }

  .ampm-tag {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--led-color);
    opacity: 0.88;
    white-space: nowrap;
    text-shadow: 0 0 calc(8px * var(--led-glow)) color-mix(in srgb, var(--led-color) 70%, transparent);
  }

  .ampm-tag.standalone {
    font-size: 13px;
    padding: 2px 6px;
    border-radius: 5px;
    border: 1px solid color-mix(in srgb, var(--led-color) 36%, transparent);
    background: color-mix(in srgb, var(--led-color) 10%, transparent);
  }

  .ampm-tag.zh {
    font-family: var(--font-body);
    letter-spacing: 0.04em;
  }

  .sec-digits {
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .electronic-date {
    font-family: var(--font-mono);
    font-size: calc(0.78rem * var(--font-scale));
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--led-color);
    opacity: 0.86;
    text-shadow:
      0 0 calc(8px * var(--led-glow)) color-mix(in srgb, var(--led-color) 65%, transparent),
      0 1px 4px rgba(0, 0, 0, 0.5);
  }
</style>
