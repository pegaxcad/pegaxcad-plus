/** Ekran etiketleri: yazı ekranda sabit boydadır ve kaynağının yanında durur. Yerleşim `pegax_edit::tags` ile aynıdır. */
import type { TagKind } from "../ui/settings";
import { monoFont, theme, uiFont } from "../ui/theme";
import { projector, type View } from "../drawing/view";

export type Tag = [id: number | null, kind: TagKind, x: number, y: number, turn: number, text: string];
const COLOR: Record<TagKind, string> = { name: "#eceef1", level: "#f0b27a", code: "#8fd694", length: "#7fd4ef", corner: "#eceef1", bearing: "#c5a3f0", areaName: "#ffdf6b", area: "#eceef1", triangle: "#f0b27a" };
/** bir harfin eni ve noktadan uzaklık, yazı boyunun katı */
const LETTER = 0.62;
const ASIDE = 1.05;
const aside = (k: TagKind, w: number, s: number): [number, number] =>
  k === "name" || k === "corner" ? [0, ASIDE * s] : k === "level" || k === "area" || k === "triangle" ? [0, -ASIDE * s] : k === "code" ? [w / 2 + 0.8 * s, 0] : k === "length" ? [0, 0.8 * s] : k === "bearing" ? [0, -0.8 * s] : [0, 0.2 * s];
/** Hareket sürerken yeniden yazılan en çok etiket; çoğunda resim kaydırılır, durunca yazılır. */
const LIVE = 500;

export class TagPainter {
  private at: View | null = null;
  constructor(private canvas: HTMLCanvasElement) {}
  draw(size: { width: number; height: number }, v: View, tags: readonly Tag[], px: number, moving: boolean) {
    const { canvas, at } = this;
    if (!tags.length) {
      if (canvas.width) canvas.width = 0;
      return;
    }
    if (moving && at && tags.length > LIVE) {
      // çizilmiş resim yeni görünüme oturtulur
      const k = v.scale / at.scale;
      const [x, y] = projector(v)(at.x, at.y);
      const [cx, cy] = [at.left + at.width / 2, at.top + at.height / 2];
      canvas.style.transform = `translate(${x - cx * k}px, ${y - cy * k}px) scale(${k})`;
      return;
    }
    this.at = v;
    canvas.style.transform = "";
    const d = devicePixelRatio;
    [canvas.width, canvas.height] = [size.width * d, size.height * d];
    Object.assign(canvas.style, { width: `${size.width}px`, height: `${size.height}px`, transformOrigin: "0 0" });
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(d, 0, 0, d, 0, 0);
    ctx.beginPath();
    ctx.rect(v.left, v.top, v.width, v.height);
    ctx.clip();
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    ctx.lineWidth = 3;
    ctx.strokeStyle = theme("canvas");
    const project = projector(v);
    const fonts = { mono: monoFont(px - 1), name: uiFont(px, 600), area: uiFont(px + 3, 600) };
    let font = "";
    for (const [, kind, x, y, turn, text] of tags) {
      const [sx, sy] = project(x, y);
      if (sx < v.left - 200 || sy < v.top - 50 || sx > v.left + v.width + 200 || sy > v.top + v.height + 50) continue;
      const f = kind === "areaName" ? fonts.area : kind === "name" ? fonts.name : fonts.mono;
      if (f !== font) ctx.font = font = f;
      const [dx, dy] = aside(kind, text.length * LETTER * px, px);
      ctx.fillStyle = COLOR[kind];
      if (!turn) {
        ctx.strokeText(text, sx + dx, sy - dy);
        ctx.fillText(text, sx + dx, sy - dy);
        continue;
      }
      ctx.save();
      ctx.translate(sx, sy);
      ctx.rotate(v.turn - turn);
      ctx.strokeText(text, dx, -dy);
      ctx.fillText(text, dx, -dy);
      ctx.restore();
    }
    // sınama için: ekrana yazılanların sayısı
    canvas.dataset.count = String(tags.length);
  }
}
