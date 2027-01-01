/** Arazi çalışması: ayarları, hesabı ve sonuçları tutar. Görünmezken de hesaplar; komutun iletişim kutusunda ya da sonuç penceresinde (`jobs.tsx`) yalnız o işin alanlarını gösterir. */
import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal, flushSync } from "react-dom";
import type { Drawing } from "../drawing/wire";
import { formatCount, formatExact, formatNumber, formatPlain, parseNumber, t } from "../i18n";
import {
  errorText, PLAIN_STYLE, roadJob, roadStakes, surfaceJob, terrainAt, terrainChoices, terrainCross, terrainInterrupt, terrainOverlay, terrainRoad, terrainSections, terrainUpdate, type Bands, type Choice, type Edit, type Message, type NamedRoad,
  type NamedSurface, type P2, type PartFile, type Road, type RoadReport, type RoadSettings, type Route, type Section, type Shade, type Source, type Strip, type SurfaceStyle, type TerrainReport, type TerrainSettings,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { area as signedArea } from "./draft";
import type { TerrainBrief } from "./Explorer";
import type { Io } from "./flow";
import { useParts, useShow } from "./jobs";
import { Output } from "./ResultPanel";
import { EMPTY_ROAD, kmAt, movePvi, pvisOf, RoadPanel, roadForm, roadSettings, Routes, stationsOf, withRoute, type RoadForm } from "./RoadPanel";
import { applyFix, BandRows, MoveDiff, RoadPages, RuleStrip, SlopeView } from "./RoadPages";
import { RoadView } from "./RoadView";
import { SectionChart, valueAt, type ChartHandle } from "./SectionChart";
import { settings as chosen } from "./settings";
import { surfaceFrom } from "./surfaces";
import { withUnit } from "./units";

type Point = { x: number; y: number };
export interface TerrainHandle {
  /** Ayarların bütünü; yazılı değerlerden biri geçersizse null. */
  settings(): Promise<TerrainSettings | null>;
  /** Ayarları bütünüyle değiştirir; hesap bitince sonucu döner. */
  put(s: TerrainSettings, again?: boolean): Promise<TerrainReport | null>;
  /** son hesap ve onun ayarları */
  report(): TerrainReport | null;
  now(): TerrainSettings | null;
  /** çalışılan yolun ekrandaki hesabı */
  road(): Road | null;
  cursor(p: Point | null): void;
  /** Yolun kesit penceresi açıkken planda tıklanan yerin kesiti gösterilir. */
  click(p: Point): void;
  /** Kazı ve dolgunun sınırı. */
  boundary(p: [number, number][]): void;
  /** Kesit hattı; 3B görünümdeki kesit düzlemi de budur. */
  section(path: [number, number][]): void;
  /** Dosyadan okunan yolun ya da yüzeyin eklendiği ayarlar. */
  add(s: TerrainSettings, p: PartFile): TerrainSettings;
  /** LandXML'deki güzergâhlar: seçilmeleri beklenir */
  offer(list: Route[]): void;
  /** güzergâhın çalışılan yola konduğu ayarlar */
  withRoute(r: Route): TerrainSettings | null;
  /** zemin yüzeyinin bütünü görünüme gelir */
  goTo(): void;
}

/** Kesit hattı; `along`, hattın bu haliyle bulunan boy kesittir. */
export interface SectionLine { path: readonly (readonly [number, number])[]; along: Section | null }

interface Props {
  ref: Ref<TerrainHandle>;
  /** bir iş araziyi istedi: kaynaklar okunur */
  open: boolean;
  /** imlecin altındaki zemin kotu */
  onHeight(z: number | null): void;
  /** boy kesitte some noktasına sağ tık */
  onVertical(at: Point): void;
  /** sonuçların proje gezginindeki özeti */
  onBrief(b: TerrainBrief): void;
  /** kesit hattı ve boyunca kotlar değişti */
  onSection(s: SectionLine | null): void;
  /** kesit penceresinde gezen imlecin yeri ve zemindeki kotu */
  onSpot(p: [number, number, number] | null): void;
  /** çizimin düzenleme numarası; değişince yüzey kaynakları yenilenir */
  revision: number;
  /** donuk katmanlar: değişince yeniden hesaplanır */
  frozen: string;
  canvas: RefObject<CanvasHandle | null>;
  /** kesit grafiklerinin yeri */
  dock: HTMLElement | null;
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

type Sections = Awaited<ReturnType<typeof terrainSections>>;
/** Bu işlerde yolun en kesiti de gösterilir. */
const CROSS = ["profile", "grade", "template", "layers", "ditch", "parts", "slopes"] as const;

export function TerrainPanel({ ref, open, onHeight, onBrief, onVertical, onSection, onSpot, revision, frozen, canvas, dock, onOverlay, onRun, onUpdate, onOutdated, onMessage, roadView, onRoadView, onSheets, onDrawn, file, initial, onWork }: Props) {
  const on = useParts("");
  const show = useShow();
  const [choices, setChoices] = useState<Choice[] | null>(null);
  const [form, setForm] = useState(EMPTY);
  const [report, setReport] = useState<TerrainReport | null>(null);
  /** bir komut ayarları istedi */
  const [awake, setAwake] = useState(false);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  /** bantlar, hesaplandıkları raporla: sorunları onun sırasıyla gösterirler */
  const [banded, setBanded] = useState<{ bands: Bands; of: RoadReport } | null>(null);
  const bands = banded?.bands ?? [];
  const wrong = useMemo(() => banded?.bands.find((b) => b.band === "vertical")?.cells.filter((c) => c.severity === "error").map((c) => [c.s0, c.s1] as const), [banded]);
  const [strip, setStrip] = useState<Strip | null>(null);
  const [road, setRoad] = useState<Road | null>(null);
  const [ticks, setTicks] = useState(0);
  /** LandXML dosyasında bulunan, seçilmeyi bekleyen güzergâhlar ve seçim öncesindeki yol */
  const [routes, setRoutes] = useState<{ list: Route[]; was: RoadForm; at: number } | null>(null);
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
  /** boy kesitin yerinde gösterilen */
  const chart = on("mass", "depots") ? "mass" : on("sight") ? "sight" : on("profile", "grade") ? "profile" : null;
  const crossing = on(...CROSS);
  const station = parseNumber(form.road.station);
  /** seçili istasyon; seçilmemişse yolun başı gösterilir */
  const shownAt = station !== null && Number.isFinite(station) ? station : form.road.base;
  const parts = new Set(["ground", "section"].filter((p) => on(p)));
  const work = useRef({
    live: true, /** kaynaklar okundu; hesabın bitmesini bekleyenler; son sonuç */ known0: false, waiting: [] as (() => void)[], last: null as TerrainReport | null, putting: false,
    begun: false, sources: -1, frozen: "", kept: false, asking: false, running: false, at: null as Point | null, wanted: null as TerrainSettings | null, box: null as Drawing["view"] | null, reveal: false,
    revision,
    /** son hesabın kesit hattı dışındaki ayarları */
    known: "",
    /** yüzey kuruldu: imleç kotu okunur */
    built: false,
    /** kesit grafiklerinde imlecin planda gösterilen yeri */
    spot: null as [number, number] | null,
    /** yolun km ve ana nokta etiketleri: yeri, yazısı ve semti */
    ticks: [] as { at: [number, number]; label: string; main: boolean; turn: number }[],
    form, road, parts, across: null as number | null, cross: null as Section | null, charted: false, report: report?.road ?? null,
  });
  Object.assign(work.current, { revision, form, road, parts, across: crossing ? (linked?.s ?? shownAt) : null, cross: linked?.cross ?? null, charted: crossing || chart !== null, report: report?.road ?? null });
  useEffect(() => {
    // kesit istasyonu hiç seçilmediyse yolun başındaki gelir
    if (crossing && road && !road.cross) void follow(shownAt);
  }, [crossing, road]);
  useEffect(() => void (work.current.spot = null), [crossing, chart]);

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
  /** İmlecin altındaki yüzeyin kotu; aynı anda tek istek, sonuç imlecin son yerine ait. */
  const ask = useCallback(async () => {
    const c = work.current;
    if (c.asking) return;
    c.asking = true;
    try {
      for (;;) {
        const at = c.built ? c.at : null;
        const s = at && (await terrainAt(at.x, at.y).catch(() => null));
        if (!c.live) return;
        if (at && c.at !== at) continue;
        onHeight(s?.z ?? null);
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
    const { section, station, half, boundary } = c.form;
    const ground = c.parts.has("ground");
    if (ground && boundary.length) s.shapes.push({ points: boundary, color: BOUNDARY, closed: true, dashed: true });
    if (c.road) {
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
      if (c.across !== null) {
        const q = along(c.road.axis, c.across, c.road.stations);
        const d = (c.cross ?? c.road.cross)?.referenceD;
        if (q && d?.length) s.shapes.push({ points: [aside(q, d[0]), aside(q, d[d.length - 1])], color: LINE });
        const pis = c.form.road.pis.map((p): [number, number] => [p.x, p.y]);
        s.shapes.push({ points: pis, color: TANGENT });
        for (const at of pis) s.marks.push({ at, color: TANGENT });
      }
    }
    if (c.parts.has("section") && section.length) {
      s.shapes.push({ points: section, color: LINE });
      const [d, h] = [parseNumber(station), parseNumber(half)];
      const p = d === null || !Number.isFinite(d) ? null : along(section, d);
      if (p && h && h > 0) s.shapes.push({ points: [aside(p, -h), aside(p, h)], color: LINE });
    }
    if (c.spot) s.marks.push({ at: c.spot, color: HIGHLIGHT });
    canvas.current?.sketch(s);
  }, []);
  useEffect(paint);
  useEffect(() => () => canvas.current?.sketch({ shapes: [], marks: [] }), []);

  const goTo = () => {
    const b = work.current.box;
    if (b) canvas.current?.frame([[b.x0, b.y0], [b.x1, b.y1]]);
  };
  const setStyle = (style: SurfaceStyle) => setForm((f) => {
    const g = parseSource(f.ground);
    if (g.kind === "named") return { ...f, surfaces: f.surfaces.map((s) => (s.id === g.id ? { ...s, style } : s)) };
    return { ...f, style: { ...style, interval: null, triangles: false, shade: "none" }, interval: formatExact(style.interval), showTriangles: style.triangles, shade: style.shade };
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
    flushSync(() => setAwake(true));
    for (let k = 0; !c.known0 && c.live && k < 600; k++) await new Promise((r) => setTimeout(r, 20));
  };
  /** Aynı adlısı varsa sonuna numara gelir. */
  const freeName = (name: string, list: readonly { name: string }[]) => {
    let out = name;
    for (let k = 2; list.some((o) => o.name === out); k++) out = `${name} (${k})`;
    return out;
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
    now: () => settingsOf(work.current.form),
    road: () => work.current.road,
    cursor(p) {
      const c = work.current;
      c.at = p;
      if (c.built) void ask();
      // bağlı pencereler: boy kesitteki işaret aynı karede oynar
      const line = !p ? null : c.charted && c.road ? nearest(c.road.axis, p, c.road.stations) : c.parts.has("section") ? nearest(c.form.section, p) : null;
      profile.current?.mark(line?.s ?? null);
      if (!c.charted || !c.road) return;
      if (c.across !== null) void follow(line?.s ?? (c.road.cross ? null : c.form.road.base));
      c.spot = line?.at ?? null;
      paint();
    },
    click(p) {
      const c = work.current;
      const at = chosen().follow && c.charted && c.road ? nearest(c.road.axis, p, c.road.stations) : null;
      if (at) setRoadForm({ station: formatPlain(at.s, 2) });
    },
    boundary: (boundary) => setForm((f) => ({ ...f, boundary })),
    section: (path) => setForm((f) => ({ ...f, section: path })),
    add(s, p) {
      if (p.kind === "surface") {
        const list = s.surfaces ?? [];
        const made = surfaceFrom(list, NONE, freeName(p.name, list), { inputs: [{ kind: "triangles", layer: p.layer }], style: { ...PLAIN_STYLE, triangles: true } });
        work.current.reveal = true;
        return { ...s, ground: { kind: "named", id: made.id }, surfaces: [...list, made] };
      }
      const list: NamedRoad[] = [...(s.roads ?? []), ...(s.road ? [{ id: s.roadId ?? 0, name: s.roadName ?? "", road: s.road }] : [])].sort((a, b) => a.id - b.id);
      return { ...s, roads: list, roadId: list.length ? Math.max(...list.map((r) => r.id)) + 1 : 0, roadName: freeName(p.name, list), road: p.value as unknown as RoadSettings };
    },
    offer: (list) => setRoutes({ list, was: work.current.form.road, at: -1 }),
    withRoute: (r) => settingsOf({ ...work.current.form, road: withRoute(work.current.form.road, r) }),
    goTo,
  }));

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
        work.current.begun = true;
        if (initial && !choices) setForm(formOf(initial));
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

  const settings = settingsOf(form);
  /** hesaplanacak bir şey var */
  const able = !!choices && (choices.length > 0 || form.surfaces.length > 0 || form.road.pis.length > 0 || form.roads.length > 0);
  const key = settings && JSON.stringify(settings);
  // boyamadan önce: hemen ardından basılan Ctrl+S eski ayarı kaydetmesin
  useLayoutEffect(() => {
    // yüzey kaynağı olmayan çizimde projeden gelen çalışma olduğu gibi kalır
    if (choices && able) onWork(key === written(EMPTY) ? "" : key);
    work.current.kept = !!initial || form.surfaces.length > 0 || form.road.pis.length > 0;
  }, [choices, key]);
  useEffect(() => {
    // kaynağı donan yüzey kalkar
    if (choices && (able || report) && key) void compute(JSON.parse(key));
  }, [choices, key]);

  // kutu ilk kez açılıyor: zemin olarak çizimdeki ilk kaynak önerilir
  const grounded = on("ground");
  useEffect(() => {
    if (grounded && choices?.length && written(work.current.form) === written(EMPTY)) setForm(fresh(choices));
  }, [grounded, choices]);

  const set = (change: Partial<Form>) => setForm({ ...form, ...change });
  const number = (field: "maxEdge" | "interval" | "level", label: string, ok: (v: number | null) => boolean, hint?: string, placeholder?: string) => (
    <label className="field" title={hint}>
      {label}
      <input value={form[field]} inputMode="decimal" placeholder={placeholder} aria-invalid={!ok(parseNumber(form[field]))} onChange={(e) => set({ [field]: e.target.value })} />
    </label>
  );
  const shown = styleOf(form);
  /** Sınır, çizimden kapalı çizgi gösterilerek verilir. */
  const pickBoundary = async (io: Io) => {
    const { ids } = await io.objects(t("flBoundaryPick"), { kinds: ["Polyline", "LwPolyline", "Polygon", "Circle"] });
    if (!ids.length) return;
    const [ring] = await surfaceJob<P2[][]>({ do: "rings", ids });
    if (ring) setForm((f) => ({ ...f, boundary: ring }));
  };
  const check = (field: "breaklines" | "quality", label: string) => (
    <label className="check"><input type="checkbox" checked={form[field]} onChange={(e) => set({ [field]: e.target.checked })} />{label}</label>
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
    <dl className={working ? "old" : undefined}>{rows.map(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`}>{v}</dd>])}</dl>
  );
  const m3 = (v: number) => withUnit("volume", v, 1);
  const m2 = (v: number) => withUnit("area", v, 2);
  const s = report?.surface;
  const v = report?.volume;
  const across = ((v) => (v !== null && Number.isFinite(v) ? v : null))(parseNumber(form.station));
  const roadStations = useMemo(() => stationsOf(form.road, report?.road ?? null), [form.road.base, form.road.equations, report?.road]);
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

  /** Kesitte gösterilen yer planda da görünür olur. */
  const goStation = (d: number) => {
    setRoadForm({ station: formatPlain(d, 2) });
    const p = road && chosen().follow && along(road.axis, d, road.stations);
    if (p) canvas.current?.reveal(p.at, true);
  };
  const overStation = (d: number | null) => {
    hoverAt(d === null || !road ? null : along(road.axis, d, road.stations)?.at ?? null);
    if (crossing) void follow(d ?? (road?.cross ? null : form.road.base));
  };
  const editing = on("grade");
  const own = settings?.road ?? null;
  // yenisi istenirken eskisi durur: kesit yok olsaydı boy kesit genişler, sürüklenen nokta zıplardı
  const crossWas = useRef<Section | null>(null);
  const cross = linked?.cross ?? road?.cross ?? (road ? crossWas.current : null);
  crossWas.current = cross;
  const cell = (v: number) => (Number.isFinite(v) ? v : null);
  /** Pencerenin çizdiği sayılar: panoya ve dosyaya giden tablo. */
  const rowsOf = (q: Section, third?: Float64Array): (string | number | null)[][] => Array.from(q.d, (d, i) => [d, cell(q.z[i]), q.reference.length && !q.referenceD ? cell(q.reference[i]) : null, ...(third ? [cell(third[i])] : [])]);
  const output = (title: string, head: string[], rows: (string | number | null)[][]) => <Output title={title} path={file} head={head} rows={rows} />;

  return (
    <>
    {/* tam ekrandır */}
    {roadView && choices && createPortal(
      <RoadView path={file} form={form.road} report={report?.road ?? null} road={road} ground={!!s || working || !report} surface={`${form.ground}/${form.edits.length}/${revision}`} working={working} set={setRoadForm}
        onClose={() => onRoadView(false)} onMessage={(m) => m && onMessage(m)} onDrawn={onDrawn} onSheets={onSheets} onRun={(id) => (onRoadView(false), onRun(id))} />, document.body)}
    <section className="jobform" aria-label={t("terrain")} onKeyDown={(e) => e.key === "Home" && e.stopPropagation()}>
      {error && <p className="warn" role="alert">{error}</p>}
      {choices && !able && !on("routes") && <p>{t("terrainNone")}</p>}
      {on("ground") && able && (
        <>
          <label className="field">
            {t("terrainGround")}
            <select value={form.ground} onChange={(e) => set({ ground: e.target.value })}><option value="">{t("terrainOff")}</option>{options}</select>
          </label>
          {!isNamed && lines > 0 && check("breaklines", t("terrainBreaklines", formatCount(lines)))}
          {!isNamed && used.length > 0 && number("maxEdge", t("terrainMaxEdge"), positive, t("terrainMaxEdgeTitle"))}
          {!isNamed && form.ground && (
            <>
              {number("interval", t("terrainInterval"), positive, undefined, s && !form.interval ? formatNumber(report!.interval, 2) : "")}
              <label className="check"><input type="checkbox" checked={shown.triangles} onChange={(e) => setStyle({ ...shown, triangles: e.target.checked })} />{t("terrainShowTriangles")}</label>
              <label className="field">
                {t("terrainShade")}
                <select value={shown.shade} onChange={(e) => setStyle({ ...shown, shade: e.target.value as Shade })}>
                  <option value="none">{t("terrainShadeNone")}</option><option value="level">{t("terrainShadeLevel")}</option><option value="slope">{t("terrainShadeSlope")}</option><option value="aspect">{t("terrainShadeAspect")}</option>
                </select>
              </label>
            </>
          )}
          {check("quality", t("terrainQuality"))}
          <label className="field">
            {t("terrainReference")}
            <select value={form.reference} onChange={(e) => set({ reference: e.target.value })}><option value="">{t("terrainNoReference")}</option><option value="level">{t("terrainLevel")}</option>{options}</select>
          </label>
          {form.reference === "level" && number("level", t("terrainLevelValue"), finite)}
          {form.reference && (
            <div className="boundary" title={t("terrainBoundaryHint")}>
              <span>{form.boundary.length ? t("terrainBoundary", formatCount(form.boundary.length), m2(Math.abs(signedArea(form.boundary)))) : t("terrainBoundaryNone")}</span>
              <button onClick={() => void show(pickBoundary)}>{t("jobShow")}</button>
              {form.boundary.length > 0 && <button onClick={() => set({ boundary: [] })}>{t("terrainBoundaryClear")}</button>}
            </div>
          )}
          {working && <p className="hint" role="status">{t("terrainWorking")}</p>}
          {report && !s && form.ground && !working && <p className="warn">{t("terrainFailed")}</p>}
          {s && s.duplicates > 0 && <p className="warn">{t("terrainDuplicates", formatCount(s.duplicates))}</p>}
          {s && s.failedBreaklines > 0 && <p className="warn">{t("terrainFailedBreaklines", formatCount(s.failedBreaklines))}</p>}
          {report?.tooManyContours && <p className="warn">{t("terrainTooMany")}</p>}
          {report && report.skippedEdits.length > 0 && <p className="warn">{t("terrainSkipped", formatCount(report.skippedEdits.length))}</p>}
          {v && (v.area > 0 ? table([[t("terrainCut"), m3(v.cut)], [t("terrainFill"), m3(v.fill)], [t("terrainNet"), m3(v.cut - v.fill)], [t("terrainCommonArea"), withUnit("area", v.area, 1)]]) : <p className="warn">{t("terrainNoOverlap")}</p>)}
        </>
      )}
      {on("section") && (sections[0]
        ? <>
          {report?.crossArea && table([[t("terrainCutArea"), m2(report.crossArea.cut)], [t("terrainFillArea"), m2(report.crossArea.fill)]])}
          {output(t("terrainAlong"), [t("terrainStation"), t("terrainGround"), t("roadDesign")], rowsOf(sections[0]))}
        </>
        : <p className="hint">{t("sectionNone")}</p>)}
      {on("routes") && routes && <Routes routes={routes.list} at={routes.at} use={(r) => (setRoutes({ ...routes, at: routes.list.indexOf(r) }), setRoadForm(withRoute(routes.was, r)))} />}
      {on("grade", "template", "layers", "ditch", "parts", "slopes", "depots", "profile", "sight", "mass") && !form.road.pis.length && <p className="hint">{t("flNoRoad")}</p>}
      {on("grade", "template", "layers", "ditch", "parts", "slopes", "depots", "profile", "sight", "mass") && !!form.road.pis.length && !s && !working && <p className="hint">{t("roadNeedsGround")}</p>}
      {form.road.pis.length > 0 && (
        <>
          {(["grade", "template", "layers", "ditch"] as const).filter((k) => on(k)).map((k) => <RoadPanel key={k} part={k} form={form.road} report={report?.road ?? null} road={road} set={setRoadForm} />)}
          {(["parts", "slopes", "depots"] as const).filter((k) => on(k)).map((k) => <RoadPages key={k} page={k} form={form.road} set={setRoadForm} report={report?.road ?? null} own={own} surfaces={form.surfaces} strip={strip} />)}
          {on("grade", "template", "layers", "ditch", "parts", "slopes") && road && report?.road && <MoveDiff report={report.road} busy={working} key={form.roadId} />}
        </>
      )}
      {road && report?.road && on("profile") && output(t("roadLongitudinal"), [t("roadStation"), t("terrainGround"), t("roadRed")], rowsOf(road.profile).map(([d, ...l]) => [kmAt(roadStations, d as number), ...l]))}
      {road && report?.road && on("sight") && output(t("roadSight"), [t("roadStation"), t("roadSightAhead"), t("roadSightBack"), t("roadSightNeeded")], rowsOf(road.sight, road.sightNeeded).map(([d, ...l]) => [kmAt(roadStations, d as number), ...l]))}
      {road && report?.road && on("mass") && (
        <>
          {table([[t("terrainCut"), m3(report.road.cut)], [t("terrainFill"), m3(report.road.fill)], [t(report.road.balance >= 0 ? "roadSurplus" : "roadShortage"), m3(Math.abs(report.road.balance))]])}
          {output(t("roadMass"), [t("roadStation"), t("roadMassLabel")], rowsOf(road.mass).map(([d, v]) => [kmAt(roadStations, d as number), v]))}
        </>
      )}
    </section>
      {dock && s && road && report.road && on("slopes") && createPortal(
        <SlopeView cross={cross} profile={road.profile} at={crossAt} limits={form.road.more.limits} strip={strip} report={report.road} stations={roadStations} onStation={(s) => setRoadForm({ station: formatPlain(s, 2) })} />, dock)}
      {dock && s && road && report.road && !on("slopes") && (chart || crossing) && createPortal(
        <>
          {chart && <div className="roadmain">
            <SectionChart ref={profile} key={chart} filled={chart === "profile"} wrong={chart === "profile" ? wrong : undefined} title={t(({ profile: "roadLongitudinal", mass: "roadMass", sight: "roadSight" } as const)[chart])} section={road[chart]}
              labels={{ profile: [t("terrainGround"), t("roadRed")], mass: [t("roadMassLabel")], sight: [t("roadSightAhead"), t("roadSightBack")] }[chart]}
              third={needed} unit={{ profile: undefined, mass: "m³", sight: "m" }[chart]}
              station={station} onPick={goStation} stations={roadStations}
              points={chart === "profile" ? pvis : undefined}
              ends={editing ? ends : undefined}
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
              onPointMenu={editing ? (i, at) => (setRoadForm({ station: pvisOf(form.road, report.road!)[i]?.s ?? form.road.station }), onVertical(at)) : undefined}
              onPoint={editing ? (i, d, z) => {
                const list = pvisOf(form.road, report.road);
                // uçlar yerinde kalır, aradaki komşusunu geçmez
                const near = (k: number) => parseNumber(list[k].s) ?? 0;
                const inner = i > 0 && i < list.length - 1;
                const s = inner ? formatPlain(Math.min(near(i + 1) - 1, Math.max(near(i - 1) + 1, d)), 1) : list[i].s;
                setRoadForm({ pvis: movePvi(form.road, report.road, i, { s, z: formatPlain(z, 2) }) });
              } : undefined}
              onHover={overStation} />
            {chart === "profile" && banded && bands.length > 0 && <BandRows bands={bands} report={banded.of} stations={roadStations} station={station} onFix={editing ? (x) => setRoadForm(applyFix(form.road, report.road!, x)) : undefined}
              onGo={goStation} onHover={(d) => (profile.current?.mark(d), overStation(d))} />}
            {chart === "profile" && strip && form.road.more.slopeRules.length > 0 && <RuleStrip strip={strip} stations={roadStations} length={report.road.length || 1} />}
          </div>}
          {crossing && cross && (
            <SectionChart filled title={t("roadCross", kmAt(roadStations, crossAt))} section={cross} labels={[t("terrainGround"), t("roadDesign")]} third={stripped}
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
      {dock && s && on("section") && (sections[0] || sections[1]) && createPortal(
        <>
          {sections[0] && (
            <SectionChart ref={profile} title={t("terrainAlong")} section={sections[0]} station={across}
              onPick={(d) => set({ station: formatPlain(d, 2) })} onHover={(d) => {
                const [at, z] = [d === null ? null : along(form.section, d)?.at ?? null, d === null ? NaN : valueAt(sections[0]!.d, sections[0]!.z, d)];
                hoverAt(at);
                onSpot(at && !Number.isNaN(z) ? [at[0], at[1], z] : null);
              }} />
          )}
          {sections[1] && (
            <SectionChart title={t("terrainAcrossAt", form.station)} section={sections[1]}
              onHover={(d) => {
                const p = d !== null && across !== null ? along(form.section, across) : null;
                hoverAt(p && aside(p, d!));
              }} />
          )}
        </>, dock)}
    </>
  );
}
