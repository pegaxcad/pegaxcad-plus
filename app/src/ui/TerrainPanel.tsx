import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal, flushSync } from "react-dom";
import type { Drawing } from "../drawing/wire";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, landxmlRoutes, pickLandXml, pickSavePath, roadStakes, savedMessage, terrainAt, terrainChoices, terrainCross, terrainOverlay, terrainPick, terrainRoad, terrainSave, terrainSections,
  partSave, pickPartPath, type PartFile, PLAIN_STYLE, roadBalance, roadJob, surfaceJob, type RoadSettings, terrainHeights, terrainInterrupt, terrainUpdate, type NamedRoad, type NamedSurface, type P2, type P3, type SurfaceStyle, type Choice, type Edit, type EditTool, type Message, type Pick, type Road, type Route, type Section, type Shade, type Source, type TerrainReport, type TerrainSettings,
  editPick, type RoadReport,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { EMPTY_ROAD, kmAt, movePvi, plainPi, pvisOf, RoadPanel, STEP_OF, type RoadStep, ROAD_STEPS, roadForm, roadSettings, Routes, stationsOf, withRoute, type RoadForm } from "./RoadPanel";
import { area as signedArea } from "./draft";
import type { TerrainBrief } from "./Explorer";
import { hex, PanelHead, useHold, type OnHold } from "./form";
import { RoadView } from "./RoadView";
import { applyFix, BandRows, MoveDiff, RoadPages, RuleStrip, SlopeView, type Bands, type RoadPage, type Strip } from "./RoadPages";
import { SectionChart, valueAt, type ChartHandle } from "./SectionChart";
import { settings as chosen } from "./settings";
import { nextId, surfaceFrom, SurfacePanel, type SurfacePage } from "./SurfacePanel";
import { withUnit } from "./units";

type Point = { x: number; y: number };
export interface TerrainHandle {
  /** Ayarların bütünü; yazılı değerlerden biri geçersizse null. */
  settings(): Promise<TerrainSettings | null>;
  /** Ayarları bütünüyle değiştirir; hesap bitince sonucu döner. */
  put(s: TerrainSettings, again?: boolean): Promise<TerrainReport | null>;
  /** son hesap */
  report(): TerrainReport | null;
  /** çalışılan yolun ekrandaki hesabı */
  road(): Road | null;
  cursor(p: Point | null): void;
  /** araç sürüyorsa ya da yolda yer gösterildiyse doğru */
  click(p: Point): boolean;
  /** Sonuncusu yüzey düzeltmesiyse onu geri alır. */
  undo(): boolean;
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
  /** Yüzey ve yol sekmesinin komutları (`surface…`, `road…`). */
  act(id: string): void;
  /** Sağ tıklanan yerde ne var; aracı süren panel boş döner. */
  what(p: Point): Promise<"point" | "triangle" | "surface" | "pi" | "road" | "">;
  /** Komutun aracını alıp verilen yerde bir kez kullanır. */
  use(id: string, p: Point): void;
  /** Dosyadan okunan yolu ya da yüzeyi projeye ekler. */
  add(p: PartFile): void;
  /** adlı yüzeyi zemin, yolu çalışılan yol yapar */
  pickSurface(id: number): void;
  pickRoad(id: number): void;
  page(p: SurfacePage): void;
}

/** Kesit hattı; `along`, hattın bu haliyle bulunan boy kesittir. */
export interface SectionLine { path: readonly (readonly [number, number])[]; along: Section | null }

interface Props {
  epsg: number;
  ref: Ref<TerrainHandle>;
  open: boolean;
  onClose(): void;
  /** imlecin altındaki zemin kotu */
  onHeight(z: number | null): void;
  /** boy kesitte some noktasına sağ tık */
  onVertical(at: Point): void;
  /** sonuçların proje gezginindeki özeti */
  onBrief(b: TerrainBrief): void;
  /** tıklama ve tuşlar çizim panelinin */
  passive: boolean;
  /** bir araç seçildi: tıklamalar bu panele gelmeli */
  onArm(): void;
  onHold: OnHold;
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
  /** katman adları, belgedeki sırayla (silinen boş) */
  layers: readonly string[];
  /** nokta grupları */
  groups: readonly string[];
  /** seçilen nesneler */
  picked(): readonly number[];
  /** hangi sekme açık */
  onTab(tab: "surface" | "road"): void;
  onMessage(m: Message): void;
  onOverlay(d: Drawing): void;
  /** kayıttaki bir komutu çalıştırır */
  onRun(id: string): void;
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
  /** adsız zeminin eğrileri; aralığı, üçgeni ve boyaması yukarıdadır */
  style: SurfaceStyle;
  surfaces: NamedSurface[];
  road: RoadForm;
  roadId: number;
  roadName: string;
  /** çalışılmayan yollar */
  roads: NamedRoad[];
}
const EMPTY: Form = {
  ground: "", breaklines: true, maxEdge: "", interval: "", reference: "", level: "", boundary: [], showTriangles: false, shade: "none", quality: false,
  edits: [], section: [], station: "", half: "20", style: PLAIN_STYLE, surfaces: [], road: EMPTY_ROAD, roadId: 0, roadName: "", roads: [],
};

const NONE: Source = { kind: "none" };
const parseSource = (s: string): Source => (s ? JSON.parse(s) : NONE);

const sameSource = (a: Source, b: Source) => JSON.stringify(a) === JSON.stringify(b);

const positive = (v: number | null) => v === null || v > 0;
const finite = (v: number | null) => v === null || Number.isFinite(v);

const sameStyle = (a: SurfaceStyle, b: SurfaceStyle) => JSON.stringify(a) === JSON.stringify(b);
/** Zeminin eğri ve boyama ayarı: adlı yüzeyde kendisindedir, adsızda formda. */
function styleOf(f: Form): SurfaceStyle {
  const g = parseSource(f.ground);
  if (g.kind === "named") return f.surfaces.find((s) => s.id === g.id)?.style ?? PLAIN_STYLE;
  const interval = parseNumber(f.interval);
  return { ...f.style, interval: positive(interval) ? interval : null, triangles: f.showTriangles, shade: f.shade };
}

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
    ...(sameStyle(f.style, PLAIN_STYLE) ? {} : { style: f.style }),
    ...(f.surfaces.length ? { surfaces: f.surfaces } : {}),
    ...(f.roadId ? { roadId: f.roadId } : {}),
    ...(f.roadName ? { roadName: f.roadName } : {}),
    ...(f.roads.length ? { roads: f.roads } : {}),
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
    style: s.style ?? PLAIN_STYLE, surfaces: s.surfaces ?? [],
    road: roadForm(s.road), roadId: s.roadId ?? 0, roadName: s.roadName ?? "", roads: s.roads ?? [],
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
const HINTS: Partial<Record<Tool, MessageKey>> = { addPoint: "surfPointAddHint", movePoint: "surfPointMoveHint", addTriangle: "surfTriangleAddHint", break: "surfBreakHint", outer: "surfRingHint", hole: "surfRingHint", hide: "surfRingHint", water: "surfWaterHint", legend: "surfLegendHint" };
type Tool = EditTool | "section" | "moveSection" | "road" | "movePi" | "break" | "outer" | "hole" | "hide" | "water" | "legend" | "spot";
const PICKS: ReadonlySet<string> = new Set(["setZ", "flip", "removeVertex", "removeTriangle", "movePoint", "addTriangle"]);
const editTool = (t: Tool | null): t is EditTool => !!t && PICKS.has(t);
/** tıklayarak hat çizen araçlar */
const drawing = (t: Tool | null) => t === "section" || t === "road" || t === "break" || t === "outer" || t === "hole" || t === "hide";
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

export function TerrainPanel({ epsg, ref, open, onClose, onHeight, onBrief, onVertical, passive, onArm, onHold, onSection, onSpot, revision, frozen, path, canvas, dock, onOverlay, onRun, onUpdate, onOutdated, onMessage, roadView, onRoadView, onSheets, onDrawn, file, initial, onWork, layers, groups, picked, onTab }: Props) {
  const [choices, setChoices] = useState<Choice[] | null>(null);
  const [form, setForm] = useState(EMPTY);
  const [report, setReport] = useState<TerrainReport | null>(null);
  /** panel açılmadan bir komut ayarları istedi */
  const [awake, setAwake] = useState(false);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const [tool, setTool] = useState<Tool | null>(null);
  const [tab, showTab] = useState<"surface" | "road">("surface");
  const setTab = (k: "surface" | "road") => (showTab(k), onTab(k));
  /** yüzey sekmesinde açık iş */
  const [page, setPage] = useState<SurfacePage>("");
  /** yol sekmesinde açık iş; uygunluk bantları ve şev şeridi */
  const [roadPage, setRoadPage] = useState<RoadPage>("");
  const [roadStep, showRoadStep] = useState<RoadStep>(() => (ROAD_STEPS as readonly string[]).includes(localStorage.getItem("yolAdim") ?? "") ? (localStorage.getItem("yolAdim") as RoadStep) : "project");
  /** Adımın alttaki bölmesi de gelir: profilde boy kesit, Brükner'de kütle eğrisi. */
  const setRoadStep = (s: RoadStep) => {
    showRoadStep(s);
    localStorage.setItem("yolAdim", s);
    if (s === "profile") setChart("profile");
    if (s === "mass") setChart("mass");
    // gösterilecek kesit yoksa yolun başındaki
    if (s === "cross" && !form.road.station) setForm((f) => ({ ...f, road: { ...f.road, station: formatExact(f.road.base) } }));
  };
  /** bantlar, hesaplandıkları raporla: sorunları onun sırasıyla gösterirler */
  const [banded, setBanded] = useState<{ bands: Bands; of: RoadReport } | null>(null);
  const bands = banded?.bands ?? [];
  const wrong = useMemo(() => banded?.bands.find((b) => b.band === "vertical")?.cells.filter((c) => c.severity === "error").map((c) => [c.s0, c.s1] as const), [banded]);
  const [strip, setStrip] = useState<Strip | null>(null);
  const [water, setWater] = useState<{ path: P3[]; length: number; drop: number } | null>(null);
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
  const work = useRef({ live: true, /** kaynaklar okundu; hesabın bitmesini bekleyenler; son sonuç */ known0: false, waiting: [] as (() => void)[], last: null as TerrainReport | null, putting: false, /** son yüzey düzeltmesi sırasındaki çizim adımı: Ctrl+Z önce onu alır */ edited: -1, /** yeni yüzey hazır olunca görünüme gelsin; yüzeyin kutusu */ reveal: false, box: null as Drawing["view"], kept: false, open, passive, sources: -1, begun: false, frozen: "", wanted: null as TerrainSettings | null, running: false, at: null as Point | null, asking: false, picking: false,
    /** eklenen, henüz sonucu görülmeyen düzeltme */
    fresh: -1,
    revision,
    /** son hesabın kesit hattı dışındaki ayarları */
    known: "",
    /** yüzey kuruldu: imleç kotu panel kapalıyken de okunur */
    built: false,
    draft: [] as [number, number][],
    hover: null as Pick | null,
    /** taşınacak köşe ya da yeni üçgenin seçilen köşeleri */
    held: [] as Pick[],
    /** açık sayfanın çizimden beklediği nokta */
    asked: null as ((p: P2) => void) | null,
    /** kaynaklar okununca yapılacak komut */
    pending: "",
    /** kesit grafiklerinde imlecin planda gösterilen yeri */
    spot: null as [number, number] | null,
    /** taşınan some noktası */
    moving: -1,
    /** taşınan kesit hattı: köşenin sırası (−1: bütünü), tutulduğu yer ve eski hali */
    grip: null as { i: number; from: Point; line: [number, number][] } | null,
    /** yolun km ve ana nokta etiketleri: yeri, yazısı ve semti */
    ticks: [] as { at: [number, number]; label: string; main: boolean; turn: number }[],
    tool, vertex, form, tab, road, water, report: report?.road ?? null,
  });
  Object.assign(work.current, { revision, open, passive, tool, vertex, form, tab, road, water, report: report?.road ?? null });

  // bantlar ve şerit, hesaplanan yolla birlikte yenilenir
  useEffect(() => {
    if (!road?.axis.length) return setBanded(null), setStrip(null);
    let live = true;
    const of = work.current.report!;
    // çekirdek bu arada daha yeni yola geçmiş olabilir: raporda olmayan sorun gösterilmez
    const known = (b: Bands): Bands => b.map((r) => ({ ...r, cells: r.cells.map((c) => ({ ...c, issues: c.issues.filter((k) => k < of.issues.length) })) }));
    roadJob<Bands>({ do: "bands" }).then((b) => live && setBanded({ bands: known(b), of }), () => live && setBanded(null));
    roadJob<Strip>({ do: "slopes" }).then((b) => live && setStrip(b), () => live && setStrip(null));
    return () => void (live = false);
  }, [road]);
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
    if (c.open || c.road) {
      const { section, station, half, boundary } = c.form;
      if (c.open && boundary.length && c.tab === "surface") s.shapes.push({ points: boundary, color: BOUNDARY, closed: true, dashed: true });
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
          s.marks.push({ at: [k.at[0] + across[0] * 1.5, k.at[1] + across[1] * 1.5], color: k.main ? HIGHLIGHT : AXIS, label: k.label, plain: true, mono: true, start: true, sparse: true, other: k.main ? [k.at[0] - across[0] * 1.5, k.at[1] - across[1] * 1.5] : undefined });
        }
        const start = c.form.road.base;
        const p = c.open && c.tab === "road" && c.road.cross && parseNumber(c.form.road.station);
        const q = p === null || p === false || !Number.isFinite(p) ? null : along(c.road.axis, Math.max(start, p), c.road.stations);
        const d = c.road.cross?.referenceD;
        if (q && d?.length) s.shapes.push({ points: [aside(q, d[0]), aside(q, d[d.length - 1])], color: LINE });
      }
      if (c.open && c.tab === "road" && c.tool !== "road") {
        const pis = c.form.road.pis.map((p, i): [number, number] => (i === c.moving && at ? at : [p.x, p.y]));
        s.shapes.push({ points: pis, color: TANGENT });
        pis.forEach((at, i) => s.marks.push({ at, color: i === c.moving ? HIGHLIGHT : TANGENT }));
        if (c.spot) s.marks.push({ at: c.spot, color: HIGHLIGHT });
      }
      if (c.open && drawing(c.tool)) {
        s.shapes.push({ points: at ? [...c.draft, at] : c.draft, color: LINE });
        for (const at of c.draft) s.marks.push({ at, color: LINE });
      } else if (c.open && section.length && c.tab === "surface") {
        s.shapes.push({ points: section, color: LINE });
        const [d, h] = [parseNumber(station), parseNumber(half)];
        const p = d === null || !Number.isFinite(d) ? null : along(section, d);
        if (p && h && h > 0) s.shapes.push({ points: [aside(p, -h), aside(p, h)], color: LINE });
        if (c.spot) s.marks.push({ at: c.spot, color: HIGHLIGHT });
      }
      if (c.open && c.tab === "surface") {
        const g = parseSource(c.form.ground);
        const own = g.kind === "named" ? c.form.surfaces.find((s) => s.id === g.id) : undefined;
        if (own?.outer?.length) s.shapes.push({ points: own.outer, color: BOUNDARY, closed: true });
        for (const points of [...(own?.holes ?? []), ...(own?.hide ?? [])]) s.shapes.push({ points, color: "#ff8a3d", closed: true, dashed: true });
        if (c.water) s.shapes.push({ points: c.water.path.map((p): P2 => [p[0], p[1]]), color: "#4f9de0", width: 2 });
        if (c.held.length) s.shapes.push({ points: [...c.held.map((p): P2 => [p.x, p.y]), ...(at ? [at] : [])], color: HIGHLIGHT, dashed: true, closed: c.held.length > 1 });
      }
      for (const pick of [c.hover, c.vertex, ...c.held]) {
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
    Object.assign(work.current, { draft: [], hover: null, held: [], moving: -1, grip: null, tool: next });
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
  /** Zemine sıradaki düzeltmeler. */
  const addEdits = (list: readonly Omit<Edit, "source">[]) => {
    setNote("");
    work.current.edited = work.current.revision;
    setForm((f) => ({ ...f, edits: [...f.edits, ...list.map((e) => ({ ...e, source: parseSource(f.ground) }))] }));
  };
  /** Zemin adlı değilse önce adlı yüzey yapar; düzeltmeleri de ona geçer. */
  const changeSurface = (change: (s: NamedSurface) => Partial<NamedSurface>) => setForm((f) => {
    const g = parseSource(f.ground);
    if (g.kind === "named") return { ...f, surfaces: f.surfaces.map((s) => (s.id === g.id ? { ...s, ...change(s) } : s)) };
    if (g.kind === "none") return f;
    const made = surfaceFrom(f.surfaces, g, nameOf(f.ground) || t("surfNewName", String(nextId(f.surfaces))), { breaklines: f.breaklines, maxEdge: positive(parseNumber(f.maxEdge)) ? (parseNumber(f.maxEdge) ?? 0) : 0, style: styleOf(f), fit: false });
    const source: Source = { kind: "named", id: made.id };
    return { ...f, ground: JSON.stringify(source), surfaces: [...f.surfaces, { ...made, ...change(made) }], edits: f.edits.map((e) => (sameSource(e.source, g) ? { ...e, source } : e)) };
  });
  const newSurface = (inputs?: NamedSurface["inputs"], name?: string) => setForm((f) => {
    const made = surfaceFrom(f.surfaces, NONE, name ?? t("surfNewName", String(nextId(f.surfaces))), { inputs: inputs ?? [{ kind: "points", layer: null }], style: { ...PLAIN_STYLE, triangles: true } });
    work.current.reveal = true;
    return { ...f, ground: JSON.stringify({ kind: "named", id: made.id } satisfies Source), surfaces: [...f.surfaces, made], edits: f.edits };
  });
  /** Çizimde ne varsa ondan: kotlu nokta yoksa hazır üçgen. */
  const firstInputs = (): NamedSurface["inputs"] => [{ kind: choices?.length && !choices.some((c) => c.source.kind === "points") ? "triangles" : "points", layer: null }];
  /** Yüzeyin bütünü görünüme gelir. */
  const goTo = () => {
    const b = work.current.box;
    if (b) canvas.current?.frame([[b.x0, b.y0], [b.x1, b.y1]]);
  };
  const setStyle = (style: SurfaceStyle) => setForm((f) => {
    const g = parseSource(f.ground);
    if (g.kind === "named") return { ...f, surfaces: f.surfaces.map((s) => (s.id === g.id ? { ...s, style } : s)) };
    return { ...f, style: { ...style, interval: null, triangles: false, shade: "none" }, interval: formatExact(style.interval), showTriangles: style.triangles, shade: style.shade };
  });
  /** Seçilen kapalı çizgiler; yoksa neden söylenir. */
  const rings = async (): Promise<P2[][]> => {
    const ids = picked();
    if (!ids.length) return [];
    return surfaceJob<P2[][]>({ do: "rings", ids }).catch((e) => (setNote(errorText(e)), []));
  };
  const zone = async (key: "outer" | "holes" | "hide", tool: Tool) => {
    const list = await rings();
    if (!list.length) return choose(work.current.tool === tool ? null : tool);
    putZone(key, list);
  };
  const putZone = (key: "outer" | "holes" | "hide", list: P2[][]) => changeSurface((s) => (key === "outer" ? { outer: list[0] } : { [key]: [...(s[key] ?? []), ...list] }));
  const addBreaks = async (lines: P3[][]) => changeSurface((s) => ({ breaks: [...(s.breaks ?? []), ...lines] }));
  const pickRoad = (id: number) => setForm((f) => {
    const next = f.roads.find((r) => r.id === id);
    if (!next) return f;
    const now = roadSettings(f.road);
    // yarım yazılmış ayar atılmasın: önce düzeltilmeli
    if (now === undefined) return f;
    const rest = f.roads.filter((r) => r.id !== id);
    return { ...f, road: roadForm(next.road), roadId: next.id, roadName: next.name, roads: now ? [...rest, { id: f.roadId, name: f.roadName, road: now }].sort((a, b) => a.id - b.id) : rest };
  });
  /** Bütün yollar; yarım yazılmış ayar varken null. */
  const allRoads = (f = work.current.form): NamedRoad[] | null => {
    const now = roadSettings(f.road);
    return now === undefined ? null : [...f.roads, ...(now ? [{ id: f.roadId, name: f.roadName, road: now }] : [])].sort((a, b) => a.id - b.id);
  };
  const putRoads = (list: NamedRoad[], current: number) => setForm((f) => {
    const now = list.find((r) => r.id === current);
    return { ...f, road: now ? roadForm(now.road) : EMPTY_ROAD, roadId: current, roadName: now?.name ?? "", roads: list.filter((r) => r.id !== current) };
  });
  const freeRoad = (list: NamedRoad[]) => (list.length ? Math.max(...list.map((r) => r.id)) + 1 : 0);
  /** Verilen eksenle yeni yol: kesit ayarları çalışılandan, km'ye bağlı olanlar boş. */
  const newRoute = (pis: Partial<RoadSettings["pis"][number]>[], name = "") => {
    const list = allRoads();
    if (!list) return setNote(t("roadHalf"));
    const { road } = work.current.form;
    const f: RoadForm = { ...road, pis: pis.map((p) => ({ ...plainPi(p.x ?? 0, p.y ?? 0), ...Object.fromEntries((["r", "ls", "ls2", "r2", "lm", "la", "e", "e2"] as const).map((k) => [k, formatExact(p[k] ?? null)])) })), start: "", base: 0, equations: [], pvis: [], laneChanges: [], station: "", more: { ...road.more, types: [], limits: [], fixed: [], links: [], depots: [] } };
    const made = roadSettings(f);
    if (!made) return setNote(t("roadHalf"));
    const id = freeRoad(list);
    putRoads([...list, { id, name, road: made }], id);
    say(t("roadTaken", formatCount(pis.length)));
  };
  /** Panelin bir bölümünü açıp gösterir. */
  const showPart = (key: string) => {
    setRoadPage("");
    if (roadStep !== "all") setRoadStep(STEP_OF[key] ?? roadStep);
    // sayfa kapanınca panel yeniden kurulur
    setTimeout(() => {
      const e = document.querySelector<HTMLElement>(`[data-part~="${key}"]`);
      if (e instanceof HTMLDetailsElement) e.open = true;
      e?.scrollIntoView({ block: "start" });
      e?.querySelector<HTMLElement>("input, select, button")?.focus({ preventScroll: true });
    }, 60);
  };
  const roadAct = async (id: string) => {
    setTab("road");
    const c = work.current;
    const page = ({ roadVertical: "vertical", roadFixLevel: "fixed", roadParts: "parts", roadSlopes: "slopes", roadTypes: "types", roadLink: "link", roadSplit: "split", roadJoin: "join", roadOptions: "options", roadDepots: "depots", roadAsBuilt: "asBuilt", roadExpropriate: "expropriate", roadZero: "zero", roadFit: "fit", roadThrough: "through" } as Record<string, RoadPage>)[id];
    if (page) return choose(null), page === "vertical" && setChart("profile"), setRoadPage(page);
    const part = ({ roadCurve: "curve", roadCurve2: "curve", roadSuper: "super", roadWidening: "super", roadGrade: "grade", roadSection: "template", roadDitch: "slope", roadLanes: "lanes", roadStations: "stations", roadCheck: "check", roadVolume: "volume", roadPavement: "layers" } as Record<string, string>)[id];
    if (id === "roadGrade" || id === "roadProfile") setChart("profile");
    if (id === "roadSight") return setChart("sight"), showPart("check");
    if (id === "roadMass") return setChart("mass"), showPart(roadStep === "all" ? "volume" : "mass");
    if (part) return choose(null), showPart(part);
    if (id === "roadSave") return void savePart(true);
    switch (id) {
      case "roadNew": {
        const list = allRoads();
        if (!list) return setNote(t("roadHalf"));
        // boş duran yol varsa ona çizilir
        if (c.form.road.pis.length) setForm((f) => ({ ...f, road: { ...f.road, pis: [], pvis: [], start: "", base: 0, equations: [], laneChanges: [], station: "", more: { ...f.road.more, types: [], limits: [], fixed: [], links: [], depots: [] } }, roadId: freeRoad(list), roadName: "", roads: list }));
        return setRoadPage(""), choose("road");
      }
      case "roadDraw": return setRoadPage(""), choose(c.tool === "road" ? null : "road");
      case "roadIp": return setRoadPage(""), choose(c.tool === "movePi" ? null : "movePi");
      case "roadProfile": return setRoadPage("");
      case "roadImport": return void importRoute();
      case "roadFromLines": {
        const ids = picked();
        const build = (ids: readonly number[]) => roadJob<{ pis: RoadSettings["pis"] }>({ do: "fromLines", ids }).then((r) => newRoute(r.pis), (e) => say(errorText(e), true));
        if (ids.length) return build(ids);
        // seçili çizgi yoksa plandan gösterilir
        c.asked = (p) => {
          void editPick(p[0], p[1], 10 * (canvas.current?.pixel() ?? 1), Array(layers.length + 1).fill(true)).then((id) => (id === null ? setNote(t("roadPickMiss")) : (setNote(""), choose(null), void build([id]))));
        };
        return choose("spot"), setNote(t("roadPickFirst"));
      }
      case "roadDelete": {
        const list = (allRoads() ?? c.form.roads).filter((r) => r.id !== c.form.roadId).map((r) => ({ ...r, road: { ...r.road, links: r.road.links?.filter((l) => l.road !== c.form.roadId) } }));
        return choose(null), setRoadPage(""), putRoads(list, list[0]?.id ?? 0);
      }
      case "roadBalance":
        return roadBalance(null).then((b) => {
          const was = c.form.road.pvis;
          setRoadForm({ pvis: b.pvis.map((q, k) => ({ ...(was[k] ?? { l: formatExact(q.l) }), s: formatExact(q.s), z: formatExact(q.z) })) });
          say(t("roadBalanced", formatNumber(b.by, 2)));
        }, (e) => say(errorText(e), true));
    }
  };
  const pickSurface = (id: number) => {
    setTab("surface");
    choose(null);
    setForm((f) => ({ ...f, ground: id ? JSON.stringify({ kind: "named", id } satisfies Source) : f.ground }));
  };
  const say = (text: string, bad = false) => onMessage({ kind: bad ? "error" : "done", title: t("terrain"), text });
  const surfaceAct = async (id: string) => {
    const f = work.current.form;
    const style = styleOf(f);
    const tools: Record<string, Tool> = { surfaceFlip: "flip", surfaceTriangleAdd: "addTriangle", surfaceTriangleRemove: "removeTriangle", surfaceSetZ: "setZ", surfacePointAdd: "addPoint", surfacePointRemove: "removeVertex", surfacePointMove: "movePoint", surfaceLegend: "legend" };
    const pages: Record<string, SurfacePage> = { surfaceRepair: "repair", surfaceCheck: "check", surfaceSuspect: "suspect", surfaceCompare: "compare", surfaceEdits: "edits", surfaceContours: "style", surfaceStyle: "style", surfaceSimplify: "simplify", surfaceRaise: "raise", surfaceGrade: "grade", surfaceSmooth: "style" };
    setTab("surface");
    if (tools[id]) return setPage(""), choose(work.current.tool === tools[id] ? null : tools[id]);
    if (pages[id]) return choose(null), setPage(pages[id]);
    const shade = (v: Shade) => setStyle({ ...style, shade: style.shade === v ? "none" : v });
    switch (id) {
      case "surfaceNew": return choose(null), newSurface(firstInputs()), setPage("data");
      case "surfaceGo": return goTo();
      case "surfaceAdd": case "surfaceEdge": return choose(null), changeSurface(() => ({})), setPage("data");
      case "surfaceFit": return changeSurface((s) => ({ fit: !s.fit }));
      case "surfaceMerge": {
        const g = parseSource(f.ground);
        const other = f.surfaces.find((s) => g.kind !== "named" || s.id !== g.id);
        if (g.kind !== "named" || !other) return setNote(t("surfMergeNeed"));
        return newSurface([{ kind: "surface", id: g.id }, { kind: "surface", id: other.id }], t("surfMerged")), setPage("data");
      }
      case "surfaceDelete": return setForm((f) => {
        const g = parseSource(f.ground);
        if (g.kind !== "named") return { ...f, ground: "" };
        const surfaces = f.surfaces.filter((s) => s.id !== g.id).map((s) => ({ ...s, inputs: s.inputs.filter((i) => i.kind !== "surface" || i.id !== g.id) }));
        const first = surfaces[0] ? JSON.stringify({ kind: "named", id: surfaces[0].id }) : choices?.length ? JSON.stringify(choices[0].source) : "";
        const gone = JSON.stringify(g);
        return { ...f, surfaces, ground: first, reference: f.reference === gone ? "" : f.reference, edits: f.edits.filter((e) => !sameSource(e.source, g)) };
      });
      case "surfaceBreak": {
        const ids = picked();
        if (!ids.length) return choose(work.current.tool === "break" ? null : "break");
        const g = parseSource(f.ground);
        return surfaceJob<P3[][]>({ do: "lines", ids, id: g.kind === "named" ? g.id : null }).then((l) => (addBreaks(l), say(t("surfBreaksAdded", formatCount(l.length)))), (e) => setNote(errorText(e)));
      }
      case "surfaceBreakClear": return changeSurface(() => ({ breaks: [] }));
      case "surfaceOuter": return zone("outer", "outer");
      case "surfaceOuterClear": return changeSurface(() => ({ outer: [] }));
      case "surfaceHole": return zone("holes", "hole");
      case "surfaceHide": return zone("hide", "hide");
      case "surfaceHoleClear": return changeSurface(() => ({ holes: [], hide: [] }));
      case "surfaceHalf": return setStyle({ ...style, half: !style.half });
      case "surfaceLabels": return setStyle({ ...style, labels: !style.labels });
      case "surfaceSlope": return shade("slope");
      case "surfaceAspect": return shade("aspect");
      case "surfaceLevels": return shade("level");
      case "surfaceWater": return setPage("water"), choose("water");
      case "surfaceStats": return choose(null), setPage(""), void document.querySelector("#yuzey-ozet")?.scrollIntoView();
      case "surfaceSave": return void savePart(false);
      case "surfaceDraw": return surfaceJob<{ count: number }>({ do: "contours" }).then(async (r) => (await onDrawn(), say(t("surfDrawn", formatCount(r.count)))), (e) => say(errorText(e), true));
    }
  };
  useHold(open && !passive && !!tool, () => choose(null), onHold);
  const click = async (p: Point) => {
    const c = work.current;
    const { tool } = c;
    if (!c.open || c.passive) return;
    if (!tool) {
      const at = chosen().follow && c.tab === "road" && c.road ? nearest(c.road.axis, p, c.road.stations) : null;
      if (at) setRoadForm({ station: formatPlain(at.s, 2) });
      return;
    }
    if (tool === "spot") return void c.asked?.([p.x, p.y]);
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
    if (tool === "water" || tool === "legend") {
      const g = parseSource(c.form.ground);
      try {
        if (tool === "water") return setWater(await surfaceJob({ do: "water", id: g.kind === "named" ? g.id : null, x: p.x, y: p.y }));
        await surfaceJob({ do: "legend", at: [p.x, p.y], row: 20 * canvas.current!.pixel(), title: nameOf(c.form.ground) });
        choose(null);
        return void onDrawn();
      } catch (e) {
        return setNote(errorText(e));
      }
    }
    if (tool === "addPoint") {
      const found = await terrainPick(tool, p.x, p.y, 0).catch(() => null);
      if (!found) return setNote(t("surfOutsideHere"));
      setNote("");
      setVertex(found);
      return setNewZ(formatPlain(found.z, 3));
    }
    if (tool === "movePoint" && c.held.length) {
      const { x, y, z } = c.held[0];
      c.held = [];
      return addEdits([{ tool, x, y, z: null, to: [[p.x, p.y]] }]), void z;
    }
    if (!editTool(tool)) return;
    const found = await terrainPick(tool, p.x, p.y, REACH * canvas.current!.pixel()).catch(() => null);
    if (!c.live || c.tool !== tool) return;
    if (!found) return setNote(t("terrainNothing"));
    if (tool === "movePoint") return (c.held = [found]), setNote(""), paint();
    if (tool === "addTriangle") {
      if (c.held.some((q) => q.x === found.x && q.y === found.y)) return;
      c.held.push(found);
      setNote("");
      if (c.held.length < 3) return paint();
      const to = c.held.map((q): P2 => [q.x, q.y]);
      c.held = [];
      return addEdits([{ tool, x: to[0][0], y: to[0][1], z: null, to }]);
    }
    if (tool !== "setZ") return addEdit(tool, found, null);
    setNote("");
    setVertex(found);
    setNewZ(formatPlain(found.z, 3));
  };
  const finish = () => {
    const c = work.current;
    if (!c.open || c.passive || !c.tool) return;
    if (c.tool === "break" && c.draft.length > 1) {
      const line = c.draft;
      void terrainHeights(line).then((z) => {
        if (z.some((v) => v === null)) return setNote(t("surfOutsideHere"));
        void addBreaks([line.map((q, i): P3 => [q[0], q[1], z[i]!])]);
      });
    } else if ((c.tool === "outer" || c.tool === "hole" || c.tool === "hide") && c.draft.length > 2) putZone(c.tool === "hole" ? "holes" : c.tool, [c.draft]);
    else if ((c.tool === "section" || c.tool === "road") && c.draft.length > 1) {
      const section = c.draft;
      let length = 0;
      for (let i = 1; i < section.length; i++) length += Math.hypot(section[i][0] - section[i - 1][0], section[i][1] - section[i - 1][1]);
      const station = formatPlain(length / 2, 2);
      if (c.tool === "section") setForm((f) => ({ ...f, section, station }));
      else {
        const pis = section.map(([x, y]) => plainPi(x, y));
        setForm((f) => ({ ...f, road: { ...f.road, pis, start: "", base: 0, equations: [], pvis: [], laneChanges: [], station, more: { ...f.road.more, types: [], limits: [], fixed: [], links: [], depots: [] } } }));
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
    if (vertex && v !== null && Number.isFinite(v)) addEdit(tool === "addPoint" ? "addPoint" : "setZ", vertex, v);
  };

  const actions = useRef({ finish, undo, choose, click });
  actions.current = { finish, undo, choose, click };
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
      }
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [open]);

  // alttaki bölmenin ne gösterdiği (`style.css`); `:has()` her satır değişiminde bütün ekranı yeniden hesaplatırdı
  useLayoutEffect(() => {
    const center = dock?.closest<HTMLElement>(".center");
    if (!center) return;
    const shown = dock!.querySelector(".slopeview") ? "slope" : dock!.querySelector(".roadmain") ? "road" : !dock!.childElementCount && open && tab === "surface" && page ? "page" : "";
    if ((center.dataset.shown ?? "") !== shown) center.dataset.shown = shown;
  });
  const settle = () => {
    const c = work.current;
    if (c.running || c.wanted) return;
    c.waiting.splice(0).forEach((f) => f());
  };
  /** Kaynaklar okununca: panel hiç açılmadıysa zemin kendiliğinden seçilmez. */
  const ready = async () => {
    const c = work.current;
    if (c.known0) return;
    if (!initial) c.begun = true;
    flushSync(() => setAwake(true));
    for (let k = 0; !c.known0 && c.live && k < 600; k++) await new Promise((r) => setTimeout(r, 20));
  };
  useImperativeHandle(ref, () => ({
    async settings() {
      await ready();
      return settingsOf(work.current.form);
    },
    async put(s, again) {
      await ready();
      const c = work.current;
      const now = settingsOf(c.form);
      if (now && JSON.stringify(now) === JSON.stringify(settingsOf(formOf(s)))) {
        // çizim değiştiyse kaynak nesneler de değişmiştir
        if (again) void compute(now);
        if (c.running || c.wanted) await new Promise<void>((r) => c.waiting.push(r));
        return c.last;
      }
      Object.assign(c, { begun: true, kept: true });
      const f = formOf(s);
      const wait = new Promise<void>((r) => c.waiting.push(r));
      c.putting = true;
      flushSync(() => setForm(f));
      c.putting = false;
      // hesaplanacak bir şey kalmadıysa beklenmez
      setTimeout(settle, 0);
      await wait;
      return c.last;
    },
    report: () => work.current.last,
    road: () => work.current.road,
    async what(p) {
      const c = work.current;
      if (!c.open || c.tool) return "";
      const reach = REACH * canvas.current!.pixel();
      if (c.tab === "road") {
        if (c.form.road.pis.some((q) => Math.hypot(q.x - p.x, q.y - p.y) <= reach)) return "pi";
        return "road";
      }
      if (parseSource(c.form.ground).kind === "none") return "surface";
      const pick = (tool: EditTool) => terrainPick(tool, p.x, p.y, reach).catch(() => null);
      return (await pick("setZ")) ? "point" : (await pick("removeTriangle")) ? "triangle" : "surface";
    },
    use(id, p) {
      void (id.startsWith("road") ? roadAct(id) : surfaceAct(id));
      window.setTimeout(() => void actions.current.click(p), 60);
    },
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
    click(p) {
      const c = work.current;
      void click(p);
      return !!c.tool || (chosen().follow && c.tab === "road" && !!c.road);
    },
    undo() {
      const c = work.current;
      if (!c.open || c.passive || c.tab !== "surface" || !c.form.edits.length || (!c.tool && c.edited !== c.revision)) return false;
      undo();
      return true;
    },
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
    act: (id) => {
      // panel ilk kez açılıyor: zemin seçilince
      if (!choices || (!work.current.begun && choices.length)) return void (work.current.pending = id);
      if (id.startsWith("surface")) void surfaceAct(id);
      else if (id.startsWith("road")) void roadAct(id);
    },
    add,
    pickSurface: (id) => (setPage(""), pickSurface(id)),
    pickRoad: (id) => (setTab("road"), choose(null), setRoadPage(""), pickRoad(id)),
    page: (p) => (setTab("surface"), choose(null), p === "data" && changeSurface(() => ({})), setPage(p)),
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

  /** Yalnız yolu ya da yüzeyi, kendi dosyasına. */
  const savePart = async (road: boolean) => {
    const f = form;
    const g = parseSource(f.ground);
    const own = g.kind === "named" ? f.surfaces.find((k) => k.id === g.id) : undefined;
    const value = road ? roadSettings(f.road) : { ...(own ?? { name: t("surfNewName", "1") }), edits: f.edits.filter((e) => sameSource(e.source, g)) };
    if (!value || (!road && !s)) return say(t(road ? "partNoRoad" : "partNoSurface"), true);
    const name = road ? f.roadName || t("roadUnnamed", String(f.roadId + 1)) : own?.name || t("surfNewName", "1");
    try {
      const target = await pickPartPath(road ? "road" : "surface", name);
      if (!target) return;
      await partSave(target, road ? "road" : "surface", name, epsg, value);
      onMessage({ kind: "done", title: t("saved", fileName(target)), text: t("partSaved", name) });
    } catch (e) {
      onMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    }
  };
  /** Aynı adlısı varsa sonuna numara gelir. */
  const freeName = (name: string, list: readonly { name: string }[]) => {
    let out = name;
    for (let k = 2; list.some((o) => o.name === out); k++) out = `${name} (${k})`;
    return out;
  };
  const add = (p: PartFile) => {
    if (p.kind === "surface") return setTab("surface"), newSurface([{ kind: "triangles", layer: p.layer }], freeName(p.name, form.surfaces));
    const list = allRoads() ?? form.roads;
    const id = freeRoad(list);
    setTab("road");
    putRoads([...list, { id, name: freeName(p.name, list), road: p.value as unknown as RoadSettings }], id);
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
        c.last = r;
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
          c.box = r.surface ? d.view : null;
          if (c.live) onOverlay(d);
          if (c.live && c.reveal && c.box) goTo();
          if (r.surface) c.reveal = false;
        }
      }
    } catch (e) {
      if (c.live) setError(errorText(e));
    } finally {
      c.running = false;
      settle();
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
    // panel kapalıyken de yüzey plandadır: çizim değişince yenilenir
    if ((!open && !awake && !work.current.kept && (choices ? was === frozen : !initial)) || work.current.sources === revision) return;
    [work.current.sources, work.current.frozen] = [revision, frozen];
    terrainChoices().then(
      (list) => {
        if (!work.current.live) return;
        // bu sırada yine düzenlendi
        if (work.current.sources !== revision) return;
        setChoices(list);
        work.current.known0 = true;
        if (work.current.begun) {
          if (initial && !choices && !begun) setForm(formOf(initial));
          return;
        }
        work.current.begun = !!initial || !!list.length;
        if (initial && !choices) setForm(formOf(initial));
        else if (list.length) setForm((f) => ({ ...fresh(list), boundary: f.boundary }));
      },
      (e) => work.current.live && setError(errorText(e)),
    );
  }, [open, revision, frozen, awake]);

  function nameOf(s: string) {
    if (s && s !== "level") {
      const g = parseSource(s);
      if (g.kind === "named") return form.surfaces.find((f) => f.id === g.id)?.name ?? "";
    }
    const c = s && s !== "level" && choices?.find((c) => JSON.stringify(c.source) === s);
    return c ? c.layer || t("terrainAll") : "";
  }
  const level = form.reference === "level" ? parseNumber(form.level) : null;
  useEffect(() => {
    onBrief({
      ground: report?.surface ? nameOf(form.ground) : "",
      reference: level !== null && Number.isFinite(level) ? t("explorerPlatform", `${level >= 0 ? "+" : ""}${formatNumber(level, 2)}`) : nameOf(form.reference),
      net: report?.volume?.area ? report.volume.cut - report.volume.fill : null,
      volume: report?.volume?.area ? { cut: report.volume.cut, fill: report.volume.fill, area: report.volume.area } : null,
      road: report?.road && !report.road.problems.length ? { length: report.road.length, net: report.road.cut - report.road.fill } : null,
      surfaces: form.surfaces.map((f) => ({ id: f.id, name: f.name, points: report?.surfaces.find((r) => r.id === f.id)?.info?.vertices ?? 0, breaks: f.breaks?.length ?? 0, outer: !!f.outer?.length, edits: form.edits.filter((e) => e.source.kind === "named" && e.source.id === f.id).length })),
      roads: [...form.roads.map((r) => ({ id: r.id, name: r.name })), ...(form.road.pis.length ? [{ id: form.roadId, name: form.roadName }] : [])].sort((a, b) => a.id - b.id).map((r) => {
        const q = report?.roads.find((q) => q.id === r.id);
        return { id: r.id, name: r.name || t("roadUnnamed", String(r.id + 1)), length: q && !q.problems.length ? q.length : null, net: q && !q.problems.length ? q.cut - q.fill : null };
      }),
      surfaceId: ((g) => (g.kind === "named" ? g.id : 0))(parseSource(form.ground)), roadId: form.roadId, roadName: form.road.pis.length ? form.roadName || t("roadUnnamed", String(form.roadId + 1)) : "",
    });
  }, [report, form.surfaces, form.edits, form.roads, form.roadName]);

  /** yüzey kurulabilir: çizimde kotlu nokta ya da üçgen var ya da adlı yüzey açılmış */
  const able = !!choices && (choices.length > 0 || form.surfaces.length > 0 || form.road.pis.length > 0 || form.roads.length > 0);
  const settings = settingsOf(form);
  useEffect(() => {
    const id = work.current.pending;
    if (!choices || !id) return;
    work.current.pending = "";
    void surfaceAct(id);
  }, [choices]);
  const key = settings && JSON.stringify(settings);
  // boyamadan önce: hemen ardından basılan Ctrl+S eski ayarı kaydetmesin
  useLayoutEffect(() => {
    // yüzey kaynağı olmayan çizimde projeden gelen çalışma olduğu gibi kalır
    if (choices && able) onWork((choices.length && key === written(fresh(choices))) || (!choices.length && key === written(EMPTY)) ? "" : key);
    work.current.kept = !!initial || form.surfaces.length > 0 || form.road.pis.length > 0;
  }, [choices, key]);
  useEffect(() => {
    // kaynağı donan yüzey kalkar
    if (choices && (able || report) && key) void compute(JSON.parse(key));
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
  const shown = styleOf(form);
  const check = (field: "breaklines" | "quality", label: string) => (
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
  const named = form.surfaces.length > 0 && (
    <optgroup label={t("surfNamed")}>{form.surfaces.map((q) => { const v = JSON.stringify({ kind: "named", id: q.id }); return <option key={v} value={v}>{q.name}</option>; })}</optgroup>
  );
  const isNamed = parseSource(form.ground).kind === "named";
  const options = <>{named}{sources("triangles", t("terrainTriangles"))}{sources("points", t("terrainPoints"))}</>;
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
  const hint = TOOLS.find(([k]) => k === tool)?.[2] ?? (tool ? HINTS[tool] : undefined);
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
  /** Düşey kurpların uçları; kurbu olmayan somede tutamak somenin iki yanındadır. */
  const ends = useMemo(() => {
    const l = report?.road?.pvis ?? [];
    return l.flatMap((p, i) => {
      if (!i || i === l.length - 1) return [];
      const far = Math.max((p.l ?? 0) / 2, Math.min(p.s - l[i - 1].s, l[i + 1].s - p.s) / 12);
      return ([-1, 1] as const).map((k) => ({ i, d: p.s + k * far, z: p.z + ((l[i + k].z - p.z) / Math.abs(l[i + k].s - p.s)) * far }));
    });
  }, [report?.road]);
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
      {able && (
        <div className="tabs" role="tablist">
          {([["surface", "surfaceTab"], ["road", "road"]] as const).map(([k, name]) => (
            <button key={k} role="tab" aria-selected={tab === k} aria-pressed={tab === k} onClick={() => (choose(null), setTab(k))}>{t(name)}</button>
          ))}
        </div>
      )}
      {error && <p className="warn" role="alert">{error}</p>}
      {choices && !able && <><p>{t("terrainNone")}</p><div className="tools"><button onClick={() => void surfaceAct("surfaceNew")}>{t("c_surfaceNew")}</button></div></>}
      {tab === "road" && able && !s && <p className="hint">{t("roadNeedsGround")}</p>}
      {tab === "road" && s && routes.length > 0 && <Routes routes={routes} use={takeRoute} close={() => setRoutes([])} />}
      {tab === "road" && s && roadPage && (
        <RoadPages page={roadPage} onPage={(k) => (choose(null), setRoadPage(k))} form={form.road} set={setRoadForm} report={report.road} lines={report.roads} roads={allRoads(form)} roadId={form.roadId} onRoads={putRoads} onRoute={newRoute}
          layers={layers} surfaces={form.surfaces} picked={picked} ask={(f) => ((work.current.asked = f), f ? choose("spot") : work.current.tool === "spot" && choose(null))} canvas={canvas} bands={bands} strip={strip} onDrawn={onDrawn} onMessage={say} />
      )}
      {tab === "road" && s && !roadPage && (
        <RoadPanel form={form.road} report={report.road} road={road} working={working} tool={tool} choose={choose} table={table} onSave={() => save(true)}
          onImport={importRoute} onView={() => onRoadView(true)} set={setRoadForm} step={roadStep} act={(id) => (id === "roadCross" ? onSheets() : void roadAct(id))} />
      )}
      {tab === "road" && s && road && report.road && <MoveDiff report={report.road} busy={working} key={form.roadId} />}
      {tab === "road" && note && <p className="warn" role="status">{note}</p>}
      {tab === "surface" && able && page && (
        <SurfacePanel onRun={onRun} page={page} onPage={(k) => (choose(null), setPage(k))} ground={parseSource(form.ground)} surfaces={form.surfaces} layers={layers} groups={groups} picked={picked} edits={form.edits} style={styleOf(form)} stamp={report} report={report} canvas={canvas} file={path}
          onSurface={(change) => changeSurface(() => change)} onGround={pickSurface} onStyle={setStyle} onEdits={addEdits} onDropEdit={(i) => setForm((f) => ({ ...f, edits: f.edits.filter((_, k) => k !== i) }))} onDrawn={onDrawn} onMessage={say}
          onRing={async () => (await rings())[0] ?? (setNote(t("surfInsideHint")), null)} heights={terrainHeights} water={water} />
      )}
      {tab === "surface" && page === "data" && isNamed && !working && (s ? (
        <div className="ready" role="status">
          <strong>{t("surfReady")}</strong>
          <p>{t("surfReadyText", formatCount(s.triangles), m2(s.area), `${formatNumber(s.zMin, 2)} – ${m(s.zMax)}`)}</p>
          <label className="check"><input type="checkbox" checked={shown.triangles} onChange={(e) => setStyle({ ...shown, triangles: e.target.checked })} />{t("terrainShowTriangles")}</label>
          <div className="tools">
            <button onClick={goTo}>{t("c_surfaceGo")}</button>
            <button onClick={() => onRun("solid")}>{t("ribbonSolid")}</button>
          </div>
        </div>
      ) : report && (
        <div className="ready">
          <p className="hint">{t("surfNoLevels")}</p>
          <div className="tools"><button onClick={() => onRun("pointLevelText")}>{t("surfLevelsFromText")}</button></div>
        </div>
      ))}
      {tab === "surface" && page && tool && HINTS[tool] && <p className="hint">{t(HINTS[tool])}</p>}
      {tab === "surface" && page && note && <p className="warn" role="status">{note}</p>}
      {tab === "surface" && able && !page && (
        <>
          <label className="field">
            {t("terrainGround")}
            <select value={form.ground} onChange={(e) => set({ ground: e.target.value })}>
              <option value="">{t("terrainOff")}</option>
              {options}
            </select>
          </label>
          <div className="tools">
            <button onClick={() => void surfaceAct("surfaceNew")}>{t("c_surfaceNew")}</button>
            <button disabled={!form.ground} onClick={() => void surfaceAct("surfaceAdd")}>{t("c_surfaceAdd")}</button>
            <button disabled={!s} onClick={() => setPage("style")}>{t("c_surfaceStyle")}</button>
          </div>
          {!isNamed && lines > 0 && check("breaklines", t("terrainBreaklines", formatCount(lines)))}
          {!isNamed && used.length > 0 && number("maxEdge", t("terrainMaxEdge"), positive, t("terrainMaxEdgeTitle"))}
          {!isNamed && number("interval", t("terrainInterval"), positive, undefined, report?.surface && !form.interval ? formatNumber(report.interval, 2) : "")}
          <label className="check"><input type="checkbox" checked={shown.triangles} onChange={(e) => setStyle({ ...shown, triangles: e.target.checked })} />{t("terrainShowTriangles")}</label>
          <label className="field">
            {t("terrainShade")}
            <select value={shown.shade} onChange={(e) => setStyle({ ...shown, shade: e.target.value as Shade })}>
              <option value="none">{t("terrainShadeNone")}</option>
              <option value="level">{t("terrainShadeLevel")}</option>
              <option value="slope">{t("terrainShadeSlope")}</option>
              <option value="aspect">{t("terrainShadeAspect")}</option>
            </select>
          </label>
          {shown.shade === "level" && !!report?.bands.length && (
            <ul className="legend" aria-label={t("terrainShade")}>
              {report.bands.toReversed().map((b, i) => <li key={i}><i style={{ background: hex(b.color & 0xffffff) }} />{formatNumber(b.from, 2)} – {formatNumber(b.to, 2)}<span className="end">{m2(b.area)}</span></li>)}
            </ul>
          )}
          {(shown.shade === "slope" || shown.shade === "aspect") && report?.surface && (
            <ul className="legend" aria-label={t("terrainShade")}>
              {(shown.shade === "slope" ? report.surface.slopeAreas : report.surface.aspectAreas).map((a, i) => (
                <li key={i}>
                  <i style={{ background: hex((shown.shade === "slope" ? report.surface!.slopeColors : report.surface!.aspectColors)[i]) }} />
                  {shown.shade === "slope" ? SLOPES[i] : t("terrainAspects").split(",")[i]}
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
      {tab === "surface" && !page && s && (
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
      {tab === "surface" && (!page || vertex) && (s || edits > 0) && (
        <>
          <h2>{t("terrainEdit")} {edits > 0 && <small>{t("terrainEdits", formatCount(edits))}</small>}</h2>
          <div className="tools">
            {TOOLS.map(([k, name]) => <button key={k} disabled={!s} aria-pressed={tool === k} onClick={() => choose(tool === k ? null : k)}>{t(name)}</button>)}
            <button disabled={!edits} onClick={() => setPage("edits")}>{t("c_surfaceEdits")}</button>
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
      {dock && s && tab === "road" && road && report.road && roadPage === "slopes" && createPortal(
        <SlopeView cross={linked?.cross ?? road.cross} profile={road.profile} at={crossAt} limits={form.road.more.limits} strip={strip} report={report.road} stations={roadStations} onStation={(s) => setRoadForm({ station: formatPlain(s, 2) })} />, dock)}
      {dock && s && tab === "road" && road && report.road && roadPage !== "slopes" && createPortal(
        <>{!(roadStep === "cross" && road.cross && !roadPage) && <div className="roadmain">
          <SectionChart ref={profile} key={chart} filled={chart === "profile"} wrong={chart === "profile" ? wrong : undefined} title={t(CHARTS[chart][0])} section={road[chart]}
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
            ends={chart === "profile" ? ends : undefined}
            onEnd={(i, d) => {
              const p = pvis[i];
              const free = Math.min(p.d - pvis[i - 1].d, pvis[i + 1].d - p.d);
              setRoadForm({ pvis: movePvi(form.road, report.road, i, { l: formatPlain(Math.round(2 * Math.min(free, Math.abs(d - p.d))), 1), k: undefined }) });
            }}
            tell={(i) => {
              const l = report.road!.pvis;
              const g = (k: number) => (l[k] && l[k + 1] ? ((l[k + 1].z - l[k].z) / (l[k + 1].s - l[k].s)) * 100 : null);
              const [a, b, p] = [g(i - 1), g(i), l[i]];
              if (!p) return "";
              return [`${t("terrainHeights")} ${formatNumber(p.z, 2)}`, [a, b].filter((v) => v !== null).map((v) => `%${formatNumber(v!, 2)}`).join(" → "), ...(p.l && a !== null && b !== null && a !== b ? [`L ${formatNumber(p.l, 1)}`, `K ${formatNumber(p.l / Math.abs(b - a), 1)}`] : [])].join("  ·  ");
            }}
            onPointMenu={(i, at) => (setRoadForm({ station: pvisOf(form.road, report.road!)[i]?.s ?? form.road.station }), onVertical(at))}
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
          {chart === "profile" && banded && bands.length > 0 && <BandRows bands={bands} report={banded.of} stations={roadStations} station={parseNumber(form.road.station)} onFix={(x) => setRoadForm(applyFix(form.road, report.road!, x))}
            onGo={(d) => {
              setRoadForm({ station: formatPlain(d, 2) });
              const p = chosen().follow && along(road.axis, d, road.stations);
              if (p) canvas.current?.reveal(p.at, true);
            }}
            onHover={(d) => {
              hoverAt(d === null ? null : along(road.axis, d, road.stations)?.at ?? null);
              profile.current?.mark(d);
              void follow(d);
            }} />}
          {strip && form.road.more.slopeRules.length > 0 && <RuleStrip strip={strip} stations={roadStations} length={report.road.length || 1} />}
          </div>}
          {road.cross && (
            <SectionChart filled title={t("roadCross", kmAt(roadStations, crossAt))} section={linked?.cross ?? road.cross} labels={[t("terrainGround"), t("roadDesign")]} third={stripped}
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
      <div hidden={!s || (tab === "surface" && !!page)}>
        <h2>{t("terrainCursor")}</h2>
        <dl>
          <dt>{t("terrainZ")}</dt><dd><output ref={z}>–</output></dd>
          <dt>{t("terrainSlope")}</dt><dd><output ref={slope}>–</output></dd>
          <dt>{t("terrainAspect")}</dt><dd><output ref={aspect}>–</output></dd>
        </dl>
      </div>
      {tab === "surface" && !page && v && (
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
      {tab === "surface" && !page && s && (
        <>
          <h2 id="yuzey-ozet">{t("terrainSurface")}</h2>
          {table([
            [t("terrainTriangleCount"), formatCount(s.triangles)], [t("terrainVertexCount"), formatCount(s.vertices)],
            [t("terrainArea"), m2(s.area)], [t("terrainHeights"), `${formatNumber(s.zMin, 2)} – ${m(s.zMax)}`],
            [t("terrainContours"), formatCount(report.contours)],
          ])}
          <h2>{t("terrainSlopes")}</h2>
          {table(s.slopeAreas.map((a, i) => [SLOPES[i], m2(a)]))}
        </>
      )}
      {tab === "surface" && !page && q && (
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
