import { layout, type Layout, type Line, type Measurer } from "../drawing/textLayout";
import type { View } from "../drawing/view";
import { TEXT_ATTRIBUTES, TEXT_GEOMETRY, type Drawing } from "../drawing/wire";
import { theme } from "../ui/theme";
import { ASIDE, BESIDE, OUTDATED, type Layered, type Paint, type Pane } from "./plan";
import { area, resize } from "./renderer";

/** Bundan küçük yazılar okunmaz; çizilmez (CSS pikseli). */
const MIN_PX = 3;
/** Kare başına üst sınır: çok yazılı çizimde kaydırma akıcı kalır. */
const MAX_PER_FRAME = 15_000;
const FONT_PX = 100;
const font = (serif: boolean, name = "") => `${FONT_PX}px ${name ? `"${name}", ` : ""}${serif ? '"Times New Roman", serif' : theme("font")}`;
/** Kalın harfin çevresi çizilir, italik eğilir: genişlik değişmez, paftadaki gibidir (`pegax_plot::plan`). */
const WEIGHT = 0.04;
const SLANT = 0.2;

/** Yazının ekranda ne olduğu: nokta numarası, kot etiketi, öteki. */
const enum Tag { Plain, Number, Height }
interface Part { fonts: Map<number, string>; drawing: Drawing | null; cache: Map<number, Layout>; hidden: Set<number>; tags: Uint8Array | null }
const part = (drawing: Drawing | null): Part => ({ fonts: new Map(), drawing, cache: new Map(), hidden: new Set(), tags: null });
const level = (d: Drawing, i: number) => d.texts.attributes[i * TEXT_ATTRIBUTES + 8];

/** Yazılar, çizgi tuvalinin üstündeki saydam 2B tuvale çizilir. Yerleşim ilk görünüşte hesaplanıp saklanır. */
export class TextPainter {
  private readonly ctx: CanvasRenderingContext2D;
  private readonly measurer: Measurer;
  /** çizim, düzenlemede eklenenler, seçim (seçim renginde), referanslar */
  private readonly parts: Part[] = [part(null), part(null), part(null), part(null)];
  /** üstünde başka düzeyden nesne olan yazıların düzeyleri: bunlar çizgilerin arasına resim olarak girer */
  private below: number[] = [];
  private readonly sheets = new Map<string, HTMLCanvasElement>();

  constructor(private readonly canvas: HTMLCanvasElement) {
    const ctx = (this.ctx = canvas.getContext("2d")!);
    ctx.font = font(false);
    this.measurer = {
      capRatio: ctx.measureText("H").actualBoundingBoxAscent / FONT_PX,
      width: (s, serif) => {
        ctx.font = font(serif);
        return ctx.measureText(s).width / FONT_PX;
      },
    };
  }

  load(d: Drawing | null, k: 0 | 1 | 2 | 3 = 0) {
    this.parts[k] = part(d);
    if (k > 1) return;
    let top = -Infinity;
    const levels = new Set<number>();
    for (const { drawing: d } of this.parts.slice(0, 2)) {
      if (!d) continue;
      for (const b of d.buckets) top = Math.max(top, b.level);
      for (const f of d.fills) top = Math.max(top, f.level);
      if (d.points.length && !d.pointLevels.length) top = Math.max(top, 0);
      for (const l of d.pointLevels) top = Math.max(top, l);
      for (let i = 0; i < d.texts.count; i++) levels.add(level(d, i));
    }
    this.below = [...levels].filter((l) => l < top);
  }
  /** Seçim ve referanslar çizimin düzeylerine girmez. */
  private apart(d: Drawing) {
    return d === this.parts[2].drawing || d === this.parts[3].drawing;
  }
  /** Çizimin gizlenecek yazıları. */
  hide(texts: readonly number[]) {
    this.parts[0].hidden = new Set(texts);
  }

  /** Pencerede öteki nesnelerin altında kalan yazılar. */
  under(p: Paint, index: number): Layered[] {
    if (!p.panes[index].show.texts) return [];
    return this.below.map((l) => {
      const key = `${index} ${l}`;
      let canvas = this.sheets.get(key);
      if (!canvas) this.sheets.set(key, (canvas = document.createElement("canvas")));
      const { view } = p.panes[index];
      const [, , w, h] = area(view);
      [canvas.width, canvas.height] = [w, h];
      this.pane(canvas.getContext("2d")!, p, index, { ...view, left: 0, top: 0 }, (d, i) => !this.apart(d) && level(d, i) === l);
      return { level: l, canvas };
    });
  }

  draw(p: Paint) {
    const { ctx, canvas } = this;
    resize(canvas, p);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    p.panes.forEach((q, i) => {
      if (!q.show.texts) return;
      ctx.save();
      ctx.beginPath();
      ctx.rect(...area(q.view));
      ctx.clip();
      this.pane(ctx, p, i, q.view, this.below.length ? (d, i) => this.apart(d) || !this.below.includes(level(d, i)) : null);
      ctx.restore();
    });
  }

  private pane(ctx: CanvasRenderingContext2D, p: Paint, index: number, v: View, want: ((d: Drawing, i: number) => boolean) | null) {
    let budget = MAX_PER_FRAME / p.panes.length;
    // referans en altta kalsın diye önce çizilir
    const [own, added, picked, beside] = this.parts;
    for (const q of [beside, own, added, picked]) if (q.drawing) budget = this.paint(ctx, q.drawing, q, v, p.panes[index], p, want, budget);
  }

  /** Nokta numaraları ve kotlar: nokta bulunan katmanlardaki yazılardan ondalıklı sayı olanlar kottur. */
  private tags(q: Part): Uint8Array {
    if (q.tags) return q.tags;
    const layers = new Set(this.parts.flatMap((p) => (p.drawing ? [...new Set(p.drawing.pointLayers)] : [])));
    const { texts } = q.drawing!;
    q.tags = new Uint8Array(texts.count);
    for (let i = 0; i < texts.count; i++) {
      if (layers.has(texts.attributes[i * TEXT_ATTRIBUTES])) q.tags[i] = /^\s*[+-]?\d+[.,]\d+\s*$/.test(texts.string(texts.attributes[i * TEXT_ATTRIBUTES + 5])) ? Tag.Height : Tag.Number;
    }
    return q.tags;
  }

  private paint(ctx: CanvasRenderingContext2D, d: Drawing, q0: Part, v: View, pane: Pane, p: Paint, want: ((d: Drawing, i: number) => boolean) | null, budget: number) {
    const { cache, hidden } = q0;
    const { show } = pane;
    const aside = q0 === this.parts[3];
    const visible = aside ? p.references : pane.visible;
    const tint = q0 === this.parts[2] ? theme("select") : "";
    const [g, a] = [d.texts.geometry, d.texts.attributes];
    const tags = show.numbers && show.heights ? null : this.tags(q0);
    const k = v.scale * devicePixelRatio;
    const [ct, st] = [Math.cos(v.turn) * k, Math.sin(v.turn) * k];
    const [left, top] = [v.left * devicePixelRatio, v.top * devicePixelRatio];
    const [width, height] = [v.width * devicePixelRatio, v.height * devicePixelRatio];
    const [ox, oy] = [left + width / 2, top + height / 2];
    const [cx, cy] = [v.x - d.origin.x, v.y - d.origin.y];
    for (let i = 0; i < d.texts.count && budget > 0; i++) {
      const q = i * TEXT_GEOMETRY;
      const h = g[q + 2];
      const layer = a[i * TEXT_ATTRIBUTES];
      if (h * v.scale < MIN_PX || visible[layer] === false || hidden.has(i) || (want && !want(d, i))) continue;
      if (tags && ((tags[i] === Tag.Number && !show.numbers) || (tags[i] === Tag.Height && !show.heights))) continue;
      const [dx, dy] = [g[q] - cx, g[q + 1] - cy];
      const x = ox + dx * ct + dy * st;
      const y = oy + dx * st - dy * ct;
      // kaba ayıklama: yazı bağlantı noktasından en çok bu kadar uzanır
      const n = d.texts.string(a[i * TEXT_ATTRIBUTES + 5]).length;
      const reach = Math.max(h * n * 2 * Math.max(1, g[q + 4]), g[q + 6], g[q + 8]) * k;
      if (x + reach < left || y + reach < top || x - reach > left + width || y - reach > top + height) continue;
      let l = cache.get(i);
      const serif = (a[i * TEXT_ATTRIBUTES + 4] & 2) !== 0;
      const no = a[i * TEXT_ATTRIBUTES + 11];
      let name = no < 0 ? "" : q0.fonts.get(no);
      if (name === undefined) q0.fonts.set(no, (name = d.texts.string(no)));
      const face = font(serif, name);
      if (!l) cache.set(i, (l = layout(d.texts, i, name ? { ...this.measurer, width: (s) => ((ctx.font = face), ctx.measureText(s).width / FONT_PX) } : this.measurer)));
      budget--;
      const r = (g[q + 3] * Math.PI) / 180 - v.turn;
      const [c, s] = [Math.cos(r), Math.sin(r)];
      const shear = Math.tan((g[q + 5] * Math.PI) / 180);
      ctx.font = face;
      const [run, runs] = [a[i * TEXT_ATTRIBUTES + 9], a[i * TEXT_ATTRIBUTES + 10]];
      ctx.globalAlpha = p.outdated ? OUTDATED : aside ? BESIDE : !tint && pane.faded?.[layer] ? ASIDE : !tint && p.locked[layer] ? p.fade : 1;
      for (const line of l.lines) {
        const e = (line.em * k) / FONT_PX;
        const [sx, px, py] = [e * l.scaleX, x + (line.x * c - line.y * s) * k, y - (line.x * s + line.y * c) * k];
        // sütunlar: yazı x ekseni, yazı y ekseni (aşağı) + eğim
        ctx.setTransform(sx * c, -sx * s, e * (s - shear * c), e * (c + shear * s), px, py);
        const color = line.color || a[i * TEXT_ATTRIBUTES + 1];
        if (!runs) {
          ctx.fillStyle = tint || css(color);
          ctx.fillText(line.text, 0, 0);
          continue;
        }
        for (const q of pieces(d.texts.runs.subarray(run * 3, (run + runs) * 3), line)) {
          const along = ctx.measureText(line.text.slice(0, q.from)).width;
          const lean = shear + (q.style & 2 ? SLANT : 0);
          ctx.setTransform(sx * c, -sx * s, e * (s - lean * c), e * (c + lean * s), px, py);
          ctx.fillStyle = ctx.strokeStyle = tint || css(q.color || color);
          const part = line.text.slice(q.from, q.to);
          ctx.fillText(part, along, 0);
          ctx.lineWidth = WEIGHT * FONT_PX;
          if (q.style & 1) ctx.strokeText(part, along, 0);
          const width = ctx.measureText(part).width;
          if (q.style & 4) ctx.fillRect(along, 0.095 * FONT_PX, width, 0.05 * FONT_PX);
          if (q.style & 8) ctx.fillRect(along, -0.275 * FONT_PX, width, 0.05 * FONT_PX);
        }
      }
    }
    ctx.globalAlpha = 1;
    return budget;
  }
}

/** Satırın aynı biçimdeki parçaları. */
function pieces(runs: Int32Array, line: Line) {
  const out = [{ from: 0, to: line.text.length, style: 0, color: 0 }];
  for (let k = 0; k < runs.length; k += 3) {
    const from = Math.max(runs[k] - line.at, 0);
    if (from >= line.text.length) break;
    out[out.length - 1].to = from;
    out.push({ from, to: line.text.length, style: runs[k + 1], color: runs[k + 2] });
  }
  return out.filter((p) => p.to > p.from);
}

export const css = (argb: number) => `#${(argb & 0xffffff).toString(16).padStart(6, "0")}`;
