<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ALL_MA_PERIODS,
    MA_COLOR_MAP,
    formatQuotePrice,
    formatSignedPercent,
    formatVolumeCompact,
    getQuoteTone,
    isRedUpForTicker,
    type MarketColorScheme,
    type TickerChartBundle,
  } from '../../models/market';

  interface Props {
    bundle: TickerChartBundle | null;
    loading?: boolean;
    colorScheme: MarketColorScheme;
    visibleMas: number[];
    showVolume: boolean;
    showKd: boolean;
    showMacd: boolean;
    showVwap: boolean;
    compact?: boolean;
    keepInteractive?: boolean;
    themeKey?: string;
  }

  let {
    bundle,
    loading = false,
    colorScheme,
    visibleMas,
    showVolume,
    showKd,
    showMacd,
    showVwap,
    compact = false,
    keepInteractive = true,
    themeKey = '',
  }: Props = $props();

  let wrapEl = $state<HTMLDivElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let width = $state(320);
  let height = $state(180);

  // Interactive zoom/pan window over `bundle.bars` (for candlestick timeframes)
  let visibleCount = $state(70);
  let rightOffset = $state(0); // bars offset from the rightmost (latest) bar
  let hoverIndex = $state<number | null>(null);
  let hoverY = $state<number | null>(null);

  let isDragging = false;
  let dragStartX = 0;
  let dragStartOffset = 0;
  let lastBundleKey = '';

  const isIntraday = $derived(bundle?.timeframe === 'intraday');

  // Reset viewport when switching symbol or timeframe
  $effect(() => {
    const key = bundle ? `${bundle.quote.symbol}:${bundle.timeframe}` : '';
    if (key && key !== lastBundleKey) {
      lastBundleKey = key;
      rightOffset = 0;
      hoverIndex = null;
      visibleCount = compact ? 40 : 72;
    }
  });

  function computeWindowSlice() {
    const total = bundle?.bars.length ?? 0;
    if (total === 0) return { start: 0, end: 0, count: 0 };
    if (isIntraday) {
      return { start: 0, end: total, count: total };
    }
    const clampedCount = Math.max(18, Math.min(total, Math.min(240, visibleCount)));
    const maxOffset = Math.max(0, total - clampedCount);
    const clampedOffset = Math.max(0, Math.min(maxOffset, rightOffset));
    const end = total - clampedOffset;
    const start = Math.max(0, end - clampedCount);
    return { start, end, count: end - start };
  }

  const activeBarIndex = $derived.by(() => {
    const total = bundle?.bars.length ?? 0;
    if (total === 0) return null;
    if (hoverIndex !== null && hoverIndex >= 0 && hoverIndex < total) {
      return hoverIndex;
    }
    const { end } = computeWindowSlice();
    return Math.max(0, end - 1);
  });

  const hudSnapshot = $derived.by(() => {
    if (!bundle || activeBarIndex === null) return null;
    const idx = activeBarIndex;
    const bar = bundle.bars[idx];
    if (!bar) return null;
    const prevClose = idx > 0 ? bundle.bars[idx - 1].close : bundle.quote.previousClose || bar.open;
    const pct = prevClose > 0 ? ((bar.close - prevClose) / prevClose) * 100 : 0;
    const { start, end } = computeWindowSlice();
    const firstVisible = bundle.bars[start];
    const lastVisible = bundle.bars[Math.max(start, end - 1)];
    const rangePct =
      !isIntraday && firstVisible && lastVisible && firstVisible.open > 0
        ? ((lastVisible.close - firstVisible.open) / firstVisible.open) * 100
        : null;
    const mas = isIntraday
      ? []
      : bundle.indicators.mas
          .filter((m) => visibleMas.includes(m.period))
          .map((m) => ({
            period: m.period,
            color: MA_COLOR_MAP[m.period] ?? '#94a3b8',
            value: m.values[idx],
          }))
          .filter((m) => m.value !== null && Number.isFinite(m.value));
    return {
      bar,
      pct,
      rangePct,
      vwap: bundle.indicators.vwap[idx] ?? null,
      mas,
      k: bundle.indicators.kdK[idx] ?? null,
      d: bundle.indicators.kdD[idx] ?? null,
      dif: bundle.indicators.macdDif[idx] ?? null,
      dea: bundle.indicators.macdDea[idx] ?? null,
      osc: bundle.indicators.macdOsc[idx] ?? null,
    };
  });

  function readCssColors() {
    const cs = wrapEl ? getComputedStyle(wrapEl) : null;
    const pick = (name: string, fallback: string) => {
      const v = cs?.getPropertyValue(name)?.trim();
      return v && v.length > 0 ? v : fallback;
    };
    const red = pick('--market-red', '#f87171');
    const green = pick('--market-green', '#34d399');
    const textMuted = pick('--text-muted', 'rgba(204, 216, 232, 0.62)');
    const textSecondary = pick('--text-secondary', 'rgba(232, 239, 248, 0.8)');
    const textPrimary = pick('--text-primary', '#f4f7fb');
    const borderInner = pick('--border-inner', 'rgba(255, 255, 255, 0.1)');
    const accent = pick('--accent-primary', '#60cdff');
    const elevated = pick('--surface-elevated', 'rgba(22, 29, 40, 0.96)');
    return { red, green, textMuted, textSecondary, textPrimary, borderInner, accent, elevated };
  }

  function hexOrCssWithAlpha(cssColor: string, alpha: number): string {
    if (cssColor.startsWith('#')) {
      const clean = cssColor.slice(1);
      if (clean.length === 6) {
        const r = parseInt(clean.slice(0, 2), 16);
        const g = parseInt(clean.slice(2, 4), 16);
        const b = parseInt(clean.slice(4, 6), 16);
        return `rgba(${r}, ${g}, ${b}, ${alpha})`;
      }
    }
    if (cssColor.startsWith('rgb(')) {
      return cssColor.replace('rgb(', 'rgba(').replace(')', `, ${alpha})`);
    }
    return cssColor;
  }

  function renderChart() {
    if (!canvasEl || !wrapEl) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dpr = Math.max(1, Math.min(2.5, window.devicePixelRatio || 1));
    const w = Math.max(120, Math.floor(width));
    const h = Math.max(80, Math.floor(height));

    if (canvasEl.width !== Math.round(w * dpr) || canvasEl.height !== Math.round(h * dpr)) {
      canvasEl.width = Math.round(w * dpr);
      canvasEl.height = Math.round(h * dpr);
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    if (!bundle || bundle.bars.length === 0) return;

    const colors = readCssColors();
    const redUp = isRedUpForTicker(bundle.quote.region, colorScheme);
    const upColor = redUp ? colors.red : colors.green;
    const downColor = redUp ? colors.green : colors.red;

    const { start, end, count } = computeWindowSlice();
    if (count <= 0) return;
    const bars = bundle.bars;

    // Layout padding
    const padLeft = compact ? 4 : 6;
    const padRight = compact ? 42 : 54;
    const padTop = compact ? 6 : 8;
    const axisBottom = compact ? 14 : 18;
    const plotW = Math.max(40, w - padLeft - padRight);
    const totalPlotH = Math.max(40, h - padTop - axisBottom);

    // Determine active sub-panes
    const hasVolPane = !compact && showVolume && bars.some((b) => b.volume > 0);
    const hasKdPane = !compact && !isIntraday && showKd;
    const hasMacdPane = !compact && !isIntraday && showMacd;

    const subCount = (hasVolPane ? 1 : 0) + (hasKdPane ? 1 : 0) + (hasMacdPane ? 1 : 0);
    const gap = 8;
    const subRatio = subCount === 0 ? 0 : subCount === 1 ? 0.24 : subCount === 2 ? 0.2 : 0.17;
    const mainH = Math.max(
      48,
      Math.floor((totalPlotH - subCount * gap) * (1 - subCount * subRatio)),
    );
    const subH = subCount > 0 ? Math.max(30, Math.floor((totalPlotH - mainH - subCount * gap) / subCount)) : 0;

    let cursorY = padTop;
    const mainRect = { x: padLeft, y: cursorY, w: plotW, h: mainH };
    cursorY += mainH + gap;
    const volRect = hasVolPane ? { x: padLeft, y: cursorY, w: plotW, h: subH } : null;
    if (hasVolPane) cursorY += subH + gap;
    const kdRect = hasKdPane ? { x: padLeft, y: cursorY, w: plotW, h: subH } : null;
    if (hasKdPane) cursorY += subH + gap;
    const macdRect = hasMacdPane ? { x: padLeft, y: cursorY, w: plotW, h: subH } : null;

    const stepX = plotW / Math.max(1, count);
    const xFor = (globalIdx: number) => padLeft + (globalIdx - start + 0.5) * stepX;

    // 1. Compute Y-range for main pane
    let minP = Infinity;
    let maxP = -Infinity;
    for (let i = start; i < end; i++) {
      const b = bars[i];
      if (isIntraday) {
        if (b.close < minP) minP = b.close;
        if (b.close > maxP) maxP = b.close;
      } else {
        if (b.low < minP) minP = b.low;
        if (b.high > maxP) maxP = b.high;
        for (const ma of bundle.indicators.mas) {
          if (!visibleMas.includes(ma.period)) continue;
          const v = ma.values[i];
          if (v !== null && Number.isFinite(v)) {
            if (v < minP) minP = v;
            if (v > maxP) maxP = v;
          }
        }
      }
    }
    if (isIntraday && bundle.quote.previousClose > 0) {
      minP = Math.min(minP, bundle.quote.previousClose);
      maxP = Math.max(maxP, bundle.quote.previousClose);
    }
    if (!Number.isFinite(minP) || !Number.isFinite(maxP)) return;
    const rawSpan = maxP - minP;
    const padP = rawSpan > 1e-6 ? rawSpan * 0.08 : Math.max(maxP * 0.01, 0.5);
    minP -= padP;
    maxP += padP;
    const yForPrice = (p: number) => mainRect.y + ((maxP - p) / (maxP - minP)) * mainRect.h;

    // 2. Subtle grid & right Y-axis labels for main pane
    ctx.font = '500 10px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
    ctx.textBaseline = 'middle';
    const gridRows = compact ? 2 : 4;
    for (let g = 0; g <= gridRows; g++) {
      const ratio = g / gridRows;
      const gy = mainRect.y + ratio * mainRect.h;
      const val = maxP - ratio * (maxP - minP);

      ctx.strokeStyle = colors.borderInner;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(mainRect.x, Math.round(gy) + 0.5);
      ctx.lineTo(mainRect.x + mainRect.w, Math.round(gy) + 0.5);
      ctx.stroke();

      ctx.fillStyle = colors.textMuted;
      ctx.textAlign = 'left';
      ctx.fillText(
        formatQuotePrice(val, bundle.quote.region, bundle.quote.isIndex),
        mainRect.x + mainRect.w + 5,
        gy,
      );
    }

    // 3. Draw Main Series: Intraday Curve OR Candlesticks + MAs
    if (isIntraday) {
      const refPrice = bundle.quote.previousClose > 0 ? bundle.quote.previousClose : bars[start].open;
      const refY = yForPrice(refPrice);

      // Previous-close dashed baseline
      ctx.save();
      ctx.setLineDash([4, 3]);
      ctx.strokeStyle = colors.textMuted;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(mainRect.x, refY);
      ctx.lineTo(mainRect.x + mainRect.w, refY);
      ctx.stroke();
      ctx.restore();

      const lastClose = bars[end - 1].close;
      const lineColor = lastClose >= refPrice ? upColor : downColor;

      // Area gradient fill
      ctx.beginPath();
      for (let i = start; i < end; i++) {
        const px = xFor(i);
        const py = yForPrice(bars[i].close);
        if (i === start) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.lineTo(xFor(end - 1), mainRect.y + mainRect.h);
      ctx.lineTo(xFor(start), mainRect.y + mainRect.h);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, mainRect.y, 0, mainRect.y + mainRect.h);
      grad.addColorStop(0, hexOrCssWithAlpha(lineColor, 0.28));
      grad.addColorStop(1, hexOrCssWithAlpha(lineColor, 0.01));
      ctx.fillStyle = grad;
      ctx.fill();

      // Main intraday line
      ctx.beginPath();
      for (let i = start; i < end; i++) {
        const px = xFor(i);
        const py = yForPrice(bars[i].close);
        if (i === start) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.strokeStyle = lineColor;
      ctx.lineWidth = compact ? 1.6 : 1.9;
      ctx.lineJoin = 'round';
      ctx.stroke();

      // Optional VWAP dashed amber overlay
      if (showVwap && !compact) {
        ctx.save();
        ctx.setLineDash([3, 3]);
        ctx.strokeStyle = '#fbbf24';
        ctx.lineWidth = 1.25;
        ctx.beginPath();
        let started = false;
        for (let i = start; i < end; i++) {
          const v = bundle.indicators.vwap[i];
          if (v === null || !Number.isFinite(v)) continue;
          const px = xFor(i);
          const py = yForPrice(v);
          if (!started) {
            ctx.moveTo(px, py);
            started = true;
          } else {
            ctx.lineTo(px, py);
          }
        }
        ctx.stroke();
        ctx.restore();
      }

      // Compact embedded subtle volume bars at bottom of main pane
      if (compact) {
        let maxV = 0;
        for (let i = start; i < end; i++) {
          if (bars[i].volume > maxV) maxV = bars[i].volume;
        }
        if (maxV > 0) {
          const vHeight = mainRect.h * 0.2;
          const bw = Math.max(1, stepX * 0.65);
          for (let i = start; i < end; i++) {
            const v = bars[i].volume;
            if (v <= 0) continue;
            const bh = (v / maxV) * vHeight;
            const px = xFor(i) - bw / 2;
            const py = mainRect.y + mainRect.h - bh;
            ctx.fillStyle = hexOrCssWithAlpha(
              bars[i].close >= bars[i].open ? upColor : downColor,
              0.24,
            );
            ctx.fillRect(px, py, bw, bh);
          }
        }
      }
    } else {
      // Candlesticks
      const candleW = Math.max(1.5, Math.min(12, stepX * 0.68));
      for (let i = start; i < end; i++) {
        const b = bars[i];
        const cx = xFor(i);
        const isUp = b.close >= b.open;
        const col = isUp ? upColor : downColor;
        const yHigh = yForPrice(b.high);
        const yLow = yForPrice(b.low);
        const yOpen = yForPrice(b.open);
        const yClose = yForPrice(b.close);

        // Wick
        ctx.strokeStyle = col;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(Math.round(cx) + 0.5, yHigh);
        ctx.lineTo(Math.round(cx) + 0.5, yLow);
        ctx.stroke();

        // Body
        const top = Math.min(yOpen, yClose);
        const bodyH = Math.max(1.2, Math.abs(yClose - yOpen));
        ctx.fillStyle = col;
        ctx.fillRect(cx - candleW / 2, top, candleW, bodyH);
      }

      // Moving Averages
      for (const ma of bundle.indicators.mas) {
        if (!visibleMas.includes(ma.period)) continue;
        ctx.strokeStyle = MA_COLOR_MAP[ma.period] ?? '#94a3b8';
        ctx.lineWidth = compact ? 1.0 : 1.25;
        ctx.beginPath();
        let started = false;
        for (let i = start; i < end; i++) {
          const v = ma.values[i];
          if (v === null || !Number.isFinite(v)) {
            started = false;
            continue;
          }
          const px = xFor(i);
          const py = yForPrice(v);
          if (!started) {
            ctx.moveTo(px, py);
            started = true;
          } else {
            ctx.lineTo(px, py);
          }
        }
        ctx.stroke();
      }
    }

    // 4. Volume Sub-pane
    if (volRect) {
      let maxV = 1;
      for (let i = start; i < end; i++) {
        if (bars[i].volume > maxV) maxV = bars[i].volume;
      }
      ctx.strokeStyle = colors.borderInner;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(volRect.x, Math.round(volRect.y) + 0.5);
      ctx.lineTo(volRect.x + volRect.w, Math.round(volRect.y) + 0.5);
      ctx.stroke();

      const barW = Math.max(1.2, Math.min(10, stepX * 0.64));
      for (let i = start; i < end; i++) {
        const b = bars[i];
        const bh = (b.volume / maxV) * (volRect.h - 4);
        const isUp = i > 0 ? b.close >= bars[i - 1].close : b.close >= b.open;
        ctx.fillStyle = hexOrCssWithAlpha(isUp ? upColor : downColor, 0.72);
        ctx.fillRect(xFor(i) - barW / 2, volRect.y + volRect.h - bh, barW, bh);
      }

      // 5-bar volume MA line
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 1;
      ctx.beginPath();
      let started = false;
      for (let i = start; i < end; i++) {
        const vm = bundle.indicators.volMa5[i];
        if (vm === null || !Number.isFinite(vm)) continue;
        const px = xFor(i);
        const py = volRect.y + volRect.h - (vm / maxV) * (volRect.h - 4);
        if (!started) {
          ctx.moveTo(px, py);
          started = true;
        } else {
          ctx.lineTo(px, py);
        }
      }
      ctx.stroke();

      ctx.fillStyle = colors.textMuted;
      ctx.textAlign = 'left';
      ctx.fillText('VOL', volRect.x + 3, volRect.y + 7);
      ctx.fillText(
        formatVolumeCompact(maxV, bundle.quote.region),
        volRect.x + volRect.w + 5,
        volRect.y + 8,
      );
    }

    // 5. KD(9,3,3) Sub-pane
    if (kdRect) {
      const yKd = (v: number) => kdRect.y + ((100 - Math.max(0, Math.min(100, v))) / 100) * kdRect.h;

      ctx.strokeStyle = colors.borderInner;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(kdRect.x, Math.round(kdRect.y) + 0.5);
      ctx.lineTo(kdRect.x + kdRect.w, Math.round(kdRect.y) + 0.5);
      ctx.stroke();

      // 80 / 20 reference dashed lines
      ctx.save();
      ctx.setLineDash([3, 3]);
      ctx.strokeStyle = colors.borderInner;
      for (const lvl of [80, 20]) {
        const ly = yKd(lvl);
        ctx.beginPath();
        ctx.moveTo(kdRect.x, ly);
        ctx.lineTo(kdRect.x + kdRect.w, ly);
        ctx.stroke();
        ctx.fillStyle = colors.textMuted;
        ctx.textAlign = 'left';
        ctx.fillText(String(lvl), kdRect.x + kdRect.w + 5, ly);
      }
      ctx.restore();

      const drawSeries = (arr: Array<number | null>, stroke: string) => {
        ctx.strokeStyle = stroke;
        ctx.lineWidth = 1.25;
        ctx.beginPath();
        let started = false;
        for (let i = start; i < end; i++) {
          const v = arr[i];
          if (v === null || !Number.isFinite(v)) continue;
          const px = xFor(i);
          const py = yKd(v);
          if (!started) {
            ctx.moveTo(px, py);
            started = true;
          } else {
            ctx.lineTo(px, py);
          }
        }
        ctx.stroke();
      };
      drawSeries(bundle.indicators.kdK, '#fbbf24');
      drawSeries(bundle.indicators.kdD, '#60cdff');

      ctx.fillStyle = colors.textMuted;
      ctx.textAlign = 'left';
      ctx.fillText('KD(9,3,3)', kdRect.x + 3, kdRect.y + 7);
    }

    // 6. MACD(12,26,9) Sub-pane
    if (macdRect) {
      let maxAbs = 0.01;
      for (let i = start; i < end; i++) {
        for (const v of [
          bundle.indicators.macdDif[i],
          bundle.indicators.macdDea[i],
          bundle.indicators.macdOsc[i],
        ]) {
          if (v !== null && Number.isFinite(v)) {
            maxAbs = Math.max(maxAbs, Math.abs(v));
          }
        }
      }
      const yMacd = (v: number) => macdRect.y + ((maxAbs - v) / (2 * maxAbs)) * macdRect.h;
      const zeroY = yMacd(0);

      ctx.strokeStyle = colors.borderInner;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(macdRect.x, Math.round(macdRect.y) + 0.5);
      ctx.lineTo(macdRect.x + macdRect.w, Math.round(macdRect.y) + 0.5);
      ctx.moveTo(macdRect.x, Math.round(zeroY) + 0.5);
      ctx.lineTo(macdRect.x + macdRect.w, Math.round(zeroY) + 0.5);
      ctx.stroke();

      // OSC Histogram
      const barW = Math.max(1.2, Math.min(8, stepX * 0.56));
      for (let i = start; i < end; i++) {
        const osc = bundle.indicators.macdOsc[i];
        if (osc === null || !Number.isFinite(osc)) continue;
        const py = yMacd(osc);
        ctx.fillStyle = hexOrCssWithAlpha(osc >= 0 ? upColor : downColor, 0.72);
        ctx.fillRect(xFor(i) - barW / 2, Math.min(zeroY, py), barW, Math.max(1, Math.abs(py - zeroY)));
      }

      const drawMacdLine = (arr: Array<number | null>, stroke: string) => {
        ctx.strokeStyle = stroke;
        ctx.lineWidth = 1.2;
        ctx.beginPath();
        let started = false;
        for (let i = start; i < end; i++) {
          const v = arr[i];
          if (v === null || !Number.isFinite(v)) continue;
          const px = xFor(i);
          const py = yMacd(v);
          if (!started) {
            ctx.moveTo(px, py);
            started = true;
          } else {
            ctx.lineTo(px, py);
          }
        }
        ctx.stroke();
      };
      drawMacdLine(bundle.indicators.macdDif, '#fbbf24');
      drawMacdLine(bundle.indicators.macdDea, '#c084fc');

      ctx.fillStyle = colors.textMuted;
      ctx.textAlign = 'left';
      ctx.fillText('MACD', macdRect.x + 3, macdRect.y + 7);
      ctx.fillText(maxAbs.toFixed(1), macdRect.x + macdRect.w + 5, macdRect.y + 8);
    }

    // 7. Bottom X-axis time labels
    ctx.fillStyle = colors.textMuted;
    ctx.textAlign = 'center';
    const labelCount = compact ? 3 : Math.min(5, Math.max(3, Math.floor(plotW / 86)));
    for (let k = 0; k < labelCount; k++) {
      const idx =
        labelCount === 1
          ? start
          : start + Math.round((k / (labelCount - 1)) * Math.max(0, count - 1));
      const bar = bars[idx];
      if (!bar) continue;
      const lx = Math.max(padLeft + 24, Math.min(padLeft + plotW - 24, xFor(idx)));
      const text = isIntraday ? bar.label : bar.label.slice(2); // e.g. "26/12/18"
      ctx.fillText(text, lx, h - axisBottom / 2);
    }

    // 8. Interactive Crosshair & Live Price Tag
    if (!compact && hoverIndex !== null && hoverIndex >= start && hoverIndex < end) {
      const cx = xFor(hoverIndex);
      const b = bars[hoverIndex];
      const cy =
        hoverY !== null && hoverY >= mainRect.y && hoverY <= mainRect.y + mainRect.h
          ? hoverY
          : yForPrice(b.close);

      ctx.save();
      ctx.setLineDash([3, 3]);
      ctx.strokeStyle = colors.textSecondary;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(Math.round(cx) + 0.5, mainRect.y);
      ctx.lineTo(Math.round(cx) + 0.5, h - axisBottom);
      if (cy >= mainRect.y && cy <= mainRect.y + mainRect.h) {
        ctx.moveTo(mainRect.x, Math.round(cy) + 0.5);
        ctx.lineTo(mainRect.x + mainRect.w, Math.round(cy) + 0.5);
      }
      ctx.stroke();
      ctx.restore();

      // Highlight dot on close
      ctx.fillStyle = colors.accent;
      ctx.beginPath();
      ctx.arc(cx, yForPrice(b.close), 3, 0, Math.PI * 2);
      ctx.fill();

      // Right axis price pill at hovered close
      const tagY = Math.max(mainRect.y + 8, Math.min(mainRect.y + mainRect.h - 8, yForPrice(b.close)));
      const priceText = formatQuotePrice(b.close, bundle.quote.region, bundle.quote.isIndex);
      ctx.fillStyle = colors.accent;
      ctx.fillRect(mainRect.x + mainRect.w + 2, tagY - 8, padRight - 3, 16);
      ctx.fillStyle = '#0b1420';
      ctx.font = '700 10px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';
      ctx.textAlign = 'left';
      ctx.fillText(priceText, mainRect.x + mainRect.w + 5, tagY);
    }
  }

  $effect(() => {
    void bundle;
    void width;
    void height;
    void colorScheme;
    void visibleMas;
    void showVolume;
    void showKd;
    void showMacd;
    void showVwap;
    void compact;
    void visibleCount;
    void rightOffset;
    void hoverIndex;
    void hoverY;
    void themeKey;
    renderChart();
  });

  function pointerToIndex(clientX: number): number | null {
    if (!wrapEl || !bundle || bundle.bars.length === 0) return null;
    const rect = wrapEl.getBoundingClientRect();
    const padLeft = compact ? 4 : 6;
    const padRight = compact ? 42 : 54;
    const plotW = Math.max(40, rect.width - padLeft - padRight);
    const localX = clientX - rect.left - padLeft;
    if (localX < 0 || localX > plotW) return null;
    const { start, count } = computeWindowSlice();
    const rel = Math.floor((localX / plotW) * count);
    return Math.max(start, Math.min(start + count - 1, start + rel));
  }

  function handlePointerMove(e: PointerEvent) {
    if (compact || !wrapEl || !bundle) return;
    const rect = wrapEl.getBoundingClientRect();
    hoverY = e.clientY - rect.top;

    if (isDragging && !isIntraday) {
      const dx = e.clientX - dragStartX;
      const plotW = Math.max(40, rect.width - 60);
      const { count } = computeWindowSlice();
      const barsPerPx = count / plotW;
      const deltaBars = Math.round(dx * barsPerPx);
      const maxOffset = Math.max(0, bundle.bars.length - count);
      rightOffset = Math.max(0, Math.min(maxOffset, dragStartOffset + deltaBars));
    }

    hoverIndex = pointerToIndex(e.clientX);
  }

  function handlePointerDown(e: PointerEvent) {
    if (compact || isIntraday || e.button !== 0) return;
    isDragging = true;
    dragStartX = e.clientX;
    dragStartOffset = rightOffset;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function handlePointerUp(e: PointerEvent) {
    if (!isDragging) return;
    isDragging = false;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // Ignore
    }
  }

  function handlePointerLeave() {
    isDragging = false;
    hoverIndex = null;
    hoverY = null;
  }

  function handleWheel(e: WheelEvent) {
    if (compact || isIntraday || !bundle || bundle.bars.length <= 18) return;
    e.preventDefault();
    const factor = e.deltaY > 0 ? 1.15 : 0.87;
    const next = Math.round(visibleCount * factor);
    visibleCount = Math.max(18, Math.min(Math.min(240, bundle.bars.length), next));
  }

  function handleDblClick() {
    if (compact || isIntraday) return;
    rightOffset = 0;
    visibleCount = 72;
  }

  onMount(() => {
    if (!wrapEl || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        if (entry.contentRect.width > 0 && entry.contentRect.height > 0) {
          width = entry.contentRect.width;
          height = entry.contentRect.height;
        }
      }
    });
    ro.observe(wrapEl);
    return () => ro.disconnect();
  });
</script>

<div class="chart-root" class:compact>
  {#if !compact && hudSnapshot && bundle}
    <div class="chart-hud t-num">
      <span class="hud-date">{hudSnapshot.bar.label}</span>
      {#if isIntraday}
        <span>價 <b>{formatQuotePrice(hudSnapshot.bar.close, bundle.quote.region, bundle.quote.isIndex)}</b></span>
        {#if showVwap && hudSnapshot.vwap !== null}
          <span class="hud-vwap">均 {formatQuotePrice(hudSnapshot.vwap, bundle.quote.region, bundle.quote.isIndex)}</span>
        {/if}
        {#if hudSnapshot.bar.volume > 0}
          <span>量 {formatVolumeCompact(hudSnapshot.bar.volume, bundle.quote.region)}</span>
        {/if}
      {:else}
        {@const barTone = getQuoteTone(hudSnapshot.pct, bundle.quote.region, colorScheme)}
        <span>開 {formatQuotePrice(hudSnapshot.bar.open, bundle.quote.region, bundle.quote.isIndex)}</span>
        <span>高 {formatQuotePrice(hudSnapshot.bar.high, bundle.quote.region, bundle.quote.isIndex)}</span>
        <span>低 {formatQuotePrice(hudSnapshot.bar.low, bundle.quote.region, bundle.quote.isIndex)}</span>
        <span>收 <b>{formatQuotePrice(hudSnapshot.bar.close, bundle.quote.region, bundle.quote.isIndex)}</b></span>
        <span class="hud-pct tone-{barTone}">{formatSignedPercent(hudSnapshot.pct)}</span>
        {#if hudSnapshot.rangePct !== null}
          {@const rangeTone = getQuoteTone(hudSnapshot.rangePct, bundle.quote.region, colorScheme)}
          <span class="hud-range tone-{rangeTone}" title="目前畫面顯示區間的起始開盤至末端收盤漲跌幅">
            區間 {formatSignedPercent(hudSnapshot.rangePct)}
          </span>
        {/if}
        {#each hudSnapshot.mas.slice(0, 4) as m (m.period)}
          <span style:color={m.color}>
            MA{m.period} {formatQuotePrice(m.value!, bundle.quote.region, bundle.quote.isIndex)}
          </span>
        {/each}
        {#if showKd && hudSnapshot.k !== null && hudSnapshot.d !== null}
          <span class="hud-k">K {hudSnapshot.k.toFixed(1)}</span>
          <span class="hud-d">D {hudSnapshot.d.toFixed(1)}</span>
        {/if}
        {#if showMacd && hudSnapshot.dif !== null && hudSnapshot.osc !== null}
          <span class="hud-k">DIF {hudSnapshot.dif.toFixed(2)}</span>
          <span class="hud-macd">OSC {hudSnapshot.osc.toFixed(2)}</span>
        {/if}
      {/if}
    </div>
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="canvas-wrap"
    data-hover-keep={keepInteractive && !compact ? 'true' : undefined}
    bind:this={wrapEl}
    onpointermove={handlePointerMove}
    onpointerdown={handlePointerDown}
    onpointerup={handlePointerUp}
    onpointerleave={handlePointerLeave}
    onwheel={handleWheel}
    ondblclick={handleDblClick}
    title={compact || isIntraday ? undefined : '滾輪縮放 K 線、拖曳平移歷史、雙擊還原'}
  >
    {#if loading && (!bundle || bundle.bars.length === 0)}
      <div class="chart-placeholder">
        <span class="mini-spinner"></span>
        <span>載入線圖資料中...</span>
      </div>
    {:else if !bundle || bundle.bars.length === 0}
      <div class="chart-placeholder">暫無該週期報價資料</div>
    {/if}
    <canvas bind:this={canvasEl} class="chart-canvas"></canvas>
  </div>

  {#if !compact && !isIntraday && bundle && bundle.bars.length > 0}
    <div class="ma-legend-bar t-num">
      {#each ALL_MA_PERIODS.filter((m) => visibleMas.includes(m.period)) as m (m.period)}
        <span class="ma-dot-item">
          <span class="ma-dot" style:background={m.color}></span>
          <span>{m.label}({m.period})</span>
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  .chart-root {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
    gap: 3px;
  }

  .chart-hud {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 8px;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-secondary);
    line-height: 1.25;
    padding: 0 2px;
    flex-shrink: 0;
  }

  .chart-hud b {
    color: var(--text-primary);
    font-weight: 650;
  }

  .hud-date {
    color: var(--text-muted);
    font-weight: 600;
  }

  .hud-vwap,
  .hud-k {
    color: #fbbf24;
  }

  .hud-d {
    color: #60cdff;
  }

  .hud-macd {
    color: #c084fc;
  }

  .hud-pct,
  .hud-range {
    font-weight: 650;
  }

  .hud-range {
    padding: 0 4px;
    border-radius: 4px;
    background: var(--surface-pill);
  }

  .tone-red {
    color: var(--market-red);
  }

  .tone-green {
    color: var(--market-green);
  }

  .tone-flat {
    color: var(--text-muted);
  }

  .canvas-wrap {
    position: relative;
    flex: 1;
    min-height: 82px;
    width: 100%;
    cursor: crosshair;
    touch-action: none;
  }

  .compact .canvas-wrap {
    min-height: 64px;
    cursor: default;
  }

  .chart-canvas {
    display: block;
    width: 100%;
    height: 100%;
  }

  .chart-placeholder {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: var(--fs-caption);
    color: var(--text-muted);
    pointer-events: none;
  }

  .mini-spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--border-outer);
    border-top-color: var(--accent-primary);
    animation: spin 750ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .ma-legend-bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 9.5px;
    color: var(--text-muted);
    padding: 0 2px;
    flex-shrink: 0;
  }

  .ma-dot-item {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .ma-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
</style>
