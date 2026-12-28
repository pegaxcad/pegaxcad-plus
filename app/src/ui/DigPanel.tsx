/** Kazı ve şev: çizgi ya da kapalı çizgi seçilir, köşe kotları ve şevi girilir, kazılır. Aşama, kenar, denetim ve çıktılar öteki sayfalardadır. Plan çizimin üstünde, kesit altındadır; hesap Rust'tadır. */
import { useEffect, useImperativeHandle, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatExact, formatNumber, formatSheet, t, type MessageKey } from "../i18n";
import {
  digJob, editAround, editPick, fileName, partSave, pickOutput, pickPartPath, pickPdfPath, pickSavePath, showOutput, writeText,
  type Area, type DigArea, type DigEdge, type DigPart, type DigResult, type DigSettings, type DigStage, type GradingSettings, type Interim, type Message, type P2, type PitSettings, type PlotSettings, type RoadBench,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { areas as between } from "./CutChart";
import { Check, Choice, csv, Num, PanelHead, Table, Text, useHold, type OnHold } from "./form";
import { cornersOf, Corners, isRun, levelsOf, relevel, shapeOf, SlopeEditor, withShape } from "./DigParts";
import { PLOT_DEFAULTS, plotWords, today } from "./PlotPanel";
import { niceStep } from "../render/decor";
import { RuleEditor, RulePresets, StrataEditor } from "./RoadPages";
import { theme } from "./theme";
import { withUnit } from "./units";
import { middle, shapeAt, useActs, useLatest, useShapes } from "./Workspace";

export const AREA: DigArea = { name: "", kind: "foundation", ring: [], level: null, fall: 0, drain: 0, lean: 0, gap: 0.5, path: [], width: 0, slope: 0.5, fillSlope: 1.5, benchHeight: 0, benchWidth: 0, rules: [], edges: [], steps: [], ramps: [], levels: [], widths: null, cutShape: null, fillShape: null, right: { cut: null, fill: null } };
export const EDGE: DigEdge = { edge: 0, slope: null, benchHeight: null, benchWidth: null, shored: false, vertical: false };
const BENCH: RoadBench = { road: null, from: null, to: null, width: null, depth: null, cut: 1, fill: 1.5 };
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

type Page = "" | "area" | "edges" | "rules" | "raise" | "road" | "trench" | "stages" | "interim" | "soils" | "check" | "table" | "output";
type Tool = null | "pick" | "parcel" | "step" | "edge" | "section" | "move";
/** Komut → sayfa ve planda beklenen araç. */
const ACTS: Record<string, [Page, Tool?]> = {
  dig: [""], digPick: ["", "pick"], digCorners: [""], digTrench: ["trench"], digRaise: ["raise"], digRoad: ["road"], digSlope: [""], digRules: ["rules"],
  digEdge: ["edges", "edge"], digBench: [""], digShored: ["edges", "edge"], digRamp: ["edges", "edge"], digStages: ["stages"], digBackfill: ["stages"], digCommon: [""], digInterim: ["interim"], digCheck: ["check"], digTable: ["table"],
  digSection: ["", "section"], digSoils: ["soils"], digSheets: ["output"], digPlan: ["output"], digStakes: ["output"], digMesh: ["output"], digStep: ["area", "step"], digParcel: ["", "parcel"], digMove: ["", "move"],
};
/** Şeritteki ve aramadaki kazı işleri; öteki programlardaki adlarıyla. */
export const DIG_ACTS: readonly (readonly [string, string])[] = [
  ["digPick", "excavation kazi alani cizgiden kapali polyline platform grading"], ["digCorners", "kose kotu kot gir taban"], ["digTrench", "trench hendek boru duvar"], ["digStep", "kademeli temel"], ["digParcel", "parsel siniri"],
  ["digMove", "platform tasi"], ["digRaise", "yukselt alcalt"], ["digBalance", "denge balance"], ["digRoad", "yol terasmani"], ["digSlope", "sev slope"], ["digRules", "sev kurallari daylight"], ["digEdge", "kenar edge"], ["digBench", "palye bench"], ["digShored", "iksa shoring"], ["digRamp", "rampa ramp"],
  ["digStages", "asama stage"], ["digBackfill", "geri dolgu backfill"], ["digCommon", "kesisen ortak"], ["digInterim", "ara alim hakedis"], ["digCheck", "denetle check"], ["digTable", "kubaj cetveli"], ["digSection", "kesit section"], ["digSoils", "zemin sinifi kabarma swell"],
  ["digSheets", "kesit paftasi"], ["digPlan", "kazi plani paftasi"], ["digStakes", "aplikasyon stakeout"], ["digMesh", "ucgen model sade"], ["digSave", "pegaxkazi"],
];
const n0 = (v: number) => formatNumber(v, 0);
const n2 = (v: number) => formatNumber(v, 2);
const m3 = (v: number) => withUnit("volume", v, 0);
/** DXF yazısındaki alt çizgi boşluktur. */
const label = (s: string) => s.replaceAll("_", " ");
const isFlat = (a: DigArea) => !isRun(a);
/** Dolgu da yapılan alan ya da hat. */
const fills = (a: DigArea) => a.kind === "platform" || a.kind === "line";
/** Yönün adı; açı kuzeyden saat yönünde, derece. */
const facing = (deg: number) => t(`digWay${Math.round((((deg % 360) + 360) % 360) / 45) % 8}` as MessageKey);
/** Kenarın dışa bakan yönü. */
export function edgeWay(ring: readonly P2[], e: number): number {
  const area = ring.reduce((s, a, i) => s + a[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * a[1], 0);
  const [a, b] = [ring[e], ring[(e + 1) % ring.length]];
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const [x, y] = area > 0 ? [dy, -dx] : [-dy, dx];
  return (Math.atan2(x, y) * 180) / Math.PI;
}
const gapTo = (p: P2, a: P2, b: P2) => {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const k = Math.min(1, Math.max(0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(a[0] + dx * k - p[0], a[1] + dy * k - p[1]);
};

export interface DigHandle {
  /** Komutun işi; `stage` verilirse o aşamada. */
  act(id: string, stage?: number): void;
  /** alan bulunduysa ya da araç sürüyorsa doğru */
  click(p: { x: number; y: number }): boolean;
  /** Sağ tıklanan yerdeki alan ya da kenar; seçilir. Süren araç bırakılır ve boş döner. */
  what(p: { x: number; y: number }): "edge" | "area" | "none" | "";
  cursor(p: { x: number; y: number } | null): void;
}
interface Props {
  ref: Ref<DigHandle>;
  open: boolean;
  onClose(): void;
  canvas: RefObject<CanvasHandle | null>;
  /** kesitin yeri: planın altı */
  dock: HTMLElement | null;
  picked(): number[];
  /** plandaki seçim değiştikçe artar */
  picks: number;
  onHold: OnHold;
  /** çoklu çizgi aracını açar */
  onDraw(): void;
  visible: readonly boolean[];
  settings: DigSettings | undefined;
  onChange(s: DigSettings): void;
  /** çizim ya da arazi hesabı değişince değişir */
  revision: string;
  ground: boolean;
  surfaces: readonly { id: number; name: string }[];
  roads: readonly { id: number; name: string }[];
  plot: PlotSettings | undefined;
  system: string;
  epsg: number;
  path: string;
  onDrawn(): Promise<void>;
  onTerrain(): void;
  onMessage(m: Message | null): void;
}

export function DigPanel({ ref, open, onClose, canvas, dock, picked, picks, onHold, onDraw, visible, settings, onChange, revision, ground, surfaces, roads, plot, system, epsg, path, onDrawn, onTerrain, onMessage }: Props) {
  const s = useMemo(() => whole(settings), [settings]);
  const set = (c: Partial<DigSettings>) => onChange({ ...s, ...c });
  const [at, setAt] = useState(0);
  const [chosen, setChosen] = useState(-1);
  const [page, setPage] = useState<Page>("");
  const [tool, setTool] = useState<Tool>(null);
  const [edge, setEdge] = useState(-1);
  const [corner, setCorner] = useState(-1);
  useHold(open && !!tool, () => (setTool(null), setDraft(null)), onHold);
  const [busy, act] = useActs(t("c_dig"), onMessage);
  const [draft, setDraft] = useState<P2 | null>(null);
  const [cursor, setCursor] = useState<P2 | null>(null);
  const k = Math.min(at, s.stages.length - 1);
  const now = s.stages[k] as DigStage | undefined;
  const area = now?.areas[chosen];
  const setStage = (i: number, c: Partial<DigStage>) => set({ stages: s.stages.map((q, n) => (n === i ? { ...q, ...c } : q)) });
  const setArea = (i: number, c: Partial<DigArea>) => now && setStage(k, { areas: now.areas.map((a, n) => (n === i ? { ...a, ...c } : a)) });
  const { shapes } = useShapes(revision);

  // kotsuz alan hesaba girmez; sonuçtaki sırası `row` ile bulunur
  const counted = useMemo(() => s.stages.map((q) => q.areas.flatMap((a, i) => levelsOf(a).some((z) => z !== null) && a.steps.every((p) => p.level !== null) ? [i] : [])), [s.stages]);
  const sound = useMemo((): DigSettings => ({ ...s, stages: s.stages.map((q, i) => ({ ...q, areas: counted[i].map((n) => q.areas[n]) })) }), [s, counted]);
  const some = sound.stages.some((q) => q.areas.length || q.roads.length);
  const { result, fault, busy: solving } = useLatest(open && ground && some ? JSON.stringify([revision, sound]) : null, () => digJob<DigResult>({ do: "solve", settings: sound }));
  const r = result?.stages.length === s.stages.length && result.stages.every((q, i) => q.parts.length === counted[i].length) ? result : null;
  const partOf = (i: number, n: number): DigPart | undefined => r?.stages[i].parts[counted[i].indexOf(n)];

  /** Parselden taşan ilk yer ve o kenar iksalı yapılınca kazının azalması. */
  const crossing = useMemo(() => {
    for (const [i, q] of (r?.stages ?? []).entries()) for (const [n, p] of q.parts.entries()) if (p.over.length) {
      const o = p.over.reduce((a, b) => (b.distance > a.distance ? b : a));
      return { stage: i, area: counted[i][n], over: o };
    }
    return null;
  }, [r]);
  const shore = (q: DigSettings, i: number, n: number, e: number, c: Partial<DigEdge>): DigSettings => ({
    ...q, stages: q.stages.map((g, a) => (a !== i ? g : { ...g, areas: g.areas.map((d, b) => {
      if (b !== n) return d;
      const old = d.edges.find((x) => x.edge === e) ?? { ...EDGE, edge: e };
      return { ...d, edges: [...d.edges.filter((x) => x.edge !== e), { ...old, ...c }].sort((x, y) => x.edge - y.edge) };
    }) })),
  });
  const [saves, setSaves] = useState<number | null>(null);
  useEffect(() => {
    setSaves(null);
    if (!crossing || crossing.over.from === null || !r) return;
    let live = true;
    const tried = shore(sound, crossing.stage, counted[crossing.stage].indexOf(crossing.area), crossing.over.from, { shored: true });
    digJob<DigResult>({ do: "solve", settings: tried }).then((q) => live && setSaves(r.stages[crossing.stage].cut - q.stages[crossing.stage].cut), () => {});
    return () => void (live = false);
  }, [crossing]);

  // projedeki alanlar ilk açılışta ekrana sığdırılır; sonra eklenen, kullanıcının baktığı yeri değiştirmez
  useEffect(() => {
    const list = s.stages.flatMap((q) => q.areas.flatMap(cornersOf));
    if (!open || !list.length) return;
    // alttaki kesit yerini aldıktan sonra
    const timer = setTimeout(() => canvas.current?.frame([...list, ...s.parcel.ring]), 120);
    return () => clearTimeout(timer);
  }, []);
  /** Çizgilerden alan ve hat; köşe kotu çizgide varsa oradandır. */
  const take = (ids: readonly number[], stageAt = k) => act(async () => {
    const q = await digJob<{ areas: Partial<DigArea>[]; other: number }>({ do: "objects", ids });
    const list = s.stages[stageAt].areas;
    const same = (a: Partial<DigArea>, b: DigArea) => JSON.stringify((a.kind === "line" ? a.path : a.ring)?.map((p) => [p[0], p[1]])) === JSON.stringify(cornersOf(b));
    const fresh = q.areas.filter((a) => !list.some((b) => same(a, b)));
    const count = (line: boolean) => list.filter((a) => isRun(a) === line).length;
    const made = fresh.map((a, i): DigArea => {
      const line = a.kind === "line";
      const n = count(line) + fresh.slice(0, i).filter((b) => (b.kind === "line") === line).length + 1;
      return { ...AREA, gap: 0, slope: 1, ...a, level: null, path: (a.path ?? []).map(([x, y]) => [x, y, 0]), widths: line ? [3.5, 3.5] : null, width: line ? 7 : 0, name: t(line ? "digLineN" : "digAreaN", String(n)) };
    });
    setTool(null);
    setPage("");
    setAt(stageAt);
    if (made.length) setStage(stageAt, { areas: [...list, ...made] });
    setChosen(made.length ? list.length : list.findIndex((b) => q.areas.some((a) => same(a, b))));
    return q.other ? { kind: "done", title: t("c_dig"), text: t("digOther", String(q.other)) } : null;
  });

  /* hendek, çıktı ve ara alım alanları */
  const [trench, setTrench] = useState({ depth: 2, width: 1, slope: 0 });
  const [out, setOut] = useState({ step: 5, most: 0.05, layer: t("digStakeLayer") });
  const [interim, setInterim] = useState<{ project: Interim; applied: Interim | null } | null>(null);
  const [by, setBy] = useState(0.1);
  const [marked, setMarked] = useState<number[]>([]);

  const begin = (id: string, i?: number) => {
    onMessage(null);
    if (i !== undefined) setAt(i);
    if (id === "digBalance") return balance();
    if (id === "digSave") return save();
    const [to, wanted = null] = ACTS[id] ?? [""];
    setPage(to);
    setTool(wanted);
    setDraft(null);
    const index = i ?? k;
    const list = s.stages[index]?.areas ?? [];
    if (id === "digBackfill" && !s.stages.some((q) => q.backfill)) set({ stages: [...s.stages, stage(t("digBackfillName"), true)] });
    if ((to === "area" || to === "edges") && !list[chosen]) {
      // alan seçilmemişse alanı olan ilk aşamanın ilk alanı
      const own = list.length ? index : s.stages.findIndex((q) => q.areas.length);
      if (own >= 0) setAt(own), setChosen(0);
      else setPage(""), onMessage({ kind: "error", title: t("c_dig"), text: t("digNoArea") });
    }
    const ids = picked();
    if (id === "digTrench" && ids.length) return makeTrench();
    // seçili çizgi varken “Kazı ve şev” onu alır
    if (ids.length && (id === "digPick" || (id === "dig" && !list.length))) return setTool(null), take(ids, index);
    if (id === "digCorners" || id === "digSlope" || id === "digBench") {
      if (!list[chosen] && list.length) setChosen(0);
      if (!list.length) return setTool("pick");
      window.setTimeout(() => document.querySelector(id === "digCorners" ? ".digcorners" : ".slopeedit")?.scrollIntoView({ block: "start" }), 60);
    }
  };
  const balance = () => {
    const i = sound.stages.findIndex((q) => q.areas.some(fills));
    act(async () => {
      if (i < 0) return { kind: "error", title: t("c_digBalance"), text: t("error_dig_no_pad") };
      const { by } = await digJob<{ by: number }>({ do: "balance", settings: sound, stage: i });
      setStage(i, { areas: s.stages[i].areas.map((a) => (fills(a) ? { ...a, ...relevel(a, (z) => z + by) } : a)) });
      setAt(i);
      return { kind: "done", title: t("c_digBalance"), text: t("digBalanced", formatNumber(by, 3)) };
    });
  };
  const save = () => act(async () => {
    const name = fileName(path).replace(/\.[^.]*$/, "") || t("c_dig");
    const target = await pickPartPath("dig", name);
    if (!target) return null;
    await partSave(target, "dig", name, epsg, s);
    return { kind: "done", title: t("saved", fileName(target)), text: t("partSaved", name) };
  });
  const makeTrench = () => act(async () => {
    const ids = picked();
    if (!ids.length) return { kind: "error", title: t("c_digTrench"), text: t("digTrenchPick") };
    const q = await digJob<{ areas: Partial<DigArea>[]; unknown: number }>({ do: "trench", ids, ...trench, surface: s.surface });
    setStage(k, { areas: [...now!.areas, ...q.areas.map((a, i) => ({ ...AREA, gap: 0, ...a, name: t("digTrenchN", String(now!.areas.filter((o) => o.kind === "trench").length + i + 1)) }))] });
    setPage("");
    return q.unknown ? { kind: "done", title: t("c_digTrench"), text: t("digTrenchUnknown", String(q.unknown)) } : null;
  });

  const click = (q: { x: number; y: number }): boolean => {
    const p: P2 = [q.x, q.y];
    const reach = 8 * (canvas.current?.pixel() ?? 1);
    if (tool) return use(p, reach), true;
    // araç yokken tıklama alanı ya da hattı seçer
    const areas = now?.areas ?? [];
    const line = areas.findIndex((a) => isRun(a) && a.path.some((v, i) => i > 0 && gapTo(p, [a.path[i - 1][0], a.path[i - 1][1]], [v[0], v[1]]) <= reach));
    const hit = line >= 0 ? areas[line] : shapeAt(areas.filter(isFlat), p);
    if (!hit) return false;
    const i = areas.indexOf(hit);
    setChosen(i);
    const near = cornersOf(hit).findIndex((v) => Math.hypot(v[0] - p[0], v[1] - p[1]) <= reach);
    // alan değişince köşe seçimi silinir
    if (near >= 0) window.setTimeout(() => setCorner(near), 0);
    return true;
  };
  const use = (p: P2, reach: number) => {
    if (tool === "section") {
      if (!draft) return setDraft(p);
      setDraft(null), setTool(null);
      return set({ section: [draft, p] });
    }
    if (tool === "pick") return void editPick(p[0], p[1], reach, visible).then(async (id) => {
      // çizginin üstü değilse içine tıklanan kapalı çizgi
      const found = id ?? (await editAround(p[0], p[1]));
      if (found === null) return onMessage({ kind: "error", title: t("c_dig"), text: t("digNoLine") });
      take([found]);
    }, () => {});
    if (tool === "parcel" || tool === "step") {
      const shape = shapeAt(shapes, p);
      if (!shape) return onMessage({ kind: "error", title: t("c_dig"), text: t("digNoRing") });
      if (tool === "parcel") return setTool(null), set({ parcel: { name: label(shape.name), ring: shape.ring } });
      return area && setArea(chosen, { steps: [...area.steps, { ring: shape.ring, level: null }] }), setTool(null);
    }
    if (tool === "move") {
      if (draft) {
        const by: P2 = [p[0] - draft[0], p[1] - draft[1]];
        const move = (l: P2[]) => l.map(([x, y]): P2 => [x + by[0], y + by[1]]);
        if (area) setArea(chosen, { ring: move(area.ring), path: area.path.map(([x, y, z]) => [x + by[0], y + by[1], z]), steps: area.steps.map((q) => ({ ...q, ring: move(q.ring) })) });
        return setDraft(null), setTool(null);
      }
      const hit = shapeAt(now?.areas.filter(isFlat) ?? [], p);
      if (!hit) return;
      setChosen(now!.areas.indexOf(hit));
      return setDraft(p);
    }
    if (tool === "edge" && area && isFlat(area)) {
      const list = area.ring.map((a, i) => [gapTo(p, a, area.ring[(i + 1) % area.ring.length]), i]);
      return setEdge(list.reduce((a, b) => (b[0] < a[0] ? b : a))[1]);
    }
  };
  const what = (q: { x: number; y: number }) => {
    if (tool) return setTool(null), setDraft(null), "";
    const p: P2 = [q.x, q.y];
    const list = (now?.areas ?? []).flatMap((a, i) => (isFlat(a) ? a.ring.map((v, e) => ({ i, e, gap: gapTo(p, v, a.ring[(e + 1) % a.ring.length]) })) : []));
    const best = list.reduce<(typeof list)[number] | null>((a, b) => (!a || b.gap < a.gap ? b : a), null);
    if (best && best.gap <= 8 * (canvas.current?.pixel() ?? 1)) {
      setChosen(best.i);
      // alan değişince kenar seçimi silinir: seçim ondan sonra yazılır
      window.setTimeout(() => setEdge(best.e), 0);
      return "edge";
    }
    const hit = shapeAt(now?.areas.filter(isFlat) ?? [], p);
    if (hit) setChosen(now!.areas.indexOf(hit));
    return hit ? "area" : "none";
  };
  useImperativeHandle(ref, () => ({ act: begin, what, click, cursor: (p) => (tool === "section" || tool === "move") && setCursor(p && [p.x, p.y]) }));

  // seçilen kenar o alanındır
  useEffect(() => (setEdge(-1), setCorner(-1)), [chosen, k]);
  useEffect(() => {
    if (!open || !tool) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && !(e.target as HTMLElement).closest("input, select") && (setTool(null), setDraft(null));
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [open, tool]);

  const sketch = useMemo((): Sketch => {
    if (!open) return { shapes: [], marks: [] };
    const [cut, line, pad, blue, bad] = ["accent", "select", "road-edge", "fill-bright", "bad"].map(theme);
    const out: Sketch = { shapes: [], marks: [] };
    const note = (at: P2, text: string, color: string) => text.split("\n").forEach((label, i, all) => out.marks.push({ at, color, label, plain: true, down: 4 + 15 * (i - (all.length - 1) / 2) }));
    if (s.parcel.ring.length) out.shapes.push({ points: s.parcel.ring, closed: true, color: bad, width: 1.5, dashed: true });
    s.stages.forEach((q, i) => {
      if (i > k) return;
      q.areas.forEach((a, n) => {
        const p = partOf(i, n);
        const own = i === k;
        for (const l of p?.hatch ?? []) out.shapes.push({ points: l, color: cut, width: 0.7 });
        for (const l of p?.hatchFill ?? []) out.shapes.push({ points: l, color: blue, width: 0.7 });
        for (const l of p?.mouth ?? []) out.shapes.push({ points: l, color: own ? cut : pad, width: 1, dashed: a.kind === "platform" });
        if (isRun(a)) {
          if (p?.base.length) out.shapes.push({ points: p.base, closed: true, color: pad, width: 1.4 });
          return void out.shapes.push({ points: cornersOf(a), color: line, width: own && n === chosen ? 3 : 1.6 });
        }
        if (p?.base.length) out.shapes.push({ points: p.base, closed: true, color: line, width: own && n === chosen ? 3 : 1.4, fill: a.kind === "platform" ? undefined : `${cut}1f` });
        out.shapes.push({ points: a.ring, closed: true, color: a.kind === "platform" ? pad : theme("text"), width: a.kind === "platform" ? 1.6 : 0.9, dashed: a.kind !== "platform" });
        a.steps.forEach((v) => out.shapes.push({ points: v.ring, closed: true, color: line, width: 1, dashed: true }));
        for (const e of a.edges.filter((e) => e.shored)) out.shapes.push({ points: [a.ring[e.edge], a.ring[(e.edge + 1) % a.ring.length]], color: bad, width: 3 });
        const known = levelsOf(a).filter((z) => z !== null);
        const [low, high] = [Math.min(...known), Math.max(...known)];
        const z = !known.length ? t("digNoLevel") : high - low < 0.005 ? n2(low) : `${n2(low)} – ${n2(high)}`;
        if (a.kind === "platform") {
          const south = Math.min(...a.ring.map((q) => q[1]));
          return void out.marks.push({ at: [middle(a.ring)[0], south], color: !known.length ? bad : theme("text"), label: `${a.name} ${z}`, plain: true, down: -8 });
        }
        note(middle(a.ring), [a.name, z, ...(p ? [`${t("digDepth")} ${n2(p.depth[1])}`] : [])].join("\n"), !known.length ? bad : theme("text"));
      });
    });
    if (!page && area) {
      // seçilenin köşe numaraları ve kotları
      const z = levelsOf(area);
      const at = cornersOf(area);
      if (at.length <= 200) at.forEach((p, i) => out.marks.push({ at: p, color: i === corner ? theme("snap") : line, label: z[i] === null ? String(i + 1) : `${i + 1}: ${n2(z[i]!)}`, hot: i === corner }));
    }
    if (page === "edges" && area && isFlat(area)) area.ring.forEach((a, i) => {
      const b = area.ring[(i + 1) % area.ring.length];
      if (i === edge) out.shapes.push({ points: [a, b], color: theme("snap"), width: 4 });
      out.marks.push({ at: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], color: theme("snap"), label: String(i + 1), plain: true });
    });
    for (const q of r?.stages ?? []) for (const p of q.parts) for (const o of p.over) {
      out.marks.push({ at: [(o.ends[0][0] + o.ends[1][0]) / 2, (o.ends[0][1] + o.ends[1][1]) / 2], color: bad, label: t("digOverMark", n2(o.distance)) });
    }
    const ends = s.section ?? r?.section.ends;
    if (ends) {
      out.shapes.push({ points: ends, color: cut, width: 1.2, dashed: true });
      ends.forEach((p) => out.marks.push({ at: p, color: cut, label: "A", plain: true }));
    }
    if (tool === "section" && draft && cursor) out.shapes.push({ points: [draft, cursor], color: line, width: 1.2, dashed: true });
    if (tool === "move" && draft && cursor && area) out.shapes.push({ points: area.ring.map(([x, y]): P2 => [x + cursor[0] - draft[0], y + cursor[1] - draft[1]]), closed: true, color: line, width: 1.4, dashed: true });
    return out;
  }, [open, page, s, r, k, chosen, edge, corner, tool, draft, cursor]);
  useEffect(() => {
    canvas.current?.sketch(sketch, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [sketch]);

  /** en alçak – en yüksek proje kotu */
  const levelText = (a: DigArea, f: (v: number, d: number) => string) => {
    const l = levelsOf(a).filter((z) => z !== null);
    const [low, high] = [Math.min(...l), Math.max(...l)];
    return !l.length ? "–" : high - low < 0.005 ? f(low, 2) : `${f(low, 2)} – ${f(high, 2)}`;
  };
  /* kübaj cetveli */
  const head = [t("digArea"), t("digBottom"), t("digBaseArea"), t("digTopArea"), t("digDepth"), t("digCutM3"), t("digFillM3")];
  const rows = (f: (v: number, d: number) => string) => !r ? [] : s.stages.flatMap((q, i) => {
    const g = r.stages[i];
    return [
      [`${i + 1}. ${q.name}`, "", "", "", "", "", ""],
      ...q.areas.map((a, n) => {
        const p = partOf(i, n);
        return [a.name, levelText(a, f), ...(p ? [f(p.baseArea, 1), f(p.topArea, 1), `${f(p.depth[0], 2)} – ${f(p.depth[1], 2)}`, f(p.cut, 1), f(p.fill, 1)] : ["", "", "", "", ""])];
      }),
      ...(Math.abs(g.common) > 0.05 ? [[t("digCommonRow"), "", "", "", "", f(-g.common, 1), ""]] : []),
      ...(g.structure > 0 ? [[t("digStructure"), "", "", "", "", "", f(-g.structure, 1)]] : []),
      [t("digStageTotal", String(i + 1)), "", "", "", "", f(g.cut, 1), f(g.fill, 1)],
    ];
  });
  const total = r?.stages.reduce((a, q) => [a[0] + q.cut, a[1] + q.fill], [0, 0]) ?? [0, 0];
  const writeTable = () => act(async () => {
    const file = await pickOutput(path, t("digTableFile"), ["csv"]);
    if (!file) return null;
    await writeText(file, "\ufeff" + csv([head, ...rows((v, d) => formatSheet(v, d))]));
    return { kind: "done", title: t("saved", fileName(file)), text: t("surveyReportText") };
  });
  const sheet = () => ({ layer: t("digLayer"), lines: [`${t("spaceCut")} ${withUnit("volume", total[0], 1)}`, `${t("spaceFill")} ${withUnit("volume", total[1], 1)}`], table: [head, ...rows((v, d) => formatNumber(v, d))] });
  const drawPlan = () => act(async () => {
    await digJob({ do: "solve", settings: sound, draw: sheet() });
    await onDrawn();
    return { kind: "done", title: t("spaceDrawn"), text: t("spaceDrawnText", t("digLayer")) };
  });
  const pages = (what: "sections" | "plan") => act(async () => {
    const file = await pickPdfPath(path, t(what === "plan" ? "digPlanFile" : "digSectionFile"));
    if (!file) return null;
    const own = { ...PLOT_DEFAULTS, ...plot };
    const p = { ...own, title: own.title || t(what === "plan" ? "c_digPlan" : "c_digSheets"), date: own.date || today() };
    const q = await digJob<{ pages: number; sections?: number; scale?: number }>({ do: what, settings: sound, sheet: p, words: plotWords(system), path: file, ...(what === "plan" ? { draw: sheet() } : {}) });
    if (localStorage.getItem("ciktiyiAc") !== "0") await showOutput(file).catch(() => {});
    return { kind: "done", title: t("saved", fileName(file)), text: what === "plan" ? t("digPlanDone", n0(q.scale ?? 0)) : t("pitSetDone", q.sections ?? 0, q.pages) };
  });
  const stakes = (file: boolean) => act(async () => {
    const q = await digJob<{ points: { name: string; area: string; kind: string; at: [number, number, number] }[] }>({ do: "stakes", settings: sound, step: out.step, layer: file ? null : out.layer });
    if (!file) return await onDrawn(), { kind: "done", title: t("c_digStakes"), text: t("digStaked", n0(q.points.length), out.layer) };
    const to = await pickOutput(path, t("digStakeFile"), ["csv"]);
    if (!to) return null;
    await writeText(to, "\ufeff" + csv([[t("digPoint"), "Y", "X", "Z", t("digArea"), t("ruleKind")], ...q.points.map((p) => [p.name, ...p.at.map((v) => formatSheet(v, 3)), p.area, t(p.kind === "ust" ? "digTopCorner" : "digBaseCorner")])]));
    return { kind: "done", title: t("saved", fileName(to)), text: t("digPoints", n0(q.points.length)) };
  });
  const mesh = (file: boolean) => act(async () => {
    const to = file ? await pickSavePath(path, "-kazi") : null;
    if (file && !to) return null;
    const q = await digJob<{ before: number; after: number; deviation: number; cut: number; fill: number }>({ do: "mesh", settings: sound, stage: s.stages.length - 1, most: out.most, path: to, layer: t("digMeshLayer") });
    if (!to) await onDrawn();
    return { kind: "done", title: to ? t("saved", fileName(to)) : t("c_digMesh"), text: t("digMeshDone", n0(q.before), n0(q.after), formatNumber(q.deviation, 3)) };
  });
  const compare = () => act(async () => {
    setInterim(await digJob({ do: "interim", settings: { ...sound }, stage: k }));
    return null;
  });

  const problems = useMemo(() => {
    const out: { kind: "bad" | "care"; text: string; stage: number; area: number }[] = [];
    s.stages.forEach((q, i) => q.areas.forEach((a, n) => {
      const p = partOf(i, n);
      const put = (kind: "bad" | "care", text: string) => out.push({ kind, text, stage: i, area: n });
      if (!counted[i].includes(n)) put("bad", t("digMissing", a.name));
      if (q.areas.some((o, m) => m < n && isFlat(o) && isFlat(a) && JSON.stringify(o.ring) === JSON.stringify(a.ring))) put("care", t("digTwice", a.name));
      if (p?.clipped) put("care", t("digClipped", a.name));
      for (const [e, d] of p?.steep ?? []) put("care", t("digSteep", a.name, facing(edgeWay(a.ring, e)), n2(d)));
      for (const o of p?.over ?? []) put("bad", o.from === null ? t("digOver", a.name, n2(o.distance)) : t("digOverEdge", a.name, facing(edgeWay(a.ring, o.from)), n2(o.distance)));
    }));
    return out;
  }, [s, r]);

  if (!open) return null;
  const num = (label: MessageKey, key: "level" | "lean" | "gap" | "slope" | "fillSlope" | "benchHeight" | "benchWidth" | "drain" | "fall" | "width", min: number, max: number, empty = false) =>
    <Num key={key} label={t(label)} value={area![key]} min={min} max={max} {...(empty ? { hint: "" } : {})} onChange={(v) => (v !== null || empty) && setArea(chosen, { [key]: v })} />;
  const every = (keys: (keyof DigArea)[]) => now && area && setStage(k, { areas: now.areas.map((a) => (a.kind === area.kind ? { ...a, ...Object.fromEntries(keys.map((q) => [q, area[q]])) } : a)) });
  const roadNames = roads.map((q) => [String(q.id), q.name || t("roadUnnamed", String(q.id + 1))] as const);
  const surfaceNames = (none: string) => [["", none], ...surfaces.map((q) => [String(q.id), q.name] as const)] as const;
  const title = page ? t(({ area: "digAreaPage", edges: "c_digEdge", rules: "c_digRules", raise: "c_digRaise", road: "c_digRoad", trench: "c_digTrench", stages: "c_digStages", interim: "c_digInterim", soils: "c_digSoils", check: "c_digCheck", table: "digTablePage", output: "groupOutput" } as Record<Page, MessageKey>)[page]) : s.stages.length > 1 ? now!.name : t("tabDig");
  const pickList = (
    <Choice label={t("digArea")} value={String(chosen)} options={[...(area ? [] : [["-1", "–"] as const]), ...(now?.areas ?? []).map((a, i) => [String(i), a.name] as const)]} onChange={(v) => setChosen(Number(v))} />
  );
  const stageTabs = s.stages.length > 1 && (
    <div className="seg stagetabs" role="tablist" aria-label={t("c_digStages")}>
      {s.stages.map((q, i) => <button key={i} role="tab" aria-selected={i === k} onClick={() => (setAt(i), setChosen(-1))}>{i + 1}. {q.name}</button>)}
    </div>
  );
  const box = (kind: "bad" | "care", title: string, text: ReactNode, buttons?: ReactNode) => <div className={`callbox ${kind}`} role="alert"><b>{title}</b><p>{text}</p>{buttons && <div className="tools">{buttons}</div>}</div>;

  const count = picks >= 0 ? picked().length : 0;
  /** Seçilen alanın ya da hattın köşe kotları ve şevi. */
  const editor = (a: DigArea) => {
    const run = isRun(a);
    const put = (c: Partial<DigArea>) => setArea(chosen, c);
    const p = partOf(k, chosen);
    const [deep, high] = [Math.max(0, p?.depth[1] ?? 0), Math.max(0, -(p?.depth[0] ?? 0))];
    const fill = fills(a);
    const apart = !!(a.right.cut || a.right.fill);
    const [left, right] = a.widths ?? [a.width / 2, a.width / 2];
    return (
      <section className="digedit" aria-label={a.name}>
        <Text label={t("ruleName")} value={a.name} onChange={(name) => put({ name })} />
        {run && <div className="pair"><Num label={t("digLeft_width")} value={left} min={0} max={500} onChange={(v) => v !== null && put({ widths: [v, right], width: v + right })} /><Num label={t("digRight_width")} value={right} min={0} max={500} onChange={(v) => v !== null && put({ widths: [left, v], width: left + v })} /></div>}
        <Check label={t("digFillToo")} value={fill} onChange={(on) => put({ kind: run ? (on ? "line" : "trench") : on ? "platform" : "foundation" })} />
        <Corners area={a} surface={s.surface} revision={revision} corner={corner} onCorner={(i) => (setCorner(i), canvas.current?.reveal(cornersOf(a)[i]))} onChange={put} />
        <SlopeEditor title={t(apart ? "digCutLeft" : "digCutSlope")} cut shape={shapeOf(a, true)} height={deep} onChange={(v) => put(withShape(true, v))} />
        {fill && <SlopeEditor title={t(apart ? "digFillLeft" : "digFillSlope")} cut={false} shape={shapeOf(a, false)} height={high} onChange={(v) => put(withShape(false, v))} />}
        {run && <Check label={t("digRightApart")} value={apart} onChange={(on) => put({ right: on ? { cut: shapeOf(a, true), fill: shapeOf(a, false) } : { cut: null, fill: null } })} />}
        {apart && <SlopeEditor title={t("digCutRight")} cut shape={a.right.cut ?? shapeOf(a, true)} height={deep} onChange={(cut) => put({ right: { ...a.right, cut } })} />}
        {apart && fill && <SlopeEditor title={t("digFillRight")} cut={false} shape={a.right.fill ?? shapeOf(a, false)} height={high} onChange={(v) => put({ right: { ...a.right, fill: v } })} />}
        {p && <dl className="stagesum">
          <div><dt>{t("digBaseArea")}</dt><dd>{withUnit("area", p.baseArea, 1)}</dd></div>
          {p.slopes[0] > 0.05 && <div><dt>{t("digCutSlopeArea")}</dt><dd>{withUnit("area", p.slopes[0], 1)}</dd></div>}
          {p.slopes[1] > 0.05 && <div><dt>{t("digFillSlopeArea")}</dt><dd>{withUnit("area", p.slopes[1], 1)}</dd></div>}
        </dl>}
        <div className="tools">
          {!run && <button onClick={() => (setPage("edges"), setTool("edge"))}>{t("c_digEdge")}</button>}
          <button onClick={() => setPage("area")}>{t("digMore")}</button>
          <button onClick={() => (setStage(k, { areas: now!.areas.filter((_, i) => i !== chosen) }), setChosen(-1))}>{t("digDropArea")}</button>
        </div>
      </section>
    );
  };
  const body: Record<Page, () => ReactNode> = {
    "": () => (
      <>
        {stageTabs}
        {!now?.backfill && <div className="tools take">
          <button className={count ? "primary" : undefined} disabled={!count || busy} onClick={() => take(picked())}>{count ? t("digTakePicked", String(count)) : t("digTakeNone")}</button>
          <button aria-pressed={tool === "pick"} onClick={() => setTool(tool === "pick" ? null : "pick")}>{t("digPickShow")}</button>
          <button onClick={onDraw}>{t("digDrawLine")}</button>
        </div>}
        {now && !now.areas.length && !now.roads.length && !now.backfill && <p className="hint">{t("digEmpty")}</p>}
        {now && (now.areas.length > 0 || now.roads.length > 0 || now.backfill) && (
          <div className="grid">
            <table className="digareas list">
              <thead><tr><th>{t("digAreaOrLine")}</th><th>{t("digDepth")}</th><th>{t("digCutM3")}</th><th>{t("digFillM3")}</th></tr></thead>
              <tbody>
                {now.areas.map((a, i) => {
                  const p = partOf(k, i);
                  return (
                    <tr key={i} className={["pick", i === chosen && "sel"].filter(Boolean).join(" ")} aria-selected={i === chosen} onClick={() => setChosen(i)}>
                      <td>{a.name}</td><td>{p ? n2(p.depth[1]) : "–"}</td><td>{p ? n0(p.cut) : counted[k].includes(i) ? "–" : t("digNoLevel")}</td><td>{p ? n0(p.fill) : "–"}</td>
                    </tr>
                  );
                })}
                {now.roads.map((q, i) => <tr key={`y${i}`} className="pick" onClick={() => setPage("road")}><td>{t("digRoadRow", roadNames.find((n) => n[0] === String(q.road))?.[1] ?? "")}</td><td>–</td><td>–</td><td>–</td></tr>)}
                {r && Math.abs(r.stages[k].common) > 0.05 && <tr className="muted" data-row="common"><td colSpan={2}>{t("digCommonRow")}</td><td>{n0(-r.stages[k].common)}</td><td /></tr>}
                {r && now.backfill && <tr className="muted"><td colSpan={3}>{t("digStructure")}</td><td>{n0(r.stages[k].structure)}</td></tr>}
              </tbody>
            </table>
          </div>
        )}
        {r && <dl className="stagesum">
          {s.stages.length < 2 ? <>
            <div><dt>{t("spaceCut")}</dt><dd>{m3(total[0])}</dd></div><div><dt>{t("spaceFill")}</dt><dd>{m3(total[1])}</dd></div>
          </> : r.stages.flatMap((q, i) => [
            ...(q.cut > 0.05 || (!s.stages[i].backfill && !(q.fill > 0.05)) ? [<div key={`c${i}`}><dt>{i + 1}. {t("digStageCut", s.stages[i].name)}</dt><dd>{m3(q.cut)}</dd></div>] : []),
            ...(q.fill > 0.05 ? [<div key={`f${i}`}><dt>{i + 1}. {s.stages[i].backfill ? s.stages[i].name : t("digStageFill", s.stages[i].name)}</dt><dd>{m3(q.fill)}</dd></div>] : []),
          ])}
          <div><dt>{t(total[0] >= total[1] ? "digLeaves" : "digNeeds")}</dt><dd>{m3(Math.abs(total[0] - total[1]))}</dd></div>
        </dl>}
        {!ground && box("bad", t("digNoGround"), t("digNoGroundText"), <button className="primary" onClick={onTerrain}>{t("terrain")}</button>)}
        {fault && some && box("bad", t("digFault"), fault)}
        {crossing && (() => {
          const a = s.stages[crossing.stage].areas[crossing.area];
          const { from, distance } = crossing.over;
          return box("bad", from === null ? t("digOverTitle", a.name) : t("digOverEdgeTitle", a.name, facing(edgeWay(a.ring, from))), <>{t("digOverText", n2(distance))}{saves !== null && saves > 0.5 ? ` ${t("digShoreSaves", m3(saves))}` : ""}</>,
            from !== null && <button className="primary" onClick={() => onChange(shore(s, crossing.stage, crossing.area, from, { shored: true }))}>{t("digMakeShored")}</button>);
        })()}
        {problems.filter((p) => !p.text || p.kind === "care" || !crossing).slice(0, 3).map((p, i) => <p key={i} className="warn">{p.text}</p>)}
        {area && editor(area)}
        {some && <div className="tools">
          <button disabled={!r || busy} onClick={drawPlan}>{t("spaceDraw")}</button><button disabled={!r || busy} onClick={() => mesh(false)}>{t("digAsSurface")}</button>
          <button onClick={() => setPage("table")}>{t("digTablePage")}</button><button aria-pressed={tool === "section"} onClick={() => setTool(tool === "section" ? null : "section")}>{t("c_digSection")}</button>
        </div>}
      </>
    ),
    area: () => area ? (
      <>
        {pickList}
        <Text label={t("ruleName")} value={area.name} onChange={(name) => setArea(chosen, { name })} />
        <div className="pair">{num("digLean", "lean", 0, 5)}{area.kind !== "platform" && num("digGap", "gap", 0, 20)}</div>
        {/* tek kotlu platformun yağmur suyu eğimi */}
        {area.kind === "platform" && area.levels.every((z) => z === null) && <div className="pair">{num("digDrain", "drain", 0, 20)}{num("digFall", "fall", 0, 360)}</div>}
        {area.kind === "foundation" && <>
          <h3>{t("c_digStep")}</h3>
          {area.steps.map((q, i) => (
            <fieldset key={i} className="partrow">
              <legend>{i + 1}</legend>
              <Num label={t("digBottom")} value={q.level} min={-1000} max={9000} hint="" onChange={(level) => setArea(chosen, { steps: area.steps.map((v, n) => (n === i ? { ...v, level } : v)) })} />
              <button aria-label={t("digStepDrop", String(i + 1))} onClick={() => setArea(chosen, { steps: area.steps.filter((_, n) => n !== i) })}>×</button>
            </fieldset>
          ))}
          <div className="tools"><button aria-pressed={tool === "step"} onClick={() => setTool(tool === "step" ? null : "step")}>{t("digStepAdd")}</button></div>
          {tool === "step" && <p className="hint">{t("digStepHint")}</p>}
        </>}
        <div className="tools">
          <button onClick={() => every(["lean", "gap", "slope", "fillSlope", "benchHeight", "benchWidth", "cutShape", "fillShape", "right", "widths", "width"])}>{t("digSameAll")}</button>
          {isFlat(area) && <button onClick={() => (setPage("edges"), setTool("edge"))}>{t("c_digEdge")}</button>}
          <button aria-pressed={tool === "move"} onClick={() => setTool(tool === "move" ? null : "move")}>{t("c_digMove")}</button>
        </div>
        {partOf(k, chosen) && (() => {
          const p = partOf(k, chosen)!;
          return <dl className="stagesum">
            <div><dt>{t("digBaseArea")}</dt><dd>{withUnit("area", p.baseArea, 1)}</dd></div><div><dt>{t("digTopArea")}</dt><dd>{withUnit("area", p.topArea, 1)}</dd></div>
            <div><dt>{t("digDepth")}</dt><dd>{n2(p.depth[0])} – {n2(p.depth[1])} m</dd></div><div><dt>{t("spaceCut")}</dt><dd>{withUnit("volume", p.cut, 1)}</dd></div>{p.fill > 0.05 && <div><dt>{t("spaceFill")}</dt><dd>{withUnit("volume", p.fill, 1)}</dd></div>}
          </dl>;
        })()}
      </>
    ) : <p className="hint">{t("digNoArea")}</p>,
    edges: () => {
      if (!area || !isFlat(area)) return <>{pickList}<p className="hint">{t("digNoArea")}</p></>;
      const own = (i: number) => area.edges.find((e) => e.edge === i);
      const part = partOf(k, chosen);
      const change = (i: number, c: Partial<DigEdge>) => onChange(shore(s, k, chosen, i, c));
      const kind = (e?: DigEdge) => (e?.shored ? "shored" : e?.vertical ? "vertical" : e && (e.slope !== null || e.benchHeight !== null || e.benchWidth !== null) ? "own" : "same");
      const e = edge >= 0 && edge < area.ring.length ? (own(edge) ?? { ...EDGE, edge }) : null;
      return (
        <>
          {pickList}
          <p className="hint">{t("digEdgeHint")}</p>
          <Table head={["", t("digFacing"), t("digLength"), t("digEdgeKind")]} onPick={setEdge} warn={(i) => i === edge} rows={area.ring.map((a, i) => {
            const b = area.ring[(i + 1) % area.ring.length];
            const q = own(i);
            return [String(i + 1), facing(edgeWay(area.ring, i)), n2(Math.hypot(b[0] - a[0], b[1] - a[1])), kind(q) === "own" ? `${formatExact(q!.slope ?? area.slope)} : 1` : t(`digEdge_${kind(q)}` as MessageKey)];
          })} />
          {e && (
            <section className="digedge" aria-label={t("digEdgeN", String(edge + 1))}>
              <h3>{t("digEdgeN", String(edge + 1))} · {facing(edgeWay(area.ring, edge))}</h3>
              <Choice label={t("digEdgeKind")} value={kind(own(edge)) as string} options={(["same", "own", "shored", "vertical"] as const).map((q) => [q, t(`digEdge_${q}`)] as const)} onChange={(v) =>
                v === "same" ? setArea(chosen, { edges: area.edges.filter((q) => q.edge !== edge) }) : change(edge, { shored: v === "shored", vertical: v === "vertical", slope: v === "own" ? (e.slope ?? area.slope) : null })} />
              {kind(own(edge)) === "own" && <>
                <Num label={t("digSlopeRatio")} value={e.slope} min={0} max={20} hint={formatExact(area.slope)} onChange={(slope) => change(edge, { slope })} />
                <div className="pair"><Num label={t("ruleBench")} value={e.benchHeight} min={0} max={100} hint={formatExact(area.benchHeight)} onChange={(benchHeight) => change(edge, { benchHeight })} /><Num label={t("ruleBenchWidth")} value={e.benchWidth} min={0} max={100} hint={formatExact(area.benchWidth)} onChange={(benchWidth) => change(edge, { benchWidth })} /></div>
              </>}
              {part?.shored.filter((q) => q[0] === edge).map(([, l, m]) => <p key="i" className="hint">{t("digShoredSize", n2(l), formatNumber(m, 1))}</p>)}
              <button disabled={area.ramps.some((q) => q.edge === edge)} onClick={() => setArea(chosen, { ramps: [...area.ramps, { edge, at: 0.5, width: 4, grade: 12, turn: 0 }] })}>{t("digRampAdd")}</button>
            </section>
          )}
          {area.ramps.length > 0 && <h3>{t("c_digRamp")}</h3>}
          {area.ramps.map((q, i) => {
            const edit = (c: Partial<typeof q>) => setArea(chosen, { ramps: area.ramps.map((v, n) => (n === i ? { ...v, ...c } : v)) });
            return (
              <fieldset key={i} className="partrow">
                <legend>{t("digEdgeN", String(q.edge + 1))}</legend>
                <div className="pair"><Num label={t("digWidth")} value={q.width} min={0.5} max={50} onChange={(width) => width !== null && edit({ width })} /><Num label={t("digGrade")} value={q.grade} min={1} max={60} onChange={(grade) => grade !== null && edit({ grade })} /></div>
                <div className="pair"><Num label={t("digRampAt")} value={q.at * 100} min={0} max={100} onChange={(v) => v !== null && edit({ at: v / 100 })} /><Num label={t("digTurn")} value={q.turn} min={-80} max={80} onChange={(turn) => turn !== null && edit({ turn })} /></div>
                <button aria-label={t("digRampDrop")} onClick={() => setArea(chosen, { ramps: area.ramps.filter((_, n) => n !== i) })}>×</button>
              </fieldset>
            );
          })}
        </>
      );
    },
    rules: () => {
      const rules = area?.rules ?? now?.areas.find((a) => a.rules.length)?.rules ?? [];
      const put = (rules: DigArea["rules"], strata = s.strata) => set({ strata, stages: s.stages.map((q, i) => (i === k ? { ...q, areas: q.areas.map((a, n) => (area && n !== chosen ? a : { ...a, rules })) } : q)) });
      return <>
        {pickList}
        <p className="hint">{t(area ? "digRulesOne" : "digRulesAll")}</p>
        {now?.areas.length ? <><RulePresets rules={rules} strata={s.strata} onPick={put} /><RuleEditor rules={rules} strata={s.strata} stations={null} onChange={(q) => put(q)} /></> : <p className="hint">{t("digNoArea")}</p>}
        <StrataEditor strata={s.strata} surfaces={surfaces} onChange={(strata) => set({ strata })} />
      </>;
    },
    raise: () => {
      const list = now?.areas ?? [];
      const on = marked.filter((i) => i < list.length && counted[k].includes(i));
      const change = (f: (z: number) => number) => setStage(k, { areas: list.map((a, i) => (on.includes(i) ? { ...a, ...relevel(a, f) } : a)) });
      return <>
        {stageTabs}
        <Table head={["", t("digArea"), t("digBottom")]} rows={list.map((a, i) => [
          <input key="c" type="checkbox" aria-label={a.name} checked={marked.includes(i)} onChange={(e) => setMarked(e.target.checked ? [...marked, i] : marked.filter((q) => q !== i))} />, a.name,
          levelText(a, formatNumber),
        ])} />
        <div className="tools"><button onClick={() => setMarked(on.length === list.length ? [] : list.map((_, i) => i))}>{t("digAll")}</button></div>
        <Num label={t("digBy")} value={by} min={-100} max={9000} onChange={(v) => v !== null && setBy(v)} />
        <div className="applyrow"><button className="primary" disabled={!on.length} onClick={() => change((z) => z + by)}>{t("digRaiseBy")}</button><button disabled={!on.length} onClick={() => change(() => by)}>{t("digRaiseTo")}</button></div>
      </>;
    },
    road: () => <>
      {stageTabs}
      <p className="hint">{t("digRoadHint")}</p>
      {!roads.length && <p className="warn">{t("error_road_none")}</p>}
      {now?.roads.map((q, i) => {
        const edit = (c: Partial<RoadBench>) => setStage(k, { roads: now.roads.map((v, n) => (n === i ? { ...v, ...c } : v)) });
        return (
          <fieldset key={i} className="partrow">
            <legend>{i + 1}</legend>
            <Choice label={t("roadName")} value={String(q.road ?? "")} options={[...(roadNames.some((n) => n[0] === String(q.road)) ? [] : [[String(q.road ?? ""), "–"] as const]), ...roadNames]} onChange={(v) => edit({ road: Number(v) })} />
            <div className="pair"><Num label={t("ruleFrom")} value={q.from} hint={t("roadBegin")} onChange={(from) => edit({ from })} /><Num label={t("ruleTo")} value={q.to} hint={t("roadEnd")} onChange={(to) => edit({ to })} /></div>
            <div className="pair"><Num label={t("digWidth")} value={q.width} min={0.5} max={200} hint={t("digFromSection")} onChange={(width) => edit({ width })} /><Num label={t("digPavement")} value={q.depth} min={0} max={5} hint={t("digFromSection")} onChange={(depth) => edit({ depth })} /></div>
            <div className="pair"><Num label={t("digSlopeRatio")} value={q.cut} min={0} max={20} onChange={(v) => v !== null && edit({ cut: v })} /><Num label={t("digFillRatio")} value={q.fill} min={0} max={20} onChange={(v) => v !== null && edit({ fill: v })} /></div>
            <button aria-label={t("digRoadDrop", String(i + 1))} onClick={() => setStage(k, { roads: now.roads.filter((_, n) => n !== i) })}>×</button>
          </fieldset>
        );
      })}
      <div className="tools"><button disabled={!roads.length || !now} onClick={() => setStage(k, { roads: [...now!.roads, { ...BENCH, road: roads[0].id }] })}>{t("digRoadAdd")}</button></div>
    </>,
    trench: () => <>
      {stageTabs}
      <p className="hint">{t("digTrenchHint")}</p>
      <div className="pair"><Num label={t("digWidth")} value={trench.width} min={0.05} max={100} onChange={(v) => v !== null && setTrench({ ...trench, width: v })} /><Num label={t("digDepthM")} value={trench.depth} min={0} max={100} onChange={(v) => v !== null && setTrench({ ...trench, depth: v })} /></div>
      <Num label={t("digSlopeRatio")} value={trench.slope} min={0} max={20} onChange={(v) => v !== null && setTrench({ ...trench, slope: v })} />
      <div className="applyrow"><button className="primary" disabled={busy || !now} onClick={makeTrench}>{t("digTrenchMake")}</button></div>
    </>,
    stages: () => <>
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
    </>,
    interim: () => <>
      {stageTabs}
      <p className="hint">{t("digInterimHint")}</p>
      <Choice label={t("digMeasured")} value={String(s.measured ?? "")} options={surfaceNames("–")} onChange={(v) => (setInterim(null), set({ measured: v ? Number(v) : null }))} />
      <Choice label={t("digApplied")} value={String(s.applied ?? "")} options={surfaceNames(t("digAppliedNone"))} onChange={(v) => (setInterim(null), set({ applied: v ? Number(v) : null }))} />
      <div className="applyrow"><button className="primary" disabled={busy || s.measured === null || !some} onClick={compare}>{t("digInterimRun")}</button></div>
      {interim && <>
        <Table head={["", t("digDone"), t("digLeft"), t("digTooMuch")]} rows={(["project", "applied"] as const).flatMap((q) => {
          const v = interim[q];
          return v ? [[t(q === "project" ? "digByProject" : "digByApplied"), "", "", ""], [t("digCutM3"), n0(v.cutDone), n0(v.cutLeft), n0(v.cutOver)], [t("digFillM3"), n0(v.fillDone), n0(v.fillLeft), n0(v.fillOver)]] : [];
        })} />
        {interim.project.unknown > 0.5 && <p className="warn">{t("digUnmeasured", withUnit("area", interim.project.unknown, 0))}</p>}
      </>}
    </>,
    soils: () => <>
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
      <div className="tools"><button aria-pressed={tool === "parcel"} onClick={() => setTool(tool === "parcel" ? null : "parcel")}>{t("c_digParcel")}</button>{s.parcel.ring.length > 0 && <button onClick={() => set({ parcel: NONE })}>{t("digParcelDrop")}</button>}</div>
    </>,
    check: () => <>
      {problems.length === 0 ? <p className="good">{t(r ? "digNoProblem" : "digEmpty")}</p> : (
        <ul className="roadissues">{problems.map((p, i) => <li key={i} className={p.kind}><button className="link" onClick={() => {
          setAt(p.stage), setChosen(p.area);
          const a = s.stages[p.stage].areas[p.area];
          if (a.ring.length) canvas.current?.reveal(middle(a.ring));
        }}>{p.text}</button></li>)}</ul>
      )}
      <div className="tools"><button aria-pressed={tool === "parcel"} onClick={() => setTool(tool === "parcel" ? null : "parcel")}>{t("c_digParcel")}</button></div>
      <p className="hint">{t("digShoreNote")}</p>
    </>,
    table: () => <>
      <Table head={head} rows={rows((v, d) => formatNumber(v, d))} />
      <div className="tools"><button disabled={!r || busy} onClick={writeTable}>CSV</button><button disabled={!r || busy} onClick={drawPlan}>{t("spaceDraw")}</button></div>
    </>,
    output: () => <>
      <h3>{t("sheets")}</h3>
      <Num label={t("digInterval")} value={s.interval} min={0.5} max={1000} onChange={(v) => v !== null && set({ interval: v })} />
      <div className="tools"><button disabled={!r || busy} onClick={() => pages("sections")}>{t("c_digSheets")}</button><button disabled={!r || busy} onClick={() => pages("plan")}>{t("c_digPlan")}</button></div>
      <h3>{t("c_digStakes")}</h3>
      <Num label={t("digStakeStep")} value={out.step} min={0} max={1000} onChange={(v) => v !== null && setOut({ ...out, step: v })} />
      <Text label={t("ruleLayer")} value={out.layer} onChange={(layer) => setOut({ ...out, layer })} />
      <div className="tools"><button disabled={!r || busy} onClick={() => stakes(false)}>{t("digToDrawing")}</button><button disabled={!r || busy} onClick={() => stakes(true)}>CSV</button></div>
      <h3>{t("c_digMesh")}</h3>
      <Num label={t("digMost")} value={out.most} min={0.001} max={5} onChange={(v) => v !== null && setOut({ ...out, most: v })} />
      <div className="tools"><button disabled={!r || busy} onClick={() => mesh(false)}>{t("digToDrawing")}</button><button disabled={!r || busy} onClick={() => mesh(true)}>{t("digToFile")}</button></div>
      <h3>{t("c_digSave")}</h3>
      <div className="tools"><button disabled={busy} onClick={save}>{t("c_digSave")}</button></div>
    </>,
  };

  const hint = tool && ({ pick: "digToolPick", parcel: "digToolParcel", step: "digStepHint", edge: "digEdgeHint", section: "digToolSection", move: "digToolMove" } as const)[tool];
  return (
    <>
      <aside className="terrain dig" aria-label={t("c_dig")}>
        <PanelHead title={title} onClose={() => (page ? (setPage(""), setTool(null)) : onClose())} />
        <div className="panelpage" data-page={page || "main"} aria-busy={solving}>
          {hint && page !== "edges" && tool !== "step" && <p className="hint" role="status">{t(hint)}</p>}
          {body[page]()}
        </div>
      </aside>
      {dock && createPortal(r ? <DigChart r={r} s={s} upto={k} /> : <p className="hint">{t("digNoResult")}</p>, dock)}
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
