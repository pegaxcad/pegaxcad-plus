/** Çizim ve değiştirme araçları: türleri, kipleri, alanları ve çizim araçlarının isteyeceği şekil. */
import type { DimKind, P2, Shape } from "./api";
import { distance, tangentBulge, type Vertex } from "./draft";

export type Tool =
  | "select" | "segment" | "line" | "polygon" | "regular" | "rect" | "circle" | "arc" | "spline" | "ellipse" | "cloud" | "xline" | "ray" | "hatch" | "point" | "text"
  | "move" | "copy" | "rotate" | "scale" | "mirror" | "stretch" | "align" | "array" | "pline"
  | "mtext" | "dim" | "leader" | "leg" | "symbol" | "table" | "insert" | "define" | "attribute" | "pin"
  | "offset" | "parallel" | "trim" | "extend" | "corner" | "fillet" | "chamfer" | "split" | "break" | "addVertex" | "above" | "match" | "paste"
  | "measure" | "area" | "azimuth" | "identify" | "angle" | "around"
  /** modül komutu: istemleri `flow.ts` */
  | "flow"
  | "fenceRect" | "fencePolygon" | "fenceCircle" | "fenceObject" | "fenceLine" | "fenceMove" | "fenceCopy";
/** köşe köşe çizilenler */
export const PATHS: readonly Tool[] = ["segment", "line", "polygon", "measure", "area", "azimuth", "angle", "fencePolygon", "fenceLine"];
/** yanında uzaklık–açı kutuları çıkanlar */
export const BOXED: readonly Tool[] = [...PATHS, "regular", "rect", "circle", "arc", "spline", "ellipse", "cloud", "xline", "ray", "move", "copy", "mirror", "stretch", "align", "fenceRect", "fenceCircle", "fenceMove", "fenceCopy", "paste", "point", "text", "identify", "mtext", "dim", "leader", "leg", "symbol", "table", "insert", "define", "attribute", "pin"];
/** çizime nesne eklemeyenler */
export const MEASURES: readonly Tool[] = ["measure", "area", "azimuth", "identify", "angle", "around"];
/** Bitirilene kadar süren komutlar; hepsi tek adımda geri alınır. */
export const LOOPS: readonly Tool[] = ["copy", "offset", "parallel", "trim", "extend", "split", "break", "corner", "addVertex", "above", "match", "point", "xline", "ray"];
/** Bir nesne çizince biten komutlar; Enter yeniden başlatır. */
export const ONCE: readonly Tool[] = ["regular", "rect", "circle", "arc", "spline", "ellipse", "cloud", "fillet", "chamfer"];
export const DRAWS: readonly Tool[] = ["segment", "line", "polygon", "regular", "rect", "circle", "arc", "spline", "ellipse", "cloud", "xline", "ray", "point", "text"];
/** önce nesne seçimi isteyenler */
export const ON_SELECTION: readonly Tool[] = ["move", "copy", "rotate", "scale", "mirror", "stretch", "align", "array", "pline", "define"];
/** tıklanan nesnede çalışanlar */
export const ON_OBJECT: readonly Tool[] = ["fenceObject", "offset", "parallel", "trim", "extend", "corner", "fillet", "chamfer", "split", "break", "addVertex", "above", "match", "leg", "pin"];
/** ilk nesneden sonra nokta isteyenler */
export const THEN_POINT: readonly Tool[] = ["offset", "parallel", "break", "leg", "pin"];
/** yazı, ölçü ve blok koyanlar: yer gösterildikçe sürer */
export const NOTES: readonly Tool[] = ["mtext", "dim", "leader", "symbol", "table", "insert", "attribute"];
/** iki nesne arasında çalışanlar */
export const CORNERS: readonly Tool[] = ["corner", "fillet", "chamfer"];

/** Seçeneklerin Türkçe ve İngilizce harfleri; ikisi de her dilde geçer. */
export const LETTERS = {
  arc: "ya", close: "kc", undo: "gu", copy: "kc", previous: "öp", last: "sl", layer: "ky", fencePoly: "çw", fenceRun: "gf", remove: "rr", addTo: "ed", all: "ta",
  radius: "yr", diameter: "çd", two: "ie", three: "üp", tangents: "tt", center: "mc", bulge: "yr", tangent: "tt",
  turned: "dt", round: "yr", bevel: "pc", outer: "dc", control: "nv",
  boxed: "dr", corners: "çp", free: "sf", object: "no", horizontal: "yh", vertical: "dv",
  through: "nt", erase: "se", current: "kl", reference: "rr", resize: "ös", series: "da",
  rows: "dr", polar: "kp", along: "ya",
  smart: "ou", aligned: "ig", rotated: "öw", angular: "an", arcLength: "be", radial: "rr", diametral: "çm", ordinate: "kq", baseline: "ts", chain: "zc", dropLeg: "kr",
  plus: "eb", minus: "çs", lines: "dl",
  level: "kl", slope: "es", station: "nc", flip: "af", aimed: "dt", relative: "gr", tie: "bi",
  reverse: "tr", decurve: "dd", width: "gw", clean: "çu", open: "ao", join: "bj", origin: "bo", toExtend: "ue", toTrim: "kt",
} as const;
export type OptionId = keyof typeof LETTERS;
export const OPTIONS = Object.keys(LETTERS) as OptionId[];
/** Aracın birbirini dışlayan kipleri; ilki varsayılandır. */
export const WAYS: Partial<Record<Tool, readonly OptionId[]>> = {
  circle: ["radius", "diameter", "two", "three", "tangents"],
  arc: ["three", "center", "bulge", "tangent"],
  cloud: ["boxed", "corners", "free", "object"],
  xline: ["through", "horizontal", "vertical"],
  array: ["rows", "polar", "along"],
  dim: ["smart", "horizontal", "vertical", "aligned", "rotated", "angular", "arcLength", "radial", "diametral", "ordinate", "baseline", "chain"],
  symbol: ["level", "slope", "station"],
  angle: ["three", "lines"],
  area: ["corners", "object"],
};
/** Aracın açılıp kapanan seçenekleri. */
export const SWITCHES: Partial<Record<Tool, readonly OptionId[]>> = {
  rect: ["turned", "round", "bevel"],
  regular: ["outer"],
  spline: ["control"],
  insert: ["flip", "aimed", "relative", "tie"],
  leg: ["dropLeg"],
  ellipse: ["arc"],
  offset: ["through", "erase", "current"],
  parallel: ["copy"],
  rotate: ["copy", "reference"],
  scale: ["copy", "reference"],
  mirror: ["copy"],
  align: ["resize", "copy"],
  copy: ["series"],
};

/** Yazı, yükseklik gibi araç alanları. */
export const FORM = {
  z: "0", name: "1", code: "", text: "", height: "2", angle: "0", distance: "5", radius: "5", digits: "2", sides: "6",
  width: "0", width2: "0", size: "2", corner: "1", bevel1: "1", bevel2: "1", tol: "0.001",
  rows: "2", columns: "3", dx: "10", dy: "10", count: "6", times: "1", sweep: "360", spacing: "",
  pattern: "SOLID", patternScale: "1", patternAngle: "0", transparency: "0", originX: "0", originY: "0", labelForm: "",
  align: "0,0", style: "", dimStyle: "", dimText: "", turn: "45", leaderText: "", leaderBlock: "", block: "", from: "", values: "", grow: "1", tag: "", prompt: "", default: "", hidden: "", convert: "1", table: "",
};
/** Tek satır yazının dokuz hizası: [yatay 0–2, düşey 0–3]. */
export const ALIGNS = ["0,3", "1,3", "2,3", "0,2", "1,2", "2,2", "0,0", "1,0", "2,0"] as const;
/** Ölçü kipinin çekirdekteki türü. */
export const DIM_KINDS: Partial<Record<OptionId, DimKind>> = { smart: "auto", horizontal: "horizontal", vertical: "vertical", aligned: "aligned", rotated: "rotated", angular: "angle", arcLength: "arcLength", radial: "radius", diametral: "diameter", ordinate: "ordinate", baseline: "baseline", chain: "chain" };
export type Form = typeof FORM;

/** Köşeleri kesilmiş ya da yuvarlatılmış çokgen; sığmayan ölçü kenarın yarısına iner. */
export function cornered(p: readonly P2[], size: number, round: boolean, z = 0): Vertex[] {
  const n = p.length;
  const least = Math.min(...p.map((a, i) => distance(a, p[(i + 1) % n]) / 2));
  return p.flatMap((b, i): Vertex[] => {
    const [a, d] = [p[(i + n - 1) % n], p[(i + 1) % n]];
    const [u, v] = [a, d].map((q) => [(q[0] - b[0]) / distance(q, b), (q[1] - b[1]) / distance(q, b)]);
    // kenarların arasındaki açı: yarıçap r'nin kestiği boy r / tan(açı/2)
    const between = Math.acos(Math.max(-1, Math.min(1, u[0] * v[0] + u[1] * v[1])));
    const cut = Math.min(round ? size / Math.tan(between / 2) : size, least);
    if (!(cut > 0)) return [[b[0], b[1], z, 0]];
    const left = u[0] * v[1] - u[1] * v[0] < 0;
    const bulge = round ? Math.tan((Math.PI - between) / 4) * (left ? 1 : -1) : 0;
    return [[b[0] + u[0] * cut, b[1] + u[1] * cut, z, bulge], [b[0] + v[0] * cut, b[1] + v[1] * cut, z, 0]];
  });
}
/** Tabanı `a`–`b` olan, karşı kenarı `p`'den geçen dikdörtgen. */
export function turnedRect(a: P2, b: P2, p: P2): P2[] | null {
  const l = distance(a, b);
  if (!l) return null;
  const [nx, ny] = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
  const h = (p[0] - a[0]) * nx + (p[1] - a[1]) * ny;
  return h ? [a, b, [b[0] + h * nx, b[1] + h * ny], [a[0] + h * nx, a[1] + h * ny]] : null;
}
/** Kabarıklığı verilen yayın ortası. */
export const middleOf = (a: P2, b: P2, bulge: number): P2 => [(a[0] + b[0]) / 2 + (bulge * (b[1] - a[1])) / 2, (a[1] + b[1]) / 2 - (bulge * (b[0] - a[0])) / 2];
const degrees = (o: P2, p: P2) => (Math.atan2(p[1] - o[1], p[0] - o[0]) * 180) / Math.PI;
const turnOf = (d: number) => ((d % 360) + 360) % 360;

export interface Draft {
  tool: Tool;
  way: OptionId | undefined;
  on(o: OptionId): boolean;
  points: readonly Vertex[];
  form: Record<"size" | "corner" | "sides" | "width" | "width2", number>;
  /** teğet devam: son çizilenin ucu ve oradaki doğrultusu */
  tail: { p: P2; dir: number } | null;
}
/**
 * İmleç `p`'deyken tıklansa çizilecek olan. `done`: tıklama nesneyi bitirir; değilse nokta alınır, çizim sürer.
 * `value`: komut satırına yazılan yarıçap, açı ya da uzunluk. `p` yoksa eldeki noktalarla.
 */
export function shapeOf(d: Draft, p: P2 | null, z: number, value: number | null = null): { shape: Shape; done: boolean } | null {
  const v = d.points;
  const n = v.length;
  const at = (i: number): P2 => [v[i][0], v[i][1]];
  const k = n ? v[0][2] : z;
  const end = (shape: Shape | null) => shape && { shape, done: true };
  if (d.tool === "spline" || (d.tool === "cloud" && d.way === "corners")) {
    const all = p ? [...v, [p[0], p[1], z, 0] as Vertex] : v;
    if (d.tool === "cloud") return all.length > 2 ? { shape: { kind: "cloud", ring: all.map(([x, y]) => [x, y]), size: d.form.size }, done: false } : null;
    return all.length > 1 ? { shape: { kind: "spline", points: all.map(([x, y, z]) => [x, y, z]), fit: !d.on("control") }, done: false } : null;
  }
  if (d.tool === "line" || d.tool === "polygon") {
    const { width, width2 } = d.form;
    if (!n || !(width > 0 || width2 > 0)) return null;
    const all: Vertex[] = p ? [...v, [p[0], p[1], z, 0]] : [...v];
    return all.length > 1 ? { shape: { kind: "path", points: all, widths: all.map(() => [width, width2]) }, done: false } : null;
  }
  if (!p) return null;
  switch (d.tool) {
    case "circle": {
      if (d.way === "three") return n > 1 ? end(ringOf(at(0), at(1), p, k)) : null;
      if (!n || d.way === "tangents") return null;
      const r = distance(at(0), p);
      if (!r) return null;
      if (d.way === "two") return end({ kind: "circle", c: [(at(0)[0] + p[0]) / 2, (at(0)[1] + p[1]) / 2], r: r / 2, z: k });
      return end({ kind: "circle", c: at(0), r: d.way === "diameter" ? r / 2 : r, z: k });
    }
    case "arc": {
      if (d.way === "tangent") {
        if (!d.tail) return null;
        const { p: a, dir } = d.tail;
        const before: Vertex = [a[0] - Math.cos(dir), a[1] - Math.sin(dir), 0, 0];
        const b = tangentBulge([before, [a[0], a[1], 0, 0]], p);
        return distance(a, p) ? end(b ? { kind: "arc", a, b: middleOf(a, p, b), c: p, z } : { kind: "path", points: [[a[0], a[1], z, 0], [p[0], p[1], z, 0]] }) : null;
      }
      if (n < 2) return null;
      const [a, b] = [at(0), at(1)];
      if (d.way === "center") {
        const start = degrees(a, b);
        return end({ kind: "sector", c: a, r: distance(a, b), start, sweep: value ?? turnOf(degrees(a, p) - start), z: k });
      }
      if (d.way === "bulge") {
        // imleç hangi yandaysa yay oraya kabarır; yarıçap imlecin yayın başına uzaklığıdır
        const l = distance(a, b);
        const side = Math.sign((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) || 1;
        const r = Math.max(value ?? distance(a, p), l / 2);
        const s = r - Math.sqrt(Math.max(0, r * r - (l * l) / 4));
        return l ? end({ kind: "arc", a, b: middleOf(a, b, (-side * 2 * s) / l), c: b, z: k }) : null;
      }
      return end({ kind: "arc", a, b, c: p, z: k });
    }
    case "rect": {
      const ring: P2[] | null = d.on("turned") ? (n > 1 ? turnedRect(at(0), at(1), p) : null) : n && at(0)[0] !== p[0] && at(0)[1] !== p[1] ? [at(0), [p[0], at(0)[1]], p, [at(0)[0], p[1]]] : null;
      return ring && end({ kind: "path", closed: true, points: d.on("round") || d.on("bevel") ? cornered(ring, d.form.corner, d.on("round"), k) : ring.map(([x, y]) => [x, y, k, 0]) });
    }
    case "regular": {
      if (!n || !distance(at(0), p)) return null;
      const m = d.form.sides;
      // dıştan: gösterilen yer kenarın ortasıdır
      const grow = d.on("outer") ? 1 / Math.cos(Math.PI / m) : 1;
      const [o, r, a] = [at(0), distance(at(0), p) * grow, Math.atan2(p[1] - at(0)[1], p[0] - at(0)[0]) + (d.on("outer") ? Math.PI / m : 0)];
      const first: Vertex = [p[0], p[1], k, 0];
      return end({ kind: "path", closed: true, points: Array.from({ length: m }, (_, i): Vertex => (i || d.on("outer") ? [o[0] + r * Math.cos(a + (2 * Math.PI * i) / m), o[1] + r * Math.sin(a + (2 * Math.PI * i) / m), k, 0] : first)) });
    }
    case "ellipse": {
      if (n < 2) return null;
      const [c, a] = [at(0), at(1)];
      const [u, l] = [[a[0] - c[0], a[1] - c[1]] as P2, distance(c, a)];
      const half = (q: P2) => Math.abs(u[0] * (q[1] - c[1]) - u[1] * (q[0] - c[0])) / l;
      const b = n > 2 ? half(at(2)) : (value ?? half(p));
      if (!l || !b) return null;
      // büyük eksen önce yazılır; ikinci eksen uzunsa yer değiştirirler
      const swap = b > l;
      const axis: P2 = swap ? [(-u[1] * b) / l, (u[0] * b) / l] : u;
      const own = (q: P2) => turnOf(degrees(c, q) - degrees([0, 0], axis));
      const whole = { kind: "ellipse" as const, c, axis, ratio: swap ? l / b : b / l, z: k };
      if (!d.on("arc")) return end(whole);
      if (n < 4) return { shape: whole, done: false };
      const from = own(at(3));
      return end({ ...whole, from, to: from + (turnOf(own(p) - from) || 360) });
    }
    case "cloud":
      return d.way === "boxed" && n && at(0)[0] !== p[0] && at(0)[1] !== p[1] ? end({ kind: "cloud", ring: [at(0), [p[0], at(0)[1]], p, [at(0)[0], p[1]]], size: d.form.size }) : null;
    case "xline":
      if (d.way !== "through") return end({ kind: "ray", p: [p[0], p[1], z], d: d.way === "horizontal" ? [1, 0] : [0, 1], both: true });
    // falls through
    case "ray":
      return n && distance(at(0), p) ? end({ kind: "ray", p: [at(0)[0], at(0)[1], k], d: [p[0] - at(0)[0], p[1] - at(0)[1]], both: d.tool === "xline" }) : null;
  }
  return null;
}
/** Üç noktadan geçen daire; doğru üzerindeyse yok. */
function ringOf(a: P2, b: P2, c: P2, z: number): Shape | null {
  const [u, v] = [[b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]];
  const d = 2 * (u[0] * v[1] - u[1] * v[0]);
  if (!d) return null;
  const [p, q] = [u[0] ** 2 + u[1] ** 2, v[0] ** 2 + v[1] ** 2];
  const [x, y] = [(v[1] * p - u[1] * q) / d, (u[0] * q - v[0] * p) / d];
  return { kind: "circle", c: [a[0] + x, a[1] + y], r: Math.hypot(x, y), z };
}
