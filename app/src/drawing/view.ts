import type { Box } from "./wire";

/**
 * Görünüm: dünya merkezi (f64), ölçek (CSS pikseli / dünya birimi) ve pencerenin tuvaldeki yeri. `turn`: ekranın yatay
 * ekseninin dünyadaki doğrultusu, saat yönünün tersine radyan; çizim ekranda o kadar saat yönünde dönmüş görünür.
 */
export interface View { x: number; y: number; scale: number; turn: number; left: number; top: number; width: number; height: number }

export const VIEW: View = { x: 0, y: 0, scale: 1, turn: 0, left: 0, top: 0, width: 1, height: 1 };

const MIN_SCALE = 1e-7;
const MAX_SCALE = 1e7;
const clampScale = (s: number) => Math.min(MAX_SCALE, Math.max(MIN_SCALE, s));

/** Ekranda sağa `dx`, yukarı `dy` piksel uzaklığın dünyadaki karşılığı. */
const across = (v: View, dx: number, dy: number) => {
  const [c, s] = [Math.cos(v.turn) / v.scale, Math.sin(v.turn) / v.scale];
  return { x: dx * c - dy * s, y: dx * s + dy * c };
};
/** Tuvaldeki piksel → dünya. */
export const toWorld = (v: View, px: number, py: number) => {
  const d = across(v, px - v.left - v.width / 2, -(py - v.top - v.height / 2));
  return { x: v.x + d.x, y: v.y + d.y };
};
/** Dünya → tuvaldeki piksel. */
export function projector(v: View): (x: number, y: number) => readonly [number, number] {
  const [c, s] = [Math.cos(v.turn) * v.scale, Math.sin(v.turn) * v.scale];
  const [ox, oy] = [v.left + v.width / 2, v.top + v.height / 2];
  return (x, y) => [ox + (x - v.x) * c + (y - v.y) * s, oy + (x - v.x) * s - (y - v.y) * c];
}
/** Görünen dikdörtgeni saran kutunun yarı boyları, m. */
export function reach(v: View): [number, number] {
  const [c, s] = [Math.abs(Math.cos(v.turn)), Math.abs(Math.sin(v.turn))];
  return [(v.width * c + v.height * s) / 2 / v.scale, (v.width * s + v.height * c) / 2 / v.scale];
}

export function pan(v: View, dx: number, dy: number): View {
  const d = across(v, dx, -dy);
  return { ...v, x: v.x - d.x, y: v.y - d.y };
}

/** Verilen dünya noktası, verilen pikselde kalacak biçimde ölçek değişir. */
export function zoomTo(v: View, px: number, py: number, scale: number): View {
  const w = toWorld(v, px, py);
  const n = { ...v, scale: clampScale(scale) };
  const q = toWorld(n, px, py);
  return { ...n, x: v.x + w.x - q.x, y: v.y + w.y - q.y };
}
/** İmlecin altındaki dünya noktası yerinde kalır. */
export const zoomAt = (v: View, px: number, py: number, factor: number) => zoomTo(v, px, py, v.scale * factor);

/** Tümünü gösterirken kutunun ekranda kapladığı pay. */
export const ALL_FILL = 0.94;
/** Kutu, ekranın `fill` payına sığar. */
export function fit(v: View, b: Box, fill = ALL_FILL): View {
  const [w, h] = [b.x1 - b.x0, b.y1 - b.y0];
  const [c, s] = [Math.abs(Math.cos(v.turn)), Math.abs(Math.sin(v.turn))];
  // dönük görünümde kutunun ekrandaki eni ve boyu
  const [sw, sh] = [Math.max(w * c + h * s, 1e-6), Math.max(w * s + h * c, 1e-6)];
  const scale = clampScale(fill * Math.min(v.width / sw, v.height / sh));
  return { ...v, x: (b.x0 + b.x1) / 2, y: (b.y0 + b.y1) / 2, scale };
}

/** Aynı yere bakan görünümler: geçmişe iki kez girmez. */
export const same = (a: View, b: View) =>
  Math.abs(a.x - b.x) * a.scale < 0.5 && Math.abs(a.y - b.y) * a.scale < 0.5 && Math.abs(a.scale / b.scale - 1) < 1e-4 && a.turn === b.turn;

/** Ölçek paydası (1/`n`) ↔ ekran ölçeği; `pxmm`: bir milimetredeki CSS pikseli. */
export const denominator = (v: View, pxmm: number) => (pxmm * 1000) / v.scale;
export const scaleOf = (n: number, pxmm: number) => clampScale((pxmm * 1000) / n);
