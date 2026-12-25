/** Çitin ekrandaki şekli ve tutamakları. Neyi aldığını Rust bulur (`pegax_edit::region`). */
import type { FenceMode, FenceShape, P2 } from "./api";
import { circle, distance, flatten } from "./draft";

export const FENCE_MODES: readonly FenceMode[] = ["inside", "crossing", "clip", "outside", "outsideCrossing", "outsideClip"];
export const clips = (m: FenceMode) => m === "clip" || m === "outsideClip";

export const outlineOf = (f: FenceShape): { points: P2[]; closed: boolean } =>
  f.kind === "circle" ? { points: circle(f.c, f.r), closed: true } : { points: flatten(f.points.map(([x, y, b]) => [x, y, 0, b]), f.kind === "polygon"), closed: f.kind === "polygon" };
/** Dairede merkez ve doğu ucu, ötekilerde köşeler. */
export const handlesOf = (f: FenceShape): P2[] => (f.kind === "circle" ? [f.c, [f.c[0] + f.r, f.c[1]]] : f.points.map((p) => [p[0], p[1]]));
/** Tutamağı `p`'ye taşınmış çit. */
export function reshape(f: FenceShape, k: number, p: P2): FenceShape {
  if (f.kind === "circle") return k ? { ...f, r: distance(f.c, p) || f.r } : { ...f, c: p };
  return { ...f, points: f.points.with(k, [p[0], p[1], f.points[k][2]]) };
}
