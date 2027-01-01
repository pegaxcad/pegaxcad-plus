/** Yol sekmesinin aralık, bağ, km, denetim ve sonuç komutları. Hesap `pegax_calc`'tadır, yol `Settings::road`'dadır. */
import { formatCount, formatNumber, t, type MessageKey } from "../../i18n";
import { roadJob, type Bands, type Fix, type NamedRoad, type P2, type RoadReport, type RoadSettings, type RoadType, type TerrainSettings } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, type FlowOption, type Io } from "../flow";
import type { Result } from "../ResultPanel";
import { km, kmAt, problemText, ruleText } from "../RoadPanel";
import { withUnit } from "../units";
import { axisOf, current, patchRoad, place, pvisFull, roadName, roadsOf, said, spot, stationsIn, withRoads } from "./road";
import type { Site, SiteFlow } from "./site";
import { tour, type Stop } from "./tour";

const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline"] as const;
const [HOT, BAD, NOTE] = ["#f5a524", "#ff5c5c", "#4cc9f0"];
/** Kesintisiz yerin yazılan km'si. */
const kmOf = (road: RoadSettings, s: number) => kmAt(stationsIn(road), s);
const yesNo = () => [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }];
const sure = async (io: Io, text: string, value: "yes" | "no") => (await io.choice(text, yesNo(), value)) === "yes";

/** Eksenin iki km arası. */
function between(site: Site, s0: number, s1: number): P2[] {
  const r = site.road();
  if (!r?.axis.length) return [];
  return [place(r, s0), ...r.axis.filter((_, i) => r.stations[i] > s0 && r.stations[i] < s1), place(r, s1)];
}
interface Range { s0: number; s1: number }
/** Yolda başlangıç ve bitiş; var olanlardan biri seçilip değiştirilir ya da silinir. */
export async function range(io: Io, site: Site, road: RoadSettings, list: readonly (Range & { label: string })[], more: readonly FlowOption[] = []): Promise<(Range & { at: number }) | { drop: number } | { option: string } | null> {
  const r = site.road();
  if (!r?.axis.length) throw t("flRoadNoGround");
  const still: Sketch = { shapes: list.map((q) => ({ points: between(site, q.s0, q.s1), color: NOTE, width: 4 })), marks: list.map((q) => ({ at: place(r, (q.s0 + q.s1) / 2), color: NOTE, label: q.label })) };
  let at = -1;
  const a = await spot(io, site, t("flFrom"), road, { still, more: [...(list.length ? [{ id: "edit", label: t("flEdit") }, { id: "drop", label: t("flDrop") }] : []), ...more] });
  if (a === null) return null;
  let s0: number;
  if (typeof a === "object") {
    if (a.option !== "edit" && a.option !== "drop") return a;
    at = list.length > 1 ? Number(await io.choice(t("flWhich"), list.map((q, i) => ({ id: String(i), label: `${kmOf(road, q.s0)} ${q.label}` })), "0")) : 0;
    if (a.option === "drop") return { drop: at };
    const own = { shapes: [{ points: between(site, list[at].s0, list[at].s1), color: HOT, width: 4 }], marks: [] };
    const first = await spot(io, site, `${t("flFrom")} <${kmOf(road, list[at].s0)}>`, road, { still: own });
    s0 = typeof first === "number" ? first : list[at].s0;
  } else s0 = a;
  const from: Sketch = { shapes: still.shapes, marks: [...still.marks, { at: place(r, s0), color: HOT, hot: true, label: kmOf(road, s0) }] };
  const b = await spot(io, site, at < 0 ? t("flTo") : `${t("flTo")} <${kmOf(road, list[at].s1)}>`, road, { still: from });
  const s1 = typeof b === "number" ? b : at < 0 ? r.stations.at(-1)! : list[at].s1;
  if (Math.abs(s1 - s0) < 0.01) throw t("flNothing");
  io.draw(() => ({ shapes: [{ points: between(site, Math.min(s0, s1), Math.max(s0, s1)), color: HOT, width: 4 }], marks: [] }));
  return { s0: Math.min(s0, s1), s1: Math.max(s0, s1), at };
}
const put = async (io: Io, site: Site, own: NamedRoad, by: Partial<RoadSettings>) => {
  const r = await io.wait(site.put(patchRoad(await site.terrain(), own.id, by)));
  said(io, roadName(own), r?.road);
  site.show({ kind: "road", id: own.id });
};

const lanes: SiteFlow = async (io, site) => {
  const { own } = await current(io, site);
  const list = own.road.laneChanges;
  const text = (c: (typeof list)[number]) => [c.width[0] && `${t("roadLeft")} ${formatNumber(c.width[0], 2)}`, c.width[1] && `${t("roadRight")} ${formatNumber(c.width[1], 2)}`].filter(Boolean).join(" · ");
  const q = await range(io, site, own.road, list.map((c) => ({ ...c, label: text(c) })));
  if (!q || "option" in q) return;
  if ("drop" in q) return put(io, site, own, { laneChanges: list.filter((_, i) => i !== q.drop) });
  const was = list[q.at] as (typeof list)[number] | undefined;
  const ask = async (label: MessageKey, v: number | null, auto = false) => {
    const a = await io.number(t(label), v, { digits: 2, options: auto ? [{ id: "auto", label: t("flAuto") }] : [] });
    if (optionIn(a)) return null;
    return typeof a === "number" ? a : v;
  };
  const left = (await ask("flLaneLeft", was?.width[0] ?? 0)) ?? 0;
  const right = (await ask("flLaneRight", was?.width[1] ?? 3.5)) ?? 0;
  if (!left && !right) throw t("flNothing");
  // boş kama MUTCD formülünden bulunur
  const tapers = (await io.choice(t("flTapers"), [{ id: "auto", label: t("flAuto") }, { id: "write", label: t("flWrite") }], was?.taper.some((v) => v !== null) ? "write" : "auto")) === "write";
  const taper: [number | null, number | null] = tapers ? [await ask("flTaperIn", was?.taper[0] ?? 0, true), await ask("flTaperOut", was?.taper[1] ?? 0, true)] : [null, null];
  if (taper.some((v) => v !== null && v < 0)) throw t("error_invalid");
  const next = { width: [left, right] as P2, s0: q.s0, s1: q.s1, taper };
  await put(io, site, own, { laneChanges: q.at < 0 ? [...list, next] : list.with(q.at, next) });
};

interface Found { types: RoadType[]; unsure: { s: number }[]; count: number }
const types: SiteFlow = async (io, site) => {
  const { own } = await current(io, site);
  const list = own.road.types ?? [];
  const q = await range(io, site, own.road, list.map((c) => ({ ...c, label: c.name })), [{ id: "plan", label: t("flFromPlan") }]);
  if (!q) return;
  if ("drop" in q) return put(io, site, own, { types: list.filter((_, i) => i !== q.drop) });
  if ("option" in q) {
    const edge = await io.object(t("flEdgePick2"), { kinds: LINES });
    if (!edge || chose(edge)) throw t("flNothing");
    const step = await io.number(t("typesStep"), Number(site.last.typesStep ?? 10), { digits: 2 });
    const tolerance = await io.number(t("typesTolerance"), Number(site.last.typesTolerance ?? 0.25), { digits: 2 });
    if (typeof step !== "number" || typeof tolerance !== "number" || step <= 0 || tolerance <= 0) throw t("error_invalid");
    Object.assign(site.last, { typesStep: step, typesTolerance: tolerance });
    const got = await io.wait(roadJob<Found>({ do: "types", road: own.road, layer: edge.layer, step, tolerance }));
    const line = site.road()!;
    io.draw(() => ({ shapes: got.types.map((v) => ({ points: between(site, v.s0, v.s1), color: NOTE, width: 4 })), marks: [...got.types.map((v) => ({ at: place(line, (v.s0 + v.s1) / 2), color: NOTE, label: `${formatNumber(v.lanes ?? 0, 2)} m` })), ...got.unsure.map((v) => ({ at: place(line, v.s), color: BAD, sparse: true }))] }));
    if (got.unsure.length) io.log(`${t("typesUnsure", formatCount(got.unsure.length), formatCount(got.count))} ${got.unsure.slice(0, 8).map((v) => kmOf(own.road, v.s)).join(", ")}${got.unsure.length > 8 ? "…" : ""}`, true);
    if (!got.types.length) throw t("flNothing");
    if (!(await sure(io, t("flTypesFound", formatCount(got.types.length)), "yes"))) return;
    return put(io, site, own, { types: got.types.map((v, i) => ({ ...v, name: v.name || t("typeN", String(i + 1)) })) });
  }
  const was = list[q.at] as RoadType | undefined;
  const name = await io.text(t("flTypeName"), was?.name ?? t("typeN", String(list.length + 1)));
  const own0 = [{ id: "road", label: t("flOwnRoad") }];
  const ask = async (label: MessageKey, v: number | null | undefined) => {
    const a = await io.number(t(label), v ?? null, { digits: 2, options: own0 });
    if (typeof a === "number" && a < 0) throw t("error_invalid");
    return typeof a === "number" ? a : optionIn(a) ? null : (v ?? null);
  };
  const width = await ask("flTypeLanes", was ? was.lanes : (own.road.lanes ?? null));
  const shoulder = await ask("roadShoulder", was?.shoulder);
  const median = await ask("roadMedian", was?.median);
  const transition = (await io.number(t("typeTransition"), was?.transition ?? 20, { digits: 2 })) as number | null;
  const next: RoadType = { name, s0: q.s0, s1: q.s1, lanes: width, shoulder, median, transition: Math.max(0, typeof transition === "number" ? transition : 20), parts: was?.parts ?? null };
  await put(io, site, own, { types: q.at < 0 ? [...list, next] : list.with(q.at, next) });
};

/** Yol adıyla ya da ekseninin üstüne tıklanarak gösterilir. */
async function roadAt(io: Io, site: Site, text: string, list: readonly NamedRoad[], more: readonly FlowOption[] = []): Promise<NamedRoad | { option: string } | null> {
  const axes = await Promise.all(list.map(async (r) => ({ r, a: await axisOf(r.road).catch(() => null) })));
  for (;;) {
    io.draw(() => ({ shapes: axes.flatMap(({ a }) => (a ? [{ points: a.axis, color: NOTE, width: 3 }] : [])), marks: axes.flatMap(({ r, a }) => (a?.axis.length ? [{ at: a.axis[Math.floor(a.axis.length / 2)], color: NOTE, label: roadName(r) }] : [])) }));
    const a = await io.point(text, { free: true, options: [...list.map((r) => ({ id: `road${r.id}`, label: roadName(r) })), ...more] });
    if (!a) return null;
    if (chose(a)) return list.find((r) => `road${r.id}` === a.option) ?? a;
    const on = site.pick(a.p);
    const own = on && "id" in on ? list.find((r) => r.id === on.id) : undefined;
    if (own) return own;
    io.log(t("terrainNothing"), true);
  }
}
const link: SiteFlow = async (io, site) => {
  const { s, own } = await current(io, site);
  const others = roadsOf(s).filter((r) => r.id !== own.id);
  if (!others.length) throw t("roadLinkNone");
  const links = own.road.links ?? [];
  const to = await roadAt(io, site, t("flLinkTo", roadName(own)), others, links.length ? [{ id: "off", label: t("flUnlink") }] : []);
  if (!to) return;
  const ends = [{ id: "0", label: t("roadBegin") }, { id: "1", label: t("roadEnd") }];
  const off = "option" in to;
  // bağlanan uç, öteki eksene yakın olandır
  const axis = off ? null : await axisOf(to.road).catch(() => null);
  const gap = (p: P2) => Math.min(...(axis?.axis ?? []).map((q) => Math.hypot(q[0] - p[0], q[1] - p[1])));
  const [a, b] = [own.road.pis[0], own.road.pis.at(-1)!];
  const end = (await io.choice(t("flLinkEnd"), ends, off ? (links[0].end ? "1" : "0") : gap([b.x, b.y]) < gap([a.x, a.y]) ? "1" : "0")) === "1";
  const rest = links.filter((l) => l.end !== end);
  if (off) {
    await put(io, site, own, { links: rest });
    return io.log(t("flLinkOff"));
  }
  const grade = await io.number(t("roadLinkGrade"), links.find((l) => l.end === end)?.grade ?? 0, { digits: 2, measure: "distance" });
  const next = patchRoad(s, own.id, { links: [...rest, { road: to.id, end, grade: typeof grade === "number" && grade > 0 ? grade : 0 }] });
  const r = await io.wait(site.put(next));
  if (r?.roads.find((l) => l.id === own.id)?.cycle) {
    await io.wait(site.put(s));
    throw t("roadLinkCycle");
  }
  said(io, roadName(own), r?.road);
  io.log(t("flLinkDone", roadName(own), roadName(to)));
};

/** Başlangıç km'si değişince istasyonla yazılmış her şey yolda yerinde kalır. */
export function withStart(road: RoadSettings, start: number): RoadSettings {
  const shift = (v: number) => Math.round((v - road.start + start) * 1e6) / 1e6;
  const both = <T extends Range>(l: T[]) => l.map((q) => ({ ...q, s0: shift(q.s0), s1: shift(q.s1) }));
  const some = <K extends keyof RoadSettings>(k: K, f: (v: NonNullable<RoadSettings[K]>) => RoadSettings[K]) => (road[k] ? { [k]: f(road[k] as NonNullable<RoadSettings[K]>) } : {});
  return {
    ...road, start, station: road.station === null ? null : shift(road.station), equations: road.equations.map((e) => ({ ...e, at: shift(e.at) })), pvis: road.pvis.map((p) => ({ ...p, s: shift(p.s) })),
    laneChanges: both(road.laneChanges), ...some("types", both), ...some("limits", both), ...some("fixed", (l) => l.map(([s, z]) => [shift(s), z] as [number, number])),
    ...some("depots", (l) => l.map((d) => ({ ...d, s: shift(d.s) }))), ...some("slopeRules", (l) => l.map((r) => ({ ...r, km: r.km.map((k) => (k === null ? null : shift(k))) as P2 }))),
  };
}
const stations: SiteFlow = async (io, site) => {
  let { own } = await current(io, site);
  for (;;) {
    const line = site.road();
    if (!line) throw t("flRoadNoGround");
    const { road } = own;
    const marks: Sketch["marks"] = road.equations.map((e) => ({ at: place(line, e.at), color: NOTE, label: `${km(stationsIn(road).back(e.at) ?? e.at)} = ${km(e.ahead)}` }));
    const a = await spot(io, site, t("flStationAt"), road, { still: { shapes: [], marks }, more: [{ id: "start", label: t("flStart") }, ...(road.equations.length ? [{ id: "drop", label: t("flDrop") }] : [])] });
    if (a === null) return;
    let next: RoadSettings;
    if (typeof a === "object" && a.option === "drop") {
      const i = road.equations.length > 1 ? Number(await io.choice(t("flWhich"), road.equations.map((e, i) => ({ id: String(i), label: km(e.ahead) })), "0")) : 0;
      next = { ...road, equations: road.equations.filter((_, k) => k !== i) };
    } else if (typeof a === "object" || Math.abs(a - road.start) < 0.5) {
      const v = await io.number(t("flStationStart"), road.start, { digits: 3 });
      if (typeof v !== "number") continue;
      next = withStart(road, v);
    } else {
      io.draw(() => ({ shapes: [], marks: [...marks, { at: place(line, a), color: HOT, hot: true, label: kmOf(road, a) }] }));
      const i = road.equations.findIndex((e) => Math.abs(e.at - a) < 0.5);
      let decreasing = i < 0 ? stationsIn(road).decreasing(a) : road.equations[i].decreasing;
      let v: number | null = null;
      for (;;) {
        const got = await io.number(t("flStationValue", kmOf(road, a)), i < 0 ? stationsIn(road).shown(a) : road.equations[i].ahead, { digits: 3, options: [{ id: "down", label: t("flDecreasing", t(decreasing ? "thOn" : "thOff")) }] });
        if (optionIn(got)) decreasing = !decreasing;
        else {
          v = got as number | null;
          break;
        }
      }
      if (v === null) continue;
      const e = { at: i < 0 ? a : road.equations[i].at, ahead: v, decreasing };
      next = { ...road, equations: [...road.equations.filter((_, k) => k !== i), e].sort((p, q) => p.at - q.at) };
      io.log(t("flStationsNow", kmOf(road, a), km(v)));
    }
    await put(io, site, own, next);
    own = { ...own, road: next };
  }
};

const SEVERITY = { error: "roadError", warning: "roadWarning", info: "roadInfo" } as const;
/** Hatayı kaldıran ölçü. */
const fixed = (road: RoadSettings, r: RoadReport, f: Fix): Partial<RoadSettings> =>
  f.kind === "radius" ? { pis: road.pis.map((p, i) => (i === f.pi ? { ...p, r: f.r } : p)) } : { pvis: pvisFull(road, r).map((p, i) => (i === f.pvi ? { ...p, l: f.l, k: undefined } : p)) };
const nowRoad = (site: Site, id: number) => {
  const s = site.now();
  return s && roadsOf(s).find((q) => q.id === id);
};
const checked = (site: Site, id: number, only: (rule: string) => boolean, title: string): (() => Result | null) => () => {
  const own = nowRoad(site, id);
  const r = site.report()?.road;
  const line = site.road();
  if (!own || !r || !line) return null;
  const list = r.issues.filter((q) => only(q.rule));
  return {
    title: `${title} – ${roadName(own)}`, notes: r.problems.map(problemText),
    table: {
      head: [t("roadStation"), t("flSeverity"), t("flRule"), t("flReference")], rows: list.map((q) => [q.s1 - q.s0 > 0.5 ? `${kmOf(own.road, q.s0)} – ${kmOf(own.road, q.s1)}` : kmOf(own.road, q.s0), t(SEVERITY[q.severity]), ruleText(q), q.reference]),
      warn: (i) => list[i].severity === "error", at: (i) => place(line, (list[i].s0 + list[i].s1) / 2),
    },
  };
};
/** Uymayan yerler gezilir; düzeltmesi bilinen yerde ölçüyü yola koyar. */
const check = (only: (rule: string) => boolean, table: (site: Site, id: number) => void): SiteFlow => async (io, site) => {
  const { own } = await current(io, site);
  let told = false;
  const load = async (): Promise<Stop[]> => {
    const r = site.report()?.road;
    const line = site.road();
    if (!r) throw t("flRoadNoGround");
    r.problems.forEach((p) => io.log(problemText(p), true));
    if (!line?.axis.length) return [];
    const road = roadsOf(await site.terrain()).find((q) => q.id === own.id)!.road;
    const bands = await roadJob<Bands>({ do: "bands" }).catch(() => []);
    const list = r.issues.map((q, i) => ({ q, fix: bands.flatMap((b) => b.cells).find((c) => c.fix && c.issues.includes(i))?.fix })).filter(({ q }) => only(q.rule));
    const count = (k: string) => formatCount(list.filter(({ q }) => q.severity === k).length);
    if (!told) io.log(t("flChecked", count("error"), count("warning"), count("info")));
    told = true;
    const order = { error: 0, warning: 1, info: 2 };
    return list.sort((a, b) => order[a.q.severity] - order[b.q.severity]).map(({ q, fix }) => ({
      at: place(line, (q.s0 + q.s1) / 2), color: { error: BAD, warning: HOT, info: NOTE }[q.severity], shape: q.s1 - q.s0 > 0.01 ? [{ points: between(site, q.s0, q.s1), color: q.severity === "error" ? BAD : HOT, width: 4 }] : [],
      text: `${kmOf(road, q.s0)}: ${ruleText(q)} (${q.reference})`,
      fixes: fix ? [{ id: "fix", label: t(fix.kind === "length" ? "roadFixLength" : "roadFixRadius", formatNumber(fix.kind === "length" ? fix.l : fix.r, 0)), run: () => (told = false, put(io, site, own, fixed(road, r, fix))) }] : [],
    }));
  };
  await tour(io, site, load, { clean: t("roadNoIssues"), more: [{ id: "table", label: t("flTable") }], on: async () => (table(site, own.id), true) });
};

interface Built { road: RoadSettings; name: string | null; km: number | null; spread: number; levels: number; rows: { s: number; z: number | null; points: P2[]; edges: [number | null, number | null] | null; design: { s: number; off: number; z: number; dz: number | null } | null }[] }
const asBuilt: SiteFlow = async (io, site) => {
  const s = await site.terrain();
  const axis = await io.objects(t("flBuiltAxis"), { kinds: LINES });
  if (!axis.ids.length) throw t("flNothing");
  const layerOf = async (text: MessageKey, kinds: readonly string[], none: MessageKey) => {
    const a = await io.object(t(text), { kinds, fresh: true, options: [{ id: "none", label: t(none) }] });
    return a && !chose(a) ? a.layer : "";
  };
  const levels = await layerOf("flBuiltLevels", ["Point", "Text", "MText", "Insert"], "flAllLayers");
  const edges = await layerOf("flBuiltEdges", LINES, "flNoneOf");
  const step = await io.number(t("builtStep"), Number(site.last.builtStep ?? 20), { digits: 2 });
  if (typeof step !== "number" || step <= 0) throw t("error_invalid");
  site.last.builtStep = step;
  const designs = roadsOf(s);
  const against = designs.length ? await io.choice(t("builtAgainst"), [...designs.map((r) => ({ id: String(r.id), label: roadName(r) })), { id: "none", label: t("flNoneOf") }], String(s.roadId ?? designs[0].id)) : "none";
  const got = await io.wait(roadJob<Built>({ do: "asBuilt", from: { axis: axis.ids, edges, levels, step, against: against === "none" ? null : Number(against) } }));
  io.log(t("builtFound", formatCount(got.levels), formatCount(got.rows.length)));
  const notes = [...(got.name === null ? [t("builtNoName")] : []), ...(got.km === null ? [t("builtNoKm")] : []), ...(got.spread > 0.5 ? [t("builtSpread", formatNumber(got.spread, 2))] : [])];
  const id = designs.length ? Math.max(...designs.map((r) => r.id)) + 1 : 0;
  const name = got.name ?? t("builtDraft", String(id + 1));
  if (await sure(io, t("flBuiltUse"), "no")) {
    await io.wait(site.put(withRoads(s, [...designs, { id, name, road: got.road }], id)));
    io.log(t("builtDone", name));
  }
  site.result({
    title: `${t("c_roadAsBuilt")} – ${name}`, notes: [t("builtFound", formatCount(got.levels), formatCount(got.rows.length)), ...notes],
    table: {
      head: [t("roadStation"), t("roadZ"), t("roadLeft"), t("roadRight"), t("roadRed"), t("builtDz")], digits: [null, 3, 2, 2, 3, 3],
      rows: got.rows.map((r) => [km(r.s), r.z, r.edges?.[0] ?? null, r.edges?.[1] ?? null, r.design?.z ?? null, r.design?.dz ?? null]), warn: (i) => got.rows[i].z === null, at: (i) => got.rows[i].points[0] ?? null,
    },
  });
};

interface Taking { area: number; rings: P2[][]; parcels: { id: number; name: string | null; area: number; taken: number; left: number; rings: P2[][] }[]; open: number[] }
const expropriate: SiteFlow = async (io, site) => {
  const { own } = await current(io, site);
  const margin = await io.number(t("exproMargin"), Number(site.last.exproMargin ?? 1), { digits: 2 });
  if (typeof margin !== "number" || margin < 0) throw t("error_invalid");
  site.last.exproMargin = margin;
  const a = await io.object(t("flParcelLayer"), { kinds: LINES, fresh: true, options: [{ id: "none", label: t("flNoneOf") }] });
  const parcels = a && !chose(a) ? a.layer : "";
  const got = await io.wait(roadJob<Taking>({ do: "expropriate", margin, parcels }));
  io.draw(() => ({ shapes: [...got.rings.map((points) => ({ points, color: "#ff8a3d", closed: true })), ...got.parcels.flatMap((p) => p.rings).map((points) => ({ points, color: "#ff8a3d", closed: true, fill: "#ff8a3d33", width: 1 }))], marks: [] }));
  if (await sure(io, t("flDrawAsk"), "no")) {
    await io.wait(site.task(() => roadJob<Taking>({ do: "expropriate", margin, parcels, draw: "KAMULASTIRMA" })));
    io.log(t("exproDrawn"));
  }
  site.result({
    title: `${t("c_roadExpropriate")} – ${roadName(own)}`, rows: [[t("exproWhole"), withUnit("area", got.area, 2)]], notes: got.open.length ? [t("exproOpen", formatCount(got.open.length))] : [],
    table: { head: [t("wordParcel"), t("exproArea"), t("exproTaken"), t("exproLeft")], digits: [null, 2, 2, 2], rows: got.parcels.map((p) => [p.name ?? "–", p.area, p.taken, p.left]), at: (i) => got.parcels[i].rings[0]?.[0] ?? null },
  });
};

const m3 = (v: number) => withUnit("volume", v, 1);
/** İstasyon istasyon kübaj; Excel'e kopyalanan sütunlarla. */
const volumes = (site: Site, id: number) => (): Result | null => {
  const own = nowRoad(site, id);
  const r = site.report()?.road;
  const line = site.road();
  if (!own || !r || !line) return null;
  let [cut, fill] = [0, 0];
  const v = (n: number) => (Number.isFinite(n) ? n : null);
  return {
    title: `${t("c_roadVolume")} – ${roadName(own)}`,
    rows: [
      [t("roadLength"), withUnit("length", r.length, 2)], [t("terrainCut"), m3(r.cut)], [t("terrainFill"), m3(r.fill)], ...(r.used.topsoil > 0 ? [[t("roadStrip"), m3(r.strip)] as const] : []),
      [t(r.balance >= 0 ? "roadSurplus" : "roadShortage"), m3(Math.abs(r.balance))], [t("roadSections"), formatCount(r.sections)], ...(r.passing === null ? [] : [[t("roadPassing"), `%${formatNumber(r.passing, 0)}`] as const]),
    ],
    notes: [...(r.open > 0 ? [t("roadOpen", formatCount(r.open))] : []), ...(r.missing > 0 ? [t("roadMissing", formatCount(r.missing))] : [])],
    table: {
      head: [t("roadStation"), t("terrainGround"), t("roadRed"), t("terrainCutArea"), t("terrainFillArea"), t("terrainCut"), t("terrainFill"), t("roadCumCut"), t("roadCumFill"), t("roadMassLabel"), t("roadStripArea"), t("roadStrip")], digits: [null, 3, 3, 2, 2, 1, 1, 1, 1, 1, 2, 1], fine: Array(12).fill(3),
      rows: line.rows.map(([s, g, z, ca, fa, cv, fv, mass, sa, sv]) => {
        cut += cv;
        fill += fv;
        return [kmOf(own.road, s), ...[g, z, ca, fa, cv, fv, cut, fill, mass, sa, sv].map(v)];
      }),
      at: (i) => place(line, line.rows[i][0]),
    },
  };
};
const pavement = (site: Site, id: number) => (): Result | null => {
  const own = nowRoad(site, id);
  const r = site.report()?.road;
  if (!own || !r) return null;
  return {
    title: `${t("c_roadPavement")} – ${roadName(own)}`, notes: own.road.layers.length ? [] : [t("flNoLayers")], rows: own.road.layers.length ? [[t("roadLayersRest"), m3(r.pavement.rest)]] : [],
    table: { head: [t("roadLayer"), t("roadLayerThickness"), "m²", "m³", "t"], digits: [null, 3, 2, 3, 3], rows: r.pavement.layers.map((l, i) => [own.road.layers[i]?.name ?? "", own.road.layers[i]?.thickness ?? null, l.area, l.volume, l.mass]) },
  };
};
/** Projedeki yollar yan yana; satıra basınca o yol çalışılan yol olur. */
const compared = (site: Site) => (): Result | null => {
  const r = site.report();
  const s = site.now();
  if (!r || !s) return null;
  return {
    title: t("c_roadOptions"),
    table: {
      head: [t("roadName"), t("roadLength"), t("terrainCut"), t("terrainFill"), t("flErrors"), t("flWarnings"), t("roadMostGrade"), t("roadLeastR")], digits: [null, 1, 1, 1, 0, 0, 2, 0],
      rows: r.roads.map((l) => [`${l.id === (s.roadId ?? 0) ? "● " : ""}${roadName(l)}`, l.length, l.cut, l.fill, l.errors, l.warnings, l.grade, l.radius]), warn: (i) => r.roads[i].errors > 0 || r.roads[i].problems.length > 0,
      async pick(site, i) {
        const now: TerrainSettings = await site.terrain();
        await site.put(withRoads(now, roadsOf(now), r.roads[i].id));
        site.show({ kind: "road", id: r.roads[i].id });
      },
    },
  };
};
const shown = (f: (site: Site, id: number) => () => Result | null): SiteFlow => async (io, site) => {
  const { own } = await current(io, site);
  if (!site.report()?.road || !site.road()) throw t("flRoadNoGround");
  site.show({ kind: "road", id: own.id });
  site.result(f(site, own.id));
};

export const ROAD_JOBS: Record<string, SiteFlow> = {
  roadLanes: lanes,
  roadTypes: types,
  roadLink: link,
  roadStations: stations,
  roadCheck: check(() => true, (site, id) => site.result(checked(site, id, () => true, t("c_roadCheck")))),
  roadSight: check((rule) => /^(sight|noPassing)/.test(rule), (site) => site.window("roadSight")),
  roadAsBuilt: asBuilt,
  roadExpropriate: expropriate,
  roadVolume: shown(volumes),
  roadPavement: shown(pavement),
  roadOptions: async (io, site) => {
    if (!roadsOf(await site.terrain()).length) throw t("flNoRoad");
    if ((await io.choice(t("flOptions"), [{ id: "table", label: t("flCompareRoads") }, { id: "copy", label: t("flCopyRoad") }], "table")) === "copy") {
      const { s, own } = await current(io, site);
      const list = roadsOf(s);
      const id = Math.max(...list.map((r) => r.id)) + 1;
      const r = await io.wait(site.put(withRoads(s, [...list, { ...own, id, name: t("roadCopyName", roadName(own), String(id + 1)) }], id)));
      said(io, t("roadCopyName", roadName(own), String(id + 1)), r?.road);
    }
    site.result(compared(site));
  },
};
