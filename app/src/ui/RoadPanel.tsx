import { useState, type ReactNode } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
import { ROAD_NUMBERS, type Road, type RoadNumber, type RoadReport, type RoadSettings, type Route, type RouteNote } from "./api";

type Pvi = { s: string; z: string; l: string };
/** Yol ayarlarının yazılı hali. */
export interface RoadForm {
  pis: { x: number; y: number; r: string; ls: string; ls2: string; r2: string; lm: string; la: string }[];
  /** yolun başındaki istasyon; boşsa 0. `pvis` ve `station` buna göredir */
  start: string;
  /** istasyonların şimdi göre yazılı olduğu başlangıç; `start` geçersizken son geçerlisi */
  base: number;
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
export const plainPi = (x: number, y: number) => ({ x, y, r: "", ls: "", ls2: "", r2: "", lm: "", la: "" });
export const EMPTY_ROAD: RoadForm = {
  pis: [], start: "", base: 0, pvis: [], class: "2", topo: "rolling", numbers: Object.fromEntries(ROAD_NUMBERS.map((k) => [k, ""])) as Record<RoadNumber, string>,
  station: "", superelevation: true, widening: true, curveCorrection: false,
};

/** Sıfır anlamlı olanlar; ötekiler artı olmalı. */
const ZERO: RoadNumber[] = ["median", "shoulder", "crossfall", "pavement", "ditchDepth", "ditchWidth", "ditchSlope", "cutSlope", "fillSlope"];
const okNumber = (k: RoadNumber, v: number | null) => v === null || (ZERO.includes(k) ? v >= 0 : v > 0);
const CURVE = ["r", "ls", "ls2", "r2", "lm", "la"] as const;
type CurveField = (typeof CURVE)[number];
const okLength = (v: number | null) => v === null || v >= 0;
const okValue = (v: number | null) => v !== null && Number.isFinite(v);

/** Alanlardan biri geçersizse undefined; yol yoksa null. */
export function roadSettings(f: RoadForm): RoadSettings | null | undefined {
  if (!f.pis.length) return null;
  const numbers = ROAD_NUMBERS.map((k) => [k, parseNumber(f.numbers[k])] as const);
  const pis = f.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: parseNumber(p[k]) }), {} as Record<CurveField, number | null>) }));
  const start = parseNumber(f.start) ?? 0;
  const pvis = f.pvis.map((p) => ({ s: parseNumber(p.s), z: parseNumber(p.z), l: parseNumber(p.l) }));
  const station = parseNumber(f.station);
  if (!numbers.every(([k, v]) => okNumber(k, v)) || !pis.every((p) => CURVE.every((k) => okLength(p[k]))) || !okValue(start)) return undefined;
  if (!pvis.every((p) => okValue(p.s) && okValue(p.z) && okLength(p.l)) || (station !== null && !okValue(station))) return undefined;
  return {
    ...(Object.fromEntries(numbers) as Record<RoadNumber, number | null>),
    pis, start, pvis: pvis as RoadSettings["pvis"], class: f.class, topo: f.topo, station,
    superelevation: f.superelevation, widening: f.widening, curveCorrection: f.curveCorrection,
  };
}

const lines = (r: Pick<RoadSettings, "pis" | "pvis" | "start">): Pick<RoadForm, "pis" | "pvis" | "start" | "base"> => ({
  pis: r.pis.map((p) => ({ x: p.x, y: p.y, ...CURVE.reduce((o, k) => ({ ...o, [k]: formatExact(p[k]) }), {} as Record<CurveField, string>) })),
  start: r.start ? formatExact(r.start) : "",
  base: r.start,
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
  return { start, base: to, pvis: f.pvis.map((p) => ({ ...p, s: move(p.s) })), station: move(f.station) };
}

/** 1+234,56; başlangıçtan önce −0+020,00 */
export function km(s: number): string {
  if (s <= -0.005) return `−${km(-s)}`;
  const m = Math.round(Math.abs(s) * 100) / 100;
  const k = Math.floor(m / 1000);
  return `${k}+${formatPlain(m - k * 1000, 2).padStart(6, "0")}`;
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
  ["ditchSlope", "roadDitchSlope"], ["pavement", "roadPavement", "roadPavementTitle"],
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
export const routeNote = (n: RouteNote) => t(`route_${n.kind}` as MessageKey, km(n.s ?? 0), formatNumber(n.distance ?? 0, 3), n.name ?? "");

/** Güzergâhı yola koyar; genişlik, hız gibi ayarlar kalır. */
export const withRoute = (f: RoadForm, r: Route): RoadForm => ({ ...f, ...lines(r), station: "" });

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
    const head = [t("roadStation"), t("terrainGround"), t("roadRed"), t("terrainCutArea"), t("terrainFillArea"), t("terrainCut"), t("terrainFill"), t("roadCumCut"), t("roadCumFill"), t("roadMassLabel")];
    const rows = (road?.rows ?? []).map(([s, g, z, ca, fa, cv, fv, mass]) => {
      cut += cv;
      fill += fv;
      return [km(s), ...[g, z, ca, fa, cv, fv, cut, fill, mass].map((v) => (v === v ? formatPlain(v, 3) : ""))];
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
      {report?.problems.map((p, i) => <p key={i} className="warn" role="alert">{problemText(p)}</p>)}

      {form.pis.length > 2 && (
        <>
          <h2>{t("roadPis")}</h2>
          {form.pis.slice(1, -1).map((p, i) => {
            const c = report?.curves.find((c) => c.at === i + 1);
            const name = c ? t("roadPi", String(i + 2), formatNumber((c.delta * 180) / Math.PI, 2), c.t === c.t2 ? formatNumber(c.t, 2) : `${formatNumber(c.t, 2)} / ${formatNumber(c.t2, 2)}`) : t("roadPiPlain", String(i + 2));
            const second = opened === i + 1 || !!(p.r2 || p.lm || p.la);
            const label = (k: MessageKey) => `S${i + 2} ${t(k)}`;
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
                <button className="second" aria-label={label(second ? "roadSecondRemove" : "roadSecond")} title={t("roadSecondTitle")}
                  onClick={() => (second ? (setSecond(null), setPi(i + 1, { r2: "", lm: "", la: "" })) : setSecond(i + 1))}>{t(second ? "roadSecondRemove" : "roadSecond")}</button>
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
                <span key={`${i}s`}>{input(p.s, `${i + 1}. ${t("roadStation")}`, okValue(parseNumber(p.s)), "", (s) => edit({ s }))}</span>,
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
            [t(report.balance >= 0 ? "roadSurplus" : "roadShortage"), m3(Math.abs(report.balance))], [t("roadSections"), formatCount(report.sections)],
          ])}
          {report.open > 0 && <p className="warn">{t("roadOpen", formatCount(report.open))}</p>}
          {report.missing > 0 && <p className="warn">{t("roadMissing", formatCount(report.missing))}</p>}
          <label className="field">
            {t("roadKm")}
            {input(form.station, t("roadKm"), form.station === "" || okValue(parseNumber(form.station)), "", (v) => set({ station: v }))}
          </label>
          <div className="tools">
            <button onClick={() => step(-1)}>{t("roadPrev")}</button>
            <button onClick={() => step(1)}>{t("roadNext")}</button>
          </div>
          {report.cross && table([[t("terrainCutArea"), m2(report.cross.cut)], [t("terrainFillArea"), m2(report.cross.fill)]])}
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
                  <small>{km(q.s0)}{q.s1 - q.s0 > 0.5 && ` – ${km(q.s1)}`} · {q.reference}</small>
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
