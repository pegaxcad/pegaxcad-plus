/** Adlı yüzeylerin ortak parçaları: kimlik, kuruluş, düzeltme ve sorun adları. */
import { formatNumber, t, type MessageKey } from "../i18n";
import type { EditTool, Input, NamedSurface, Source, SurfaceProblem, SurfaceStyle, TerrainReport } from "./api";

const plain = (name: string, id: number, inputs: Input[]): NamedSurface => ({ id, name, inputs, breaklines: true, maxEdge: 0, fit: false });
/** Kullanılmayan en küçük kimlik. */
export const nextId = (list: readonly { id: number }[]) => {
  let id = 1;
  while (list.some((s) => s.id === id)) id++;
  return id;
};
/** Katmandan kurulan zeminden adlı yüzey. */
export const surfaceFrom = (list: readonly NamedSurface[], ground: Source, name: string, was?: Partial<NamedSurface>): NamedSurface => ({
  ...plain(name, nextId(list), ground.kind === "points" || ground.kind === "triangles" ? [{ kind: ground.kind, layer: ground.layer }] : []), ...was,
});

export const TOOL_NAMES: Record<EditTool, MessageKey> = {
  setZ: "terrainSetZ", flip: "terrainFlip", removeVertex: "terrainRemoveVertex", removeTriangle: "terrainRemoveTriangle", addPoint: "c_surfacePointAdd", movePoint: "c_surfacePointMove", addTriangle: "c_surfaceTriangleAdd", raise: "c_surfaceRaise", trim: "surfTrim",
};
export const KINDS: Record<SurfaceProblem["kind"], [MessageKey, string]> = { doubt: ["surfDoubt", "#e06fd6"], spike: ["terrainSpikes", "#ff8a3d"], long: ["terrainLongEdge", "#ff5c5c"], thin: ["terrainThin", "#ff8a3d"], flat: ["terrainFlat", "#f5c542"], steep: ["terrainSteep", "#ff5c5c"] };

const SLOPES = ["%0–5", "%5–15", "%15–30", "%30+"];
/** Yüzey boyamasının göstergesi: sınıfın rengi, adı ve alanı. */
export const shadeRows = (r: TerrainReport | null, shade: SurfaceStyle["shade"]): { color: number; name: string; area: number }[] =>
  !r?.surface || shade === "none" ? [] : shade === "level" ? r.bands.toReversed().map((b) => ({ color: b.color & 0xffffff, name: `${formatNumber(b.from, 2)} – ${formatNumber(b.to, 2)}`, area: b.area }))
    : shade === "slope" ? r.surface.slopeAreas.map((area, i) => ({ color: r.surface!.slopeColors[i], name: SLOPES[i], area }))
      : r.surface.aspectAreas.map((area, i) => ({ color: r.surface!.aspectColors[i], name: t("terrainAspects").split(",")[i], area }));
