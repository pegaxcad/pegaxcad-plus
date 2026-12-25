import { CURVE, type Drawing } from "../drawing/wire";

/** Kirişi yaydan bu kadar pikselden çok ayrılan eğri, kirişleri yerine kendisi çizilir (kiriş açısı 5°). */
const SAGITTA = 0.2;
export const EXACT = SAGITTA / (1 - Math.cos(Math.PI / 72));
/** Çizilen kirişin yaydan en çok ayrılması, piksel. */
const TOLERANCE = 0.1;

/** Büyüyen çizgi parçası dizisi: x1, y1, x2, y2; başlangıç, görünümün merkezidir. */
export class Strokes {
  data = new Float32Array(4096);
  /** parça sayısı */
  count = 0;
  add(x1: number, y1: number, x2: number, y2: number) {
    if ((this.count + 1) * 4 > this.data.length) {
      const next = new Float32Array(this.data.length * 2);
      next.set(this.data);
      this.data = next;
    }
    this.data.set([x1, y1, x2, y2], 4 * this.count++);
  }
}

/** Eğrinin kutuda (merkez `cx`,`cy`, yarı boylar `hw`,`hh`) kalan parçasını, sapması `TOLERANCE`'ı aşmayan kirişlerle ekler. */
export function trace(q: Float64Array, at: number, cx: number, cy: number, hw: number, hh: number, scale: number, out: Strokes) {
  const [x, y, ux, uy, vx, vy, t0, t1, r] = q.subarray(at * CURVE, (at + 1) * CURVE);
  const [ox, oy] = [x - cx, y - cy];
  const px = (t: number) => ox + ux * Math.cos(t) + vx * Math.sin(t);
  const py = (t: number) => oy + uy * Math.cos(t) + vy * Math.sin(t);
  const step = (ta: number, xa: number, ya: number, tb: number, xb: number, yb: number) => {
    const k = Math.sin((tb - ta) / 4);
    const off = 2 * r * k * k;
    if (Math.min(xa, xb) - off > hw || Math.max(xa, xb) + off < -hw || Math.min(ya, yb) - off > hh || Math.max(ya, yb) + off < -hh) return;
    if (off * scale <= TOLERANCE) return out.add(xa, ya, xb, yb);
    const t = (ta + tb) / 2;
    const [mx, my] = [px(t), py(t)];
    step(ta, xa, ya, t, mx, my);
    step(t, mx, my, tb, xb, yb);
  };
  const n = Math.max(1, Math.ceil(Math.abs(t1 - t0) / (Math.PI / 4)));
  for (let i = 0; i < n; i++) {
    const [a, b] = [t0 + ((t1 - t0) * i) / n, t0 + ((t1 - t0) * (i + 1)) / n];
    step(a, px(a), py(a), b, px(b), py(b));
  }
}

/** Eğrilerin parça aralıklarının `curveRuns` içindeki başlangıçları. */
export function curveStarts(d: Drawing): Uint32Array {
  const at = new Uint32Array(d.curves.length / CURVE + 1);
  for (let i = 0; i < d.curveRuns.length; i += 4) at[d.curveRuns[i] + 1]++;
  for (let i = 1; i < at.length; i++) at[i] += at[i - 1];
  return at;
}
