import { useEffect, useImperativeHandle, useState, type Ref, type RefObject } from "react";
import type { Layer } from "../drawing/wire";
import { formatCount, formatNumber, formatSheet, t, type MessageKey } from "../i18n";
import { errorText, fileName, junction, pickOutput, writeText, type Junction, type JunctionArmEdit, type JunctionEdit, type JunctionResult, type JunctionSettings, type Message, type P2 } from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, csv, Num, Table, Text, PanelHead } from "./form";
import { withUnit } from "./units";

/** `pegax_project::JunctionSettings::default` */
export const JUNCTION_DEFAULTS: JunctionSettings = {
  layer: "", half: 3.5, radius: 10, reach: 30, outer: 18, ring: 7, apron: 0, entry: 20, exit: 25, splitter: [3, 12], leftHand: false, speed: 50, gap: 7.5, junctions: [],
};
const KERB = "#e0b354";
const ISLAND = "#5bb98c";
const SIGHT = "#7a8fd6";
const PICK = "#f2a33a";
/** elle verilen değerin yeri, m; kolun yönü, derece (`junction.rs` › `TOL`, `NEAR_DIR`) */
const SAME = 0.05;
const NEAR_DIR = 5;
/** tıklamada seçme uzaklığı, piksel */
const REACH = 40;

const num = (v: number, d = 2) => formatNumber(v, d);
const gap = (a: P2, b: P2) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const turn = (a: number, b: number) => Math.abs(((((a - b) % 360) + 540) % 360) - 180);

export interface JunctionHandle {
  /** kavşak bulunduysa doğru */
  click(p: { x: number; y: number }): boolean;
}
interface Props {
  ref: Ref<JunctionHandle>;
  open: boolean;
  onClose(): void;
  canvas: RefObject<CanvasHandle | null>;
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  layers: readonly Layer[];
  /** çizim ya da yolun tabakaları değişince sonuçlar yenilenir */
  revision: number;
  results: unknown;
  settings: JunctionSettings | undefined;
  onChange(s: JunctionSettings): void;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

export function JunctionPanel({ ref, open, onClose, canvas, path, layers, revision, results, settings: given, onChange, onDrawn, onMessage }: Props) {
  const s = { ...JUNCTION_DEFAULTS, ...given };
  const [r, setResult] = useState<JunctionResult | null>(null);
  const [picked, setPicked] = useState<P2 | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const [target, setTarget] = useState("");
  const set = (c: Partial<JunctionSettings>) => onChange({ ...s, ...c });
  const j = picked && r?.junctions.find((j) => gap(j.at, picked) <= SAME);
  const own = j ? s.junctions.find((e) => gap(e.at, j.at) <= SAME) : undefined;

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("junction"), text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const input = JSON.stringify([revision, s]);
  useEffect(() => {
    if (!open) return;
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const r = s.layer ? await junction({ do: "solve", settings: s, draw: null }) : null;
        if (!live) return;
        setResult(r);
        setFault("");
      } catch (e) {
        if (!live) return;
        setResult(null);
        setFault(errorText(e));
      }
    }, 150);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, input, results]);

  useImperativeHandle(ref, () => ({
    click: ({ x, y }) => {
      const most = REACH * (canvas.current?.pixel() ?? 0);
      const near = r?.junctions.reduce<Junction | null>((b, v) => (gap(v.at, [x, y]) < (b ? gap(b.at, [x, y]) : most) ? v : b), null);
      setPicked(near?.at ?? null);
      return !!near;
    },
  }));

  useEffect(() => {
    const sketch: Sketch = { shapes: [], marks: [] };
    if (open && r) {
      for (const v of r.junctions) {
        const on = v === j;
        v.kerbs?.forEach((points) => sketch.shapes.push({ points, color: on ? PICK : KERB, width: on ? 3 : 2 }));
        v.islands?.forEach((points) => sketch.shapes.push({ points, color: ISLAND, width: 2 }));
        if (on) v.sight.forEach((points) => sketch.shapes.push({ points, color: SIGHT, closed: true, dashed: true }));
        sketch.marks.push({ at: v.at, color: on || v.problem ? PICK : KERB, label: v.name });
        // seçilen kavşağın kolları, çizelgedeki sırayla
        if (on) {
          v.arms.forEach((a, i) => {
            const [d, l] = [(a.dir * Math.PI) / 180, Math.min(a.length, s.reach) * 0.8];
            sketch.marks.push({ at: [v.at[0] + Math.cos(d) * l, v.at[1] + Math.sin(d) * l], color: PICK, label: String(i + 1), plain: true });
          });
        }
      }
    }
    canvas.current?.sketch(sketch, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [open, r, j]);

  const edit = (c: Partial<JunctionEdit>) => {
    if (!j) return;
    const e: JunctionEdit = { ...(own ?? { at: j.at, kind: "plain", arms: [], outer: null }), ...c };
    const kept = e.kind !== "plain" || e.arms.length > 0 || e.outer !== null;
    set({ junctions: [...s.junctions.filter((o) => o !== own), ...(kept ? [e] : [])] });
  };
  const armEdit = (dir: number) => own?.arms.filter((a) => turn(a.dir, dir) < NEAR_DIR).sort((a, b) => turn(a.dir, dir) - turn(b.dir, dir))[0];
  const editArm = (dir: number, c: Partial<JunctionArmEdit>) => {
    const old = armEdit(dir);
    const e: JunctionArmEdit = { ...(old ?? { left: null, right: null, radius: null, yields: null }), ...c, dir };
    const kept = e.left !== null || e.right !== null || e.radius !== null || e.yields !== null;
    edit({ arms: [...(own?.arms ?? []).filter((o) => o !== old), ...(kept ? [e] : [])] });
  };
  const number = (label: MessageKey, value: number, min: number, max: number, change: (v: number) => void, title?: MessageKey, list?: readonly number[]) => (
    <Num label={t(label)} title={title && t(title)} value={value} min={min} max={max} list={list} onChange={(v) => v !== null && change(v)} />
  );
  const problem = (v: Junction) => {
    const p = v.problem;
    return p ? t(`junP_${p.kind}` as MessageKey, String((p.arm ?? 0) + 1), num(p.need ?? 0, 1), num(p.have ?? 0, 1), String((((p.arm ?? 0) + 1) % v.arms.length) + 1)) : "";
  };
  const kind = (v: Junction) => t(`junKind_${v.kind}` as MessageKey);
  const names = layers.map((l) => l.name);
  const good = r?.junctions.filter((v) => v.area !== undefined) ?? [];
  const total = (f: (v: Junction) => number | undefined) => good.reduce((n, v) => n + (f(v) ?? 0), 0);
  const layerName = target.trim() || t("junLayer");
  const amounts = good[0]?.layers?.map((l, i) => ({ name: l.name || String(i + 1), volume: total((v) => v.layers?.[i].volume), mass: l.mass === null ? null : total((v) => v.layers?.[i].mass ?? 0) })) ?? [];

  const drawAll = () =>
    act(async () => {
      await junction({ do: "solve", settings: s, draw: layerName });
      await onDrawn();
      onMessage({ kind: "done", title: t("junction"), text: t("utilDrawn", `${layerName}_…`) });
    });
  const report = () =>
    act(async () => {
      const file = await pickOutput(path, t("junSuffix"), ["csv", "txt"]);
      if (!file) return;
      const r = await junction({ do: "solve", settings: s, draw: null });
      const tabs = r.junctions.find((v) => v.layers)?.layers ?? [];
      await writeText(file, csv([
        [t("junction"), t("junKind"), t("junX"), t("junY"), t("junArea"), t("junIslands"), ...tabs.map((l, i) => `${l.name || i + 1} (m³)`), t("utilNote")],
        ...r.junctions.map((v) => [v.name, kind(v), formatSheet(v.at[0], 3), formatSheet(v.at[1], 3), v.area === undefined ? null : formatSheet(v.area, 2), v.islandArea === undefined ? null : formatSheet(v.islandArea, 2),
          ...tabs.map((_, i) => (v.layers ? formatSheet(v.layers[i].volume, 3) : null)), problem(v)]),
      ]));
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("surveyReportText") });
    });

  return (
    <aside className="terrain survey" hidden={!open} aria-label={t("junction")}>
      <PanelHead title={t("junction")} onClose={onClose} />
      <Choice label={t("junAxes")} value={s.layer} options={[["", t("cadChoose")], ...[...new Set(s.layer ? [...names, s.layer] : names)].map((n) => [n, n] as const)]} onChange={(layer) => set({ layer })} />
      {!s.layer && <p className="hint">{t("junHint")}</p>}
      <div className="pair">
        {number("junHalf", s.half, 0.1, 100, (half) => set({ half }), "junHalfTitle", [2.5, 3, 3.5, 5, 7])}
        {number("junRadius", s.radius, 0, 1000, (radius) => set({ radius }), undefined, [6, 8, 10, 12, 15])}
        {number("junReach", s.reach, 0, 1000, (reach) => set({ reach }), "junReachTitle")}
      </div>
      <details>
        <summary>{t("junRound")}</summary>
        <div className="pair">
          {number("junOuter", s.outer, 1, 500, (outer) => set({ outer }), "junOuterTitle")}
          {number("junRing", s.ring, 1, 100, (ring) => set({ ring }))}
          {number("junApron", s.apron, 0, 50, (apron) => set({ apron }), "junApronTitle")}
          {number("junEntry", s.entry, 0.5, 1000, (entry) => set({ entry }))}
          {number("junExit", s.exit, 0.5, 1000, (exit) => set({ exit }))}
          {number("junSplitWidth", s.splitter[0], 0, 50, (v) => set({ splitter: [v, s.splitter[1]] }))}
          {number("junSplitLength", s.splitter[1], 0, 200, (v) => set({ splitter: [s.splitter[0], v] }))}
        </div>
        <Check label={t("junLeftHand")} value={s.leftHand} onChange={(leftHand) => set({ leftHand })} />
      </details>
      <details>
        <summary>{t("junSight")}</summary>
        <div className="pair">
          {number("junSpeed", s.speed, 0, 200, (speed) => set({ speed }))}
          {number("junGap", s.gap, 0, 60, (v) => set({ gap: v }), "junGapTitle", [6.5, 7.5, 9.5, 11.5])}
        </div>
        {r && <p className="hint">{t("junSightLength", num(r.sight, 1))}</p>}
      </details>
      {fault && <p className="warn" role="status">{fault}</p>}
      {r && !j && <p className="hint">{t("junPick")}</p>}

      {j && (
        <>
          <h2>{j.name}</h2>
          <Choice label={t("junKind")} value={j.kind} options={(["plain", "round", "none"] as const).map((k) => [k, t(`junKind_${k}`)])} onChange={(kind) => edit({ kind })} />
          {j.problem && <p className="warn" role="alert">{problem(j)}</p>}
          {j.kind === "round" && (
            <div className="pair" key={`o${j.at}`}>
              <Num label={t("junOuterOwn")} value={own?.outer ?? null} min={1} max={500} hint={num(s.outer, 1)} onChange={(outer) => edit({ outer })} />
            </div>
          )}
          {j.speed !== undefined && <p>{t("junCirculating", num(j.speed, 0))}</p>}
          {j.kind !== "none" && j.arms.map((a, i) => {
            const e = armEdit(a.dir);
            return (
              <div key={`${j.at}${i}`} role="group" aria-label={t("junArm", String(i + 1), num(a.dir, 1))}>
                <p>{t("junArm", String(i + 1), num(a.dir, 1))}</p>
                <div className="pair">
                  <Num label={t("junLeft")} value={e?.left ?? null} min={0.1} max={100} hint={num(a.left)} onChange={(left) => editArm(a.dir, { left })} />
                  <Num label={t("junRight")} value={e?.right ?? null} min={0.1} max={100} hint={num(a.right)} onChange={(right) => editArm(a.dir, { right })} />
                  {j.kind === "plain" && <Num label={t("junCorner")} title={t("junCornerTitle")} value={e?.radius ?? null} min={0} max={1000} hint={num(a.radius, 1)} onChange={(radius) => editArm(a.dir, { radius })} />}
                </div>
                {j.kind === "plain" && <Check label={t("junYields")} value={a.yields} onChange={(yields) => editArm(a.dir, { yields })} />}
              </div>
            );
          })}
        </>
      )}

      {r && (
        <>
          <h2>{t("junList")} <small>{formatCount(r.junctions.length)}</small></h2>
          <Table head={[t("junction"), t("junKind"), t("junArms"), t("junArea"), t("junIslands")]} warn={(i) => !!r.junctions[i].problem}
            onPick={(i) => {
              const { at } = r.junctions[i];
              const d = s.reach + 15;
              setPicked(at);
              canvas.current?.frame([[at[0] - d, at[1] - d], [at[0] + d, at[1] + d]]);
            }}
            rows={r.junctions.map((v) => [v.name, kind(v), v.arms.length, v.area === undefined ? "" : num(v.area), v.islandArea ? num(v.islandArea) : ""])} />
          <p role="status">{t("junTotal", withUnit("area", total((v) => v.area), 2))}</p>
          {amounts.length > 0 && (
            <>
              <dl>{amounts.map((l, i) => [<dt key={`t${i}`}>{l.name}</dt>, <dd key={i}>{withUnit("volume", l.volume, 2)}{l.mass !== null && ` · ${num(l.mass)} t`}</dd>])}</dl>
              <p className="hint">{t("junLayersHint")}</p>
            </>
          )}
          <Text label={t("cadLayer")} value={target} placeholder={t("junLayer")} onChange={setTarget} />
          <div className="tools">
            <button disabled={busy || !good.length} onClick={drawAll}>{t("junDraw")}</button>
            <button disabled={busy} onClick={report}>{t("cadReport")}</button>
          </div>
        </>
      )}
    </aside>
  );
}
