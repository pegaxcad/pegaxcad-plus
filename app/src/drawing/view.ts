import type { Box } from "./wire";

/** Görünüm: dünya merkezi (f64) ve ölçek (CSS pikseli / dünya birimi). */
export interface View { x: number; y: number; scale: number; width: number; height: number }

const MIN_SCALE = 1e-7;
const MAX_SCALE = 1e7;
const clampScale = (s: number) => Math.min(MAX_SCALE, Math.max(MIN_SCALE, s));

export const toWorld = (v: View, px: number, py: number) => ({
  x: v.x + (px - v.width / 2) / v.scale,
  y: v.y - (py - v.height / 2) / v.scale,
});

export const pan = (v: View, dx: number, dy: number): View => ({ ...v, x: v.x - dx / v.scale, y: v.y + dy / v.scale });

/** İmlecin altındaki dünya noktası yerinde kalır. */
export function zoomAt(v: View, px: number, py: number, factor: number): View {
  const scale = clampScale(v.scale * factor);
  const w = toWorld(v, px, py);
  return { ...v, scale, x: w.x - (px - v.width / 2) / scale, y: w.y + (py - v.height / 2) / scale };
}

export function fit(v: View, b: Box): View {
  const w = Math.max(b.x1 - b.x0, 1e-6);
  const h = Math.max(b.y1 - b.y0, 1e-6);
  const scale = clampScale(0.94 * Math.min(v.width / w, v.height / h));
  return { ...v, x: (b.x0 + b.x1) / 2, y: (b.y0 + b.y1) / 2, scale };
}
