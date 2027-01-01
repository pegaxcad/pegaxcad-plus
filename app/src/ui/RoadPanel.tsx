import { useState } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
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
export function moveStart(f: RoadForm, start: string): Partial<RoadForm> {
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
export const BENCHES: [RoadNumber, MessageKey, MessageKey?][] = [
  ["cutBenchHeight", "roadCutBench", "roadCutBenchTitle"], ["cutBenchWidth", "roadCutBenchWidth"], ["fillBenchHeight", "roadFillBench", "roadFillBenchTitle"],
  ["fillBenchWidth", "roadFillBenchWidth"], ["benchSlope", "roadBenchSlope", "roadBenchSlopeTitle"],
];
/** Eklenen tabakanın ilk değerleri: ad, kalınlık, birim ağırlık, bankete de serilir mi. */
const LAYERS: [MessageKey, number, number, boolean][] = [
  ["roadLayerWearing", 0.05, 2.4, false], ["roadLayerBinder", 0.06, 2.4, false], ["roadLayerBase", 0.1, 2.35, false], ["roadLayerGranular", 0.2, 2.2, true], ["roadLayerSubbase", 0.2, 2.1, true],
];
export const TOPO: [string, MessageKey][] = [["flat", "roadFlat"], ["rolling", "roadRolling"], ["mountain", "roadMountain"]];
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

interface RoutesProps {
  routes: Route[];
  /** seçilenin sırası, yoksa −1 */
  at: number;
  use(r: Route): void;
}
/** LandXML dosyasındaki güzergâhlar. */
export const Routes = ({ routes, at, use }: RoutesProps) => (
  <section aria-label={t("roadRoutes")}>
    <h2>{t("roadRoutes")} <small>{formatCount(routes.length)}</small></h2>
    <ul className="issues">
      {routes.map((r, i) => (
        <li key={i}>
          <button disabled={!!r.obstacle} aria-pressed={i === at} onClick={() => use(r)}>
            <strong>{r.name || t("roadRouteUnnamed")}</strong>{r.profile && ` · ${r.profile}`}
            {(r.obstacle ? [r.obstacle] : r.remarks).map((n, k) => <small key={k} className={r.obstacle ? "warn" : undefined}>{routeNote(n)}</small>)}
          </button>
        </li>
      ))}
    </ul>
  </section>
);

export type RoadPart = "grade" | "template" | "layers" | "ditch";
interface Props {
  part: RoadPart;
  form: RoadForm;
  report: RoadReport | null;
  road: Road | null;
  set(change: Partial<RoadForm>): void;
}
/** Yolun boy kesit, tip kesit, tabaka ve hendek alanları: her biri kendi iletişim kutusundadır. */
export function RoadPanel({ part, form, report, road, set }: Props) {
  const used = report?.used;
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
  const number = (k: RoadNumber, label: MessageKey, title?: MessageKey) => (
    <label className="field" key={k} title={title && t(title)}>
      {t(label)}
      {input(form.numbers[k], t(label), okNumber(k, parseNumber(form.numbers[k])), used ? formatNumber(used[k], used[k] % 1 ? 2 : 0) : "",
        (v) => set({ numbers: { ...form.numbers, [k]: v } }))}
    </label>
  );
  const pvis = pvisOf(form, report);
  const insertPvi = () => {
    const next = addPvi(form, report, road);
    if (next) set({ pvis: next.pvis });
  };
  const autoL = (s: string) => {
    const v = parseNumber(s);
    const p = v === null ? undefined : report?.pvis.find((p) => Math.abs(p.s - v) < 0.01);
    return p ? formatNumber(p.l, 1) : "";
  };
  const setLayer = (i: number, change: Partial<RoadForm["layers"][number]>) => set({ layers: form.layers.map((l, k) => (k === i ? { ...l, ...change } : l)) });
  const addLayer = () => {
    const [name, thickness, density, shoulder] = LAYERS[Math.min(form.layers.length, LAYERS.length - 1)];
    set({ layers: [...form.layers, { name: t(name), thickness: formatExact(thickness), shoulder, extra: "", density: formatExact(density) }] });
  };
  const m3 = (v: number) => withUnit("volume", v, 1);
  const fields = (l: typeof TEMPLATE) => <div className="pair">{l.map(([k, label, title]) => number(k, label, title))}</div>;

  if (part === "template") return <section data-part="template">{fields(TEMPLATE.filter(([k]) => !SLOPES.includes(k)))}</section>;
  if (part === "ditch") return (
    <section data-part="slope">
      {fields(TEMPLATE.filter(([k]) => SLOPES.includes(k)))}
      <h3>{t("roadBenches")}</h3>
      {fields(BENCHES)}
      <p className="hint">{t("roadSlopeHint")}</p>
    </section>
  );
  if (part === "grade") return (
    <section data-part="grade">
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
      <p className="hint">{t("roadProfileHint")}</p>
    </section>
  );
  return (
    <section data-part="layers">
      <h3>{t("roadLayers")}</h3>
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
    </section>
  );
}
