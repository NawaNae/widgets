import type { InteractiveRect } from '../models/settings';
import { setHoverInteractiveRects } from './ipc';

let cachedBcrIncludesZoom: boolean | null = null;

/**
 * Chromium 128+ (modern Edge WebView2) returns viewport-scaled coordinates from
 * `getBoundingClientRect()` that ALREADY include ancestor CSS `zoom`.
 * Older Chromium (<128) returned unzoomed coordinates. Detect once at runtime so
 * interactive hit-test rectangles never drift on zoomed widgets (especially near bottom edges).
 */
function doesBcrIncludeZoom(): boolean {
  if (cachedBcrIncludesZoom !== null) return cachedBcrIncludesZoom;
  if (typeof document === 'undefined' || !document.body) return true;
  const probe = document.createElement('div');
  probe.style.cssText =
    'position:fixed;left:-9999px;top:-9999px;width:100px;height:10px;zoom:2;pointer-events:none;visibility:hidden;';
  document.body.appendChild(probe);
  const w = probe.getBoundingClientRect().width;
  probe.remove();
  cachedBcrIncludesZoom = w > 150;
  return cachedBcrIncludesZoom;
}

/**
 * Collect logical CSS bounding boxes of all `[data-hover-keep]` elements inside `root`
 * so the native Win32 poller keeps buttons and drag handles clickable while letting clicks
 * pass straight through the faded non-button surface.
 */
export function collectHoverKeepRects(root: HTMLElement | null): InteractiveRect[] {
  if (!root) return [];
  const bcrHasZoom = doesBcrIncludeZoom();
  const nodes = root.querySelectorAll<HTMLElement>('[data-hover-keep]');
  const rects: InteractiveRect[] = [];
  for (const el of nodes) {
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;

    let scale = 1;
    if (!bcrHasZoom) {
      let cur: HTMLElement | null = el;
      while (cur && cur !== document.body) {
        const z = parseFloat(getComputedStyle(cur).zoom || '1');
        if (Number.isFinite(z) && z > 0 && Math.abs(z - 1) > 0.001) {
          scale *= z;
        }
        cur = cur.parentElement;
      }
    }

    rects.push({
      x: r.left * scale,
      y: r.top * scale,
      w: r.width * scale,
      h: r.height * scale,
    });
  }
  return rects;
}

export interface HoverZoneReporter {
  sync: (paused: boolean) => void;
  destroy: () => void;
}

export function createHoverZoneReporter(
  getRoot: () => HTMLElement | null,
  isPaused: () => boolean,
): HoverZoneReporter {
  let raf: number | null = null;
  let lastKey = '';
  let ro: ResizeObserver | undefined;
  let mo: MutationObserver | undefined;

  const pushNow = (pausedOverride?: boolean) => {
    const paused = pausedOverride ?? isPaused();
    const rects = paused ? [] : collectHoverKeepRects(getRoot());
    const key = `${paused ? '1' : '0'}:${rects
      .map((r) => `${Math.round(r.x)},${Math.round(r.y)},${Math.round(r.w)},${Math.round(r.h)}`)
      .join(';')}`;
    if (key === lastKey) return;
    lastKey = key;
    void setHoverInteractiveRects(rects, paused);
  };

  const schedule = () => {
    if (raf !== null) return;
    raf = requestAnimationFrame(() => {
      raf = null;
      pushNow();
    });
  };

  const handleScroll = () => schedule();
  const handleResize = () => schedule();

  const root = getRoot();
  if (root && typeof ResizeObserver !== 'undefined') {
    ro = new ResizeObserver(() => schedule());
    ro.observe(root);
  }
  if (root && typeof MutationObserver !== 'undefined') {
    mo = new MutationObserver(() => schedule());
    mo.observe(root, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['class', 'style', 'data-hover-keep'],
    });
  }
  if (root) {
    root.addEventListener('scroll', handleScroll, true);
  }
  if (typeof window !== 'undefined') {
    window.addEventListener('resize', handleResize);
  }

  return {
    sync: (paused: boolean) => {
      if (raf !== null) {
        cancelAnimationFrame(raf);
        raf = null;
      }
      pushNow(paused);
    },
    destroy: () => {
      if (raf !== null) cancelAnimationFrame(raf);
      ro?.disconnect();
      mo?.disconnect();
      root?.removeEventListener('scroll', handleScroll, true);
      if (typeof window !== 'undefined') {
        window.removeEventListener('resize', handleResize);
      }
      void setHoverInteractiveRects([], true);
    },
  };
}
