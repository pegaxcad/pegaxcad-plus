import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import type { Drawing } from "../drawing/wire";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, landxmlRoutes, pickLandXml, pickSavePath, roadStakes, savedMessage, terrainAt, terrainChoices, terrainCross, terrainOverlay, terrainPick, terrainRoad, terrainSave, terrainSections,
  terrainInterrupt, terrainUpdate, type Choice, type Edit, type EditTool, type Message, type Pick, type Road, type Route, type Section, type Shade, type Source, type TerrainReport, type TerrainSettings,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { EMPTY_ROAD, kmAt, movePvi, plainPi, pvisOf, RoadPanel, roadForm, roadSettings, Routes, stationsOf, withRoute, type RoadForm } from "./RoadPanel";
import { area as signedArea } from "./draft";
import type { TerrainBrief } from "./Explorer";
import { hex, PanelHead } from "./form";
import { RoadView } from "./RoadView";
import { SectionChart, valueAt, type ChartHandle } from "./SectionChart";
import { settings as chosen } from "./settings";
import { withUnit } from "./units";

type Point = { x: number; y: number };
export interface TerrainHandle {
  cursor(p: Point | null): void;
  click(p: Point): void;
  /** Sağ tık: süren çizimi bitirir ya da aracı bırakır. */
  finish(): void;
  /** Kazı ve dolgunun sınırı. */
  boundary(p: [number, number][]): void;
  show(tab: "surface" | "road"): void;
  /** Kesit hattı; 3B görünümdeki kesit düzlemi de budur. */
  section(path: [number, number][]): void;
  /** planda kesit hattı çizdirir */
  cut(): void;
  tab(): "surface" | "road";
}

/** Kesit hattı; `along`, hattın bu haliyle bulunan boy kesittir. */
export interface SectionLine { path: readonly (readonly [number, number])[]; along: Section | null }

interface Props {
  ref: Ref<TerrainHandle>;
  open: boolean;
  onClose(): void;
  /** imlecin altındaki zemin kotu */
  onHeight(z: number | null): void;
  /** sonuçların proje gezginindeki özeti */
  onBrief(b: TerrainBrief): void;
  /** tıklama ve tuşlar çizim panelinin */
  passive: boolean;
  /** bir araç seçildi: tıklamalar bu panele gelmeli */
  onArm(): void;
  /** kesit hattı ve boyunca kotlar değişti */
  onSection(s: SectionLine | null): void;
  /** kesit penceresinde gezen imlecin yeri ve zemindeki kotu */
  onSpot(p: [number, number, number] | null): void;
  /** çizimin düzenleme numarası; değişince yüzey kaynakları yenilenir */
  revision: number;
  /** donuk katmanlar: değişince panel kapalıyken de yeniden hesaplanır */
  frozen: string;
  /** açık çizim (kaydetme önerisi için) */
  path: string;
  canvas: RefObject<CanvasHandle | null>;
  /** kesit grafiklerinin yeri */
  dock: HTMLElement | null;
  onMessage(m: Message): void;
  onOverlay(d: Drawing): void;
  /** hesap bitti: üç boyutlu görünüm yenilensin */
  onUpdate(): void;
  /** ekrandaki sonuçlar eski ayarın ya da eski çizimin: hesap uzadı */
  onOutdated(on: boolean): void;
  /** tam ekran yol ekranı açık */
  roadView: boolean;
  onRoadView(open: boolean): void;
  /** yolun en kesit paftaları */
  onSheets(): void;
  onDrawn(): Promise<void>;
  /** proje ya da çizim: çıktıların adı */
  file: string;
  /** projeden gelen çalışma */
  initial: TerrainSettings | null;
  /** Çalışma değişti: ayarların JSON'u; dokunulmamışsa boş, alanlardan biri geçersizse null. */
  onWork(settings: string | null): void;
}

/** Sayı alanlarının yazılı hali; geçerli olunca ayara geçer. */
interface Form {
  ground: string;
  breaklines: boolean;
  maxEdge: string;
  interval: string;
  /** "", "level" ya da kaynak */
  reference: string;
  level: string;
  boundary: [number, number][];
  showTriangles: boolean;
  shade: Shade;
  quality: boolean;
  edits: Edit[];
  section: [number, number][];
  station: string;
  half: string;
  road: RoadForm;
}
const EMPTY: Form = {
  ground: "", breaklines: true, maxEdge: "", interval: "", reference: "", level: "", boundary: [], showTriangles: false, shade: "none", quality: false,
  edits: [], section: [], station: "", half: "20", road: EMPTY_ROAD,
};

const NONE: Source = { kind: "none" };
const parseSource = (s: string): Source => (s ? JSON.parse(s) : NONE);

const sameSource = (a: Source, b: Source) => JSON.stringify(a) === JSON.stringify(b);

const positive = (v: number | null) => v === null || v > 0;
const finite = (v: number | null) => v === null || Number.isFinite(v);

/** Alanlardan biri geçersizse null. */
function settingsOf(f: Form): TerrainSettings | null {
  const [maxEdge, interval, level, station, half] = [f.maxEdge, f.interval, f.level, f.station, f.half].map(parseNumber);
  if (!positive(maxEdge) || !positive(interval) || !finite(level) || !finite(station) || !positive(half)) return null;
  const road = roadSettings(f.road);
  if (road === undefined) return null;
  return {
    ground: parseSource(f.ground),
    breaklines: f.breaklines,
    maxEdge: maxEdge ?? 0,
    interval,
    reference:
      f.reference === "level" ? (level === null ? { kind: "none" } : { kind: "level", z: level })
      : f.reference ? { kind: "surface", source: parseSource(f.reference) }
      : { kind: "none" },
    boundary: f.boundary,
    showTriangles: f.showTriangles,
    shade: f.shade,
    quality: f.quality,
    edits: f.edits,
    section: { path: f.section, station: half === null ? null : station, half: half ?? 0 },
    road,
  };
}

/** `settingsOf`'un tersi. */
function formOf(s: TerrainSettings): Form {
  const source = (v: Source) => (v.kind === "none" ? "" : JSON.stringify(v));
  return {
    ground: source(s.ground), breaklines: s.breaklines, maxEdge: s.maxEdge ? formatExact(s.maxEdge) : "", interval: formatExact(s.interval),
    reference: s.reference.kind === "surface" ? source(s.reference.source) : s.reference.kind === "level" ? "level" : "",
    level: s.reference.kind === "level" ? formatExact(s.reference.z) : "",
    boundary: s.boundary,
    showTriangles: s.showTriangles, shade: s.shade ?? "none", quality: s.quality, edits: s.edits,
    section: s.section.path, station: formatExact(s.section.station), half: s.section.half ? formatExact(s.section.half) : "",
    road: roadForm(s.road),
  };
}
const written = (f: Form) => {
  const s = settingsOf(f);
  return s && JSON.stringify(s);
};
/** Projeden gelen ayarların `onWork` ile bildirilecek hali. */
export const workOf = (s: TerrainSettings | null) => (s ? written(formOf(s)) : "");

/** Eğim sınıfları (`pegax_tin::analysis::SLOPE_CLASSES`). */
const SLOPES = ["%0–5", "%5–15", "%15–30", "%30+"];

const TOOLS: [EditTool, MessageKey, MessageKey][] = [
  ["setZ", "terrainSetZ", "terrainSetZHint"],
  ["flip", "terrainFlip", "terrainFlipHint"],
  ["removeVertex", "terrainRemoveVertex", "terrainRemoveVertexHint"],
  ["removeTriangle", "terrainRemoveTriangle", "terrainRemoveTriangleHint"],
];
type Tool = EditTool | "section" | "moveSection" | "road" | "movePi";
const editTool = (t: Tool | null): t is EditTool => TOOLS.some(([k]) => k === t);
/** tıklayarak hat çizen araçlar */
const drawing = (t: Tool | null) => t === "section" || t === "road";
/** Eleman, imlece en çok bu kadar piksel uzakta aranır. */
const REACH = 10;
/** Bundan uzun süren hesapta ekrandaki sonuçlar soluklaşır, ms. */
const LATE = 100;
const HIGHLIGHT = "#ffffff";
const BOUNDARY = "#f5a524";
const LINE = "#ff7ad9";
/** yol: eksen, platform kenarı, şev ucu, some hattı */
const [AXIS, EDGE, TOE, BENCH, TANGENT] = ["#ff5c5c", "#e6e9ec", "#5fbf6a", "#4fb8c9", "#7d8894"];

/** Hattın başından `d` uzaklığındaki yer ve doğrultu. */
export function along(path: readonly (readonly [number, number])[], d: number, at?: ArrayLike<number>): { at: [number, number]; u: [number, number] } | null {
  let start = at?.[0] ?? 0;
  for (let i = 1; i < path.length; i++) {
    const [[x, y], [x1, y1]] = [path[i - 1], path[i]];
    const l = Math.hypot(x1 - x, y1 - y);
    const end = at?.[i] ?? start + l;
    if (d <= end || i === path.length - 1) {
      const u: [number, number] = [(x1 - x) / l, (y1 - y) / l];
      const k = ((d - start) / (end - start)) * l;
      return { at: [x + u[0] * k, y + u[1] * k], u };
    }
    start = end;
  }
  return null;
}
/** Çizginin `p`'ye en yakın yeri; `at`: köşelerin istasyonu, yoksa çizgi boyu. */
export function nearest(path: readonly (readonly [number, number])[], p: { x: number; y: number }, at?: ArrayLike<number>): { s: number; at: [number, number]; far: number } | null {
  let best: { s: number; at: [number, number]; far: number } | null = null;
  let length = 0;
  for (let i = 1; i < path.length; i++) {
    const [[x, y], [x1, y1]] = [path[i - 1], path[i]];
    const [dx, dy] = [x1 - x, y1 - y];
    const l = Math.hypot(dx, dy);
    const k = l ? Math.min(1, Math.max(0, ((p.x - x) * dx + (p.y - y) * dy) / (l * l))) : 0;
    const q: [number, number] = [x + k * dx, y + k * dy];
    const far = Math.hypot(p.x - q[0], p.y - q[1]);
    if (!best || far < best.far) best = { s: at ? at[i - 1] + k * (at[i] - at[i - 1]) : length + k * l, at: q, far };
    length += l;
  }
  return best;
}
/** En kesit ekseninden sağa `d` metre. */
const aside = ({ at, u }: { at: [number, number]; u: [number, number] }, d: number): [number, number] => [at[0] + u[1] * d, at[1] - u[0] * d];

/** Dokunulmamış çalışma: ilk kaynak seçili. */
const fresh = (list: Choice[]): Form => ({ ...EMPTY, ground: JSON.stringify(list[0].source) });

/** yol boyunca çizilenler */
const CHARTS = { profile: ["roadLongitudinal", "roadProfileShow"], mass: ["roadMass", "roadMassShow"], sight: ["roadSight", "roadSightShow"] } as const;
type Chart = keyof typeof CHARTS;

type Sections = Awaited<ReturnType<typeof terrainSections>>;

export function TerrainPanel({ ref, open, onClose, onHeight, onBrief, passive, onArm, onSection, onSpot, revision, frozen, path, canvas, dock, onOverlay, onUpdate, onOutdated, onMessage, roadView, onRoadView, onSheets, onDrawn, file, initial, onWork }: Props) {
  const [choices, setChoices] = useState<Choice[] | null>(null);
  const [form, setForm] = useState(EMPTY);
  const [report, setReport] = useState<TerrainReport | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const [tool, setTool] = useState<Tool | null>(null);
  const [tab, setTab] = useState<"surface" | "road">("surface");
  const [road, setRoad] = useState<Road | null>(null);
  const [ticks, setTicks] = useState(0);
  /** LandXML dosyasında bulunan, seçilmeyi bekleyen güzergâhlar */
  const [routes, setRoutes] = useState<Route[]>([]);
  /** boy kesitin yerinde gösterilen */
  const [chart, setChart] = useState<Chart>("profile");
  /** aracın son sonucu */
  const [note, setNote] = useState("");
  /** kotu değiştirilecek köşe */
  const [vertex, setVertex] = useState<Pick | null>(null);
  const [newZ, setNewZ] = useState("");
  const [sections, setSections] = useState<Sections>([null, null]);
  /** boy kesitin alındığı hat */
  const [cutPath, setCutPath] = useState<[number, number][] | null>(null);
  useEffect(() => onSection(form.section.length > 1 ? { path: form.section, along: JSON.stringify(cutPath) === JSON.stringify(form.section) ? sections[0] : null } : null), [form.section, sections]);
  /** planda ya da boy kesitte gezen imlecin istasyonundaki en kesit; null: seçili istasyonunki */
  const [linked, setLinked] = useState<({ s: number } & NonNullable<Awaited<ReturnType<typeof terrainCross>>>) | null>(null);
  const profile = useRef<ChartHandle>(null);
  const link = useRef({ wanted: null as number | null, busy: false });
  /** İmleç yol boyunca `s`'te: en kesit oranınki olur. Aynı anda tek istek. */
  const follow = async (s: number | null) => {
    const l = link.current;
    l.wanted = s;
    if (l.busy) return;
    l.busy = true;
    for (let done: number | null | undefined; done !== l.wanted; ) {
      done = l.wanted;
      const c = done === null ? null : await terrainCross(done).catch(() => null);
      if (!work.current.live) return;
      setLinked(done !== null && c ? { s: done, ...c } : null);
    }
    l.busy = false;
  };
  const z = useRef<HTMLOutputElement>(null);
  const slope = useRef<HTMLOutputElement>(null);
  const aspect = useRef<HTMLOutputElement>(null);
  const work = useRef({ live: true, open, passive, sources: -1, begun: false, frozen: "", wanted: null as TerrainSettings | null, running: false, at: null as Point | null, asking: false, picking: false,
    /** eklenen, henüz sonucu görülmeyen düzeltme */
    fresh: -1,
    revision,
    /** son hesabın kesit hattı dışındaki ayarları */
    known: "",
    /** yüzey kuruldu: imleç kotu panel kapalıyken de okunur */
    built: false,
    draft: [] as [number, number][],
    hover: null as Pick | null,
    /** kesit grafiklerinde imlecin planda gösterilen yeri */
    spot: null as [number, number] | null,
    /** taşınan some noktası */
    moving: -1,
    /** taşınan kesit hattı: köşenin sırası (−1: bütünü), tutulduğu yer ve eski hali */
    grip: null as { i: number; from: Point; line: [number, number][] } | null,
    /** yolun km ve ana nokta etiketleri: yeri, yazısı ve semti */
    ticks: [] as { at: [number, number]; label: string; main: boolean; turn: number }[],
    tool, vertex, form, tab, road,
  });
  Object.assign(work.current, { revision, open, passive, tool, vertex, form, tab, road });

  /** İmlecin altındaki yüzey; aynı anda tek istek, sonuç imlecin son yerine ait. */
  const ask = useCallback(async () => {
    const c = work.current;
    if (c.asking) return;
    c.asking = true;
    try {
      for (;;) {
        const at = c.open || c.built ? c.at : null;
        const s = at && (await terrainAt(at.x, at.y).catch(() => null));
        if (!c.live) return;
        if (at && c.at !== at) continue;
        onHeight(s?.z ?? null);
        z.current!.value = s ? `${formatNumber(s.z, 3)} m` : "–";
        slope.current!.value = s?.slope != null ? `%${formatNumber(s.slope, 2)}` : "–";
        aspect.current!.value = s?.aspect != null ? `${formatNumber(s.aspect, 2)} grad` : "–";
        return;
      }
    } finally {
      c.asking = false;
    }
  }, []);
  /** Araçların plandaki izi: kesit hattı, en kesit, seçilecek eleman. */
  const paint = useCallback(() => {
    const c = work.current;
    const s: Sketch = { shapes: [], marks: [] };
    if (c.open) {
      const { section, station, half, boundary } = c.form;
      if (boundary.length && c.tab === "surface") s.shapes.push({ points: boundary, color: BOUNDARY, closed: true, dashed: true });
      const at = c.at && ([c.at.x, c.at.y] as [number, number]);
      if (c.road && c.tool !== "road") {
        for (const points of c.road.benches) s.shapes.push({ points, color: BENCH, width: 1 });
        for (const points of c.road.toes) s.shapes.push({ points, color: TOE });
        for (const points of c.road.edges) s.shapes.push({ points, color: EDGE });
        s.shapes.push({ points: c.road.axis, color: AXIS });
        const reach = 6 * canvas.current!.pixel();
        for (const k of c.ticks) {
          const across: [number, number] = [Math.cos(k.turn) * reach, -Math.sin(k.turn) * reach];
          s.shapes.push({ points: [[k.at[0] - across[0], k.at[1] - across[1]], [k.at[0] + across[0], k.at[1] + across[1]]], color: AXIS, width: 1 });
          s.marks.push({ at: [k.at[0] + across[0] * 1.5, k.at[1] + across[1] * 1.5], color: k.main ? HIGHLIGHT : AXIS, label: k.label, plain: true, mono: true, start: true, sparse: true });
        }
        const start = c.form.road.base;
        const p = c.tab === "road" && c.road.cross && parseNumber(c.form.road.station);
        const q = p === null || p === false || !Number.isFinite(p) ? null : along(c.road.axis, Math.max(start, p), c.road.stations);
        const d = c.road.cross?.referenceD;
        if (q && d?.length) s.shapes.push({ points: [aside(q, d[0]), aside(q, d[d.length - 1])], color: LINE });
      }
      if (c.tab === "road" && c.tool !== "road") {
        const pis = c.form.road.pis.map((p, i): [number, number] => (i === c.moving && at ? at : [p.x, p.y]));
        s.shapes.push({ points: pis, color: TANGENT });
        pis.forEach((at, i) => s.marks.push({ at, color: i === c.moving ? HIGHLIGHT : TANGENT }));
        if (c.spot) s.marks.push({ at: c.spot, color: HIGHLIGHT });
      }
      if (drawing(c.tool)) {
        s.shapes.push({ points: at ? [...c.draft, at] : c.draft, color: LINE });
        for (const at of c.draft) s.marks.push({ at, color: LINE });
      } else if (section.length && c.tab === "surface") {
        s.shapes.push({ points: section, color: LINE });
        const [d, h] = [parseNumber(station), parseNumber(half)];
        const p = d === null || !Number.isFinite(d) ? null : along(section, d);
        if (p && h && h > 0) s.shapes.push({ points: [aside(p, -h), aside(p, h)], color: LINE });
        if (c.spot) s.marks.push({ at: c.spot, color: HIGHLIGHT });
      }
      for (const pick of [c.hover, c.vertex]) {
        if (pick?.shape.length === 1) s.marks.push({ at: pick.shape[0], color: HIGHLIGHT });
        else if (pick) s.shapes.push({ points: pick.shape, color: HIGHLIGHT, closed: true });
      }
    }
    canvas.current?.sketch(s);
  }, []);
  useEffect(paint);
  useEffect(() => () => canvas.current?.sketch({ shapes: [], marks: [] }), []);

  /** İmlecin altında seçilecek eleman; aynı anda tek istek. */
  const seek = useCallback(async () => {
    const c = work.current;
    if (c.picking) return;
    c.picking = true;
    try {
      for (;;) {
        const [at, tool] = [c.at, c.tool];
        const p = at && editTool(tool) ? await terrainPick(tool, at.x, at.y, REACH * canvas.current!.pixel()).catch(() => null) : null;
        if (!c.live) return;
        if (c.at !== at || c.tool !== tool) continue;
        c.hover = p;
        paint();
        return;
      }
    } finally {
      c.picking = false;
    }
  }, []);

  const choose = (next: typeof tool) => {
    // odaktaki düğme kalırsa Enter hattı bitirmek yerine düğmeye basar
    (document.activeElement as HTMLElement | null)?.blur();
    Object.assign(work.current, { draft: [], hover: null, moving: -1, grip: null, tool: next });
    setTool(next);
    if (next) onArm();
    setNote("");
    setVertex(null);
  };
  const addEdit = (tool: EditTool, p: Pick, z: number | null) => {
    const c = work.current;
    const edit: Edit = { source: parseSource(c.form.ground), tool, x: p.x, y: p.y, z };
    c.fresh = c.form.edits.length;
    c.hover = null;
    setNote("");
    setVertex(null);
    setForm((f) => ({ ...f, edits: [...f.edits, edit] }));
  };
  const click = async (p: Point) => {
    const c = work.current;
    const { tool } = c;
    if (!c.open || c.passive) return;
    if (!tool) {
      const at = chosen().follow && c.tab === "road" && c.road ? nearest(c.road.axis, p, c.road.stations) : null;
      if (at) setRoadForm({ station: formatPlain(at.s, 2) });
      return;
    }
    if (tool === "moveSection") {
      if (c.grip) return void (c.grip = null);
      const line = c.form.section;
      const reach = REACH * canvas.current!.pixel();
      const far = line.map((q) => Math.hypot(q[0] - p.x, q[1] - p.y));
      const i = far.indexOf(Math.min(...far));
      const on = nearest(line, p);
      if (far[i] <= reach) c.grip = { i, from: p, line };
      else if (on && Math.hypot(on.at[0] - p.x, on.at[1] - p.y) <= reach) c.grip = { i: -1, from: p, line };
      return setNote(c.grip ? "" : t("terrainNothing"));
    }
    if (tool === "movePi") {
      const { pis } = c.form.road;
      if (c.moving >= 0) {
        const i = c.moving;
        c.moving = -1;
        return setForm((f) => ({ ...f, road: { ...f.road, pis: f.road.pis.map((q, k) => (k === i ? { ...q, x: p.x, y: p.y } : q)) } }));
      }
      const far = pis.map((q) => Math.hypot(q.x - p.x, q.y - p.y));
      const i = far.indexOf(Math.min(...far));
      if (far[i] <= REACH * canvas.current!.pixel()) c.moving = i;
      setNote(c.moving < 0 ? t("terrainNothing") : "");
      return paint();
    }
    if (drawing(tool)) {
      const last = c.draft.at(-1);
      if (last?.[0] !== p.x || last[1] !== p.y) c.draft.push([p.x, p.y]);
      return paint();
    }
    if (!editTool(tool)) return;
    const found = await terrainPick(tool, p.x, p.y, REACH * canvas.current!.pixel()).catch(() => null);
    if (!c.live || c.tool !== tool) return;
    if (!found) return setNote(t("terrainNothing"));
    if (tool !== "setZ") return addEdit(tool, found, null);
    setNote("");
    setVertex(found);
    setNewZ(formatPlain(found.z, 3));
  };
  const finish = () => {
    const c = work.current;
    if (!c.open || c.passive || !c.tool) return;
    if (drawing(c.tool) && c.draft.length > 1) {
      const section = c.draft;
      let length = 0;
      for (let i = 1; i < section.length; i++) length += Math.hypot(section[i][0] - section[i - 1][0], section[i][1] - section[i - 1][1]);
      const station = formatPlain(length / 2, 2);
      if (c.tool === "section") setForm((f) => ({ ...f, section, station }));
      else {
        const pis = section.map(([x, y]) => plainPi(x, y));
        setForm((f) => ({ ...f, road: { ...f.road, pis, start: "", base: 0, equations: [], pvis: [], laneChanges: [], station } }));
      }
    }
    choose(null);
  };
  const undo = () => {
    const c = work.current;
    const last = c.form.edits.findLastIndex((e) => sameSource(e.source, parseSource(c.form.ground)));
    if (last < 0) return;
    setNote("");
    setVertex(null);
    setForm((f) => ({ ...f, edits: f.edits.filter((_, i) => i !== last) }));
  };
  const applyZ = () => {
    const v = parseNumber(newZ);
    if (vertex && v !== null && Number.isFinite(v)) addEdit("setZ", vertex, v);
  };

  const actions = useRef({ finish, undo, choose });
  actions.current = { finish, undo, choose };
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => {
      const c = work.current;
      if (c.passive) return;
      if (e.target instanceof HTMLInputElement && e.target.type !== "checkbox") return;
      if (e.key === "Escape" && c.tool) actions.current.choose(null);
      else if (e.key === "Enter" && drawing(c.tool)) actions.current.finish();
      else if (e.key === "Backspace" && drawing(c.tool)) {
        c.draft.pop();
        paint();
      } else if (e.ctrlKey && !e.shiftKey && c.tab === "surface" && e.key.toLowerCase() === "z") {
        e.preventDefault();
        actions.current.undo();
      }
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [open]);

  useImperativeHandle(ref, () => ({
    cursor(p) {
      const c = work.current;
      c.at = p;
      if (c.open || c.built) void ask();
      if (!c.open) return;
      // bağlı pencereler: boy kesitteki işaret aynı karede oynar
      const roadOn = c.tab === "road" && !!c.road && !c.tool;
      const line = !p ? null : roadOn ? nearest(c.road!.axis, p, c.road!.stations) : c.tab === "surface" && !c.tool ? nearest(c.form.section, p) : null;
      profile.current?.mark(line?.s ?? null);
      if (roadOn || !p) {
        void follow(line?.s ?? null);
        c.spot = line?.at ?? null;
        paint();
      }
      if (c.grip && p) {
        // bağlı kesit penceresi hattı izler
        const { i, from, line } = c.grip;
        const section = line.map((q, k): [number, number] => (i < 0 || k === i ? [q[0] + p.x - from.x, q[1] + p.y - from.y] : q));
        setForm((f) => ({ ...f, section }));
      }
      if (drawing(c.tool) || c.moving >= 0) paint();
      else if (editTool(c.tool)) void seek();
    },
    click: (p) => void click(p),
    finish,
    boundary: (boundary) => {
      setTab("surface");
      setForm((f) => ({ ...f, boundary }));
    },
    show: setTab,
    cut() {
      setTab("surface");
      choose("section");
    },
    section(path) {
      setTab("surface");
      setTool(null);
      setForm((f) => ({ ...f, section: path }));
    },
    tab: () => work.current.tab,
  }));

  const save = async (road: boolean) => {
    let name = "";
    try {
      const target = await pickSavePath(path, road ? "-yol" : "-yuzey");
      if (!target) return;
      name = fileName(target);
      onMessage(savedMessage(name, await terrainSave(target, road)));
    } catch (e) {
      onMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    }
  };

  const takeRoute = (r: Route) => {
    setRoutes([]);
    choose(null);
    setForm((f) => ({ ...f, road: withRoute(f.road, r) }));
  };
  const importRoute = async () => {
    let name = "";
    try {
      const file = await pickLandXml();
      if (!file) return;
      name = fileName(file);
      const found = await landxmlRoutes(file);
      if (!found.length) return onMessage({ kind: "error", title: t("errorTitle", name), text: t("roadNoRoutes") });
      // tek ve sorunsuz güzergâh, silinecek yol da yoksa hemen alınır
      if (found.length === 1 && !found[0].obstacle && !found[0].remarks.length && !work.current.form.road.pis.length) takeRoute(found[0]);
      else setRoutes(found);
    } catch (e) {
      onMessage({ kind: "error", title: t("errorTitle", name), text: errorText(e) });
    }
  };

  /** Ayar değiştikçe hesap: aynı anda tek istek; bu sırada gelen ayarlardan yalnız sonuncusu hesaplanır. */
  const compute = useCallback(async (s: TerrainSettings) => {
    const c = work.current;
    c.wanted = s;
    // süren hesap eski ayarındır: yarıda bırakılır
    if (c.running) return void terrainInterrupt().catch(() => {});
    c.running = true;
    setWorking(true);
    const late = setTimeout(() => c.live && onOutdated(true), LATE);
    try {
      let stale = false;
      let cut = false;
      let moved = false;
      while (c.wanted && c.live) {
        const next: TerrainSettings = c.wanted;
        c.wanted = null;
        const r = await terrainUpdate(next);
        if (!r) {
          c.wanted ??= next;
          continue;
        }
        stale ||= r.overlayChanged;
        cut ||= r.sectionsChanged;
        moved ||= r.roadChanged;
        // yapılamayan düzeltme listede kalmaz
        if (c.fresh >= 0 && c.fresh < next.edits.length) {
          const refused = c.fresh;
          c.fresh = -1;
          if (r.skippedEdits.includes(refused) && c.live) {
            setForm((f) => ({ ...f, edits: f.edits.filter((_, i) => i !== refused) }));
            setNote(t("terrainRefused"));
          }
        }
        if (c.wanted || !c.live) continue;
        c.built = !!r.surface;
        setReport(r);
        setError("");
        // yalnız kesit hattı oynadıysa yüzeyi gösteren görünümler yenilenmez
        const known = JSON.stringify([{ ...next, section: null }, c.revision]);
        if (known !== c.known || !r.sectionsChanged || r.overlayChanged) onUpdate();
        c.known = known;
        void ask();
        if (cut) {
          const s = await terrainSections();
          cut = false;
          if (c.live) setSections(s), setCutPath(next.section.path);
        }
        if (moved) {
          const d = await terrainRoad();
          moved = false;
          if (c.live) setRoad(d);
          if (c.live) setTicks((n) => n + 1);
        }
        if (stale) {
          const d = await terrainOverlay();
          stale = false;
          if (c.live) onOverlay(d);
        }
      }
    } catch (e) {
      if (c.live) setError(errorText(e));
    } finally {
      c.running = false;
      clearTimeout(late);
      if (c.live) {
        setWorking(false);
        onOutdated(false);
      }
    }
  }, []);

  useEffect(() => {
    const c = work.current;
    c.live = true;
    return () => void (c.live = false);
  }, []);

  // kaynaklar ve ilk hesap, panel ilk açıldığında ya da projede kayıtlı çalışma varsa hemen (km ve yüzey kotu ondan okunur); sonra
  // çizim düzenlendikçe
  useEffect(() => {
    const { begun, frozen: was } = work.current;
    if ((!open && (choices ? was === frozen : !initial)) || work.current.sources === revision) return;
    [work.current.sources, work.current.frozen] = [revision, frozen];
    terrainChoices().then(
      (list) => {
        if (!work.current.live) return;
        // bu sırada yine düzenlendi
        if (work.current.sources !== revision) return;
        setChoices(list);
        if (begun) return;
        work.current.begun = !!initial || !!list.length;
        if (initial && !choices) setForm(formOf(initial));
        else if (list.length) setForm((f) => ({ ...fresh(list), boundary: f.boundary }));
      },
      (e) => work.current.live && setError(errorText(e)),
    );
  }, [open, revision, frozen]);

  const nameOf = (s: string) => {
    const c = s && s !== "level" && choices?.find((c) => JSON.stringify(c.source) === s);
    return c ? c.layer || t("terrainAll") : "";
  };
  const level = form.reference === "level" ? parseNumber(form.level) : null;
  useEffect(() => {
    onBrief({
      ground: report?.surface ? nameOf(form.ground) : "",
      reference: level !== null && Number.isFinite(level) ? t("explorerPlatform", `${level >= 0 ? "+" : ""}${formatNumber(level, 2)}`) : nameOf(form.reference),
      net: report?.volume?.area ? report.volume.cut - report.volume.fill : null,
      volume: report?.volume?.area ? { cut: report.volume.cut, fill: report.volume.fill, area: report.volume.area } : null,
      road: report?.road && !report.road.problems.length ? { length: report.road.length, net: report.road.cut - report.road.fill } : null,
    });
  }, [report]);

  const settings = settingsOf(form);
  const key = settings && JSON.stringify(settings);
  // boyamadan önce: hemen ardından basılan Ctrl+S eski ayarı kaydetmesin
  useLayoutEffect(() => {
    // yüzey kaynağı olmayan çizimde projeden gelen çalışma olduğu gibi kalır
    if (choices?.length) onWork(key === written(fresh(choices)) ? "" : key);
  }, [choices, key]);
  useEffect(() => {
    // kaynağı donan yüzey kalkar
    if (choices && (choices.length || report) && key) void compute(JSON.parse(key));
  }, [choices, key]);

  const set = (change: Partial<Form>) => setForm({ ...form, ...change });
  const number = (field: "maxEdge" | "interval" | "level" | "station" | "half", label: string, ok: (v: number | null) => boolean, hint?: string, placeholder?: string) => (
    <label className="field" title={hint}>
      {label}
      <input
        value={form[field]}
        inputMode="decimal"
        placeholder={placeholder}
        aria-invalid={!ok(parseNumber(form[field]))}
        onChange={(e) => set({ [field]: e.target.value })}
      />
    </label>
  );
  const check = (field: "breaklines" | "showTriangles" | "quality", label: string) => (
    <label className="check">
      <input type="checkbox" checked={form[field]} onChange={(e) => set({ [field]: e.target.checked })} />
      {label}
    </label>
  );
  const sources = (kind: "triangles" | "points", label: string) => {
    const list = choices?.filter((c) => c.source.kind === kind) ?? [];
    return list.length > 0 && (
      <optgroup label={label}>
        {list.map((c) => {
          const v = JSON.stringify(c.source);
          return <option key={v} value={v}>{c.layer || t("terrainAll")} ({formatCount(c.count)})</option>;
        })}
      </optgroup>
    );
  };
  const options = <>{sources("triangles", t("terrainTriangles"))}{sources("points", t("terrainPoints"))}</>;
  const used = [form.ground, form.reference === "level" ? "" : form.reference].map(parseSource).filter((s) => s.kind === "points");
  const lines = Math.max(0, ...used.map((s) => choices?.find((c) => JSON.stringify(c.source) === JSON.stringify(s))?.lines ?? 0));

  const table = (rows: [string, ReactNode][]) => (
    <dl className={working ? "old" : undefined}>
      {rows.map(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`}>{v}</dd>])}
    </dl>
  );
  const m = (v: number) => `${formatNumber(v, 2)} m`;
  const m2 = (v: number) => withUnit("area", v, 1);
  const m3 = (v: number) => withUnit("volume", v, 1);
  const s = report?.surface;
  const q = report?.quality;
  const v = report?.volume;
  const edits = form.edits.filter((e) => sameSource(e.source, parseSource(form.ground))).length;
  const station = parseNumber(form.station);
  const roadStations = useMemo(() => stationsOf(form.road, report?.road ?? null), [form.road.base, form.road.equations, report?.road]);
  const hint = TOOLS.find(([k]) => k === tool)?.[2];
  // eksenin km'leri ve ana noktaları (TS, SC, CS, ST): hesap bittikçe yenilenir
  useEffect(() => {
    const c = work.current;
    if (!road?.axis.length) return void (c.ticks = []);
    let live = true;
    const length = road.stations.at(-1) ?? 0;
    const step = [20, 50, 100, 250, 500, 1000].find((v) => length / v <= 60) ?? 5000;
    roadStakes(step).then((l) => {
      if (!live) return;
      // ana noktalar önce: yer kalmazsa km yazısı atlanır
      c.ticks = l.filter((q) => q.name || Math.abs(q.s / step - Math.round(q.s / step)) < 1e-6).map((q) => ({ at: q.p, main: !!q.name, label: q.name ? `${q.name} ${kmAt(roadStations, q.s)}` : kmAt(roadStations, q.s), turn: (q.azimuth * Math.PI) / 200 })).sort((a, b) => +b.main - +a.main);
      paint();
    }, () => void (c.ticks = []));
    return () => void (live = false);
  }, [road, ticks, roadStations]);
  const setRoadForm = (change: Partial<RoadForm>) => setForm((f) => ({ ...f, road: { ...f.road, ...change } }));
  const pvis = useMemo(
    () => pvisOf(form.road, report?.road ?? null).map((p) => ({ d: parseNumber(p.s) ?? NaN, z: parseNumber(p.z) ?? NaN })),
    [form.road.pvis, report?.road],
  );
  const needed = useMemo(() => (road && chart === "sight" ? { label: t("roadSightNeeded"), d: road.sight.d, z: road.sightNeeded } : undefined), [road, chart]);
  /** gösterilen en kesitin istasyonu, sıyrılmış zemini */
  useEffect(() => setLinked(null), [road]);
  const crossAt = linked?.s ?? report?.road?.cross?.s ?? 0;
  const stripped = useMemo(() => {
    const s = linked ? linked.stripped : road?.stripped;
    return s ? { label: t("roadStripped"), ...s } : undefined;
  }, [road, linked]);
  const hoverAt = (at: [number, number] | null) => {
    work.current.spot = at;
    paint();
  };

  return (
    <>
    {/* tam ekrandır: panel gizli ya da başka yerdeyken de görünür */}
    {roadView && choices && createPortal(
      <RoadView path={file} form={form.road} report={report?.road ?? null} road={road} ground={!!s || working || !report} surface={`${form.ground}/${form.edits.length}/${revision}`} working={working} set={setRoadForm}
        onClose={() => onRoadView(false)} onMessage={(m) => m && onMessage(m)} onDrawn={onDrawn} onSheets={onSheets}
        onTerrain={() => (setTab("surface"), onRoadView(false))} onPanel={() => (setTab("road"), onRoadView(false))}
        onAxis={() => (setTab("road"), onRoadView(false), choose("road"))} />, document.body)}
    <aside className="terrain" hidden={!open} aria-label={t("terrain")} onKeyDown={(e) => e.key === "Home" && e.stopPropagation()}>
      <PanelHead title={t("terrain")} onClose={onClose}>{working && <small role="status"> {t("terrainWorking")}</small>}</PanelHead>
      {!!choices?.length && (
        <div className="tabs" role="tablist">
          {([["surface", "surfaceTab"], ["road", "road"]] as const).map(([k, name]) => (
            <button key={k} role="tab" aria-selected={tab === k} aria-pressed={tab === k} onClick={() => (choose(null), setTab(k))}>{t(name)}</button>
          ))}
        </div>
      )}
      {error && <p className="warn" role="alert">{error}</p>}
      {choices?.length === 0 && <p>{t("terrainNone")}</p>}
      {tab === "road" && !!choices?.length && !s && <p className="hint">{t("roadNeedsGround")}</p>}
      {tab === "road" && s && routes.length > 0 && <Routes routes={routes} use={takeRoute} close={() => setRoutes([])} />}
      {tab === "road" && s && (
        <RoadPanel form={form.road} report={report.road} road={road} working={working} tool={tool} choose={choose} table={table} onSave={() => save(true)}
          onImport={importRoute} onView={() => onRoadView(true)} set={setRoadForm} />
      )}
      {tab === "road" && note && <p className="warn" role="status">{note}</p>}
      {tab === "surface" && !!choices?.length && (
        <>
          <label className="field">
            {t("terrainGround")}
            <select value={form.ground} onChange={(e) => set({ ground: e.target.value })}>
              <option value="">{t("terrainOff")}</option>
              {options}
            </select>
          </label>
          {lines > 0 && check("breaklines", t("terrainBreaklines", formatCount(lines)))}
          {used.length > 0 && number("maxEdge", t("terrainMaxEdge"), positive, t("terrainMaxEdgeTitle"))}
          {number("interval", t("terrainInterval"), positive, undefined, report?.surface && !form.interval ? formatNumber(report.interval, 2) : "")}
          {check("showTriangles", t("terrainShowTriangles"))}
          <label className="field">
            {t("terrainShade")}
            <select value={form.shade} onChange={(e) => set({ shade: e.target.value as Shade })}>
              <option value="none">{t("terrainShadeNone")}</option>
              <option value="slope">{t("terrainShadeSlope")}</option>
              <option value="aspect">{t("terrainShadeAspect")}</option>
            </select>
          </label>
          {form.shade !== "none" && report?.surface && (
            <ul className="legend" aria-label={t("terrainShade")}>
              {(form.shade === "slope" ? report.surface.slopeAreas : report.surface.aspectAreas).map((a, i) => (
                <li key={i}>
                  <i style={{ background: hex((form.shade === "slope" ? report.surface!.slopeColors : report.surface!.aspectColors)[i]) }} />
                  {form.shade === "slope" ? SLOPES[i] : t("terrainAspects").split(",")[i]}
                  <span className="end">{m2(a)}</span>
                </li>
              ))}
            </ul>
          )}
          {check("quality", t("terrainQuality"))}
          <label className="field">
            {t("terrainReference")}
            <select value={form.reference} onChange={(e) => set({ reference: e.target.value })}>
              <option value="">{t("terrainNoReference")}</option>
              <option value="level">{t("terrainLevel")}</option>
              {options}
            </select>
          </label>
          {form.reference === "level" && number("level", t("terrainLevelValue"), finite)}
          {form.boundary.length > 0 && (
            <div className="boundary" title={t("terrainBoundaryHint")}>
              <span>{t("terrainBoundary", formatCount(form.boundary.length), withUnit("area", Math.abs(signedArea(form.boundary)), 2))}</span>
              <button onClick={() => set({ boundary: [] })}>{t("terrainBoundaryClear")}</button>
            </div>
          )}
          {report && !s && form.ground && !working && <p className="warn">{t("terrainFailed")}</p>}
          {s && s.duplicates > 0 && <p className="warn">{t("terrainDuplicates", formatCount(s.duplicates))}</p>}
          {s && s.failedBreaklines > 0 && <p className="warn">{t("terrainFailedBreaklines", formatCount(s.failedBreaklines))}</p>}
          {report?.tooManyContours && <p className="warn">{t("terrainTooMany")}</p>}
        </>
      )}
      {tab === "surface" && s && (
        <>
          <h2>{t("terrainSection")}</h2>
          <div className="tools">
            <button aria-pressed={tool === "section"} onClick={() => choose(tool === "section" ? null : "section")}>{t("terrainDraw")}</button>
            <button disabled={!form.section.length} aria-pressed={tool === "moveSection"} onClick={() => choose(tool === "moveSection" ? null : "moveSection")}>{t("terrainMove")}</button>
            <button disabled={!form.section.length} onClick={() => set({ section: [], station: "" })}>{t("terrainClear")}</button>
          </div>
          {tool === "section" && <p className="hint">{t("terrainDrawHint")}</p>}
          {tool === "moveSection" && <p className="hint">{t("terrainMoveHint")}</p>}
          {form.section.length > 0 && (
            <>
              {number("station", t("terrainStation"), finite, t("terrainStationTitle"))}
              {number("half", t("terrainHalf"), positive)}
            </>
          )}
          {report.crossArea && table([[t("terrainCutArea"), withUnit("area", report.crossArea.cut, 2)], [t("terrainFillArea"), withUnit("area", report.crossArea.fill, 2)]])}
        </>
      )}
      {tab === "surface" && (s || edits > 0) && (
        <>
          <h2>{t("terrainEdit")} {edits > 0 && <small>{t("terrainEdits", formatCount(edits))}</small>}</h2>
          <div className="tools">
            {TOOLS.map(([k, name]) => <button key={k} disabled={!s} aria-pressed={tool === k} onClick={() => choose(tool === k ? null : k)}>{t(name)}</button>)}
            <button disabled={!edits} onClick={undo} title="Ctrl+Z">{t("terrainUndo")}</button>
            <button disabled={!s} onClick={() => save(false)} title={t("terrainSaveTitle")}>{t("terrainSave")}</button>
          </div>
          {hint && !vertex && <p className="hint">{t(hint)}</p>}
          {vertex && (
            <form onSubmit={(e) => { e.preventDefault(); applyZ(); }}>
              <label className="field">
                {t("terrainNewZ")}
                <input value={newZ} autoFocus inputMode="decimal" onFocus={(e) => e.target.select()} onChange={(e) => setNewZ(e.target.value)}
                  aria-invalid={!Number.isFinite(parseNumber(newZ) ?? NaN)} onKeyDown={(e) => e.key === "Escape" && setVertex(null)} />
              </label>
              <div className="tools"><button>{t("terrainApply")}</button></div>
            </form>
          )}
          {note && <p className="warn" role="status">{note}</p>}
          {report && report.skippedEdits.length > 0 && !note && <p className="warn">{t("terrainSkipped", formatCount(report.skippedEdits.length))}</p>}
        </>
      )}
      {dock && s && tab === "road" && road && report.road && createPortal(
        <>
          <SectionChart ref={profile} key={chart} title={t(CHARTS[chart][0])} section={road[chart]}
            labels={{ profile: [t("terrainGround"), t("roadRed")], mass: [t("roadMassLabel")], sight: [t("roadSightAhead"), t("roadSightBack")] }[chart]}
            third={needed} unit={{ profile: undefined, mass: "m³", sight: "m" }[chart]}
            extra={(Object.keys(CHARTS) as Chart[]).filter((k) => k !== chart).map((k) => <button key={k} onClick={() => setChart(k)}>{t(CHARTS[k][1])}</button>)}
            station={parseNumber(form.road.station)}
            onPick={(d) => {
              setRoadForm({ station: formatPlain(d, 2) });
              const p = chosen().follow && along(road.axis, d, road.stations);
              if (p) canvas.current?.reveal(p.at, true);
            }}
            stations={roadStations}
            points={chart === "profile" ? pvis : undefined}
            onPoint={(i, d, z) => {
              const list = pvisOf(form.road, report.road);
              // uçlar yerinde kalır, aradaki komşusunu geçmez
              const near = (k: number) => parseNumber(list[k].s) ?? 0;
              const inner = i > 0 && i < list.length - 1;
              const s = inner ? formatPlain(Math.min(near(i + 1) - 1, Math.max(near(i - 1) + 1, d)), 1) : list[i].s;
              setRoadForm({ pvis: movePvi(form.road, report.road, i, { s, z: formatPlain(z, 2) }) });
            }}
            onHover={(d) => {
              hoverAt(d === null ? null : along(road.axis, d, road.stations)?.at ?? null);
              void follow(d);
            }} />
          {road.cross && (
            <SectionChart title={t("roadCross", kmAt(roadStations, crossAt))} section={linked?.cross ?? road.cross} labels={[t("terrainGround"), t("roadDesign")]} third={stripped}
              onPick={(d) => {
                const p = chosen().follow && along(road.axis, crossAt, road.stations);
                if (p) canvas.current?.reveal(aside(p, d), true);
              }}
              onHover={(d) => {
                const p = d !== null ? along(road.axis, crossAt, road.stations) : null;
                hoverAt(p && aside(p, d!));
              }} />
          )}
        </>, dock)}
      {dock && s && tab === "surface" && (sections[0] || sections[1]) && createPortal(
        <>
          {sections[0] && (
            <SectionChart ref={profile} title={t("terrainAlong")} section={sections[0]} station={station !== null && Number.isFinite(station) ? station : null}
              onPick={(d) => set({ station: formatPlain(d, 2) })} onHover={(d) => {
                const [at, z] = [d === null ? null : along(form.section, d)?.at ?? null, d === null ? NaN : valueAt(sections[0]!.d, sections[0]!.z, d)];
                hoverAt(at);
                onSpot(at && !Number.isNaN(z) ? [at[0], at[1], z] : null);
              }} />
          )}
          {sections[1] && (
            <SectionChart title={t("terrainAcrossAt", form.station)} section={sections[1]}
              onHover={(d) => {
                const p = d !== null && station !== null ? along(form.section, station) : null;
                hoverAt(p && aside(p, d!));
              }} />
          )}
        </>, dock)}
      <div hidden={!s}>
        <h2>{t("terrainCursor")}</h2>
        <dl>
          <dt>{t("terrainZ")}</dt><dd><output ref={z}>–</output></dd>
          <dt>{t("terrainSlope")}</dt><dd><output ref={slope}>–</output></dd>
          <dt>{t("terrainAspect")}</dt><dd><output ref={aspect}>–</output></dd>
        </dl>
      </div>
      {tab === "surface" && v && (
        <>
          <h2>{t("terrainVolume")}</h2>
          {v.area > 0
            ? table([
                [t("terrainCut"), m3(v.cut)], [t("terrainFill"), m3(v.fill)], [t("terrainNet"), m3(v.cut - v.fill)],
                [t("terrainCommonArea"), m2(v.area)], [t("terrainCell"), m(v.cell)],
              ])
            : <p className="warn">{t("terrainNoOverlap")}</p>}
        </>
      )}
      {tab === "surface" && s && (
        <>
          <h2>{t("terrainSurface")}</h2>
          {table([
            [t("terrainTriangleCount"), formatCount(s.triangles)], [t("terrainVertexCount"), formatCount(s.vertices)],
            [t("terrainArea"), m2(s.area)], [t("terrainHeights"), `${formatNumber(s.zMin, 2)} – ${m(s.zMax)}`],
            [t("terrainContours"), formatCount(report.contours)],
          ])}
          <h2>{t("terrainSlopes")}</h2>
          {table(s.slopeAreas.map((a, i) => [SLOPES[i], m2(a)]))}
        </>
      )}
      {tab === "surface" && q && (
        <>
          <h2>{t("terrainIssues")}</h2>
          {table([
            [t("terrainLongEdge"), formatCount(q.longEdge)], [t("terrainThin"), formatCount(q.thin)], [t("terrainSpikes"), formatCount(q.spikes)],
            [t("terrainSteep"), formatCount(q.steep)], [t("terrainFlat"), formatCount(q.flat)],
          ])}
        </>
      )}
    </aside>
    </>
  );
}
