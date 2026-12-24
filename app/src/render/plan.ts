import type { View } from "../drawing/view";
import type { Drawing } from "../drawing/wire";

/** Ekran kartına verilecek tek çizim çağrısı. Birim: çizgi parçası, üçgen ya da nokta. */
export interface Draw { kind: "fill" | "line" | "point"; color: number; first: number; count: number }

/** Noktalar katman sırasına dizilir: açık katmanlar ardışık aralık olur. */
export interface PointRuns { xy: Float32Array<ArrayBuffer>; runs: { layer: number; first: number; count: number }[] }

export function sortPoints(d: Drawing): PointRuns {
  const n = d.pointLayers.length;
  const start = new Uint32Array(d.layers.length + 1);
  for (const l of d.pointLayers) start[l + 1]++;
  for (let k = 1; k < start.length; k++) start[k] += start[k - 1];
  const runs = d.layers.map((_, layer) => ({ layer, first: start[layer], count: start[layer + 1] - start[layer] })).filter((r) => r.count);
  const xy = new Float32Array(n * 2);
  const at = start.slice();
  for (let i = 0; i < n; i++) xy.set(d.points.subarray(2 * i, 2 * i + 2), 2 * at[d.pointLayers[i]]++);
  return { xy, runs };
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

export const rgb = (argb: number): [number, number, number] => [((argb >> 16) & 255) / 255, ((argb >> 8) & 255) / 255, (argb & 255) / 255];

/** Nokta işareti (+) yarı boyu, CSS pikseli. */
export const POINT_HALF = 4;
/** Tuval zemini; `style.css` › --canvas ile aynı. */
export const BACKGROUND: [number, number, number] = [0x11 / 255, 0x14 / 255, 0x17 / 255];
