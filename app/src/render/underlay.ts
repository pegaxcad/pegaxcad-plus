import { projector, type View } from "../drawing/view";
import type { Box, Drawing } from "../drawing/wire";

type P2 = readonly [number, number];
/** Altlık görüntü: sol üst, sağ üst ve sol alt köşesinin çizimdeki yeri. */
export interface Underlay { image: HTMLImageElement; corners: readonly [P2, P2, P2]; /** boşsa hepsi görünür */ clip: readonly P2[]; /** `clip`'in içi gizlenir */ inverse: boolean; /** yüzde */ alpha: number }

/** Ekranda duran referanslar. */
export interface References { drawing: Drawing | null; /** katman başına */ visible: readonly boolean[]; pictures: readonly Underlay[]; box: Box | null }
export const NO_REFERENCES: References = { drawing: null, visible: [], pictures: [], box: null };

/** Görüntüleri çizer; `ctx` CSS pikselindedir, görünüm 0,0'da. */
export function drawUnderlays(ctx: CanvasRenderingContext2D, v: View, list: readonly Underlay[]) {
  const at = projector(v);
  for (const { image, corners, clip, inverse, alpha } of list) {
    const [o, x, y] = corners.map((p) => at(p[0], p[1]));
    const [w, h] = [image.naturalWidth, image.naturalHeight];
    if (!w || !h) continue;
    ctx.save();
    if (clip.length > 2) {
      ctx.beginPath();
      if (inverse) ctx.rect(0, 0, v.width, v.height);
      clip.forEach((p, i) => (i ? ctx.lineTo(...at(p[0], p[1])) : ctx.moveTo(...at(p[0], p[1]))));
      ctx.closePath();
      ctx.clip(inverse ? "evenodd" : "nonzero");
    }
    ctx.globalAlpha = alpha / 100;
    ctx.transform((x[0] - o[0]) / w, (x[1] - o[1]) / w, (y[0] - o[0]) / h, (y[1] - o[1]) / h, o[0], o[1]);
    ctx.drawImage(image, 0, 0);
    ctx.restore();
  }
}
