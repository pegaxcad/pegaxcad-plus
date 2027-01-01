/** Kazının kurallar, zemin sınıfları, aşamalar, kesit ve çıktı pencereleri. Alan, kenar ve köşe değerleri Özellikler'de (`ThingView.tsx`), öteki işler akışlardadır (`flows/dig.ts`, `flows/digjobs.ts`); hesap Rust'tadır. */
import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatNumber, formatSheet, t, type MessageKey } from "../i18n";
import {
  digJob, errorText, fileName, pickOutput, pickPdfPath, pickSavePath, showOutput, writeText,
  type Area, type DigArea, type DigEdge, type DigResult, type DigSettings, type DigStage, type GradingSettings, type Message, type P2, type PitSettings, type PlotSettings,
} from "./api";
import type { CanvasHandle } from "./Canvas";
import { areas as between } from "./CutChart";
import { Corners, cornersOf, isRun, levelsOf, shapeOf, SlopeEditor, withShape } from "./DigParts";
import { partIn, sheetOf, sound } from "./flows/dig";
import { Check, Choice, csv, Num, Table, Text } from "./form";
import { useConfirm, useParts } from "./jobs";
import { PLOT_DEFAULTS, plotWords, today } from "./PlotPanel";
import { Output } from "./ResultPanel";
import { niceStep } from "../render/decor";
import { RuleEditor, RulePresets, StrataEditor } from "./RoadPages";
import { theme } from "./theme";
import { withUnit } from "./units";
import { shapeAt, useLatest } from "./Workspace";

export const AREA: DigArea = { name: "", kind: "foundation", ring: [], level: null, fall: 0, drain: 0, lean: 0, gap: 0.5, path: [], width: 0, slope: 0.5, fillSlope: 1.5, benchHeight: 0, benchWidth: 0, rules: [], edges: [], steps: [], ramps: [], levels: [], widths: null, cutShape: null, fillShape: null, right: { cut: null, fill: null } };
export const EDGE: DigEdge = { edge: 0, slope: null, benchHeight: null, benchWidth: null, shored: false, vertical: false };
const NONE: Area = { name: "", ring: [] };
export const stage = (name: string, backfill = false): DigStage => ({ name, backfill, areas: [], roads: [] });
export const newDig = (): DigSettings => ({
  stages: [stage(t("c_dig"))], parcel: NONE, soils: [], strata: [], surface: null, section: null, interval: 5, layer: "TEMEL_ALAN", prefix: "KK", measured: null, applied: null,
});
/** Eksik alanları doldurur; dosyadan gelen ayar kısmî olabilir. */
export const whole = (s: Partial<DigSettings> | undefined): DigSettings => {
  const d = { ...newDig(), ...s };
  return { ...d, stages: d.stages.map((k) => ({ ...stage(""), ...k, areas: (k.areas ?? []).map((a) => ({ ...AREA, ...a })), roads: k.roads ?? [] })) };
};
/** Okunan kazıyı projedekine ekler: aynı adlı aşamaya alanları, yoksa aşamanın kendisi. */
export function joinDig(now: DigSettings | undefined, read: Partial<DigSettings>): DigSettings {
  const more = whole(read);
  if (!now?.stages.some((k) => k.areas.length || k.roads.length)) return more;
  const base = whole(now);
  const own = base.stages.map((k) => ({ ...k, areas: [...k.areas, ...(more.stages.find((q) => q.name === k.name)?.areas ?? [])] }));
  return { ...base, stages: [...own, ...more.stages.filter((k) => !base.stages.some((q) => q.name === k.name) && k.areas.length)], parcel: base.parcel.ring.length ? base.parcel : more.parcel };
}
/** Ayrı ekranların (0.2) ayarlarından kazı: platformlar terasmana, temel temellere. */
export function digOf(pit: PitSettings | undefined, grading: GradingSettings | undefined): DigSettings | null {
  const pads = grading?.pads ?? [];
  if (!pads.length && !pit?.foundation.ring.length) return null;
  const s = { ...newDig(), stages: [stage(t("digTerrace")), stage(t("digFoundations")), stage(t("digBackfillName"), true)] };
  s.stages[0].areas = pads.map((p) => ({ ...AREA, name: p.name, kind: "platform", ring: p.ring, level: p.z, fall: p.fall, gap: 0, drain: grading!.drain, slope: grading!.cut, fillSlope: grading!.fill }));
  if (pit?.foundation.ring.length) {
    const { lean, gap, slope, berm, bermHeight, bermWidth } = pit;
    s.stages[1].areas = [{ ...AREA, name: pit.foundation.name || t("digAreaN", "1"), ring: pit.foundation.ring, level: pit.level, lean, gap, slope, ...(berm ? { benchHeight: bermHeight, benchWidth: bermWidth } : {}) }];
    s.soils = pit.soils;
  }
  return { ...s, parcel: pit?.parcel.ring.length ? pit.parcel : (grading?.parcel ?? NONE) };
}
const mean = (l: (number | null)[]) => (l.every((z) => z !== null) && l.length ? l.reduce<number>((a, z) => a + z!, 0) / l.length : null);
/** Terasman platformlarını taşıma ve simülasyon ekranının ayarına çevirir. */
export function gradingOf(s: DigSettings, old: GradingSettings): GradingSettings {
  const pads = s.stages.find((k) => !k.backfill && k.areas.some((a) => a.kind === "platform"))?.areas.filter((a) => a.kind === "platform") ?? [];
  if (!pads.length) return old;
  return { ...old, pads: pads.map((a) => ({ name: a.name, ring: a.ring, z: a.level ?? mean(levelsOf(a)), fall: a.fall })), parcel: s.parcel.ring.length ? s.parcel : old.parcel, cut: pads[0].slope, fill: pads[0].fillSlope, drain: pads[0].drain };
}

/** Şeritteki ve aramadaki kazı işleri; öteki programlardaki adlarıyla. */
export const DIG_ACTS: readonly (readonly [string, string])[] = [
  ["digPick", "excavation kazi alani cizgiden kapali polyline platform grading"], ["digCorners", "kose kotu kot gir taban"], ["digTrench", "trench hendek boru duvar"], ["digStep", "kademeli temel"], ["digParcel", "parsel siniri"],
  ["digMove", "platform tasi"], ["digRaise", "yukselt alcalt"], ["digBalance", "denge balance"], ["digRoad", "yol terasmani"], ["digSlope", "sev slope"], ["digRules", "sev kurallari daylight"], ["digEdge", "kenar edge"], ["digBench", "palye bench"], ["digShored", "iksa shoring"], ["digRamp", "rampa ramp"],
  ["digStages", "asama stage"], ["digBackfill", "geri dolgu backfill"], ["digCommon", "kesisen ortak"], ["digInterim", "ara alim hakedis"], ["digCheck", "denetle check"], ["digTable", "kubaj cetveli"], ["digSection", "kesit section"], ["digSoils", "zemin sinifi kabarma swell"],
  ["digSheets", "kesit paftasi"], ["digPlan", "kazi plani paftasi"], ["digStakes", "aplikasyon stakeout"], ["digMesh", "ucgen model sade"], ["digSave", "pegaxkazi"],
];
const n0 = (v: number) => formatNumber(v, 0);
const m3 = (v: number) => withUnit("volume", v, 0);
const isFlat = (a: DigArea) => !isRun(a);
/** Yönün adı; açı kuzeyden saat yönünde, derece. */
export const facing = (deg: number) => t(`digWay${Math.round((((deg % 360) + 360) % 360) / 45) % 8}` as MessageKey);
/** Kenarın dışa bakan yönü. */
export function edgeWay(ring: readonly P2[], e: number): number {
  const area = ring.reduce((s, a, i) => s + a[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * a[1], 0);
  const [a, b] = [ring[e], ring[(e + 1) % ring.length]];
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const [x, y] = area > 0 ? [dy, -dx] : [-dy, dx];
  return (Math.atan2(x, y) * 180) / Math.PI;
}
interface Props {
  /** kesitin yeri: pencerenin altı */
  dock: HTMLElement | null;
  canvas: RefObject<CanvasHandle | null>;
  settings: DigSettings | undefined;
  onChange(s: DigSettings): void;
  /** çizim ya da arazi hesabı değişince değişir */
  revision: string;
  ground: boolean;
  surfaces: readonly { id: number; name: string }[];
  /** seçili alan: kurallar yalnız onundur */
  thing: { stage: number; at: number } | null;
  plot: PlotSettings | undefined;
  system: string;
  path: string;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

export function DigPanel({ dock, canvas, settings, onChange, revision, ground, surfaces, thing, plot, system, path, onDrawn, onMessage }: Props) {
  const on = useParts("dig");
  const s = useMemo(() => whole(settings), [settings]);
  const set = (c: Partial<DigSettings>) => onChange({ ...s, ...c });
  const first = thing?.stage ?? Math.max(0, s.stages.findIndex((q) => q.areas.length));
  const [at, setAt] = useState(first);
  const [chosen, setChosen] = useState(thing?.at ?? (on("levels", "shape") ? 0 : -1));
  const k = Math.min(at, s.stages.length - 1);
  const now = s.stages[k] as DigStage | undefined;
  const area = now?.areas[chosen];
  const setStage = (i: number, c: Partial<DigStage>) => set({ stages: s.stages.map((q, n) => (n === i ? { ...q, ...c } : q)) });
  const own = useMemo(() => sound(s).settings, [s]);
  const some = own.stages.some((q) => q.areas.length || q.roads.length);
  const { result, fault } = useLatest(ground && some ? JSON.stringify([revision, own]) : null, () => digJob<DigResult>({ do: "solve", settings: own }));
  const current = result?.stages.length === s.stages.length ? result : null;
  const r = current;

  // kesit hattı planda da görünür
  const ends = on("section") ? (s.section ?? r?.section.ends) : undefined;
  useEffect(() => {
    if (!ends) return;
    canvas.current?.sketch({ shapes: [{ points: ends, color: theme("accent"), width: 1.4, dashed: true }], marks: ends.map((p) => ({ at: p, color: theme("accent"), label: "A", plain: true })) }, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [JSON.stringify(ends)]);

  const [out, setOut] = useState({ to: "drawing" as "drawing" | "file", step: 5, most: 0.05, layer: t("digStakeLayer") });
  const [error, setError] = useState("");
  /** Tamam: çıktı yazılır; dosya seçilmezse kutu açık kalır. */
  const write = async (): Promise<boolean> => {
    setError("");
    // Tamam'a hesap bitmeden basılabilir
    const r = current ?? (ground && some ? await digJob<DigResult>({ do: "solve", settings: own }) : null);
    if (!r) return setError(fault || t("digNoResult")), false;
    const done = (title: string, text: string) => (onMessage({ kind: "done", title, text }), true);
    if (on("sheets") || (on("plan") && out.to === "file")) {
      const plan = on("plan");
      const file = await pickPdfPath(path, t(plan ? "digPlanFile" : "digSectionFile"));
      if (!file) return false;
      const base = { ...PLOT_DEFAULTS, ...plot };
      const sheet = { ...base, title: base.title || t(plan ? "c_digPlan" : "c_digSheets"), date: base.date || today() };
      const q = await digJob<{ pages: number; sections?: number; scale?: number }>({ do: plan ? "plan" : "sections", settings: own, sheet, words: plotWords(system), path: file, ...(plan ? { draw: sheetOf(s, r) } : {}) });
      if (localStorage.getItem("ciktiyiAc") !== "0") await showOutput(file).catch(() => {});
      return done(t("saved", fileName(file)), plan ? t("digPlanDone", n0(q.scale ?? 0)) : t("pitSetDone", q.sections ?? 0, q.pages));
    }
    if (on("plan")) {
      await digJob({ do: "solve", settings: own, draw: sheetOf(s, r) });
      await onDrawn();
      return done(t("spaceDrawn"), t("spaceDrawnText", t("digLayer")));
    }
    if (on("stakes")) {
      const file = out.to === "file";
      const to = file ? await pickOutput(path, t("digStakeFile"), ["csv"]) : null;
      if (file && !to) return false;
      const q = await digJob<{ points: { name: string; area: string; kind: string; at: [number, number, number] }[] }>({ do: "stakes", settings: own, step: out.step, layer: file ? null : out.layer });
      if (!to) return await onDrawn(), done(t("c_digStakes"), t("digStaked", n0(q.points.length), out.layer));
      await writeText(to, "\ufeff" + csv([[t("digPoint"), "Y", "X", "Z", t("digArea"), t("ruleKind")], ...q.points.map((p) => [p.name, ...p.at.map((v) => formatSheet(v, 3)), p.area, t(p.kind === "ust" ? "digTopCorner" : "digBaseCorner")])]));
      return done(t("saved", fileName(to)), t("digPoints", n0(q.points.length)));
    }
    const to = out.to === "file" ? await pickSavePath(path, "-kazi") : null;
    if (out.to === "file" && !to) return false;
    const q = await digJob<{ before: number; after: number; deviation: number; cut: number; fill: number }>({ do: "mesh", settings: own, stage: s.stages.length - 1, most: out.most, path: to, layer: t("digMeshLayer") });
    if (!to) await onDrawn();
    return done(to ? t("saved", fileName(to)) : t("c_digMesh"), t("digMeshDone", n0(q.before), n0(q.after), formatNumber(q.deviation, 3)));
  };
  useConfirm(on("sheets", "plan", "stakes", "mesh"), () => write().catch((e) => (setError(errorText(e)), false)));

  /** Seçili alanın ya da hattın şevleri; hattın sağ yanı ayrı olabilir. */
  const [corner, setCorner] = useState(-1);
  const setArea = (c: Partial<DigArea>) => now && setStage(k, { areas: now.areas.map((a, n) => (n === chosen ? { ...a, ...c } : a)) });
  const pickArea = now && now.areas.length > 1 && <Choice label={t("digArea")} value={String(chosen)} options={now.areas.map((a, i) => [String(i), a.name] as const)} onChange={(v) => setChosen(Number(v))} />;
  const slopesOf = (a: DigArea) => {
    const p = partIn(s, r, k, chosen);
    const [deep, high] = [Math.max(0, p?.depth[1] ?? 0), Math.max(0, -(p?.depth[0] ?? 0))];
    const fill = a.kind === "platform" || a.kind === "line";
    const apart = !!(a.right.cut || a.right.fill);
    return <>
      <SlopeEditor title={t(apart ? "digCutLeft" : "digCutSlope")} cut shape={shapeOf(a, true)} height={deep} onChange={(v) => setArea(withShape(true, v))} />
      {fill && <SlopeEditor title={t(apart ? "digFillLeft" : "digFillSlope")} cut={false} shape={shapeOf(a, false)} height={high} onChange={(v) => setArea(withShape(false, v))} />}
      {isRun(a) && <Check label={t("digRightApart")} value={apart} onChange={(on) => setArea({ right: on ? { cut: shapeOf(a, true), fill: shapeOf(a, false) } : { cut: null, fill: null } })} />}
      {apart && <SlopeEditor title={t("digCutRight")} cut shape={a.right.cut ?? shapeOf(a, true)} height={deep} onChange={(cut) => setArea({ right: { ...a.right, cut } })} />}
      {apart && fill && <SlopeEditor title={t("digFillRight")} cut={false} shape={a.right.fill ?? shapeOf(a, false)} height={high} onChange={(v) => setArea({ right: { ...a.right, fill: v } })} />}
    </>;
  };
  const surfaceNames = (none: string) => [["", none], ...surfaces.map((q) => [String(q.id), q.name] as const)] as const;
  const target = (file: MessageKey) => <Choice label={t("digTo")} value={out.to} options={[["drawing", t("digToDrawing")], ["file", t(file)]]} onChange={(to) => setOut({ ...out, to })} />;
  const rulesOf = () => {
      const rules = area?.rules ?? now?.areas.find((a) => a.rules.length)?.rules ?? [];
      const put = (rules: DigArea["rules"], strata = s.strata) => set({ strata, stages: s.stages.map((q, i) => (i === k ? { ...q, areas: q.areas.map((a, n) => (area && n !== chosen ? a : { ...a, rules })) } : q)) });
      return <>
        {now && now.areas.length > 0 && <Choice label={t("digArea")} value={String(chosen)} options={[["-1", t("digAll")], ...now.areas.map((a, i) => [String(i), a.name] as const)]} onChange={(v) => setChosen(Number(v))} />}
        <p className="hint">{t(area ? "digRulesOne" : "digRulesAll")}</p>
        {now?.areas.length ? <><RulePresets rules={rules} strata={s.strata} onPick={put} /><RuleEditor rules={rules} strata={s.strata} stations={null} onChange={(q) => put(q)} /></> : <p className="hint">{t("digNoArea")}</p>}
        <StrataEditor strata={s.strata} surfaces={surfaces} onChange={(strata) => set({ strata })} />
      </>;
      };
  return (
    <>
      <section className="jobform dig" aria-label={t("c_dig")}>
        {error && <p className="warn" role="alert">{error}</p>}
        {!ground && on("rules", "sheets", "plan", "stakes", "mesh", "section") && <p className="warn">{t("digNoGround")}</p>}
        {ground && !some && on("sheets", "plan", "stakes", "mesh", "section") && <p className="warn">{t("flNoDig")}</p>}
        {fault && some && <p className="warn" role="alert">{fault}</p>}
        {on("rules") && s.stages.length > 1 && <Choice label={t("thStage")} value={String(k)} options={s.stages.map((q, i) => [String(i), `${i + 1}. ${q.name}`] as const)} onChange={(v) => (setAt(Number(v)), setChosen(-1))} />}
        {on("rules") && rulesOf()}
        {on("levels", "shape") && (area ? <>
          {pickArea}
          {on("levels") ? <Corners area={area} surface={s.surface} revision={revision} corner={corner} onCorner={(i) => (setCorner(i), canvas.current?.reveal(cornersOf(area)[i]))} onChange={setArea} /> : slopesOf(area)}
        </> : <p className="warn">{t("flNoDig")}</p>)}
        {on("stages") && <>
      <ol className="cards stagelist">
        {s.stages.map((q, i) => {
          const move = (to: number) => {
            const l = [...s.stages];
            [l[i], l[to]] = [l[to], l[i]];
            set({ stages: l });
            setAt(to);
          };
          return (
            <li key={i} className={i === k ? "sel" : undefined} onClick={() => setAt(i)}>
              <Text label={`${i + 1}.`} value={q.name} onChange={(name) => setStage(i, { name })} />
              <Check label={t("c_digBackfill")} value={q.backfill} disabled={q.areas.length > 0 || q.roads.length > 0} onChange={(backfill) => setStage(i, { backfill })} />
              <div className="tools">
                <button aria-label={t("ruleUp")} disabled={!i} onClick={() => move(i - 1)}>↑</button><button aria-label={t("ruleDown")} disabled={i === s.stages.length - 1} onClick={() => move(i + 1)}>↓</button>
                <button aria-label={t("digStageDrop", q.name)} disabled={s.stages.length < 2} onClick={() => (set({ stages: s.stages.filter((_, n) => n !== i) }), setAt(0), setChosen(-1))}>×</button>
              </div>
            </li>
          );
        })}
      </ol>
      <div className="tools"><button onClick={() => (set({ stages: [...s.stages, stage(t("digStageN", String(s.stages.length + 1)))] }), setAt(s.stages.length))}>{t("digStageAdd")}</button></div>
      <p className="hint">{t("digStageHint")}</p>
    </>}
        {on("soils") && <>
      <p className="hint">{t("digSoilsHint")}</p>
      {s.soils.map((q, i) => {
        const edit = (c: Partial<typeof q>) => set({ soils: s.soils.map((v, n) => (n === i ? { ...v, ...c } : v)) });
        return (
          <fieldset key={i} className="partrow">
            <legend>{i + 1}</legend>
            <Text label={t("ruleName")} value={q.name} onChange={(name) => edit({ name })} />
            <div className="pair"><Num label={t("digSoilTo")} value={q.to} min={0.01} max={200} hint={t("digSoilRest")} onChange={(to) => edit({ to })} /><Num label={t("digSwell")} value={q.swell} min={1} max={3} onChange={(swell) => swell !== null && edit({ swell })} /></div>
            <button aria-label={t("digSoilDrop", q.name)} onClick={() => set({ soils: s.soils.filter((_, n) => n !== i) })}>×</button>
          </fieldset>
        );
      })}
      <div className="tools"><button onClick={() => set({ soils: [...s.soils.map((q, i) => (i === s.soils.length - 1 && q.to === null ? { ...q, to: (s.soils[i - 1]?.to ?? 0) + 2 } : q)), { name: t("digSoilN", String(s.soils.length + 1)), to: null, swell: 1.25 }] })}>{t("digSoilAdd")}</button></div>
      {r && s.soils.length > 0 && <Table head={[t("ruleLayer"), t("digInPlace"), t("digLoose")]} rows={s.soils.map((q, i) => {
        const v = r.stages.reduce((a, g) => a + (g.soils[i] ?? 0), 0);
        return [q.name, m3(v), m3(v * q.swell)];
      })} />}
      <h3>{t("terrainGround")}</h3>
      <Choice label={t("digGround")} value={String(s.surface ?? "")} options={surfaceNames(t("digTerrainGround"))} onChange={(v) => set({ surface: v ? Number(v) : null })} />
</>}
        {on("sheets") && <Num label={t("digInterval")} value={s.interval} min={0.5} max={1000} onChange={(v) => v !== null && set({ interval: v })} />}
        {on("plan") && target("digToPdf")}
        {on("stakes") && <>
          {target("digToCsv")}
          <Num label={t("digStakeStep")} value={out.step} min={0} max={1000} onChange={(v) => v !== null && setOut({ ...out, step: v })} />
          {out.to === "drawing" && <Text label={t("ruleLayer")} value={out.layer} onChange={(layer) => setOut({ ...out, layer })} />}
        </>}
        {on("mesh") && <>
          {target("digToFile")}
          <Num label={t("digMost")} value={out.most} min={0.001} max={5} onChange={(v) => v !== null && setOut({ ...out, most: v })} />
        </>}
        {on("section") && r && <Output title={t("digSectionTitle")} path={path} head={[t("roadStation"), t("terrainGround"), ...s.stages.map((q) => q.name)]} rows={r.section.rows.map((v) => v.map((z) => z ?? null))} digits={[2, ...s.stages.map(() => 3), 3]} />}
      </section>
      {dock && on("section") && createPortal(r ? <DigChart r={r} s={s} upto={Math.max(0, s.stages.findLastIndex((q) => !q.backfill))} /> : <p className="hint">{t("digNoResult")}</p>, dock)}
    </>
  );
}

const [LEFT, RIGHT, TOP, BOTTOM] = [48, 20, 14, 20];
/** A–A kesiti: zemin, her aşamanın yüzeyi ve aralarındaki kazı ile dolgu. */
function DigChart({ r, s, upto }: { r: DigResult; s: DigSettings; upto: number }) {
  const box = useRef<HTMLDivElement>(null);
  const [[width, height], setSize] = useState([800, 220]);
  useEffect(() => {
    const watch = new ResizeObserver(([e]) => setSize([e.contentRect.width, Math.max(90, e.contentRect.height)]));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  // geri dolgu ötekileri örtmesin: yalnız seçilince çizilir
  const last = upto + 1;
  const rows = r.section.rows.map((v) => v.slice(0, last + 2).map((z) => z ?? NaN));
  const known = rows.flatMap((v) => v.slice(1)).filter((z) => !Number.isNaN(z));
  const length = rows.at(-1)?.[0] ?? 1;
  const [low, high] = [Math.min(...known), Math.max(...known)];
  const kx = (width - LEFT - RIGHT) / Math.max(length, 1e-6);
  const tall = height - TOP - BOTTOM;
  const stretch = [10, 5, 4, 3, 2, 1].find((q) => q * kx * Math.max(high - low, 0.5) * 1.1 <= tall) ?? 1;
  const ky = Math.min(stretch * kx, tall / (Math.max(high - low, 0.5) * 1.1));
  const mid = (low + high) / 2;
  const x = (d: number) => (LEFT + d * kx).toFixed(1);
  const y = (z: number) => (TOP + tall / 2 - (z - mid) * ky).toFixed(1);
  const path = (i: number) => rows.map((v, n) => (Number.isNaN(v[i]) ? "" : `${n && !Number.isNaN(rows[n - 1][i]) ? "L" : "M"}${x(v[0])} ${y(v[i])}`)).join("");
  const step = niceStep(28 / ky);
  const first = Math.ceil((mid - tall / 2 / ky) / step);
  const lines = Number.isFinite(mid) ? Array.from({ length: Math.min(30, Math.max(0, Math.floor((mid + tall / 2 / ky) / step) - first + 1)) }, (_, i) => (first + i) * step) : [];
  const [a, b] = r.section.ends;
  const inUse = s.stages.slice(0, last).map((q, i) => ({ q, i })).filter(({ i }) => r.stages[i].cut > 0.05 || r.stages[i].fill > 0.05);
  // hattın kestiği alanın adı ve kotu, tabanının altında
  const labels = (s.stages[upto]?.areas ?? []).filter((q) => isFlat(q) && levelsOf(q).some((z) => z !== null)).flatMap((q) => {
    const on = rows.filter((v) => {
      const f = v[0] / (length || 1);
      return !!shapeAt([q], [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]);
    });
    return on.length ? [{ d: (on[0][0] + on.at(-1)![0]) / 2, z: Math.min(...levelsOf(q).filter((z) => z !== null)) - q.lean, text: q.name }] : [];
  });
  return (
    <section className="digchart" aria-label={t("digSectionTitle")}>
      <div className="panehead"><b>{t("digSectionTitle")}</b><span>{t("digSectionHead", facing((Math.atan2(a[0] - b[0], a[1] - b[1]) * 180) / Math.PI), facing((Math.atan2(b[0] - a[0], b[1] - a[1]) * 180) / Math.PI))} · {Math.abs(ky / kx - Math.round(ky / kx)) < 0.02 ? t("digStretch", String(Math.round(ky / kx))) : t("digStretch", formatNumber(ky / kx, 1))}</span></div>
      <div className="box" ref={box}>
        <svg width={width} height={height} role="img" aria-label={t("digSectionTitle")}>
          {lines.map((z) => <g key={z}><path className="gridline" d={`M${LEFT} ${y(z)}H${width - RIGHT}`} /><text x={LEFT - 6} y={y(z)} dy="3.5" textAnchor="end">{formatNumber(z, step < 1 ? (step < 0.1 ? 2 : 1) : 0)}</text></g>)}
          {Array.from({ length: last }, (_, i) => {
            const pair = rows.map((v): [number, number, number] => [v[0], v[i + 1], v[i + 2]]);
            const fill = (sign: number) => between(pair, sign).map((p) => `M${p.map((q) => `${x(q[0])} ${y(q[1])}`).join("L")}Z`).join("");
            return <g key={i} data-stage={i}><path className={`digcut n${Math.min(i, 1)}`} d={fill(1)} /><path className={`digfill n${s.stages[i].backfill ? 1 : 0}`} d={fill(-1)} /></g>;
          })}
          <path className="groundline dashed" d={path(1)} />
          {Array.from({ length: last }, (_, i) => <path key={i} className={i === last - 1 ? "designline pit" : "designline"} d={path(i + 2)} />)}
          {labels.map((l) => <text key={l.text} className="light" x={x(l.d)} y={y(l.z)} dy="13" textAnchor="middle">{l.text}</text>)}
        </svg>
      </div>
      <div className="legend">
        <span><i className="line earth" />{t("terrainGround")}</span>
        {inUse.flatMap(({ q, i }) => [
          ...(r.stages[i].cut > 0.05 ? [<span key={`c${i}`}><i className={`digcut n${Math.min(i, 1)}`} />{i + 1}. {t("digStageCut", q.name)}</span>] : []),
          ...(r.stages[i].fill > 0.05 ? [<span key={`f${i}`}><i className={`digfill n${q.backfill ? 1 : 0}`} />{i + 1}. {q.backfill ? q.name : t("digStageFill", q.name)}</span>] : []),
        ])}
      </div>
    </section>
  );
}
