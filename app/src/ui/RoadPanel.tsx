import { Cell } from "./form";
import { useRows } from "./rows";
import { useState, type ReactNode } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, formatSheet, sheet, parseNumber, t, type MessageKey } from "../i18n";
import { ROAD_NUMBERS, type Road, type RoadMore, type RoadNumber, type RoadReport, type RoadSettings, type Route, type RouteNote, type SlopeRule } from "./api";
import { Stations } from "./stations";
import { withUnit } from "./units";

type Pvi = { s: string; z: string; l: string; /** kurp boyu yerine K; sonraki kolun kilitli eğimi, % */ k?: string; grade?: string };
type LaneChange = { left: string; right: string; s0: string; s1: string; in: string; out: string };
/** Yol ayarlarının yazılı hali. */
export interface RoadForm {
  pis: { x: number; y: number; r: string; ls: string; ls2: string; r2: string; lm: string; la: string; e: string; e2: string }[];
  /** yolun başındaki istasyon; boşsa 0. `pvis` ve `station` buna göredir */
  start: string;
  /** istasyonların şimdi göre yazılı olduğu başlangıç; `start` geçersizken son geçerlisi */
  base: number;
  /** istasyon eşitlikleri; `at` kesintisiz istasyon, `ahead` ileri istasyon */
  equations: { at: string; ahead: string; decreasing: boolean }[];
  /** boşsa kırmızı çizgi zeminin iki ucunu birleştirir */
  pvis: Pvi[];
  /** üstyapı tabakaları, üstten alta */
  layers: { name: string; thickness: string; shoulder: boolean; extra: string; density: string }[];
  /** ek şerit ve cepler; istasyonlar kesintisiz */
  laneChanges: LaneChange[];
  class: string;
  topo: string;
  numbers: Record<RoadNumber, string>;
  station: string;
  superelevation: boolean;
  widening: boolean;
  curveCorrection: boolean;
  /** şev kuralları, tabakalar, tip kesitler…: yazılı hali olmayanlar */
  more: RoadMore;
}
export const NO_MORE: RoadMore = { strata: [], slopeRules: [], limits: [], wallStep: null, wallMost: null, parts: [[], []], types: [], fixed: [], links: [], depots: [] };
/** Tek daireli some noktası; yarıçap ve klotoid önerilir. */
export const plainPi = (x: number, y: number) => ({ x, y, r: "", ls: "", ls2: "", r2: "", lm: "", la: "", e: "", e2: "" });
export const EMPTY_ROAD: RoadForm = {
  pis: [], start: "", base: 0, equations: [], pvis: [], layers: [], laneChanges: [], class: "2", topo: "rolling", numbers: Object.fromEntries(ROAD_NUMBERS.map((k) => [k, ""])) as Record<RoadNumber, string>,
  station: "", superelevation: true, widening: true, curveCorrection: false, more: NO_MORE,
};

/** Sıfır anlamlı olanlar; ötekiler artı olmalı. */
const ZERO: RoadNumber[] = ["median", "shoulder", "crossfall", "pavement", "layerSlope", "ditchDepth", "ditchWidth", "ditchSlope", "cutSlope", "fillSlope", "topsoil"];
/** Palye yüksekliği 0 olabilir; çekirdek 0,5 m'den küçük basamak yapmaz. */
const BENCH: RoadNumber[] = ["cutBenchHeight", "cutBenchWidth", "fillBenchHeight", "fillBenchWidth"];
const okNumber = (k: RoadNumber, v: number | null) =>
  v === null || (k === "benchSlope" ? Math.abs(v) <= 50 : BENCH.includes(k) ? v >= 0.5 || (v === 0 && k.endsWith("Height")) : ZERO.includes(k) ? v >= 0 : v > 0);
const CURVE = ["r", "ls", "ls2", "r2", "lm", "la", "e", "e2"] as const;
type CurveField = (typeof CURVE)[number];
const okLength = (v: number | null) => v === null || v >= 0;
/** dever, % */
const okBank = (v: number | null) => v === null || (v >= 0 && v <= 15);
const okThickness = (v: number | null) => v !== null && v > 0;
const okDensity = (v: number | null) => v === null || v > 0;
const okValue = (v: number | null) => v !== null && Number.isFinite(v);

/** Alanlardan biri geçersizse undefined; yol yoksa null. */
export function roadSettings(f: RoadForm): RoadSettings | null | undefined {
  if (!f.pis.length) return null;
  const numbers = ROAD_NUMBERS.map((k) => [k, parseNumber(f.numbers[k])] as const);
  const pis = f.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: parseNumber(p[k]) }), {} as Record<CurveField, number | null>) }));
  const start = parseNumber(f.start) ?? 0;
  const pvis = f.pvis.map((p) => ({ s: parseNumber(p.s), z: parseNumber(p.z), l: parseNumber(p.l), ...(p.k ? { k: parseNumber(p.k)! } : {}), ...(p.grade ? { grade: parseNumber(p.grade)! } : {}) }));
  const station = parseNumber(f.station);
  const equations = f.equations.map((e) => ({ at: parseNumber(e.at), ahead: parseNumber(e.ahead), decreasing: e.decreasing }));
  const layers = f.layers.map((l) => ({ name: l.name, thickness: parseNumber(l.thickness), shoulder: l.shoulder, extra: parseNumber(l.extra) ?? 0, density: parseNumber(l.density) }));
  const laneChanges = f.laneChanges.map((c) => ({
    width: [parseNumber(c.left) ?? 0, parseNumber(c.right) ?? 0] as const, s0: parseNumber(c.s0), s1: parseNumber(c.s1), taper: [parseNumber(c.in), parseNumber(c.out)] as const,
  }));
  if (!layers.every((l) => okThickness(l.thickness) && okValue(l.extra) && okDensity(l.density))) return undefined;
  if (!laneChanges.every((c) => c.width.every(okValue) && okValue(c.s0) && okValue(c.s1) && c.s1! >= c.s0! && c.taper.every(okLength))) return undefined;
  if (!equations.every((e) => okValue(e.at) && okValue(e.ahead))) return undefined;
  if (!numbers.every(([k, v]) => okNumber(k, v)) || !pis.every((p) => CURVE.every((k) => okLength(p[k])) && okBank(p.e) && okBank(p.e2)) || !okValue(start)) return undefined;
  if (!pvis.every((p) => okValue(p.s) && okValue(p.z) && okLength(p.l) && (p.k === undefined || p.k > 0) && (p.grade === undefined || Math.abs(p.grade) <= 50)) || (station !== null && !okValue(station))) return undefined;
  return {
    ...(Object.fromEntries(numbers) as Record<RoadNumber, number | null>),
    pis, start, equations: equations as RoadSettings["equations"], pvis: pvis as RoadSettings["pvis"], layers: layers as RoadSettings["layers"], laneChanges: laneChanges as unknown as RoadSettings["laneChanges"], class: f.class, topo: f.topo, station,
    superelevation: f.superelevation, widening: f.widening, curveCorrection: f.curveCorrection, ...f.more,
  };
}

const lines = (r: Pick<RoadSettings, "pis" | "pvis" | "start" | "equations">): Pick<RoadForm, "pis" | "pvis" | "start" | "base" | "equations"> => ({
  pis: r.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: formatExact(p[k]) }), {} as Record<CurveField, string>) })),
  start: r.start ? formatExact(r.start) : "",
  base: r.start,
  equations: r.equations.map((e) => ({ at: formatExact(e.at), ahead: formatExact(e.ahead), decreasing: e.decreasing })),
  pvis: r.pvis.map((p) => ({ s: formatExact(p.s), z: formatExact(p.z), l: formatExact(p.l), ...(p.k ? { k: formatExact(p.k) } : {}), ...(p.grade !== undefined ? { grade: formatExact(p.grade) } : {}) })),
});
/** `roadSettings`'in tersi. */
export function roadForm(r: RoadSettings | null): RoadForm {
  if (!r) return EMPTY_ROAD;
  return {
    ...lines(r),
    layers: r.layers.map((l) => ({ name: l.name, thickness: formatExact(l.thickness), shoulder: l.shoulder, extra: l.extra ? formatExact(l.extra) : "", density: formatExact(l.density) })),
    laneChanges: r.laneChanges.map((c) => ({
      left: c.width[0] ? formatExact(c.width[0]) : "", right: c.width[1] ? formatExact(c.width[1]) : "", s0: formatExact(c.s0), s1: formatExact(c.s1), in: formatExact(c.taper[0]), out: formatExact(c.taper[1]),
    })),
    class: r.class, topo: r.topo, numbers: Object.fromEntries(ROAD_NUMBERS.map((k) => [k, formatExact(r[k])])) as Record<RoadNumber, string>,
    station: formatExact(r.station), superelevation: r.superelevation, widening: r.widening, curveCorrection: r.curveCorrection,
    more: Object.fromEntries(Object.entries(NO_MORE).map(([k, v]) => [k, r[k as keyof RoadMore] ?? v])) as unknown as RoadMore,
  };
}

/** Başlangıç km'si değişince kırmızı çizgi ve gösterilen kesit yolda yerinde kalır: istasyonları da kayar. */
function moveStart(f: RoadForm, start: string): Partial<RoadForm> {
  const to = parseNumber(start) ?? 0;
  if (!Number.isFinite(to)) return { start };
  const move = (s: string) => {
    const v = parseNumber(s);
    // toplamanın son basamakları birikmesin
    return v === null || !Number.isFinite(v) ? s : formatExact(Math.round((v - f.base + to) * 1e6) / 1e6);
  };
  const by = to - f.base;
  const shift = (v: number) => Math.round((v + by) * 1e6) / 1e6;
  const range = <T extends { s0: number; s1: number }>(l: T[]) => l.map((q) => ({ ...q, s0: shift(q.s0), s1: shift(q.s1) }));
  const { more } = f;
  return { start, base: to, more: { ...more, types: range(more.types), limits: range(more.limits), fixed: more.fixed.map(([s, z]) => [shift(s), z]), depots: more.depots.map((d) => ({ ...d, s: shift(d.s) })),
      slopeRules: more.slopeRules.map((r) => ({ ...r, km: r.km.map((k) => (k === null ? null : shift(k))) as SlopeRule["km"] })) },
    equations: f.equations.map((e) => ({ ...e, at: move(e.at) })), pvis: f.pvis.map((p) => ({ ...p, s: move(p.s) })), station: move(f.station),
    laneChanges: f.laneChanges.map((c) => ({ ...c, s0: move(c.s0), s1: move(c.s1) })) };
}

/** 1+234,56; başlangıçtan önce −0+020,00 */
export function km(s: number): string {
  if (s <= -0.005) return `−${km(-s)}`;
  const m = Math.round(Math.abs(s) * 100) / 100;
  const k = Math.floor(m / 1000);
  return `${k}+${formatPlain(m - k * 1000, 2).padStart(6, "0")}`;
}

/** Yazılı eşitliklerle istasyonlar; `count` verilirse yalnız ilk `count` eşitlikle. */
export function stationsOf(f: RoadForm, r: RoadReport | null, count = f.equations.length): Stations {
  const list = f.equations.slice(0, count).map((e) => ({ at: parseNumber(e.at) ?? NaN, ahead: parseNumber(e.ahead) ?? NaN, decreasing: e.decreasing }));
  return new Stations(f.base, r?.length || Infinity, list);
}
/** 1+234,56; eşitliğin yerinde "1+234,56 = 2+000,00" */
export function kmAt(st: Stations, at: number): string {
  const back = st.back(at);
  return `${back === null ? "" : `${km(back)} = `}${km(st.shown(at))}`;
}

/** Kırmızı çizginin yazılı noktaları; kullanıcı henüz dokunmadıysa önerilenler. */
export const pvisOf = (f: RoadForm, r: RoadReport | null): Pvi[] =>
  f.pvis.length ? f.pvis : (r?.pvis ?? []).map((p) => ({ s: formatPlain(p.s, 2), z: formatPlain(p.z, 2), l: "" }));

export function movePvi(f: RoadForm, r: RoadReport | null, i: number, change: Partial<Pvi>): Pvi[] {
  return pvisOf(f, r).map((p, k) => (k === i ? { ...p, ...change } : p));
}

const TEMPLATE: [RoadNumber, MessageKey, MessageKey?][] = [
  ["lanes", "roadLanes"], ["shoulder", "roadShoulder"], ["median", "roadMedian"], ["crossfall", "roadCrossfall"],
  ["cutSlope", "roadCutSlope"], ["fillSlope", "roadFillSlope"], ["ditchDepth", "roadDitchDepth"], ["ditchWidth", "roadDitchWidth"],
  ["ditchSlope", "roadDitchSlope"], ["pavement", "roadPavement", "roadPavementTitle"], ["topsoil", "roadTopsoil", "roadTopsoilTitle"],
];
/** Platformun değil şevin ve hendeğin ölçüleri. */
const SLOPES: readonly RoadNumber[] = ["cutSlope", "fillSlope", "ditchDepth", "ditchWidth", "ditchSlope"];
const BENCHES: [RoadNumber, MessageKey, MessageKey?][] = [
  ["cutBenchHeight", "roadCutBench", "roadCutBenchTitle"], ["cutBenchWidth", "roadCutBenchWidth"], ["fillBenchHeight", "roadFillBench", "roadFillBenchTitle"],
  ["fillBenchWidth", "roadFillBenchWidth"], ["benchSlope", "roadBenchSlope", "roadBenchSlopeTitle"],
];
/** Eklenen tabakanın ilk değerleri: ad, kalınlık, birim ağırlık, bankete de serilir mi. */
const LAYERS: [MessageKey, number, number, boolean][] = [
  ["roadLayerWearing", 0.05, 2.4, false], ["roadLayerBinder", 0.06, 2.4, false], ["roadLayerBase", 0.1, 2.35, false], ["roadLayerGranular", 0.2, 2.2, true], ["roadLayerSubbase", 0.2, 2.1, true],
];
const CLASSES = ["B", "1", "2", "3", "4", "CB", "CI", "KB", "KI"];
const TOPO: [string, MessageKey][] = [["flat", "roadFlat"], ["rolling", "roadRolling"], ["mountain", "roadMountain"]];
const SEVERITY: Record<string, MessageKey> = { error: "roadError", warning: "roadWarning", info: "roadInfo" };
const short = (v: number | null) => (v === null ? "–" : formatNumber(v, Math.abs(v) < 1 ? 2 : Math.abs(v) < 100 ? 1 : 0));

/** Bir problemin yerleri: some noktaları S1…, kırmızı çizgi noktaları 1…; `at` 0'dan sayılır. */
export function problemText(p: RoadReport["problems"][number]): string {
  const at = p.at ?? 0;
  return t(`roadP_${p.kind}` as MessageKey, String(at + 1), String(at + 2), formatNumber(p.missing ?? p.max ?? 0, p.max === undefined ? 1 : 2));
}

export const ruleText = (q: RoadReport["issues"][number]) => t(`roadR_${q.rule}` as MessageKey, ...q.values.map(short));

/** Kırmızı çizginin en geniş aralığının ortasına, çizginin üstüne nokta. */
export function addPvi(f: RoadForm, r: RoadReport | null, road: Road | null): { pvis: Pvi[]; at: number } | null {
  const pvis = pvisOf(f, r);
  if (!road || pvis.length < 2) return null;
  const s = pvis.map((p) => parseNumber(p.s) ?? 0);
  let at = 1;
  for (let i = 2; i < s.length; i++) if (s[i] - s[i - 1] > s[at] - s[at - 1]) at = i;
  const mid = (s[at] + s[at - 1]) / 2;
  const k = Math.max(0, road.profile.d.findIndex((d) => d >= mid));
  return { pvis: [...pvis.slice(0, at), { s: formatPlain(mid, 2), z: formatPlain(road.profile.reference[k], 2), l: "" }, ...pvis.slice(at)], at };
}

/** Dosyadaki güzergâhın alınamama nedeni ya da notu. */
export const routeNote = (n: RouteNote) => t(`route_${n.kind}` as MessageKey, km(n.s ?? 0), formatNumber(n.distance ?? 0, 3), n.name ?? "", String(n.count ?? 0));

/** Güzergâhı yola koyar; genişlik, hız gibi ayarlar kalır. */
export const withRoute = (f: RoadForm, r: Route): RoadForm => ({ ...f, ...lines(r), laneChanges: [], station: "" });

/** İstasyonun atladığı uzunluk: "+12,30" */
const jump = (ahead: number | null, back: number) =>
  ahead === null || !Number.isFinite(ahead - back) ? "" : `${ahead >= back ? "+" : "−"}${formatNumber(Math.abs(ahead - back), 2)}`;

interface RoutesProps {
  routes: Route[];
  use(r: Route): void;
  close(): void;
}
/** LandXML dosyasındaki güzergâhlar. */
export const Routes = ({ routes, use, close }: RoutesProps) => (
  <section aria-label={t("roadRoutes")}>
    <h2>{t("roadRoutes")} <small>{formatCount(routes.length)}</small></h2>
    <ul className="issues">
      {routes.map((r, i) => (
        <li key={i}>
          <button disabled={!!r.obstacle} onClick={() => use(r)}>
            <strong>{r.name || t("roadRouteUnnamed")}</strong>{r.profile && ` · ${r.profile}`}
            {(r.obstacle ? [r.obstacle] : r.remarks).map((n, k) => <small key={k} className={r.obstacle ? "warn" : undefined}>{routeNote(n)}</small>)}
          </button>
        </li>
      ))}
    </ul>
    <div className="tools"><button onClick={close}>{t("roadRoutesClose")}</button></div>
  </section>
);

/** Yolun iş sırası (Netpro'nun menü sırası). `all` hepsini alt alta gösterir. */
export const ROAD_STEPS = ["project", "route", "curve", "profile", "platform", "super", "slope", "cross", "volume", "mass", "check"] as const;
export type RoadStep = (typeof ROAD_STEPS)[number] | "all";
/** Panelin `data-part` bölümü hangi adımdadır. */
export const STEP_OF: Record<string, RoadStep> = { stations: "route", curve: "curve", grade: "profile", template: "platform", layers: "platform", lanes: "platform", super: "super", slope: "slope", volume: "volume", mass: "mass", check: "check", cross: "cross" };
const stepName = (s: RoadStep) => t(s === "all" ? "roadStepAll" : (`roadStep${s[0].toUpperCase()}${s.slice(1)}` as MessageKey));

/** Kesit kesit alan ve hacim tablosu; satır, gösterilen kesiti değiştirir. */
function StationTable({ road, st, station, volumes, onPick }: { road: Road; st: Stations; station: number; volumes: boolean; onPick(s: number): void }) {
  const ROW = 24;
  const rows = useRows(road.rows.length, ROW);
  const f = (v: number) => (v === v ? formatNumber(v, 2) : "–");
  return (
    <div className="grid stationtable" ref={rows.ref}>
      <table className="digareas">
        <thead><tr><th>{t("roadStation")}</th><th>{t("terrainGround")}</th><th>{t("roadRed")}</th><th>{t(volumes ? "terrainCut" : "terrainCutArea")}</th><th>{t(volumes ? "terrainFill" : "terrainFillArea")}</th></tr></thead>
        <tbody>
          {rows.before > 0 && <tr style={{ height: rows.before }} />}
          {road.rows.slice(rows.first, rows.last).map(([s, g, z, ca, fa, cv, fv]) => (
            <tr key={s} className={Math.abs(s - station) < 0.006 ? "pick sel" : "pick"} style={{ height: ROW }} onClick={() => onPick(s)}><td>{km(st.shown(s))}</td><td>{f(g)}</td><td>{f(z)}</td><td>{f(volumes ? cv : ca)}</td><td>{f(volumes ? fv : fa)}</td></tr>
          ))}
          {rows.after > 0 && <tr style={{ height: rows.after }} />}
        </tbody>
      </table>
    </div>
  );
}

interface Props {
  form: RoadForm;
  report: RoadReport | null;
  road: Road | null;
  working: boolean;
  tool: string | null;
  choose(tool: "road" | "movePi" | null): void;
  set(change: Partial<RoadForm>): void;
  onSave(): void;
  /** LandXML'den güzergâh al */
  onImport(): void;
  step: RoadStep;
  onStep(s: RoadStep): void;
  /** Yol komutu (`road…`): ayrıntısı kendi sayfasında olan işler. */
  act(id: string): void;
  /** tam ekran yol ekranı */
  onView(): void;
  table(rows: [string, ReactNode][]): ReactNode;
}

export function RoadPanel({ form, report, road, working, tool, choose, set, onSave, onImport, onView, step: at, onStep, act, table }: Props) {
  const used = report?.used;
  /** ikinci yarıçap alanları açılmış, henüz doldurulmamış some noktası */
  const [opened, setSecond] = useState<number | null>(null);
  const input = (value: string, label: string, ok: boolean, placeholder: string, change: (v: string) => void) => (
    <input value={value} aria-label={label} title={label} inputMode="decimal" placeholder={placeholder} aria-invalid={!ok} onChange={(e) => change(e.target.value)} />
  );
  const st = stationsOf(form, report);
  /** Yazılmakta olan istasyon: alan bırakılana kadar kullanıcının yazdığı gibi durur. */
  const [draft, setDraft] = useState<{ label: string; text: string } | null>(null);
  const stationInput = (value: string, label: string, empty: boolean, change: (v: string) => void, by = st) => (
    <input value={draft?.label === label ? draft.text : by.text(value)} aria-label={label} title={label} inputMode="decimal"
      aria-invalid={!(okValue(parseNumber(value)) || (empty && value === ""))} onBlur={() => setDraft(null)}
      onChange={(e) => {
        setDraft({ label, text: e.target.value });
        change(by.parse(e.target.value));
      }} />
  );
  const setEquation = (i: number, change: Partial<RoadForm["equations"][number]>) =>
    set({ equations: form.equations.map((e, k) => (k === i ? { ...e, ...change } : e)) });
  const addEquation = () => {
    if (!report) return;
    // gösterilen kesitte, yoksa en uzun bölümün ortasında; ileri istasyon yazılana kadar hiçbir şey değişmez
    const taken = form.equations.map((e) => parseNumber(e.at));
    const shown = parseNumber(form.station);
    const free = shown !== null && shown > form.base && shown < form.base + report.length && !taken.some((a) => a !== null && Math.abs(a - shown) < 0.01);
    const long = st.regions.reduce((a, b) => (b.to - b.from > a.to - a.from ? b : a));
    const at = free ? shown : Math.round((long.from + long.to) * 50) / 100;
    const list = [...form.equations, { at: formatExact(at), ahead: formatExact(st.shown(at)), decreasing: st.decreasing(at) }];
    set({ equations: list.sort((a, b) => (parseNumber(a.at) || 0) - (parseNumber(b.at) || 0)) });
  };
  const number = (k: RoadNumber, label: MessageKey, title?: MessageKey) => (
    <label className="field" key={k} title={title && t(title)}>
      {t(label)}
      {input(form.numbers[k], t(label), okNumber(k, parseNumber(form.numbers[k])), used ? formatNumber(used[k], used[k] % 1 ? 2 : 0) : "",
        (v) => set({ numbers: { ...form.numbers, [k]: v } }))}
    </label>
  );
  const check = (k: "superelevation" | "widening" | "curveCorrection", label: MessageKey, title?: MessageKey) => (
    <label className="check" title={title && t(title)}>
      <input type="checkbox" checked={form[k]} onChange={(e) => set({ [k]: e.target.checked })} />
      {t(label)}
    </label>
  );
  const pvis = pvisOf(form, report);
  const setPi = (i: number, change: Partial<RoadForm["pis"][number]>) => set({ pis: form.pis.map((p, k) => (k === i ? { ...p, ...change } : p)) });
  const insertPvi = () => {
    const next = addPvi(form, report, road);
    if (next) set({ pvis: next.pvis });
  };
  const autoL = (s: string) => {
    const v = parseNumber(s);
    const p = v === null ? undefined : report?.pvis.find((p) => Math.abs(p.s - v) < 0.01);
    return p ? formatNumber(p.l, 1) : "";
  };
  const station = parseNumber(form.station) ?? 0;
  const step = (dir: 1 | -1) => {
    const rows = road?.rows ?? [];
    const next = dir > 0 ? rows.find((r) => r[0] > station + 0.006) : rows.findLast((r) => r[0] < station - 0.006);
    if (next) set({ station: formatPlain(next[0], 2) });
  };
  const setLayer = (i: number, change: Partial<RoadForm["layers"][number]>) => set({ layers: form.layers.map((l, k) => (k === i ? { ...l, ...change } : l)) });
  const addLayer = () => {
    const [name, thickness, density, shoulder] = LAYERS[Math.min(form.layers.length, LAYERS.length - 1)];
    set({ layers: [...form.layers, { name: t(name), thickness: formatExact(thickness), shoulder, extra: "", density: formatExact(density) }] });
  };
  const setLane = (i: number, change: Partial<LaneChange>) => set({ laneChanges: form.laneChanges.map((c, k) => (k === i ? { ...c, ...change } : c)) });
  const addLane = () => {
    if (!report) return;
    // gösterilen kesitte, yoksa yolun ortasında 50 m
    const shown = parseNumber(form.station);
    const s0 = shown !== null && shown >= form.base && shown < form.base + report.length ? shown : Math.round((form.base + report.length / 2) * 100) / 100;
    set({ laneChanges: [...form.laneChanges, { left: "", right: formatExact(3.5), s0: formatExact(s0), s1: formatExact(Math.min(Math.round((s0 + 50) * 100) / 100, form.base + report.length)), in: "", out: "" }] });
  };
  const copy = () => {
    let [cut, fill] = [0, 0];
    const head = [t("roadStation"), t("terrainGround"), t("roadRed"), t("terrainCutArea"), t("terrainFillArea"), t("terrainCut"), t("terrainFill"), t("roadCumCut"), t("roadCumFill"), t("roadMassLabel"), t("roadStripArea"), t("roadStrip")];
    const rows = (road?.rows ?? []).map(([s, g, z, ca, fa, cv, fv, mass, sa, sv]) => {
      cut += cv;
      fill += fv;
      return [sheet(kmAt(st, s)), ...[g, z, ca, fa, cv, fv, cut, fill, mass, sa, sv].map((v) => (v === v ? formatSheet(v, 3) : ""))];
    });
    const layers = report?.pavement.layers.map((l, i) => [form.layers[i]?.name ?? "", formatSheet(l.area, 2), formatSheet(l.volume, 3), l.mass === null ? "" : formatSheet(l.mass, 3)]) ?? [];
    if (layers.length) rows.push([], [t("roadLayer"), "m²", "m³", "t"], ...layers, [t("roadLayersRest"), "", formatSheet(report!.pavement.rest, 3), ""]);
    void navigator.clipboard.writeText([head, ...rows].map((r) => r.join("\t")).join("\n"));
  };
  const m3 = (v: number) => withUnit("volume", v, 1);
  const m2 = (v: number) => withUnit("area", v, 2);
  const on = (s: RoadStep) => at === "all" || at === s;
  /** Kendi sayfası olan işlerin düğmeleri. */
  const more = (...ids: string[]) => ids.map((id) => <button key={id} onClick={() => act(id)}>{t(`c_${id}` as MessageKey)}</button>);
  /** Kullanıcının değer girdiği adım işaretlenir; önerilen değerler de geçerlidir. */
  const done = (s: RoadStep) =>
    s === "route" ? form.pis.length > 1 : s === "curve" ? form.pis.some((p) => p.r) : s === "profile" ? form.pvis.length > 0 : s === "platform" ? form.layers.length > 0 || !!form.numbers.lanes : (["cross", "volume", "mass"] as RoadStep[]).includes(s) && !!road;

  return (
    <>
      <nav className="roadsteps" aria-label={t("roadSteps")}>
        {ROAD_STEPS.map((s, i) => <button key={s} data-step={s} aria-current={at === s ? "step" : undefined} data-done={done(s) || undefined} onClick={() => onStep(s)}><i>{i + 1}</i>{stepName(s)}</button>)}
        <button data-step="all" aria-current={at === "all" ? "step" : undefined} onClick={() => onStep("all")}>{stepName("all")}</button>
      </nav>
      {at !== "all" && <h2>{ROAD_STEPS.indexOf(at) + 1}. {stepName(at)}</h2>}
      {on("route") && <><div className="tools">
        <button aria-pressed={tool === "road"} onClick={() => choose(tool === "road" ? null : "road")}>{t("roadDraw")}</button>
        <button disabled={!form.pis.length} aria-pressed={tool === "movePi"} onClick={() => choose(tool === "movePi" ? null : "movePi")}>{t("roadMove")}</button>
        <button onClick={onImport} title={t("roadImportTitle")}>{t("roadImport")}</button>
        {more("roadFromLines", "roadZero")}
      </div>
      {(tool === "road" || tool === "movePi") && <p className="hint">{t(tool === "road" ? "roadDrawHint" : "roadMoveHint")}</p>}
      {form.pis.length > 0 ? (
        <div className="grid">
          <table className="digareas pis" aria-label={t("roadPiTable")}>
            <thead><tr><th>{t("roadPiNo")}</th><th>Y</th><th>X</th><th>{t("roadRadius")}</th></tr></thead>
            <tbody>{form.pis.map((p, i) => (
              <tr key={i}><td>S{i + 1}</td>
                {(["x", "y"] as const).map((k) => <td key={k}><Cell label={`S${i + 1} ${k === "x" ? "Y" : "X"}`} value={formatNumber(p[k], 3)} ok={(v) => parseNumber(v) !== null && Number.isFinite(parseNumber(v))} onChange={(v) => setPi(i, { [k]: parseNumber(v)! })} /></td>)}
                <td>{i && i < form.pis.length - 1 ? p.r || (report?.curves.find((c) => c.at === i) ? `(${formatNumber(report.curves.find((c) => c.at === i)!.r, 0)})` : "–") : "–"}</td></tr>
            ))}</tbody>
          </table>
        </div>
      ) : <p className="hint">{t("roadRouteHint")}</p>}</>}
      {on("project") && <>
      <div className="tools">{more("roadNew")}<button disabled={!form.pis.length} onClick={onView} title={t("roadViewTitle")}>{t("roadViewOpen")}</button></div>
      <label className="field">
        {t("roadClass")}
        <select value={form.class} onChange={(e) => set({ class: e.target.value })}>
          {CLASSES.map((c) => <option key={c} value={c}>{t(`roadClass${c}` as MessageKey)}</option>)}
        </select>
      </label>
      <label className="field">
        {t("roadTopo")}
        <select value={form.topo} onChange={(e) => set({ topo: e.target.value })}>
          {TOPO.map(([v, k]) => <option key={v} value={v}>{t(k)}</option>)}
        </select>
      </label>
      <div className="pair">{number("speed", "roadSpeed")}{number("emax", "roadEmax")}</div>
      <label className="field" title={t("roadStartTitle")}>
        {t("roadStart")}
        {input(form.start, t("roadStart"), okValue(parseNumber(form.start) ?? 0), "0", (start) => set(moveStart(form, start)))}
      </label></>}
      {on("route") && form.pis.length > 0 && (
        <details open={form.equations.length > 0 || undefined}>
          <summary data-part="stations">{t("roadEquations")}</summary>
          {form.equations.length > 0 && (
            <div className="points">
              <span>{t("roadBack")}</span><span>{t("roadAhead")}</span><span /><span />
              {form.equations.map((e, i) => {
                const at = parseNumber(e.at) ?? NaN;
                const outside = report && (at <= form.base || at >= form.base + report.length);
                return [
                  <span key={`${i}b`}>{stationInput(e.at, `${i + 1}. ${t("roadBack")}`, false, (at) => setEquation(i, { at }), stationsOf(form, report, i))}</span>,
                  <span key={`${i}a`}>{input(e.ahead, `${i + 1}. ${t("roadAhead")}`, okValue(parseNumber(e.ahead)), "", (ahead) => setEquation(i, { ahead }))}</span>,
                  <span key={`${i}j`} className={outside ? "warn" : undefined}>{outside ? t("roadEquationOutside") : jump(parseNumber(e.ahead), stationsOf(form, report, i).shown(at))}</span>,
                  <button key={`${i}x`} aria-label={`${i + 1}. ${t("roadEquationRemove")}`} title={t("roadEquationRemove")}
                    onClick={() => set({ equations: form.equations.filter((_, k) => k !== i) })}>×</button>,
                  <label key={`${i}d`} className="check name" title={t("roadDecreasingTitle")}>
                    <input type="checkbox" checked={e.decreasing} aria-label={`${i + 1}. ${t("roadDecreasing")}`} onChange={(x) => setEquation(i, { decreasing: x.target.checked })} />
                    {t("roadDecreasing")}
                  </label>,
                ];
              })}
            </div>
          )}
          <div className="tools"><button disabled={!report?.length} onClick={addEquation}>{t("roadEquationAdd")}</button></div>
          <p className="hint">{t("roadEquationHint")}</p>
        </details>
      )}
      {report?.problems.map((p, i) => <p key={i} className="warn" role="alert">{problemText(p)}</p>)}

      {on("curve") && form.pis.length < 3 && <p className="hint">{t("roadCurveNeeds")}</p>}
      {on("curve") && form.pis.length > 2 && (
        <>
          <h2 data-part="curve">{t("roadPis")}</h2>
          {at !== "all" && <div className="tools">{more("roadThrough")}</div>}
          {form.pis.slice(1, -1).map((p, i) => {
            const c = report?.curves.find((c) => c.at === i + 1);
            const name = c ? t("roadPi", String(i + 2), formatNumber((c.delta * 180) / Math.PI, 2), c.t === c.t2 ? formatNumber(c.t, 2) : `${formatNumber(c.t, 2)} / ${formatNumber(c.t2, 2)}`) : t("roadPiPlain", String(i + 2));
            const label = (k: MessageKey) => `S${i + 2} ${t(k)}`;
            const second = opened === i + 1 || !!(p.r2 || p.lm || p.la || p.e2);
            const rate = c && report?.rates[report.curves.indexOf(c)];
            const bank = (k: "e" | "e2", name: MessageKey) => (
              <span className={k} title={t("roadBankTitle")}>
                {input(p[k], label(name), okBank(parseNumber(p[k])), rate ? `e ${formatNumber(rate[k === "e" ? 0 : 1], 1)}` : t(name), (v) => setPi(i + 1, { [k]: v }))}
              </span>
            );
            return (
              <div className="points" key={i}>
                <span className="name">{name}</span>
                {input(p.r, label("roadRadius"), okLength(parseNumber(p.r)), c ? `R ${formatNumber(c.r, 0)}` : t("roadRadius"), (r) => setPi(i + 1, { r }))}
                {input(p.ls, label("roadSpiral"), okLength(parseNumber(p.ls)), c ? `L ${formatNumber(c.ls, 0)}` : t("roadSpiral"), (ls) => setPi(i + 1, { ls }))}
                {input(p.ls2, label("roadSpiralOut"), okLength(parseNumber(p.ls2)), c ? `L ${formatNumber(c.ls2, 0)}` : t("roadSpiralOut"), (ls2) => setPi(i + 1, { ls2 }))}
                <button aria-label={`S${i + 2} ${t("roadRemove")}`} title={t("roadRemove")} onClick={() => set({ pis: form.pis.filter((_, k) => k !== i + 1) })}>×</button>
                {second && (
                  <>
                    {input(p.r2, label("roadRadius2"), okLength(parseNumber(p.r2)), t("roadRadius2"), (r2) => setPi(i + 1, { r2 }))}
                    {input(p.lm, label("roadSpiralMid"), okLength(parseNumber(p.lm)), c ? `L ${formatNumber(c.lm, 0)}` : t("roadSpiralMid"), (lm) => setPi(i + 1, { lm }))}
                    {input(p.la, label("roadArc"), okLength(parseNumber(p.la)), c ? formatNumber(c.m1 - c.sc, 2) : t("roadArc"), (la) => setPi(i + 1, { la }))}
                  </>
                )}
                {bank("e", "roadBank")}
                {second && bank("e2", "roadBank2")}
                <button className={second ? "second" : "second beside"} aria-label={label(second ? "roadSecondRemove" : "roadSecond")} title={t("roadSecondTitle")}
                  onClick={() => (second ? (setSecond(null), setPi(i + 1, { r2: "", lm: "", la: "", e2: "" })) : setSecond(i + 1))}>{t(second ? "roadSecondRemove" : "roadSecond")}</button>
              </div>
            );
          })}
        </>
      )}

      {on("profile") && form.pis.length > 0 && (
        <>
          <h2 data-part="grade">{t("roadProfile")}</h2>
          <div className="points">
            <span>{t("roadStation")}</span><span>{t("roadZ")}</span><span>{t("roadL")}</span><span />
            {pvis.map((p, i) => {
              const edit = (change: Partial<Pvi>) => set({ pvis: movePvi(form, report, i, change) });
              const inner = i > 0 && i < pvis.length - 1;
              return [
                <span key={`${i}s`}>{stationInput(p.s, `${i + 1}. ${t("roadStation")}`, false, (s) => edit({ s }))}</span>,
                <span key={`${i}z`}>{input(p.z, `${i + 1}. ${t("roadZ")}`, okValue(parseNumber(p.z)), "", (z) => edit({ z }))}</span>,
                <span key={`${i}l`}>{inner && input(p.l, `${i + 1}. ${t("roadL")}`, okLength(parseNumber(p.l)), autoL(p.s), (l) => edit({ l }))}</span>,
                inner ? <button key={`${i}x`} aria-label={`${i + 1}. ${t("roadRemove")}`} title={t("roadRemove")} onClick={() => set({ pvis: pvis.filter((_, k) => k !== i) })}>×</button> : <span key={`${i}x`} />,
              ];
            })}
          </div>
          <div className="tools">
            <button disabled={!road || pvis.length < 2} onClick={insertPvi}>{t("roadAddPvi")}</button>
            <button disabled={!form.pvis.length} onClick={() => set({ pvis: [] })}>{t("roadResetPvi")}</button>
          </div>
          {at !== "all" && <div className="tools">{more("roadVertical", "roadFixLevel", "roadBalance")}</div>}
          <p className="hint">{t("roadProfileHint")}</p>
        </>
      )}

      {on("platform") && <details data-part="template" open={at !== "all" || undefined}>
        <summary>{t("roadTemplate")}</summary>
        <div className="pair">{TEMPLATE.filter(([k]) => !SLOPES.includes(k)).map(([k, label, title]) => number(k, label, title))}</div>
        {at !== "all" && <div className="tools">{more("roadParts", "roadTypes")}</div>}
      </details>}
      {on("super") && <section data-part="super" aria-label={t("roadStepSuper")}>
        {at === "all" && <h2>{t("roadStepSuper")}</h2>}
        {check("superelevation", "roadSuper")}
        {check("widening", "roadWiden")}
        {!!report?.curves.length && at !== "all" && <div className="grid"><table className="digareas">
          <thead><tr><th>{t("roadPiNo")}</th><th>R (m)</th><th>{t("roadBankPercent")}</th></tr></thead>
          <tbody>{report.curves.map((c, i) => <tr key={i}><td>S{c.at + 1}</td><td>{formatNumber(c.r, 0)}</td><td><Cell none={report.rates[i] ? `(${formatNumber(report.rates[i][0], 1)})` : "–"} label={`S${c.at + 1} ${t("roadBankPercent")}`} value={form.pis[c.at]?.e || null} ok={(v) => okBank(parseNumber(v))} onChange={(e) => setPi(c.at, { e })} /></td></tr>)}</tbody>
        </table></div>}
        {at !== "all" && <p className="hint">{t("roadBankTitle")}</p>}
      </section>}
      {on("slope") && <section data-part="slope" aria-label={t("roadStepSlope")}>
        {at === "all" && <h2>{t("roadStepSlope")}</h2>}
        <div className="pair">{TEMPLATE.filter(([k]) => SLOPES.includes(k)).map(([k, label, title]) => number(k, label, title))}</div>
        <h3>{t("roadBenches")}</h3>
        <div className="pair">{BENCHES.map(([k, label, title]) => number(k, label, title))}</div>
        {at !== "all" && <><p className="hint">{t("roadSlopeHint")}</p><div className="tools">{more("roadSlopes")}</div></>}
      </section>}

      {on("platform") && <details data-part="layers" open={form.layers.length > 0 || undefined}>
        <summary>{t("roadLayers")}</summary>
        {form.layers.map((l, i) => {
          const label = (k: MessageKey) => `${i + 1}. ${t(k)}`;
          const amount = report?.pavement.layers[i];
          return (
            <div className="points" key={i}>
              <span className="name"><input value={l.name} aria-label={label("roadLayer")} title={label("roadLayer")} onChange={(e) => setLayer(i, { name: e.target.value })} /></span>
              {input(l.thickness, label("roadLayerThickness"), okThickness(parseNumber(l.thickness)), t("roadLayerThickness"), (thickness) => setLayer(i, { thickness }))}
              {input(l.extra, label("roadLayerExtra"), okValue(parseNumber(l.extra) ?? 0), t("roadLayerExtra"), (extra) => setLayer(i, { extra }))}
              {input(l.density, label("roadLayerDensity"), okDensity(parseNumber(l.density)), t("roadLayerDensity"), (density) => setLayer(i, { density }))}
              <button aria-label={label("roadLayerRemove")} title={t("roadLayerRemove")} onClick={() => set({ layers: form.layers.filter((_, k) => k !== i) })}>×</button>
              <label className="check name">
                <input type="checkbox" checked={l.shoulder} aria-label={label("roadLayerShoulder")} onChange={(e) => setLayer(i, { shoulder: e.target.checked })} />
                {t("roadLayerShoulder")}
              </label>
              {amount && <small className="name">{withUnit("area", amount.area, 1)} · {m3(amount.volume)}{amount.mass !== null && ` · ${formatNumber(amount.mass, 1)} t`}</small>}
            </div>
          );
        })}
        {form.layers.length > 0 && <p className="hint">{t("roadLayersHint")}</p>}
        {form.layers.length > 0 && <div className="pair">{number("layerSlope", "roadLayerSlope", "roadLayerSlopeTitle")}</div>}
        {report && report.pavement.rest > 0.05 && <p className="hint">{t("roadLayersRest")}: {m3(report.pavement.rest)}</p>}
        <div className="tools"><button onClick={addLayer}>{t("roadLayerAdd")}</button></div>
      </details>}
      {on("platform") && form.pis.length > 0 && (
        <details data-part="lanes" open={form.laneChanges.length > 0 || undefined}>
          <summary>{t("roadLanesExtra")}</summary>
          {form.laneChanges.map((c, i) => {
            const label = (k: MessageKey) => `${i + 1}. ${t(k)}`;
            const auto = report?.tapers[i];
            const width = (k: "left" | "right", name: MessageKey) => input(c[k], label(name), okValue(parseNumber(c[k]) ?? 0), "0", (v) => setLane(i, { [k]: v }));
            const taper = (k: "in" | "out", name: MessageKey) => input(c[k], label(name), okLength(parseNumber(c[k])), auto === undefined ? t(name) : formatNumber(auto, 1), (v) => setLane(i, { [k]: v }));
            return (
              <div className="points" key={i}>
                <span>{t("roadLaneFrom")}{stationInput(c.s0, label("roadLaneFrom"), false, (s0) => setLane(i, { s0 }))}</span>
                <span>{t("roadLaneTo")}{stationInput(c.s1, label("roadLaneTo"), false, (s1) => setLane(i, { s1 }))}</span>
                <span />
                <button aria-label={label("roadLaneRemove")} title={t("roadLaneRemove")} onClick={() => set({ laneChanges: form.laneChanges.filter((_, k) => k !== i) })}>×</button>
                <span>{t("roadLaneLeft")}{width("left", "roadLaneLeft")}</span>
                <span>{t("roadLaneRight")}{width("right", "roadLaneRight")}</span>
                <span /><span />
                <span>{t("roadTaperIn")}{taper("in", "roadTaperIn")}</span>
                <span>{t("roadTaperOut")}{taper("out", "roadTaperOut")}</span>
              </div>
            );
          })}
          <p className="hint">{t("roadLanesHint")}</p>
          <div className="tools"><button disabled={!report?.length} onClick={addLane}>{t("roadLaneAdd")}</button></div>
        </details>
      )}

      {!road && (["cross", "volume", "mass", "check"] as RoadStep[]).includes(at) && <p className="hint">{t("roadNotYet")}</p>}
      {road && report && at === "cross" && (
        <section data-part="cross" aria-label={t("roadStepCross")}>
          <label className="field">{t("roadKm")}{stationInput(form.station, t("roadKm"), true, (v) => set({ station: v }))}</label>
          <div className="tools"><button onClick={() => step(-1)}>{t("roadPrev")}</button><button onClick={() => step(1)}>{t("roadNext")}</button>{more("roadCross")}</div>
          {report.cross && table([[t("terrainCutArea"), m2(report.cross.cut)], [t("terrainFillArea"), m2(report.cross.fill)]])}
          <StationTable road={road} st={st} station={station} volumes={false} onPick={(s) => set({ station: formatPlain(s, 2) })} />
        </section>
      )}
      {road && report && at === "mass" && (
        <section data-part="mass" aria-label={t("roadStepMass")}>
          <p className="hint">{t("roadMassHint")}</p>
          <div className="pair">{number("compaction", "roadCompaction", "roadCompactionTitle")}</div>
          {table([[t("terrainCut"), m3(report.cut)], [t("terrainFill"), m3(report.fill)], [t(report.balance >= 0 ? "roadSurplus" : "roadShortage"), m3(Math.abs(report.balance))]])}
          <div className="tools">{more("roadDepots", "roadBalance")}</div>
        </section>
      )}
      {road && report && on("volume") && (
        <>
          <h2 data-part="volume">{t("roadEarthwork")}</h2>
          <div className="pair">{number("interval", "roadInterval")}{number("compaction", "roadCompaction", "roadCompactionTitle")}</div>
          {check("curveCorrection", "roadCorrection", "roadCorrectionTitle")}
          {table([
            [t("roadLength"), `${formatNumber(report.length, 2)} m`], [t("terrainCut"), m3(report.cut)], [t("terrainFill"), m3(report.fill)],
            ...(report.used.topsoil > 0 ? [[t("roadStrip"), m3(report.strip)] as [string, ReactNode]] : []),
            [t(report.balance >= 0 ? "roadSurplus" : "roadShortage"), m3(Math.abs(report.balance))], [t("roadSections"), formatCount(report.sections)],
            ...(report.passing !== null ? [[t("roadPassing"), `%${formatNumber(report.passing, 0)}`] as [string, ReactNode]] : []),
          ])}
          {report.open > 0 && <p className="warn">{t("roadOpen", formatCount(report.open))}</p>}
          {report.missing > 0 && <p className="warn">{t("roadMissing", formatCount(report.missing))}</p>}
          <label className="field">
            {t("roadKm")}
            {stationInput(form.station, t("roadKm"), true, (v) => set({ station: v }))}
          </label>
          <div className="tools">
            <button onClick={() => step(-1)}>{t("roadPrev")}</button>
            <button onClick={() => step(1)}>{t("roadNext")}</button>
          </div>
          {report.cross && table([[t("terrainCutArea"), m2(report.cross.cut)], [t("terrainFillArea"), m2(report.cross.fill)],
            ...(report.used.topsoil > 0 ? [[t("roadStripArea"), m2(report.cross.strip)] as [string, ReactNode]] : [])])}
          {at !== "all" && <StationTable road={road} st={st} station={station} volumes onPick={(s) => set({ station: formatPlain(s, 2) })} />}
          <div className="tools">
            <button onClick={copy}>{t("roadCopyTable")}</button>
            <button disabled={working} onClick={onSave} title={t("roadSaveTitle")}>{t("roadSave")}</button>
            <button onClick={() => set(EMPTY_ROAD)}>{t("roadDelete")}</button>
          </div>
        </>
      )}
      {road && report && on("check") && (
        <>
          <h2 data-part="check">{t("roadIssues")} {report.issues.length > 0 && <small>{formatCount(report.issues.length)}</small>}</h2>
          {!report.issues.length && <p>{t("roadNoIssues")}</p>}
          <ul className="issues">
            {report.issues.map((q, i) => (
              <li key={i}>
                <button onClick={() => set({ station: formatPlain(q.s0, 2) })}>
                  <strong className={q.severity === "info" ? "" : "warn"}>{t(SEVERITY[q.severity])}</strong> {ruleText(q)}
                  <small>{km(st.shown(q.s0))}{q.s1 - q.s0 > 0.5 && ` – ${km(st.back(q.s1) ?? st.shown(q.s1))}`} · {q.reference}</small>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {!road && form.pis.length > 0 && <div className="tools"><button onClick={() => set(EMPTY_ROAD)}>{t("roadDelete")}</button></div>}
      {at !== "all" && (() => {
        const i = ROAD_STEPS.indexOf(at);
        return <div className="tools steprow">
          <button disabled={!i} onClick={() => onStep(ROAD_STEPS[i - 1])}>← {i ? stepName(ROAD_STEPS[i - 1]) : ""}</button>
          <button className="primary" disabled={i === ROAD_STEPS.length - 1} onClick={() => onStep(ROAD_STEPS[i + 1])}>{i < ROAD_STEPS.length - 1 ? stepName(ROAD_STEPS[i + 1]) : ""} →</button>
        </div>;
      })()}
    </>
  );
}
