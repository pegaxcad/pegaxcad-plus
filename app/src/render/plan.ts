import { reach, type View } from "../drawing/view";
import { CURVE, type Drawing } from "../drawing/wire";
import { curveStarts, EXACT, Strokes, trace } from "./curves";

/** Pencerede neyin gösterileceği. */
export interface Show { weights: boolean; fills: boolean; texts: boolean; numbers: boolean; heights: boolean }
export const SHOW: Show = { weights: false, fills: true, texts: true, numbers: true, heights: true };

/** Çizgilerin arasına giren resim (arka plan haritası, altta kalan yazılar); pencere boyundadır. `level`: bu düzeyin üstüne çizilir. */
export interface Layered { level: number; canvas: HTMLCanvasElement }

export interface Pane { view: View; visible: readonly boolean[]; show: Show; /** yalıtmada soluklaşan katmanlar */ faded?: readonly boolean[]; images: Layered[]; /** bu pencerenin yakın bakış parçası yüklü ve geçerli */ detail: boolean }

/** Referansların çizgisi zemine bu kadar karışır: çizimin kendisi öne çıkar. */
export const BESIDE = 0.65;

export interface Paint {
  /** tuval, CSS pikseli */
  width: number;
  height: number;
  panes: Pane[];
  /** soluk çizilecek (kilitli) katmanlar ve opaklıkları */
  locked: readonly boolean[];
  fade: number;
  /** seçilenin fazladan kalınlığı, piksel */
  thick?: number;
  /** referansların görünen katmanları */
  references: readonly boolean[];
  /** hesap sonucu güncel değil */
  outdated?: boolean;
  /** bindirmenin görünen katmanları; yoksa hepsi */
  overlay?: readonly boolean[] | null;
  /** bir milimetredeki CSS pikseli */
  pxmm: number;
  ground: Rgb;
}

/** Ekran kartındaki çizimler. `DETAIL + pencere`: o pencerenin yakın bakış parçası. */
export const SCENE = { drawing: 0, additions: 1, overlay: 2, picked: 3, references: 4, detail: 5 } as const;
export const SCENES = SCENE.detail + 4;
/** Her karede yeniden yazılan parçalar (kesin yaylar). */
export const STROKES = -1;

export type Rgb = readonly [number, number, number];
export type Kind = "fill" | "line" | "wide" | "point";
/** Ekran kartına verilecek tek çizim çağrısı. Birim: çizgi parçası, üçgen ya da nokta. `px`: çizgi kalınlığı, `alpha`: opaklık. */
export interface Draw { kind: Kind; scene: number; color: Rgb; alpha: number; px: number; first: number; count: number; level: number }
export interface ImageDraw { kind: "image"; canvas: HTMLCanvasElement; level: number }

/** Noktalar düzey ve katman sırasına dizilir: açık katmanlar ardışık aralık olur. `order`: çizimdeki noktanın dizideki yeri. */
export interface PointRuns { xy: Float32Array<ArrayBuffer>; order: Uint32Array; runs: { layer: number; level: number; first: number; count: number }[] }

export function sortPoints(d: Drawing): PointRuns {
  const n = d.pointLayers.length;
  const levels = [...new Set(d.pointLevels)].sort((a, b) => a - b);
  const m = d.layers.length;
  const slot = (i: number) => (levels.length ? levels.indexOf(d.pointLevels[i]) * m : 0) + d.pointLayers[i];
  const start = new Uint32Array(m * Math.max(1, levels.length) + 1);
  for (let i = 0; i < n; i++) start[slot(i) + 1]++;
  for (let k = 1; k < start.length; k++) start[k] += start[k - 1];
  const runs = Array.from({ length: start.length - 1 }, (_, k) => ({ layer: k % m, level: levels[Math.floor(k / m)] ?? 0, first: start[k], count: start[k + 1] - start[k] })).filter((r) => r.count);
  const xy = new Float32Array(n * 2);
  const at = start.slice();
  const order = new Uint32Array(n);
  for (let i = 0; i < n; i++) xy.set(d.points.subarray(2 * i, 2 * i + 2), 2 * (order[i] = at[slot(i)]++));
  return { xy, order, runs };
}

/** Yüklenen çizimin CPU'da duran yüzü. */
export interface Ready {
  drawing: Drawing;
  points: PointRuns;
  curveAt: Uint32Array;
  /** gizlenen eğriler */
  gone: Uint8Array;
  /** düzeyi 0 olmayan parça var */
  levelled: boolean;
}
export function ready(d: Drawing): Ready {
  const levelled = d.buckets.some((b) => b.level) || d.fills.some((f) => f.level) || d.pointLevels.length > 0;
  return { drawing: d, points: sortPoints(d), curveAt: curveStarts(d), gone: new Uint8Array(d.curves.length / CURVE), levelled };
}

export const rgb = (argb: number): Rgb => [((argb >> 16) & 255) / 255, ((argb >> 8) & 255) / 255, (argb & 255) / 255];
/** Rengin opaklığı; 0, saydamlığı yazılmamış renktir. */
const opacity = (argb: number) => (argb >>> 24) / 255 || 1;
/** Yalıtılmayan katmanların opaklığı. */
export const ASIDE = 0.18;
const mix = (a: Rgb, b: Rgb, k: number): Rgb => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
/** Üzerine gelinen nesne: kendi renginde, %20 parlak. */
export const brighten = (c: Rgb): Rgb => [Math.min(1, c[0] * 1.2), Math.min(1, c[1] * 1.2), Math.min(1, c[2] * 1.2)];

/** Çizgi kalınlığı, piksel: 1/100 mm'den; ince çizgi 1 pikseldir. */
const weightOf = (lineweight: number, pxmm: number) => Math.max(1, (lineweight / 100) * pxmm);

interface Look { visible: readonly boolean[] | null; show: Show; color(layer: number, argb: number): Rgb; /** kalınlığa eklenen */ more: number; pxmm: number }

/** Bir çizimin görünen parçaları; `strokes`'a kesin yaylar eklenir. */
function scene(s: Ready, index: number, v: View, look: Look, strokes: Strokes, out: Draw[]) {
  const { drawing: d, points, curveAt, gone } = s;
  const on = (layer: number) => !look.visible || look.visible[layer] !== false;
  const [cx, cy] = [v.x - d.origin.x, v.y - d.origin.y];
  const [hw, hh] = reach(v);
  const [x0, y0, x1, y1] = [cx - hw, cy - hh, cx + hw, cy + hh];
  if (look.show.fills) for (const f of d.fills) if (on(f.layer) && f.count) out.push({ kind: "fill", scene: index, color: look.color(f.layer, f.color), alpha: opacity(f.color), px: 0, first: f.first, count: f.count, level: f.level });
  const line = (b: Drawing["buckets"][number], scene: number, first: number, count: number) => {
    const px = (look.show.weights ? weightOf(b.lineweight, look.pxmm) : 1) + look.more;
    // ekran kartının kendi çizgisi bir aygıt pikselidir: sık pikselli ekranda ince kalır
    out.push({ kind: px * devicePixelRatio > 1 ? "wide" : "line", scene, color: look.color(b.layer, b.color), alpha: opacity(b.color), px, first, count, level: b.level });
  };

  // yakından kirişleri görünen yaylar
  const skip: [number, number][] = [];
  const exact: { bucket: number; first: number; count: number }[] = [];
  const q = d.curves;
  for (let i = 0; i < gone.length && q[i * CURVE + 8] * v.scale > EXACT; i++) {
    const at = i * CURVE;
    const [w, h] = [Math.hypot(q[at + 2], q[at + 4]), Math.hypot(q[at + 3], q[at + 5])];
    if (gone[i] || q[at] - w > x1 || q[at] + w < x0 || q[at + 1] - h > y1 || q[at + 1] + h < y0) continue;
    const bucket = d.curveRuns[4 * curveAt[i] + 1];
    if (!on(d.buckets[bucket].layer)) continue;
    for (let k = curveAt[i]; k < curveAt[i + 1]; k++) skip.push([d.curveRuns[4 * k + 2], d.curveRuns[4 * k + 3]]);
    const first = strokes.count;
    trace(q, i, cx, cy, hw, hh, v.scale, strokes);
    if (strokes.count > first) exact.push({ bucket, first, count: strokes.count - first });
  }
  skip.sort((a, b) => a[0] - b[0]);
  let next = 0;

  d.buckets.forEach((b, k) => {
    if (!on(b.layer)) return;
    // bitişik öbekler tek çağrıda birleşir: uzaktan bakışta kova başına bir çağrı
    let [first, count] = [0, 0];
    const flush = () => {
      if (!count) return;
      const end = first + count;
      while (next < skip.length && skip[next][0] + skip[next][1] <= first) next++;
      for (let i = next; i < skip.length && skip[i][0] < end; i++) {
        if (skip[i][0] > first) line(b, index, first, skip[i][0] - first);
        first = skip[i][0] + skip[i][1];
      }
      if (first < end) line(b, index, first, end - first);
      count = 0;
    };
    const o = d.chunkBoxes;
    for (let c = b.firstChunk; c < b.firstChunk + b.chunkCount; c++) {
      if (o[4 * c] > x1 || o[4 * c + 2] < x0 || o[4 * c + 1] > y1 || o[4 * c + 3] < y0) continue;
      if (count && first + count === d.chunks[2 * c]) count += d.chunks[2 * c + 1];
      else {
        flush();
        [first, count] = [d.chunks[2 * c], d.chunks[2 * c + 1]];
      }
    }
    flush();
    for (const e of exact) if (e.bucket === k) line(b, STROKES, e.first, e.count);
  });
  for (const r of points.runs) if (on(r.layer)) out.push({ kind: "point", scene: index, color: look.color(r.layer, d.layers[r.layer].color), alpha: 1, px: 0, first: r.first, count: r.count, level: r.level });
}

/** Güncel olmayan hesap sonucunun opaklığı. */
export const OUTDATED = 0.35;

/** Pencerenin çizim çağrıları, alttan üste. */
export function plan(scenes: readonly (Ready | null)[], index: number, p: Paint, select: Rgb, strokes: Strokes): (Draw | ImageDraw)[] {
  const pane = p.panes[index];
  const v = pane.view;
  const plain = (l: number, c: number) => (pane.faded?.[l] ? mix(p.ground, rgb(c), ASIDE) : p.locked[l] ? mix(p.ground, rgb(c), p.fade) : rgb(c));
  const look: Look = { visible: pane.visible, show: pane.show, color: plain, more: 0, pxmm: p.pxmm };
  const out: (Draw | ImageDraw)[] = [];
  let sorted = pane.images.length > 0;
  const add = (k: number, look: Look, into = out as Draw[]) => {
    const s = scenes[k];
    if (!s) return;
    sorted ||= s.levelled;
    scene(s, k, v, look, strokes, into);
  };
  if (pane.detail) add(SCENE.detail + index, look);
  else {
    add(SCENE.drawing, look);
    add(SCENE.additions, look);
  }
  if (sorted) {
    out.push(...pane.images.map((i) => ({ kind: "image" as const, ...i })));
    out.sort((a, b) => a.level - b.level);
  }
  // referanslar altlığın üstünde, çizimin altındadır
  const beside: Draw[] = [];
  add(SCENE.references, { ...look, visible: p.references, color: (_, c) => mix(p.ground, rgb(c), BESIDE) }, beside);
  if (beside.length) {
    beside.sort((a, b) => a.level - b.level);
    out.splice(pane.images.filter((i) => i.level === -Infinity).length, 0, ...beside);
  }
  const over: Draw[] = [];
  const free = { ...look, visible: p.overlay ?? null };
  add(SCENE.overlay, { ...free, show: { ...pane.show, fills: true, weights: false }, color: (_, c) => (p.outdated ? mix(p.ground, rgb(c), OUTDATED) : rgb(c)) }, over);
  add(SCENE.picked, { ...look, color: () => select, more: p.thick ?? 1 }, over);
  return out.concat(over);
}

/** Bu ölçekte f32 koordinatın yuvarlanması görünür: pencere için kesin parça gerekir. */
export function needsDetail(d: Drawing | null, v: View): boolean {
  if (!d?.view) return false;
  const [hw, hh] = reach(v);
  // bakılan yer ve görünümü kesen en uzun çizgi
  const far = Math.max(Math.abs(v.x - d.origin.x) + hw, Math.abs(v.y - d.origin.y) + hh, d.view.x1 - d.view.x0, d.view.y1 - d.view.y0);
  return far * v.scale * 2 ** -23 > 0.1;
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

/** Tampon türleri; kalın çizgi, çizginin tamponunu okur. */
export type Stored = "fill" | "line" | "point";
export const stored = (k: Kind): Stored => (k === "wide" ? "line" : k);
export const STRIDE = { fill: 24, line: 16, wide: 16, point: 8 } as const;

/** Merkez, f32 çiftine bölünür: (konum − yüksek) − düşük. Yakın bakışta titreme olmaz. */
export function splitCenter(d: Drawing | null, v: View): [number, number, number, number] {
  if (!d) return [0, 0, 0, 0];
  const x = v.x - d.origin.x;
  const y = v.y - d.origin.y;
  const [hx, hy] = [Math.fround(x), Math.fround(y)];
  return [hx, hy, x - hx, y - hy];
}
/** Dünya uzaklığı → kırpma uzayı: sütunlar x ve y. */
export function matrix(v: View): [number, number, number, number] {
  const [c, s] = [Math.cos(v.turn) * v.scale, Math.sin(v.turn) * v.scale];
  const [w, h] = [2 / v.width, 2 / v.height];
  return [c * w, -s * h, s * w, c * h];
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
export function patch(s: Ready, old: Hidden, next: Hidden, write: (kind: Stored, page: number, first: number, data: Float32Array<ArrayBuffer>) => void) {
  const { drawing: d, points: pts } = s;
  const put = (kind: Stored, first: number, data: Float32Array<ArrayBuffer>) => {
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
  // gizlenen nesnenin yayı da çizilmez
  const list = [...next.segments].sort((a, b) => a[0] - b[0]);
  for (let i = 0; i < s.gone.length; i++) {
    const first = d.curveRuns[4 * s.curveAt[i] + 2];
    let [lo, hi] = [0, list.length];
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if (list[m][0] <= first) lo = m + 1;
      else hi = m;
    }
    s.gone[i] = lo > 0 && first < list[lo - 1][0] + list[lo - 1][1] ? 1 : 0;
  }
}

/** Nokta işareti (+) yarı boyu, CSS pikseli. */
export const POINT_HALF = 4;
