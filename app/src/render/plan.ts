import type { View } from "../drawing/view";
import type { Drawing } from "../drawing/wire";

/** Ekran kartına verilecek tek çizim çağrısı. Birim: çizgi parçası, üçgen ya da nokta. */
export interface Draw { kind: "fill" | "line" | "point"; color: number; first: number; count: number }

/** Noktalar katman sırasına dizilir: açık katmanlar ardışık aralık olur. */
/** `order`: çizimdeki noktanın dizideki yeri. */
export interface PointRuns { xy: Float32Array<ArrayBuffer>; order: Uint32Array; runs: { layer: number; first: number; count: number }[] }

export function sortPoints(d: Drawing): PointRuns {
  const n = d.pointLayers.length;
  const start = new Uint32Array(d.layers.length + 1);
  for (const l of d.pointLayers) start[l + 1]++;
  for (let k = 1; k < start.length; k++) start[k] += start[k - 1];
  const runs = d.layers.map((_, layer) => ({ layer, first: start[layer], count: start[layer + 1] - start[layer] })).filter((r) => r.count);
  const xy = new Float32Array(n * 2);
  const at = start.slice();
  const order = new Uint32Array(n);
  for (let i = 0; i < n; i++) xy.set(d.points.subarray(2 * i, 2 * i + 2), 2 * (order[i] = at[d.pointLayers[i]]++));
  return { xy, order, runs };
}

/** Görünen katman (`visible` null: hepsi) ve öbekler; bitişik öbekler tek çağrıda birleşir (uzaktan bakışta kova başına bir çağrı). */
export function plan(d: Drawing, pts: PointRuns, visible: readonly boolean[] | null, v: View): Draw[] {
  const on = (layer: number) => !visible || visible[layer];
  const out: Draw[] = [];
  const cx = v.x - d.origin.x;
  const cy = v.y - d.origin.y;
  const hw = v.width / 2 / v.scale;
  const hh = v.height / 2 / v.scale;
  const [x0, y0, x1, y1] = [cx - hw, cy - hh, cx + hw, cy + hh];
  for (const f of d.fills) if (on(f.layer) && f.count) out.push({ kind: "fill", color: f.color, first: f.first, count: f.count });
  for (const b of d.buckets) {
    if (!on(b.layer)) continue;
    let run: Draw | null = null;
    for (let c = b.firstChunk; c < b.firstChunk + b.chunkCount; c++) {
      const q = d.chunkBoxes;
      if (q[4 * c] > x1 || q[4 * c + 2] < x0 || q[4 * c + 1] > y1 || q[4 * c + 3] < y0) continue;
      const first = d.chunks[2 * c];
      const count = d.chunks[2 * c + 1];
      if (run && run.first + run.count === first) run.count += count;
      else out.push((run = { kind: "line", color: b.color, first, count }));
    }
  }
  for (const r of pts.runs) if (on(r.layer)) out.push({ kind: "point", color: d.layers[r.layer].color, first: r.first, count: r.count });
  return out;
}

/** Büyük veriler ekran kartında sayfalara bölünür (tek tampon sınırları için). Sayfa boyu bütün öğe boylarının katı. */
export const PAGE_BYTES = 16 * 24 * 262144; // ~96 MB

/** [first, first+count) aralığını sayfalara böler: f(sayfa, sayfa içi ilk öğe, sayı). */
export function eachPage(first: number, count: number, stride: number, f: (page: number, first: number, count: number) => void) {
  const per = PAGE_BYTES / stride;
  while (count > 0) {
    const page = Math.floor(first / per);
    const at = first - page * per;
    const n = Math.min(count, per - at);
    f(page, at, n);
    first += n;
    count -= n;
  }
}

export const STRIDE = { fill: 24, line: 16, point: 8 } as const;

/** Merkez, f32 çiftine bölünür: (konum − yüksek) − düşük. Yakın bakışta titreme olmaz. */
export function splitCenter(d: Drawing, v: View): [number, number, number, number] {
  const x = v.x - d.origin.x;
  const y = v.y - d.origin.y;
  const [hx, hy] = [Math.fround(x), Math.fround(y)];
  return [hx, hy, x - hx, y - hy];
}

/** Tampondan gizlenecek aralıklar (`pegax_edit::Hidden`): ilk, sayı; yazı ve noktada sıra. */
export interface Hidden { segments: [number, number][]; triangles: [number, number][]; texts: number[]; points: number[] }
export const NOTHING: Hidden = { segments: [], triangles: [], texts: [], points: [] };

/** Bu kadar uzaktaki nokta görünmez. */
const FAR = 1e15;

/**
 * Ekran kartındaki tamponda gizlenenleri sıfır boylu yapar, artık gizlenmeyenleri geri yazar. `write`: sayfa, sayfa içi ilk öğe,
 * veri (öğeler f32).
 */
export function patch(d: Drawing, pts: PointRuns, old: Hidden, next: Hidden, write: (kind: Draw["kind"], page: number, first: number, data: Float32Array<ArrayBuffer>) => void) {
  const put = (kind: Draw["kind"], first: number, data: Float32Array<ArrayBuffer>) => {
    const n = STRIDE[kind] / 4;
    let done = 0;
    eachPage(first, data.length / n, STRIDE[kind], (page, at, count) => {
      write(kind, page, at, data.subarray(done * n, (done + count) * n));
      done += count;
    });
  };
  const ranges = (kind: "line" | "fill", all: Float32Array<ArrayBuffer>, a: [number, number][], b: [number, number][]) => {
    const n = STRIDE[kind] / 4;
    const [was, now] = [new Set(a.map((r) => r[0])), new Set(b.map((r) => r[0]))];
    for (const [first, count] of a) if (!now.has(first)) put(kind, first, all.subarray(first * n, (first + count) * n));
    for (const [first, count] of b) if (!was.has(first)) put(kind, first, new Float32Array(count * n));
  };
  ranges("line", d.segments, old.segments, next.segments);
  ranges("fill", d.triangles, old.triangles, next.triangles);
  const [was, now] = [new Set(old.points), new Set(next.points)];
  for (const i of was) if (!now.has(i)) put("point", pts.order[i], pts.xy.subarray(2 * pts.order[i], 2 * pts.order[i] + 2));
  for (const i of now) if (!was.has(i)) put("point", pts.order[i], new Float32Array([FAR, FAR]));
}

export const rgb = (argb: number): [number, number, number] => [((argb >> 16) & 255) / 255, ((argb >> 8) & 255) / 255, (argb & 255) / 255];

/** Nokta işareti (+) yarı boyu, CSS pikseli. */
export const POINT_HALF = 4;
/** Tuval zemini; `style.css` › --canvas ile aynı. */
export const BACKGROUND: [number, number, number] = [0x11 / 255, 0x14 / 255, 0x17 / 255];
