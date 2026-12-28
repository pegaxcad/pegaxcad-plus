import { useEffect, useImperativeHandle, useMemo, useState, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import type { Layer } from "../drawing/wire";
import { formatCount, formatNumber, formatSheet, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, pickOutput, utility, writeText, type GravitySettings, type Message, type P2, type Section, type UtilityNet, type UtilityNode, type UtilityNodeEdit, type UtilityPipe, type UtilityPipeEdit, type UtilityProfile, type UtilityResult,
  type UtilitySettings, type WaterSettings,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, csv, Field, Num, Table, Text, PanelHead } from "./form";
import { SectionChart } from "./SectionChart";

/** `pegax_project::UtilitySettings::default`; dış çap ve düşü dışında: onların Rust varsayılanı bu alanlar yokken kaydedilmiş projeyi olduğu gibi okur */
const GRAVITY: GravitySettings = {
  layer: "", names: "", spacing: 0, sizes: "300 400 500 600 700 800 900 1000 1200 1400 1600 1800 2000", fill: 50, speed: [0.5, 3.5], cover: 2.7, depth: 6, n: 0.013, slopes: null, population: 0, perHead: 100, industry: 0, area: 0,
  rain: "", entry: 5, runoff: 0.6, basins: "", along: 0,
  side: 0.3, bed: 0.1, width: 0.8, sand: 0.3, rock: 2.5, shore: 1.5, paving: 0.5, outer: 1.13, drop: 0.02, crossings: [], clear: 0.3, agreed: null, nodes: [], pipes: [],
};
export const UTILITY_DEFAULTS: UtilitySettings = {
  sewer: GRAVITY,
  storm: { ...GRAVITY, fill: 80, cover: 1.2, speed: [0.5, 5] },
  water: { layer: "", names: "", sizes: "100 125 150 200 250 300 350 400 500 600 800 1000", darcy: false, rough: 130, population: 0, perHead: 125, peak: 2.25, pressure: [20, 60], speed: 2, cover: 1, side: 0.3, bed: 0.1, nodes: [], pipes: [] },
};
export const utilitySettings = (given: UtilitySettings | undefined): UtilitySettings => ({
  sewer: { ...UTILITY_DEFAULTS.sewer, ...given?.sewer }, storm: { ...UTILITY_DEFAULTS.storm, ...given?.storm }, water: { ...UTILITY_DEFAULTS.water, ...given?.water },
});
const NETS = ["sewer", "storm", "water"] as const;
const COLORS: Record<UtilityNet, string> = { sewer: "#c98b4e", storm: "#5bb98c", water: "#4fb3d9" };
const PICK = "#f2a33a";
/** Tabloda gösterilen satır; çizelgede hepsi vardır. */
const SHOWN = 200;
/** önizlemede çizilen boru ve yazılan ad */
const DRAWN = 3000;
const NAMED = 150;
/** tıklamada seçme uzaklığı, piksel */
const REACH = 12;
/** elle verilen değerin yeri, m (`utility.rs` › `SAME`) */
const SAME = 0.05;
/** boy kesitin düşey abartısı */
const VERTICAL = 10;

const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const num = (v: number, d = 2) => formatNumber(v, d);
const plain = (v: number | null | undefined, d = 2) => (v == null ? null : formatSheet(v, d));
const gap = (a: P2, b: P2) => Math.hypot(a[0] - b[0], a[1] - b[1]);

export const find = <T extends { at: P2 }>(list: readonly T[], at: P2) => list.find((e) => gap(e.at, at) <= SAME);
/** Bacaya elle verilen değer; hepsi boşalınca kayıt kalkar. */
export function withNode(list: readonly UtilityNodeEdit[], at: P2, c: Partial<UtilityNodeEdit>): UtilityNodeEdit[] {
  const old = find(list, at);
  const e: UtilityNodeEdit = { ...(old ?? { ground: null, load: null, outlet: false, head: null, invert: null }), ...c, at };
  const kept = e.ground !== null || e.load !== null || e.outlet || e.head !== null || (e.invert ?? null) !== null;
  return [...list.filter((o) => o !== old), ...(kept ? [e] : [])];
}

export interface UtilityHandle {
  /** baca ya da boru bulunduysa doğru */
  click(p: { x: number; y: number }): boolean;
  /** çizelgeyi dosyaya yazar */
  report(): void;
}
interface Props {
  ref: Ref<UtilityHandle>;
  open: boolean;
  onClose(): void;
  canvas: RefObject<CanvasHandle | null>;
  /** boy kesitin yeri */
  dock: HTMLElement | null;
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  layers: readonly Layer[];
  /** çizim ya da arazi değişince sonuçlar yenilenir */
  revision: number;
  results: unknown;
  settings: UtilitySettings | undefined;
  onChange(s: UtilitySettings): void;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
  /** tam ekran altyapı ekranı */
  onView(): void;
}

export function UtilityPanel({ ref, open, onClose, canvas, dock, path, layers, revision, results, settings: given, onChange, onDrawn, onMessage, onView }: Props) {
  const s = utilitySettings(given);
  const [net, setNet] = useState<UtilityNet>("sewer");
  const [result, setResult] = useState<{ net: UtilityNet; r: UtilityResult } | null>(null);
  const [profile, setProfile] = useState<UtilityProfile | null>(null);
  /** seçilen baca ya da borunun yeri */
  const [picked, setPicked] = useState<{ node: boolean; at: P2 } | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const [target, setTarget] = useState("");
  const g = net === "water" ? null : s[net];
  const w = s.water;
  const own = s[net];
  const r = result?.net === net ? result.r : null;
  const done = !!r?.solved;
  const set = (c: Partial<GravitySettings> | Partial<WaterSettings>) => onChange({ ...s, [net]: { ...own, ...c } });
  const node = picked?.node && r ? find(r.nodes, picked.at) : undefined;
  const pipe = picked && !picked.node && r ? find(r.pipes, picked.at) : undefined;
  const from = node?.at ?? (pipe && r ? r.nodes[pipe.from ?? pipe.ends[0]].at : undefined);
  const layerName = target.trim() || t(`utilLayer${capital(net)}` as MessageKey);

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("utility"), text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const input = JSON.stringify([net, revision, own]);
  useEffect(() => {
    if (!open) return;
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const r = own.layer ? await utility<UtilityResult>({ do: "solve", net, settings: s, draw: null }) : null;
        if (!live) return;
        setResult(r && { net, r });
        setFault(r?.fault ? errorText(r.fault) : "");
      } catch (e) {
        if (!live) return;
        setResult(null);
        setFault(errorText(e));
      }
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, input, results]);

  // boy kesit, seçilen bacadan çıkışa
  const start = JSON.stringify(g && done ? from ?? null : null);
  useEffect(() => {
    let live = true;
    const at = JSON.parse(start) as P2 | null;
    if (!open || !at) return setProfile(null);
    utility<UtilityProfile>({ do: "profile", net, settings: s, from: at, draw: null }).then((p) => live && setProfile(p), () => live && setProfile(null));
    return () => {
      live = false;
    };
  }, [open, start, result]);

  useImperativeHandle(ref, () => ({
    report: () => void report(),
    click: ({ x, y }) => {
      if (!r) return false;
      const most = REACH * (canvas.current?.pixel() ?? 0);
      const p: P2 = [x, y];
      const best = <T,>(list: readonly T[], away: (v: T) => number) => list.reduce<[T | null, number]>((b, v) => (away(v) < b[1] ? [v, away(v)] : b), [null, most])[0];
      const n = best(r.nodes, (v) => gap(v.at, p));
      const q = n ? null : best(r.pipes, (v) => toLine(v.line, p));
      setPicked(n ? { node: true, at: n.at } : q ? { node: false, at: q.at } : null);
      return !!(n || q);
    },
  }));

  // plandaki önizleme
  useEffect(() => {
    const sketch: Sketch = { shapes: [], marks: [] };
    if (open && r) {
      const color = COLORS[net];
      r.pipes.slice(0, DRAWN).forEach((p) => {
        const bad = !!p.flags?.length;
        const on = p === pipe;
        sketch.shapes.push({ points: p.line, color: on || bad ? PICK : color, width: on ? 4 : 2, dashed: bad && !on });
        if (p.from === undefined || r.pipes.length > NAMED) return;
        // akış oku borunun ortasında
        const arrow = Math.min(0.05 * p.length, 4);
        const k = Math.floor((p.line.length - 1) / 2);
        const [a, b] = p.from === p.ends[0] ? [p.line[k], p.line[k + 1]] : [p.line[k + 1], p.line[k]];
        const l = gap(a, b) || 1;
        const u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        const wing = (side: number): P2 => [p.at[0] - u[0] * arrow - u[1] * side * arrow * 0.6, p.at[1] - u[1] * arrow + u[0] * side * arrow * 0.6];
        sketch.shapes.push({ points: [wing(1), p.at, wing(-1)], color, width: 2 });
      });
      const special = (n: UtilityNode) => n.outlet || n.tank || n.ground === null || !!n.flag;
      const many = r.nodes.length > NAMED;
      r.nodes.filter((n) => !many || special(n) || n === node).slice(0, DRAWN).forEach((n) => sketch.marks.push({ at: n.at, color: n === node || n.ground === null || n.flag ? PICK : color, square: n.outlet || n.tank, label: n.name }));
    }
    canvas.current?.sketch(sketch, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [open, r, node, pipe]);

  const editNode = (at: P2, c: Partial<UtilityNodeEdit>) => {
    set({ nodes: withNode(own.nodes, at, c) });
  };
  const editPipe = (at: P2, c: Partial<UtilityPipeEdit>) => {
    const old = find(own.pipes, at);
    const e: UtilityPipeEdit = { ...(old ?? { d: null, slope: null, pump: null, reverse: false }), ...c, at };
    set({ pipes: [...own.pipes.filter((o) => o !== old), ...(e.d !== null || e.slope !== null || e.pump ? [e] : [])] });
  };

  const names = layers.map((l) => l.name);
  /** Kayıtlı katman çizimde yoksa da görünür. */
  const layer = (label: MessageKey, value: string, empty: MessageKey, change: (v: string) => void) => (
    <Choice label={t(label)} value={value} options={[["", t(empty)], ...[...new Set(value ? [...names, value] : names)].map((n) => [n, n] as const)]} onChange={change} />
  );
  const number = (label: MessageKey, value: number, min: number, max: number, change: (v: number) => void, list?: readonly number[]) => (
    <Num label={t(label)} value={value} min={min} max={max} list={list} onChange={(v) => v !== null && change(v)} />
  );
  const flagged = (p: UtilityPipe) => (p.flags ?? []).map((f) => t(`utilFlag${capital(f)}` as MessageKey)).join(", ");
  const issues = r?.solved ? Object.entries(count([...r.pipes.flatMap((p) => p.flags ?? []), ...r.nodes.flatMap((n) => n.flag ?? [])])) : [];
  const pipeName = (p: UtilityPipe, nodes = r!.nodes) => `${nodes[p.from ?? p.ends[0]].name}–${nodes[p.to ?? p.ends[1]].name}`;
  const pick = (v: { at: P2 }, node: boolean, d: number) => {
    setPicked({ node, at: v.at });
    canvas.current?.frame([[v.at[0] - d, v.at[1] - d], [v.at[0] + d, v.at[1] + d]]);
  };
  const more = (n: number) => n > SHOWN && <p className="hint">{t("surveyMore", formatCount(n - SHOWN))}</p>;
  const pipeHead = g
    ? [t("utilPipe"), t("utilLength"), "Ø", "J (‰)", "Q (L/s)", "h/D (%)", "V (m/s)", t("utilUp"), t("utilDown")]
    : [t("utilPipe"), t("utilLength"), "Ø", "Q (L/s)", "V (m/s)", t("utilLoss"), "J (m/km)"];
  const pipeRow = (p: UtilityPipe, f: (v: number | null | undefined, d?: number) => string | null, nodes?: UtilityNode[]) =>
    g
      ? [pipeName(p, nodes), f(p.length), f(p.d, 0), f(p.slope), f(p.q), f(p.fill, 1), f(p.v), f(p.up), f(p.down)]
      : [pipeName(p, nodes), f(p.length), p.pump ? t("utilPump") : f(p.d, 0), f(p.q), f(p.v), f(p.loss), f(p.unit)];
  const nodeHead = g ? [t("utilNode"), t("utilGround"), t("utilInvert"), t("utilDepth")] : [t("utilJunction"), t("utilGround"), t("utilDemand"), t("utilHead"), t("utilPressure")];
  const nodeRow = (n: UtilityNode, f: (v: number | null | undefined, d?: number) => string | null) =>
    g ? [n.name, f(n.ground), f(n.invert), f(n.depth)] : [n.name, f(n.ground), n.tank ? t("utilTank") : f(n.demand), f(n.head), f(n.pressure)];
  const shown = (v: number | null | undefined, d = 2) => (v == null ? "" : num(v, d));

  const report = () =>
    act(async () => {
      const file = await pickOutput(path, t(`utilSuffix${capital(net)}` as MessageKey), ["csv", "txt"]);
      if (!file) return;
      // ekrandaki sonuç son değişikliği henüz içermiyor olabilir
      const r = await utility<UtilityResult>({ do: "solve", net, settings: s, draw: null });
      if (!r.solved) throw r.fault ?? { code: "util_ground" };
      await writeText(file, csv([
        [...pipeHead, ...(net === "storm" ? [t("utilTime")] : []), t("utilNote")],
        ...r.pipes.map((p) => [...pipeRow(p, plain, r.nodes), ...(net === "storm" ? [plain(p.time)] : []), flagged(p)]), [],
        [...nodeHead, t("utilNote")],
        ...r.nodes.map((n) => [...nodeRow(n, plain), n.flag ? t(`utilFlag${capital(n.flag)}` as MessageKey) : n.outlet ? t("utilOutlet") : ""]), [],
        ["Ø (mm)", t("utilLength")], ...r.bill!.lengths.map(([d, l]) => [d, plain(l)]),
        [t("utilCut"), plain(r.bill!.cut)], [t("utilBore"), plain(r.bill!.bore)],
      ]));
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("surveyReportText") });
    });
  const landxml = () =>
    act(async () => {
      const file = await pickOutput(path, t(`utilSuffix${capital(net)}` as MessageKey), ["xml"]);
      if (!file) return;
      const { count } = await utility<{ count: number }>({ do: "export", net, settings: s, name: t(`util${capital(net)}` as MessageKey), path: file });
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("utilExported", formatCount(count)) });
    });
  const drawPlan = () =>
    act(async () => {
      await utility({ do: "solve", net, settings: s, draw: layerName });
      await onDrawn();
      onMessage({ kind: "done", title: t("utility"), text: t("utilDrawn", `${layerName}_…`) });
    });
  // kesit, şebekenin altına çizilir
  const drawProfile = () =>
    act(async () => {
      if (!profile || !from || !r) return;
      const zs = [...profile.ground.map((v) => v[1]), ...profile.nodes.map((v) => v.invert)];
      const high = (Math.max(...zs) - Math.min(...zs) + 3) * VERTICAL + 40;
      const at: P2 = [Math.min(...r.nodes.map((n) => n.at[0])), Math.min(...r.nodes.map((n) => n.at[1])) - 40 - high];
      const words = [t("utilGround"), t("utilInvert"), t("utilDepth"), t("utilDistance")] as [string, string, string, string];
      const name = `${layerName}_${t("utilProfileLayer")}`;
      await utility({ do: "profile", net, settings: s, from, draw: { at, layer: name, vertical: VERTICAL, words } });
      await onDrawn();
      canvas.current?.frame([[at[0] - 25, at[1]], [at[0] + profile.length, at[1] + high]]);
      onMessage({ kind: "done", title: t("utilProfile"), text: t("utilDrawn", `${name}_…`) });
    });
  const freeze = () => {
    if (!r) return;
    const sized = r.pipes.filter((p) => !p.pump && p.d !== undefined);
    set({ pipes: [...own.pipes.filter((e) => e.pump), ...sized.map((p) => ({ ...(find(own.pipes, p.at) ?? { slope: null, pump: null, reverse: false }), at: p.at, d: p.d! }))] });
  };
  const section = useMemo(() => profile && chart(profile), [profile]);

  const nodeEdit = node && find(own.nodes, node.at);
  const pipeEdit = pipe && find(own.pipes, pipe.at);
  const trench = (
    <div className="pair">
      {number("utilSide", own.side, 0, 10, (side) => set({ side }))}
      {number("utilBed", own.bed, 0, 10, (bed) => set({ bed }))}
    </div>
  );

  return (
    <aside className="terrain survey" hidden={!open} aria-label={t("utility")}>
      <PanelHead title={t("utility")} onClose={onClose} />
      <div className="tabs" role="group" aria-label={t("utility")}>
        {NETS.map((v) => (
          <button key={v} aria-pressed={net === v} onClick={() => {
            setNet(v);
            setPicked(null);
          }}>{t(`util${capital(v)}` as MessageKey)}</button>
        ))}
      </div>
      <div className="pair">
        {layer("utilLines", own.layer, "cadChoose", (layer) => set({ layer }))}
        {layer(g ? "utilNames" : "utilJunctions", own.names, "utilNumbered", (names) => set({ names }))}
      </div>
      {!own.layer && <p className="hint">{t("utilHint")}</p>}
      {g && g.layer && <button onClick={onView}>{t("utilityView")}</button>}

      {net === "sewer" && g && (
        <div className="pair">
          {number("utilPopulation", g.population, 0, 1e8, (population) => set({ population }))}
          {number("utilPerHead", g.perHead, 0, 1000, (perHead) => set({ perHead }))}
          {number("utilIndustry", g.industry, 0, 1e6, (industry) => set({ industry }))}
          {number("utilArea", g.area, 0, 1e6, (area) => set({ area }))}
        </div>
      )}
      {net === "storm" && g && (
        <>
          <Field label={t("utilRain")} title={t("utilRainHelp")}>
            <textarea rows={4} spellCheck={false} wrap="off" value={g.rain} placeholder={t("utilRainExample")} onChange={(e) => set({ rain: e.target.value })} />
          </Field>
          <p className="hint">{t("utilRainHelp")}</p>
          <div className="pair">
            {layer("utilBasins", g.basins, "utilNoBasins", (basins) => set({ basins }))}
            {!g.basins && number("utilBasinArea", g.area, 0, 1e6, (area) => set({ area }))}
            {number("utilRunoff", g.runoff, 0, 1, (runoff) => set({ runoff }), [0.3, 0.5, 0.6, 0.8, 0.9])}
            {number("utilEntry", g.entry, 0.1, 1440, (entry) => set({ entry }), [5, 10, 15])}
          </div>
        </>
      )}
      {g && (
        <details>
          <summary>{t("utilRules")}</summary>
          <Text label={t("utilSizes")} value={g.sizes} onChange={(sizes) => set({ sizes })} />
          <div className="pair">
            {number("utilFill", g.fill, 5, 93, (fill) => set({ fill }))}
            {number("utilManning", g.n, 0.005, 0.1, (n) => set({ n }), [0.009, 0.011, 0.012, 0.013])}
            {number("utilSlow", g.speed[0], 0, 49, (v) => set({ speed: [v, g.speed[1]] }))}
            {number("utilFast", g.speed[1], 0.1, 50, (v) => set({ speed: [g.speed[0], v] }))}
            {number("utilCover", g.cover, 0, 50, (cover) => set({ cover }))}
            {number("utilDeepest", g.depth, 0.1, 100, (depth) => set({ depth }))}
            {number("utilSpacing", g.spacing, 0, 1e4, (spacing) => set({ spacing }), [0, 50, 60, 70, 100])}
          </div>
          <Check label={t("utilSlopeTable")} title={t("utilSlopeHelp")} value={!g.slopes} onChange={(on) => set({ slopes: on ? null : [3, 60] })} />
          {g.slopes && (
            <div className="pair">
              {number("utilLeast", g.slopes[0], 0.01, 1000, (v) => set({ slopes: [v, g.slopes![1]] }))}
              {number("utilMost", g.slopes[1], 0.01, 1000, (v) => set({ slopes: [g.slopes![0], v] }))}
            </div>
          )}
          {trench}
          <div className="pair">
            {number("utilWidth", g.width, 0, 10, (width) => set({ width }))}
            {number("utilSand", g.sand, 0, 10, (sand) => set({ sand }))}
            {number("utilRock", g.rock, 0, 100, (rock) => set({ rock }))}
            {number("utilShore", g.shore, 0, 10, (shore) => set({ shore }))}
            {number("utilPaving", g.paving, 0, 10, (paving) => set({ paving }))}
            {number("utilOuter", g.outer, 1, 2, (outer) => set({ outer }), [1, 1.13, 1.2])}
            {number("utilDrop", g.drop, 0, 2, (drop) => set({ drop }), [0, 0.02, 0.05])}
            {number("utilAlong", g.along, 0, 1e6, (along) => set({ along }))}
          </div>
        </details>
      )}
      {net === "water" && (
        <>
          <div className="pair">
            {number("utilPopulation", w.population, 0, 1e8, (population) => set({ population }))}
            {number("utilPerHead", w.perHead, 0, 1000, (perHead) => set({ perHead }))}
            {number("utilPeak", w.peak, 0.1, 20, (peak) => set({ peak }), [1.5, 2.25, 3])}
          </div>
          <details>
            <summary>{t("utilRules")}</summary>
            <Text label={t("utilSizes")} value={w.sizes} onChange={(sizes) => set({ sizes })} />
            <Choice label={t("utilLaw")} value={w.darcy ? "dw" : "hw"} options={[["hw", "Hazen–Williams"], ["dw", "Darcy–Weisbach"]]} onChange={(v) => set({ darcy: v === "dw", rough: v === "dw" ? 0.1 : 130 })} />
            <div className="pair">
              {w.darcy ? number("utilRough", w.rough, 1e-5, 50, (rough) => set({ rough }), [0.0015, 0.1, 0.25, 1.5]) : number("utilC", w.rough, 20, 200, (rough) => set({ rough }), [100, 120, 130, 140, 150])}
              {number("utilFast", w.speed, 0.1, 20, (speed) => set({ speed }))}
              {number("utilLow", w.pressure[0], 0, 1000, (v) => set({ pressure: [v, w.pressure[1]] }))}
              {number("utilHigh", w.pressure[1], 0, 1000, (v) => set({ pressure: [w.pressure[0], v] }))}
              {number("utilCover", w.cover, 0, 50, (cover) => set({ cover }))}
            </div>
            {trench}
          </details>
        </>
      )}
      {fault && <p className="warn" role="status">{fault}</p>}
      {r && r.missing > 0 && <p className="warn" role="status">{t("utilMissing", formatCount(r.missing))}</p>}
      {r && !picked && <p className="hint">{t(net === "water" ? "utilPickWater" : "utilPick")}</p>}

      {node && (
        <>
          <h2>{node.name}</h2>
          <div className="pair" key={`${net}${node.at}`}>
            <Num label={t("utilGround")} value={nodeEdit?.ground ?? null} hint={node.ground === null ? "" : shown(node.ground)} onChange={(ground) => editNode(node.at, { ground })} />
            <Num label={t(g ? "utilLoad" : "utilDraw")} value={nodeEdit?.load ?? null} hint="0" onChange={(load) => editNode(node.at, { load })} />
            {g && <Num label={t("utilGiven")} title={t("utilGivenHelp")} value={nodeEdit?.invert ?? null} hint={shown(node.invert)} onChange={(invert) => editNode(node.at, { invert })} />}
            {net === "water" && <Num label={t("utilTankLevel")} title={t("utilTankHelp")} value={nodeEdit?.head ?? null} hint={t("utilNotTank")} onChange={(head) => editNode(node.at, { head })} />}
          </div>
          {g && <Check label={t("utilIsOutlet")} value={!!nodeEdit?.outlet} onChange={(outlet) => editNode(node.at, { outlet })} />}
        </>
      )}
      {pipe && (
        <>
          <h2>{pipeName(pipe)}</h2>
          <div className="pair" key={`${net}${pipe.at}`}>
            {!pipeEdit?.pump && <Num label={t("utilBoreMm")} value={pipeEdit?.d ?? null} min={10} max={10_000} hint={pipe.d === undefined ? "" : shown(pipe.d, 0)} onChange={(d) => editPipe(pipe.at, { d })} />}
            {g && <Num label={t("utilSlope")} value={pipeEdit?.slope ?? null} min={0} max={1000} hint={shown(pipe.slope)} onChange={(slope) => editPipe(pipe.at, { slope })} />}
          </div>
          {net === "water" && <Check label={t("utilIsPump")} value={!!pipeEdit?.pump} onChange={(on) => editPipe(pipe.at, { pump: on ? [10, 30] : null, d: null })} />}
          {pipeEdit?.pump && (
            <>
              <div className="pair">
                {number("utilPumpFlow", pipeEdit.pump[0], 1e-3, 1e6, (q) => editPipe(pipe.at, { pump: [q, pipeEdit.pump![1]] }))}
                {number("utilPumpHead", pipeEdit.pump[1], 0.01, 1e4, (h) => editPipe(pipe.at, { pump: [pipeEdit.pump![0], h] }))}
              </div>
              <Check label={t("utilReverse")} value={pipeEdit.reverse} onChange={(reverse) => editPipe(pipe.at, { reverse })} />
            </>
          )}
        </>
      )}

      {done && r && (
        <>
          <p role="status">{t(net === "water" ? "utilTotalWater" : "utilTotal", formatCount(r.pipes.length), num(r.bill!.lengths.reduce((n, l) => n + l[1], 0)), num(r.out!))}</p>
          {net === "sewer" && <p className="hint">{t("utilSewage", num(r.source![0] * 1000), num(r.source![1] * 1000), num(r.source![2] * 1000))}</p>}
          {net === "storm" && <p className="hint">{t("utilCatchment", num(r.source![0], 4), num(r.source![1], 3))}</p>}
          {issues.map(([f, n]) => <p key={f} className="warn">{t("utilIssue", t(`utilFlag${capital(f)}` as MessageKey), formatCount(n))}</p>)}
          <Table head={pipeHead} warn={(i) => !!r.pipes[i].flags?.length} onPick={(i) => pick(r.pipes[i], false, r.pipes[i].length)} rows={r.pipes.slice(0, SHOWN).map((p) => pipeRow(p, shown))} />
          {more(r.pipes.length)}
          <Table head={nodeHead} warn={(i) => !!r.nodes[i].flag} onPick={(i) => pick(r.nodes[i], true, 50)} rows={r.nodes.slice(0, SHOWN).map((n) => nodeRow(n, shown))} />
          {more(r.nodes.length)}
          <h2>{t("utilBill")}</h2>
          <dl>
            {r.bill!.lengths.map(([d, l]) => [<dt key={`t${d}`}>Ø{d}</dt>, <dd key={d}>{num(l)} m</dd>])}
            <dt>{t("utilCut")}</dt><dd>{num(r.bill!.cut)}</dd>
            <dt>{t("utilBore")}</dt><dd>{num(r.bill!.bore)}</dd>
          </dl>
          <Text label={t("cadLayer")} value={target} placeholder={t(`utilLayer${capital(net)}` as MessageKey)} onChange={setTarget} />
          <div className="tools">
            <button disabled={busy} onClick={drawPlan}>{t("utilDrawPlan")}</button>
            {g ? <button disabled={busy || !profile} title={t("utilDrawProfileTitle")} onClick={drawProfile}>{t("utilDrawProfile")}</button> : <button title={t("utilFreezeTitle")} onClick={freeze}>{t("utilFreeze")}</button>}
            <button disabled={busy} onClick={report}>{t("cadReport")}</button>
            <button disabled={busy} onClick={landxml}>{t("utilLandxml")}</button>
          </div>
        </>
      )}
      {open && dock && section && profile && createPortal(
        <SectionChart title={`${t("utilProfile")}: ${profile.nodes[0]?.name ?? ""} – ${profile.nodes[profile.nodes.length - 1]?.name ?? ""}`} section={section.section} labels={[t("utilSurface"), t("utilInvert")]}
          third={{ label: t("utilCrown"), ...section.crown }} onHover={() => {}} />, dock)}
    </aside>
  );
}

/** Noktanın kırık çizgiye uzaklığı. */
function toLine(v: P2[], p: P2): number {
  let best = Infinity;
  for (let i = 1; i < v.length; i++) {
    const [a, b] = [v[i - 1], v[i]];
    const d = [b[0] - a[0], b[1] - a[1]];
    const k = Math.min(1, Math.max(0, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2 || 1)));
    best = Math.min(best, gap([a[0] + d[0] * k, a[1] + d[1] * k], p));
  }
  return best;
}
function count(list: string[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const v of list) out[v] = (out[v] ?? 0) + 1;
  return out;
}
function chart(p: UtilityProfile): { section: Section; crown: { d: Float64Array; z: Float64Array } } {
  const at = Float64Array.from(p.pipes.flatMap((q) => q.s));
  const lines = (up: 0 | 1) => Float64Array.from(p.pipes.flatMap((q) => [q.up + up * q.d, q.down + up * q.d]));
  return {
    section: { d: Float64Array.from(p.ground, (v) => v[0]), z: Float64Array.from(p.ground, (v) => v[1]), referenceD: at, reference: lines(0), breaks: Float64Array.from(p.nodes, (n) => n.s) } as Section,
    crown: { d: at, z: lines(1) },
  };
}
