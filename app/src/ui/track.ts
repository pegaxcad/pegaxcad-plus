/** İzleme ve kilitler: edinilmiş noktalardan hiza doğruları, açı ve uzaklık kilidi, geçici eksen. */
import type { P2 } from "./api";

/** Edinilmiş nokta; `dir`: üzerindeki nesnenin doğrultusu, `end`: nesnenin ucu (`dir` dışarı doğru). */
export interface Acquired { p: P2; dir: number | null; end: boolean; /** yalnız doğrultusu alındı (paralel) */ line: boolean }
/** Hiza doğrusu; `d` birim doğrultu, `half`: yalnız ileri yönde. */
export interface Ray { p: P2; d: P2; kind: "track" | "extension" | "parallel"; half?: boolean }
export interface Aligned { p: P2; rays: Ray[] }
/** Tutulan en çok nokta ve edinmek için beklenen süre (ms). */
export const [ACQUIRED, DWELL] = [7, 300];

/** Yatay ve düşey doğrultu tam sayıdır: hiza, noktanın koordinatını bozmaz. */
export function unit(angle: number): P2 {
  const quarter = angle / (Math.PI / 2);
  const k = Math.round(quarter);
  if (Math.abs(quarter - k) < 1e-12) return [[1, 0], [0, 1], [-1, 0], [0, -1]][((k % 4) + 4) % 4] as P2;
  return [Math.cos(angle), Math.sin(angle)];
}
const dot = (a: P2, b: P2) => a[0] * b[0] + a[1] * b[1];
const cross = (a: P2, b: P2) => a[0] * b[1] - a[1] * b[0];
const sub = (a: P2, b: P2): P2 => [a[0] - b[0], a[1] - b[1]];
const along = (r: Ray, t: number): P2 => [r.p[0] + r.d[0] * t, r.p[1] + r.d[1] * t];

/** Hizalar. `step`: kutupsal adım (derece) ya da null; `turn`: geçici eksenin dönüklüğü. */
export function raysOf(list: readonly Acquired[], o: { track: boolean; extension: boolean; parallel: boolean; step: number | null; from: P2 | null; turn: number }): Ray[] {
  const angles = [0, 90];
  if (o.step) for (let a = o.step; a < 180 - 1e-9; a += o.step) if (Math.abs(a - 90) > 1e-9) angles.push(a);
  return list.flatMap((q): Ray[] => [
    ...(o.track && !q.line ? angles.map((a): Ray => ({ p: q.p, d: unit(o.turn + (a * Math.PI) / 180), kind: "track" })) : []),
    ...(o.extension && q.end && q.dir !== null ? [{ p: q.p, d: unit(q.dir), kind: "extension", half: true } as Ray] : []),
    ...(o.parallel && q.line && q.dir !== null && o.from ? [{ p: o.from, d: unit(q.dir), kind: "parallel" } as Ray] : []),
  ]);
}
/** İki doğrunun kesişimi; paralelse null. */
export function meet(a: Ray, b: Ray): P2 | null {
  const c = cross(a.d, b.d);
  if (Math.abs(c) < 1e-9) return null;
  return along(a, cross(sub(b.p, a.p), b.d) / c);
}
/** İmlecin oturduğu hiza ya da iki hizanın kesişimi. `only`: nokta bu doğrudan ayrılamaz (dik, kutupsal kip). */
export function align(at: P2, rays: readonly Ray[], max: number, only: Ray | null = null): Aligned | null {
  const far = (p: P2) => Math.hypot(p[0] - at[0], p[1] - at[1]);
  const near = rays.map((r) => ({ r, t: dot(sub(at, r.p), r.d) })).map(({ r, t }) => ({ r, t, off: Math.abs(cross(sub(at, r.p), r.d)) })).filter((q) => q.off <= max && !(q.r.half && q.t <= 0)).sort((a, b) => a.off - b.off).slice(0, 12);
  let best: Aligned | null = null;
  let least = 1.5 * max;
  const pairs = only ? near.map((q) => [only, q.r]) : near.flatMap((a, i) => near.slice(i + 1).map((b) => [a.r, b.r]));
  for (const [a, b] of pairs) {
    if (!only && a.p[0] === b.p[0] && a.p[1] === b.p[1]) continue; // aynı noktanın hizaları noktanın kendisinde kesişir
    const p = meet(a, b);
    if (p && far(p) < least) [least, best] = [far(p), { p, rays: only ? [b] : [a, b] }];
  }
  if (best || only || !near.length) return best;
  return { p: along(near[0].r, near[0].t), rays: [near[0].r] };
}

/** Kilitlenen değerler: uzaklık ve açı (matematik, radyan) ya da eksen boyunca ve sağa. */
export interface Lock { length: number | null; angle: number | null; ahead: number | null; right: number | null }
export const FREE: Lock = { length: null, angle: null, ahead: null, right: null };
export const isFree = (l: Lock) => l.length === null && l.angle === null && l.ahead === null && l.right === null;
/** Kutuların doğrultuları: eksende ileri ve sağ; eksen yoksa doğu ve kuzey. */
export function axes(turn: number | null): [P2, P2] {
  if (turn === null) return [[1, 0], [0, 1]];
  const u = unit(turn);
  return [u, [u[1], -u[0]]];
}
/** Kilitlerin izin verdiği, `q`'ya en yakın yer; `q` yoksa yalnız iki değeri de kilitli olan bulunur. */
export function locked(base: P2, q: P2 | null, l: Lock, turn: number | null): P2 | null {
  if (l.ahead !== null || l.right !== null) {
    const [u, v] = axes(turn);
    const w = q && sub(q, base);
    const [a, r] = [l.ahead ?? (w && dot(w, u)), l.right ?? (w && dot(w, v))];
    return a === null || r === null ? null : [base[0] + a * u[0] + r * v[0], base[1] + a * u[1] + r * v[1]];
  }
  const w = q && sub(q, base);
  if (l.angle !== null) {
    const d = unit(l.angle);
    const t = l.length ?? (w && dot(w, d));
    return t === null ? null : [base[0] + t * d[0], base[1] + t * d[1]];
  }
  if (l.length === null) return q;
  const n = w ? Math.hypot(w[0], w[1]) : 0;
  return n ? [base[0] + (w![0] * l.length) / n, base[1] + (w![1] * l.length) / n] : null;
}
