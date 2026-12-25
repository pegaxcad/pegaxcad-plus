import { useCallback, useEffect, useImperativeHandle, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatCount, formatExact, formatNumber, locale, parseNumber, t, type MessageKey } from "../i18n";
import {
  editAll, editClip, editClipOutline, editGlow, editInfo, editOutline, editPick, editSnap, editWindow, errorText, terrainHeights, type Change, type EditState, type Info, type P2, type Shape, type Snap,
} from "./api";
import { gridStep } from "../render/decor";
import type { CanvasHandle, Sketch, Want } from "./Canvas";
import { settings } from "./settings";
import { theme } from "./theme";
import { promptText, type Again, type Line, type Prompt } from "./CommandLine";
import { arc3, area, azimuth, circle, ngon, distance, flatten, nextName, ortho, parseAngle, parseInput, polar, tangentBulge, toGrid, type Vertex } from "./draft";

type Point = { x: number; y: number };
export interface EditHandle {
  cursor(p: Point | null): void;
  click(p: Point, shift: boolean): void;
  window(a: Point, b: Point, done: boolean, shift: boolean, turn: number): void;
  finish(): void;
  /** Aracı seçer; `area` seçili alan varsa onu hesaplar. */
  choose(tool: Tool): void;
  /** Seçime ya da çizime bir kez uygulanan iş. */
  act(what: Action): void;
  /** Komut satırına yazılan koordinat, uzunluk ya da açı; boşsa süren çizim biter. */
  enter(text: string): void;
  /** Çizgi çizilirken tek harfli seçenekler (kapat, yay); kullanıldıysa doğru. */
  option(letter: string): boolean;
  addLayer(name: string, color: number): void;
  selected(): number[];
  /** seçimin türü başına nesne sayısı */
  kinds(): Record<string, number>;
  /** Süren komutun son girdisini geri alır. */
  back(): void;
  /** Komutu bırakır; çizginin biten parçaları kalır. */
  cancel(): void;
  /** Araç çalışıyor ya da tutamak taşınıyor. */
  busy(): boolean;
  /** Araç şimdi nokta bekliyor: tek seferlik yakalama anlamlıdır. */
  wantsPoint(): boolean;
  /** Sıradaki noktada yalnız bu tür yakalanır. */
  once(kind: Snap["kind"]): void;
  /** İmlecin altındaki tutamak; yoksa −1. */
  grip(): number;
  atGrip(k: number, what: GripAct): void;
  /** Seçime uygulanan istek; `keep` seçim kalır. */
  change(c: ToSelection, keep?: boolean): void;
  hatch(): void;
  list(): void;
  clip(cut: boolean): void;
  /** Bekleyen işler bitince. */
  settle(): Promise<unknown>;
  /** Makronun bir adımını yineler. */
  play(s: MacroStep): Promise<void>;
  /** Nesneleri seçer. */
  select(ids: number[]): void;
  quick(what: Quick): void;
}
export type GripAct = "move" | "add" | "delete" | "arc" | "line";
type ToSelection = { cmd: "array"; rows: number; columns: number; d: P2 };
/** Yazı, yükseklik gibi araç alanları. */
type Form = { z: string; name: string; code: string; text: string; height: string; angle: string; distance: string; radius: string; digits: string; sides: string };
/** Makroya yazılan girdi: noktalar yakalanmış halleriyle, seçimler yerleriyle. */
export type MacroStep =
  | { kind: "point"; p: P2; z: number | null; form: Form }
  | { kind: "text" | "option"; text: string }
  | { kind: "object" | "pick"; p: P2; max: number; shift: boolean; form: Form }
  | { kind: "window"; a: P2; b: P2; crossing: boolean; shift: boolean; turn: number }
  | { kind: "finish" | "cancel" };
export type Action = "undo" | "redo" | "delete" | "explode" | "join" | "all";
/** Durum çubuğundaki kipler. */
export interface Modes { snap: boolean; ortho: boolean; polar: boolean; /** imleç ızgara noktalarına oturur */ grid: boolean; /** ızgara görünür */ mesh: boolean; /** istem imlecin yanında da yazar */ tip: boolean; /** seçilenin seçime etkisi */ pick: PickMode; /** seçim penceresi kimi alır; `auto`: çizildiği yöne göre */ fence: Fence }
export type PickMode = "new" | "add" | "remove" | "toggle";
export type Fence = "auto" | "inside" | "crossing";
/** Seçimin işleri: bağlam çubuğunda ve şeridin seçime bağlı sekmesinde. */
export type Quick = "offset" | "split" | "area" | "lengths" | "volume" | "extend" | "move" | "copy" | "rotate" | "delete" | "stakeout" | "addVertex";
/** Seçimin türü. */
export type Selected = "" | "parcel" | "line" | "point" | "other";
interface Props {
  ref: Ref<EditHandle>;
  open: boolean;
  canvas: RefObject<CanvasHandle | null>;
  layers: { name: string; color: number }[];
  visible: readonly boolean[];
  modes: Modes;
  /** geçerli katman */
  layer: string;
  onLayer(name: string): void;
  onTool(tool: Tool): void;
  /** komut geçmişine satır ekler */
  onLog(text: string, kind?: Line["kind"], again?: Again): void;
  /** süren komutun istediği değişti */
  onPrompt(p: Prompt | null): void;
  /** girdi anlaşılmadı */
  onFault(): void;
  /** boş Enter: son komut yinelensin */
  onRepeat(): void;
  /** kullanıcının girdisi (makro kaydı) */
  onStep(s: MacroStep): void;
  /** çizimin numarası (`EditState.revision`) */
  revision: number;
  /** seçim çubuğunun ve imleçteki ölçünün yeri */
  bar: HTMLElement | null;
  measure: RefObject<HTMLOutputElement | null>;
  commandInput: RefObject<HTMLInputElement | null>;
  /** kurulmuş zemin yüzeyinin adı; yoksa boş */
  surface: string;
  /** araç ve seçim yokken gösterilenler */
  summary: ReactNode;
  /** seçilen alan kübaj sınırı olsun */
  onBoundary(points: P2[]): void;
  /** seçilen alan kadastroda bölünsün; `at` alanın içindedir */
  onSplitArea(layer: string, at: P2): void;
  /** seçimin türü ve sayısı değişti */
  onSelected(kind: Selected, count: number): void;
  /** nokta aplikasyonu */
  onStakeout(): void;
  /** Değişikliği uygular, ekranı yeniler; olmazsa hata atar. */
  run(c: Change): Promise<EditState>;
}

export type Tool =
  | "select" | "segment" | "line" | "polygon" | "regular" | "rect" | "circle" | "arc" | "point" | "text"
  | "move" | "copy" | "rotate" | "scale" | "mirror" | "offset" | "trim" | "extend" | "fillet" | "split" | "addVertex" | "above" | "match" | "paste"
  | "measure" | "area" | "azimuth" | "identify";
/** köşe köşe çizilenler */
const PATHS: readonly Tool[] = ["segment", "line", "polygon", "measure", "area", "azimuth"];
/** çizime nesne eklemeyenler */
const MEASURES: readonly Tool[] = ["measure", "area", "azimuth", "identify"];
/** seçeneklerin iki dildeki harfleri */
const LETTERS = { arc: "ay", close: "ck", undo: "gu", copy: "kc" } as const;
type OptionId = keyof typeof LETTERS;
const DRAWS: readonly Tool[] = ["segment", "line", "polygon", "regular", "rect", "circle", "arc", "point", "text"];
/** önce nesne seçimi isteyenler */
const ON_SELECTION: readonly Tool[] = ["move", "copy", "rotate", "scale", "mirror"];
/** tıklanan nesnede çalışanlar */
const ON_OBJECT: readonly Tool[] = ["offset", "trim", "extend", "fillet", "split", "addVertex", "above", "match"];
const key = (t: string) => `edit${t[0].toUpperCase()}${t.slice(1)}` as MessageKey;

/** Yakalama ve seçme uzaklığı, CSS pikseli. */
const REACH = 10;
const [DRAFT, SNAP] = ["#ff7ad9", "#ffe14d"];
/** Semt (grad), seçilen açı biriminde. */
const formatAngle = (grad: number) => (settings().angle === "grad" ? `${formatNumber(grad, 4)} g` : `${formatNumber(grad * 0.9, 4)}°`);
/** Köşe tablosunda gösterilen en çok satır. */
const ROWS = 200;
/** Listele komutunun yazdığı en çok köşe. */
const LISTED = 10;
/** Boyu yazılan en çok kenar; yazının sığdığı en kısa kenar, piksel. */
const EDGES = 200;
const EDGE_GAP = 70;
/** ACI: katmanınki, kırmızı … beyaz */
const COLORS = [256, 1, 2, 3, 4, 5, 6, 7];


/** Türü katmanından anlaşılan alanların adı. */
const word = (layer: string | null) => (/parsel|parcel/i.test(layer ?? "") ? t("wordParcel") : /yap[ıi]|b[iİ]na|building/i.test(layer ?? "") ? t("wordBuilding") : "");
const titleOf = (s: NonNullable<Info["single"]>, layer: string | null) => {
  const name = s.title ?? s.name ?? "";
  return [word(layer) || (name && s.title ? "" : t(`kind_${s.kind}` as MessageKey)), name].filter(Boolean).join(" ");
};
/** Seçimin türü: kapalı çizgi parsel, açık çizgi, nokta. */
export const kindOf = (info: Info | null): Selected => {
  const s = info?.single;
  if (!info?.count) return "";
  return !s ? "other" : s.kind === "Point" ? "point" : s.closed ? "parcel" : info.length !== null ? "line" : "other";
};
/** Bağlam çubuğunda ve seçime bağlı sekmede türün işleri. */
const QUICK: Record<Exclude<Selected, "">, readonly Quick[]> = {
  parcel: ["offset", "split", "area", "volume"],
  line: ["offset", "split", "extend", "addVertex", "lengths"],
  point: ["move", "copy", "stakeout", "delete"],
  other: ["move", "copy", "rotate", "delete"],
};
export const quickTitle = (k: Quick) => t(({ area: "quickArea", volume: "quickVolume", lengths: "editLabelLengths" } as Partial<Record<Quick, MessageKey>>)[k] ?? key(k));
/** Bağlam işinin kayıttaki komutu. */
export const quickId = (k: Quick) => (({ area: "quickArea", volume: "quickVolume", lengths: "editLabelLengths", split: "quickSplit" }) as Partial<Record<Quick, string>>)[k] ?? key(k);
/** Alanın içinde bir yer: ortadan geçen yatay doğrunun en uzun iç parçasının ortası. */
function insideOf(p: P2[]): P2 {
  const ys = p.map((q) => q[1]);
  const y = (Math.min(...ys) + Math.max(...ys)) / 2 + (Math.max(...ys) - Math.min(...ys)) * 1e-6;
  const xs = p.flatMap((a, i) => {
    const b = p[(i + 1) % p.length];
    return a[1] > y !== b[1] > y ? [a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0])] : [];
  }).sort((a, b) => a - b);
  let best: P2 = [xs[0], y];
  let width = 0;
  for (let i = 0; i + 1 < xs.length; i += 2) if (xs[i + 1] - xs[i] > width) [width, best] = [xs[i + 1] - xs[i], [(xs[i] + xs[i + 1]) / 2, y]];
  return best;
}

export function EditPanel({ ref, open, canvas, layers, visible, modes, layer, onLayer, onTool, onLog, bar, measure: measured, commandInput: input, surface, summary, onBoundary, onSplitArea, onSelected, onStakeout, onPrompt, onFault, onRepeat, onStep, revision, run }: Props) {
  const [tool, setTool] = useState<Tool>("select");
  const [ids, setIds] = useState<number[]>([]);
  const [info, setInfo] = useState<Info | null>(null);
  const [note, showNote] = useState("");
  /** köşelerin gösterilen kotları: nesnenin ya da yüzeyin */
  const [heights, setHeights] = useState<{ own: boolean; z: (number | null)[] }>({ own: true, z: [] });
  const [useZ, setUseZ] = useState(false);
  const [keep, setKeep] = useState(true);
  const [form, setForm] = useState<Form>({ z: "0", name: "1", code: "", text: "", height: "2", angle: "0", distance: "5", radius: "5", digits: "2", sides: "6" });
  /** seçilen nesnenin düzenlenen alanları; null: dokunulmadı */
  const [props, setProps] = useState<{ text?: string; height?: string; z?: string }>({});
  const work = useRef({
    open, tool, ids, visible, modes, useZ, keep, form, layer,
    live: true,
    at: null as P2 | null,
    snap: null as Snap | null,
    /** imlecin altındaki nesne */
    hoverId: null as number | null,
    /** imlecin altındaki tutamak */
    hot: -1,
    points: [] as Vertex[],
    curved: false,
    /** taşınan köşe */
    grip: -1,
    /** `ON_SELECTION`: seçim bitti */
    ready: false,
    /** yuvarlatma ve ötelemede ilk nesne */
    first: null as { id: number; at: P2; shape: P2[][] } | null,
    outline: [] as P2[][],
    single: null as Info["single"],
    area: null as number | null,
    info: null as Info | null,
    box: null as { a: P2; b: P2; turn: number } | null,
    seeking: false,
    chain: Promise.resolve() as Promise<unknown>,
    /** tek seferlik yakalama türü */
    once: null as Snap["kind"] | null,
    /** döndürme ve ölçeklemede aslı kalır */
    copies: false,
    /** son yarıçap, açı, katsayı: boş Enter'ın değeri */
    past: { circle: 0, regular: 0, rotate: 0, scale: 0 } as Record<string, number>,
    /** çizimin son numarası; süren kopyalamanın başındaki numara ve yapılan kopya sayısı */
    revision, from: 0, made: 0,
    /** yapıştırılacakların çizgileri */
    clip: [] as P2[][],
    prompt: "",
  });
  const c = work.current;
  Object.assign(c, { open, tool, ids, visible, modes, useZ, keep, form, layer });
  if (revision > c.revision) c.revision = revision;
  const setNote = (text: string) => {
    showNote(text);
    if (!text) return;
    onLog(text, "error");
    onFault();
  };

  const last = (): P2 | null => {
    const p = c.points.at(-1);
    if (p) return [p[0], p[1]];
    const v = c.grip >= 0 ? c.single?.vertices[c.grip] : null;
    return v ? [v[0], v[1]] : null;
  };
  /** İmlecin araçtaki yeri: yakalanan nokta, dik kip ya da kendisi. */
  const aim = (): P2 | null => {
    if (c.snap) return [c.snap.x, c.snap.y];
    return c.at && guided(c.at);
  };
  /** Kiplerin düzelttiği yer: ızgara, sonra dik ya da kutupsal doğrultu. */
  const guided = (at: P2): P2 => {
    const from = last();
    const p = c.modes.grid ? toGrid(at, gridStep(canvas.current!.pixel())) : at;
    return !from ? p : c.modes.ortho ? ortho(from, p) : c.modes.polar ? polar(from, p) : p;
  };
  const picks = () => ON_OBJECT.includes(c.tool) && !(c.tool === "offset" && c.first);
  const selecting = () => c.tool === "select" ? c.grip < 0 : ON_SELECTION.includes(c.tool) && !c.ready;

  /** Seçim penceresi değenleri de alır mı; `w`: ekranda sağa doğru genişliği. */
  const crossingOf = (w: number) => (c.modes.fence === "auto" ? w < 0 : c.modes.fence === "crossing");
  /** Bulunanların seçimle birleşmesi: seçim kipi, Shift ekler. */
  const combined = (found: number[], shift: boolean) => {
    const how = shift || c.tool !== "select" ? "add" : c.modes.pick;
    const [had, now] = [new Set(c.ids), new Set(found)];
    if (how === "new") return found;
    if (how === "add") return [...c.ids, ...found.filter((i) => !had.has(i))];
    return [...c.ids.filter((i) => !now.has(i)), ...(how === "toggle" ? found.filter((i) => !had.has(i)) : [])];
  };
  const wants = (): Want => (!c.open || (c.tool === "select" && c.grip < 0) ? "any" : selecting() || picks() ? "object" : "point");
  /** Süren komutun şimdi istediği, seçenekleri ve boş Enter'ın değeri. */
  const ask = (): Prompt | null => {
    if (!c.open || (c.tool === "select" && c.grip < 0)) return null;
    const n = c.points.length;
    const [has, letters]: [MessageKey, OptionId[]] = (() => {
      if (c.grip >= 0) return ["askPlace", []];
      if (selecting()) return ["askSelect", []];
      switch (c.tool) {
        case "segment": return [n ? "askNext" : "askStart", n > 2 ? ["close", "undo"] : n > 1 ? ["undo"] : []];
        case "line":
        case "polygon": return [n ? "askNext" : "askStart", n > 2 ? ["arc", "close", "undo"] : n ? ["arc", "undo"] : []];
        case "measure":
        case "area": return [n ? "askNext" : "askStart", n ? ["undo"] : []];
        case "azimuth": return [n ? "askEnd" : "askStart", []];
        case "rect": return [n ? "askOpposite" : "askCorner", []];
        case "circle": return [n ? "askRadius" : "askCenter", []];
        case "regular": return [n ? "askRadius" : "askSides", []];
        case "arc": return [n > 1 ? "askEnd" : n ? "askOnArc" : "askStart", []];
        case "move":
        case "copy": return [n ? "askTo" : "askBase", n && c.made ? ["undo"] : []];
        case "mirror": return [n ? "askAxis2" : "askAxis1", ["copy"]];
        case "rotate": return [n > 1 ? "askAngle2" : n ? "askAngle" : "askCenter", ["copy"]];
        case "scale": return [n > 1 ? "askScale2" : n ? "askScale" : "askBase", ["copy"]];
        case "offset": return [c.first ? "askSide" : "askOffset", []];
        case "fillet": return [c.first ? "askSecond" : "askFillet", []];
        case "match": return [c.first ? "askMatch" : "askSource", []];
        case "trim":
        case "extend":
        case "split":
        case "addVertex":
        case "above": return ["askObject", []];
        default: return ["askPlace", []];
      }
    })();
    const copying = c.tool === "mirror" ? c.keep : c.copies;
    const options = letters.map((id) => ({ id, letter: LETTERS[id][locale === "tr" && id === "arc" ? 1 : locale === "tr" && id === "close" ? 1 : locale === "en" && (id === "undo" || id === "copy") ? 1 : 0].toUpperCase(), label: id === "arc" && c.curved ? t("optionLine") : id === "copy" && copying ? t("optionMove") : t(`option_${id}`) }));
    const d = fallback();
    const value = c.tool === "offset" && !c.first ? c.form.distance : c.tool === "fillet" && !c.first ? c.form.radius : c.tool === "regular" && !n ? c.form.sides : d === null ? "" : formatExact(d);
    return { text: t(has), options, value };
  };
  /** Boş Enter'ın değeri: son kullanılan yarıçap, açı ya da katsayı. */
  const fallback = () => (c.points.length === 1 && c.past[c.tool]) || null;
  /** İmlecin yanındaki yazı: süren işin adı, istemi ve yakalanan nokta. */
  const badge = () => [c.open && c.tool !== "select" ? t(key(c.tool)) : "", c.modes.tip && c.open && c.tool !== "select" ? promptText(ask()!) : "", c.open && c.once && !c.snap ? t(`snap_${c.once}`) : "", c.open && c.snap ? t(`snap_${c.snap.kind}`) : ""].filter(Boolean).join(" · ");
  /** Seçili nesnenin imlece yakın tutamağı; yoksa −1. */
  const gripAt = (p: P2 | null) => {
    if (!p || c.tool !== "select" || !c.single) return -1;
    const far = c.single.vertices.map((v) => distance(v, p));
    const k = far.indexOf(Math.min(...far));
    return far[k] <= REACH * 0.8 * canvas.current!.pixel() ? k : -1;
  };

  /** Seçimin aracın şimdiki yerindeki hali. */
  const moved = (p: P2): P2[][] | null => {
    if (c.tool === "paste") return c.clip.map((l) => l.map(([x, y]): P2 => [x + p[0], y + p[1]]));
    const [a, b] = c.points;
    if (!a || !c.outline.length) return null;
    let f: ((q: P2) => P2) | null = null;
    if (c.tool === "move" || c.tool === "copy") f = ([x, y]) => [x + p[0] - a[0], y + p[1] - a[1]];
    else if (c.tool === "mirror") {
      const l = distance(a, p);
      if (!l) return null;
      const [ux, uy] = [(p[0] - a[0]) / l, (p[1] - a[1]) / l];
      f = ([x, y]) => {
        const k = 2 * ((x - a[0]) * ux + (y - a[1]) * uy);
        return [a[0] * 2 + k * ux - x, a[1] * 2 + k * uy - y];
      };
    } else if (b && c.tool === "rotate") {
      const r = Math.atan2(p[1] - a[1], p[0] - a[0]) - Math.atan2(b[1] - a[1], b[0] - a[0]);
      const [cos, sin] = [Math.cos(r), Math.sin(r)];
      f = ([x, y]) => [a[0] + (x - a[0]) * cos - (y - a[1]) * sin, a[1] + (x - a[0]) * sin + (y - a[1]) * cos];
    } else if (b && c.tool === "scale") {
      const k = distance(a, p) / distance(a, b);
      f = ([x, y]) => [a[0] + (x - a[0]) * k, a[1] + (y - a[1]) * k];
    }
    return f && c.outline.map((l) => l.map(f!));
  };

  /** Seçili çizginin kenar boyları (sığanlar) ve alanı. */
  const labels = (s: Sketch) => {
    const { vertices: v, closed, curved, title_at } = c.single!;
    const light = theme("select-light");
    const px = canvas.current!.pixel();
    if (!curved)
      v.slice(0, EDGES).forEach((a, i) => {
        const b = v[i + 1] ?? (closed ? v[0] : null);
        const length = b ? distance([a[0], a[1]], [b[0], b[1]]) : 0;
        if (!b || length < EDGE_GAP * px) return;
        let turn = Math.atan2(b[1] - a[1], b[0] - a[0]);
        if (Math.abs(turn) > Math.PI / 2) turn -= Math.sign(turn) * Math.PI;
        s.marks.push({ at: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], color: light, plain: true, mono: true, turn, down: -7, label: formatNumber(length, 2) });
      });
    if (!closed || c.area === null || Math.sqrt(c.area) < EDGE_GAP * px) return;
    // adın altında
    s.marks.push({ at: title_at ?? insideOf(c.outline[0]), color: light, plain: true, mono: true, start: !!title_at, down: title_at ? 16 : 4, label: `${formatNumber(c.area, 2)} m²` });
  };
  const paint = useCallback(() => {
    const SELECTED = theme("select");
    const s: Sketch = { shapes: [], marks: [] };
    const line = (points: P2[], color: string, more = {}) => points.length > 1 && s.shapes.push({ points, color, ...more });
    let measure = "";
    if (c.open) {
      const p = aim();
      for (const l of c.first?.shape ?? []) line(l, SELECTED);
      // çizginin kendisini çizici, seçim renginde çizer (`picked`)
      if (c.single?.closed) for (const l of c.outline) line(l, "transparent", { fill: theme("select-fill") });
      c.hot = c.grip < 0 ? gripAt(c.at) : -1;
      if (c.tool === "select" && c.single) c.single.vertices.slice(0, 500).forEach((v, i) => s.marks.push({ at: [v[0], v[1]], color: i === c.grip ? DRAFT : SELECTED, square: true, hot: i === c.hot }));
      if (c.tool === "select" && c.single && c.single.vertices.length > 1) labels(s);
      const v = c.points;
      // yarı saydam: imlece bağlı, henüz kesin olmayan kısım
      const LOOSE = `${DRAFT}80`;
      if (PATHS.includes(c.tool) && c.grip < 0) line(flatten(v), DRAFT);
      if (p) {
        const q: Vertex = [p[0], p[1], 0, 0];
        for (const l of moved(p) ?? []) line(l, LOOSE, { width: 1 });
        if (c.grip >= 0) {
          const from = last();
          if (from) line([from, p], LOOSE, { dashed: true });
        } else if (PATHS.includes(c.tool)) {
          const bent = v.map((x, i): Vertex => (i === v.length - 1 && c.curved ? [x[0], x[1], x[2], tangentBulge(v, p)] : x));
          if (v.length) line(flatten([bent.at(-1)!, q]), LOOSE);
          if (v.length > 1 && (c.tool === "area" || c.tool === "polygon")) {
            line([p, [v[0][0], v[0][1]]], LOOSE);
            line(flatten([...bent, q]), "transparent", { fill: `${DRAFT}22`, closed: true });
          }
        } else if (c.tool === "rect" && v[0]) line([[v[0][0], v[0][1]], [p[0], v[0][1]], p, [v[0][0], p[1]]], LOOSE, { closed: true });
        else if (c.tool === "circle" && v[0]) line(circle([v[0][0], v[0][1]], distance(v[0], p)), LOOSE);
        else if (c.tool === "regular" && v[0]) line(ngon([v[0][0], v[0][1]], p, sides()), LOOSE, { closed: true });
        else if (c.tool === "arc" && v.length) line(v.length > 1 ? arc3([v[0][0], v[0][1]], [v[1][0], v[1][1]], p) : [[v[0][0], v[0][1]], p], LOOSE);
        else if (v.length) line([[v.at(-1)![0], v.at(-1)![1]], p], LOOSE, { dashed: true });
        const from = last();
        if (from && c.tool !== "text") measure = `${formatNumber(distance(from, p), 3)} m · ${formatAngle(azimuth(from, p))}`;
        if ((c.tool === "measure" || c.tool === "area") && v.length > 1) {
          const all = flatten([...v, q]);
          let total = 0;
          for (let i = 1; i < all.length; i++) total += distance(all[i - 1], all[i]);
          measure += ` · ${t("editTotal")} ${formatNumber(total, 3)} m · ${t("editArea")} ${formatNumber(Math.abs(area(all)), 2)} m²`;
        }
      }
      for (const x of v) s.marks.push({ at: [x[0], x[1]], color: DRAFT });
      if (c.box) {
        const { a, b, turn } = c.box;
        // ekranın yatayına göre köşeler
        const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
        const w = (b[0] - a[0]) * ux + (b[1] - a[1]) * uy;
        const crossing = crossingOf(w);
        const color = theme(crossing ? "good" : "select");
        line([a, [a[0] + w * ux, a[1] + w * uy], b, [b[0] - w * ux, b[1] - w * uy]], color, { closed: true, width: 1, dashed: crossing, fill: `${color}1a` });
      }
      if (c.snap) s.marks.push({ at: [c.snap.x, c.snap.y], color: SNAP, label: t(`snap_${c.snap.kind}`) });
    }
    if (measured.current) measured.current.value = measure;
    canvas.current?.want(wants());
    canvas.current?.badge(badge());
    const prompt = ask();
    const asked = JSON.stringify(prompt);
    if (asked !== c.prompt) {
      c.prompt = asked;
      onPrompt(prompt);
    }
    canvas.current?.sketch(s, 1);
  }, []);
  useEffect(paint);
  useEffect(() => {
    c.live = true;
    return () => {
      c.live = false;
      canvas.current?.sketch({ shapes: [], marks: [] }, 1);
      canvas.current?.picked(null);
      canvas.current?.hover(null);
      onPrompt(null);
      if (measured.current) measured.current.value = "";
    };
  }, []);

  /** Yakalanan nokta: önce çizilen taslağın kendi köşeleri, sonra çizim. */
  const snapAt = async (at: P2, max: number): Promise<Snap | null> => {
    if (!c.modes.snap && !c.once) return null;
    // son köşe yakalanmaz: aynı yere ikinci nokta konmaz
    const own = (!c.once || c.once === "end") && PATHS.includes(c.tool) ? c.points.slice(0, -1).find((v) => distance(v, at) <= max) : undefined;
    if (own) return { kind: "end", x: own[0], y: own[1], z: own[2] };
    return editSnap(at[0], at[1], max, last(), c.visible, c.once).catch(() => null);
  };
  /** İmlecin altında ne var: araç nokta istiyorsa yakalama, nesne istiyorsa nesne. Aynı anda tek istek. */
  const seek = useCallback(async () => {
    if (c.seeking) return;
    c.seeking = true;
    try {
      for (;;) {
        const { at, tool } = c;
        const max = REACH * canvas.current!.pixel();
        const object = c.open && at && (selecting() || picks());
        const id = object ? await editPick(at[0], at[1], max, c.visible).catch(() => null) : null;
        const snap = c.open && at && !object ? await snapAt(at, max) : null;
        if (id !== c.hoverId) {
          c.hoverId = id;
          const glow = id === null || c.ids.includes(id) ? null : await editGlow([id]).catch(() => null);
          // bu sırada seçildiyse ya da araç değiştiyse vurgulanmaz
          if (c.live && c.hoverId === id) canvas.current?.hover(glow);
        }
        if (!c.live) return;
        if (c.at !== at || c.tool !== tool) continue;
        c.snap = snap;
        paint();
        return;
      }
    } finally {
      c.seeking = false;
    }
  }, []);

  /** Araç durumunu sıfırlar; seçim kalır. */
  const reset = () => {
    canvas.current?.hover(null);
    Object.assign(c, { points: [], first: null, grip: -1, ready: c.ids.length > 0, snap: null, hoverId: null, box: null, once: null, curved: false });
  };
  /** Süren kopyalamanın bütün kopyaları tek adım olur. */
  const seal = () => {
    const [from, count] = [c.from, c.made];
    c.made = 0;
    if (count > 1) void act({ cmd: "merge", from, done: { cmd: "copy", count: count * c.ids.length, value: null, name: null } }, "keep");
  };
  const choose = (next: Tool) => {
    seal();
    (document.activeElement as HTMLElement | null)?.blur();
    c.tool = next;
    reset();
    setTool(next);
    onTool(next);
    showNote("");
    if (next !== "select") onLog(`${t(key(next)).toLocaleUpperCase(locale)} › ${t(ON_SELECTION.includes(next) && !c.ready ? "editSelectFirst" : (`${key(next)}Hint` as MessageKey))}`, undefined, { command: key(next) });
    // süren çizim yarım kalmasın diye komut bitince istem hemen kalkar
    paint();
  };
  /** Seçili alanın sonucu. */
  const report = (info: Info) => {
    const s = info.single;
    if (info.area === null) return info.length === null ? undefined : onLog(t("lengthResult", formatNumber(info.length, 3)), "result");
    if (!s) return onLog(t("areaMany", formatNumber(info.area, 2), formatCount(info.count)), "result");
    const [area, length] = [formatNumber(info.area, 2), formatNumber(info.length ?? 0, 2)];
    onLog(s.curved ? t("areaCurved", area, length) : t("areaResult", area, length, formatCount(s.vertices.length)), "result");
  };
  const select = async (next: number[]) => {
    c.ids = next;
    setIds(next);
    setProps({});
    const [outline, info] = next.length ? await Promise.all([editOutline(next), editInfo(next)]).catch(() => [[], null] as const) : [[], null];
    const glow = next.length ? await editGlow([...next, info?.single?.title_id ?? []].flat()).catch(() => null) : null;
    if (!c.live || c.ids !== next) return;
    canvas.current?.picked(glow);
    c.outline = outline as P2[][];
    c.single = info?.single ?? null;
    c.area = info?.area ?? null;
    c.info = info;
    if (c.grip >= (c.single?.vertices.length ?? 0)) c.grip = -1;
    setInfo(info);
    onSelected(kindOf(info), info?.count ?? 0);
    setHeights({ own: true, z: [] });
    if (info?.count) {
      const title = info.single ? titleOf(info.single, info.layer) : t("selectedMany", formatCount(info.count));
      onLog(`${t(info.single?.closed ? "editArea" : "editSelection").toLocaleUpperCase(locale)} › ${t("selectedLog", title)}`);
      report(info);
    }
    paint();
  };
  /** İstekler sırayla gider; hata panelde yazılır. */
  const act = async (request: Change, after: "select" | "clear" | "keep" = "clear"): Promise<EditState | null> => {
    const job = c.chain.then(() => run(request));
    c.chain = job.catch(() => {});
    try {
      const s = await job;
      c.revision = s.revision;
      if (s.broken) setNote(t("linksBroken", formatCount(s.broken)));
      else if (s.skipped) setNote(t("editSkipped", formatCount(s.skipped)));
      else showNote("");
      if (after !== "keep") await select(after === "select" ? s.added : []);
      return s;
    } catch (e) {
      setNote(errorText(e));
      return null;
    }
  };
  const add = (shape: Shape, after: "clear" | "keep" = "keep") => act({ cmd: "add", shapes: [shape], layer: c.layer }, after);
  const z = () => parseNumber(c.form.z) || 0;

  /** Yazılan nokta; ekranın dışındaysa görünüm ona gider. */
  const place = (p: P2, height: number | null) => {
    canvas.current?.reveal(p);
    c.snap = null;
    onStep({ kind: "point", p, z: height, form: c.form });
    return step(p, height);
  };
  /** Araca bir nokta verir. */
  const step = async (p: P2, height: number | null) => {
    const v = c.points;
    c.once = null;
    const h = height ?? (c.useZ && c.snap ? c.snap.z : z());
    const q: Vertex = [p[0], p[1], h, 0];
    if (c.grip >= 0) {
      const index = c.grip;
      c.grip = -1;
      const old = c.single!.vertices[index];
      return void (await act({ cmd: "vertex", id: c.ids[0], index, to: [p[0], p[1], height ?? (c.useZ && c.snap ? c.snap.z : old[2])] }, "select"));
    }
    const at = (i: number): P2 => [v[i][0], v[i][1]];
    switch (c.tool) {
      case "azimuth": {
        if (!v.length) v.push(q);
        else {
          const a = at(0);
          c.points = [];
          onLog(t("measureResult", formatNumber(distance(a, p), 3), formatAngle(azimuth(a, p))), "result");
        }
        break;
      }
      case "identify": {
        const known = height ?? c.snap?.z ?? (await terrainHeights([p]).catch(() => [null]))[0];
        onLog(t("identifyResult", formatNumber(p[0], settings().digits), formatNumber(p[1], settings().digits), known === null ? "–" : formatNumber(known, 3)), "result");
        break;
      }
      case "paste": {
        if (await act({ cmd: "paste", at: p }, "select")) choose("select");
        return;
      }
      case "regular": {
        if (!v.length) v.push(q);
        else {
          const [o, k] = [at(0), v[0][2]];
          c.past.regular = distance(o, p);
          c.points = [];
          await add({ kind: "path", closed: true, points: ngon(o, p, sides()).map(([x, y]) => [x, y, k, 0]) });
        }
        break;
      }
      case "segment":
      case "line":
      case "polygon":
      case "area":
      case "measure": {
        const b = v.at(-1);
        if (b && b[0] === q[0] && b[1] === q[1]) return;
        if (b && c.curved) b[3] = tangentBulge(v, p);
        // ilk noktaya dönülürse kapanır
        if ((c.tool === "segment" || c.tool === "line" || c.tool === "polygon") && v.length > 2 && v[0][0] === q[0] && v[0][1] === q[1]) return close();
        v.push(q);
        break;
      }
      case "rect": {
        if (!v.length) v.push(q);
        else {
          const [x, y] = at(0);
          const k = v[0][2];
          c.points = [];
          await add({ kind: "path", closed: true, points: [[x, y, k, 0], [p[0], y, k, 0], [p[0], p[1], k, 0], [x, p[1], k, 0]] });
        }
        break;
      }
      case "circle": {
        if (!v.length) v.push(q);
        else {
          const o = at(0);
          const k = v[0][2];
          c.past.circle = distance(o, p);
          c.points = [];
          await add({ kind: "circle", c: o, r: distance(o, p), z: k });
        }
        break;
      }
      case "arc": {
        if (v.length < 2) v.push(q);
        else {
          const [a, b, k] = [at(0), at(1), v[0][2]];
          c.points = [];
          await add({ kind: "arc", a, b, c: p, z: k });
        }
        break;
      }
      case "point": {
        const { name, code } = c.form;
        if (await add({ kind: "point", p: [p[0], p[1], h], name, code })) setForm((f) => ({ ...f, name: nextName(name) }));
        break;
      }
      case "text": {
        const height = parseNumber(c.form.height);
        const rot = parseAngle(c.form.angle || "0");
        if (!c.form.text.trim() || !height || !(height > 0) || Number.isNaN(rot)) return setNote(t("editTextFirst"));
        await add({ kind: "text", p: [p[0], p[1], h], height, rot, text: c.form.text });
        break;
      }
      case "move":
      case "copy": {
        if (!v.length) v.push(q);
        else {
          const d: P2 = [p[0] - v[0][0], p[1] - v[0][1]];
          if (c.tool === "copy") {
            if (!c.made) c.from = c.revision;
            if (await act({ cmd: "move", ids: c.ids, d, copy: true }, "keep")) c.made++;
          } else {
            c.points = [];
            if (await act({ cmd: "move", ids: c.ids, d, copy: false }, "select")) return choose("select");
          }
        }
        break;
      }
      case "mirror": {
        if (!v.length) v.push(q);
        else {
          const a = at(0);
          c.points = [];
          if (await act({ cmd: "mirror", ids: c.ids, a, b: p, copy: c.keep }, "select")) return choose("select");
        }
        break;
      }
      case "rotate":
      case "scale": {
        if (v.length < 2) {
          if (!v.length || distance(v[0], q)) v.push(q);
        } else {
          const [a, b] = [at(0), at(1)];
          const turn = Math.atan2(p[1] - a[1], p[0] - a[0]) - Math.atan2(b[1] - a[1], b[0] - a[0]);
          await apply(a, c.tool === "rotate" ? (turn * 180) / Math.PI : distance(a, p) / distance(a, b));
        }
        break;
      }
      case "offset": {
        const [first, d] = [c.first, parseNumber(c.form.distance)];
        if (!first || !d || !(d > 0)) return setNote(t("editDistanceFirst"));
        c.first = null;
        await act({ cmd: "offset", id: first.id, distance: d, side: p }, "keep");
        break;
      }
    }
    paint();
  };
  /** Döndürme açısı ya da ölçek yazıldı veya gösterildi. */
  const apply = async (at: P2, v: number) => {
    c.points = [];
    c.past[c.tool] = v;
    const copy = c.copies;
    if (await act(c.tool === "rotate" ? { cmd: "rotate", ids: c.ids, c: at, deg: v, copy } : { cmd: "scale", ids: c.ids, c: at, k: v, copy }, "select")) choose("select");
  };
  const sides = () => Math.min(360, Math.max(3, Math.round(parseNumber(c.form.sides) || 6)));
  /** Çizilen parçalar tek adımda eklenir. */
  const keepPath = () => {
    const points = c.points;
    c.points = [];
    if (points.length < 2) return;
    void (c.tool === "segment" ? act({ cmd: "add", shapes: points.slice(1).map((q, i): Shape => ({ kind: "path", points: [points[i], q] })), layer: c.layer }, "keep") : add({ kind: "path", points }));
  };
  const close = () => {
    const points = c.points;
    if (points.length < 3 || !["segment", "line", "polygon"].includes(c.tool)) return;
    if (c.tool === "segment") {
      points.push([...points[0]]);
      keepPath();
      return choose("select");
    }
    if (c.curved) points[points.length - 1][3] = tangentBulge(points, [points[0][0], points[0][1]]);
    c.points = [];
    void add({ kind: "path", points, closed: true });
    choose("select");
  };
  /** Enter, boşluk, sağ tık › Bitir: komutu bitirir; komut yoksa sonuncuyu yineler. */
  const finish = () => {
    if (!c.open) return;
    const points = c.points;
    if (c.tool === "select") {
      if (c.grip < 0) return onRepeat();
      onStep({ kind: "finish" });
      reset();
      return paint();
    }
    onStep({ kind: "finish" });
    if (selecting() && c.ids.length) {
      c.ready = true;
      return paint();
    }
    const d = fallback();
    if (d !== null) {
      const o: P2 = [points[0][0], points[0][1]];
      return c.tool === "circle" || c.tool === "regular" ? step([o[0] + d, o[1]], null) : apply(o, d);
    }
    if (c.tool === "polygon" && points.length > 2) return close();
    if ((c.tool === "area" || c.tool === "measure") && points.length > 1) {
      const all = flatten(points, c.tool === "area");
      let total = 0;
      for (let i = 1; i < all.length; i++) total += distance(all[i - 1], all[i]);
      if (c.tool === "area" && points.length > 2) onLog(t("areaResult", formatNumber(Math.abs(area(all)), 2), formatNumber(total, 2), formatCount(points.length)), "result");
      else if (points.length === 2) onLog(t("measureResult", formatNumber(total, 3), formatAngle(azimuth([points[0][0], points[0][1]], [points[1][0], points[1][1]]))), "result");
      else onLog(t("measureTotal", formatNumber(total, 3), formatCount(points.length - 1)), "result");
    }
    if (c.tool === "line" || c.tool === "segment") keepPath();
    choose("select");
  };
  /** Esc: çizginin biten parçaları kalır; komut yoksa seçim kalkar. */
  const cancel = () => {
    if (c.tool === "select") {
      if (c.grip < 0) return void select([]);
      reset();
      return paint();
    }
    onStep({ kind: "cancel" });
    if (c.tool === "line" || c.tool === "segment") keepPath();
    choose("select");
  };
  /** Son girdiyi geri alır; geri alınacak girdi yoksa yanlış. */
  const back = () => {
    const v = c.points;
    if (c.first) c.first = null;
    else if (c.tool === "copy" && c.made) {
      c.made--;
      void act({ cmd: "undo" }, "keep");
    } else if (c.grip >= 0) c.grip = -1;
    else if (v.length) {
      v.pop();
      if (v.length) v[v.length - 1][3] = 0;
      else c.curved = false;
    } else return false;
    paint();
    return true;
  };

  const object = async (p: P2, max = REACH * canvas.current!.pixel()) => {
    onStep({ kind: "object", p, max, shift: false, form: c.form });
    const id = await editPick(p[0], p[1], max, c.visible).catch(() => null);
    if (id === null) return setNote(t("editNothing"));
    setNote("");
    const target = { id, x: p[0], y: p[1] };
    switch (c.tool) {
      case "trim":
      case "extend":
        return void (await act({ cmd: c.tool, ...target, visible: c.visible }));
      case "split":
      case "addVertex": {
        const s = c.modes.snap ? await editSnap(p[0], p[1], max, null, c.visible).catch(() => null) : null;
        const at = s ? { id, x: s.x, y: s.y } : target;
        return void (await act({ cmd: c.tool === "split" ? "split" : "insertVertex", ...at }, "select"));
      }
      case "above":
        if (!c.ids.length) return setNote(t("editSelectFirst"));
        await act({ cmd: "arrange", ids: c.ids, front: true, of: id }, "keep");
        return choose("select");
      case "offset":
        c.first = { id, at: p, shape: await editOutline([id]) };
        return paint();
      case "match": {
        if (!c.first) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        const from = await editInfo([c.first.id]);
        return void (await act({ cmd: "props", ids: [id], layer: from.layer ?? undefined, color: from.color ?? undefined }, "keep"));
      }
      case "fillet": {
        const r = parseNumber(c.form.radius) ?? 0;
        if (Number.isNaN(r)) return setNote(t("edit_invalid"));
        if (!c.first) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        const { id: a, at: pa } = c.first;
        c.first = null;
        await act({ cmd: "fillet", a, pa, b: id, pb: p, r });
      }
    }
  };
  const pick = async (p: P2, shift: boolean, max = REACH * canvas.current!.pixel()) => {
    onStep({ kind: "pick", p, max, shift, form: c.form });
    if (c.tool === "select" && c.single && !shift) {
      const k = gripAt(p);
      if (k >= 0) {
        c.grip = k;
        return paint();
      }
    }
    const id = await editPick(p[0], p[1], max, c.visible).catch(() => null);
    canvas.current?.hover(null);
    c.hoverId = null;
    if (id === null) return shift || c.tool !== "select" ? undefined : select([]);
    // Shift: seçiliyse çıkarır
    if (shift || c.tool !== "select") return select(c.ids.includes(id) ? c.ids.filter((i) => i !== id) : [...c.ids, id]);
    return select(combined([id], false));
  };
  /** Tıklamalar sırayla işlenir: yakalama sonucu beklenir. */
  const click = async (p: Point, shift: boolean) => {
    if (!c.open) return;
    const at: P2 = [p.x, p.y];
    c.at = at;
    if (selecting()) return pick(at, shift);
    if (picks()) return object(at);
    c.snap = await snapAt(at, REACH * canvas.current!.pixel());
    // istenen tür burada yoksa nokta alınmaz
    if (c.once && !c.snap) return setNote(t("snapOnceNone", t(`snap_${c.once}`)));
    const q = c.snap ? ([c.snap.x, c.snap.y] as P2) : guided(at);
    onStep({ kind: "point", p: q, z: c.useZ && c.snap ? c.snap.z : null, form: c.form });
    return step(q, null);
  };
  /** Seçimin işi; araç gerekiyorsa seçim ona verilir. */
  const doQuick = (what: Quick) => {
    const [i, id] = [c.info, c.ids[0]];
    if (!i?.count) return;
    if (what === "offset" || what === "extend" || what === "addVertex" || what === "move" || what === "copy" || what === "rotate") {
      choose(what);
      if (what === "offset" && c.outline[0]) c.first = { id, at: c.outline[0][0], shape: c.outline };
      return paint();
    }
    const ring = (): P2[] => {
      const p = c.outline[0] ?? [];
      const [a, b] = [p[0], p.at(-1)];
      return a && b && p.length > 1 && a[0] === b[0] && a[1] === b[1] ? p.slice(0, -1) : p;
    };
    if (what === "split") return i.single?.closed && ring().length > 2 ? onSplitArea(i.layer ?? "", insideOf(ring())) : choose("split");
    if (what === "area" || what === "lengths") return label(what === "area");
    if (what === "volume") return onBoundary(ring());
    if (what === "stakeout") return onStakeout();
    remove();
  };
  const clicks = useRef(Promise.resolve() as Promise<unknown>);

  const enter = (s: string): unknown => {
    const from = last();
    if (!s) return finish();
    const asks = c.tool === "offset" || c.tool === "fillet" || (c.tool === "regular" && !c.points.length);
    const p = parseInput(s, from, asks || (c.points.length > 0 && (c.tool === "circle" || c.tool === "scale" || c.tool === "regular")));
    const angle = c.tool === "rotate" ? parseAngle(s) : NaN;
    showNote("");
    if (asks && p && "number" in p && p.number >= 0) {
      onStep({ kind: "text", text: s });
      c.form = { ...c.form, [c.tool === "offset" ? "distance" : c.tool === "fillet" ? "radius" : "sides"]: formatExact(p.number) };
      setForm(c.form);
      return paint();
    }
    if (c.points.length && !Number.isNaN(angle)) {
      onStep({ kind: "text", text: s });
      return apply(last()!, angle);
    }
    if (picks() || selecting()) return setNote(t("editBadInput"));
    if (p && "point" in p) return place([p.point[0], p.point[1]], p.point[2]);
    if (p && from && (c.points.length || c.grip >= 0)) {
      const a = aim();
      if (c.tool === "scale") {
        onStep({ kind: "text", text: s });
        return apply([c.points[0][0], c.points[0][1]], p.number);
      }
      if (c.tool === "circle" || c.tool === "regular") return place([from[0] + p.number, from[1]], null);
      // imlecin gösterdiği yönde uzunluk
      if (a && distance(from, a)) return place([from[0] + ((a[0] - from[0]) * p.number) / distance(from, a), from[1] + ((a[1] - from[1]) * p.number) / distance(from, a)], null);
    }
    setNote(t("editBadInput"));
  };
  const remove = () => {
    if (c.grip >= 0) {
      const index = c.grip;
      c.grip = -1;
      void act({ cmd: "vertex", id: c.ids[0], index, to: null }, "select");
    } else if (c.ids.length) void act({ cmd: "delete", ids: c.ids });
  };
  /** İstemdeki seçenekler, iki dildeki harfleriyle. */
  const option = (letter: string) => {
    const l = letter.toLowerCase();
    const o = l.length === 1 && ask()?.options.find((o) => LETTERS[o.id as OptionId].includes(l));
    if (!o) return false;
    onStep({ kind: "option", text: letter });
    if (o.id === "close") close();
    else if (o.id === "undo") back();
    else if (o.id === "arc") c.curved = !c.curved;
    else if (c.tool === "mirror") setKeep((c.keep = !c.keep));
    else c.copies = !c.copies;
    paint();
    return true;
  };
  const undo = (cmd: "undo" | "redo") => {
    // komut sürerken önce son girdi geri alınır
    if (cmd === "undo" && back()) return;
    reset();
    void act({ cmd });
  };

  useImperativeHandle(ref, () => ({
    cursor(p) {
      c.at = p && [p.x, p.y];
      if (!c.open) return;
      if (!p) c.snap = null;
      paint();
      void seek();
    },
    click: (p, shift) => void (clicks.current = clicks.current.then(() => click(p, shift)).catch((e) => setNote(errorText(e)))),
    window(a, b, done, shift, turn) {
      if (!c.open || !selecting()) return;
      c.box = done ? null : { a: [a.x, a.y], b: [b.x, b.y], turn };
      paint();
      if (!done) return;
      // soldan sağa: içindekiler; sağdan sola: değenler de
      const crossing = crossingOf((b.x - a.x) * Math.cos(turn) + (b.y - a.y) * Math.sin(turn));
      clicks.current = clicks.current.then(async () => {
        onStep({ kind: "window", a: [a.x, a.y], b: [b.x, b.y], crossing, shift, turn });
        await select(combined(await editWindow([a.x, a.y], [b.x, b.y], crossing, turn, c.visible), shift));
      });
    },
    finish: () => void (clicks.current = clicks.current.then(finish)),
    choose(next) {
      if (next === "area" && info?.area != null && ids.length) return report(info);
      choose(next);
      // önce seçilen çizgi ötelenir
      if (next === "offset" && c.ids.length === 1 && c.outline.length === 1) c.first = { id: c.ids[0], at: c.outline[0][0], shape: c.outline };
      if (next === "paste") void editClipOutline().then((l) => {
        c.clip = l;
        if (!l.length) (choose("select"), setNote(t("clipEmpty")));
        paint();
      }, () => {});
      paint();
    },
    act(what) {
      if (what === "undo" || what === "redo") clicks.current = clicks.current.then(() => undo(what));
      else if (what === "delete") remove();
      else if (what === "all") void editAll(c.visible).then(select, () => {});
      else void act({ cmd: what, ids: c.ids }, "select");
    },
    enter: (s) => void (clicks.current = clicks.current.then(() => enter(s)).catch((e) => setNote(errorText(e)))),
    option,
    back: () => void (clicks.current = clicks.current.then(back)),
    cancel: () => void (clicks.current = clicks.current.then(cancel)),
    busy: () => c.open && (c.tool !== "select" || c.grip >= 0),
    wantsPoint: () => c.open && wants() === "point",
    once(kind) {
      c.once = kind;
      paint();
      void seek();
    },
    grip: () => (c.open ? gripAt(c.at) : -1),
    atGrip(k, what) {
      const [id, v] = [c.ids[0], c.single?.vertices ?? []];
      if (!v[k]) return;
      if (what === "move") {
        c.grip = k;
        return paint();
      }
      const next = v[k + 1] ?? (c.single?.closed ? v[0] : v[k - 1]);
      if (what === "delete") void act({ cmd: "vertex", id, index: k, to: null }, "select");
      else if (what === "add") void (next && act({ cmd: "insertVertex", id, x: (v[k][0] + next[0]) / 2, y: (v[k][1] + next[1]) / 2 }, "select"));
      else void act({ cmd: "bend", id, index: v[k + 1] || c.single?.closed ? k : k - 1, arc: what === "arc" }, "select");
    },
    change: (r, keep) => void act({ ...r, ids: c.ids }, keep ? "keep" : "clear"),
    kinds: () => c.info?.kinds ?? {},
    hatch() {
      if (!c.ids.length) return setNote(t("editSelectFirst"));
      void Promise.all(c.ids.map(async (id) => ((await editInfo([id])).single?.closed ? (await editOutline([id]))[0] : null))).then((rings) => {
        const shapes = rings.flatMap((points): Shape[] => (points && points.length > 2 ? [{ kind: "fill", points }] : []));
        if (shapes.length) void act({ cmd: "add", shapes, layer: c.layer }, "keep");
        else setNote(t("hatchOpen"));
      }, (e) => setNote(errorText(e)));
    },
    list() {
      const i = c.info;
      if (!i?.count) return setNote(t("editSelectFirst"));
      onLog([i.single ? titleOf(i.single, i.layer) : Object.entries(i.kinds).map(([k, n]) => `${t(`kind_${k}` as MessageKey)}: ${formatCount(n)}`).join(", "), `${t("editLayerOf")}: ${i.layer ?? t("editMixed")}`].join(" · "), "result");
      report(i);
      const d = settings().digits;
      i.single?.vertices.slice(0, LISTED).forEach((v, k) => onLog(`${k + 1}: ${v.map((x) => formatNumber(x, d)).join("  ")}`, "result"));
      if (i.single && i.single.vertices.length > LISTED) onLog(t("listMore", formatCount(i.single.vertices.length - LISTED)), "result");
    },
    clip(cut) {
      const ids = c.ids;
      if (!ids.length) return setNote(t("editSelectFirst"));
      void editClip(ids).then((n) => {
        onLog(t("clipCopied", formatCount(n)));
        if (cut) return act({ cmd: "delete", ids });
      }).catch((e) => setNote(errorText(e)));
    },
    settle: () => clicks.current.then(() => c.chain),
    async play(s) {
      if ("form" in s) setForm((c.form = s.form));
      c.snap = null;
      if (s.kind === "point") await step(s.p, s.z);
      else if (s.kind === "text") await enter(s.text);
      else if (s.kind === "option") option(s.text);
      else if (s.kind === "object") await object(s.p, s.max);
      else if (s.kind === "pick") await pick(s.p, s.shift, s.max);
      else if (s.kind === "window") await select(combined(await editWindow(s.a, s.b, s.crossing, s.turn, c.visible), s.shift));
      else if (s.kind === "finish") await finish();
      else cancel();
      await c.chain;
    },
    selected: () => c.ids,
    select: (ids) => void select(ids),
    quick: doQuick,
    addLayer: (name, color) => void act({ cmd: "layer", name, color }, "keep").then((s) => {
      const found = s?.layers.find((l) => l.name.toLocaleUpperCase(locale) === name.toLocaleUpperCase(locale));
      if (found) onLayer(found.name);
    }),
  }));

  // köşelerin kotu: nesnenin kendisinde yoksa kurulmuş yüzeyden
  useEffect(() => {
    const v = info?.single?.vertices.slice(0, ROWS) ?? [];
    const own = v.some((p) => p[2] !== 0);
    setHeights({ own, z: own ? v.map((p) => p[2]) : v.map(() => null) });
    if (!v.length || own || !surface) return;
    let live = true;
    terrainHeights(v.map((p) => [p[0], p[1]])).then((z) => live && setHeights({ own, z }), () => {});
    return () => void (live = false);
  }, [info, surface]);

  const then = (f: () => unknown) => void (clicks.current = clicks.current.then(f).catch((e) => setNote(errorText(e))));
  const actions = useRef({ finish, back, cancel, option });
  actions.current = { finish, back, cancel, option };
  useEffect(() => {
    if (!open) return;
    const down = (e: KeyboardEvent) => {
      const a = actions.current;
      const field = e.target instanceof HTMLElement && (/^(TEXTAREA|SELECT)$/.test(e.target.tagName) || (e.target instanceof HTMLInputElement && e.target.type !== "checkbox"));
      // öteki kısayollar `App.tsx`'tedir: tuş → komut
      if (e.defaultPrevented) return;
      if (e.key === "Escape") {
        if (field) (e.target as HTMLElement).blur();
        then(() => actions.current.cancel());
      } else if (field || e.ctrlKey || e.altKey || e.metaKey) return;
      else if ((e.key === "Enter" || e.key === " ") && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault();
        then(() => actions.current.finish());
      } else if (e.key === "Backspace") then(() => c.points.length > 0 && actions.current.back());
      else if (e.key.length === 1 && a.option(e.key)) e.preventDefault();
      // yazılan karakter komut satırına düşer
      else if (/^[\p{L}\d@+\-.]$/u.test(e.key)) input.current?.focus();
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, [open]);

  const field = (k: keyof typeof form, label: string, ok: (s: string) => boolean = (s) => Number.isFinite(parseNumber(s) ?? 0)) => (
    <label className="field">
      {label}
      <input value={form[k]} aria-invalid={!ok(form[k])} onChange={(e) => setForm({ ...form, [k]: e.target.value })} />
    </label>
  );
  const check = (label: string, on: boolean, set: (v: boolean) => void, title?: string) => (
    <label className="check" title={title}>
      <input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />
      {label}
    </label>
  );
  const positive = (s: string) => (parseNumber(s) ?? 0) > 0;
  const setProp = (change: Omit<Extract<Change, { cmd: "props" }>, "cmd" | "ids">) => void act({ cmd: "props", ids, ...change }, "select");
  const s = info?.single;
  const apply1 = () => {
    const [height, z] = [props.height, props.z].map((v) => (v === undefined ? undefined : parseNumber(v) ?? undefined));
    if ([height, z].some(Number.isNaN)) return setNote(t("edit_invalid"));
    setProp({ height, z, text: props.text });
  };
  const label = (areas: boolean) => {
    const [height, digits] = [parseNumber(form.height), parseNumber(form.digits)];
    if (!height || !(height > 0) || digits === null || !(digits >= 0 && digits <= 6)) return setNote(t("edit_invalid"));
    void act({ cmd: "label", ids: c.ids, area: areas, height, digits: Math.round(digits), layer, linked: true }, "keep");
  };

  const closed = !!s?.closed;
  const title = !info?.count ? "" : s ? titleOf(s, info.layer) : t("selectedMany", formatCount(info.count));
  const kind = s ? (closed && /Polyline$/.test(s.kind) ? t("kindClosed") : t(`kind_${s.kind}` as MessageKey)) : "";
  const known = heights.z.filter((z) => z !== null);
  /** Bağlam çubuğu: seçilenin adı ve türünün işleri. */
  const selectionBar = (
    <div className="quick" role="toolbar" aria-label={t("editSelection")}>
      <strong>{title}{closed && ` · ${t("kindClosedShort")}`}</strong>
      {QUICK[kindOf(info) || "other"].map((k) => <button key={k} data-command={quickId(k)} onClick={() => doQuick(k)}>{quickTitle(k)}</button>)}
    </div>
  );
  const drawing = DRAWS.includes(tool);

  return (
    <aside className="properties edit" data-count={ids.length} aria-label={t("properties")} hidden={!open}>
      {open && bar && tool === "select" && !!info?.count && createPortal(selectionBar, bar)}
      {tool !== "select" && (
        <section className="tooling">
          <h2 className="sec">{t(key(tool))}</h2>
          <p className="hint" role="note">{t(selecting() ? "editSelectFirst" : (`${key(tool)}Hint` as MessageKey))}</p>
          {drawing && (
            <div className="pair">
              {field("z", t("editZ"))}
              {tool === "point" && field("name", t("editName"), () => true)}
              {tool === "point" && field("code", t("editCode"), () => true)}
              {tool === "text" && field("height", t("editHeight"), positive)}
              {tool === "text" && field("angle", t("editAngle"), (s) => !Number.isNaN(parseAngle(s || "0")))}
            </div>
          )}
          {tool === "text" && field("text", t("editText"), () => true)}
          {tool === "offset" && field("distance", t("editDistance"), positive)}
          {tool === "regular" && field("sides", t("editSides"), (s) => (parseNumber(s) ?? 0) >= 3)}
          {tool === "fillet" && field("radius", t("editRadius"), (s) => (parseNumber(s) ?? 0) >= 0)}
          {tool === "mirror" && check(t("editKeep"), keep, setKeep)}
          {(drawing || MEASURES.includes(tool)) && check(t("editSnapZ"), useZ, setUseZ, t("editSnapZTitle"))}
        </section>
      )}
      {note && <p className="warn" role="status">{note}</p>}
      {!info?.count ? tool === "select" && summary : (
        <>
          <h2 className="sec">{t("properties")} · {title}</h2>
          <dl className="kv">
            {s ? <><dt>{t("propKind")}</dt><dd>{kind}</dd></> : Object.entries(info.kinds).map(([k, n]) => [<dt key={k}>{t(`kind_${k}` as MessageKey)}</dt>, <dd key={`${k}=`} className="mono">{formatCount(n)}</dd>])}
            <dt>{t("editLayerOf")}</dt>
            <dd className="mono">
              <select aria-label={t("editLayerOf")} value={info.layer ?? ""} onChange={(e) => setProp({ layer: e.target.value })}>
                {info.layer === null && <option value="">{t("editMixed")}</option>}
                {layers.map((l) => <option key={l.name}>{l.name}</option>)}
              </select>
            </dd>
            <dt>{t("propColor")}</dt>
            <dd>
              <select aria-label={t("editColor")} value={info.color ?? ""} onChange={(e) => setProp({ color: Number(e.target.value) })}>
                {info.color === null && <option value="">{t("editMixed")}</option>}
                {info.color !== null && !COLORS.includes(info.color) && <option value={info.color}>{info.color}</option>}
                {COLORS.map((k) => <option key={k} value={k}>{k === 256 ? t("propByLayer") : t(`color_${k}` as MessageKey)}</option>)}
              </select>
            </dd>
            {s?.name && <><dt>{t("editName")}</dt><dd className="mono">{s.name}</dd></>}
            {s?.code && <><dt>{t("editCode")}</dt><dd className="mono">{s.code}</dd></>}
          </dl>
          {(info.length !== null || !!s) && <h2 className="sec">{t("propGeometry")}</h2>}
          <dl className="kv numbers">
            {info.area !== null && <><dt>{t("editArea")}</dt><dd>{formatNumber(info.area, 2)} m²</dd></>}
            {info.length !== null && <><dt>{t(closed ? "propPerimeter" : "editLength")}</dt><dd>{formatNumber(info.length, closed ? 2 : 3)} m</dd></>}
            {s?.radius != null && <><dt>{t("editRadiusOf")}</dt><dd>{formatNumber(s.radius, 3)} m</dd></>}
            {s && s.vertices.length > 1 && <><dt>{t("propCount")}</dt><dd>{formatCount(s.vertices.length)}</dd></>}
            {s && known.length > 1 && s.vertices.length <= ROWS && <><dt>{t("propHeights")}</dt><dd>{formatNumber(Math.min(...known), 2)} – {formatNumber(Math.max(...known), 2)} m</dd></>}
          </dl>
          {!!s?.vertices.length && (
            <>
              <h2 className="sec">{t(s.vertices.length > 1 ? "propVertices" : "propPlace")}</h2>
              <table className="vertices">
                <thead><tr><th>{t("propNo")}</th><th>{t("propEast")}</th><th>{t("propNorth")}</th><th>Z</th></tr></thead>
                <tbody>
                  {s.vertices.slice(0, ROWS).map((v, i) => (
                    <tr key={i}><td>{i + 1}</td><td>{formatNumber(v[0], 2)}</td><td>{formatNumber(v[1], 2)}</td><td>{heights.z[i] == null ? "–" : formatNumber(heights.z[i]!, 2)}</td></tr>
                  ))}
                </tbody>
              </table>
              {s.vertices.length > ROWS && <p className="hint">{t("propMore", formatCount(s.vertices.length - ROWS))}</p>}
              <p className="hint">{heights.own ? t("propFromObject") : surface ? t("propFromSurface", surface) : t("propNoHeights")}</p>
            </>
          )}
          <details>
            <summary>{t("propEdit")}</summary>
            <form onSubmit={(e) => (e.preventDefault(), apply1())}>
              {s?.text != null && (
                <label className="field">{t("editText")}<input disabled={s.linked} title={s.linked ? t("linkedHint") : undefined} value={props.text ?? s.text} onChange={(e) => setProps({ ...props, text: e.target.value })} /></label>
              )}
              {s?.linked && <div className="tools"><button type="button" onClick={() => setProp({ text: s.text ?? "", unlink: true })}>{t("unlink")}</button></div>}
              <div className="pair">
                {s?.height != null && (
                  <label className="field">{t("editHeight")}<input value={props.height ?? formatExact(s.height)} onChange={(e) => setProps({ ...props, height: e.target.value })} /></label>
                )}
                <label className="field">
                  {t("editSetZ")}
                  <input value={props.z ?? (s?.vertices.length === 1 ? formatExact(s.vertices[0][2]) : "")} onChange={(e) => setProps({ ...props, z: e.target.value })} />
                </label>
              </div>
              <div className="tools"><button type="submit" disabled={!Object.keys(props).length}>{t("editApply")}</button></div>
            </form>
            {info.length !== null && (
              <>
                <div className="pair">
                  {field("height", t("editHeight"), positive)}
                  {field("digits", t("editDigits"))}
                </div>
                <div className="tools">
                  <button data-command="editLabelLengths" onClick={() => label(false)}>{t("editLabelLengths")}</button>
                  <button data-command="quickArea" disabled={info.area === null} onClick={() => label(true)}>{t("editLabelArea")}</button>
                </div>
              </>
            )}
            <div className="tools">
              <button data-command="editExplode" onClick={() => void act({ cmd: "explode", ids }, "select")}>{t("editExplode")}</button>
              <button data-command="editJoin" disabled={ids.length < 2} onClick={() => void act({ cmd: "join", ids }, "select")}>{t("editJoin")}</button>
            </div>
          </details>
        </>
      )}
    </aside>
  );
}
