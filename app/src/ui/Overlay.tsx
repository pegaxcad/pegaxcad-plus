/** Projedeki yol, kazı, şebeke ve kavşak: pencereleri kapalıyken de planda çizilir, tıklanınca seçilir. Hesap Rust'tadır. */
import { useEffect, useImperativeHandle, useMemo, type Ref, type RefObject } from "react";
import { formatNumber } from "../i18n";
import { surfaceJob, type DigResult, type JunctionResult, type Modules, type P2, type Road, type TerrainSettings, type UtilityNet, type UtilityResult } from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { cornersOf, isRun, levelsOf } from "./DigParts";
import { whole } from "./DigPanel";
import { digAt, drawn, solveDig } from "./flows/dig";
import { NET_COLORS, NETS, nodeAt, pipeAt, solveNet } from "./flows/network";
import { roadsOf } from "./flows/road";
import type { Thing } from "./flows/site";
import { junctionSketch, solveJunctions } from "./flows/volume";
import { JUNCTION_DEFAULTS } from "./JunctionPanel";
import { along, nearest } from "./TerrainPanel";
import { utilitySettings } from "./UtilityPanel";
import { shapeAt, useLatest } from "./Workspace";

/** Modüllerin son sonucu; Özellikler buradan okur. */
export interface Outcome { dig: DigResult | null; /** kazı hesabı sürüyor: gösterilen sayı eskidir */ digging?: boolean; nets: Partial<Record<UtilityNet, UtilityResult>>; junctions: JunctionResult | null }
export const NOTHING_FOUND: Outcome = { dig: null, nets: {}, junctions: null };
export interface OverlayHandle {
  /** Tıklanan yerdeki modül nesnesi. */
  /** `inside`: kazı alanının içi de sayılır (sağ tık); tıklamada altındaki çizim seçilsin diye yalnız kenarı. */
  pick(p: P2, reach: number, inside?: boolean): Thing | null;
  /** Seçili yolun tutamağı: some ya da kurbun ortası. */
  handle(p: P2, reach: number): { thing: Thing; middle: boolean } | null;
}
interface Props {
  ref: Ref<OverlayHandle>;
  canvas: RefObject<CanvasHandle | null>;
  work: TerrainSettings | null;
  modules: Modules;
  road(): Road | null;
  /** hesaplanan kurplar: somenin sırası, başı ve sonu */
  curves: readonly { at: number; ts: number; st: number }[];
  thing: Thing | null;
  /** çizim ya da arazi hesabı değişince değişir */
  revision: string;
  ground: boolean;
  /** kendi penceresi açık olan modülü penceresi çizer */
  busy: string;
  found: Outcome;
  onFound(f: (now: Outcome) => Outcome): void;
}
const HOT = "#f5a524";
const TANGENT = "#7f8a96";
/** planda çizilen en çok boru ve yazılan ad */
const [DRAWN, NAMED] = [3000, 150];

export function Overlay({ ref, canvas, work, modules, road, curves, thing, revision, ground, busy, found, onFound }: Props) {
  const dig = useMemo(() => (modules.dig ? whole(modules.dig) : null), [modules.dig]);
  const some = !!dig?.stages.some((q) => q.areas.some((a) => levelsOf(a).some((z) => z !== null)) || q.roads.length);
  const digKey = some && ground ? JSON.stringify([revision, dig]) : null;
  const { result: digs, busy: digging } = useLatest(digKey, () => solveDig(dig!));
  useEffect(() => onFound((f) => ({ ...f, dig: digKey ? digs : null, digging })), [digs, digging, digKey === null]);
  const nets = useMemo(() => (modules.utility ? utilitySettings(modules.utility) : null), [modules.utility]);
  const own = nets ? NETS.filter((n) => nets[n].layer) : [];
  const { result: solved } = useLatest(own.length ? JSON.stringify([revision, nets]) : null, async () => {
    const out: Outcome["nets"] = {};
    for (const n of own) out[n] = await solveNet(nets!, n).catch(() => undefined);
    return out;
  });
  useEffect(() => onFound((f) => ({ ...f, nets: own.length ? (solved ?? {}) : {} })), [solved, own.length]);
  const axes = modules.junction?.layer ? { ...JUNCTION_DEFAULTS, ...modules.junction } : null;
  const { result: cross } = useLatest(axes ? JSON.stringify([revision, axes]) : null, () => solveJunctions(axes!));
  useEffect(() => onFound((f) => ({ ...f, junctions: axes ? cross : null })), [cross, !axes]);

  const surface = thing?.kind === "surface" ? thing.id : null;
  const { result: rims } = useLatest(surface === null ? null : JSON.stringify([revision, surface]), () => surfaceJob<P2[][]>({ do: "outline", id: surface }).catch(() => []));

  const roads = useMemo(() => (work ? roadsOf(work) : []), [work]);
  const line = road();
  const now = work?.roadId ?? 0;

  const chosen = thing && (thing.kind === "road" || thing.kind === "pi" || thing.kind === "pvi") ? roads.find((r) => r.id === thing.id) : undefined;
  /** Seçili yolun kurplarının ortası: çekilince yarıçap değişir. */
  const middles = useMemo(() => (chosen && chosen.id === now && line ? curves.flatMap((c) => {
    const q = along(line.axis, (c.ts + c.st) / 2, line.stations);
    return q ? [{ at: c.at, p: q.at }] : [];
  }) : []), [chosen, line, curves]);
  useImperativeHandle(ref, () => ({
    handle(p, reach) {
      // baca, çizgisinin köşesindedir: çizgiden önce gelir
      if (busy !== "utility" && busy !== "sewer") for (const net of NETS) {
        const n = found.nets[net] && nodeAt(found.nets[net], p, reach);
        if (n) return { thing: { kind: "node", net, at: n.at }, middle: false };
      }
      const j = busy !== "junction" && found.junctions?.junctions.find((v) => Math.hypot(v.at[0] - p[0], v.at[1] - p[1]) <= reach);
      if (j) return { thing: { kind: "junction", at: j.at }, middle: false };
      if (!chosen) return null;
      const near = (q: P2) => Math.hypot(q[0] - p[0], q[1] - p[1]) <= reach;
      const pi = chosen.road.pis.findIndex((q) => near([q.x, q.y]));
      if (pi >= 0) return { thing: { kind: "pi", id: chosen.id, at: pi }, middle: false };
      const m = middles.find((q) => near(q.p));
      return m ? { thing: { kind: "pi", id: chosen.id, at: m.at }, middle: true } : null;
    },
    pick(p, reach, inside) {
      // seçili yolun someleri görünür: sağ tıkta someninki açılır
      const pi = inside && chosen ? chosen.road.pis.findIndex((q) => Math.hypot(q.x - p[0], q.y - p[1]) <= reach) : -1;
      if (pi >= 0) return { kind: "pi", id: chosen!.id, at: pi };
      for (const net of NETS) {
        const r = found.nets[net];
        const n = r && nodeAt(r, p, reach);
        if (n) return { kind: "node", net, at: n.at };
        const q = r && pipeAt(r, p, reach);
        if (q) return { kind: "pipe", net, at: q.at };
      }
      const j = found.junctions?.junctions.find((v) => Math.hypot(v.at[0] - p[0], v.at[1] - p[1]) <= reach || v.kerbs?.some((k) => (nearest(k, { x: p[0], y: p[1] })?.far ?? Infinity) <= reach));
      if (j) return { kind: "junction", at: j.at };
      if (line?.axis.length && [line.axis, ...line.edges].some((l) => (nearest(l, { x: p[0], y: p[1] })?.far ?? Infinity) <= reach)) return { kind: "road", id: now };
      const d = dig && digAt(dig, p, reach, "area");
      const open = inside && !d && found.dig?.stages.flatMap((q, stage) => q.parts.map((v, at) => ({ v, stage, at }))).find(({ v }) => shapeAt(v.mouth.map((ring) => ({ ring })), p));
      if (open) return { kind: "dig", stage: open.stage, at: rowOf(open.stage, open.at) };
      if (d && (inside || d.edge >= 0)) return { kind: "dig", stage: d.stage, at: d.at };
      const top = found.dig?.stages.flatMap((q, stage) => q.parts.map((v, at) => ({ v, stage, at }))).find(({ v }) => v.mouth.some((k) => (nearest(k, { x: p[0], y: p[1] })?.far ?? Infinity) <= reach));
      if (top) return { kind: "dig", stage: top.stage, at: rowOf(top.stage, top.at) };
      return null;
    },
  }));
  /** Sonuçtaki sıradan alanın sırası: kotsuz alan hesaba girmez. */
  const rowOf = (stage: number, part: number) => dig!.stages[stage].areas.flatMap((a, i) => (levelsOf(a).some((z) => z !== null) && a.steps.every((q) => q.level !== null) ? [i] : []))[part] ?? 0;

  const sketch = useMemo((): Sketch => {
    const out: Sketch = { shapes: [], marks: [] };
    const put = (s: Sketch) => (out.shapes.push(...s.shapes), out.marks.push(...s.marks));
    if (dig && busy !== "dig") {
      dig.stages.forEach((q, stage) => q.areas.forEach((a, at) => {
        const hot = thing?.kind === "dig" && thing.stage === stage && thing.at === at;
        out.shapes.push({ points: cornersOf(a), closed: !isRun(a), color: hot ? "#4cc9f0" : HOT, width: hot ? 3 : 1.6, dashed: !hot });
        if (!hot) return;
        const z = levelsOf(a);
        const list = cornersOf(a);
        if (list.length <= 200) list.forEach((p, i) => out.marks.push({ at: p, color: "#4cc9f0", square: true, label: z[i] === null ? String(i + 1) : `${i + 1}: ${formatNumber(z[i]!, 2)}` }));
      }));
      put(drawn(found.dig));
      if (dig.section) out.shapes.push({ points: dig.section, color: HOT, width: 1.2, dashed: true });
      if (dig.parcel.ring.length) out.shapes.push({ points: dig.parcel.ring, closed: true, color: "#ef5350", width: 1.2, dashed: true });
    }
    if (busy !== "utility" && busy !== "sewer") for (const net of NETS) {
      const r = found.nets[net];
      if (!r) continue;
      const color = NET_COLORS[net];
      r.pipes.slice(0, DRAWN).forEach((p) => {
        const hot = thing?.kind === "pipe" && thing.net === net && Math.hypot(p.at[0] - thing.at[0], p.at[1] - thing.at[1]) < 0.05;
        out.shapes.push({ points: p.line, color: hot ? "#4cc9f0" : p.flags?.length ? HOT : color, width: hot ? 4 : 2.4 });
      });
      r.nodes.slice(0, DRAWN).forEach((n) => {
        const hot = thing?.kind === "node" && thing.net === net && Math.hypot(n.at[0] - thing.at[0], n.at[1] - thing.at[1]) < 0.05;
        out.marks.push({ at: n.at, color: hot ? "#4cc9f0" : n.ground === null ? HOT : color, square: hot || n.outlet || n.tank, ...(r.nodes.length <= NAMED || hot ? { label: n.name } : {}) });
      });
    }
    if (busy !== "junction" && found.junctions) put(junctionSketch(found.junctions, thing?.kind === "junction" ? thing.at : null));
    if (surface !== null) for (const points of rims ?? []) out.shapes.push({ points, closed: true, color: "#4cc9f0", width: 2.2 });
    if (thing && chosen) {
      const own = chosen;
      {
        middles.forEach((m) => out.marks.push({ at: m.p, color: "#4cc9f0" }));
        out.shapes.push({ points: own.road.pis.map((p): P2 => [p.x, p.y]), color: TANGENT, width: 1, dashed: true });
        own.road.pis.forEach((p, i) => out.marks.push({ at: [p.x, p.y], color: thing.kind === "pi" && thing.at === i ? HOT : "#4cc9f0", square: true, hot: thing.kind === "pi" && thing.at === i }));
        const v = thing.kind === "pvi" ? own.road.pvis[thing.at] : undefined;
        const spot = v && line && along(line.axis, v.s, line.stations);
        if (spot) out.marks.push({ at: spot.at, color: HOT, hot: true, label: formatNumber(v!.z, 2) });
      }
    }
    return out;
  }, [dig, found, busy, thing, surface, rims, roads, line, middles]);
  useEffect(() => {
    canvas.current?.sketch(sketch, 4);
  }, [sketch]);
  useEffect(() => () => canvas.current?.sketch({ shapes: [], marks: [] }, 4), []);
  return null;
}
