/** Yakalama işaretleri: her türün kendi şekli; tuvalde ve durum çubuğunda aynı çizimler. 12 × 12 birim, ortası 0,0. */
import type { SnapKind } from "./api";

export type GlyphKind = SnapKind | "track";
const PATHS: Record<GlyphKind, string> = {
  end: "M-5 -5H5V5H-5z",
  mid: "M-6 5L0 -6L6 5z",
  center: "M6 0A6 6 0 1 1 -6 0A6 6 0 1 1 6 0M-2 0H2M0 -2V2",
  node: "M5 0A5 5 0 1 1 -5 0A5 5 0 1 1 5 0M-4 -4L4 4M4 -4L-4 4",
  quadrant: "M0 -6L6 0L0 6L-6 0z",
  intersection: "M-5 -5L5 5M5 -5L-5 5",
  apparent: "M-6 -6H6V6H-6zM-4 -4L4 4M4 -4L-4 4",
  perpendicular: "M-5 -6V5H6M-5 0H0V5",
  tangent: "M4 1A4 4 0 1 1 -4 1A4 4 0 1 1 4 1M-6 -4H6",
  insertion: "M-6 -6H1V-1H6V6H-1V1H-6z",
  centroid: "M0 -6L5.7 -1.9L3.5 4.9H-3.5L-5.7 -1.9zM-2 0H2M0 -2V2",
  corner: "M-5 -5H5V5H-5zM-1.5 -1.5H1.5V1.5H-1.5z",
  nearest: "M-5 -5H5L-5 5H5z",
  station: "M0 -6V6M-4 -3H4M-4 3H4",
  surface: "M-6 4L-1 -4L2 1L6 -3M-6 6H6",
  extension: "M-6 0H-3M-1 0H1M3 0H6",
  parallel: "M-5 4L1 -6M-1 6L5 -4",
  track: "M-6 0H6M0 -6V6",
};
const paths = new Map<GlyphKind, Path2D>();
/** Geçerli yola işareti ekler. */
export function drawGlyph(ctx: CanvasRenderingContext2D, kind: GlyphKind, x: number, y: number, size = 12) {
  let p = paths.get(kind);
  if (!p) paths.set(kind, (p = new Path2D(PATHS[kind])));
  ctx.save();
  ctx.translate(x, y);
  // çizginin kalınlığı boyla büyümez
  if (size !== 12) (ctx.scale(size / 12, size / 12), (ctx.lineWidth *= 12 / size));
  ctx.stroke(p);
  ctx.restore();
}
export const Glyph = ({ kind }: { kind: GlyphKind }) => <svg className="glyph" width="12" height="12" viewBox="-7 -7 14 14" aria-hidden="true"><path d={PATHS[kind]} /></svg>;
