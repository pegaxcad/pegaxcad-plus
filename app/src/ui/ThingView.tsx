/** Özellikler paletinde modül nesnesi: yüzey, yol, some, kazı alanı, baca, boru, kavşak. Değişiklik `apply` ile tek adımdır. */
import { Fragment, type ReactNode } from "react";
import { formatCount, formatNumber, parseNumber, isMessage, t, type MessageKey } from "../i18n";
import {
  PLAIN_STYLE, type DigArea, type DigEdge, type JunctionArmEdit, type JunctionEdit, type JunctionSettings, type Input, type Modules, type P2, type RoadNumber, type RoadSettings, type SurfaceStyle, type TerrainReport, type TerrainSettings, type UtilityNet, type UtilityNodeEdit,
  type UtilityPipeEdit,
} from "./api";
import { isRun, levelsOf, shapeOf, withShape } from "./DigParts";
import { edgeWay, facing, whole } from "./DigPanel";
import { change, partIn, withEdge } from "./flows/dig";
import { netName, withNet, withPipe } from "./flows/network";
import { patchRoad, pvisFull, roadName, roadsOf, withRoads, type Pi, type Pvi } from "./flows/road";
import { patch } from "./flows/surface";
import type { Site, Thing } from "./flows/site";
import { junctionProblem, withCorner } from "./flows/volume";
import { Cell, hex } from "./form";
import { JUNCTION_DEFAULTS } from "./JunctionPanel";
import type { Outcome } from "./Overlay";
import { BENCHES, km, TOPO } from "./RoadPanel";
import { withStart } from "./flows/roadjobs";
import { find, utilitySettings, withNode } from "./UtilityPanel";
import { shadeRows } from "./surfaces";
import { withUnit } from "./units";

const at = <T extends { at: P2 }>(l: readonly T[], p: P2) => l.find((v) => Math.hypot(v.at[0] - p[0], v.at[1] - p[1]) < 0.05);

export interface ThingProps {
  thing: Thing;
  work: TerrainSettings | null;
  modules: Modules;
  report: TerrainReport | null;
  found: Outcome;
  layers: readonly string[];
  /** nokta grupları */
  groups: readonly string[];
  apply(title: string, f: (site: Site) => Promise<unknown>): void;
  onRun(id: string): void;
  /** komutun akışını değil penceresini açar */
  onWindow(id: string): void;
  onThing(t: Thing | null): void;
}
/** Bir satır: yalnız gösterilen değer, yazılan sayı ya da seçim. */
export const Row = ({ label, children }: { label: string; children: ReactNode }) => <><dt>{label}</dt><dd title={typeof children === "string" ? children : undefined}>{children}</dd></>;
export const Rows = ({ title, children }: { title: string; children: ReactNode }) => <><h2 className="sec">{title}</h2><dl className="kv">{children}</dl></>;
export function Num({ label, value, digits = 3, suffix = "", none, ok, onChange }: { label: string; value: number | null | undefined; digits?: number; suffix?: string; none?: string; ok?(v: number): boolean; onChange(v: number | null): void }) {
  return <Row label={label}><Cell label={label} value={value == null ? null : formatNumber(value, digits).replace(/(\.\d*?)0+$/, "$1").replace(/\.$/, "")} suffix={suffix} none={none ?? ""}
    ok={(s) => (!s && none !== undefined) || (Number.isFinite(parseNumber(s) ?? NaN) && (ok?.(parseNumber(s)!) ?? true))} onChange={(s) => onChange(s ? parseNumber(s) : null)} /></Row>;
}
export const Word = ({ label, value, onChange }: { label: string; value: string; onChange(v: string): void }) => <Row label={label}><Cell label={label} value={value} ok={(s) => !!s.trim()} onChange={(s) => onChange(s.trim())} /></Row>;
export const Choice = ({ label, value, list, onChange }: { label: string; value: string | number; list: readonly (readonly [string | number, string])[]; onChange(v: string): void }) => (
  <Row label={label}><select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)}>{list.map(([k, name]) => <option key={k} value={k}>{name}</option>)}</select></Row>
);
export const Flag = ({ label, value, onChange }: { label: string; value: boolean; onChange(v: boolean): void }) => <Choice label={label} value={value ? 1 : 0} list={[[1, t("thOn")], [0, t("thOff")]]} onChange={(v) => onChange(v === "1")} />;
export const Acts = ({ ids, onRun }: { ids: readonly string[]; onRun(id: string): void }) => <div className="tools">{ids.map((id) => <button key={id} data-command={id} onClick={() => onRun(id)}>{t((isMessage(`c_${id}`) ? `c_${id}` : id) as MessageKey)}</button>)}</div>;

/** Nesnenin temizlenebilen parçası: sayısı ve kaldırma düğmesi. */
const Clear = ({ label, count, onClear }: { label: string; count: number; onClear(): void }) => count > 0 && <Row label={label}><span className="clearable">{formatCount(count)}<button className="link" aria-label={`${label}: ${t("terrainBoundaryClear")}`} onClick={onClear}>{t("terrainBoundaryClear")}</button></span></Row>;
/** Bir parçayı kaldıran satır. */
const Gone = ({ label, onClick }: { label: string; onClick(): void }) => <Row label=""><button className="link" aria-label={label} title={label} onClick={onClick}>{t("flDrop")}</button></Row>;
/** Ara, ana ve yarım eğrinin yazılmamış rengi. */
const CONTOUR = ["#8a7f5c", "#c9a04a", "#6d6a58"];
const WEIGHTS = [0, 13, 18, 25, 35, 50, 70];

const ShadeKey = ({ report, shade }: { report: TerrainReport | null; shade: SurfaceStyle["shade"] }) => {
  const rows = shadeRows(report, shade);
  return rows.length > 0 && <ul className="legend" aria-label={t("terrainShade")}>{rows.map((q, i) => <li key={i}><i style={{ background: hex(q.color) }} />{q.name}<span className="end">{withUnit("area", q.area, 2)}</span></li>)}</ul>;
};
function SurfaceThing({ thing, work, report, layers, groups, apply, onRun }: ThingProps & { thing: { id: number } }) {
  const own = work?.surfaces?.find((s) => s.id === thing.id);
  if (!own || !work) return null;
  const style: SurfaceStyle = { ...PLAIN_STYLE, ...own.style };
  const ground = work.ground.kind === "named" && work.ground.id === own.id;
  const info = report?.surfaces.find((s) => s.id === own.id)?.info;
  const level = ground ? report?.surface : null;
  const step = style.interval ?? (ground ? report?.interval : null) ?? null;
  const change = (by: Parameters<typeof patch>[2]) => apply(t("thSurface"), async (site) => site.put(patch(await site.terrain(), own.id, by)));
  const look = (by: Partial<SurfaceStyle>) => change((s) => ({ style: { ...PLAIN_STYLE, ...s.style, ...by } }));
  const line = report?.surfaces.find((s) => s.id === own.id);
  const others = (work.surfaces ?? []).filter((s) => s.id !== own.id);
  /** eklenebilecek kaynaklar: bütün çizim, katman, nokta grubu, başka yüzey */
  const addable: [string, string][] = [
    ["", t("thChooseSource")],
    ...(["points", "contours", "triangles"] as const).flatMap((k) => { const name = t(k === "points" ? "surfPoints" : k === "contours" ? "surfContours" : "surfTriangles"); return [[`${k}:`, `${name}: ${t("terrainAll")}`], ...layers.flatMap((l, i) => (l ? [[`${k}:${i}`, `${name}: ${l}`] as [string, string]] : []))] as [string, string][]; }),
    ...groups.map((g): [string, string] => [`group:${g}`, t("thSourceGroup", g)]), ...others.map((s): [string, string] => [`surface:${s.id}`, s.name]),
  ];
  const add = (v: string) => {
    const [kind, rest] = [v.slice(0, v.indexOf(":")), v.slice(v.indexOf(":") + 1)];
    if (kind) change((s) => ({ inputs: [...s.inputs, (kind === "group" ? { kind, name: rest } : kind === "surface" ? { kind, id: Number(rest) } : { kind, layer: rest ? Number(rest) : null }) as Input] }));
  };
  const source = own.inputs.map((i) =>
    i.kind === "objects" ? t("thSourcePicked") : i.kind === "group" ? t("thSourceGroup", i.name) : i.kind === "surface" ? (work.surfaces?.find((s) => s.id === i.id)?.name ?? "") : i.layer === null ? t("terrainAll") : t("thSourceLayer", layers[i.layer] ?? ""));
  return (
    <>
      <p className="thingname"><strong>{t("thSurface")} (1)</strong></p>
      <Rows title={t("propGeneral")}>
        <Word label={t("editName")} value={own.name} onChange={(name) => change({ name })} />
      </Rows>
      <Rows title={t("thData")}>
        {source.map((name, i) => <Row key={i} label={i ? "" : t("thSource")}><span className="clearable"><span>{name}</span>{source.length > 1 && <button className="link" aria-label={t("thSourceDrop", name)} title={t("thSourceDrop", name)} onClick={() => change((s) => ({ inputs: s.inputs.filter((_, k) => k !== i) }))}>×</button>}</span></Row>)}
        <Choice label={t("thSourceAdd")} value="" list={addable} onChange={add} />
        <Row label={t("thPoints")}>{formatCount(info?.vertices ?? 0)}</Row>
        <Row label={t("thTriangles")}>{formatCount(info?.triangles ?? 0)}</Row>
        <Num label={t("thEdge")} value={own.maxEdge || null} digits={2} suffix=" m" none={t("thOff")} ok={(v) => v >= 0} onChange={(v) => change({ maxEdge: v ?? 0 })} />
        <Flag label={t("thFit")} value={own.fit} onChange={(fit) => change({ fit })} />
        <Flag label={t("surfBreaklines")} value={own.breaklines} onChange={(breaklines) => change({ breaklines })} />
        <Clear label={t("thBreaks")} count={own.breaks?.length ?? 0} onClear={() => change({ breaks: [] })} />
        <Clear label={t("thOuter")} count={own.outer?.length ?? 0} onClear={() => change({ outer: [] })} />
        <Clear label={t("thHoles")} count={own.holes?.length ?? 0} onClear={() => change({ holes: [] })} />
        <Clear label={t("thHides")} count={own.hide?.length ?? 0} onClear={() => change({ hide: [] })} />
        {line?.cycle && <Row label={t("thNote")}>{t("surfCycle")}</Row>}
        {line && !line.info && <Row label={t("thNote")}>{t("terrainFailed")}</Row>}
      </Rows>
      <Rows title={t("thLook")}>
        <Flag label={t("thTriangles2")} value={style.triangles} onChange={(triangles) => look({ triangles })} />
        <Flag label={t("thContours")} value={style.interval !== 0} onChange={(on) => look({ interval: on ? null : 0 })} />
        {style.interval !== 0 && <>
          <Num label={t("thMinor")} value={step} digits={2} suffix=" m" ok={(v) => v > 0} onChange={(interval) => look({ interval })} />
          <Num label={t("thMajor")} value={step === null ? null : step * style.major} digits={2} suffix=" m" ok={(v) => v > 0} onChange={(v) => look({ major: Math.max(1, Math.round(v! / (step || 1))) })} />
          <Flag label={t("c_surfaceHalf")} value={style.half} onChange={(half) => look({ half })} />
          {style.half && <Num label={t("surfHalfGap")} value={style.halfGap} digits={2} ok={(v) => v > 0} onChange={(v) => look({ halfGap: v! })} />}
          <Choice label={t("c_surfaceSmooth")} value={style.smooth} list={([0, 1, 2, 3] as const).map((k) => [k, t(`surfSmooth${k}`)])} onChange={(v) => look({ smooth: Number(v) })} />
          <Flag label={t("thLabels")} value={style.labels} onChange={(labels) => look({ labels })} />
          {style.labels && <>
            <Num label={t("surfLabelGap")} value={style.labelGap || null} digits={2} none={t("surfOnce")} ok={(v) => v >= 0} onChange={(v) => look({ labelGap: v ?? 0 })} />
            <Num label={t("surfLabelHeight")} value={style.labelHeight || null} digits={2} none={t("surfAuto")} ok={(v) => v >= 0} onChange={(v) => look({ labelHeight: v ?? 0 })} />
          </>}
          {(["surfMinor", "surfMajorLine", "surfHalfLine"] as const).map((k, i) => (i < 2 || style.half) && (
            <Row key={k} label={t(k)}><span className="clearable">
              <input type="color" aria-label={t("surfColor", t(k))} value={style.colors[i] === null ? CONTOUR[i] : hex(style.colors[i]!)} onChange={(e) => look({ colors: style.colors.with(i, parseInt(e.target.value.slice(1), 16)) as SurfaceStyle["colors"] })} />
              <select aria-label={t("surfWeight", t(k))} value={style.weights[i]} onChange={(e) => look({ weights: style.weights.with(i, Number(e.target.value)) as SurfaceStyle["weights"] })}>{WEIGHTS.map((w) => <option key={w} value={w}>{w ? `${formatNumber(w / 100, 2)} mm` : t("surfThinLine")}</option>)}</select>
            </span></Row>
          ))}
        </>}
        <Flag label={t("surfVertexLevels")} value={style.vertexLevels} onChange={(vertexLevels) => look({ vertexLevels })} />
        <Choice label={t("thShade")} value={style.shade} list={(["none", "slope", "aspect", "level"] as const).map((k) => [k, t(`thShade_${k}`)])} onChange={(v) => look({ shade: v as SurfaceStyle["shade"] })} />
      </Rows>
      {ground && <ShadeKey report={report} shade={style.shade} />}
      {info && <Rows title={t("thResult")}>
        <Row label={t("editArea")}>{withUnit("area", info.area, 2)}</Row>
        {level && <><Row label={t("propLowest")}>{`${formatNumber(level.zMin, 2)} m`}</Row><Row label={t("propHighest")}>{`${formatNumber(level.zMax, 2)} m`}</Row></>}
      </Rows>}
      <Acts ids={["surfacePoints", "surfaceCheck", "surfaceEdits"]} onRun={onRun} />
      <div className="tools"><button onClick={() => change({ style: PLAIN_STYLE })}>{t("thStyleReset")}</button></div>
    </>
  );
}

const has = (v: number | null | undefined): v is number => v !== null && v !== undefined && Number.isFinite(v);
/** Yazılmamış değerin yerinde hesabın önerisi: `Öneri: 120`. */
const auto = (v: number | null | undefined, digits = 2) => (has(v) ? t("thAuto", formatNumber(v, digits)) : t("flAuto"));

function RoadThing({ thing, work, report, apply, onRun, onWindow }: ThingProps & { thing: { id: number } }) {
  const own = work && roadsOf(work).find((r) => r.id === thing.id);
  if (!own || !work) return null;
  const r = (work.roadId ?? 0) === own.id ? report?.road : null;
  const change = (by: Partial<RoadSettings>) => apply(t("road"), async (site) => site.put(patchRoad(await site.terrain(), own.id, by)));
  const number = (label: MessageKey, key: RoadNumber, digits = 2, suffix = "") => (
    <Num label={t(label)} value={own.road[key]} digits={digits} suffix={has(own.road[key]) ? suffix : ""} none={auto(r?.used[key], digits)} ok={(v) => v >= 0} onChange={(v) => change({ [key]: v })} />
  );
  return (
    <>
      <p className="thingname"><strong>{t("road")} (1)</strong></p>
      <Rows title={t("propGeneral")}>
        <Word label={t("editName")} value={roadName(own)} onChange={(name) => apply(t("road"), async (site) => {
          const s = await site.terrain();
          await site.put(withRoads(s, roadsOf(s).map((q) => (q.id === own.id ? { ...q, name } : q)), own.id));
        })} />
        <Num label={t("thStart")} value={own.road.start} onChange={(v) => apply(t("road"), async (site) => {
          const s = await site.terrain();
          await site.put(patchRoad(s, own.id, withStart(roadsOf(s).find((q) => q.id === own.id)!.road, v ?? 0)));
        })} />
        {own.road.equations.length > 0 && <Row label={t("roadEquations")}>{formatCount(own.road.equations.length)}</Row>}
        <Choice label={t("roadClass")} value={own.road.class} list={["B", "1", "2", "3", "4", "CB", "CI", "KB", "KI"].map((k) => [k, k])} onChange={(v) => change({ class: v })} />
        <Choice label={t("roadTopo")} value={own.road.topo} list={TOPO.map(([k, name]) => [k, t(name)])} onChange={(v) => change({ topo: v })} />
        {number("roadSpeed", "speed", 0, " km/h")}{number("roadEmax", "emax", 1)}
      </Rows>
      <Rows title={t("roadStepPlatform")}>
        {number("roadLanes", "lanes")}{number("roadShoulder", "shoulder")}{number("roadMedian", "median")}{number("roadCrossfall", "crossfall")}{number("roadPavement", "pavement")}
        <Flag label={t("roadStepSuper")} value={own.road.superelevation} onChange={(superelevation) => change({ superelevation })} />
        <Flag label={t("c_roadWidening")} value={own.road.widening} onChange={(widening) => change({ widening })} />
      </Rows>
      <Rows title={t("roadStepSlope")}>{number("roadCutSlope", "cutSlope")}{number("roadFillSlope", "fillSlope")}{number("roadDitchDepth", "ditchDepth")}{number("roadDitchWidth", "ditchWidth")}{number("roadDitchSlope", "ditchSlope")}{BENCHES.map(([k, label]) => <Fragment key={k}>{number(label, k)}</Fragment>)}</Rows>
      <Rows title={t("thEarthwork")}>
        {number("roadInterval", "interval")}{number("roadCompaction", "compaction")}{number("roadTopsoil", "topsoil")}
        <Flag label={t("roadCorrection")} value={own.road.curveCorrection} onChange={(curveCorrection) => change({ curveCorrection })} />
      </Rows>
      {r && <Rows title={t("thResult")}>
        <Row label={t("thLength")}>{withUnit("length", r.length, 2)}</Row>
        <Row label={t("terrainCut")}>{withUnit("volume", r.cut, 1)}</Row><Row label={t("terrainFill")}>{withUnit("volume", r.fill, 1)}</Row>
        <Row label={t("groupCheck")}>{r.problems.length + r.issues.filter((q) => q.severity === "error").length ? t("thErrors", formatCount(r.problems.length + r.issues.filter((q) => q.severity === "error").length)) : t("thNoError")}</Row>
      </Rows>}
      <Acts ids={["roadProfile", "roadSection", "roadStations", "roadCheck"]} onRun={onRun} />
      <div className="tools"><button onClick={() => onWindow("roadMenu")} title={t("roadViewTitle")}>{t("roadViewOpen")}</button></div>
    </>
  );
}
function PiThing({ thing, work, report, apply, onRun, onThing }: ThingProps & { thing: { id: number; at: number } }) {
  const own = work && roadsOf(work).find((r) => r.id === thing.id);
  const p = own?.road.pis[thing.at];
  if (!own || !p) return null;
  const r = (work!.roadId ?? 0) === own.id ? report?.road : null;
  const k = r?.curves.findIndex((c) => c.at === thing.at) ?? -1;
  const c = k >= 0 ? r!.curves[k] : undefined;
  const inner = thing.at > 0 && thing.at < own.road.pis.length - 1;
  const change = (by: Partial<Pi>) => apply(t("thPi"), async (site) => {
    const s = await site.terrain();
    return site.put(patchRoad(s, own.id, { pis: roadsOf(s).find((q) => q.id === own.id)!.road.pis.map((q, i) => (i === thing.at ? { ...q, ...by } : q)) }));
  });
  const positive = (v: number) => v >= 0;
  return (
    <>
      <p className="thingname"><strong>{t("thPi")} ({thing.at})</strong> <button className="link" onClick={() => onThing({ kind: "road", id: own.id })}>{roadName(own)}</button></p>
      <Rows title={t("propGeneral")}>
        <Num label="E" value={p.x} onChange={(v) => v !== null && change({ x: v })} /><Num label="N" value={p.y} onChange={(v) => v !== null && change({ y: v })} />
        {has(c?.ts) && <Row label={t("roadStation")}>{km(c.ts)}</Row>}
      </Rows>
      {inner && <Rows title={t("roadStepCurve")}>
        <Num label={t("flRadius")} value={p.r} none={auto(c?.r)} ok={(v) => v > 0} onChange={(r) => change({ r })} />
        <Num label={t("flSpiral")} value={p.ls} none={auto(c?.ls)} ok={positive} onChange={(ls) => change({ ls })} />
        <Num label={t("thSpiralOut")} value={p.ls2} none={auto(c?.ls2)} ok={positive} onChange={(ls2) => change({ ls2 })} />
        <Num label={t("flRadius2")} value={p.r2} none="–" ok={(v) => v > 0} onChange={(r2) => change({ r2 })} />
        {has(p.r2) && <Num label={t("thMidSpiral")} value={p.lm} none="–" ok={positive} onChange={(lm) => change({ lm })} />}
        {has(p.r2) && <Num label={t("thArc")} value={p.la} none={auto(c ? c.m1 - c.sc : null)} ok={positive} onChange={(la) => change({ la })} />}
        <Num label={t("flBank")} value={p.e} none={auto(r?.rates[k]?.[0], 1)} ok={(v) => v >= 0 && v <= 15} onChange={(e) => change({ e })} />
        {has(p.r2) && <Num label={t("thBank2")} value={p.e2} none={auto(r?.rates[k]?.[1], 1)} ok={(v) => v >= 0 && v <= 15} onChange={(e2) => change({ e2 })} />}
      </Rows>}
      {c && <Rows title={t("thResult")}>
        <Row label={t("thTangent")}>{withUnit("length", c.t, 2)}</Row><Row label={t("thCurveLength")}>{withUnit("length", c.st - c.ts, 2)}</Row><Row label={t("thExternal")}>{withUnit("length", c.external, 2)}</Row>
      </Rows>}
      <Acts ids={inner ? ["roadIp", "roadCurve", "roadThrough"] : ["roadIp"]} onRun={onRun} />
    </>
  );
}
function PviThing({ thing, work, report, apply, onRun, onThing }: ThingProps & { thing: { id: number; at: number } }) {
  const own = work && roadsOf(work).find((r) => r.id === thing.id);
  const r = own && (work!.roadId ?? 0) === own.id ? report?.road : null;
  const pvis = own ? pvisFull(own.road, r ?? null) : [];
  const p = pvis[thing.at];
  if (!own || !p) return null;
  const used = r?.pvis[thing.at];
  const grade = (i: number) => (pvis[i] && pvis[i + 1] ? ((pvis[i + 1].z - pvis[i].z) / (pvis[i + 1].s - pvis[i].s)) * 100 : null);
  const [a, b] = [grade(thing.at - 1), grade(thing.at)];
  const l = p.l ?? used?.l ?? null;
  const inner = thing.at > 0 && thing.at < pvis.length - 1;
  const change = (by: Partial<Pvi>) => apply(t("thPvi"), async (site) => site.put(patchRoad(await site.terrain(), own.id, { pvis: pvis.map((q, i) => (i === thing.at ? { ...q, ...by } : q)) })));
  return (
    <>
      <p className="thingname"><strong>{t("thPvi")} ({thing.at + 1})</strong> <button className="link" onClick={() => onThing({ kind: "road", id: own.id })}>{roadName(own)}</button></p>
      <Rows title={t("roadStepProfile")}>
        <Num label={t("roadStation")} value={p.s} digits={2} ok={(v) => (!pvis[thing.at - 1] || v > pvis[thing.at - 1].s) && (!pvis[thing.at + 1] || v < pvis[thing.at + 1].s)} onChange={(s) => s !== null && change({ s })} />
        <Num label={t("roadZ")} value={p.z} onChange={(z) => z !== null && change({ z })} />
        {inner && <Num label={t("flPviLength")} value={p.l} digits={2} none={auto(used?.l)} ok={(v) => v >= 0} onChange={(l) => change({ l, k: undefined })} />}
        {inner && has(a) && has(b) && Math.abs(b - a) > 1e-9 && <Num label="K" value={l === null ? null : l / Math.abs(b - a)} digits={2} ok={(v) => v > 0} onChange={(k) => k !== null && change({ k, l: null })} />}
        {inner && has(a) && has(b) && Math.abs(b - a) > 1e-9 && <Num label={t("thRadiusV")} value={l === null ? null : (100 * l) / Math.abs(b - a)} digits={0} ok={(v) => v > 0} onChange={(v) => v !== null && change({ k: v / 100, l: null })} />}
        {thing.at < pvis.length - 1 && <Num label={t("thGradeLock")} value={p.grade} digits={3} none={t("thNoLock")} ok={(v) => Math.abs(v) < 50} onChange={(g) => change({ grade: g ?? undefined })} />}
        {has(a) && <Row label={t("roadGradeIn")}>{`%${formatNumber(a, 2)}`}</Row>}{has(b) && <Row label={t("roadGradeOut")}>{`%${formatNumber(b, 2)}`}</Row>}
      </Rows>
      <Acts ids={["roadVertical", "roadGrade"]} onRun={onRun} />
    </>
  );
}
function DigThing({ thing, modules, found, apply, onRun, onWindow, onThing }: ThingProps & { thing: { stage: number; at: number } }) {
  const s = whole(modules.dig);
  const a = s.stages[thing.stage]?.areas[thing.at];
  if (!a) return null;
  const part = partIn(s, found.dig, thing.stage, thing.at);
  const put = (by: Partial<DigArea>) => apply(t("c_dig"), async (site) => site.set("dig", change(whole(site.modules().dig), thing.stage, thing.at, by)));
  const z = levelsOf(a);
  const flat = z.every((v) => v !== null && Math.abs(v - z[0]!) < 0.0005);
  const cut = shapeOf(a, true);
  const shape = (by: Partial<typeof cut>) => put({ ...withShape(true, { ...cut, ...by }), ...withShape(false, { ...shapeOf(a, false), ...by }), rules: a.rules });
  const run = isRun(a);
  const wide: readonly [number, number] = a.widths ?? [a.width / 2, a.width / 2];
  const alike = ["lean", "gap", "slope", "fillSlope", "benchHeight", "benchWidth", "cutShape", "fillShape", "right", "widths", "width"] as const;
  return (
    <>
      <p className="thingname"><strong>{t(run ? "thDigLine" : "thDigArea")} (1)</strong></p>
      <Rows title={t("propGeneral")}>
        <Word label={t("editName")} value={a.name} onChange={(name) => put({ name })} />
        {s.stages.length > 1 && <Row label={t("thStage")}>{s.stages[thing.stage].name}</Row>}
        <Choice label={t("ruleKind")} value={a.kind} list={run ? [["line", t("digFillToo")], ["trench", t("thDigCutOnly")]] : [["foundation", t("thDigPit")], ["platform", t("thDigPad")]]} onChange={(v) => put({ kind: v as DigArea["kind"] })} />
      </Rows>
      <Rows title={t("thData")}>
        <Num label={t("flBaseLevel")} value={flat ? z[0] : null} none={z.some((v) => v !== null) ? t("editMixed") : "–"} onChange={(v) => v !== null && put({ level: v, levels: z.map(() => v) })} />
        {!flat && z.length <= 40 && z.map((v, i) => <Num key={i} label={t("thCorner", String(i + 1))} value={v} none="–" onChange={(v) => put({ levels: z.map((q, k) => (k === i ? v : (a.levels[k] ?? (a.levels.length ? null : q)))) })} />)}
        <Num label={t("flSlope")} value={cut.slope} digits={3} ok={(v) => v >= 0} onChange={(slope) => slope !== null && shape({ slope })} />
        <Num label={t("flBenchHeight")} value={cut.benchHeight || null} digits={2} none="–" ok={(v) => v >= 0} onChange={(v) => shape({ benchHeight: v ?? 0, benchWidth: cut.benchWidth || 3 })} />
        <Num label={t("flBenchWidth")} value={cut.benchWidth || null} digits={2} none="–" ok={(v) => v >= 0} onChange={(v) => shape({ benchWidth: v ?? 0 })} />
        {!run && <Num label={t("thGap")} value={a.gap} digits={2} ok={(v) => v >= 0} onChange={(gap) => put({ gap: gap ?? 0 })} />}
        {run && ([0, 1] as const).map((i) => <Num key={`w${i}`} label={t(i ? "digRight_width" : "digLeft_width")} value={wide[i]} digits={2} ok={(v) => v >= 0} onChange={(v) => v !== null && put({ widths: i ? [wide[0], v] : [v, wide[1]], width: v + wide[1 - i] })} />)}
        <Num label={t("digLean")} value={a.lean} digits={2} ok={(v) => v >= 0} onChange={(lean) => put({ lean: lean ?? 0 })} />
        {a.kind === "platform" && a.levels.every((v) => v === null) && <>
          <Num label={t("digDrain")} value={a.drain} digits={2} ok={(v) => v >= 0 && v <= 20} onChange={(drain) => put({ drain: drain ?? 0 })} />
          <Num label={t("digFall")} value={a.fall} digits={1} ok={(v) => v >= 0 && v <= 360} onChange={(fall) => put({ fall: fall ?? 0 })} />
        </>}
      </Rows>
      {a.steps.length > 0 && <Rows title={t("c_digStep")}>{a.steps.map((q, i) => <Fragment key={i}>
        <Num label={`${i + 1}. ${t("digBottom")}`} value={q.level} digits={3} none="–" onChange={(level) => put({ steps: a.steps.with(i, { ...q, level }) })} />
        <Gone label={t("digStepDrop", String(i + 1))} onClick={() => put({ steps: a.steps.filter((_, n) => n !== i) })} />
      </Fragment>)}</Rows>}
      {!run && <Rows title={t("thEdges")}>{a.ring.slice(0, 40).map((_, i) => {
        const e = a.edges.find((q) => q.edge === i);
        const kind = e?.shored ? "shored" : e?.vertical ? "vertical" : e && (e.slope !== null || e.benchHeight !== null || e.benchWidth !== null) ? "own" : "same";
        const edge = (c: Partial<DigEdge>) => put(withEdge(a, i, c));
        return (
          <Fragment key={i}>
            <Choice label={`${t("digEdgeN", String(i + 1))} · ${facing(edgeWay(a.ring, i))}`} value={kind} list={(["same", "own", "shored", "vertical"] as const).map((q) => [q, t(`digEdge_${q}`)])}
              onChange={(v) => (v === "same" ? put({ edges: a.edges.filter((q) => q.edge !== i) }) : edge({ shored: v === "shored", vertical: v === "vertical", slope: v === "own" ? (e?.slope ?? a.slope) : null }))} />
            {kind === "own" && <>
              <Num label={t("digSlopeRatio")} value={e!.slope} none={formatNumber(a.slope, 2)} ok={(v) => v >= 0 && v <= 20} onChange={(slope) => edge({ slope })} />
              <Num label={t("ruleBench")} value={e!.benchHeight} none={formatNumber(a.benchHeight, 2)} ok={(v) => v >= 0} onChange={(benchHeight) => edge({ benchHeight })} />
              <Num label={t("ruleBenchWidth")} value={e!.benchWidth} none={formatNumber(a.benchWidth, 2)} ok={(v) => v >= 0} onChange={(benchWidth) => edge({ benchWidth })} />
            </>}
            {part?.shored.filter((q) => q[0] === i).map(([, l, m]) => <Row key="s" label={t("digEdge_shored")}>{t("digShoredSize", formatNumber(l, 2), formatNumber(m, 1))}</Row>)}
          </Fragment>
        );
      })}</Rows>}
      {a.ramps.map((q, i) => {
        const ramp = (c: Partial<typeof q>) => put({ ramps: a.ramps.with(i, { ...q, ...c }) });
        return <Rows key={i} title={`${t("c_digRamp")} · ${t("digEdgeN", String(q.edge + 1))}`}>
          <Num label={t("digWidth")} value={q.width} digits={2} ok={(v) => v >= 0.5 && v <= 50} onChange={(width) => width !== null && ramp({ width })} />
          <Num label={t("digGrade")} value={q.grade} digits={2} ok={(v) => v >= 1 && v <= 60} onChange={(grade) => grade !== null && ramp({ grade })} />
          <Num label={t("digRampAt")} value={q.at * 100} digits={1} ok={(v) => v >= 0 && v <= 100} onChange={(v) => v !== null && ramp({ at: v / 100 })} />
          <Num label={t("digTurn")} value={q.turn} digits={1} ok={(v) => Math.abs(v) <= 80} onChange={(turn) => turn !== null && ramp({ turn })} />
          <Gone label={t("digRampDrop")} onClick={() => put({ ramps: a.ramps.filter((_, n) => n !== i) })} />
        </Rows>;
      })}
      {part && <div aria-busy={!!found.digging || undefined}><Rows title={t("thResult")}>
        <Row label={t("terrainCut")}>{withUnit("volume", part.cut, 1)}</Row><Row label={t("terrainFill")}>{withUnit("volume", part.fill, 1)}</Row>
        <Row label={t("digBaseArea")}>{withUnit("area", part.baseArea, 2)}</Row><Row label={t("digTopArea")}>{withUnit("area", part.topArea, 2)}</Row>
        {part.over.length > 0 && <Row label={t("thOver")}>{withUnit("length", Math.max(...part.over.map((o) => o.distance)), 2)}</Row>}
      </Rows></div>}
      <Acts ids={["digCorners", "digEdge", "digTable"]} onRun={onRun} />
      <div className="tools">
        <button onClick={() => onWindow("digLevels")}>{t("c_digLevels")}</button><button onClick={() => onWindow("digShape")}>{t("c_digShape")}</button>
        <button onClick={() => apply(t("digSameAll"), async (site) => {
          const now = whole(site.modules().dig);
          const from = now.stages[thing.stage].areas[thing.at];
          site.set("dig", { ...now, stages: now.stages.map((q, i) => (i !== thing.stage ? q : { ...q, areas: q.areas.map((b) => (b.kind === from.kind ? { ...b, ...Object.fromEntries(alike.map((n) => [n, from[n]])) } : b)) })) });
        })}>{t("digSameAll")}</button>
        <button onClick={() => (onThing(null), apply(t("digDropArea"), async (site) => {
          const now = whole(site.modules().dig);
          site.set("dig", { ...now, stages: now.stages.map((q, i) => (i !== thing.stage ? q : { ...q, areas: q.areas.filter((_, n) => n !== thing.at) })) });
        }))}>{t("digDropArea")}</button>
      </div>
    </>
  );
}
function NetThing({ thing, modules, found, apply, onRun }: ThingProps & { thing: { kind: "node" | "pipe"; net: UtilityNet; at: P2 } }) {
  const s = utilitySettings(modules.utility);
  const r = found.nets[thing.net];
  const node = thing.kind === "node" ? r && at(r.nodes, thing.at) : undefined;
  const pipe = thing.kind === "pipe" ? r && at(r.pipes, thing.at) : undefined;
  if (!r || (!node && !pipe)) return null;
  const water = thing.net === "water";
  const own = s[thing.net];
  const setNode = (c: Partial<UtilityNodeEdit>) => apply(t("utilNode"), async (site) => {
    const s = utilitySettings(site.modules().utility);
    site.set("utility", withNet(s, thing.net, { nodes: withNode(s[thing.net].nodes, thing.at, c) }));
  });
  const setPipe = (c: Partial<UtilityPipeEdit>) => apply(t("utilPipe"), async (site) => {
    const s = utilitySettings(site.modules().utility);
    site.set("utility", withNet(s, thing.net, { pipes: withPipe(s[thing.net].pipes, thing.at, c) }));
  });
  if (node) {
    const e = find(own.nodes, node.at);
    return (
      <>
        <p className="thingname"><strong>{t(water ? "utilJunction" : "utilNode")} (1)</strong></p>
        <Rows title={t("propGeneral")}><Row label={t("editName")}>{node.name}</Row><Row label={t("flNetKind")}>{netName(thing.net)}</Row><Row label="E">{formatNumber(node.at[0], 3)}</Row><Row label="N">{formatNumber(node.at[1], 3)}</Row></Rows>
        <Rows title={t("thData")}>
          <Num label={t("flNodeGround")} value={e?.ground ?? null} none={auto(node.ground)} onChange={(ground) => setNode({ ground })} />
          {water ? <Num label={t("flNodeHead")} value={e?.head ?? null} none="–" onChange={(head) => setNode({ head })} /> : <Num label={t("flNodeInvert")} value={e?.invert ?? null} none={auto(node.invert)} onChange={(invert) => setNode({ invert })} />}
          <Num label={t(water ? "utilDemand" : "thLoad")} value={e?.load ?? null} digits={2} none={auto(node.load)} onChange={(load) => setNode({ load })} />
          {!water && <Flag label={t("utilOutlet")} value={!!node.outlet} onChange={(outlet) => setNode({ outlet })} />}
        </Rows>
        <Rows title={t("thResult")}>
          {has(node.depth) && <Row label={t("utilDepth")}>{`${formatNumber(node.depth, 2)} m`}</Row>}{has(node.pressure) && <Row label={t("utilPressure")}>{formatNumber(node.pressure, 2)}</Row>}
          {node.flag && <Row label={t("utilNote")}>{t(`utilFlag${node.flag[0].toUpperCase()}${node.flag.slice(1)}` as MessageKey)}</Row>}
        </Rows>
        <Acts ids={water ? ["utilityMove", "utility"] : ["utilityMove", "utilityTurn", "utilityProfile", "utility"]} onRun={onRun} />
      </>
    );
  }
  const p = pipe!;
  const e = find(own.pipes, p.at);
  const names = `${r.nodes[p.from ?? p.ends[0]].name}–${r.nodes[p.to ?? p.ends[1]].name}`;
  const row = (label: MessageKey, v: number | undefined, d = 2, unit = "") => has(v) && <Row label={t(label)}>{`${formatNumber(v, d)}${unit}`}</Row>;
  return (
    <>
      <p className="thingname"><strong>{t("utilPipe")} (1)</strong></p>
      <Rows title={t("propGeneral")}><Row label={t("editName")}>{names}</Row><Row label={t("flNetKind")}>{netName(thing.net)}</Row><Row label={t("utilLength")}>{withUnit("length", p.length, 2)}</Row></Rows>
      <Rows title={t("thData")}>
        <Num label={t("flDiameterAsk")} value={e?.d ?? null} digits={0} none={auto(p.d, 0)} ok={(v) => v > 0} onChange={(d) => setPipe({ d })} />
        {water && <Flag label={t("utilIsPump")} value={!!e?.pump} onChange={(on) => setPipe({ pump: on ? [10, 30] : null, d: null })} />}
        {water && e?.pump && <>
          <Num label={t("utilPumpFlow")} value={e.pump[0]} digits={2} ok={(v) => v > 0} onChange={(q) => q !== null && setPipe({ pump: [q, e.pump![1]] })} />
          <Num label={t("utilPumpHead")} value={e.pump[1]} digits={2} ok={(v) => v > 0} onChange={(h) => h !== null && setPipe({ pump: [e.pump![0], h] })} />
          <Flag label={t("utilReverse")} value={e.reverse} onChange={(reverse) => setPipe({ reverse })} />
        </>}
        {!water && <Num label={t("flSlopeAsk")} value={e?.slope ?? null} digits={2} none={auto(p.slope)} ok={(v) => v > 0} onChange={(slope) => setPipe({ slope })} />}
      </Rows>
      <Rows title={t("thResult")}>
        {row("thFlow", p.q, 2, " L/s")}{row("thSpeed", p.v, 2, " m/s")}{row("thFill", p.fill, 1, " %")}{row("utilUp", p.up)}{row("utilDown", p.down)}{row("utilLoss", p.loss)}
        {!!p.flags?.length && <Row label={t("utilNote")}>{p.flags.map((f) => t(`utilFlag${f[0].toUpperCase()}${f.slice(1)}` as MessageKey)).join(", ")}</Row>}
      </Rows>
      <Acts ids={["utilityPipe", ...(water ? ["utilityFreeze"] : ["utilityProfile", "utilityView"]), "utility"]} onRun={onRun} />
    </>
  );
}
function JunctionThing({ thing, modules, found, apply, onRun }: ThingProps & { thing: { at: P2 } }) {
  const j = found.junctions && at(found.junctions.junctions, thing.at);
  if (!j) return null;
  const s: JunctionSettings = { ...JUNCTION_DEFAULTS, ...modules.junction };
  const set = (radius: number, by: Partial<JunctionEdit> = {}) => apply(t("junction"), async (site) => site.set("junction", withCorner({ ...s, ...site.modules().junction }, j, radius, by)));
  const near = (e: JunctionEdit) => Math.hypot(e.at[0] - j.at[0], e.at[1] - j.at[1]) <= 0.05;
  const own = s.junctions.find(near);
  const turn = (a: number, b: number) => Math.abs(((((a - b) % 360) + 540) % 360) - 180);
  const armOf = (e: JunctionEdit | undefined, dir: number) => e?.arms.filter((a) => turn(a.dir, dir) < 5).sort((a, b) => turn(a.dir, dir) - turn(b.dir, dir))[0];
  /** Elle verilen değerler; hepsi boşalınca kayıt kalkar. */
  const edit = (f: (e: JunctionEdit) => JunctionEdit) => apply(t("junction"), async (site) => {
    const s = { ...JUNCTION_DEFAULTS, ...site.modules().junction };
    const old = s.junctions.find(near);
    const e = f(old ?? { at: j.at, kind: "plain", arms: [], outer: null });
    site.set("junction", { ...s, junctions: [...s.junctions.filter((o) => o !== old), ...(e.kind !== "plain" || e.arms.length || e.outer !== null ? [e] : [])] });
  });
  const arm = (dir: number, c: Partial<JunctionArmEdit>) => edit((e) => {
    const old = armOf(e, dir);
    const a: JunctionArmEdit = { ...(old ?? { left: null, right: null, radius: null, yields: null }), ...c, dir };
    return { ...e, arms: [...e.arms.filter((o) => o !== old), ...(a.left !== null || a.right !== null || a.radius !== null || a.yields !== null ? [a] : [])] };
  });
  const same = j.arms.every((a) => a.radius === j.arms[0]?.radius);
  return (
    <>
      <p className="thingname"><strong>{t("junction")} (1)</strong></p>
      <Rows title={t("propGeneral")}><Row label={t("editName")}>{j.name}</Row><Row label="E">{formatNumber(j.at[0], 3)}</Row><Row label="N">{formatNumber(j.at[1], 3)}</Row></Rows>
      <Rows title={t("thData")}>
        <Choice label={t("junKind")} value={j.kind} list={(["plain", "round", "none"] as const).map((k) => [k, t(`junKind_${k}`)])} onChange={(v) => set(j.arms[0]?.radius ?? s.radius, { kind: v as JunctionEdit["kind"] })} />
        <Num label={t("flCornerRadius")} value={same ? (j.arms[0]?.radius ?? s.radius) : null} digits={2} none={t("editMixed")} ok={(v) => v >= 0} onChange={(v) => v !== null && set(v)} />
        {j.kind === "round" && <Num label={t("junOuterOwn")} value={own?.outer ?? null} digits={2} none={auto(s.outer)} ok={(v) => v > 0} onChange={(outer) => edit((e) => ({ ...e, outer }))} />}
      </Rows>
      {j.kind !== "none" && j.arms.map((a, i) => {
        const e = armOf(own, a.dir);
        return (
          <Rows key={i} title={t("junArm", String(i + 1), formatNumber(a.dir, 1))}>
            <Num label={t("junLeft")} value={e?.left ?? null} digits={2} none={auto(a.left)} ok={(v) => v > 0} onChange={(left) => arm(a.dir, { left })} />
            <Num label={t("junRight")} value={e?.right ?? null} digits={2} none={auto(a.right)} ok={(v) => v > 0} onChange={(right) => arm(a.dir, { right })} />
            {j.kind === "plain" && <Num label={t("junCorner")} value={e?.radius ?? null} digits={2} none={auto(a.radius)} ok={(v) => v >= 0} onChange={(radius) => arm(a.dir, { radius })} />}
            {j.kind === "plain" && <Flag label={t("junYields")} value={a.yields} onChange={(yields) => arm(a.dir, { yields })} />}
          </Rows>
        );
      })}
      <Rows title={t("thResult")}>
        {j.speed !== undefined && <Row label={t("thSpeed")}>{t("junCirculating", formatNumber(j.speed, 0))}</Row>}
        {has(j.area) && <Row label={t("junArea")}>{withUnit("area", j.area, 2)}</Row>}
        {j.problem && <Row label={t("utilNote")}>{junctionProblem(j)}</Row>}
      </Rows>
      <Acts ids={["junctionSetup", "junctionTable", "junctionDraw"]} onRun={onRun} />
    </>
  );
}

export function ThingView(p: ThingProps) {
  const { thing } = p;
  switch (thing.kind) {
    case "surface": return <SurfaceThing {...p} thing={thing} />;
    case "road": return <RoadThing {...p} thing={thing} />;
    case "pi": return <PiThing {...p} thing={thing} />;
    case "pvi": return <PviThing {...p} thing={thing} />;
    case "dig": return <DigThing {...p} thing={thing} />;
    case "node": case "pipe": return <NetThing {...p} thing={thing} />;
    case "junction": return <JunctionThing {...p} thing={thing} />;
  }
}
