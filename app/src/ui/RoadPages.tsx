/** Yolun ayrıntı kutuları (parçalar, şev kuralları, depolar) ve boy kesitin altındaki uygunluk bantları. Hesabı `pegax_project::road`'dadır. */
import { useEffect, useMemo, useState } from "react";
import { formatExact, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { roadJob, type Band, type BandCell, type Bands, type Fix, type P2, type RoadMore, type RoadPart, type RoadReport, type RoadSettings, type RoadType, type Section, type SlopeLimit, type SlopeRule, type Stratum, type Strip } from "./api";
import { Check, Choice, Field, Num, Table, Text } from "./form";
import { km, pvisOf, ruleText, stationsOf, type RoadForm } from "./RoadPanel";
import type { Stations } from "./stations";
import { SectionChart, valueAt } from "./SectionChart";
import { withUnit } from "./units";

/** `pegax_calc::bands` */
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
export function BandRows({ bands, report, stations, station, onFix, onGo, onHover }: { bands: Bands; report: RoadReport; stations: Stations; station: number | null; onFix?(f: Fix): void; onGo(s: number): void; onHover(s: number | null): void }) {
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
          {cell.fix && onFix && <button className="primary" onClick={() => (onFix(cell.fix!), setAt(null))}>{fixText(cell.fix)}</button>}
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
  form: RoadForm;
  set(change: Partial<RoadForm>): void;
  report: RoadReport | null;
  /** çalışılan yolun ayarları; yarım yazılmış ayar varken null */
  own: RoadSettings | null;
  surfaces: readonly { id: number; name: string }[];
  strip: Strip | null;
}
type Shared = RoadPageProps & { st: Stations; at: number; more(c: Partial<RoadMore>): void };

/** Yolun parça, şev ve depo ayarları: her biri kendi iletişim kutusundadır. */
export function RoadPages(p: RoadPageProps) {
  const { form, report } = p;
  const st = useMemo(() => stationsOf(form, report), [form.base, form.equations, report?.length]);
  const shared: Shared = { ...p, st, at: parseNumber(form.station) ?? form.base, more: (c) => p.set({ more: { ...form.more, ...c } }) };
  const Page = PAGES[p.page];
  return <section className="surfacepage" data-page={p.page}><Page {...shared} /></section>;
}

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
/** Yolun bütün boyundaki parçalar ya da yalnız bir tipinki. */
function Parts({ form, more }: Shared) {
  const { types, parts } = form.more;
  const [at, setAt] = useState(-1);
  const own = types[at] as RoadType | undefined;
  const edit = (c: Partial<RoadType>) => more({ types: types.map((q, k) => (k === at ? { ...q, ...c } : q)) });
  return (
    <>
      <p className="hint">{t("partHint")}</p>
      {types.length > 0 && <Choice label={t("partOf")} value={String(at)} options={[["-1", t("partWhole")], ...types.map((q, i) => [String(i), q.name] as const)]} onChange={(v) => setAt(Number(v))} />}
      {own && <Check label={t("typeParts")} value={!!own.parts} onChange={(on) => edit({ parts: on ? parts : null })} />}
      {own ? own.parts && <PartList parts={own.parts} onChange={(parts) => edit({ parts })} /> : <PartList parts={parts} onChange={(parts) => more({ parts })} />}
    </>
  );
}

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

function Slopes({ form, more, own, report, surfaces, st, at }: Shared) {
  const { slopeRules, strata, limits, wallStep, wallMost } = form.more;
  const [single, setSingle] = useState<{ cut: number; fill: number } | null>(null);
  // tek şevli hali: kurallar ve sınır olmadan
  useEffect(() => {
    setSingle(null);
    if (!own || !slopeRules.length) return;
    let live = true;
    roadJob<{ cut: number; fill: number }>({ do: "measure", road: { ...own, slopeRules: [], limits: [], strata: [] } }).then((v) => live && setSingle(v), () => {});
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

const PAGES = { parts: Parts, slopes: Slopes, depots: Depots } as const;
export type RoadPage = keyof typeof PAGES;
