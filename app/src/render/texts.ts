import { layout, type Layout, type Measurer } from "../drawing/textLayout";
import type { View } from "../drawing/view";
import { TEXT_ATTRIBUTES, TEXT_GEOMETRY, type Drawing } from "../drawing/wire";
import { theme } from "../ui/theme";
import { resize } from "./renderer";

/** Bundan küçük yazılar okunmaz; çizilmez (CSS pikseli). */
const MIN_PX = 3;
/** Kare başına üst sınır: çok yazılı çizimde kaydırma akıcı kalır. */
const MAX_PER_FRAME = 15_000;
const FONT_PX = 100;
const font = (serif: boolean) => `${FONT_PX}px ${serif ? '"Times New Roman", serif' : theme("font")}`;

/** Yazılar, çizgi tuvalinin üstündeki saydam 2B tuvale çizilir. Yerleşim ilk görünüşte hesaplanıp saklanır. */
export class TextPainter {
  private readonly ctx: CanvasRenderingContext2D;
  private readonly measurer: Measurer;
  /** çizim ve düzenlemede eklenenler */
  private readonly parts: { drawing: Drawing | null; cache: Map<number, Layout>; hidden: Set<number> }[] = [0, 1].map(() => ({ drawing: null, cache: new Map(), hidden: new Set() }));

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

  load(d: Drawing | null, part: 0 | 1 = 0) {
    this.parts[part] = { drawing: d, cache: new Map(), hidden: new Set() };
  }
  /** Çizimin gizlenecek yazıları. */
  hide(texts: readonly number[]) {
    this.parts[0].hidden = new Set(texts);
  }

  draw(v: View, visible: readonly boolean[] | null) {
    const { ctx, canvas } = this;
    resize(canvas, v);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    let budget = MAX_PER_FRAME;
    for (const p of this.parts) if (p.drawing) budget = this.paint(p.drawing, p.cache, p.hidden, v, visible, budget);
  }

  private paint(d: Drawing, cache: Map<number, Layout>, hidden: Set<number>, v: View, visible: readonly boolean[] | null, budget: number) {
    const { ctx, canvas } = this;
    const [g, a] = [d.texts.geometry, d.texts.attributes];
    const k = v.scale * devicePixelRatio;
    const ox = canvas.width / 2 - (v.x - d.origin.x) * k;
    const oy = canvas.height / 2 + (v.y - d.origin.y) * k;
    for (let i = 0; i < d.texts.count && budget > 0; i++) {
      const q = i * TEXT_GEOMETRY;
      const h = g[q + 2];
      if (h * v.scale < MIN_PX || (visible && !visible[a[i * TEXT_ATTRIBUTES]]) || hidden.has(i)) continue;
      const x = ox + g[q] * k;
      const y = oy - g[q + 1] * k;
      // kaba ayıklama: yazı bağlantı noktasından en çok bu kadar uzanır
      const n = d.texts.string(a[i * TEXT_ATTRIBUTES + 5]).length;
      const reach = Math.max(h * n * 2 * Math.max(1, g[q + 4]), g[q + 6], g[q + 8]) * k;
      if (x + reach < 0 || y + reach < 0 || x - reach > canvas.width || y - reach > canvas.height) continue;
      let l = cache.get(i);
      if (!l) cache.set(i, (l = layout(d.texts, i, this.measurer)));
      budget--;
      const r = (g[q + 3] * Math.PI) / 180;
      const [c, s] = [Math.cos(r), Math.sin(r)];
      const shear = Math.tan((g[q + 5] * Math.PI) / 180);
      const serif = (a[i * TEXT_ATTRIBUTES + 4] & 2) !== 0;
      ctx.font = font(serif);
      for (const line of l.lines) {
        const e = (line.em * k) / FONT_PX;
        const [sx, px, py] = [e * l.scaleX, x + (line.x * c - line.y * s) * k, y - (line.x * s + line.y * c) * k];
        // sütunlar: yazı x ekseni, yazı y ekseni (aşağı) + eğim
        ctx.setTransform(sx * c, -sx * s, e * (s - shear * c), e * (c + shear * s), px, py);
        ctx.fillStyle = css(line.color || a[i * TEXT_ATTRIBUTES + 1]);
        ctx.fillText(line.text, 0, 0);
      }
    }
    return budget;
  }
}

export const css = (argb: number) => `#${(argb & 0xffffff).toString(16).padStart(6, "0")}`;
