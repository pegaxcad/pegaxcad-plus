/** Çizim araçlarının geometrisi: koordinat girişi, önizleme. Kalıcı geometriyi Rust kurar (`pegax-edit`). */
import { evaluate } from "../calc";
import type { P2 } from "./api";
import { unit } from "./track";

export type Vertex = [x: number, y: number, z: number, bulge: number];

const RAD = Math.PI / 180;
const NUMBER = /^[+-]?(\d+[.,]?\d*|[.,]\d+)$/;
const value = evaluate;

export type Typed = { point: [number, number, number | null] } | { number: number };

/**
 * Yazılan koordinat ya da sayı:
 * `x,y` · `x,y,z` · `x;y;z` (virgül ondalık olabilir) · `@dx,dy` (son noktadan) · `@uzunluk<açı` (derece, doğudan saat yönünün tersine) ·
 * `@uzunluk<açıg` (grad semt, kuzeyden saat yönünde) · `@s semt mesafe` (semt grad; `g`, `d` ya da `°` ile birimi) · tek sayı. Her sayının yerine işlem yazılabilir (`12.5*2+0.3`). Anlaşılmazsa null. `decimal`: "2,5" koordinat değil sayıdır; "500010,4400020" yine koordinattır.
 */
export function parseInput(text: string, last: P2 | null, decimal = false): Typed | null {
  const s = text.trim();
  const relative = s.startsWith("@");
  const body = relative ? s.slice(1) : s;
  if (relative && !last) return null;
  const [ox, oy] = relative ? last! : [0, 0];
  decimal &&= !/^[+-]?\d{4,},[+-]?\d{4,}$/.test(body);
  const bearing = relative && /^s\s*(\S+?)(g|d|°)?\s+(\S+)$/i.exec(body);
  if (bearing) {
    const [a, l] = [value(bearing[1]), value(bearing[3])];
    if (Number.isNaN(l + a)) return null;
    const r = a * (/[d°]/i.test(bearing[2] ?? "") ? RAD : Math.PI / 200);
    return { point: [last![0] + l * Math.sin(r), last![1] + l * Math.cos(r), null] };
  }
  const polar = /^(.+)<(.+?)(g?)$/i.exec(body);
  if (polar) {
    if (!last) return null;
    const [l, a] = [value(polar[1]), value(polar[2])];
    if (Number.isNaN(l + a)) return null;
    const r = polar[3] ? Math.PI / 2 - a * (Math.PI / 200) : a * RAD;
    return { point: [last[0] + l * Math.cos(r), last[1] + l * Math.sin(r), null] };
  }
  if (!relative && NUMBER.test(body) && (decimal || !/^[+-]?\d+,\d+$/.test(body))) return { number: value(body) };
  // işlemde virgül ondalık olabilir de koordinat ayırabilir de: yalnız uzunluk beklenirken ondalıktır
  if (!relative && !/[;\s]/.test(body) && (decimal || !body.includes(",")) && !Number.isNaN(value(body))) return { number: value(body) };
  const parts = body.split(/[;\s]/.test(body) ? /[;\s]+/ : ",").filter(Boolean).map(value);
  if (parts.length < 2 || parts.length > 3 || parts.some(Number.isNaN)) return null;
  return { point: [ox + parts[0], oy + parts[1], parts[2] ?? null] };
}
/** Açı kilidi: `<45` derece (doğudan saat yönünün tersine), `<50g` grad semt. Radyan, doğudan; değilse null. */
export function parseLock(text: string): number | null {
  const m = /^<(.+?)(g?)$/i.exec(text.trim());
  const a = m ? value(m[1]) : NaN;
  return Number.isNaN(a) ? null : m![2] ? Math.PI / 2 - a * (Math.PI / 200) : a * RAD;
}
/** Çizimden ya da yoldan bulunacak yer. */
export type Address =
  | { kind: "station"; at: number; side: number }
  | { kind: "wgs"; lat: number; lon: number }
  /** geçici eksene ya da son parçanın doğrultusuna göre */
  | { kind: "axis"; ahead: number; right: number }
  /** nokta numarası ve ondan kayma (doğu, kuzey) */
  | { kind: "named"; name: string; dx: number; dy: number };
const SIDE = "(sağ|sag|right|r|sol|left|l)";
const LEFT = /^(sol|left|l)$/i;
/** `0+420` · `0+420 sağ 7.5` · `wgs enlem boylam` · `ileri 10 sağ 2` · `P47` · `P47+12k` (k, g, d, b: kuzey, güney, doğu, batı; İngilizcesi n, s, e, w). */
export function parseAddress(text: string): Address | null {
  const s = text.trim();
  const at = new RegExp(`^(-?)(\\d+)\\+(\\d{3}(?:[.,]\\d+)?)(?:\\s+${SIDE}\\s*(\\S+))?$`, "iu").exec(s);
  if (at) {
    const side = at[5] ? value(at[5]) : 0;
    const v = Number(at[2]) * 1000 + Number(at[3].replace(",", "."));
    return Number.isNaN(side) ? null : { kind: "station", at: at[1] ? -v : v, side: LEFT.test(at[4] ?? "") ? -side : side };
  }
  const wgs = /^wgs(?:84)?\s+(\S+?)[\s,;]+(\S+)$/i.exec(s);
  if (wgs) {
    const [lat, lon] = [Number(wgs[1]), Number(wgs[2].replace(/,$/, ""))];
    return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? { kind: "wgs", lat, lon } : null;
  }
  const axis = new RegExp(`^(ileri|geri|forward|fwd|back)\\s*(\\S+)(?:\\s+${SIDE}\\s*(\\S+))?$`, "iu").exec(s);
  if (axis) {
    const [a, r] = [value(axis[2]), axis[4] ? value(axis[4]) : 0];
    if (!Number.isNaN(a + r)) return { kind: "axis", ahead: /^(geri|back)$/i.test(axis[1]) ? -a : a, right: LEFT.test(axis[3] ?? "") ? -r : r };
  }
  const name = /^(\S.*?)((?:[+-]\d+(?:[.,]\d+)?[kgdbnsew])*)$/iu.exec(s);
  if (!name || !/[\p{L}\d]/u.test(name[1]) || /^[@<]/.test(s)) return null;
  let [dx, dy] = [0, 0];
  for (const [, v, way] of name[2].matchAll(/([+-]\d+(?:[.,]\d+)?)([kgdbnsew])/gi)) {
    const d = Number(v.replace(",", "."));
    const w = way.toLowerCase();
    if (/[kn]/.test(w)) dy += d;
    else if (/[gs]/.test(w)) dy -= d;
    else if (/[de]/.test(w)) dx += d;
    else dx -= d;
  }
  return { kind: "named", name: name[1], dx, dy };
}
/** Açı: derece ya da `g` ile grad. */
export function parseAngle(text: string): number {
  const m = /^(.+?)(g?)$/i.exec(text.trim());
  return m ? value(m[1]) * (m[2] ? 0.9 : 1) : NaN;
}

/** `a`'dan `b`'ye semt, grad: kuzeyden saat yönünde. */
export const azimuth = (a: P2, b: P2) => ((Math.atan2(b[0] - a[0], b[1] - a[1]) / Math.PI) * 200 + 400) % 400;
/** `o` köşesinde `a`'dan `b`'ye saat yönünde açı, grad. */
export const turnAt = (o: P2, a: P2, b: P2) => (azimuth(o, b) - azimuth(o, a) + 400) % 400;
/** `a`–`b` ve `c`–`d` doğrularının arasındaki küçük açı, grad. */
export const lineAngle = (a: P2, b: P2, c: P2, d: P2) => {
  const g = Math.abs(azimuth(a, b) - azimuth(c, d)) % 200;
  return Math.min(g, 200 - g);
};
export const distance = (a: readonly number[], b: readonly number[]) => Math.hypot(b[0] - a[0], b[1] - a[1]);

/** Son parçanın çıkış doğrultusuna teğet yayın kabarıklığı; önceki parça yoksa 0. */
export function tangentBulge(v: readonly Vertex[], to: P2): number {
  const n = v.length;
  if (n < 2) return 0;
  const [a, b] = [v[n - 2], v[n - 1]];
  const heading = Math.atan2(b[1] - a[1], b[0] - a[0]) + 2 * Math.atan(a[3]);
  let d = Math.atan2(to[1] - b[1], to[0] - b[0]) - heading;
  d = Math.atan2(Math.sin(d), Math.cos(d));
  // tam geri dönüş yay değildir
  return Math.abs(d) > Math.PI - 1e-6 ? 0 : Math.tan(d / 2);
}

/** Kabarıklıklı köşelerin ekrandaki çizgisi. */
export function flatten(v: readonly Vertex[], closed = false): P2[] {
  const out: P2[] = [];
  const n = v.length;
  for (let i = 0; i < (closed ? n : n - 1); i++) {
    const [a, b] = [v[i], v[(i + 1) % n]];
    out.push([a[0], a[1]]);
    if (!a[3]) continue;
    const h = (1 - a[3] * a[3]) / (4 * a[3]);
    const c = [(a[0] + b[0]) / 2 - (b[1] - a[1]) * h, (a[1] + b[1]) / 2 + (b[0] - a[0]) * h];
    const [r, s, sweep] = [distance(a, c), Math.atan2(a[1] - c[1], a[0] - c[0]), 4 * Math.atan(a[3])];
    const k = Math.max(2, Math.ceil(Math.abs(sweep) * 12));
    for (let j = 1; j < k; j++) out.push([c[0] + r * Math.cos(s + (sweep * j) / k), c[1] + r * Math.sin(s + (sweep * j) / k)]);
  }
  if (n) out.push(closed ? [v[0][0], v[0][1]] : [v[n - 1][0], v[n - 1][1]]);
  return out;
}

/** İşaretli alan. */
export const area = (p: readonly P2[]) => p.reduce((s, [x, y], i) => {
  const [x1, y1] = p[(i + 1) % p.length];
  return s + ((x - p[0][0]) * (y1 - p[0][1]) - (x1 - p[0][0]) * (y - p[0][1])) / 2;
}, 0);

/** Üç noktadan yay; doğru üzerindeyse üç nokta. */
export function arc3(a: P2, b: P2, c: P2): P2[] {
  const [u, v] = [[b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]];
  const d = 2 * (u[0] * v[1] - u[1] * v[0]);
  if (Math.abs(d) < 1e-12) return [a, b, c];
  const [p, q] = [u[0] ** 2 + u[1] ** 2, v[0] ** 2 + v[1] ** 2];
  const m = [a[0] + (v[1] * p - u[1] * q) / d, a[1] + (u[0] * q - v[0] * p) / d];
  const angle = (k: P2) => Math.atan2(k[1] - m[1], k[0] - m[0]);
  const turn = (x: number) => ((x % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  let sweep = turn(angle(c) - angle(a));
  if (turn(angle(b) - angle(a)) > sweep) sweep -= 2 * Math.PI;
  const r = distance(a, m);
  return Array.from({ length: 49 }, (_, i): P2 => [m[0] + r * Math.cos(angle(a) + (sweep * i) / 48), m[1] + r * Math.sin(angle(a) + (sweep * i) / 48)]);
}
export const circle = (c: P2, r: number): P2[] =>
  Array.from({ length: 73 }, (_, i): P2 => [c[0] + r * Math.cos((i * Math.PI) / 36), c[1] + r * Math.sin((i * Math.PI) / 36)]);

/** Düzgün çokgen: merkez, bir köşe, kenar sayısı. */
export function ngon(c: P2, p: P2, n: number): P2[] {
  const [r, a] = [distance(c, p), Math.atan2(p[1] - c[1], p[0] - c[0])];
  return Array.from({ length: n }, (_, i): P2 => (i ? [c[0] + r * Math.cos(a + (2 * Math.PI * i) / n), c[1] + r * Math.sin(a + (2 * Math.PI * i) / n)] : p));
}

/** Yakın eksene (yatay, düşey) indirir; `turn`: geçici eksenin dönüklüğü. */
export const ortho = (from: P2, p: P2, turn = 0): P2 => (turn ? polar(from, p, 90, 46, turn) : Math.abs(p[0] - from[0]) >= Math.abs(p[1] - from[1]) ? [p[0], from[1]] : [from[0], p[1]]);

/** Sonundaki sayıyı bir artırır: "P9" → "P10", "007" → "008"; sayı yoksa aynısı. */
export const nextName = (s: string) => s.replace(/\d+$/, (n) => String(BigInt(n) + 1n).padStart(n.length, "0"));

/** Kutupsal kip: doğrultu `step` derecenin katına `reach` dereceden yakınsa ona oturur; uzaklık değişmez (dik izdüşüm). */
export function polar(from: P2, to: P2, step = 15, reach = 3, turn = 0): P2 {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const a = (Math.atan2(dy, dx) - turn) / RAD;
  const k = Math.round(a / step) * step;
  if (!(dx || dy) || Math.abs(a - k) > reach) return to;
  const [c, s] = unit(k * RAD + turn);
  const l = dx * c + dy * s;
  return [from[0] + l * c, from[1] + l * s];
}
/** En yakın ızgara noktası. */
export const toGrid = (p: P2, step: number): P2 => [Math.round(p[0] / step) * step, Math.round(p[1] / step) * step];
