/** Kazının yol terasmanı, denetim, cetvel, taşıma ve tek alan komutları. */
import { formatNumber, t } from "../../i18n";
import { digJob, type DigArea, type DigResult, type DigSettings, type P2, type RoadBench } from "../api";
import { edgeWay, facing, gradingOf } from "../DigPanel";
import { cornersOf, isRun, levelsOf } from "../DigParts";
import { chose, optionIn, type Io } from "../flow";
import { GRADING_DEFAULTS } from "../GradingView";
import { pitDefaults } from "../PitView";
import type { Result } from "../ResultPanel";
import { withUnit } from "../units";
import { middle } from "../Workspace";
import { change, digHead, digNow, digRows, none, partIn, solveDig, stageOf, start, withEdge } from "./dig";
import { current, roadName } from "./road";
import { range } from "./roadjobs";
import type { Site, SiteFlow } from "./site";
import { tour, type Stop } from "./tour";

const BENCH: RoadBench = { road: null, from: null, to: null, width: null, depth: null, cut: 1, fill: 1.5 };
const RINGS = ["Polyline", "LwPolyline", "Polygon", "Circle"] as const;
const [BAD, CARE] = ["#ff5c5c", "#f5a524"];
const n2 = (v: number) => formatNumber(v, 2);
const cube = (v: number) => withUnit("volume", v, 1);

/** Yolun bir bölümü kazı aşamasında terasman olur. */
const road: SiteFlow = async (io, site) => {
  const s = await start(site);
  const { own } = await current(io, site);
  const stage = stageOf(s, site);
  const list = s.stages[stage].roads;
  const mine = list.flatMap((q, i) => (q.road === own.id ? [{ q, i }] : []));
  const base = own.road.start ?? 0;
  const line = site.road();
  const end = line?.stations.at(-1) ?? base;
  const a = await range(io, site, own.road, mine.map(({ q }) => ({ s0: q.from ?? base, s1: q.to ?? end, label: q.width === null ? t("digFromSection") : `${n2(q.width)} m` })));
  if (!a || "option" in a) return;
  const put = async (roads: RoadBench[]) => {
    const next = { ...s, stages: s.stages.map((q, i) => (i === stage ? { ...q, roads } : q)) };
    site.set("dig", next);
    const r = await io.wait(solveDig(next));
    io.log(t("flDigDone", `${roadName(own)} ${s.stages[stage].name}`, cube(r.stages[stage].cut), cube(r.stages[stage].fill)));
  };
  if ("drop" in a) return put(list.filter((_, i) => i !== mine[a.drop].i));
  const was = mine[a.at]?.q ?? BENCH;
  const auto = [{ id: "auto", label: t("digFromSection") }];
  const ask = async (label: string, v: number | null, options = auto) => {
    const q = await io.number(label, v, { digits: 2, options });
    if (typeof q === "number" && q < 0) throw t("error_invalid");
    return typeof q === "number" ? q : optionIn(q) ? null : v;
  };
  const width = await ask(t("digWidth"), was.width);
  const depth = await ask(t("digPavement"), was.depth);
  const cut = (await ask(t("digSlopeRatio"), was.cut, [])) ?? was.cut;
  const fill = (await ask(t("digFillRatio"), was.fill, [])) ?? was.fill;
  const next: RoadBench = { road: own.id, from: a.s0 <= base ? null : a.s0, to: a.s1 >= end - 0.001 ? null : a.s1, width, depth, cut, fill };
  await put(a.at < 0 ? [...list, next] : list.with(mine[a.at].i, next));
};

interface Problem extends Stop { bad: boolean; stage: number; area: number }
/** Kazının sorunları: kotsuz ve iki kez alınmış alan, kesilen şev, dik yer, parsel aşımı. */
function problemsOf(site: Site, s: DigSettings, r: DigResult): Problem[] {
  const out: Problem[] = [];
  s.stages.forEach((q, stage) => q.areas.forEach((a, area) => {
    const p = partIn(s, r, stage, area);
    const ring = cornersOf(a);
    const shape = { points: ring, closed: !isRun(a), width: 1.6 };
    const centre = isRun(a) ? ring[Math.floor(ring.length / 2)] : middle(ring);
    const put = (bad: boolean, text: string, more: Partial<Problem> = {}) => out.push({ bad, stage, area, text, at: centre, color: bad ? BAD : CARE, shape: [{ ...shape, color: bad ? BAD : CARE }], ...more });
    const edge = (e: number): P2[] => [ring[e], ring[(e + 1) % ring.length]];
    const half = ([m, n]: P2[]): P2 => [(m[0] + n[0]) / 2, (m[1] + n[1]) / 2];
    if (!levelsOf(a).some((z) => z !== null) || a.steps.some((k) => k.level === null)) put(true, t("digMissing", a.name));
    if (q.areas.some((o, m) => m < area && !isRun(o) && !isRun(a) && JSON.stringify(o.ring) === JSON.stringify(a.ring))) put(false, t("digTwice", a.name));
    if (p?.clipped) put(false, t("digClipped", a.name));
    for (const [e, d] of p?.steep ?? []) put(false, t("digSteep", a.name, facing(edgeWay(a.ring, e)), n2(d)), { at: half(edge(e)), shape: [{ points: edge(e), color: CARE }] });
    for (const o of p?.over ?? []) put(true, o.from === null ? t("digOver", a.name, n2(o.distance)) : t("digOverEdge", a.name, facing(edgeWay(a.ring, o.from)), n2(o.distance)), {
      at: half(o.ends), shape: [{ points: o.ends, color: BAD }],
      ...(o.from === null ? {} : { fixes: [{ id: "shore", label: t("digMakeShored"), run: async () => site.set("dig", change(digNow(site), stage, area, (v: DigArea) => withEdge(v, o.from!, { shored: true }))) }] }),
    });
  }));
  return out.sort((x, y) => Number(y.bad) - Number(x.bad));
}
const check: SiteFlow = async (io, site) => {
  if (none(await start(site))) throw t("flNoDig");
  await tour(io, site, async () => {
    const s = digNow(site);
    return problemsOf(site, s, await solveDig(s));
  }, { clean: t("digNoProblem") });
};

const table: SiteFlow = async (io, site) => {
  const s = await start(site);
  if (none(s)) throw t("flNoDig");
  const r = await io.wait(solveDig(s));
  const rows = digRows(s, r);
  const [cut, fill] = r.stages.reduce((a, q) => [a[0] + q.cut, a[1] + q.fill], [0, 0]);
  const made: Result = {
    title: t("c_digTable"),
    rows: [[t("spaceCut"), cube(cut)], [t("spaceFill"), cube(fill)], [t(cut >= fill ? "digLeaves" : "digNeeds"), cube(Math.abs(cut - fill))]],
    notes: [...(s.soils.length ? s.soils.map((q, i) => {
      const v = r.stages.reduce((a, g) => a + (g.soils[i] ?? 0), 0);
      return `${q.name}: ${cube(v)} · ${t("digLoose")} ${cube(v * q.swell)}`;
    }) : []), ...problemsOf(site, s, r).slice(0, 3).map((p) => p.text)],
    table: { head: digHead(), digits: [null, null, 1, 1, null, 1, 1], rows: rows.map((q) => q.cells), at: (i) => { const a = rows[i].at; return a ? cornersOf(s.stages[a.stage].areas[a.at])[0] : null; } },
  };
  site.result(made);
};

const rings = async (io: Io, text: string, all: boolean) => {
  const a = await io.objects(text, { kinds: RINGS, options: all ? [{ id: "all", label: t("flAllPads") }] : [] });
  return a.ids.length ? (await digJob<{ areas: Partial<DigArea>[] }>({ do: "objects", ids: a.ids })).areas.filter((q) => q.kind !== "line" && q.ring?.length) : [];
};
/** Taşıma: platformlar çizimden seçilir, seçilmezse kazıdakiler alınır; kamyon kapısı gösterilir. */
const haul: SiteFlow = async (io, site) => {
  const s = await start(site);
  const old = { ...GRADING_DEFAULTS, ...site.modules().grading };
  const has = gradingOf(s, { ...old, pads: [] }).pads.length > 0 || old.pads.length > 0;
  const got = await rings(io, t("flHaulPick"), has);
  if (!got.length && !has) throw t("flNothing");
  let next = gradingOf(s, old);
  if (got.length) next = { ...next, pads: got.map((a, i) => {
    const z = (a.levels ?? []).filter((v): v is number => v !== null);
    return { name: a.name || t("gradePadName", i + 1), ring: a.ring!, z: z.length ? z.reduce((x, y) => x + y, 0) / z.length : null, fall: 0 };
  }) };
  const gate = await io.point(t("flHaulGate"), { free: true });
  if (gate && !chose(gate)) next = { ...next, gate: gate.p };
  site.set("grading", next);
  site.window("digHaul");
};
/** Tek alanın hacim ve kesit raporu. */
const one: SiteFlow = async (io, site) => {
  await start(site);
  const old = site.modules().pit;
  const [a] = await rings(io, t("flOnePick"), !!old?.foundation.ring.length);
  if (!a && !old?.foundation.ring.length) throw t("flNothing");
  const base = { ...pitDefaults(), ...old };
  const known = (a?.levels ?? []).filter((v): v is number => v !== null);
  const level = await io.number(t("flBaseLevel"), known.length ? Math.min(...known) : a ? null : base.level, { measure: "level", digits: 2, options: [{ id: "auto", label: t("flAuto") }] });
  const s = digNow(site);
  site.set("pit", { ...base, ...(a ? { foundation: { name: a.name || t("digAreaN", "1"), ring: a.ring! }, sections: [null, null] as [null, null] } : {}), level: typeof level === "number" ? level : null, parcel: s.parcel.ring.length ? s.parcel : base.parcel, soils: s.soils.length ? s.soils : base.soils });
  site.window("digOne");
};

export const DIG_JOBS: Record<string, SiteFlow> = { digRoad: road, digCheck: check, digTable: table, digHaul: haul, grading: haul, digOne: one, pit: one };
