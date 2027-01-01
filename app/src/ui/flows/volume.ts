/** Kübaj (birinci yüzey, ikinci yüzey, sınır) ve Kavşak (iki yol, köşe yarıçapı). */
import { formatNumber, t, type MessageKey } from "../../i18n";
import { editOutline, junction, surfaceJob, type Junction, type JunctionEdit, type JunctionResult, type JunctionSettings, type P2, type TerrainReport, type TerrainSettings } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, type FlowOption, type Io } from "../flow";
import { JUNCTION_DEFAULTS } from "../JunctionPanel";
import { nearest } from "../TerrainPanel";
import { withUnit } from "../units";
import { latest, type Site, type SiteFlow } from "./site";

const RINGS = ["Polyline", "LwPolyline", "Polygon", "Circle"] as const;
const AXES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline"] as const;

const taskVolume: SiteFlow = async (io, site) => {
  const s = await site.terrain();
  const list = s.surfaces ?? [];
  if (s.ground.kind === "none" && !list.length) throw t("flNoSurface");
  const names = list.map((x): FlowOption => ({ id: String(x.id), label: x.name }));
  const now = s.ground.kind === "named" ? String(s.ground.id) : "";
  // adsız zemin (katmandan) de birinci yüzey olabilir
  const first = names.length > 1 || (names.length && !now) ? await io.choice(t("flVolumeFirst"), [...(now ? [] : [{ id: "", label: t("terrainGround") }]), ...names], now) : now;
  const rest = names.filter((x) => x.id !== first);
  const old = s.reference.kind === "surface" && s.reference.source.kind === "named" ? String(s.reference.source.id) : "";
  const second = rest.length ? await io.choice(t("flVolumeSecond"), [...rest, { id: "level", label: t("flVolumeLevel") }], rest.some((x) => x.id === old) ? old : rest[0].id) : "level";
  let reference: TerrainSettings["reference"] = { kind: "surface", source: { kind: "named", id: Number(second) } };
  if (second === "level") {
    const z = await io.number(t("flVolumeLevel"), s.reference.kind === "level" ? s.reference.z : null, { measure: "level", digits: 2 });
    if (typeof z !== "number") throw t("flGiveLevel");
    reference = { kind: "level", z };
  }
  const limit = await io.objects(t("flVolumeLimit"), { kinds: RINGS, options: [{ id: "detail", label: t("flVolumeDetail") }] });
  const boundary = limit.ids.length ? (await surfaceJob<P2[][]>({ do: "rings", ids: limit.ids }))[0] : [];
  const r: TerrainReport | null = await io.wait(site.put({ ...s, ground: first ? { kind: "named", id: Number(first) } : s.ground, reference, boundary }));
  if (!r?.volume) throw t("flVolumeNone");
  const v = r.volume;
  io.log(t("flVolumeDone", withUnit("volume", v.cut, 1), withUnit("volume", v.fill, 1), withUnit("area", v.area, 1)));
  const name = (id: string) => names.find((x) => x.id === id)?.label ?? t("terrainGround");
  if (limit.option) return site.window("taskVolume");
  site.result({ title: t("taskVolume"), rows: [
    [t("flVolumeFirst"), name(first)], [t("flVolumeSecond"), reference.kind === "level" ? formatNumber(reference.z, 2) : name(second)], [t("flVolumeWithin"), t(boundary.length ? "flVolumeRing" : "flVolumeCommon")],
    [t("terrainCut"), withUnit("volume", v.cut, 1)], [t("terrainFill"), withUnit("volume", v.fill, 1)], [t("terrainNet"), withUnit("volume", v.cut - v.fill, 1)], [t("terrainArea"), withUnit("area", v.area, 2)],
  ] });
};

const gap = (a: P2, b: P2) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const JUNCTION = "#e0b354";
export const junctionSketch = (r: JunctionResult | null, hot: P2 | null): Sketch => ({
  shapes: (r?.junctions ?? []).flatMap((v) => [...(v.kerbs ?? []).map((points) => ({ points, color: hot && gap(hot, v.at) < 0.05 ? "#f5a524" : JUNCTION, width: 2 })), ...(v.islands ?? []).map((points) => ({ points, color: "#5bb98c", width: 2 }))]),
  marks: (r?.junctions ?? []).map((v) => ({ at: v.at, color: v.problem ? "#f5a524" : JUNCTION, label: v.name })),
});
export const solveJunctions = (s: JunctionSettings) => junction({ do: "solve", settings: s, draw: null });
/** Kavşağın bütün köşelerine aynı yarıçap; dönel kavşakta türü kalır. */
export const withCorner = (s: JunctionSettings, j: Junction, radius: number, by: Partial<JunctionEdit> = {}): JunctionSettings => {
  const old = s.junctions.find((e) => gap(e.at, j.at) <= 0.05);
  const arms = j.arms.map((a) => ({ left: null, right: null, yields: null, ...old?.arms.find((e) => Math.abs(((((e.dir - a.dir) % 360) + 540) % 360) - 180) < 5), dir: a.dir, radius }));
  return { ...s, junctions: [...s.junctions.filter((e) => e !== old), { ...(old ?? { at: j.at, kind: "plain", outer: null }), arms, ...by }] };
};
export const junctionProblem = (v: Junction) => (v.problem ? t(`junP_${v.problem.kind}` as MessageKey, String((v.problem.arm ?? 0) + 1), formatNumber(v.problem.need ?? 0, 1), formatNumber(v.problem.have ?? 0, 1), String((((v.problem.arm ?? 0) + 1) % v.arms.length) + 1)) : "");

const make: SiteFlow = async (io, site) => {
  let s: JunctionSettings = { ...JUNCTION_DEFAULTS, ...site.modules().junction };
  const a = await io.object(t("flJunctionFirst"), { kinds: AXES, options: [{ id: "setup", label: t("flSettings") }] });
  if (!a) throw t("flNothing");
  if (chose(a)) return site.window("junctionSetup");
  const b = await io.object(t("flJunctionSecond"), { kinds: AXES, fresh: true });
  if (!b || chose(b) || b.id === a.id) throw t("flNothing");
  if (a.layer !== b.layer) {
    // şebeke tek katmandan okunur
    if ((await io.choice(t("flJunctionLayer", a.layer), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes")) !== "yes") throw t("flJunctionApart");
    await site.edit({ cmd: "props", ids: [b.id], layer: a.layer });
  }
  s = { ...s, layer: a.layer };
  const lines = [await editOutline([a.id]), a.layer === b.layer ? await editOutline([b.id]) : []].flat();
  const r = await io.wait(solveJunctions(s));
  const on = (v: Junction) => lines.every((l) => (nearest(l, { x: v.at[0], y: v.at[1] })?.far ?? Infinity) < 0.05);
  const found = r.junctions.filter(on).sort((x, y) => gap(x.at, b.at) - gap(y.at, b.at))[0];
  if (!found) throw t("flJunctionNone");
  let shown: JunctionResult | null = r;
  io.draw(() => junctionSketch(shown, found.at));
  const ask = latest((v: number) => solveJunctions(withCorner(s, found, v)), (v) => ((shown = v), io.repaint()));
  let kind: Partial<JunctionEdit> = {};
  for (;;) {
    const v = await io.number(t("flCornerRadius"), Number(site.last.cornerRadius ?? s.radius), { digits: 2, live: (v) => v !== null && v >= 0 && ask(v), options: [{ id: "round", label: t("flRoundabout") }] });
    if (optionIn(v)) {
      kind = { kind: "round" };
      shown = await solveJunctions(withCorner(s, found, s.radius, kind));
      io.repaint();
      continue;
    }
    if (typeof v !== "number" || v < 0) throw t("error_invalid");
    site.last.cornerRadius = v;
    s = withCorner(s, found, v, kind);
    break;
  }
  site.set("junction", s);
  const done = (await io.wait(solveJunctions(s))).junctions.find((v) => gap(v.at, found.at) < 0.05);
  if (done) io.log(done.problem ? junctionProblem(done) : t("flJunctionDone", done.name, withUnit("area", done.area ?? 0, 2)), !!done.problem);
  site.show({ kind: "junction", at: found.at });
};
/** Katmanı belli kavşakların son hesabı. */
async function junctions(io: Io, site: Site): Promise<{ s: JunctionSettings; r: JunctionResult }> {
  const s: JunctionSettings = { ...JUNCTION_DEFAULTS, ...site.modules().junction };
  if (!s.layer) throw t("flNoJunctions");
  const r = await io.wait(solveJunctions(s));
  if (!r.junctions.length) throw t("flNoJunctions");
  return { s, r };
}
const junctionTable: SiteFlow = async (io, site) => {
  const { r } = await junctions(io, site);
  const list = r.junctions;
  const tabs = list.find((v) => v.layers)?.layers ?? [];
  const total = (f: (v: Junction) => number | undefined) => list.reduce((n, v) => n + (f(v) ?? 0), 0);
  site.result({
    title: t("c_junctionTable"),
    rows: [
      [t("junArea"), withUnit("area", total((v) => v.area), 2)], [t("junSight"), `${formatNumber(r.sight, 1)} m`],
      ...tabs.map((l, i) => [l.name || String(i + 1), `${withUnit("volume", total((v) => v.layers?.[i].volume), 2)}${l.mass === null ? "" : ` · ${formatNumber(total((v) => v.layers?.[i].mass ?? 0), 2)} t`}`] as const),
    ],
    notes: tabs.length ? [t("junLayersHint")] : [],
    table: {
      head: [t("junction"), t("junKind"), t("junX"), t("junY"), t("junArms"), t("junArea"), t("junIslands"), ...tabs.map((l, i) => `${l.name || i + 1} (m³)`), t("utilNote")],
      digits: [null, null, 3, 3, 0, 2, 2, ...tabs.map(() => 3), null],
      rows: list.map((v) => [v.name, t(`junKind_${v.kind}` as MessageKey), v.at[0], v.at[1], v.arms.length, v.area ?? null, v.islandArea ?? null, ...tabs.map((_, i) => v.layers?.[i].volume ?? null), junctionProblem(v)]),
      warn: (i) => !!list[i].problem, at: (i) => list[i].at, pick: async (site, i) => site.show({ kind: "junction", at: list[i].at }),
    },
  });
};
const junctionDraw: SiteFlow = async (io, site) => {
  const { s, r } = await junctions(io, site);
  io.draw(() => junctionSketch(r, null));
  const layer = (await io.text(t("flDrawLayer"), t("junLayer"))).trim() || t("junLayer");
  await site.task(() => junction({ do: "solve", settings: s, draw: layer }));
  io.log(t("utilDrawn", `${layer}_…`));
};
export const VOLUME_FLOWS: Record<string, SiteFlow> = { taskVolume, junction: make, junctionTable, junctionDraw };
