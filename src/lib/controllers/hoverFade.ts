import type { InteractiveRect } from '../models/settings';
import { setHoverInteractiveRects } from './ipc';

/**
 * Collect logical CSS bounding boxes of all `[data-hover-keep]` elements inside `root`
 * so the native Win32 poller keeps buttons and drag handles clickable while letting clicks
 * pass straight through the faded non-button surface.
 */
export function collectHoverKeepRects(root: HTMLElement | null): InteractiveRect[] {
  if (!root) return [];
  const nodes = root.querySelectorAll<HTMLElement>('[data-hover-keep]');
  const rects: InteractiveRect[] = [];
  for (const el of nodes) {
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    // Account for CSS `zoom` on ancestor `.widget-shell` if present so coordinates match viewport CSS px
    let zoom = 1;
    let cur: HTMLElement | null = el;
    while (cur && cur !== document.body) {
      const z = parseFloat(getComputedStyle(cur).zoom || '1');
      if (Number.isFinite(z) && z > 0 && Math.abs(z - 1) > 0.001) {
        zoom *= z;
      }
      cur = cur.parentElement;
    }
    rects.push({
      x: r.left * zoom,
      y: r.top * zoom,
      w: r.width * zoom,
      h: r.height * zoom,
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

  const root = getRoot();
  if (root && typeof ResizeObserver !== 'undefined') {
    ro = new ResizeObserver(() => schedule());
    ro.observe(root);
  }
  if (root && typeof MutationObserver !== 'undefined') {
    mo = new MutationObserver(() => schedule());
    mo.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style', 'data-hover-keep'] });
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
      void setHoverInteractiveRects([], true);
    },
  };
}
