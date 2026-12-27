/** Yolun iş sayfaları: sıfır çizgisi, ölçüden eksen, düşey some, kot sabitleme, parçalar, şev kuralları, tipler, yol ağı, seçenekler, depo, yapılmış yol, kamulaştırma. Hesabı `pegax_project::road`'dadır. */
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
import {
  errorText, pickOutput, roadBalance, writeText, roadJob, type NamedRoad, type P2, type P3, type RoadLine, type RoadMore, type RoadPart, type RoadReport, type RoadSettings, type RoadType, type Section, type SlopeLimit, type SlopeRule, type Stratum,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, csv, Field, Num, Table, Text } from "./form";
import { Icon } from "./icons";
import { km, movePvi, pvisOf, ruleText, stationsOf, type RoadForm } from "./RoadPanel";
import type { Stations } from "./stations";
import { SectionChart, valueAt } from "./SectionChart";
import { withUnit } from "./units";

export const ROAD_PAGES = {
  vertical: "c_roadVertical", fixed: "c_roadFixLevel", parts: "c_roadParts", slopes: "c_roadSlopes", types: "c_roadTypes", link: "c_roadLink", split: "c_roadSplit", join: "c_roadJoin", options: "c_roadOptions", depots: "c_roadDepots",
  asBuilt: "c_roadAsBuilt", expropriate: "c_roadExpropriate", zero: "c_roadZero", fit: "c_roadFit", through: "c_roadThrough",
} as const satisfies Record<string, MessageKey>;
export type RoadPage = "" | keyof typeof ROAD_PAGES;

/** `pegax_calc::bands` */
export type Band = "curve" | "superelevation" | "vertical" | "sight" | "water";
export type Fix = { kind: "length"; pvi: number; l: number } | { kind: "radius"; pi: number; r: number };
export interface BandCell { s0: number; s1: number; severity: "info" | "warning" | "error" | null; issues: number[]; value: number | null; fix: Fix | null }
export type Bands = { band: Band; cells: BandCell[] }[];
export interface Strip { rows: { s: number; rules: [number[], number[]]; walls: [number, number]; cut: [boolean, boolean] }[]; classes: number[]; rules: SlopeRule[] }

const BANDS: Record<Band, MessageKey> = { curve: "bandCurve", superelevation: "bandSuper", vertical: "bandVertical", sight: "bandSight", water: "bandWater" };
/** kuralların renkleri, sırayla */
const RULES = ["#8d99ae", "#d6975c", "#4cc9f0", "#5fbf6a", "#b388eb", "#e8c547", "#ef7d8b", "#58b8a8"];
const WALL = "#ff5c5c";
const [LEFT, RIGHT] = [58, 10];

/** Hatayı kaldıran ölçüyü yola koyar. */
export function applyFix(f: RoadForm, r: RoadReport, fix: Fix): Partial<RoadForm> {
  if (fix.kind === "radius") return { pis: f.pis.map((p, i) => (i === fix.pi ? { ...p, r: formatExact(fix.r) } : p)) };
  return { pvis: pvisOf(f, r).map((p, i) => (i === fix.pvi ? { ...p, l: formatExact(fix.l), k: undefined } : p)) };
}
export const fixText = (f: Fix) => t(f.kind === "length" ? "roadFixLength" : "roadFixRadius", formatNumber(f.kind === "length" ? f.l : f.r, 0));

/** Boy kesitin altındaki uygunluk bantları; tıklanınca kural ve düzeltmesi. */
export function BandRows({ bands, report, stations, station, onFix, onGo, onHover }: { bands: Bands; report: RoadReport; stations: Stations; station: number | null; onFix(f: Fix): void; onGo(s: number): void; onHover(s: number | null): void }) {
  const [at, setAt] = useState<[Band, number] | null>(null);
  const [s0, length] = [stations.regions[0]?.from ?? 0, report.length || 1];
  const pos = (s: number) => `${Math.min(100, Math.max(0, ((s - s0) / length) * 100))}%`;
  const cell = at && bands.find((b) => b.band === at[0])?.cells[at[1]];
  /** düz yer: kurpsuz kesim, düz eğim ya da kurala uyan su akışı; bandı boş kalır */
  const straight = (b: Band, c: BandCell) => (b === "curve" ? c.value === null : b === "vertical" ? !report.pvis.some((p) => p.l > 0 && p.s > c.s0 && p.s < c.s1) : b === "water" && !c.severity);
  const value = (b: Band, v: number | null) => (v === null ? "" : b === "curve" ? `R ${formatNumber(v, 0)}` : b === "superelevation" || b === "water" ? `%${formatNumber(v, 1)}` : b === "vertical" ? `K ${formatNumber(v, 1)}` : formatNumber(v, 0));
  return (
    <section className="bands" aria-label={t("roadBands")} style={{ "--left": `${LEFT}px`, "--right": `${RIGHT}px` } as React.CSSProperties}>
      {bands.map(({ band, cells }) => (
        <div className="band" key={band} role="group" aria-label={t(BANDS[band])}>
          <span>{t(BANDS[band])}</span>
          <div onPointerLeave={() => onHover(null)} onPointerMove={(e) => { const b = e.currentTarget.getBoundingClientRect(); onHover(s0 + ((e.clientX - b.left) / b.width) * length); }}>
            {cells.map((c, i) => (
              <button key={i} data-severity={c.severity ?? "none"} data-plain={(straight(band, c) && !c.severity) || undefined} aria-pressed={at?.[0] === band && at[1] === i} style={{ left: pos(c.s0), width: `calc(${pos(c.s1)} - ${pos(c.s0)})` }}
                aria-label={`${t(BANDS[band])} ${km(stations.shown(c.s0))} – ${km(stations.shown(c.s1))} ${straight(band, c) ? "" : value(band, c.value)}`} title={c.issues.map((k) => ruleText(report.issues[k])).join("\n") || t("roadBandOk")}
                onClick={() => (setAt(at?.[0] === band && at[1] === i ? null : [band, i]), onGo((c.s0 + c.s1) / 2))}><i>{straight(band, c) ? "" : band === "water" ? t("bandFlat", formatNumber(c.value ?? 0, 2)) : value(band, c.value)}</i></button>
            ))}
            {station !== null && <b style={{ left: pos(station) }} />}
          </div>
        </div>
      ))}
      {at && cell && (
        <div className="bandnote" role="status" data-severity={cell.severity ?? "none"}>
          <strong>{t(BANDS[at[0]])} · {km(stations.shown(cell.s0))} – {km(stations.shown(cell.s1))}</strong>
          {cell.issues.length ? cell.issues.map((k) => <p key={k}>{ruleText(report.issues[k])} <small>KGM 2022, {report.issues[k].reference}</small></p>) : <p>{t("roadBandOk")}</p>}
          {cell.fix && <button className="primary" onClick={() => (onFix(cell.fix!), setAt(null))}>{fixText(cell.fix)}</button>}
        </div>
      )}
    </section>
  );
}

/** Hangi km'de hangi şev: sol ve sağ yan. */
export function RuleStrip({ strip, stations, length }: { strip: Strip; stations: Stations; length: number }) {
  const s0 = stations.regions[0]?.from ?? 0;
  const side = (k: 0 | 1) => {
    const out: { from: number; to: number; rule: number; wall: number }[] = [];
    strip.rows.forEach((r, i) => {
      const from = i ? (strip.rows[i - 1].s + r.s) / 2 : r.s;
      const to = i + 1 < strip.rows.length ? (r.s + strip.rows[i + 1].s) / 2 : r.s;
      // birden çok kural uygulanınca en alttaki (ilk) gösterilir, hepsi ipucunda
      const rule = r.rules[k][0] ?? -1;
      const last = out.at(-1);
      if (last && last.rule === rule && (last.wall > 0) === (r.walls[k] > 0)) [last.to, last.wall] = [to, Math.max(last.wall, r.walls[k])];
      else out.push({ from, to, rule, wall: r.walls[k] });
    });
    return out;
  };
  const used = [...new Set(strip.rows.flatMap((r) => r.rules.flat()))].sort((a, b) => a - b);
  return (
    <section className="bands rulestrip" aria-label={t("roadStripTitle")} style={{ "--left": `${LEFT}px`, "--right": `${RIGHT}px` } as React.CSSProperties}>
      <header><strong>{t("roadStripTitle")}</strong>{used.map((i) => <span className="key" key={i} style={{ "--key": RULES[i % RULES.length] } as React.CSSProperties}>{i + 1} {strip.rules[i]?.name || t("roadRuleN", String(i + 1))}</span>)}{strip.rows.some((r) => r.walls[0] || r.walls[1]) && <span className="key" style={{ "--key": WALL } as React.CSSProperties}>{t("roadWall")}</span>}</header>
      {([0, 1] as const).map((k) => (
        <div className="band" key={k} role="group" aria-label={t(k ? "roadRight" : "roadLeft")}>
          <span>{t(k ? "roadRight" : "roadLeft")}</span>
          <div>{side(k).map((c, i) => (
            <button key={i} tabIndex={-1} data-rule={c.rule + 1} data-wall={c.wall || undefined} style={{ left: `${((c.from - s0) / length) * 100}%`, width: `${((c.to - c.from) / length) * 100}%`, background: c.wall ? WALL : c.rule < 0 ? "none" : RULES[c.rule % RULES.length] }}
              title={`${km(stations.shown(c.from))} – ${km(stations.shown(c.to))}: ${strip.rules[c.rule]?.name ?? "–"}${c.wall ? ` · ${t("roadWall")} ${formatNumber(c.wall, 1)} m` : ""}`}><i>{c.wall ? formatNumber(c.wall, 1) : c.rule < 0 ? "" : c.rule + 1}</i></button>
          ))}</div>
        </div>
      ))}
    </section>
  );
}

/** Şev kuralları açıkken ortadaki görünüm: ölçekli en kesit, altında eksendeki yükseklik ve kural şeridi. */
export function SlopeView({ cross, profile, at, limits, strip, report, stations, onStation }: { cross: Section | null; profile: Section; at: number; limits: SlopeLimit[]; strip: Strip | null; report: RoadReport; stations: Stations; onStation(s: number): void }) {
  const row = strip?.rows.reduce((a, r) => (Math.abs(r.s - at) < Math.abs(a.s - at) ? r : a), strip.rows[0]);
  const seen = useMemo(() => {
    if (!cross) return null;
    const line = Array.from(cross.referenceD ?? cross.d, (d, i) => [d, cross.reference[i]] as const).filter((p) => p[1] === p[1]);
    const notes: { d: number; z: number; text: string; no?: number; end?: boolean }[] = [];
    // dıştan içe: şev, basamak ve duvar parçaları; ilk tanınmayan parçada (hendek, platform) biter
    for (const k of [0, 1] as const) {
      const p = k ? [...line].reverse() : line;
      const own: typeof notes = [];
      let last = 0;
      for (let i = 0; i + 1 < p.length; i++) {
        const [dx, dz] = [Math.abs(p[i][0] - p[i + 1][0]), Math.abs(p[i][1] - p[i + 1][1])];
        if (dx < 1e-6 && dz < 1e-6) continue;
        const mid = { d: (p[i][0] + p[i + 1][0]) / 2, z: (p[i][1] + p[i + 1][1]) / 2, end: !k };
        const rule = strip?.rules.findIndex((r, n) => row?.rules[k].includes(n) && Math.abs(dx / dz - r.slope) < 0.02) ?? -1;
        const wall = row?.walls[k] ?? 0;
        if (dx < 0.02 && wall > 0) own.push({ ...mid, text: `${t("roadWall")} ${formatNumber(dz, 1)} m` });
        else if (rule >= 0) own.push({ ...mid, no: rule + 1, text: `${strip!.rules[rule].name} ${ratio(strip!.rules[rule].slope).replaceAll(" ", "")}` });
        else if (dz / dx < 0.1 && own.length) { own.push({ ...mid, text: t("slopeStep", formatNumber(dx, 1)) }); continue; }
        else break;
        last = own.length;
      }
      notes.push(...own.slice(0, last));
    }
    const area = [0, 0];
    const ds = [...new Set([...cross.d, ...line.map((q) => q[0])])].sort((a, b) => a - b);
    const diff = (d: number) => valueAt(cross.d, cross.z, d) - valueAt(cross.referenceD ?? cross.d, cross.reference, d);
    for (let i = 1; i < ds.length; i++) {
      const [a, b, w] = [diff(ds[i - 1]), diff(ds[i]), ds[i] - ds[i - 1]];
      if (a !== a || b !== b) continue;
      if (a * b < 0) (area[a > 0 ? 0 : 1] += (a * a * w) / (2 * Math.abs(a - b))), (area[b > 0 ? 0 : 1] += (b * b * w) / (2 * Math.abs(a - b)));
      else area[a + b > 0 ? 0 : 1] += (Math.abs(a + b) * w) / 2;
    }
    const middle = (valueAt(cross.d, cross.z, 0) + valueAt(cross.referenceD ?? cross.d, cross.reference, 0)) / 2;
    const k = area[0] >= area[1] ? 0 : 1;
    if (area[k] > 0.05 && middle === middle) notes.push({ d: 0, z: middle, text: `${t(k ? "terrainFill" : "terrainCut")} ${withUnit("area", area[k], 1)}` });
    return notes;
  }, [cross, strip, row]);
  const height = useMemo((): Section => {
    const rd = profile.referenceD ?? profile.d;
    const d = Float64Array.from([...new Set([...profile.d, ...rd])].sort((a, b) => a - b));
    return { d, z: d.map((s) => valueAt(profile.d, profile.z, s) - valueAt(rd, profile.reference, s)), reference: new Float64Array(d.length), breaks: new Float64Array(0) };
  }, [profile]);
  const marks = [{ d: 0, label: t("slopeAxis"), kind: "axis" as const }, ...limits.filter((l) => at >= l.s0 && at <= l.s1).map((l) => ({ d: l.side ? l.distance : -l.distance, label: t("roadLimitLine"), kind: "limit" as const }))];
  return (
    <div className="slopeview">
      {cross && <SectionChart filled equal title={t("roadCross", km(stations.shown(at)))} section={cross} labels={[t("terrainGround"), t("roadDesign")]} marks={marks} notes={seen ?? []} onHover={() => {}} />}
      <SectionChart filled title={t("slopeHeights")} unit="m" section={height} labels={[t("slopeHeightLabel")]} stations={stations} station={at} onPick={onStation} onHover={() => {}} />
      {strip && <RuleStrip strip={strip} stations={stations} length={report.length || 1} />}
    </div>
  );
}

/** Sürüklerken değişen kazı ve dolgu: son değişiklikten önceki ve şimdiki değer. */
export function MoveDiff({ report, busy }: { report: RoadReport; busy: boolean }) {
  const [v, setV] = useState({ was: null as P2 | null, now: [report.cut, report.fill] as P2, at: 0 });
  useEffect(() => {
    if (busy) return;
    setV((v) => {
      if (v.now[0] === report.cut && v.now[1] === report.fill) return v;
      const now = performance.now();
      // iki saniyelik duruşa kadar aynı sürüklemedir: önceki değer başlangıçtakidir
      return { was: v.was && now - v.at < 2000 ? v.was : v.now, now: [report.cut, report.fill], at: now };
    });
  }, [report, busy]);
  if (!v.was) return null;
  const row = (name: MessageKey, a: number, b: number) => [t(name), withUnit("volume", a, 0), withUnit("volume", b, 0)];
  return (
    <section className="movediff" aria-label={t("roadMoved")}>
      <h2>{t("roadMoved")}</h2>
      <Table head={["", t("roadBefore"), t("roadAfter")]} rows={[row("terrainCut", v.was[0], v.now[0]), row("terrainFill", v.was[1], v.now[1]), row("roadExtra", v.was[0] - v.was[1], v.now[0] - v.now[1])]} />
    </section>
  );
}

/** Km alanı: 0+640 ya da 640 yazılabilir. */
function Km({ label, value, stations, onChange }: { label: string; value: number | null; stations: Stations; onChange(v: number | null): void }) {
  const [text, setText] = useState<string | null>(null);
  const read = (s: string) => (s.trim() ? parseNumber(stations.parse(s)) : null);
  const bad = text !== null && !!text.trim() && !Number.isFinite(read(text) ?? NaN);
  return <Field label={label}><input value={text ?? (value === null ? "" : km(stations.shown(value)))} aria-invalid={bad} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
    onBlur={() => { if (text !== null && !bad) onChange(read(text)); setText(null); }} /></Field>;
}

export interface RoadPageProps {
  page: RoadPage;
  onPage(p: RoadPage): void;
  form: RoadForm;
  set(change: Partial<RoadForm>): void;
  report: RoadReport | null;
  /** hesabın bütün yolları */
  lines: RoadLine[];
  /** bütün yollar, çalışılan dahil; yarım yazılmış ayar varken null */
  roads: NamedRoad[] | null;
  roadId: number;
  onRoads(list: NamedRoad[], current: number): void;
  /** Yeni eksen: çalışılan yolun kesit ayarları ve verilen some'lerle; `id` yoksa yeni yol. */
  onRoute(pis: Partial<RoadSettings["pis"][number]>[], name?: string): void;
  layers: readonly string[];
  surfaces: readonly { id: number; name: string }[];
  picked(): readonly number[];
  /** Çizimden nokta ister. */
  ask(done: ((p: P2) => void) | null): void;
  canvas: { readonly current: CanvasHandle | null };
  bands: Bands;
  strip: Strip | null;
  onDrawn(): Promise<void>;
  onMessage(text: string, bad?: boolean): void;
}
type Shared = RoadPageProps & { run<T>(f: () => Promise<T>): Promise<T | null>; busy: boolean; st: Stations; at: number; more(c: Partial<RoadMore>): void; mark(s: Sketch): void };

const NOTHING: Sketch = { shapes: [], marks: [] };

export function RoadPages(p: RoadPageProps) {
  const { page, form, report } = p;
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const run = async <T,>(f: () => Promise<T>): Promise<T | null> => {
    setError("");
    setBusy(true);
    try {
      return await f();
    } catch (e) {
      setError(errorText(e));
      return null;
    } finally {
      setBusy(false);
    }
  };
  const mark = (s: Sketch) => p.canvas.current?.sketch(s, 2);
  useEffect(() => (setError(""), () => (mark(NOTHING), p.ask(null))), [page]);
  const st = useMemo(() => stationsOf(form, report), [form.base, form.equations, report?.length]);
  const shared: Shared = { ...p, run, busy, mark, st, at: parseNumber(form.station) ?? form.base, more: (c) => p.set({ more: { ...form.more, ...c } }) };
  if (!page) return null;
  const Page = PAGES[page];
  return (
    <section className="surfacepage" aria-label={t(ROAD_PAGES[page])} data-page={page}>
      <div className="pagehead"><button className="back" onClick={() => p.onPage("")}><Icon name="chevron-right" size={12} />{t("road")}</button><h2>{t(ROAD_PAGES[page])}</h2></div>
      <Page {...shared} />
      {error && <p className="warn" role="alert">{error}</p>}
    </section>
  );
}

function Vertical({ form, set, report, st, at, bands, run, busy }: Shared) {
  const pvis = pvisOf(form, report);
  const s = pvis.map((q) => parseNumber(q.s) ?? 0);
  const [i, setI] = useState(() => s.reduce((b, v, k) => (Math.abs(v - at) < Math.abs(s[b] - at) ? k : b), Math.min(1, s.length - 1)));
  const p = pvis[i];
  if (!p || !report) return <p className="hint">{t("roadNoAxis")}</p>;
  const real = report.pvis[i];
  const g = (k: number) => (report.pvis[k + 1] ? ((report.pvis[k + 1].z - report.pvis[k].z) / (report.pvis[k + 1].s - report.pvis[k].s)) * 100 : NaN);
  const inner = i > 0 && i < pvis.length - 1;
  const bend = Math.abs(g(i) - g(i - 1));
  const edit = (c: Partial<(typeof pvis)[number]>) => set({ pvis: movePvi(form, report, i, c) });
  const l = real?.l ?? 0;
  const bad = bands.find((b) => b.band === "vertical")?.cells.find((c) => c.severity === "error" && real && c.s0 <= real.s + l / 2 && c.s1 >= real.s - l / 2 && c.issues.length);
  return (
    <>
      <Choice label={t("roadPviPick")} value={String(i)} options={pvis.map((q, k) => [String(k), `${k + 1} · ${km(st.shown(parseNumber(q.s) ?? 0))}`] as const)} onChange={(v) => setI(Number(v))} />
      <Km label={t("roadStation")} value={parseNumber(p.s)} stations={st} onChange={(v) => v !== null && inner && edit({ s: formatExact(v) })} />
      <Num label={t("roadZ")} value={parseNumber(p.z)} onChange={(v) => v !== null && edit({ z: formatExact(v) })} />
      {inner && <>
        <Num label={t("roadL")} value={parseNumber(p.l)} min={0} hint={formatNumber(l, 1)} onChange={(v) => edit({ l: formatExact(v), k: undefined })} />
        <Num label={t("roadK")} title={t("roadKTitle")} value={p.k ? parseNumber(p.k) : null} min={0.01} hint={bend > 1e-9 ? formatNumber(l / bend, 2) : "–"} onChange={(v) => edit({ k: v === null ? undefined : formatExact(v), l: "" })} />
        <Num label={t("roadVerticalR")} value={p.k ? Math.round(parseNumber(p.k)! * 1e5) / 1000 : null} min={1} hint={bend > 1e-9 ? formatNumber((l / bend) * 100, 0) : "–"} onChange={(v) => edit({ k: v === null ? undefined : formatExact(v / 100), l: "" })} />
      </>}
      {i < pvis.length - 1 && <>
        <Check label={t("roadGradeLock")} title={t("roadGradeLockTitle")} value={p.grade !== undefined} onChange={(on) => edit({ grade: on ? formatPlain(g(i), 3) : undefined })} />
        {p.grade !== undefined && <Num label={t("roadGradeNext")} value={parseNumber(p.grade)} min={-50} max={50} onChange={(v) => v !== null && edit({ grade: formatExact(v) })} />}
      </>}
      <Table head={[t("roadGrades"), ""]} rows={[...(i ? [[t("roadGradeIn"), `%${formatNumber(g(i - 1), 2)}`]] : []), ...(i < pvis.length - 1 ? [[t("roadGradeOut"), `%${formatNumber(g(i), 2)}`]] : [])]} />
      {bad && (
        <div className="problem" role="alert">
          {bad.issues.filter((k) => report.issues[k]).slice(0, 1).map((k) => <p key={k}><strong>{km(st.shown(bad.s0))} – {km(st.shown(bad.s1))}</strong> {ruleText(report.issues[k])} <small>{report.issues[k].reference}</small></p>)}
          {bad.fix && <button className="primary" onClick={() => set(applyFix(form, report, bad.fix!))}>{fixText(bad.fix)}</button>}
        </div>
      )}
      <div className="tools"><button disabled={busy || !inner} onClick={() => void run(async () => {
        const b = await roadBalance(i);
        set({ pvis: b.pvis.map((q, k) => ({ ...(pvis[k] ?? { l: "" }), s: formatExact(q.s), z: formatExact(q.z) })) });
      })}>{t("c_roadBalance")}</button></div>
    </>
  );
}

function Fixed({ form, report, st, at, more }: Shared) {
  const z = report?.cross && Math.abs(report.cross.s - at) < 0.02 ? null : null;
  const [s, setS] = useState<number | null>(at);
  const [level, setLevel] = useState<number | null>(z);
  const { fixed } = form.more;
  const fault = report?.problems.find((q) => q.kind === "fixedLevel");
  return (
    <>
      <p className="hint">{t("roadFixHint")}</p>
      <Km label={t("roadStation")} value={s} stations={st} onChange={setS} />
      <Num label={t("roadZ")} value={level} hint="" onChange={setLevel} />
      <div className="tools"><button className="primary" disabled={s === null || level === null} onClick={() => (more({ fixed: [...fixed.filter((f) => Math.abs(f[0] - s!) > 0.01), [s!, level!] as P2].sort((a, b) => a[0] - b[0]) }), setLevel(null))}>{t("roadFixAdd")}</button></div>
      <ul className="editlist">{fixed.map(([a, b], i) => <li key={i}><span>{km(st.shown(a))} · {formatNumber(b, 3)} m</span><button aria-label={t("roadFixDrop", km(st.shown(a)))} onClick={() => more({ fixed: fixed.filter((_, k) => k !== i) })}>×</button></li>)}</ul>
      {!fixed.length && <p className="hint">{t("roadFixNone")}</p>}
      {fault && <p className="problem" role="alert">{t("roadP_fixedLevel", String((fault.at ?? 0) + 1), "", formatNumber(fault.missing ?? 0, 2))}</p>}
    </>
  );
}

/** Hazır parçalar: genişlik m, enine eğim %, bordür m, yapı kalınlığı m. */
const PARTS: Record<string, [MessageKey, Omit<RoadPart, "kind">]> = {
  kerb: ["partKerb", { width: 0.15, slope: 0, height: 0.15, depth: 0.3 }], walk: ["partWalk", { width: 2, slope: 2, height: 0, depth: 0.2 }], parking: ["partParking", { width: 2.5, slope: -2, height: 0, depth: 0.4 }], green: ["partGreen", { width: 1.5, slope: 2, height: 0, depth: 0.2 }],
};
function PartList({ parts, onChange }: { parts: [RoadPart[], RoadPart[]]; onChange(p: [RoadPart[], RoadPart[]]): void }) {
  const put = (k: 0 | 1, l: RoadPart[]) => onChange(k ? [parts[0], l] : [l, parts[1]]);
  return (
    <>
      {([0, 1] as const).map((k) => (
        <section key={k} aria-label={t(k ? "roadRight" : "roadLeft")}>
          <h3>{t(k ? "roadRight" : "roadLeft")}</h3>
          {parts[k].map((q, i) => {
            const edit = (c: Partial<RoadPart>) => put(k, parts[k].map((o, n) => (n === i ? { ...o, ...c } : o)));
            return (
              <fieldset key={i} className="partrow">
                <legend>{i + 1}. {PARTS[q.kind] ? t(PARTS[q.kind][0]) : q.kind}</legend>
                <div className="pair">
                  <Num label={t("partWidth")} value={q.width} min={0.01} max={100} onChange={(v) => v !== null && edit({ width: v })} />
                  <Num label={t("partSlope")} title={t("partSlopeTitle")} value={q.slope} min={-20} max={20} onChange={(v) => v !== null && edit({ slope: v })} />
                  <Num label={t("partHeight")} value={q.height} min={-1} max={2} onChange={(v) => v !== null && edit({ height: v })} />
                  <Num label={t("partDepth")} value={q.depth} min={0} max={5} onChange={(v) => v !== null && edit({ depth: v })} />
                </div>
                <button aria-label={t("partDrop", String(i + 1))} onClick={() => put(k, parts[k].filter((_, n) => n !== i))}>×</button>
              </fieldset>
            );
          })}
          <div className="tools">{Object.entries(PARTS).map(([kind, [name, v]]) => <button key={kind} onClick={() => put(k, [...parts[k], { kind, ...v }])}>+ {t(name)}</button>)}</div>
        </section>
      ))}
      <div className="tools"><button disabled={!parts[0].length} onClick={() => onChange([parts[0], parts[0]])}>{t("partSame")}</button></div>
    </>
  );
}
const Parts = ({ form, more }: Shared) => <><p className="hint">{t("partHint")}</p><PartList parts={form.more.parts} onChange={(parts) => more({ parts })} /></>;

const RULE: SlopeRule = { name: "", cut: true, layer: null, height: [null, null], km: [null, null], side: null, slope: 1.5, step: 0, benchHeight: 0, benchWidth: 0, benchSlope: 0 };
/** Hazır takımlar örnektir; şev değerleri zemin raporundan gelmelidir. */
const presets = (): { id: string; name: string; strata: Stratum[]; rules: SlopeRule[] }[] => [
  { id: "rock", name: t("rulesRock"), strata: [{ name: t("rulesRockLayer"), depth: 3, surface: null }], rules: [
    { ...RULE, name: t("ruleRock"), layer: 1, slope: Math.round(1e6 / 3) / 1e6, step: 2 }, { ...RULE, name: t("ruleSoil"), layer: 0, slope: 1 },
    { ...RULE, name: t("ruleLowFill"), cut: false, height: [null, 3], slope: 2 }, { ...RULE, name: t("ruleHighFill"), cut: false, height: [3, null], slope: 1.5 }] },
  { id: "bench", name: t("rulesBench"), strata: [], rules: [
    { ...RULE, name: t("ruleLowCut"), height: [null, 5], slope: 1 }, { ...RULE, name: t("ruleHighCut"), height: [5, null], slope: 1.5, benchHeight: 5, benchWidth: 2 },
    { ...RULE, name: t("ruleFill"), cut: false, slope: 2, benchHeight: 5, benchWidth: 2 }] },
];
/** `1.5` → `1.5 : 1` (yatay : düşey); dik şev `1 : 3` */
export const ratio = (v: number) => (v > 0 && v < 1 ? `1 : ${formatNumber(1 / v, 2).replace(/[.,]?0+$/, "")}` : `${formatNumber(v, 2).replace(/[.,]?0+$/, "")} : 1`);

/** Kural takımı düzenleyicisi; kazıda da kullanılır (`km` yoksa km koşulu yazılmaz). */
export function RuleEditor({ rules, strata, stations, onChange }: { rules: SlopeRule[]; strata: Stratum[]; stations: Stations | null; onChange(r: SlopeRule[]): void }) {
  const [open, setOpen] = useState(-1);
  const edit = (i: number, c: Partial<SlopeRule>) => onChange(rules.map((r, k) => (k === i ? { ...r, ...c } : r)));
  const move = (i: number, by: number) => {
    const l = [...rules];
    [l[i], l[i + by]] = [l[i + by], l[i]];
    onChange(l);
    setOpen(-1);
  };
  const says = (r: SlopeRule) => [
    t(r.cut ? "terrainCut" : "terrainFill"), r.layer !== null && (r.layer ? strata[r.layer - 1]?.name || t("rulesLayerN", String(r.layer)) : t("rulesTop")),
    r.height[0] !== null && `> ${formatNumber(r.height[0], 1)} m`, r.height[1] !== null && `≤ ${formatNumber(r.height[1], 1)} m`, r.side !== null && t(r.side ? "roadRight" : "roadLeft"),
    stations && r.km[0] !== null && `${km(stations.shown(r.km[0]))} →`, stations && r.km[1] !== null && `→ ${km(stations.shown(r.km[1]))}`,
  ].filter(Boolean).join(" · ");
  return (
    <ol className="rules" aria-label={t("roadRules")}>
      {rules.map((r, i) => (
        <li key={i} data-open={open === i || undefined}>
          <button className="rule" aria-expanded={open === i} onClick={() => setOpen(open === i ? -1 : i)}>
            <b style={{ background: RULES[i % RULES.length] }}>{i + 1}</b><span><strong>{r.name || t("roadRuleN", String(i + 1))}</strong><small>{says(r)}</small></span><output>{ratio(r.slope)}</output>
          </button>
          {open === i && (
            <div className="rulebody">
              <Text label={t("ruleName")} value={r.name} onChange={(name) => edit(i, { name })} />
              <div className="pair">
                <Choice label={t("ruleKind")} value={r.cut ? "cut" : "fill"} options={[["cut", t("terrainCut")], ["fill", t("terrainFill")]]} onChange={(v) => edit(i, { cut: v === "cut" })} />
                <Choice label={t("ruleLayer")} value={String(r.layer ?? "")} options={[["", t("ruleAny")], ["0", t("rulesTop")], ...strata.map((s, k) => [String(k + 1), s.name || t("rulesLayerN", String(k + 1))] as const)]} onChange={(v) => edit(i, { layer: v === "" ? null : Number(v) })} />
                <Num label={t("ruleOver")} value={r.height[0]} min={0} hint="–" onChange={(v) => edit(i, { height: [v, r.height[1]] })} />
                <Num label={t("ruleUpTo")} value={r.height[1]} min={0} hint="–" onChange={(v) => edit(i, { height: [r.height[0], v] })} />
                {stations && <Km label={t("ruleFrom")} value={r.km[0]} stations={stations} onChange={(v) => edit(i, { km: [v, r.km[1]] })} />}
                {stations && <Km label={t("ruleTo")} value={r.km[1]} stations={stations} onChange={(v) => edit(i, { km: [r.km[0], v] })} />}
                {stations && <Choice label={t("ruleSide")} value={String(r.side ?? "")} options={[["", t("ruleBoth")], ["0", t("roadLeft")], ["1", t("roadRight")]]} onChange={(v) => edit(i, { side: v === "" ? null : Number(v) })} />}
                <Num label={t("ruleSlope")} title={t("ruleSlopeTitle")} value={r.slope} min={0} max={20} onChange={(v) => v !== null && edit(i, { slope: v })} />
                <Num label={t("ruleStep")} title={t("ruleStepTitle")} value={r.step} min={0} max={50} onChange={(v) => v !== null && edit(i, { step: v })} />
                <Num label={t("ruleBench")} value={r.benchHeight} min={0} max={100} onChange={(v) => v !== null && edit(i, { benchHeight: v })} />
                <Num label={t("ruleBenchWidth")} value={r.benchWidth} min={0} max={50} onChange={(v) => v !== null && edit(i, { benchWidth: v })} />
              </div>
              <div className="tools"><button disabled={!i} onClick={() => move(i, -1)}>{t("ruleUp")}</button><button disabled={i === rules.length - 1} onClick={() => move(i, 1)}>{t("ruleDown")}</button><button onClick={() => (onChange(rules.filter((_, k) => k !== i)), setOpen(-1))}>{t("ruleDrop")}</button></div>
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}
export function StrataEditor({ strata, surfaces, onChange }: { strata: Stratum[]; surfaces: readonly { id: number; name: string }[]; onChange(s: Stratum[]): void }) {
  const edit = (i: number, c: Partial<Stratum>) => onChange(strata.map((s, k) => (k === i ? { ...s, ...c } : s)));
  return (
    <section aria-label={t("roadStrata")}>
      <h3>{t("roadStrata")}</h3>
      {strata.map((s, i) => (
        <fieldset key={i} className="partrow">
          <legend>{i + 1}</legend>
          <Text label={t("ruleName")} value={s.name} onChange={(name) => edit(i, { name })} />
          <Choice label={t("stratumTop")} value={String(s.surface ?? "")} options={[["", t("stratumDepth")], ...surfaces.map((q) => [String(q.id), q.name] as const)]} onChange={(v) => edit(i, { surface: v === "" ? null : Number(v) })} />
          {s.surface === null && <Num label={t("stratumBelow")} value={s.depth} min={0} max={200} onChange={(v) => v !== null && edit(i, { depth: v })} />}
          <button aria-label={t("stratumDrop", s.name || String(i + 1))} onClick={() => onChange(strata.filter((_, k) => k !== i))}>×</button>
        </fieldset>
      ))}
      <div className="tools"><button onClick={() => onChange([...strata, { name: t("rulesLayerN", String(strata.length + 1)), depth: (strata.at(-1)?.depth ?? 0) + 3, surface: null }])}>{t("stratumAdd")}</button></div>
    </section>
  );
}
export function RulePresets({ rules, strata, onPick }: { rules: SlopeRule[]; strata: Stratum[]; onPick(rules: SlopeRule[], strata: Stratum[]): void }) {
  const list = presets();
  const now = list.find((q) => JSON.stringify([q.rules, q.strata]) === JSON.stringify([rules, strata]))?.id ?? (rules.length ? "own" : "");
  return (
    <>
      <Choice label={t("rulesSet")} value={now} options={[["", t("rulesPlain")], ...list.map((q) => [q.id, q.name] as const), ...(now === "own" ? [["own", t("rulesOwn")] as const] : [])]}
        onChange={(v) => { const q = list.find((q) => q.id === v); if (v !== "own") onPick(q?.rules ?? [], q?.strata ?? []); }} />
      {rules.length > 0 && <p className="hint">{t("rulesWarning")}</p>}
    </>
  );
}

function Slopes({ form, more, roads, roadId, report, surfaces, st, at, run }: Shared) {
  const { slopeRules, strata, limits, wallStep, wallMost } = form.more;
  const [single, setSingle] = useState<{ cut: number; fill: number } | null>(null);
  const own = roads?.find((r) => r.id === roadId)?.road;
  // tek şevli hali: kurallar ve sınır olmadan
  useEffect(() => {
    setSingle(null);
    if (!own || !slopeRules.length) return;
    let live = true;
    void run(() => roadJob<{ cut: number; fill: number }>({ do: "measure", road: { ...own, slopeRules: [], limits: [], strata: [] } })).then((v) => live && setSingle(v));
    return () => void (live = false);
  }, [report]);
  const limit = (i: number, c: Partial<(typeof limits)[number]>) => more({ limits: limits.map((l, k) => (k === i ? { ...l, ...c } : l)) });
  return (
    <>
      <RulePresets rules={slopeRules} strata={strata} onPick={(slopeRules, strata) => more({ slopeRules, strata })} />
      <RuleEditor rules={slopeRules} strata={strata} stations={st} onChange={(slopeRules) => more({ slopeRules })} />
      <div className="tools"><button onClick={() => more({ slopeRules: [...slopeRules, { ...RULE, name: t("roadRuleN", String(slopeRules.length + 1)) }] })}>{t("ruleAdd")}</button></div>
      <StrataEditor strata={strata} surfaces={surfaces} onChange={(strata) => more({ strata })} />
      <section aria-label={t("roadLimits")}>
        <h3>{t("roadLimits")}</h3>
        <p className="hint">{t("roadLimitsHint")}</p>
        {limits.map((l, i) => (
          <fieldset key={i} className="partrow">
            <legend>{i + 1}</legend>
            <div className="pair">
              <Km label={t("ruleFrom")} value={l.s0} stations={st} onChange={(v) => v !== null && limit(i, { s0: v })} /><Km label={t("ruleTo")} value={l.s1} stations={st} onChange={(v) => v !== null && limit(i, { s1: v })} />
              <Choice label={t("ruleSide")} value={String(l.side)} options={[["0", t("roadLeft")], ["1", t("roadRight")]]} onChange={(v) => limit(i, { side: Number(v) })} />
              <Num label={t("limitDistance")} value={l.distance} min={0} max={1000} onChange={(v) => v !== null && limit(i, { distance: v })} />
            </div>
            <button aria-label={t("limitDrop", String(i + 1))} onClick={() => more({ limits: limits.filter((_, k) => k !== i) })}>×</button>
          </fieldset>
        ))}
        <div className="tools"><button onClick={() => more({ limits: [...limits, { s0: at, s1: Math.min(at + 100, form.base + (report?.length ?? at + 100)), side: 1, distance: 12 }] })}>{t("limitAdd")}</button></div>
        {limits.length > 0 && <div className="pair"><Num label={t("wallStep")} value={wallStep} min={0.05} max={5} hint={formatNumber(0.5, 1)} onChange={(v) => more({ wallStep: v })} /><Num label={t("wallMost")} value={wallMost} min={0.5} max={50} hint={formatNumber(8, 0)} onChange={(v) => more({ wallMost: v })} /></div>}
      </section>
      {single && report && (
        <section aria-label={t("roadAlong")}><h3>{t("roadAlong")}</h3>
          <Table head={["", t("terrainCut"), t("terrainFill")]} rows={[
            [t("roadSingleSlope"), withUnit("volume", single.cut, 1), withUnit("volume", single.fill, 1)], [t("roadWithRules"), withUnit("volume", report.cut, 1), withUnit("volume", report.fill, 1)],
            [t("roadDifference"), withUnit("volume", report.cut - single.cut, 1), withUnit("volume", report.fill - single.fill, 1)]]} />
        </section>
      )}
    </>
  );
}

function Types({ form, more, roads, roadId, layers, st, at, report, run, busy }: Shared) {
  const [layer, setLayer] = useState(layers[0] ?? "");
  const [step, setStep] = useState(10);
  const [tolerance, setTolerance] = useState(0.25);
  const [found, setFound] = useState<{ types: RoadType[]; unsure: { s: number; sides: [number | null, number | null] }[]; count: number } | null>(null);
  const { types } = form.more;
  const own = roads?.find((r) => r.id === roadId)?.road;
  const edit = (i: number, c: Partial<RoadType>) => more({ types: types.map((q, k) => (k === i ? { ...q, ...c } : q)) });
  return (
    <>
      <p className="hint">{t("typesHint")}</p>
      {types.map((q, i) => (
        <fieldset key={i} className="partrow">
          <legend>{i + 1}</legend>
          <Text label={t("ruleName")} value={q.name} onChange={(name) => edit(i, { name })} />
          <div className="pair">
            <Km label={t("ruleFrom")} value={q.s0} stations={st} onChange={(v) => v !== null && edit(i, { s0: v })} /><Km label={t("ruleTo")} value={q.s1} stations={st} onChange={(v) => v !== null && edit(i, { s1: v })} />
            <Num label={t("typeTransition")} value={q.transition} min={0} max={1000} onChange={(v) => v !== null && edit(i, { transition: v })} />
            <Num label={t("roadLanes")} value={q.lanes} min={0} max={50} hint="–" onChange={(lanes) => edit(i, { lanes })} />
            <Num label={t("roadShoulder")} value={q.shoulder} min={0} max={20} hint="–" onChange={(shoulder) => edit(i, { shoulder })} />
            <Num label={t("roadMedian")} value={q.median} min={0} max={100} hint="–" onChange={(median) => edit(i, { median })} />
          </div>
          <Check label={t("typeParts")} value={!!q.parts} onChange={(on) => edit(i, { parts: on ? form.more.parts : null })} />
          {q.parts && <PartList parts={q.parts} onChange={(parts) => edit(i, { parts })} />}
          <button aria-label={t("typeDrop", q.name || String(i + 1))} onClick={() => more({ types: types.filter((_, k) => k !== i) })}>×</button>
        </fieldset>
      ))}
      <div className="tools"><button onClick={() => more({ types: [...types, { name: t("typeN", String(types.length + 1)), s0: at, s1: form.base + (report?.length ?? at), transition: 20, median: null, lanes: null, shoulder: null, parts: null }] })}>{t("typeAdd")}</button></div>
      <h3>{t("typesFromPlan")}</h3>
      <Choice label={t("typesLayer")} value={layer} options={layers.map((l) => [l, l] as const)} onChange={setLayer} />
      <div className="pair"><Num label={t("typesStep")} value={step} min={0.5} max={500} onChange={(v) => v !== null && setStep(v)} /><Num label={t("typesTolerance")} value={tolerance} min={0.01} max={5} onChange={(v) => v !== null && setTolerance(v)} /></div>
      <div className="tools"><button disabled={busy || !own || !layer} onClick={() => void run(async () => setFound(await roadJob({ do: "types", road: own, layer, step, tolerance })))}>{t("typesFind")}</button></div>
      {found && <>
        <Table head={[t("roadStation"), t("roadLanes")]} rows={found.types.map((q) => [`${km(st.shown(q.s0))} – ${km(st.shown(q.s1))}`, formatNumber(q.lanes ?? 0, 2)])} />
        {found.unsure.length > 0 && <p className="warn">{t("typesUnsure", formatCount(found.unsure.length), formatCount(found.count))} {found.unsure.slice(0, 8).map((q) => km(st.shown(q.s))).join(", ")}{found.unsure.length > 8 && "…"}</p>}
        <div className="applyrow"><button className="primary" onClick={() => (more({ types: found.types.map((q, i) => ({ ...q, name: q.name || t("typeN", String(i + 1)) })) }), setFound(null))}>{t("typesUse")}</button></div>
      </>}
    </>
  );
}

const named = (r: { id: number; name: string }) => r.name || t("roadUnnamed", String(r.id + 1));
function LinkPage({ form, more, roads, roadId, lines }: Shared) {
  const others = (roads ?? []).filter((r) => r.id !== roadId);
  const cycle = lines.find((l) => l.id === roadId)?.cycle;
  if (!others.length) return <p className="hint">{t("roadLinkNone")}</p>;
  return (
    <>
      <p className="hint">{t("roadLinkHint")}</p>
      {[false, true].map((end) => {
        const now = form.more.links.find((l) => l.end === end);
        const put = (l: RoadMore["links"][number] | null) => more({ links: [...form.more.links.filter((q) => q.end !== end), ...(l ? [l] : [])] });
        return (
          <section key={String(end)} aria-label={t(end ? "roadEnd" : "roadBegin")}>
            <h3>{t(end ? "roadEnd" : "roadBegin")}</h3>
            <Choice label={t("roadLinkTo")} value={String(now?.road ?? "")} options={[["", t("roadLinkFree")], ...others.map((r) => [String(r.id), named(r)] as const)]} onChange={(v) => put(v === "" ? null : { road: Number(v), end, grade: now?.grade ?? 0 })} />
            {now && <Num label={t("roadLinkGrade")} title={t("roadLinkGradeTitle")} value={now.grade} min={0} max={500} onChange={(v) => v !== null && put({ ...now, grade: v })} />}
          </section>
        );
      })}
      {cycle && <p className="problem" role="alert">{t("roadLinkCycle")}</p>}
    </>
  );
}
function Split({ roads, roadId, onRoads, onPage, at, st, run, busy, onMessage }: Shared) {
  const [s, setS] = useState<number | null>(at);
  const own = roads?.find((r) => r.id === roadId);
  return (
    <>
      <p className="hint">{t("roadSplitHint")}</p>
      <Km label={t("roadStation")} value={s} stations={st} onChange={setS} />
      <div className="applyrow"><button className="primary" disabled={busy || !own || s === null} onClick={() => void run(async () => {
        const { parts } = await roadJob<{ parts: [RoadSettings, RoadSettings] }>({ do: "split", road: own!.road, s });
        const id = Math.max(...roads!.map((r) => r.id)) + 1;
        onRoads([...roads!.map((r) => (r === own ? { ...r, name: `${named(r)} 1`, road: parts[0] } : r)), { id, name: `${named(own!)} 2`, road: parts[1] }], roadId);
        onPage("");
        onMessage(t("roadSplitDone", km(st.shown(s!))));
      })}>{t("c_roadSplit")}</button></div>
    </>
  );
}
function Join({ roads, roadId, onRoads, onPage, run, busy, onMessage }: Shared) {
  const others = (roads ?? []).filter((r) => r.id !== roadId);
  const [other, setOther] = useState(others[0]?.id ?? -1);
  const own = roads?.find((r) => r.id === roadId);
  const next = others.find((r) => r.id === other);
  if (!others.length) return <p className="hint">{t("roadLinkNone")}</p>;
  return (
    <>
      <p className="hint">{t("roadJoinHint")}</p>
      <Choice label={t("roadJoinWith")} value={String(other)} options={others.map((r) => [String(r.id), named(r)] as const)} onChange={(v) => setOther(Number(v))} />
      <div className="applyrow"><button className="primary" disabled={busy || !own || !next} onClick={() => void run(async () => {
        const r = await roadJob<{ road: RoadSettings; shift: number }>({ do: "join", roads: [own!.road, next!.road] });
        onRoads(roads!.filter((q) => q.id !== next!.id).map((q) => (q === own ? { ...q, road: r.road } : q)), roadId);
        onPage("");
        onMessage(t(Math.abs(r.shift) > 0.005 ? "roadJoinShift" : "roadJoinDone", formatNumber(r.shift, 2)));
      })}>{t("c_roadJoin")}</button></div>
    </>
  );
}
function Options({ roads, roadId, onRoads, lines }: Shared) {
  const own = roads?.find((r) => r.id === roadId);
  const least = (f: (l: RoadLine) => number) => Math.min(...lines.filter((l) => !l.problems.length).map(f));
  const best = (v: number, m: number, text: string): ReactNode => (lines.length > 1 && v === m ? <strong className="good">{text}</strong> : text);
  return (
    <>
      <p className="hint">{t("roadOptionsHint")}</p>
      <div className="tools"><button className="primary" disabled={!own || !own.road.pis.length} onClick={() => {
        const id = Math.max(...roads!.map((r) => r.id)) + 1;
        onRoads([...roads!, { ...own!, id, name: t("roadCopyName", named(own!), String(id + 1)) }], id);
      }}>{t("roadOptionAdd")}</button></div>
      <Table head={[t("roadName"), t("roadLength"), t("terrainCut"), t("terrainFill"), t("roadBreaches"), t("roadMostGrade"), t("roadLeastR")]} warn={(i) => lines[i].errors > 0 || lines[i].problems.length > 0} onPick={(i) => onRoads(roads!, lines[i].id)}
        rows={lines.map((l) => [l.id === roadId ? `● ${named(l)}` : named(l), best(l.length, least((q) => q.length), withUnit("length", l.length, 1)), best(l.cut, least((q) => q.cut), withUnit("volume", l.cut, 0)), best(l.fill, least((q) => q.fill), withUnit("volume", l.fill, 0)),
          t("roadBreachCount", formatCount(l.errors), formatCount(l.warnings)), `%${formatNumber(l.grade, 2)}`, l.radius === null ? "–" : formatNumber(l.radius, 0)])} />
    </>
  );
}
function Depots({ form, more, st, at, strip, surfaces }: Shared) {
  const { depots, strata } = form.more;
  const edit = (i: number, c: Partial<(typeof depots)[number]>) => more({ depots: depots.map((d, k) => (k === i ? { ...d, ...c } : d)) });
  return (
    <>
      <StrataEditor strata={strata} surfaces={surfaces} onChange={(strata) => more({ strata })} />
      {strip && strip.classes.length > 0 && <Table head={[t("roadClass"), t("terrainCut")]} rows={strip.classes.map((v, i) => [i ? strata[i - 1]?.name || t("rulesLayerN", String(i)) : t("rulesTop"), withUnit("volume", v, 1)])} />}
      <h3>{t("roadDepots")}</h3>
      <p className="hint">{t("roadDepotsHint")}</p>
      {depots.map((d, i) => (
        <fieldset key={i} className="partrow">
          <legend>{i + 1}</legend>
          <Text label={t("ruleName")} value={d.name} onChange={(name) => edit(i, { name })} />
          <div className="pair">
            <Km label={t("roadStation")} value={d.s} stations={st} onChange={(v) => v !== null && edit(i, { s: v })} />
            <Choice label={t("ruleKind")} value={d.volume < 0 ? "out" : "in"} options={[["out", t("depotOut")], ["in", t("depotIn")]]} onChange={(v) => edit(i, { volume: v === "out" ? -Math.abs(d.volume) || -1 : Math.abs(d.volume) })} />
            <Num label={t("depotVolume")} value={Math.abs(d.volume)} min={0} max={1e9} onChange={(v) => v !== null && edit(i, { volume: d.volume < 0 ? -v : v })} />
          </div>
          <button aria-label={t("depotDrop", d.name || String(i + 1))} onClick={() => more({ depots: depots.filter((_, k) => k !== i) })}>×</button>
        </fieldset>
      ))}
      <div className="tools"><button onClick={() => more({ depots: [...depots, { name: t("depotN", String(depots.length + 1)), s: at, volume: -1000 }] })}>{t("depotAdd")}</button></div>
    </>
  );
}

interface Built { road: RoadSettings; name: string | null; km: number | null; spread: number; levels: number; rows: { s: number; z: number | null; points: P2[]; edges: [number | null, number | null] | null; design: { s: number; off: number; z: number; dz: number | null } | null }[] }
function AsBuilt({ picked, layers, roads, onRoads, run, busy, st, onMessage }: Shared) {
  const [axis, setAxis] = useState<readonly number[]>(() => picked());
  const [edges, setEdges] = useState("");
  const [levels, setLevels] = useState("");
  const [step, setStep] = useState(20);
  const [against, setAgainst] = useState("");
  const [got, setGot] = useState<Built | null>(null);
  const names = [["", "–"] as const, ...layers.map((l) => [l, l] as const)];
  const designs = (roads ?? []).filter((r) => r.road.pis.length);
  const edge = (v: number | null | undefined) => (v == null ? "–" : formatNumber(v, 2));
  return (
    <>
      <p className="hint">{t("builtHint")}</p>
      <div className="tools"><button onClick={() => setAxis(picked())}>{t("builtAxis")}</button><small>{t("builtPicked", formatCount(axis.length))}</small></div>
      <Choice label={t("builtEdges")} value={edges} options={names} onChange={setEdges} />
      <Choice label={t("builtLevels")} value={levels} options={[["", t("builtAll")], ...names.slice(1)]} onChange={setLevels} />
      <Num label={t("builtStep")} value={step} min={1} max={1000} onChange={(v) => v !== null && setStep(v)} />
      <Choice label={t("builtAgainst")} value={against} options={[["", "–"], ...designs.map((r) => [String(r.id), named(r)] as const)]} onChange={setAgainst} />
      <div className="tools"><button className="primary" disabled={busy || !axis.length} onClick={() => void run(async () => setGot(await roadJob<Built>({ do: "asBuilt", from: { axis, edges, levels, step, against: against === "" ? null : Number(against) } })))}>{t("builtRun")}</button></div>
      {got && <>
        <p>{t("builtFound", formatCount(got.levels), formatCount(got.rows.length))}</p>
        {got.name === null && <p className="warn">{t("builtNoName")}</p>}
        {got.km === null && <p className="warn">{t("builtNoKm")}</p>}
        {got.spread > 0.5 && <p className="warn">{t("builtSpread", formatNumber(got.spread, 2))}</p>}
        <Table head={[t("roadStation"), t("roadZ"), t("builtEdge"), t("builtDz")]} warn={(i) => got.rows[i].z === null} rows={got.rows.map((r) => [km(r.s), r.z === null ? "–" : formatNumber(r.z, 3), `${edge(r.edges?.[0])} / ${edge(r.edges?.[1])}`, r.design?.dz == null ? "–" : `${r.design.dz > 0 ? "+" : ""}${formatNumber(r.design.dz, 3)}`])} />
        <div className="tools"><button onClick={() => void run(async () => {
          const f = await pickOutput("", "yapilan-yol", ["csv"]);
          if (f) await writeText(f, csv([[t("roadStation"), t("roadZ"), t("roadLeft"), t("roadRight"), t("roadRed"), t("builtDz")], ...got.rows.map((r) => [r.s, r.z, r.edges?.[0] ?? null, r.edges?.[1] ?? null, r.design?.z ?? null, r.design?.dz ?? null])]));
        })}>CSV</button></div>
        <div className="applyrow"><button className="primary" disabled={!roads} onClick={() => {
          const id = roads!.length ? Math.max(...roads!.map((r) => r.id)) + 1 : 0;
          const name = got.name ?? t("builtDraft", String(id + 1));
          onRoads([...roads!, { id, name, road: got.road }], id);
          onMessage(t("builtDone", name));
        }}>{t("builtUse")}</button></div>
      </>}
      <small hidden>{st.regions.length}</small>
    </>
  );
}
function Expropriate({ layers, run, busy, mark, onDrawn, onMessage }: Shared) {
  const [margin, setMargin] = useState(1);
  const [parcels, setParcels] = useState(layers.find((l) => /parsel|parcel/i.test(l)) ?? "");
  const [got, setGot] = useState<{ area: number; rings: P2[][]; parcels: { id: number; name: string | null; area: number; taken: number; left: number; rings: P2[][] }[]; open: number[] } | null>(null);
  const go = (draw?: string) => void run(async () => {
    const r = await roadJob<NonNullable<typeof got>>({ do: "expropriate", margin, parcels, ...(draw ? { draw } : {}) });
    setGot(r);
    mark({ shapes: [...r.rings.map((points) => ({ points, color: "#ff8a3d", closed: true })), ...r.parcels.flatMap((p) => p.rings).map((points) => ({ points, color: "#ff8a3d", closed: true, fill: "#ff8a3d33", width: 1 }))], marks: [] });
    if (draw) (await onDrawn(), onMessage(t("exproDrawn")));
  });
  return (
    <>
      <p className="hint">{t("exproHint")}</p>
      <Num label={t("exproMargin")} value={margin} min={0} max={100} onChange={(v) => v !== null && setMargin(v)} />
      <Choice label={t("exproParcels")} value={parcels} options={[["", "–"], ...layers.map((l) => [l, l] as const)]} onChange={setParcels} />
      <div className="tools"><button className="primary" disabled={busy} onClick={() => go()}>{t("exproRun")}</button><button disabled={busy || !got} onClick={() => go("KAMULASTIRMA")}>{t("spaceDraw")}</button></div>
      {got && <>
        <Table head={[t("wordParcel"), t("exproArea"), t("exproTaken"), t("exproLeft")]} rows={[...got.parcels.map((p) => [p.name ?? "–", withUnit("area", p.area, 2), withUnit("area", p.taken, 2), withUnit("area", p.left, 2)]), [<strong key="s">{t("exproWhole")}</strong>, "", <strong key="a">{withUnit("area", got.area, 2)}</strong>, ""]]} />
        {got.open.length > 0 && <p className="warn">{t("exproOpen", formatCount(got.open.length))}</p>}
        <div className="tools"><button onClick={() => void run(async () => {
          const f = await pickOutput("", "kamulastirma", ["csv"]);
          if (f) await writeText(f, csv([[t("wordParcel"), t("exproArea"), t("exproTaken"), t("exproLeft")], ...got.parcels.map((p) => [p.name, p.area, p.taken, p.left])]));
        })}>CSV</button></div>
      </>}
    </>
  );
}
const LINE = "#ffc700";
function Zero({ ask, run, busy, mark, onRoute, onPage }: Shared) {
  const [p, setP] = useState<P2[]>([]);
  const [grade, setGrade] = useState(6);
  const [got, setGot] = useState<{ line: P3[]; length: number; pis: RoadSettings["pis"] } | null>(null);
  useEffect(() => ask((q) => (setGot(null), setP((l) => (l.length > 1 ? [q] : [...l, q])))), []);
  useEffect(() => mark({ shapes: got ? [{ points: got.line.map((q): P2 => [q[0], q[1]]), color: LINE, dashed: true }] : [], marks: p.map((at, i) => ({ at, color: LINE, label: i ? "B" : "A" })) }), [p, got]);
  return (
    <>
      <p className="hint">{t("zeroHint")}</p>
      <p>A {p[0] ? `${formatNumber(p[0][0], 2)}, ${formatNumber(p[0][1], 2)}` : "–"}<br />B {p[1] ? `${formatNumber(p[1][0], 2)}, ${formatNumber(p[1][1], 2)}` : "–"}</p>
      <Num label={t("zeroGrade")} value={grade} min={0.1} max={50} onChange={(v) => v !== null && (setGrade(v), setGot(null))} />
      <div className="tools"><button className="primary" disabled={busy || p.length < 2} onClick={() => void run(async () => setGot(await roadJob({ do: "zero", a: p[0], b: p[1], grade })))}>{t("zeroRun")}</button></div>
      {got && <><p>{t("zeroFound", withUnit("length", got.length, 1), formatCount(got.pis.length))}</p><div className="applyrow"><button className="primary" onClick={() => (onRoute(got.pis.map(({ x, y }) => ({ x, y })), t("zeroName")), onPage(""))}>{t("routeUse")}</button></div></>}
    </>
  );
}
function Fit({ picked, run, busy, mark, onRoute, onPage }: Shared) {
  const [ids, setIds] = useState<readonly number[]>(() => picked());
  const [tolerance, setTolerance] = useState(0.1);
  const [got, setGot] = useState<{ pis: RoadSettings["pis"]; rms: number; most: number; rows: { name: string; at: P2; s: number; off: number }[] } | null>(null);
  useEffect(() => mark({ shapes: got ? [{ points: got.pis.map((q): P2 => [q.x, q.y]), color: LINE, dashed: true }] : [], marks: (got?.rows ?? []).filter((r) => Math.abs(r.off) > tolerance).map((r) => ({ at: r.at, color: WALL, label: formatNumber(r.off, 2) })) }), [got]);
  return (
    <>
      <p className="hint">{t("fitHint")}</p>
      <div className="tools"><button onClick={() => (setIds(picked()), setGot(null))}>{t("fitPick")}</button><small>{t("builtPicked", formatCount(ids.length))}</small></div>
      <Num label={t("fitTolerance")} value={tolerance} min={0.001} max={50} onChange={(v) => v !== null && setTolerance(v)} />
      <div className="tools"><button className="primary" disabled={busy || !ids.length} onClick={() => void run(async () => setGot(await roadJob({ do: "fit", ids, tolerance })))}>{t("fitRun")}</button></div>
      {got && <>
        <p>{t("fitFound", formatCount(got.pis.length), formatNumber(got.rms, 3), formatNumber(got.most, 3))}</p>
        <Table head={[t("wordPoint"), t("roadStation"), t("fitOff")]} warn={(i) => Math.abs(got.rows[i].off) > tolerance} rows={got.rows.map((r) => [r.name || "–", formatNumber(r.s, 2), formatNumber(r.off, 3)])} />
        <div className="applyrow"><button className="primary" onClick={() => (onRoute(got.pis, t("fitName")), onPage(""))}>{t("routeUse")}</button></div>
      </>}
    </>
  );
}
function Through({ form, set, roads, roadId, ask, run, mark, onMessage }: Shared) {
  const [i, setI] = useState(1);
  const own = roads?.find((r) => r.id === roadId)?.road;
  useEffect(() => {
    if (!own || form.pis.length < 3) return;
    ask((q) => void run(async () => {
      const { r } = await roadJob<{ r: number }>({ do: "through", road: own, at: i, q });
      mark({ shapes: [], marks: [{ at: q, color: LINE, label: `R ${formatNumber(r, 2)}` }] });
      set({ pis: form.pis.map((p, k) => (k === i ? { ...p, r: formatPlain(r, 3) } : p)) });
      onMessage(t("throughDone", String(i + 1), formatNumber(r, 2)));
    }));
  }, [i, own]);
  if (form.pis.length < 3) return <p className="hint">{t("roadNoPi")}</p>;
  return (
    <>
      <p className="hint">{t("throughHint")}</p>
      <Choice label={t("roadPiPick")} value={String(i)} options={form.pis.slice(1, -1).map((_, k) => [String(k + 1), `S${k + 2}`] as const)} onChange={(v) => setI(Number(v))} />
    </>
  );
}

const PAGES: Record<keyof typeof ROAD_PAGES, (p: Shared) => ReactNode> = {
  vertical: Vertical, fixed: Fixed, parts: Parts, slopes: Slopes, types: Types, link: LinkPage, split: Split, join: Join, options: Options, depots: Depots, asBuilt: AsBuilt, expropriate: Expropriate, zero: Zero, fit: Fit, through: Through,
};
