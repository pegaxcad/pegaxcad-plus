/** Yol sekmesinin komutları: eksen, yatay ve düşey someler, kırmızı çizgi, bölme ve birleştirme. Hesap `pegax_calc`'tadır, yol `Settings::road`'dadır. */
import { formatCount, formatNumber, parseNumber, t } from "../../i18n";
import { ROAD_NUMBERS, roadBalance, roadJob, type NamedRoad, type P2, type Road, type RoadReport, type RoadSettings, type TerrainSettings } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, path, type FlowOption, type Io } from "../flow";
import { km } from "../RoadPanel";
import { Stations } from "../stations";
import { nearest } from "../TerrainPanel";
import { withUnit } from "../units";
import { placeChart } from "./section";
import { follow, latest, Rounds, type Site, type SiteFlow } from "./site";

export type Pi = RoadSettings["pis"][number];
export type Pvi = RoadSettings["pvis"][number];
const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline"] as const;
const REACH = 12;
const [AXIS, TANGENT, HOT] = ["#ef5350", "#7f8a96", "#f5a524"];
const n2 = (v: number) => formatNumber(v, 2);
export const plain = (x: number, y: number): Pi => ({ x, y, r: null, ls: null, ls2: null, r2: null, lm: null, la: null, e: null, e2: null });
/** Yeni yolun ayarı: bütün değerler el kitabının önerisi. */
const FRESH: RoadSettings = {
  ...(Object.fromEntries([...ROAD_NUMBERS, "station"].map((k) => [k, null])) as Record<(typeof ROAD_NUMBERS)[number] | "station", number | null>),
  pis: [], start: 0, equations: [], pvis: [], layers: [], laneChanges: [], class: "2", topo: "rolling", superelevation: true, widening: true, curveCorrection: false,
};

/** Bütün yollar, kimlik sırasıyla. */
export const roadsOf = (s: TerrainSettings): NamedRoad[] => [...(s.roads ?? []), ...(s.road?.pis.length ? [{ id: s.roadId ?? 0, name: s.roadName ?? "", road: s.road }] : [])].sort((a, b) => a.id - b.id);
export const withRoads = (s: TerrainSettings, list: NamedRoad[], id: number): TerrainSettings => {
  const now = list.find((r) => r.id === id);
  return { ...s, road: now?.road ?? null, roadId: id, roadName: now?.name ?? "", roads: list.filter((r) => r.id !== id) };
};
export const roadName = (r: { id: number; name: string }) => r.name || t("roadUnnamed", String(r.id + 1));
export const patchRoad = (s: TerrainSettings, id: number, by: Partial<RoadSettings>): TerrainSettings => withRoads(s, roadsOf(s).map((r) => (r.id === id ? { ...r, road: { ...r.road, ...by } } : r)), id);

/** Komutun yolu: tekse sorulmaz, birden çoksa son çalışılan varsayılandır. */
export async function current(io: Io, site: Site): Promise<{ s: TerrainSettings; own: NamedRoad }> {
  let s = await site.terrain();
  const list = roadsOf(s);
  if (!list.length) throw t("flNoRoad");
  let id = list.some((r) => r.id === s.roadId) ? s.roadId! : list[0].id;
  if (list.length > 1) id = Number(await io.choice(t("flRoadPick"), list.map((r) => ({ id: String(r.id), label: roadName(r) })), String(id)));
  s = withRoads(s, list, id);
  await io.wait(site.put(s));
  return { s, own: { ...list.find((r) => r.id === id)! } };
}

type Axis = { axis: P2[]; length: number; curves: { at: number; r: number; ls: number; mid: P2 }[] };
export const axisOf = (road: RoadSettings) => roadJob<Axis>({ do: "axis", road: { ...road, pvis: [], links: [], fixed: [] } });
function plan(a: Axis | null, pis: P2[], hot = -1): Sketch {
  return {
    shapes: [{ points: pis, color: TANGENT, width: 1, dashed: true }, ...(a ? [{ points: a.axis, color: AXIS, width: 2 }] : [])],
    marks: [...pis.map((at, i) => ({ at, color: i === hot ? HOT : TANGENT, hot: i === hot, ...(i && i < pis.length - 1 ? { label: `S${i}` } : {}) })),
      ...(a?.curves ?? []).filter((c) => hot < 0 || c.at === hot).map((c) => ({ at: c.mid, color: AXIS, label: `R ${formatNumber(c.r, 0)}`, plain: true }))],
  };
}
/** İmleç gezerken yenilenen eksen: aynı anda tek istek, sonuncusu çizilir. */
function live(io: Io) {
  let shown: { a: Axis | null; pis: P2[]; hot: number } | null = null;
  const ask = latest(async (q: { road: RoadSettings; hot: number }) => ({ a: await axisOf(q.road).catch(() => null), pis: q.road.pis.map((p): P2 => [p.x, p.y]), hot: q.hot }), (v) => ((shown = v), io.repaint()));
  let from = "";
  return {
    show(road: RoadSettings, hot = -1) {
      io.draw(() => (shown ? plan(shown.a, shown.pis, shown.hot) : { shapes: [], marks: [] }));
      ask({ road, hot });
    },
    /** `at`: imlecin yerindeki yol */
    move(road: (p: P2) => RoadSettings, hot = -1) {
      io.draw((p) => {
        const key = p ? `${p[0]} ${p[1]}` : "";
        if (p && key !== from) (from = key), ask({ road: road(p), hot });
        return shown ? plan(shown.a, shown.pis, shown.hot) : { shapes: [], marks: [] };
      });
    },
  };
}
export const said = (io: Io, name: string, r: RoadReport | null | undefined) => {
  if (!r) return;
  if (r.problems.length) io.log(t("flRoadProblem", name), true);
  else io.log(t("flRoadDone", name, withUnit("length", r.length, 2), withUnit("volume", r.cut, 0), withUnit("volume", r.fill, 0)));
};
/** Eksenden yeni yol; var olan yolun üstüne yazılmaz. */
async function make(io: Io, site: Site, pis: Pi[], name = ""): Promise<void> {
  if (pis.length < 2) throw t("flRoadShort");
  const s = await site.terrain();
  const list = roadsOf(s);
  const id = list.length ? Math.max(...list.map((r) => r.id)) + 1 : 0;
  const base = s.road ?? FRESH;
  const road: RoadSettings = { ...base, pis, pvis: [], start: 0, equations: [], laneChanges: [], station: null, types: [], limits: [], fixed: [], links: [], depots: [] };
  const own = { id, name: name || t("flRoadN", String(list.length + 1)), road };
  const r = await io.wait(site.put(withRoads(s, [...list, own], id)));
  if (s.ground.kind === "none") io.log(t("flRoadNoGround"), true);
  said(io, own.name, r?.road);
  site.show({ kind: "road", id });
}
const draw = (named: boolean): SiteFlow => async (io, site) => {
  const s = await site.terrain();
  const name = named ? await io.text(t("roadName"), t("flRoadN", String(roadsOf(s).length + 1))) : "";
  const base = s.road ?? FRESH;
  let [shown, asked] = [null as Axis | null, ""];
  const ask = latest((pis: P2[]) => (pis.length < 2 ? Promise.resolve(null) : axisOf({ ...base, pis: pis.map(([x, y]) => plain(x, y)) }).catch(() => null)), (a) => ((shown = a), io.repaint()));
  const got = await path(io, t("flRoadFrom"), t("flRoadNext"), {
    undo: t("option_undo"), more: [{ id: "line", label: t("flFromLine") }],
    sketch: (l, p) => {
      const all = p && l.length ? [...l, p] : l;
      const key = JSON.stringify(all);
      if (key !== asked) (asked = key), ask(all);
      return plan(all.length > 1 ? shown : null, all);
    },
  });
  if (got?.option) return fromLines(io, site);
  await make(io, site, (got?.points ?? []).map(([x, y]) => plain(x, y)), name);
};
const fromLines: SiteFlow = async (io, site) => {
  const { ids } = await io.objects(t("flRoadLines"), { kinds: LINES });
  if (!ids.length) throw t("flNothing");
  const { pis } = await io.wait(roadJob<{ pis: Pi[] }>({ do: "fromLines", ids }));
  await make(io, site, pis.map((p) => ({ ...plain(p.x, p.y), ...p })));
};

const near = (pis: readonly Pi[], p: P2, reach: number, inner = false) => {
  let [best, gap] = [-1, reach];
  pis.forEach((q, i) => {
    const d = Math.hypot(q.x - p[0], q.y - p[1]);
    if (d <= gap && !(inner && (!i || i === pis.length - 1))) [best, gap] = [i, d];
  });
  return best;
};
/** Eksenin en yakın yeri; istasyon başlangıç km'siyle. */
export const onAxis = (r: Road | null, p: P2, reach: number) => {
  const q = r?.axis.length ? nearest(r.axis, { x: p[0], y: p[1] }, r.stations) : null;
  return q && q.far <= reach ? q : null;
};
const piMarks = (road: RoadSettings, hot = -1): Sketch => ({ shapes: [], marks: road.pis.map((p, i) => ({ at: [p.x, p.y] as P2, color: i === hot ? HOT : TANGENT, hot: i === hot })) });

/** Someyi göster, değerini değiştir; bitirilene kadar yinelenir. */
const onPi = (inner: boolean, f: (io: Io, site: Site, own: NamedRoad, i: number, a: ReturnType<typeof live>) => Promise<Partial<RoadSettings> | null>, more: FlowOption[] = [], other?: (io: Io, site: Site, own: NamedRoad, option: string) => Promise<Partial<RoadSettings> | null>): SiteFlow => async (io, site) => {
  let { s, own } = await current(io, site);
  if (inner && own.road.pis.length < 3) throw t("flNoCurve");
  const rounds = new Rounds<{ s: TerrainSettings; own: NamedRoad }>();
  const now = site.thing();
  let given = now?.kind === "pi" && now.id === own.id && !site.at && (!inner || (now.at > 0 && now.at < own.road.pis.length - 1)) ? now.at : -1;
  for (;;) {
    let i = given;
    let next: Partial<RoadSettings> | null = null;
    if (i < 0) {
      const { road } = own;
      io.draw((p) => piMarks(road, p ? near(road.pis, p, REACH * site.pixel(), inner) : -1));
      const at = site.at;
      site.at = null;
      const a = at ? { p: at, z: null } : await io.point(t("flPiPick"), { free: true, options: [...more, ...(rounds.some ? [{ id: "undo", label: t("option_undo") }] : [])] });
      if (!a) return;
      if (chose(a)) {
        if (a.option === "undo") {
          ({ s, own } = rounds.pop()!);
          await site.put(s);
          continue;
        }
        next = (await other?.(io, site, own, a.option)) ?? null;
      } else {
        i = near(road.pis, a.p, REACH * site.pixel(), inner);
        if (i < 0) {
          io.log(t("flNoPi"), true);
          continue;
        }
      }
    }
    if (i >= 0) next = await f(io, site, own, i, live(io));
    if (next) {
      rounds.push({ s, own });
      s = patchRoad(s, own.id, next);
      own = { ...own, road: { ...own.road, ...next } };
      const r = await io.wait(site.put(s));
      said(io, roadName(own), r?.road);
      site.show(i >= 0 && i < own.road.pis.length ? { kind: "pi", id: own.id, at: i } : { kind: "road", id: own.id });
    }
    if (given >= 0) return;
    given = -1;
  }
};
const withPi = (road: RoadSettings, i: number, by: Partial<Pi>): RoadSettings => ({ ...road, pis: road.pis.map((p, k) => (k === i ? { ...p, ...by } : p)) });
/** Yazılan sayı: önizlemesiyle. Boş Enter eldekini, `Öneri` hesabın önerisini verir. */
async function ask(io: Io, text: string, value: number | null, show: (v: number | null) => void, o: { auto?: boolean; min?: number } = {}): Promise<number | null | undefined> {
  const v = await io.number(text, value, { digits: 3, live: (v) => (v === null || v >= (o.min ?? 0)) && show(v), options: o.auto ? [{ id: "auto", label: t("flAuto") }] : [] });
  if (optionIn(v) === "auto") return null;
  if (typeof v === "number" && v < (o.min ?? 0)) throw t("error_invalid");
  return typeof v === "number" ? v : undefined;
}
/** Kurbun kullanılan yarıçapı ve klotoidi: yazılmamışsa hesaptaki. */
const usedCurve = async (road: RoadSettings, i: number) => (await axisOf(road).catch(() => null))?.curves.find((c) => c.at === i);

const curve = onPi(true, async (io, _site, own, i, a) => {
  const used = await usedCurve(own.road, i);
  const p = own.road.pis[i];
  const r = await ask(io, t("flRadius"), p.r ?? used?.r ?? null, (r) => a.show(withPi(own.road, i, { r }), i), { auto: true });
  const first = withPi(own.road, i, r === undefined ? {} : { r });
  a.show(first, i);
  const ls = await ask(io, t("flSpiral"), p.ls ?? used?.ls ?? null, (ls) => a.show(withPi(first, i, { ls, ls2: null }), i), { auto: true });
  return { pis: withPi(first, i, ls === undefined ? {} : { ls, ...(p.ls2 === null ? {} : { ls2: ls }) }).pis };
});

/** İki daireli kurp: yarıçaplar ve aralarındaki klotoid. */
const curve2 = onPi(true, async (io, _site, own, i, a) => {
  const used = await usedCurve(own.road, i);
  const p = own.road.pis[i];
  let road = own.road;
  for (const [key, text, value] of [["r", "flRadius1", p.r ?? used?.r ?? null], ["r2", "flRadius2", p.r2 ?? (p.r ?? used?.r ?? 0) * 1.5], ["lm", "flMidSpiral", p.lm ?? 0]] as const) {
    const v = await ask(io, t(text), value, (v) => a.show(withPi(road, i, { [key]: key === "lm" && !v ? null : v }), i));
    road = withPi(road, i, { [key]: key === "lm" && !v ? null : v });
    a.show(road, i);
  }
  return { pis: road.pis };
});

const profileWindow = "roadGrade";
/** Düşey some: istasyonu eksende gösterilir. */
export const pvisFull = (road: RoadSettings, r: RoadReport | null): Pvi[] => (road.pvis.length ? road.pvis : (r?.pvis ?? []).map((p) => ({ s: Math.round(p.s * 100) / 100, z: Math.round(p.z * 100) / 100, l: null })));
export const place = (r: Road, s: number): P2 => {
  let i = 1;
  while (i < r.axis.length - 1 && r.stations[i] < s) i++;
  const k = Math.min(1, Math.max(0, (s - r.stations[i - 1]) / (r.stations[i] - r.stations[i - 1] || 1)));
  return [r.axis[i - 1][0] + (r.axis[i][0] - r.axis[i - 1][0]) * k, r.axis[i - 1][1] + (r.axis[i][1] - r.axis[i - 1][1]) * k];
};
/** Eğimler, K ve kot: düşey somenin yanındaki yazı. */
const verticalText = (pvis: Pvi[], i: number, l: number | null) => {
  const g = (k: number) => (pvis[k] && pvis[k + 1] ? ((pvis[k + 1].z - pvis[k].z) / (pvis[k + 1].s - pvis[k].s)) * 100 : NaN);
  const [a, b] = [g(i - 1), g(i)];
  return [Number.isFinite(a) ? `%${n2(a)}` : "", Number.isFinite(b) ? `%${n2(b)}` : "", l && Number.isFinite(b - a) && Math.abs(b - a) > 1e-9 ? `K ${n2(l / Math.abs(b - a))}` : ""].filter(Boolean).join(" · ");
};
const vertical: SiteFlow = async (io, site) => {
  let { s, own } = await current(io, site);
  const rounds = new Rounds<TerrainSettings>();
  const now = site.thing();
  let given = now?.kind === "pvi" && now.id === own.id ? now.at : -1;
  for (;;) {
    const line = site.road();
    const { report } = { report: (await site.put(s))?.road ?? null };
    if (!line || !report) throw t("flRoadNoGround");
    const pvis = pvisFull(own.road, report);
    const marks: Sketch["marks"] = pvis.map((p, i) => ({ at: place(line, p.s), color: AXIS, label: `${i + 1}: ${n2(p.z)}` }));
    let i = given;
    if (i < 0) {
      io.draw((p) => {
        const on = p && onAxis(line, p, REACH * site.pixel());
        return { shapes: [], marks: on ? [...marks, { at: on.at, color: HOT, label: km(on.s), hot: true }] : marks };
      });
      const at = site.at;
      site.at = null;
      const a = at ? { p: at, z: null } : await io.point(t("flPviPick"), { free: true, options: [{ id: "km", label: "Km" }, { id: "window", label: t("flWindow") }, ...(rounds.some ? [{ id: "undo", label: t("option_undo") }] : [])] });
      if (!a) return;
      let spot: P2;
      if (chose(a)) {
        if (a.option === "window") return site.window(profileWindow);
        if (a.option === "km") {
          const v = await io.number(t("flStation"), null, { digits: 2 });
          if (typeof v !== "number") continue;
          const near = pvis.find((p) => Math.abs(p.s - v) < 1);
          spot = place(line, near?.s ?? v);
        } else {
          s = rounds.pop()!;
          own = roadsOf(s).find((r) => r.id === own.id)!;
          await site.put(s);
          continue;
        }
      } else spot = a.p;
      i = marks.findIndex((m) => Math.hypot(m.at[0] - spot[0], m.at[1] - spot[1]) <= REACH * site.pixel());
      if (i < 0) {
        // eksenin boş yeri: oraya yeni some
        const on = onAxis(line, spot, REACH * site.pixel());
        if (!on) {
          io.log(t("flOffAxis"), true);
          continue;
        }
        i = pvis.findIndex((p) => p.s > on.s);
        if (i <= 0) {
          io.log(t("flOffAxis"), true);
          continue;
        }
        const k = (on.s - pvis[i - 1].s) / (pvis[i].s - pvis[i - 1].s);
        pvis.splice(i, 0, { s: Math.round(on.s * 100) / 100, z: Math.round((pvis[i - 1].z + (pvis[i].z - pvis[i - 1].z) * k) * 100) / 100, l: null });
      }
    }
    let p = { ...pvis[i] };
    const spot = place(line, p.s);
    const used = report.pvis.find((q) => Math.abs(q.s - p.s) < 0.02)?.l ?? 0;
    const show = (by: Partial<Pvi>) => {
      const next = pvis.map((q, k) => (k === i ? { ...p, ...by } : q));
      const label = `${km(next[i].s)} · ${n2(next[i].z)} · ${verticalText(next, i, next[i].l ?? used)}`;
      io.draw(() => ({ shapes: [], marks: [...marks.filter((_, k) => k !== i || marks.length !== pvis.length), { at: spot, color: HOT, hot: true, label }] }));
      io.repaint();
    };
    show({});
    const inner = i > 0 && i < pvis.length - 1;
    const z = await io.number(t("flPviLevel", String(i + 1)), p.z, { measure: "level", digits: 3, live: (z) => z !== null && show({ z }), options: inner ? [{ id: "drop", label: t("flDrop") }] : [] });
    let next: Pvi[];
    if (optionIn(z)) next = pvis.filter((_, k) => k !== i);
    else {
      if (typeof z === "number") p = { ...p, z };
      show({});
      if (inner) {
        const l = await io.number(t("flPviLength"), p.l ?? used, { digits: 2, live: (l) => l !== null && l >= 0 && show({ l }), options: [{ id: "k", label: "K" }, { id: "auto", label: t("flAuto") }] });
        if (optionIn(l) === "k") {
          const v = await io.number("K", null, { digits: 2 });
          if (typeof v !== "number" || v <= 0) throw t("error_invalid");
          p = { s: p.s, z: p.z, l: null, k: v, ...(p.grade === undefined ? {} : { grade: p.grade }) };
        } else if (optionIn(l) === "auto") p = { s: p.s, z: p.z, l: null };
        else if (typeof l === "number" && l >= 0 && (p.l !== null || Math.abs(l - used) > 1e-6)) p = { ...p, l, k: undefined };
      }
      next = pvis.map((q, k) => (k === i ? p : q));
    }
    rounds.push(s);
    s = patchRoad(s, own.id, { pvis: next });
    own = { ...own, road: { ...own.road, pvis: next } };
    const r = await io.wait(site.put(s));
    said(io, roadName(own), r?.road);
    site.show(optionIn(z) ? { kind: "road", id: own.id } : { kind: "pvi", id: own.id, at: i });
    if (given >= 0) return;
    given = -1;
  }
};
/** Yolun yazılan istasyonları; değerler kesintisizdir. */
export const stationsIn = (road: RoadSettings, length?: number) => new Stations(road.start, length || Infinity, road.equations.map((e) => ({ ...e })));
/** Eksende yer; km (`0+420` ya da 420) yazılarak da verilir. `road`: yazılan km'nin eşitlikleri. */
export async function spot(io: Io, site: Site, text: string, road: RoadSettings, o: { more?: readonly FlowOption[]; still?: Sketch } = {}): Promise<number | { option: string } | null> {
  const line = site.road();
  if (!line) throw t("flRoadNoGround");
  const st = stationsIn(road, line.stations.at(-1)! - road.start);
  for (;;) {
    io.draw((p) => {
      const on = p && onAxis(line, p, Infinity);
      return { shapes: o.still?.shapes ?? [], marks: [...(o.still?.marks ?? []), ...(on ? [{ at: on.at, color: HOT, hot: true, label: km(st.shown(on.s)) }] : [])] };
    });
    const at = site.at;
    site.at = null;
    const a = at ? { p: at, z: null } : await io.point(text, { free: true, options: [{ id: "km", label: "Km" }, ...(o.more ?? [])] });
    if (!a) return null;
    if (chose(a)) {
      if (a.option !== "km") return a;
      const s = parseNumber(st.parse(await io.text(t("flKmAsk"), "")));
      if (s !== null && Number.isFinite(s) && s >= road.start - 0.01 && s <= line.stations.at(-1)! + 0.01) return Math.round(s * 1000) / 1000;
      io.log(t("flOffRoad"), true);
      continue;
    }
    return Math.round(onAxis(line, a.p, Infinity)!.s * 100) / 100;
  }
}
/** Eksende yer; km yazılarak da verilir. */
async function station(io: Io, site: Site, text: string): Promise<number | null> {
  const line = site.road();
  if (!line) throw t("flRoadNoGround");
  for (;;) {
    io.draw((p) => {
      const on = p && onAxis(line, p, Infinity);
      return { shapes: [], marks: on ? [{ at: on.at, color: HOT, hot: true, label: km(on.s) }] : [] };
    });
    const at = site.at;
    site.at = null;
    const a = at ? { p: at, z: null } : await io.point(text, { free: true, options: [{ id: "km", label: "Km" }] });
    if (!a) return null;
    if (chose(a)) {
      const v = await io.number(t("flStation"), null, { digits: 2 });
      if (typeof v === "number") return v;
      continue;
    }
    return Math.round(onAxis(line, a.p, Infinity)!.s * 100) / 100;
  }
}

export const ROAD_FLOWS: Record<string, SiteFlow> = {
  roadDraw: draw(false),
  roadNew: draw(true),
  roadFromLines: fromLines,
  roadMenu: async (io, site) => {
    const { own } = await current(io, site);
    site.show({ kind: "road", id: own.id });
    io.log(t("flRoadNow", roadName(own)));
  },
  roadDelete: async (io, site) => {
    const { s, own } = await current(io, site);
    if ((await io.choice(t("flDeleteAsk", roadName(own)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "no")) !== "yes") return;
    const list = roadsOf(s).filter((r) => r.id !== own.id).map((r) => ({ ...r, road: { ...r.road, links: r.road.links?.filter((l) => l.road !== own.id) } }));
    await io.wait(site.put(withRoads(s, list, list[0]?.id ?? 0)));
    site.show(null);
    io.log(t("flDeleted", roadName(own)));
  },
  roadIp: onPi(false, async (io, _site, own, i, a) => {
    const p = own.road.pis[i];
    a.move((q) => withPi(own.road, i, { x: q[0], y: q[1] }), i);
    const to = await io.point(t("flPointTo"), { from: [p.x, p.y], options: own.road.pis.length > 2 ? [{ id: "drop", label: t("flDrop") }] : [] });
    if (!to) return null;
    if (chose(to)) return { pis: own.road.pis.filter((_, k) => k !== i) };
    return { pis: withPi(own.road, i, { x: to.p[0], y: to.p[1] }).pis };
  }, [{ id: "add", label: t("flAdd") }], async (io, _site, own) => {
    const a = live(io);
    const put = (q: P2) => {
      const gaps = own.road.pis.slice(1).map((b, k) => nearest([[own.road.pis[k].x, own.road.pis[k].y], [b.x, b.y]], { x: q[0], y: q[1] })!.far);
      return { ...own.road, pis: own.road.pis.toSpliced(gaps.indexOf(Math.min(...gaps)) + 1, 0, plain(q[0], q[1])) };
    };
    a.move(put);
    const at = await io.point(t("flPiNew"));
    return at && !chose(at) ? { pis: put(at.p).pis } : null;
  }),
  roadCurve: curve,
  roadCurve2: curve2,
  roadThrough: onPi(true, async (io, _site, own, i) => {
    let last: { p: P2; r: number } | null = null;
    follow(io, async (p) => {
      const { r } = await roadJob<{ r: number }>({ do: "through", road: own.road, at: i, q: p });
      last = { p, r };
      return { a: await axisOf(withPi(own.road, i, { r })), r };
    }, (v) => plan(v.a, own.road.pis.map((p): P2 => [p.x, p.y]), i));
    const q = await io.point(t("flThrough"));
    if (!q || chose(q)) return null;
    void last;
    const { r } = await io.wait(roadJob<{ r: number }>({ do: "through", road: own.road, at: i, q: q.p }));
    io.log(t("throughDone", String(i), n2(r)));
    return { pis: withPi(own.road, i, { r: Math.round(r * 1000) / 1000 }).pis };
  }),
  roadProfile: async (io, site) => {
    const { s, own } = await current(io, site);
    await io.wait(site.put(s));
    const line = site.road();
    if (!line || !line.profile.d.length) throw t("flRoadNoGround");
    await placeChart(io, site, line.profile, `${roadName(own)} – ${t("roadStepProfile")}`, 10, profileWindow, km);
  },
  roadVertical: vertical,
  roadFixLevel: async (io, site) => {
    let { s, own } = await current(io, site);
    for (;;) {
      const at = await station(io, site, t("flFixAt"));
      if (at === null) return;
      const line = site.road()!;
      const spot = place(line, at);
      io.draw(() => ({ shapes: [], marks: [{ at: spot, color: HOT, hot: true, label: km(at) }] }));
      const z = await io.number(t("flFixLevel", km(at)), null, { measure: "level", digits: 3, options: own.road.fixed?.some((f) => Math.abs(f[0] - at) < 0.5) ? [{ id: "drop", label: t("flDrop") }] : [] });
      const rest = (own.road.fixed ?? []).filter((f) => Math.abs(f[0] - at) >= (optionIn(z) ? 0.5 : 0.01));
      if (z === null) continue;
      const fixed = typeof z === "number" ? [...rest, [at, z] as [number, number]].sort((a, b) => a[0] - b[0]) : rest;
      s = patchRoad(s, own.id, { fixed });
      own = { ...own, road: { ...own.road, fixed } };
      const r = await io.wait(site.put(s));
      said(io, roadName(own), r?.road);
    }
  },
  roadBalance: async (io, site) => {
    const { s, own } = await current(io, site);
    const b = await io.wait(roadBalance(null));
    if ((await io.choice(t("flRoadBalance", formatNumber(b.by, 2)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes")) !== "yes") return;
    const pvis = b.pvis.map((q, k) => ({ ...(own.road.pvis[k] ?? { l: null }), s: q.s, z: q.z }));
    const r = await io.wait(site.put(patchRoad(s, own.id, { pvis })));
    said(io, roadName(own), r?.road);
  },
  roadSuper: onPi(true, async (io, _site, own, i) => {
    const p = own.road.pis[i];
    const e = await ask(io, t("flBank"), p.e, () => {}, { auto: true });
    return e === undefined ? null : { pis: withPi(own.road, i, { e }).pis };
  }, [{ id: "window", label: t("flWindow") }], async (_io, site) => (site.window("roadSuper"), null)),
  roadWidening: async (io, site) => {
    const { s, own } = await current(io, site);
    const widening = (await io.choice(t("c_roadWidening"), [{ id: "on", label: t("thOn") }, { id: "off", label: t("thOff") }], own.road.widening ? "off" : "on")) === "on";
    const r = await io.wait(site.put(patchRoad(s, own.id, { widening })));
    said(io, roadName(own), r?.road);
  },
  roadSplit: async (io, site) => {
    const { s, own } = await current(io, site);
    const at = await station(io, site, t("flSplitAt"));
    if (at === null) throw t("flNothing");
    const { parts } = await io.wait(roadJob<{ parts: [RoadSettings, RoadSettings] }>({ do: "split", road: own.road, s: at }));
    const list = roadsOf(s);
    const id = Math.max(...list.map((r) => r.id)) + 1;
    await io.wait(site.put(withRoads(s, [...list.map((r) => (r.id === own.id ? { ...r, name: `${roadName(own)} 1`, road: parts[0] } : r)), { id, name: `${roadName(own)} 2`, road: parts[1] }], own.id)));
    io.log(t("roadSplitDone", km(at)));
  },
  roadJoin: async (io, site) => {
    const { s, own } = await current(io, site);
    const others = roadsOf(s).filter((r) => r.id !== own.id);
    if (!others.length) throw t("flJoinNeed");
    const id = Number(await io.choice(t("flJoinWith", roadName(own)), others.map((r) => ({ id: String(r.id), label: roadName(r) })), String(others[0].id)));
    const r = await io.wait(roadJob<{ road: RoadSettings; shift: number }>({ do: "join", roads: [own.road, others.find((o) => o.id === id)!.road] }));
    await io.wait(site.put(withRoads(s, roadsOf(s).filter((q) => q.id !== id).map((q) => (q.id === own.id ? { ...q, road: r.road } : q)), own.id)));
    site.show({ kind: "road", id: own.id });
    io.log(t(Math.abs(r.shift) > 0.005 ? "roadJoinShift" : "roadJoinDone", formatNumber(r.shift, 2)));
  },
  roadZero: async (io, site) => {
    await site.terrain();
    const a = await io.point(t("askStart"));
    if (!a || chose(a)) throw t("flNothing");
    const b = await io.point(t("flZeroEnd"), { from: a.p });
    if (!b || chose(b)) throw t("flNothing");
    const grade = await io.number(t("zeroGrade"), Number(site.last.zeroGrade ?? 6), { digits: 2 });
    if (typeof grade !== "number" || grade <= 0) throw t("error_invalid");
    site.last.zeroGrade = grade;
    const got = await io.wait(roadJob<{ path: P2[]; length: number; pis: P2[] | { x: number; y: number }[] }>({ do: "zero", a: a.p, b: b.p, grade }));
    const pis = got.pis.map((p) => (Array.isArray(p) ? plain(p[0], p[1]) : plain(p.x, p.y)));
    io.log(t("zeroFound", withUnit("length", got.length, 1), formatCount(pis.length)));
    await make(io, site, pis, t("zeroName"));
  },
  roadFit: async (io, site) => {
    const { ids } = await io.objects(t("flFitPick"), { kinds: ["Point"] });
    if (ids.length < 2) throw t("flNothing");
    const tolerance = await io.number(t("fitTolerance"), Number(site.last.fitTolerance ?? 0.1), { digits: 3 });
    if (typeof tolerance !== "number" || tolerance <= 0) throw t("error_invalid");
    site.last.fitTolerance = tolerance;
    const got = await io.wait(roadJob<{ pis: Pi[]; rms: number; most: number }>({ do: "fit", ids, tolerance }));
    io.log(t("fitFound", formatCount(got.pis.length), formatNumber(got.rms, 3), formatNumber(got.most, 3)));
    await make(io, site, got.pis.map((p) => ({ ...plain(p.x, p.y), ...p })), t("fitName"));
  },
};
