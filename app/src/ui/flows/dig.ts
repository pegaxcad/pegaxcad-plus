/** Kazı sekmesinin komutları: çizgiden kazı, köşe ve kenar işleri, aşamalar. Hesap `pegax_project::dig`'dedir, tanımlar projede (`Modules::dig`). */
import { formatCount, formatNumber, t } from "../../i18n";
import { digJob, editAround, editInfo, editPick, surfaceJob, type DigArea, type DigEdge, type DigPart, type DigResult, type DigSettings, type Interim, type P2 } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, type FlowOption, type Io } from "../flow";
import { cornersOf, isRun, levelsOf, relevel, shapeOf, withShape } from "../DigParts";
import { AREA, digOf, EDGE, stage, whole } from "../DigPanel";
import { withUnit } from "../units";
import { shapeAt } from "../Workspace";
import { follow, latest, Rounds, type Site, type SiteFlow } from "./site";

const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline", "Circle"] as const;
const RINGS = ["Polyline", "LwPolyline", "Polygon", "Circle"] as const;
const REACH = 12;
const [CUT, FILL, BASE] = ["#f5a524", "#5fb3ff", "#4cc9f0"];
const n2 = (v: number) => formatNumber(v, 2);
const cube = (v: number) => withUnit("volume", v, 1);

/** Projedeki kazı; 0.2'nin ayrı ekranlarının ayarı ilk komutta aşamalara geçer. */
export const digNow = (site: Site): DigSettings => whole(site.modules().dig ?? digOf(site.modules().pit, site.modules().grading) ?? undefined);
/** Kotu eksik alan hesaba girmez. */
const ready = (a: DigArea) => levelsOf(a).some((z) => z !== null) && a.steps.every((p) => p.level !== null);
export function sound(s: DigSettings): { settings: DigSettings; rows: number[][] } {
  const rows = s.stages.map((q) => q.areas.flatMap((a, i) => (ready(a) ? [i] : [])));
  return { settings: { ...s, stages: s.stages.map((q, i) => ({ ...q, areas: rows[i].map((k) => q.areas[k]) })) }, rows };
}
export const solveDig = (s: DigSettings, fast = false) => digJob<DigResult>({ do: "solve", settings: sound(s).settings, fast });
export const partIn = (s: DigSettings, r: DigResult | null, stage: number, at: number): DigPart | undefined => r?.stages[stage]?.parts[sound(s).rows[stage]?.indexOf(at) ?? -1];
export const change = (s: DigSettings, stage: number, at: number, by: Partial<DigArea> | ((a: DigArea) => Partial<DigArea>)): DigSettings =>
  ({ ...s, stages: s.stages.map((q, i) => (i !== stage ? q : { ...q, areas: q.areas.map((a, k) => (k !== at ? a : { ...a, ...(typeof by === "function" ? by(a) : by) })) })) });
export const withEdge = (a: DigArea, edge: number, by: Partial<DigEdge>): Partial<DigArea> => ({ edges: [...a.edges.filter((e) => e.edge !== edge), { ...(a.edges.find((e) => e.edge === edge) ?? { ...EDGE, edge }), ...by }].sort((x, y) => x.edge - y.edge) });

export async function start(site: Site): Promise<DigSettings> {
  const s = await site.terrain();
  if (s.ground.kind === "none") throw t("flNoSurface");
  return digNow(site);
}
/** Çalışılan aşama: son kullanılan, yoksa geri dolgu olmayan ilki. */
export const stageOf = (s: DigSettings, site: Site) => {
  const i = Number(site.last.digStage ?? 0);
  return s.stages[i] && !s.stages[i].backfill ? i : Math.max(0, s.stages.findIndex((q) => !q.backfill));
};
/** Şev ucu, taban ve tarama. */
export function drawn(r: DigResult | null): Sketch {
  const out: Sketch = { shapes: [], marks: [] };
  r?.stages.forEach((q) => q.parts.forEach((p) => {
    for (const l of p.hatch) out.shapes.push({ points: l, color: CUT, width: 0.7 });
    for (const l of p.hatchFill) out.shapes.push({ points: l, color: FILL, width: 0.7 });
    for (const l of p.mouth) out.shapes.push({ points: l, color: CUT, width: 1.4 });
    if (p.base.length) out.shapes.push({ points: p.base, closed: true, color: BASE, width: 1.6 });
  }));
  return out;
}
/** en alçak – en yüksek proje kotu */
const levelText = (a: DigArea) => {
  const l = levelsOf(a).filter((z) => z !== null);
  const [low, high] = [Math.min(...l), Math.max(...l)];
  return !l.length ? "–" : high - low < 0.005 ? n2(low) : `${n2(low)} – ${n2(high)}`;
};
export const digHead = () => [t("digArea"), t("digBottom"), t("digBaseArea"), t("digTopArea"), t("digDepth"), t("digCutM3"), t("digFillM3")];
type DigRow = { cells: (string | number | null)[]; at?: { stage: number; at: number } };
/** Kübaj cetvelinin satırları: aşamalar, alanları, kesişen ortak yer ve yapı. */
export const digRows = (s: DigSettings, r: DigResult): DigRow[] => s.stages.flatMap((q, i): DigRow[] => {
  const g = r.stages[i];
  return [
    { cells: [`${i + 1}. ${q.name}`, null, null, null, null, null, null] },
    ...q.areas.map((a, n): DigRow => {
      const p = partIn(s, r, i, n);
      return { at: { stage: i, at: n }, cells: [a.name, levelText(a), ...(p ? [p.baseArea, p.topArea, `${n2(p.depth[0])} – ${n2(p.depth[1])}`, p.cut, p.fill] : [null, null, null, null, null])] };
    }),
    ...(Math.abs(g.common) > 0.05 ? [{ cells: [t("digCommonRow"), null, null, null, null, -g.common, null] }] : []),
    ...(g.structure > 0 ? [{ cells: [t("digStructure"), null, null, null, null, null, -g.structure] }] : []),
    { cells: [t("digStageTotal", String(i + 1)), null, null, null, null, g.cut, g.fill] },
  ];
});
/** Çizime yazılan plan: katman, toplamlar ve cetvel. */
export const sheetOf = (s: DigSettings, r: DigResult) => ({
  layer: t("digLayer"), lines: [`${t("spaceCut")} ${cube(amounts(r)[0])}`, `${t("spaceFill")} ${cube(amounts(r)[1])}`],
  table: [digHead(), ...digRows(s, r).map((q) => q.cells.map((v) => (v === null ? "" : typeof v === "number" ? formatNumber(v, 1) : v)))],
});
const amounts = (r: DigResult) => r.stages.reduce((a, q): P2 => [a[0] + q.cut, a[1] + q.fill], [0, 0] as P2);
const sum = (r: DigResult) => t("flDigSum", cube(amounts(r)[0]), cube(amounts(r)[1]));

/** Değer yazılırken de yenilenen önizleme: son ayar arkada çözülür. */
export function trial(io: Io) {
  let [r, tip] = [null as DigResult | null, null as P2 | null];
  io.draw((p) => {
    const s = drawn(r);
    const at = p ?? tip;
    if (r && at) s.marks.push({ at, color: "#e8eaed", label: sum(r), plain: true, down: -22 });
    return s;
  });
  const ask = latest((s: DigSettings) => solveDig(s, true), (v) => ((r = v), io.repaint()));
  return (s: DigSettings, at: P2) => ((tip = at), ask(s));
}
async function finish(io: Io, site: Site, s: DigSettings, stage: number, at: number) {
  site.set("dig", s);
  site.last.digStage = stage;
  const r = await io.wait(solveDig(s));
  const p = partIn(s, r, stage, at);
  io.log(p ? t("flDigDone", s.stages[stage].areas[at].name, cube(p.cut), cube(p.fill)) : t("flDigNoLevel", s.stages[stage].areas[at].name));
  if (p?.over.length) io.log(t("flDigOver", n2(Math.max(...p.over.map((o) => o.distance)))), true);
  site.show({ kind: "dig", stage, at });
}

/** Çizgilerden yeni alanlar ve hatlar; köşe kotu çizgide varsa ondandır. */
export async function taken(ids: readonly number[], s: DigSettings, stage: number): Promise<{ s: DigSettings; at: number[]; other: number }> {
  const q = await digJob<{ areas: Partial<DigArea>[]; other: number }>({ do: "objects", ids });
  const list = s.stages[stage].areas;
  const key = (a: Partial<DigArea>) => JSON.stringify(((a.kind === "line" ? a.path : a.ring) ?? []).map((p) => [p[0], p[1]]));
  const old = list.map((a) => JSON.stringify(cornersOf(a)));
  const areas = [...list];
  const at = q.areas.map((a) => {
    const had = old.indexOf(key(a));
    if (had >= 0) return had;
    const line = a.kind === "line";
    const n = areas.filter((b) => isRun(b) === line).length + 1;
    areas.push({ ...AREA, gap: 0, slope: 1, ...a, level: null, path: (a.path ?? []).map(([x, y]) => [x, y, 0]), widths: line ? [3.5, 3.5] : null, width: line ? 7 : 0, name: t(line ? "digLineN" : "digAreaN", String(n)) });
    return areas.length - 1;
  });
  return { s: { ...s, stages: s.stages.map((g, i) => (i === stage ? { ...g, areas } : g)) }, at, other: q.other };
}

/** İçine tıklanan kapalı çizgiler ve üstüne tıklanan çizgiler; yeniden tıklanan bırakılır. */
async function pointed(io: Io, site: Site): Promise<number[]> {
  let ids: number[] = [];
  for (;;) {
    const a = await io.point(t("flDigInside"), { free: true });
    if (!a || chose(a)) return ids;
    const near = await editPick(a.p[0], a.p[1], REACH * site.pixel(), site.visible());
    // alanın içindeki nokta ve yazı çizgi değildir
    const on = near !== null && (LINES as readonly string[]).includes((await editInfo([near])).single?.kind ?? "");
    const id = on ? near : await editAround(a.p[0], a.p[1]);
    if (id === null) io.log(t("digNoLine"), true);
    else {
      ids = ids.includes(id) ? ids.filter((v) => v !== id) : [...ids, id];
      io.flash(ids);
    }
  }
}
const digBy = (inside: boolean): SiteFlow => async (io, site) => {
  let s = await start(site);
  let stage = stageOf(s, site);
  const free = s.stages.filter((q) => !q.backfill).length > 1;
  let ids: number[];
  for (;;) {
    if (inside) {
      ids = await pointed(io, site);
      break;
    }
    const got = await io.objects(t("flDigPick"), { kinds: LINES, options: free ? [{ id: "stage", label: t("flStage", s.stages[stage].name) }] : [] });
    if (!got.option) {
      ids = got.ids;
      break;
    }
    stage = Number(await io.choice(t("flStagePick"), s.stages.flatMap((q, i) => (q.backfill ? [] : [{ id: String(i), label: q.name }])), String(stage)));
  }
  if (!ids.length) throw t("flNothing");
  const got = await io.wait(taken(ids, s, stage));
  if (got.other) io.log(t("digOther", String(got.other)));
  if (!got.at.length) throw t("digNoLine");
  s = got.s;
  const at = got.at;
  const tip = cornersOf(s.stages[stage].areas[at[0]])[0];
  const show = trial(io);
  const all = (from: DigSettings, by: (a: DigArea) => Partial<DigArea>) => at.reduce((x, k) => change(x, stage, k, by), from);
  const own = at.every((k) => s.stages[stage].areas[k].levels.some((z) => z !== null));
  if (own) show(s, tip);
  // taban kotu
  const flat = (z: number) => (a: DigArea): Partial<DigArea> => ({ level: z, levels: cornersOf(a).map(() => z) });
  const depth = async (v: number) => {
    let next = s;
    for (const k of at) {
      const points = cornersOf(next.stages[stage].areas[k]);
      const ground = await digJob<(number | null)[]>({ do: "heights", points, surface: next.surface });
      next = change(next, stage, k, { level: null, levels: ground.map((z) => (z === null ? null : Math.round((z - v) * 1000) / 1000)) });
    }
    return next;
  };
  const last = typeof site.last.digLevel === "number" ? site.last.digLevel : null;
  for (;;) {
    const v = await io.number(t("flBaseLevel"), own ? null : last, {
      measure: "level", digits: 2, live: (v) => v !== null && show(all(s, flat(v)), tip),
      options: [...(own ? [{ id: "own", label: t("flOwnLevels") }] : []), { id: "corners", label: t("flCornerLevels") }, { id: "depth", label: t("flDepth") }],
    });
    const way = optionIn(v);
    if (typeof v === "number") {
      s = all(s, flat(v));
      site.last.digLevel = v;
    } else if (way === "depth") {
      const d = await io.number(t("flDepth"), Number(site.last.digDepth ?? 2), { digits: 2 });
      if (typeof d !== "number") continue;
      site.last.digDepth = d;
      s = await depth(d);
    } else if (way === "corners") {
      for (const k of at) s = await cornerByCorner(io, s, stage, k, show);
    } else if (!own) {
      io.log(t("flGiveLevel"), true);
      continue;
    }
    break;
  }
  show(s, tip);
  // şev
  const slope = await io.number(t("flSlope"), Number(site.last.digSlope ?? 1), {
    digits: 2, live: (v) => v !== null && v >= 0 && show(all(s, () => ({ slope: v, fillSlope: v })), tip), options: [{ id: "steep", label: t("flSteep") }, { id: "bench", label: t("c_digBench") }],
  });
  if (typeof slope === "number") {
    if (slope < 0) throw t("error_invalid");
    site.last.digSlope = slope;
    s = all(s, () => ({ slope, fillSlope: slope }));
  } else if (optionIn(slope) === "steep") s = all(s, () => ({ slope: 0, fillSlope: 0 }));
  else if (optionIn(slope) === "bench") {
    const by = await bench(io, site);
    s = all(s, (a) => ({ ...withShape(true, { ...shapeOf(a, true), ...by }), ...withShape(false, { ...shapeOf(a, false), ...by }), rules: a.rules }));
  }
  await finish(io, site, s, stage, at[0]);
};
const dig = digBy(false);
/** Palyenin yüksekliği, genişliği ve eğimi. */
async function bench(io: Io, site: Site) {
  const slope = await io.number(t("flSlope"), Number(site.last.digSlope ?? 1), { digits: 2 });
  const h = await io.number(t("flBenchHeight"), Number(site.last.benchHeight ?? 5), { digits: 2 });
  const w = await io.number(t("flBenchWidth"), Number(site.last.benchWidth ?? 3), { digits: 2 });
  if (typeof slope !== "number" || typeof h !== "number" || typeof w !== "number" || slope < 0 || h < 0 || w < 0) throw t("error_invalid");
  Object.assign(site.last, { digSlope: slope, benchHeight: h, benchWidth: w });
  return { slope, benchHeight: h, benchWidth: w, benchGrade: 0, rows: [] };
}
/** Köşelerin kotu sırayla sorulur; boş Enter köşeyi komşularına bırakır. */
async function cornerByCorner(io: Io, s: DigSettings, stage: number, k: number, show: (s: DigSettings, at: P2) => void): Promise<DigSettings> {
  const a = s.stages[stage].areas[k];
  const points = cornersOf(a);
  const levels = points.map((_, i) => a.levels[i] ?? null);
  for (let i = 0; i < points.length; i++) {
    io.flash([]);
    const v = await io.number(t("flCornerLevel", String(i + 1)), levels[i] ?? (i ? levels[i - 1] : null), { measure: "level", digits: 2, mark: points[i], options: [{ id: "done", label: t("flDone") }] });
    if (optionIn(v)) break;
    if (typeof v === "number") levels[i] = v;
    s = change(s, stage, k, { level: null, levels: [...levels] });
    show(s, points[i]);
  }
  if (!levels.some((z) => z !== null)) throw t("flGiveLevel");
  return s;
}

interface Hit { stage: number; at: number; corner: number; edge: number; gap: number; p: P2 }
const gapTo = (p: P2, a: P2, b: P2): [gap: number, along: number] => {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const k = Math.min(1, Math.max(0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return [Math.hypot(a[0] + dx * k - p[0], a[1] + dy * k - p[1]), k];
};
/** Yerin yanındaki kazı köşesi ya da kenarı; `inside`: alanın içi de olur. */
export function digAt(s: DigSettings, p: P2, reach: number, want: "corner" | "edge" | "area"): Hit | null {
  let best: Hit | null = null;
  s.stages.forEach((q, stage) => q.areas.forEach((a, at) => {
    const l = cornersOf(a);
    l.forEach((v, i) => {
      if (want === "corner") {
        const gap = Math.hypot(v[0] - p[0], v[1] - p[1]);
        if (gap <= Math.min(reach, best?.gap ?? Infinity)) best = { stage, at, corner: i, edge: -1, gap, p: v };
        return;
      }
      if (i === l.length - 1 && isRun(a)) return;
      const [gap] = gapTo(p, v, l[(i + 1) % l.length]);
      if (gap <= Math.min(reach, best?.gap ?? Infinity)) best = { stage, at, corner: -1, edge: i, gap, p };
    });
  }));
  if (best || want !== "area") return best;
  for (let stage = s.stages.length - 1; stage >= 0; stage--) {
    const flat = s.stages[stage].areas.filter((a) => !isRun(a));
    const hit = shapeAt(flat, p);
    if (hit) return { stage, at: s.stages[stage].areas.indexOf(hit), corner: -1, edge: -1, gap: 0, p };
  }
  return null;
}
const edgeOf = (s: DigSettings, h: Hit): [P2, P2] => {
  const l = cornersOf(s.stages[h.stage].areas[h.at]);
  return [l[h.edge], l[(h.edge + 1) % l.length]];
};
const hot = (s: DigSettings, h: Hit): Sketch => h.corner >= 0 ? { shapes: [], marks: [{ at: h.p, color: CUT, hot: true }] }
  : h.edge >= 0 ? { shapes: [{ points: edgeOf(s, h), color: CUT, width: 4 }], marks: [] } : { shapes: [{ points: cornersOf(s.stages[h.stage].areas[h.at]), closed: true, color: CUT, width: 3 }], marks: [] };
export const none = (s: DigSettings) => !s.stages.some((q) => q.areas.length);

/** Köşe, kenar ya da alan gösterilir; bitirilene kadar yinelenir. */
const onPart = (want: "corner" | "edge" | "area", text: () => string, f: (io: Io, site: Site, s: DigSettings, h: Hit, option: string) => Promise<DigSettings | null>, options: (site: Site) => FlowOption[] = () => [], once = false): SiteFlow => async (io, site) => {
  let s = await start(site);
  if (none(s)) throw t("flNoDig");
  const rounds = new Rounds<DigSettings>();
  // seçili alan varken alan sorulmaz
  const now = site.thing();
  let given: Hit | null = want === "area" && now?.kind === "dig" && s.stages[now.stage]?.areas[now.at] ? { stage: now.stage, at: now.at, corner: -1, edge: -1, gap: 0, p: cornersOf(s.stages[now.stage].areas[now.at])[0] } : null;
  if (want === "area" && !given && s.stages.flatMap((q) => q.areas).length === 1) {
    const stage = s.stages.findIndex((q) => q.areas.length);
    given = { stage, at: 0, corner: -1, edge: -1, gap: 0, p: cornersOf(s.stages[stage].areas[0])[0] };
  }
  for (;;) {
    let h: Hit | null = given;
    if (!h) {
      follow(io, async (p) => digAt(s, p, REACH * site.pixel(), want), (v) => hot(s, v));
      const click = site.at;
      site.at = null;
      const a = click ? { p: click, z: null } : await io.point(text(), { free: true, options: [...options(site), ...(rounds.some ? [{ id: "undo", label: t("option_undo") }] : [])] });
      if (!a) return;
      if (chose(a)) {
        if (a.option === "undo") site.set("dig", (s = rounds.pop()!));
        else {
          const next = await f(io, site, s, { stage: stageOf(s, site), at: 0, corner: -1, edge: -1, gap: 0, p: [0, 0] }, a.option);
          if (next && next !== s) rounds.push(s), site.set("dig", (s = next));
        }
        continue;
      }
      h = digAt(s, a.p, REACH * site.pixel(), want);
      if (!h) {
        io.log(t("digNothingHere"), true);
        continue;
      }
      h = { ...h, p: want === "edge" ? a.p : h.p };
    }
    const mark = hot(s, h);
    io.draw(() => mark);
    const next = await f(io, site, s, h, "");
    if (next && next !== s) {
      rounds.push(s);
      s = next;
      await finish(io, site, s, h.stage, h.at);
    }
    if (given || once) return;
  }
};
/** Kenarın ucundan ölçülen yer. */
const alongEdge = (s: DigSettings, h: Hit) => {
  const [a, b] = edgeOf(s, h);
  return gapTo(h.p, a, b)[1];
};
export const pickedRings = async (io: Io, text: string) => {
  const { ids } = await io.objects(text, { kinds: RINGS });
  const rings = ids.length ? await surfaceJob<P2[][]>({ do: "rings", ids }) : [];
  if (!rings.length) throw t("digNoRing");
  return rings;
};

export const DIG_FLOWS: Record<string, SiteFlow> = {
  dig,
  digPick: digBy(true),
  digCorners: onPart("corner", () => t("flCornerPick"), async (io, _site, s, h) => {
    const a = s.stages[h.stage].areas[h.at];
    const now = levelsOf(a)[h.corner];
    const show = trial(io);
    const put = (v: number) => change(s, h.stage, h.at, { levels: cornersOf(a).map((_, i) => (i === h.corner ? v : a.levels[i] ?? (a.levels.some((z) => z !== null) ? null : a.level))) });
    const v = await io.number(t("flCornerLevel", String(h.corner + 1)), now, { measure: "level", digits: 2, live: (v) => v !== null && show(put(v), h.p), options: [{ id: "free", label: t("flFromNext") }] });
    if (typeof v === "number") return put(v);
    if (optionIn(v)) return change(s, h.stage, h.at, { levels: cornersOf(a).map((_, i) => (i === h.corner ? null : (a.levels[i] ?? null))) });
    return null;
  }),
  digTrench: async (io, site) => {
    const s = await start(site);
    const stage = stageOf(s, site);
    const { ids } = await io.objects(t("flTrenchPick"), { kinds: LINES });
    if (!ids.length) throw t("flNothing");
    const ask = async (text: string, key: string, v: number) => {
      const x = await io.number(text, Number(site.last[key] ?? v), { digits: 2 });
      if (typeof x !== "number" || x < 0) throw t("error_invalid");
      return (site.last[key] = x);
    };
    const depth = await ask(t("digDepthM"), "trenchDepth", 2);
    const width = await ask(t("digWidth"), "trenchWidth", 1);
    const slope = await ask(t("flSlope"), "trenchSlope", 0);
    const q = await io.wait(digJob<{ areas: Partial<DigArea>[]; unknown: number }>({ do: "trench", ids, depth, width, slope, surface: s.surface }));
    if (q.unknown) io.log(t("digTrenchUnknown", String(q.unknown)), true);
    const had = s.stages[stage].areas;
    if (!q.areas.length) throw t("digNoLine");
    const areas = [...had, ...q.areas.map((a, i): DigArea => ({ ...AREA, gap: 0, ...a, name: t("digTrenchN", String(had.filter((o) => o.kind === "trench").length + i + 1)) }))];
    await finish(io, site, { ...s, stages: s.stages.map((g, i) => (i === stage ? { ...g, areas } : g)) }, stage, had.length);
  },
  digParcel: async (io, site) => {
    const s = await start(site);
    const [ring] = await pickedRings(io, t("flParcelPick"));
    const next = { ...s, parcel: { name: "", ring } };
    site.set("dig", next);
    const over = none(s) ? [] : (await io.wait(solveDig(next))).stages.flatMap((q) => q.parts.flatMap((p) => p.over.map((o) => o.distance)));
    io.log(over.length ? t("flDigOver", n2(Math.max(...over))) : t("flParcelDone"), !!over.length);
  },
  digMove: onPart("area", () => t("flAreaPick"), async (io, _site, s, h) => {
    const a = s.stages[h.stage].areas[h.at];
    const from = await io.point(t("flBase"));
    if (!from || chose(from)) return null;
    io.draw((p) => (p ? { shapes: [{ points: cornersOf(a).map(([x, y]): P2 => [x + p[0] - from.p[0], y + p[1] - from.p[1]]), closed: !isRun(a), color: BASE, dashed: true, width: 1.6 }], marks: [] } : { shapes: [], marks: [] }));
    const to = await io.point(t("flPointTo"), { from: from.p });
    if (!to || chose(to)) return null;
    const by: P2 = [to.p[0] - from.p[0], to.p[1] - from.p[1]];
    const move = (l: P2[]) => l.map(([x, y]): P2 => [x + by[0], y + by[1]]);
    return change(s, h.stage, h.at, { ring: move(a.ring), path: a.path.map(([x, y, z]) => [x + by[0], y + by[1], z]), steps: a.steps.map((q) => ({ ...q, ring: move(q.ring) })) });
  }, undefined, true),
  digRaise: onPart("area", () => t("flAreaPick"), async (io, site, s, h, option) => {
    const show = trial(io);
    const put = (v: number, to = false): DigSettings => {
      const by = (a: DigArea) => (to ? { level: v, levels: cornersOf(a).map(() => v) } : relevel(a, (z) => z + v));
      return option ? { ...s, stages: s.stages.map((q, i) => (i === h.stage ? { ...q, areas: q.areas.map((a) => ({ ...a, ...by(a) })) } : q)) } : change(s, h.stage, h.at, by);
    };
    const v = await io.number(t("flRaiseBy"), Number(site.last.digRaise ?? 0) || null, { digits: 2, live: (v) => v !== null && show(put(v), h.p), options: [{ id: "to", label: t("flToLevel") }] });
    if (typeof v === "number") return (site.last.digRaise = v), put(v);
    if (!optionIn(v)) return null;
    const z = await io.number(t("flBaseLevel"), levelsOf(s.stages[h.stage].areas[h.at])[0], { measure: "level", digits: 2, live: (v) => v !== null && show(put(v, true), h.p) });
    return typeof z === "number" ? put(z, true) : null;
  }, () => [{ id: "all", label: t("option_all") }]),
  digBalance: async (io, site) => {
    const s = await start(site);
    const q = sound(s).settings;
    const stage = q.stages.findIndex((g) => g.areas.some((a) => a.kind === "platform" || a.kind === "line"));
    if (stage < 0) throw t("error_dig_no_pad");
    const { by } = await io.wait(digJob<{ by: number }>({ do: "balance", settings: q, stage }));
    const next = { ...s, stages: s.stages.map((g, i) => (i === stage ? { ...g, areas: g.areas.map((a) => (a.kind === "platform" || a.kind === "line" ? { ...a, ...relevel(a, (z) => z + by) } : a)) } : g)) };
    const r = await io.wait(solveDig(next));
    const sketch = drawn(r);
    io.draw(() => sketch);
    if ((await io.choice(t("flBalance", formatNumber(by, 3), sum(r)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes")) !== "yes") return;
    site.set("dig", next);
    io.log(t("digBalanced", formatNumber(by, 3)));
  },
  digSlope: onPart("area", () => t("flAreaPick"), async (io, site, s, h) => {
    const a = s.stages[h.stage].areas[h.at];
    const show = trial(io);
    const put = (slope: number) => change(s, h.stage, h.at, { ...withShape(true, { ...shapeOf(a, true), slope }), ...withShape(false, { ...shapeOf(a, false), slope }), rules: a.rules });
    const v = await io.number(t("flSlope"), a.slope, { digits: 2, live: (v) => v !== null && v >= 0 && show(put(v), h.p), options: [{ id: "steep", label: t("flSteep") }, { id: "bench", label: t("c_digBench") }] });
    if (typeof v === "number" && v >= 0) return (site.last.digSlope = v), put(v);
    if (optionIn(v) === "steep") return put(0);
    if (optionIn(v) !== "bench") return null;
    const by = await bench(io, site);
    return change(s, h.stage, h.at, { ...withShape(true, by), ...withShape(false, by) });
  }),
  digBench: onPart("area", () => t("flAreaPick"), async (io, site, s, h) => {
    const by = await bench(io, site);
    return change(s, h.stage, h.at, { ...withShape(true, by), ...withShape(false, by) });
  }),
  digEdge: onPart("edge", () => t("flEdgePick"), async (io, site, s, h) => {
    const a = s.stages[h.stage].areas[h.at];
    if (isRun(a)) throw t("flNoRunEdge");
    const show = trial(io);
    const put = (by: Partial<DigEdge>) => change(s, h.stage, h.at, (x) => withEdge(x, h.edge, by));
    const v = await io.number(t("flSlope"), a.edges.find((e) => e.edge === h.edge)?.slope ?? a.slope, { digits: 2, live: (v) => v !== null && v >= 0 && show(put({ slope: v, vertical: false, shored: false }), h.p), options: [{ id: "steep", label: t("flSteep") }, { id: "bench", label: t("c_digBench") }, { id: "same", label: t("flSameAsArea") }] });
    if (typeof v === "number" && v >= 0) return put({ slope: v, vertical: false, shored: false });
    if (optionIn(v) === "steep") return put({ vertical: true });
    if (optionIn(v) === "same") return change(s, h.stage, h.at, { edges: a.edges.filter((e) => e.edge !== h.edge) });
    if (optionIn(v) !== "bench") return null;
    const by = await bench(io, site);
    return put({ slope: by.slope, benchHeight: by.benchHeight, benchWidth: by.benchWidth, vertical: false, shored: false });
  }),
  digShored: onPart("edge", () => t("flShorePick"), async (io, site, s, h, option) => {
    if (option) {
      site.last.shore = await io.choice(t("ruleKind"), [{ id: "vertical", label: t("flSteep") }, { id: "shored", label: t("flShored") }], String(site.last.shore ?? "vertical"));
      return null;
    }
    const a = s.stages[h.stage].areas[h.at];
    if (isRun(a)) throw t("flNoRunEdge");
    const key = site.last.shore === "shored" ? "shored" : "vertical";
    // yeniden tıklanan kenar eski haline döner
    const on = !a.edges.find((e) => e.edge === h.edge)?.[key];
    return change(s, h.stage, h.at, (x) => withEdge(x, h.edge, { shored: false, vertical: false, [key]: on }));
  }, (site) => [{ id: "kind", label: t("flKind", t(site.last.shore === "shored" ? "flShored" : "flSteep")) }]),
  digRamp: onPart("edge", () => t("flRampPick"), async (io, site, s, h) => {
    const a = s.stages[h.stage].areas[h.at];
    if (isRun(a)) throw t("flNoRunEdge");
    const ask = async (text: string, key: string, v: number, min: number, max: number) => {
      const x = await io.number(text, Number(site.last[key] ?? v), { digits: 2 });
      if (typeof x !== "number" || x < min || x > max) throw t("error_invalid");
      return (site.last[key] = x);
    };
    const width = await ask(t("digWidth"), "rampWidth", 4, 0.5, 100);
    const grade = await ask(t("flRampGrade"), "rampGrade", 15, 0.1, 100);
    return change(s, h.stage, h.at, { ramps: [...a.ramps.filter((r) => r.edge !== h.edge), { edge: h.edge, at: alongEdge(s, h), width, grade, turn: 0 }] });
  }),
  digStep: async (io, site) => {
    const s = await start(site);
    if (none(s)) throw t("flNoDig");
    const [ring] = await pickedRings(io, t("flStepPick"));
    const h = digAt(s, [ring.reduce((a, p) => a + p[0], 0) / ring.length, ring.reduce((a, p) => a + p[1], 0) / ring.length], 0, "area");
    if (!h) throw t("flStepOutside");
    const show = trial(io);
    const a = s.stages[h.stage].areas[h.at];
    const put = (level: number) => change(s, h.stage, h.at, { steps: [...a.steps, { ring, level }] });
    const z = await io.number(t("flBaseLevel"), levelsOf(a)[0], { measure: "level", digits: 2, live: (v) => v !== null && show(put(v), ring[0]) });
    if (typeof z !== "number") throw t("flGiveLevel");
    await finish(io, site, put(z), h.stage, h.at);
  },
  digStages: async (io, site) => {
    const s = digNow(site);
    const now = stageOf(s, site);
    const what = await io.choice(t("flStage", s.stages[now].name), [{ id: "new", label: t("flStageNew") }, ...(s.stages.length > 1 ? [{ id: "use", label: t("flStageUse") }, { id: "drop", label: t("flStageDrop") }] : []), { id: "name", label: t("flStageName") }, { id: "table", label: t("flTable") }], "new");
    if (what === "table") return site.window("digStages");
    const pick = () => io.choice(t("flStagePick"), s.stages.map((q, i) => ({ id: String(i), label: `${i + 1} ${q.name}` })), String(now)).then(Number);
    if (what === "new") {
      const name = await io.text(t("ruleName"), t("digStageN", String(s.stages.length + 1)));
      // geri dolgu sonda kalır
      const end = s.stages.findIndex((q) => q.backfill);
      const at = end < 0 ? s.stages.length : end;
      site.set("dig", { ...s, stages: s.stages.toSpliced(at, 0, stage(name)) });
      site.last.digStage = at;
      io.log(t("flStageMade", name));
    } else if (what === "use") {
      site.last.digStage = await pick();
      io.log(t("flStage", s.stages[Number(site.last.digStage)].name));
    } else if (what === "name") {
      const name = await io.text(t("ruleName"), s.stages[now].name);
      site.set("dig", { ...s, stages: s.stages.map((q, i) => (i === now ? { ...q, name } : q)) });
    } else {
      const i = await pick();
      site.set("dig", { ...s, stages: s.stages.filter((_, k) => k !== i) });
      site.last.digStage = 0;
      site.show(null);
      io.log(t("flDeleted", s.stages[i].name));
    }
  },
  digBackfill: async (io, site) => {
    const s = await start(site);
    if (none(s)) throw t("flNoDig");
    const next = s.stages.some((q) => q.backfill) ? s : { ...s, stages: [...s.stages, stage(t("digBackfillName"), true)] };
    if (next !== s) site.set("dig", next);
    const r = await io.wait(solveDig(next));
    io.log(t("flBackfill", cube(r.stages[next.stages.findIndex((q) => q.backfill)].fill)));
  },
  digCommon: async (io, site) => {
    const s = await start(site);
    if (none(s)) throw t("flNoDig");
    const r = await io.wait(solveDig(s));
    r.stages.forEach((q, i) => io.log(t("flCommon", s.stages[i].name, cube(q.common))));
  },
  digInterim: async (io, site) => {
    const s = await start(site);
    if (none(s)) throw t("flNoDig");
    const list = ((await site.terrain()).surfaces ?? []).map((x) => ({ id: String(x.id), label: x.name }));
    if (!list.length) throw t("flNoSurface");
    const measured = Number(await io.choice(t("digMeasured"), list, String(s.measured ?? list.at(-1)!.id)));
    const applied = await io.choice(t("digApplied"), [{ id: "", label: t("digAppliedNone") }, ...list], String(s.applied ?? ""));
    const next = { ...s, measured, applied: applied ? Number(applied) : null };
    const r = await io.wait(digJob<{ project: Interim; applied: Interim | null }>({ do: "interim", settings: sound(next).settings, stage: stageOf(s, site) }));
    site.set("dig", next);
    for (const [v, name] of [[r.project, "digByProject"], [r.applied, "digByApplied"]] as const) if (v) io.log(t("flInterim", t(name), cube(v.cutDone), cube(v.cutLeft), cube(v.cutOver)));
  },
  digSection: async (io, site) => {
    const s = await start(site);
    if (none(s)) throw t("flNoDig");
    const a = await io.point(t("askStart"));
    if (!a || chose(a)) throw t("flNothing");
    io.draw((p) => ({ shapes: p ? [{ points: [a.p, p], color: CUT, dashed: true, width: 1.4 }] : [], marks: [] }));
    const b = await io.point(t("flSectionEnd"), { from: a.p });
    if (!b || chose(b)) throw t("flNothing");
    site.set("dig", { ...s, section: [a.p, b.p] });
    site.window("digSection");
  },
};
export const digCount = (s: DigSettings) => formatCount(s.stages.reduce((n, q) => n + q.areas.length, 0));
