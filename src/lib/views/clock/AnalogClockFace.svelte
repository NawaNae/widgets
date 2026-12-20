<script lang="ts">
  import { getAmPmLabel } from '../../models/clock';
  import type { SolarTermInfo } from '../../models/solarTerms';
  import type { AmPmStyle, BackdropMode, ThemeId } from '../../models/settings';
  import { parseHexToRgbTuple } from '../../models/appearance';

  interface Props {
    mode: 'analog-realistic' | 'analog-glass';
    now: Date;
    showSeconds: boolean;
    showDate: boolean;
    showSolarTerm?: boolean;
    solarTerm?: SolarTermInfo | null;
    showAmPm?: boolean;
    amPmStyle?: AmPmStyle;
    smoothSweep: boolean;
    numerals: 'arabic' | 'roman' | 'minimal';
    theme: ThemeId;
    backdropMode: BackdropMode;
    accentPrimary?: string | null;
    glowColor: string;
    glowStrength: number;
    customTextColor?: string | null;
    framelessGlass?: boolean;
  }

  let {
    mode,
    now,
    showSeconds,
    showDate,
    showSolarTerm = false,
    solarTerm = null,
    showAmPm = false,
    amPmStyle = 'en',
    smoothSweep,
    numerals,
    theme,
    backdropMode,
    accentPrimary = null,
    glowColor,
    glowStrength,
    customTextColor = null,
    framelessGlass = false,
  }: Props = $props();

  const isLight = $derived(theme === 'minimal-light' && backdropMode !== 'transparent-glow');
  const isGlass = $derived(mode === 'analog-glass');

  const ms = $derived(smoothSweep ? now.getMilliseconds() : 0);
  const secVal = $derived(now.getSeconds() + ms / 1000);
  const minVal = $derived(now.getMinutes() + secVal / 60);
  const hourVal = $derived((now.getHours() % 12) + minVal / 60);

  const secDeg = $derived(secVal * 6);
  const minDeg = $derived(minVal * 6);
  const hourDeg = $derived(hourVal * 30);

  const dayNum = $derived(now.getDate());
  const weekChar = $derived(['週日', '週一', '週二', '週三', '週四', '週五', '週六'][now.getDay()]);
  const monthDay = $derived(`${now.getMonth() + 1}/${dayNum}`);
  const amPmLabel = $derived(getAmPmLabel(now, amPmStyle));

  const ARABIC = ['12', '1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11'];
  const ROMAN = ['XII', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI'];

  const ticks = Array.from({ length: 60 }, (_, i) => {
    const angle = i * 6;
    const isQuarter = i % 15 === 0;
    const isHour = i % 5 === 0;
    return { i, angle, isQuarter, isHour };
  });

  const hourMarks = $derived(
    Array.from({ length: 12 }, (_, idx) => {
      const deg = idx * 30;
      const rad = ((deg - 90) * Math.PI) / 180;
      const r = isGlass ? 70 : 68;
      return {
        idx,
        x: 110 + Math.cos(rad) * r,
        y: 110 + Math.sin(rad) * r,
        label: numerals === 'roman' ? ROMAN[idx] : ARABIC[idx],
        isQuarter: idx % 3 === 0,
      };
    }),
  );

  const dialPrimary = $derived(
    customTextColor
      ? customTextColor
      : isLight
        ? '#141820'
        : '#f4f7fc',
  );
  const dialSecondary = $derived(isLight ? 'rgba(20, 24, 32, 0.56)' : 'rgba(226, 236, 250, 0.62)');
  const primaryAccentCss = $derived(
    backdropMode === 'transparent-glow' && !accentPrimary ? glowColor : 'var(--accent-primary)',
  );
  const effectiveGlowHex = $derived(accentPrimary || glowColor || '#60cdff');
  const effectiveGlowRgb = $derived.by(() => {
    const rgb = parseHexToRgbTuple(effectiveGlowHex) ?? [96, 205, 255];
    return `${rgb[0]}, ${rgb[1]}, ${rgb[2]}`;
  });
  const accentHand = $derived(
    isGlass
      ? primaryAccentCss
      : accentPrimary
        ? accentPrimary
        : theme === 'win7-aero'
          ? '#58c4ff'
          : '#ef4444',
  );
</script>

<div
  class="analog-stage"
  class:glass-mode={isGlass}
  class:frameless={framelessGlass}
  style="--clock-glow: {effectiveGlowHex}; --clock-glow-rgb: {effectiveGlowRgb}; --clock-glow-str: {glowStrength};"
>
  <svg
    class="clock-svg"
    viewBox="0 0 220 220"
    role="img"
    aria-label="實體指針時鐘 {now.getHours()}:{String(now.getMinutes()).padStart(2, '0')}"
  >
    <defs>
      <!-- Brushed metallic bezel gradient for realistic clock -->
      <linearGradient id="metalBezel" x1="15%" y1="10%" x2="85%" y2="90%">
        {#if isLight}
          <stop offset="0%" stop-color="#f2f5fa" />
          <stop offset="28%" stop-color="#c9d2de" />
          <stop offset="55%" stop-color="#eef2f8" />
          <stop offset="82%" stop-color="#8b96a6" />
          <stop offset="100%" stop-color="#dbe2ec" />
        {:else}
          <stop offset="0%" stop-color="#6b778a" />
          <stop offset="24%" stop-color="#2b3342" />
          <stop offset="52%" stop-color="#535f73" />
          <stop offset="78%" stop-color="#1b212d" />
          <stop offset="100%" stop-color="#485366" />
        {/if}
      </linearGradient>

      <linearGradient id="innerChamfer" x1="0%" y1="0%" x2="100%" y2="100%">
        <stop offset="0%" stop-color="rgba(0,0,0,0.52)" />
        <stop offset="50%" stop-color="rgba(255,255,255,0.16)" />
        <stop offset="100%" stop-color="rgba(255,255,255,0.34)" />
      </linearGradient>

      <!-- Realistic recessed sunburst dial -->
      <radialGradient id="realisticDial" cx="42%" cy="35%" r="72%">
        {#if isLight}
          <stop offset="0%" stop-color="#ffffff" />
          <stop offset="68%" stop-color="#f2f4f8" />
          <stop offset="100%" stop-color="#dce2ec" />
        {:else if theme === 'win7-aero'}
          <stop offset="0%" stop-color="#1d4470" />
          <stop offset="62%" stop-color="#0f2745" />
          <stop offset="100%" stop-color="#071529" />
        {:else}
          <stop offset="0%" stop-color="#252c3b" />
          <stop offset="64%" stop-color="#141923" />
          <stop offset="100%" stop-color="#0b0e15" />
        {/if}
      </radialGradient>

      <!-- Sapphire glass dial for analog-glass -->
      <radialGradient id="glassDial" cx="35%" cy="28%" r="75%">
        {#if isLight}
          <stop offset="0%" stop-color="rgba(255,255,255,0.58)" />
          <stop offset="60%" stop-color="rgba(236,243,252,0.28)" />
          <stop offset="100%" stop-color="rgba(180,198,224,0.18)" />
        {:else}
          <stop offset="0%" stop-color="rgba(255,255,255,0.19)" />
          <stop offset="50%" stop-color="rgba(24,36,56,0.26)" />
          <stop offset="100%" stop-color="rgba(10,16,28,0.44)" />
        {/if}
      </radialGradient>

      <!-- Crystal dome specular reflection -->
      <linearGradient id="crystalGlare" x1="18%" y1="8%" x2="72%" y2="62%">
        <stop offset="0%" stop-color="rgba(255,255,255,0.36)" />
        <stop offset="44%" stop-color="rgba(255,255,255,0.08)" />
        <stop offset="52%" stop-color="rgba(255,255,255,0)" />
        <stop offset="100%" stop-color="rgba(255,255,255,0)" />
      </linearGradient>

      <!-- Metallic specular rim for glass clock -->
      <linearGradient id="glassRim" x1="12%" y1="8%" x2="88%" y2="92%">
        <stop offset="0%" stop-color="rgba(255,255,255,0.68)" />
        <stop offset="35%" stop-color="rgba(255,255,255,0.18)" />
        <stop offset="70%" stop-color="rgba(160,218,255,0.25)" />
        <stop offset="100%" stop-color="rgba(255,255,255,0.52)" />
      </linearGradient>

      <!-- Hand drop shadow -->
      <filter id="handShadow" x="-30%" y="-30%" width="160%" height="160%">
        <feDropShadow dx="1.4" dy="2.6" stdDeviation="2.1" flood-color="rgba(0,0,0,0.48)" />
      </filter>

      <!-- Subtle frosted glass micro-grain texture for circular frameless glass dial -->
      <filter id="frostGrain" x="0%" y="0%" width="100%" height="100%">
        <feTurbulence type="fractalNoise" baseFrequency="0.72" numOctaves="2" stitchTiles="stitch" result="noise" />
        <feColorMatrix type="saturate" values="0" in="noise" result="grayNoise" />
        <feComponentTransfer in="grayNoise" result="softNoise">
          <feFuncA type="linear" slope="0.065" />
        </feComponentTransfer>
      </filter>

      <clipPath id="glassCircleClip">
        <circle cx="110" cy="110" r="100" />
      </clipPath>

      <!-- Luminous glow for glass clock hands -->
      <filter id="lumeGlow" x="-40%" y="-40%" width="180%" height="180%">
        <feDropShadow
          dx="0"
          dy="0"
          stdDeviation={Math.max(1.5, 4 * glowStrength)}
          flood-color={effectiveGlowHex}
          flood-opacity="0.72"
        />
      </filter>
    </defs>

    {#if !isGlass}
      <!-- === REALISTIC HOROLOGICAL PHYSICAL CLOCK === -->
      <!-- Outer case shadow & brushed metal bezel -->
      <circle cx="110" cy="110" r="103" fill="url(#metalBezel)" />
      <circle cx="110" cy="110" r="102.5" fill="none" stroke="rgba(255,255,255,0.24)" stroke-width="0.9" />
      <circle cx="110" cy="110" r="95.5" fill="url(#innerChamfer)" />
      <!-- Recessed sunburst dial -->
      <circle cx="110" cy="110" r="93" fill="url(#realisticDial)" />
      <!-- Subtle concentric guilloché chapter ring -->
      <circle cx="110" cy="110" r="87" fill="none" stroke={dialSecondary} stroke-opacity="0.22" stroke-width="0.7" />
      <circle cx="110" cy="110" r="56" fill="none" stroke={dialSecondary} stroke-opacity="0.1" stroke-width="0.6" />
    {:else}
      <!-- === SAPPHIRE GLASS + PHYSICAL ANALOG CLOCK === -->
      {#if framelessGlass}
        <!-- Circular frosted-glass tinted base aligned cleanly with user's glass opacity & tint -->
        <circle cx="110" cy="110" r="100" fill="var(--surface-shell)" />
        <rect
          x="10"
          y="10"
          width="200"
          height="200"
          clip-path="url(#glassCircleClip)"
          filter="url(#frostGrain)"
          pointer-events="none"
        />
      {/if}
      <circle
        cx="110"
        cy="110"
        r="100"
        fill="url(#glassDial)"
        fill-opacity={framelessGlass ? '0.62' : '1'}
        stroke="url(#glassRim)"
        stroke-width="2"
      />
      <!-- Frosted inner halo ring -->
      <circle
        cx="110"
        cy="110"
        r="93.5"
        fill="none"
        stroke="rgba(255,255,255,0.18)"
        stroke-width="0.9"
      />
      <!-- Subtle luminous ambient ring -->
      <circle
        cx="110"
        cy="110"
        r="97"
        fill="none"
        stroke={primaryAccentCss}
        stroke-opacity={Math.min(0.45, 0.25 * glowStrength)}
        stroke-width="1.2"
      />
    {/if}

    <!-- 60-minute precision tick ring -->
    <g>
      {#each ticks as t (t.i)}
        {#if t.isHour}
          <line
            x1="110"
            y1={isGlass ? 20 : 21}
            x2="110"
            y2={t.isQuarter ? (isGlass ? 32 : 33) : (isGlass ? 28.5 : 30)}
            stroke={t.isQuarter && isGlass ? primaryAccentCss : dialPrimary}
            stroke-width={t.isQuarter ? (isGlass ? 2.6 : 2.8) : 1.7}
            stroke-linecap="round"
            opacity={t.isQuarter ? 0.96 : 0.85}
            transform="rotate({t.angle} 110 110)"
          />
        {:else}
          <line
            x1="110"
            y1={isGlass ? 21.5 : 22}
            x2="110"
            y2={isGlass ? 25 : 25.5}
            stroke={dialSecondary}
            stroke-width="0.9"
            stroke-linecap="round"
            opacity={isGlass ? 0.55 : 0.65}
            transform="rotate({t.angle} 110 110)"
          />
        {/if}
      {/each}
    </g>

    <!-- Optional Hour Numerals (Arabic / Roman) -->
    {#if numerals !== 'minimal'}
      <g class="dial-numerals">
        {#each hourMarks as h (h.idx)}
          {#if !(showDate && !isGlass && h.idx === 3)}
            <text
              x={h.x}
              y={h.y}
              fill={dialPrimary}
              font-size={numerals === 'roman' ? (h.isQuarter ? 12.5 : 10.5) : (h.isQuarter ? 14.5 : 12.5)}
              font-weight={h.isQuarter ? '600' : '450'}
              font-family={numerals === 'roman'
                ? "Georgia, 'Times New Roman', serif"
                : "'Segoe UI Variable Display', 'SF Pro Display', system-ui, sans-serif"}
              text-anchor="middle"
              dominant-baseline="central"
              opacity={h.isQuarter ? 0.95 : 0.78}
            >
              {h.label}
            </text>
          {/if}
        {/each}
      </g>
    {/if}

    <!-- Horological AM/PM Micro-Pill at 12-below -->
    {#if showAmPm}
      <g transform="translate(92, 69)">
        <rect
          x="0"
          y="0"
          width="36"
          height="16"
          rx="8"
          fill={isGlass
            ? isLight
              ? 'rgba(15,23,42,0.09)'
              : 'rgba(255,255,255,0.12)'
            : isLight
              ? '#e8edf5'
              : 'rgba(10,14,22,0.78)'}
          stroke={isGlass
            ? 'rgba(255,255,255,0.24)'
            : isLight
              ? 'rgba(15,23,42,0.2)'
              : 'rgba(255,255,255,0.22)'}
          stroke-width="0.8"
        />
        <text
          x="18"
          y="8.4"
          fill={isGlass ? primaryAccentCss : dialPrimary}
          font-size={amPmStyle === 'zh' ? '8.4' : '8.8'}
          font-weight="700"
          letter-spacing={amPmStyle === 'zh' ? '0.6' : '0.9'}
          font-family="'Segoe UI Variable Display', 'SF Pro Display', system-ui, sans-serif"
          text-anchor="middle"
          dominant-baseline="central"
          opacity="0.94"
        >
          {amPmLabel}
        </text>
      </g>
    {/if}

    <!-- Date Window & Optional 24 Solar Term Complication -->
    {#if !isGlass}
      {#if showDate}
        <!-- Classic recessed 3 o'clock horological date aperture -->
        <g transform="translate(154, 101)">
          <rect
            x="0"
            y="0"
            width="24"
            height="18"
            rx="3.5"
            fill={isLight ? '#e8edf5' : '#0a0e16'}
            stroke={isLight ? 'rgba(15,23,42,0.22)' : 'rgba(255,255,255,0.22)'}
            stroke-width="0.9"
          />
          <text
            x="12"
            y="9.5"
            fill={dialPrimary}
            font-size="10.5"
            font-weight="700"
            font-family="'Segoe UI Variable Display', system-ui, sans-serif"
            text-anchor="middle"
            dominant-baseline="central"
          >
            {dayNum}
          </text>
        </g>
      {/if}

      {#if showSolarTerm && solarTerm}
        <!-- Classic 6 o'clock horological 24-solar-term cartouche -->
        <g transform="translate(86, 144)">
          <title>{solarTerm.tooltip}</title>
          <rect
            x="0"
            y="0"
            width="48"
            height="17"
            rx="8.5"
            fill={isLight ? '#e8edf5' : 'rgba(10,14,22,0.82)'}
            stroke={solarTerm.isExactDay
              ? primaryAccentCss
              : isLight
                ? 'rgba(15,23,42,0.2)'
                : 'rgba(255,255,255,0.22)'}
            stroke-width={solarTerm.isExactDay ? '1.05' : '0.8'}
          />
          {#if solarTerm.isExactDay}
            <circle cx="9" cy="8.5" r="2" fill={primaryAccentCss} />
          {/if}
          <text
            x={solarTerm.isExactDay ? '27' : '24'}
            y="8.9"
            fill={solarTerm.isExactDay ? primaryAccentCss : dialPrimary}
            font-size="9.2"
            font-weight="650"
            letter-spacing="1"
            font-family="'Segoe UI Variable Display', 'Noto Sans TC', system-ui, sans-serif"
            text-anchor="middle"
            dominant-baseline="central"
            opacity="0.95"
          >
            {solarTerm.name}
          </text>
        </g>
      {/if}
    {:else if showDate || (showSolarTerm && solarTerm)}
      {@const hasTerm = showSolarTerm && Boolean(solarTerm)}
      {@const pillW = showDate && hasTerm ? 94 : showDate ? 62 : 48}
      {@const pillX = 110 - pillW / 2}
      <!-- Frosted sapphire floating date & 24-solar-term pill at 6 o'clock -->
      <g transform="translate({pillX}, 142)">
        {#if hasTerm && solarTerm}
          <title>{solarTerm.tooltip}</title>
        {/if}
        <rect
          x="0"
          y="0"
          width={pillW}
          height="18"
          rx="9"
          fill={isLight ? 'rgba(15,23,42,0.08)' : 'rgba(255,255,255,0.1)'}
          stroke={hasTerm && solarTerm?.isExactDay ? primaryAccentCss : 'rgba(255,255,255,0.2)'}
          stroke-width={hasTerm && solarTerm?.isExactDay ? '1' : '0.8'}
        />
        <text
          x={pillW / 2}
          y="9.5"
          fill={dialPrimary}
          font-size="9"
          font-weight="600"
          text-anchor="middle"
          dominant-baseline="central"
          opacity="0.93"
        >
          {#if showDate && hasTerm && solarTerm}
            {monthDay} {weekChar}<tspan fill={dialSecondary}> · </tspan><tspan fill={solarTerm.isExactDay ? primaryAccentCss : dialPrimary} font-weight="700">{solarTerm.name}</tspan>
          {:else if showDate}
            {monthDay} {weekChar}
          {:else if solarTerm}
            <tspan fill={solarTerm.isExactDay ? primaryAccentCss : dialPrimary} font-weight="700">{solarTerm.name}</tspan>
          {/if}
        </text>
      </g>
    {/if}

    <!-- === HOUR HAND === -->
    <g transform="rotate({hourDeg} 110 110)" filter="url(#handShadow)">
      {#if !isGlass}
        <!-- Faceted Dauphine hour hand -->
        <polygon points="110,55 114.6,112 110,121 105.4,112" fill={dialPrimary} />
        <line x1="110" y1="64" x2="110" y2="96" stroke={isLight ? '#ffffff' : primaryAccentCss} stroke-width="1.3" stroke-linecap="round" opacity="0.7" />
      {:else}
        <!-- Modern luminous baton hour hand -->
        <rect x="107.2" y="57" width="5.6" height="58" rx="2.8" fill={dialPrimary} />
        <rect x="109" y="63" width="2" height="28" rx="1" fill={primaryAccentCss} opacity="0.88" />
      {/if}
    </g>

    <!-- === MINUTE HAND === -->
    <g transform="rotate({minDeg} 110 110)" filter="url(#handShadow)">
      {#if !isGlass}
        <polygon points="110,33 113.4,113 110,124 106.6,113" fill={dialPrimary} />
        <line x1="110" y1="43" x2="110" y2="96" stroke={isLight ? '#ffffff' : primaryAccentCss} stroke-width="1.1" stroke-linecap="round" opacity="0.72" />
      {:else}
        <rect x="108" y="34" width="4" height="82" rx="2" fill={dialPrimary} />
        <rect x="109.2" y="40" width="1.6" height="44" rx="0.8" fill={primaryAccentCss} opacity="0.78" />
      {/if}
    </g>

    <!-- === SECOND HAND === -->
    {#if showSeconds}
      <g
        transform="rotate({secDeg} 110 110)"
        filter={isGlass ? 'url(#lumeGlow)' : 'url(#handShadow)'}
      >
        <line
          x1="110"
          y1="133"
          x2="110"
          y2="27"
          stroke={accentHand}
          stroke-width="1.65"
          stroke-linecap="round"
        />
        <!-- Classic counterweight -->
        <circle cx="110" cy="127" r="3" fill={accentHand} />
      </g>
    {/if}

    <!-- Center pinion cap -->
    <circle cx="110" cy="110" r="5.6" fill={dialPrimary} />
    <circle cx="110" cy="110" r="2.6" fill={accentHand} />

    <!-- Crystal dome specular highlight arc -->
    {#if isGlass}
      <path
        d="M 35 74 A 86 86 0 0 1 178 62 C 145 86, 84 92, 35 74 Z"
        fill="url(#crystalGlare)"
        pointer-events="none"
      />
    {:else}
      <path
        d="M 42 64 A 84 84 0 0 1 172 56 C 140 72, 85 76, 42 64 Z"
        fill="url(#crystalGlare)"
        opacity="0.42"
        pointer-events="none"
      />
    {/if}
  </svg>
</div>

<style>
  .analog-stage {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 8px;
  }

  .clock-svg {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 100%;
    max-width: 100%;
    max-height: 100%;
    overflow: visible;
    filter: drop-shadow(0 6px 16px rgba(0, 0, 0, 0.36));
  }

  .glass-mode .clock-svg {
    filter: drop-shadow(0 0 calc(12px * var(--clock-glow-str)) rgba(var(--clock-glow-rgb), 0.32))
      drop-shadow(0 6px 16px rgba(0, 0, 0, 0.32));
  }
</style>
