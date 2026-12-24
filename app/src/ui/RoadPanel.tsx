import { useState, type ReactNode } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
import { ROAD_NUMBERS, type Road, type RoadNumber, type RoadReport, type RoadSettings, type Route, type RouteNote } from "./api";
import { Stations } from "./stations";

type Pvi = { s: string; z: string; l: string };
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
  class: string;
  topo: string;
  numbers: Record<RoadNumber, string>;
  station: string;
  superelevation: boolean;
  widening: boolean;
  curveCorrection: boolean;
}
/** Tek daireli some noktası; yarıçap ve klotoid önerilir. */
export const plainPi = (x: number, y: number) => ({ x, y, r: "", ls: "", ls2: "", r2: "", lm: "", la: "", e: "", e2: "" });
export const EMPTY_ROAD: RoadForm = {
  pis: [], start: "", base: 0, equations: [], pvis: [], class: "2", topo: "rolling", numbers: Object.fromEntries(ROAD_NUMBERS.map((k) => [k, ""])) as Record<RoadNumber, string>,
  station: "", superelevation: true, widening: true, curveCorrection: false,
};

/** Sıfır anlamlı olanlar; ötekiler artı olmalı. */
const ZERO: RoadNumber[] = ["median", "shoulder", "crossfall", "pavement", "ditchDepth", "ditchWidth", "ditchSlope", "cutSlope", "fillSlope", "topsoil"];
/** Palye yüksekliği 0 olabilir; çekirdek 0,5 m'den küçük basamak yapmaz. */
const BENCH: RoadNumber[] = ["cutBenchHeight", "cutBenchWidth", "fillBenchHeight", "fillBenchWidth"];
const okNumber = (k: RoadNumber, v: number | null) =>
  v === null || (k === "benchSlope" ? Math.abs(v) <= 50 : BENCH.includes(k) ? v >= 0.5 || (v === 0 && k.endsWith("Height")) : ZERO.includes(k) ? v >= 0 : v > 0);
const CURVE = ["r", "ls", "ls2", "r2", "lm", "la", "e", "e2"] as const;
type CurveField = (typeof CURVE)[number];
const okLength = (v: number | null) => v === null || v >= 0;
/** dever, % */
const okBank = (v: number | null) => v === null || (v >= 0 && v <= 15);
const okValue = (v: number | null) => v !== null && Number.isFinite(v);

/** Alanlardan biri geçersizse undefined; yol yoksa null. */
export function roadSettings(f: RoadForm): RoadSettings | null | undefined {
  if (!f.pis.length) return null;
  const numbers = ROAD_NUMBERS.map((k) => [k, parseNumber(f.numbers[k])] as const);
  const pis = f.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: parseNumber(p[k]) }), {} as Record<CurveField, number | null>) }));
  const start = parseNumber(f.start) ?? 0;
  const pvis = f.pvis.map((p) => ({ s: parseNumber(p.s), z: parseNumber(p.z), l: parseNumber(p.l) }));
  const station = parseNumber(f.station);
  const equations = f.equations.map((e) => ({ at: parseNumber(e.at), ahead: parseNumber(e.ahead), decreasing: e.decreasing }));
  if (!equations.every((e) => okValue(e.at) && okValue(e.ahead))) return undefined;
  if (!numbers.every(([k, v]) => okNumber(k, v)) || !pis.every((p) => CURVE.every((k) => okLength(p[k])) && okBank(p.e) && okBank(p.e2)) || !okValue(start)) return undefined;
  if (!pvis.every((p) => okValue(p.s) && okValue(p.z) && okLength(p.l)) || (station !== null && !okValue(station))) return undefined;
  return {
    ...(Object.fromEntries(numbers) as Record<RoadNumber, number | null>),
    pis, start, equations: equations as RoadSettings["equations"], pvis: pvis as RoadSettings["pvis"], class: f.class, topo: f.topo, station,
    superelevation: f.superelevation, widening: f.widening, curveCorrection: f.curveCorrection,
  };
}

const lines = (r: Pick<RoadSettings, "pis" | "pvis" | "start" | "equations">): Pick<RoadForm, "pis" | "pvis" | "start" | "base" | "equations"> => ({
  pis: r.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: formatExact(p[k]) }), {} as Record<CurveField, string>) })),
  start: r.start ? formatExact(r.start) : "",
  base: r.start,
  equations: r.equations.map((e) => ({ at: formatExact(e.at), ahead: formatExact(e.ahead), decreasing: e.decreasing })),
  pvis: r.pvis.map((p) => ({ s: formatExact(p.s), z: formatExact(p.z), l: formatExact(p.l) })),
});
/** `roadSettings`'in tersi. */
export function roadForm(r: RoadSettings | null): RoadForm {
  if (!r) return EMPTY_ROAD;
  return {
    ...lines(r),
    class: r.class, topo: r.topo, numbers: Object.fromEntries(ROAD_NUMBERS.map((k) => [k, formatExact(r[k])])) as Record<RoadNumber, string>,
    station: formatExact(r.station), superelevation: r.superelevation, widening: r.widening, curveCorrection: r.curveCorrection,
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
  return { start, base: to, equations: f.equations.map((e) => ({ ...e, at: move(e.at) })), pvis: f.pvis.map((p) => ({ ...p, s: move(p.s) })), station: move(f.station) };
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
const BENCHES: [RoadNumber, MessageKey, MessageKey?][] = [
  ["cutBenchHeight", "roadCutBench", "roadCutBenchTitle"], ["cutBenchWidth", "roadCutBenchWidth"], ["fillBenchHeight", "roadFillBench", "roadFillBenchTitle"],
  ["fillBenchWidth", "roadFillBenchWidth"], ["benchSlope", "roadBenchSlope", "roadBenchSlopeTitle"],
];
const CLASSES = ["B", "1", "2", "3", "4", "CB", "CI", "KB", "KI"];
const TOPO: [string, MessageKey][] = [["flat", "roadFlat"], ["rolling", "roadRolling"], ["mountain", "roadMountain"]];
const SEVERITY: Record<string, MessageKey> = { error: "roadError", warning: "roadWarning", info: "roadInfo" };
const short = (v: number | null) => (v === null ? "–" : formatNumber(v, Math.abs(v) < 1 ? 2 : Math.abs(v) < 100 ? 1 : 0));

/** Bir problemin yerleri: some noktaları S1…, kırmızı çizgi noktaları 1…; `at` 0'dan sayılır. */
function problemText(p: RoadReport["problems"][number]): string {
  const at = p.at ?? 0;
  return t(`roadP_${p.kind}` as MessageKey, String(at + 1), String(at + 2), formatNumber(p.missing ?? p.max ?? 0, p.max === undefined ? 1 : 2));
}

/** Dosyadaki güzergâhın alınamama nedeni ya da notu. */
export const routeNote = (n: RouteNote) => t(`route_${n.kind}` as MessageKey, km(n.s ?? 0), formatNumber(n.distance ?? 0, 3), n.name ?? "", String(n.count ?? 0));

/** Güzergâhı yola koyar; genişlik, hız gibi ayarlar kalır. */
export const withRoute = (f: RoadForm, r: Route): RoadForm => ({ ...f, ...lines(r), station: "" });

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
  table(rows: [string, ReactNode][]): ReactNode;
}

export function RoadPanel({ form, report, road, working, tool, choose, set, onSave, onImport, table }: Props) {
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
  const addPvi = () => {
    if (!road || pvis.length < 2) return;
    // en geniş aralığın ortasına, şimdiki kırmızı çizginin üstüne
    const s = pvis.map((p) => parseNumber(p.s) ?? 0);
    let at = 1;
    for (let i = 2; i < s.length; i++) if (s[i] - s[i - 1] > s[at] - s[at - 1]) at = i;
    const mid = (s[at] + s[at - 1]) / 2;
    const k = Math.max(0, road.profile.d.findIndex((d) => d >= mid));
    const p = { s: formatPlain(mid, 2), z: formatPlain(road.profile.reference[k], 2), l: "" };
    set({ pvis: [...pvis.slice(0, at), p, ...pvis.slice(at)] });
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
  const copy = () => {
    let [cut, fill] = [0, 0];
    const head = [t("roadStation"), t("terrainGround"), t("roadRed"), t("terrainCutArea"), t("terrainFillArea"), t("terrainCut"), t("terrainFill"), t("roadCumCut"), t("roadCumFill"), t("roadMassLabel"), t("roadStripArea"), t("roadStrip")];
    const rows = (road?.rows ?? []).map(([s, g, z, ca, fa, cv, fv, mass, sa, sv]) => {
      cut += cv;
      fill += fv;
      return [kmAt(st, s), ...[g, z, ca, fa, cv, fv, cut, fill, mass, sa, sv].map((v) => (v === v ? formatPlain(v, 3) : ""))];
    });
    void navigator.clipboard.writeText([head, ...rows].map((r) => r.join("\t")).join("\n"));
  };
  const m3 = (v: number) => `${formatNumber(v, 1)} m³`;
  const m2 = (v: number) => `${formatNumber(v, 2)} m²`;

  return (
    <>
      <h2>{t("road")}</h2>
      <div className="tools">
        <button aria-pressed={tool === "road"} onClick={() => choose(tool === "road" ? null : "road")}>{t("roadDraw")}</button>
        <button disabled={!form.pis.length} aria-pressed={tool === "movePi"} onClick={() => choose(tool === "movePi" ? null : "movePi")}>{t("roadMove")}</button>
        <button onClick={onImport} title={t("roadImportTitle")}>{t("roadImport")}</button>
      </div>
      {(tool === "road" || tool === "movePi") && <p className="hint">{t(tool === "road" ? "roadDrawHint" : "roadMoveHint")}</p>}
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
      </label>
      {form.pis.length > 0 && (
        <details open={form.equations.length > 0 || undefined}>
          <summary>{t("roadEquations")}</summary>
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

      {form.pis.length > 2 && (
        <>
          <h2>{t("roadPis")}</h2>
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

      {form.pis.length > 0 && (
        <>
          <h2>{t("roadProfile")}</h2>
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
            <button disabled={!road || pvis.length < 2} onClick={addPvi}>{t("roadAddPvi")}</button>
            <button disabled={!form.pvis.length} onClick={() => set({ pvis: [] })}>{t("roadResetPvi")}</button>
          </div>
          <p className="hint">{t("roadProfileHint")}</p>
        </>
      )}

      <details>
        <summary>{t("roadTemplate")}</summary>
        <div className="pair">{TEMPLATE.map(([k, label, title]) => number(k, label, title))}</div>
        <h3>{t("roadBenches")}</h3>
        <div className="pair">{BENCHES.map(([k, label, title]) => number(k, label, title))}</div>
        {check("superelevation", "roadSuper")}
        {check("widening", "roadWiden")}
      </details>

      {road && report && (
        <>
          <h2>{t("roadEarthwork")}</h2>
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
          <div className="tools">
            <button onClick={copy}>{t("roadCopyTable")}</button>
            <button disabled={working} onClick={onSave} title={t("roadSaveTitle")}>{t("roadSave")}</button>
            <button onClick={() => set(EMPTY_ROAD)}>{t("roadDelete")}</button>
          </div>
          <h2>{t("roadIssues")} {report.issues.length > 0 && <small>{formatCount(report.issues.length)}</small>}</h2>
          {!report.issues.length && <p>{t("roadNoIssues")}</p>}
          <ul className="issues">
            {report.issues.map((q, i) => (
              <li key={i}>
                <button onClick={() => set({ station: formatPlain(q.s0, 2) })}>
                  <strong className={q.severity === "info" ? "" : "warn"}>{t(SEVERITY[q.severity])}</strong> {t(`roadR_${q.rule}` as MessageKey, ...q.values.map(short))}
                  <small>{km(st.shown(q.s0))}{q.s1 - q.s0 > 0.5 && ` – ${km(st.back(q.s1) ?? st.shown(q.s1))}`} · {q.reference}</small>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {!road && form.pis.length > 0 && <div className="tools"><button onClick={() => set(EMPTY_ROAD)}>{t("roadDelete")}</button></div>}
    </>
  );
}
