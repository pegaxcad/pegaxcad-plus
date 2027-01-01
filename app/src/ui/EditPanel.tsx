import { useCallback, useEffect, useImperativeHandle, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatCount, formatExact, formatNumber, locale, parseNumber, t, type MessageKey } from "../i18n";
import {
  crsPoints, CORE_SNAPS, editAll, editChoose, editClip, editClipOutline, editFenced, editFenceOf, editFencePreview, editGlow, editHeirs, editInfo, editNamed, editNarrow, editOutline, editSnap, editSnaps, editStation, editWindow, editWithGroups, errorText, exportFence, terrainHeights,
  measureJob, noteAsk, survey, type AreaPart, type Leg, type BlockFrom, type NoteJob, type NoteOf, type Para, type Seat, type TableData, type Tables,
  editGrips, editPatterns, editSeriesOf, editTrial, TRAITS,
  type Angles, type ArraySpec, type Candidate, type FillStyle, type Grip, type PlineOp, type Trait, type Trial, type Change, type EditState, type FenceShape, type Info, type P2, type SavedFence, type Shape, type Snap, type SnapKind, type Under,
} from "./api";
import { AccuBox, type BoxHandle } from "./AccuBox";
import { clips, handlesOf, outlineOf, reshape } from "./fence";
import type { Measured, Nearby } from "./MeasureBox";
import { NoteEditor } from "./NoteEditor";
import { NoteFields, NotePart } from "./NoteParts";
import { ObjectDialog } from "./ObjectDialog";
import { TextEditor } from "./TextEditor";
import { Properties, type EdgeGoal } from "./Properties";
import { ACQUIRED, align, axes, DWELL, FREE, isFree, locked, raysOf, unit, type Acquired, type Aligned, type Lock, type Ray } from "./track";
import { gridStep } from "../render/decor";
import type { CanvasHandle, Keys, Sketch, Want } from "./Canvas";
import { settings } from "./settings";
import { theme } from "./theme";
import { projector } from "../drawing/view";
import { type Again, type Line, type Prompt } from "./CommandLine";
import { BOXED, CORNERS, DIM_KINDS, DRAWS, FORM, LETTERS, MEASURES, NOTES, ON_OBJECT, ON_SELECTION, LOOPS, ONCE, OPTIONS, PATHS, shapeOf, SWITCHES, THEN_POINT, WAYS, type Form, type OptionId, type Tool } from "./tools";
import { arc3, area, azimuth, circle, lineAngle, ngon, distance, flatten, nextName, ortho, parseAddress, parseAngle, parseInput, parseLock, polar, tangentBulge, toGrid, turnAt, type Vertex } from "./draft";
import { angleDigits, withUnit } from "./units";
import { Cancelled, fold, lettersOf, type Flow, type Hit, type Io, type Request } from "./flow";
import type { Look } from "./Ribbon";

type Point = { x: number; y: number };
/** Çift tıkta kendi düzenleyicisi olan türler; ötekilerde Özellikler açılır. */
const WRITTEN: readonly string[] = ["Text", "MText", "Attrib", "Attdef", "Insert", "Dimension"];
export interface EditHandle {
  cursor(p: Point | null): void;
  click(p: Point, keys: Keys, turn: number): void;
  /** `own`: nesnenin türüne göre başka iş; doğruysa düzenleyicisi açılmaz. */
  double(p: Point, own?: (kind: string) => boolean): void;
  /** İki nokta: dikdörtgenin köşeleri; çoğu kementtir. */
  window(path: P2[], done: boolean, keys: Keys, turn: number): void;
  finish(): void;
  /** Aracı seçer; `area` seçili alan varsa onu hesaplar. */
  choose(tool: Tool): void;
  /** Seçime ya da çizime bir kez uygulanan iş. */
  act(what: Action): void;
  /** Komut satırına yazılan koordinat, uzunluk ya da açı; boşsa süren çizim biter. */
  enter(text: string): void;
  /** Çizgi çizilirken tek harfli seçenekler (kapat, yay); kullanıldıysa doğru. */
  option(letter: string): boolean;
  /** Seçeneği kimliğiyle çalıştırır. */
  optionOf(id: string): void;
  /** Modül komutunu çalıştırır; bittiyse doğru, bırakıldıysa yanlış. */
  flow(title: string, id: string, f: Flow): Promise<boolean>;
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
  /** Modül komutu şimdi bir girdi bekliyor; değilse hesap sürüyordur. */
  asks(): boolean;
  /** Araç şimdi nokta bekliyor: tek seferlik yakalama anlamlıdır. */
  wantsPoint(): boolean;
  /** Serbest yazı isteniyor: yazılan bir komut adı değildir. */
  wantsText(): boolean;
  /** Sıradaki noktada yalnız bu tür yakalanır. */
  once(kind: SnapKind): void;
  /** Komut nesne topluyor ve seçili nesne var: sağ tık bitirir. */
  gathering(): boolean;
  /** Önceki seçime döner. */
  selectBack(): void;
  /** Çite uygulanan iş; `path`: dışa aktarılacak dosya. */
  fenceAct(what: "delete" | "export" | "select", path?: string): void;
  /** Geçici ekseni imleçteki kenara hizalar, imleçteki noktaya taşır ya da kaldırır. */
  axis(what: "align" | "move" | "clear"): void;
  /** İmlecin altındaki tutamak; yoksa −1. */
  grip(): number;
  gripKind(k: number): Grip["kind"];
  atGrip(k: number, what: GripAct): void;
  list(): void;
  clip(cut: boolean): void;
  /** `P12 P47`: iki nokta arasında semt ve mesafe; başka bir yazıysa yanlış. */
  inverse(text: string): Promise<boolean>;
  /** Bekleyen işler bitince. */
  settle(): Promise<unknown>;
  /** Makronun bir adımını yineler. */
  play(s: MacroStep): Promise<void>;
  /** Nesneleri seçer. */
  select(ids: number[]): void;
  /** Aracı, alanları doldurulmuş olarak seçer. */
  bring(tool: Tool, form: Partial<Form>, way?: OptionId): void;
  /** Sürüklenen blok imlecin yerine konur. */
  drop(on: boolean): void;
  /** Seçime bağlı yazı ve blok işi. */
  note(job: NoteJob, after?: "select" | "clear" | "keep"): Promise<EditState | null>;
  /** Seçili nesnenin düzenleyicisini açar. */
  modify(): void;
  quick(what: Quick): void;
  /** seçilenin özelliğini değiştirir */
  prop(change: Omit<Extract<Change, { cmd: "props" }>, "cmd" | "ids">): void;
}
export type GripAct = "move" | "add" | "delete" | "arc" | "line";
/** Makroya yazılan girdi: noktalar yakalanmış halleriyle, seçimler yerleriyle. */
export type MacroStep =
  | { kind: "point"; p: P2; z: number | null; form: Form }
  | { kind: "text" | "option"; text: string }
  | { kind: "object" | "pick"; p: P2; max: number; shift: boolean; ctrl?: boolean; form: Form }
  | { kind: "window"; a: P2; b: P2; /** kement */ path?: P2[]; crossing: boolean; shift: boolean; ctrl?: boolean; turn: number }
  | { kind: "cut"; path: P2[]; shift: boolean; form: Form }
  | { kind: "note"; job: NoteJob }
  | { kind: "finish" | "cancel" };
export type Action = "undo" | "redo" | "delete" | "explode" | "join" | "all" | "lock" | "unlock" | "seriesBreak" | "reverse" | "decurve" | "clean";
/** Durum çubuğundaki kipler. */
export interface Modes { snap: boolean; ortho: boolean; polar: boolean; /** imleç ızgara noktalarına oturur */ grid: boolean; /** ızgara görünür */ mesh: boolean; /** istem imlecin yanında da yazar */ tip: boolean; /** seçilenin seçime etkisi */ pick: PickMode; /** seçim penceresi kimi alır; `auto`: çizildiği yöne göre */ fence: Fence; /** edinilen noktaların hizaları izlenir */ track: boolean; /** üyeye tıklayınca grubu da seçilir */ groups: boolean }
export type PickMode = "new" | "add" | "remove" | "toggle";
export type Fence = "auto" | "inside" | "crossing";
/** Seçimin işleri: bağlam çubuğunda ve şeridin seçime bağlı sekmesinde. */
export type Quick = "offset" | "split" | "area" | "lengths" | "volume" | "extend" | "move" | "copy" | "rotate" | "delete" | "stakeout" | "addVertex";
/** Seçimin türü. */
export type Selected = "" | "closed" | "line" | "point" | "other";
interface Props {
  ref: Ref<EditHandle>;
  open: boolean;
  /** paleti pafta kullanıyor; değilse hep durur: çizim alanı kaymaz */
  covered: boolean;
  canvas: RefObject<CanvasHandle | null>;
  layers: { name: string; color: number }[];
  /** ek veri alanları */
  fields: string[] | undefined;
  onFields(list: string[]): void;
  /** çizgi tiplerinin genel ölçeği */
  linetypeScale: number;
  visible: readonly boolean[];
  modes: Modes;
  onModes(m: Partial<Modes>): void;
  angles: Angles;
  epsg: number;
  /** çizimde duran çit */
  fence: SavedFence | null;
  onFence(f: SavedFence | null): void;
  /** içine tıklanınca seçilen alanların katmanları */
  areas: string[];
  /** çizimdeki grup sayısı */
  groups: number;
  /** geçerli katman */
  layer: string;
  /** yeni nesnenin rengi, çizgi tipi ve kalınlığı */
  current: Look;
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
  /** Boş yere tıklandı: orada yüzey, yol, baca gibi bir modül nesnesi varsa onu seçer. */
  onEmpty(p: P2, max: number): Promise<(() => void) | null>;
  /** seçili modül nesnesinin tutamağı: altındaki çizimden önce gelir */
  onHandle(p: P2, max: number): (() => void) | null;
  /** seçim bırakıldı: Esc ya da boş yere tıklama */
  onNothing(): void;
  /** çift tık: yazısı ve bloğu olmayan nesnede Özellikler açılır */
  onProperties(): void;
  /** araç ve seçim yokken gösterilenler */
  summary: ReactNode;
  /** yazı, ölçü ve etiket stilleri */
  tables: Tables;
  /** bağı kopan not sayısı */
  broken: number;
  /** seçilen alan kübaj sınırı olsun */
  onBoundary(points: P2[]): void;
  /** seçilen alan kadastroda bölünsün; `at` alanın içindedir */
  onSplitArea(layer: string, at: P2): void;
  /** seçimin türü ve sayısı değişti */
  onSelected(kind: Selected, count: number, info: Info | null): void;
  /** nokta aplikasyonu */
  onStakeout(): void;
  /** ölçme sonucu; null: hızlı ölçte imleç boşta */
  onMeasured(m: Measured | null): void;
  /** Seçim yalnız bu katmanlarda: ötekiler soluklaşır; null hepsi. */
  onOnly(layers: string[] | null): void;
  /** Değişikliği uygular, ekranı yeniler; olmazsa hata atar. */
  run(c: Change): Promise<EditState>;
}

export type { OptionId, Tool };
export { OPTIONS };
const key = (t: string) => `edit${t[0].toUpperCase()}${t.slice(1)}` as MessageKey;

/** Geriye tutulan seçim sayısı. */
const PAST = 50;
/** Adayları sıralarken Rust'a gönderilen en çok seçili nesne; pencere sürerken vurgulanan en çok nesne. */
const [SENT, GLOWS] = [5000, 5000];
/** Önizlemesi denenen en çok seçili nesne; silmeden önce etkisine bakılan. */
const [TRIED, WARNED] = [2000, 100_000];
/** Ekranda çizilen en çok tutamak. */
const GRIPS = 3000;
/** Yeri aynı sayılan tutamaklar, m. */
const SAME = 1e-6;
/** Tutulan tutamağın işleri; Boşluk ile değişir. */
const GRIP_WAYS = ["stretch", "move", "rotate", "scale", "mirror"] as const;
type GripWay = (typeof GRIP_WAYS)[number];
/** Yardımcı çizgilerin katmanı: paftaya zaten basılmaz, kapatılabilsin diye ayrıdır. */
const GUIDES = "YARDIMCI";
/** Çit tutamağının yakınlığı, piksel. */
const GRIP = 8;
/** Kotu yüzeyden sorulan en çok köşe. */
const ROWS = 200;
/** Listele komutunun yazdığı en çok köşe. */
const LISTED = 10;
/** Boyu yazılan en çok kenar. */
const EDGES = 200;

/** Nesnenin türü, AutoCAD ve Netcad'deki gibi: çizgi, polyline, yay, nokta. Katmanından ya da içindeki yazıdan anlam çıkarılmaz. */
const titleOf = (s: NonNullable<Info["single"]>) => {
  if (s.note && s.note.shape.kind !== "pin" && s.note.shape.kind !== "field") return t(`note_${s.note.shape.kind}`);
  return [t(s.closed && /Polyline$/.test(s.kind) ? "kindClosed" : (`kind_${s.kind}` as MessageKey)), s.name ?? ""].filter(Boolean).join(" ");
};
/** "214 nesne: 180 nokta, 30 çizgi" */
const summaryOf = (info: Info) => `${t("selectedMany", formatCount(info.count))}: ${Object.entries(info.kinds).sort((a, b) => b[1] - a[1]).map(([k, n]) => `${formatCount(n)} ${t(`kind_${k}` as MessageKey).toLocaleLowerCase(locale)}`).join(", ")}`;
export const PICKS: readonly PickMode[] = ["new", "add", "remove", "toggle"];
const PICK_SIGNS: Record<PickMode, string> = { new: "=", add: "+", remove: "−", toggle: "±" };
/** Seçimin türü: kapalı çizgi, açık çizgi, nokta. */
export const kindOf = (info: Info | null): Selected => {
  const s = info?.single;
  if (!info?.count) return "";
  return !s ? "other" : s.kind === "Point" ? "point" : s.closed ? "closed" : info.length !== null ? "line" : "other";
};
/** Bağlam çubuğunda ve seçime bağlı sekmede türün işleri. */
const QUICK: Record<Exclude<Selected, "">, readonly Quick[]> = {
  closed: ["offset", "area", "volume", "lengths"],
  line: ["offset", "split", "extend", "addVertex", "lengths"],
  point: ["move", "copy", "stakeout", "delete"],
  other: ["move", "copy", "rotate", "delete"],
};
const quickTitle = (k: Quick) => t(({ area: "quickArea", volume: "quickVolume", lengths: "editLabelLengths" } as Partial<Record<Quick, MessageKey>>)[k] ?? key(k));
/** Bağlam işinin kayıttaki komutu. */
export const quickId = (k: Quick) => (({ area: "quickArea", volume: "quickVolume", lengths: "editLabelLengths", split: "quickSplit" }) as Partial<Record<Quick, string>>)[k] ?? key(k);
/** Çizilen şeklin son noktası; yoksa null. */
const endOf = (s: Shape | undefined): P2 | null => {
  if (s?.kind === "path" && !s.closed) return [s.points.at(-1)![0], s.points.at(-1)![1]];
  if (s?.kind === "spline" && s.fit && !s.closed) return [s.points.at(-1)![0], s.points.at(-1)![1]];
  return s?.kind === "arc" ? s.c : null;
};
/** Denemenin etkileyecekleri, sözle. */
const effectsOf = (e: Pick<Trial, "effects" | "labels" | "fills" | "arrays" | "broken">) => [
  ...e.effects.map((k) => t(`effect_${k}`)),
  ...(["fills", "arrays", "broken"] as const).filter((k) => e[k]).map((k) => t(`effect_${k}`, formatCount(e[k]))),
];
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

/** Nokta alınınca çözülenler. */
const LOOSENED = { track: null, acquired: [] as Acquired[], lock: FREE, tentative: null, snaps: [] as Snap[], snapKey: "", snapAt: 0 };

export function EditPanel({ ref, open, covered, canvas, layers, fields, onFields, linetypeScale, visible, modes, layer, current, onLayer, onTool, onLog, onOnly, bar, measure: measured, commandInput: input, surface, summary, onEmpty, onHandle, onNothing, onProperties, tables, broken, onBoundary, onSplitArea, onSelected, onStakeout, onMeasured, onPrompt, onFault, onRepeat, onStep, revision, run, onModes, angles, epsg, fence, onFence, areas, groups }: Props) {
  const [tool, setTool] = useState<Tool>("select");
  const [ids, setIds] = useState<number[]>([]);
  const [info, setInfo] = useState<Info | null>(null);
  const [note, showNote] = useState("");
  /** köşelerin gösterilen kotları: nesnenin ya da yüzeyin */
  const [heights, setHeights] = useState<{ own: boolean; z: (number | null)[] }>({ own: true, z: [] });
  const [useZ, setUseZ] = useState(true);
  /** çift tıklanan nesne */
  const [editor, setEditor] = useState<{ id: number; info: Info } | null>(null);
  /** düzenlenen not: ölçü, işaret çizgisi, tablo, sembol */
  const [noted, setNoted] = useState<{ id: number; of: NoteOf } | null>(null);
  /** yerinde düzenlenen çok satırlı yazı; `id` null: yeni */
  const [para, setPara] = useState<{ id: number | null; start: Omit<Para, "p">; p: P2; layer: string; at: P2; scale: number } | null>(null);
  /** üst üste nesnelerin listesi */
  const [stack, setStack] = useState<{ x: number; y: number; list: Candidate[]; keys: Keys } | null>(null);
  const [boxHost, setBoxHost] = useState<HTMLElement | null>(null);
  const boxes = useRef<BoxHandle>(null);
  const [keep, setKeep] = useState(true);
  /** imlecin altındaki köşe; tablodaki satırı */
  const [near, setNear] = useState<number | null>(null);
  /** alan hedefi: taşınacak kenar */
  const [edge, setEdge] = useState<EdgeGoal | null>(null);
  const [form, setForm] = useState<Form>(FORM);
  /** eşlenecek özellikler */
  const [what, setWhat] = useState<readonly Trait[]>(TRAITS);
  /** dizi: öğeler de döner (kutupsal), yola göre döner */
  const [turning, setTurning] = useState(true);
  /** tıklansa ne değişecek */
  const [trial, setTrial] = useState<Omit<Trial, "lines" | "removed" | "report"> & { removed: number } | null>(null);
  const [patterns, setPatterns] = useState<string[]>(["SOLID"]);
  /** seçenekler `work`'te durur; panel onlarla yeniden çizilsin */
  const [, setTurned] = useState(0);
  const section = useRef<HTMLElement>(null);
  /** seçilen nesnenin düzenlenen alanları; null: dokunulmadı */
  const [props, setProps] = useState<{ text?: string; height?: string; z?: string }>({});
  const work = useRef({
    open, tool, ids, visible, modes, useZ, keep, form, layer, current, angles, epsg, fence, areas, groups, what, turning,
    live: true,
    /** aracın kipi ve açık seçenekleri; araç yeniden seçilince kalır */
    way: {} as Partial<Record<Tool, OptionId>>,
    on: new Set<string>(),
    /** denenen istek ve sonucu */
    asking: "",
    trial: null as Trial | null,
    trying: false,
    /** tabloda üzerinde durulan köşe */
    mark: null as number | null,
    edge: null as EdgeGoal | null,
    shown: "",
    /** basılı tuşlar */
    shift: false,
    ctrl: false,
    /** çekilen kırpma ya da bulut yolu */
    cut: null as P2[] | null,
    /** esnetme penceresi */
    area2: null as P2[] | null,
    /** sınırın açık yerleri */
    gaps: [] as [P2, P2][],
    /** teğet devam */
    tail: null as { p: P2; dir: number } | null,
    /** düzenlenen dizi */
    series: null as number | null,
    /** tarama başlangıcı gösteriliyor */
    placing: false,
    grips: [] as Grip[],
    gripWay: "stretch" as GripWay,
    seen: null as P2 | null,
    /** imlecin altındakiler: seçilebilen adaylar, sıradaki (Shift+Boşluk), kilitli nesnenin katmanı */
    under: [] as Candidate[],
    ties: 0,
    turnAt: 0,
    lockedLayer: "",
    /** iki tıklamalı pencerenin ilk köşesi; `had`: boşluğa tıklayınca kalkan seçim */
    corner: null as { a: P2; had: number[]; turn: number } | null,
    /** pencerenin alacağı nesne sayısı */
    preview: null as number | null,
    previewing: false,
    /** önceki seçimler; komutların "önceki" ve "son" seçenekleri */
    picked: [] as number[][],
    previous: [] as number[],
    drawn: [] as number[],
    /** ölçülen alanın bitmiş parçaları; süren parça çıkarılacak mı */
    sums: [] as (AreaPart & { shape: P2[][] })[],
    minus: false,
    /** hızlı ölçün son sonucu ve süren sorgusu */
    nearby: null as Nearby | null,
    around: false,
    /** yakalama adayları ve Tab ile geçileni */
    snaps: [] as Snap[],
    snapAt: 0,
    snapKey: "",
    /** imlecin oturduğu hiza */
    track: null as Aligned | null,
    acquired: [] as Acquired[],
    dwell: { key: "", timer: 0 },
    lock: FREE as Lock,
    /** geçici eksen; `o` yoksa son nokta */
    axis: null as { o: P2 | null; turn: number } | null,
    box2: "polar" as "polar" | "rect",
    /** onay bekleyen nokta (iki adımlı yakalama) */
    tentative: null as { p: P2; snap: Snap | null } | null,
    /** taşınan çit köşesi */
    fenceGrip: -1,
    hotFence: -1,
    /** kırpan çitin parçaları: işlenecek ve kalan */
    parts: null as { parts: P2[][]; rest: P2[][] } | null,
    confirm: null as { text: string; run(): Promise<unknown> } | null,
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
    /** bağı kopan ölçü ve etiketlerin yeri */
    loose: [] as { id: number; p: P2 }[],
    /** ölçünün ikinci nesnesi; zincirin ve taban çizgisinin sürdüğü ölçü */
    second: null as { id: number; at: P2 } | null,
    based: null as number | null,
    /** yuvarlatma ve ötelemede ilk nesne */
    first: null as { id: number; at: P2; shape: P2[][] } | null,
    outline: [] as P2[][],
    single: null as Info["single"],
    area: null as number | null,
    info: null as Info | null,
    box: null as { path: P2[]; turn: number; ctrl: boolean } | null,
    seeking: false,
    chain: Promise.resolve() as Promise<unknown>,
    /** tek seferlik yakalama türü */
    once: null as SnapKind | null,
    /** döndürme ve ölçeklemede aslı kalır */
    copies: false,
    /** son çizilenin bittiği yer */
    ended: null as P2 | null,
    /** son yarıçap, açı, katsayı: boş Enter'ın değeri */
    past: { circle: 0, regular: 0, rotate: 0, scale: 0 } as Record<string, number>,
    /** çizimin son numarası; süren kopyalamanın başındaki numara ve yapılan kopya sayısı */
    revision, from: 0, made: 0, /** yinelenen komutun yaptığı iş */ did: "",
    /** yapıştırılacakların çizgileri */
    clip: [] as P2[][],
    prompt: "",
    layers,
    /** seçim yalnız bu katmanlarda */
    only: null as string[] | null,
    /** katmanı alınacak nesne bekleniyor */
    layerPick: false,
    /** seçme çiti: çokgen ya da çizgi, gösterilen köşeleri */
    fencing: "" as "" | "fencePoly" | "fenceRun",
    removing: false,
    /** bütünüyle seçilen katmanlar */
    whole: [] as string[],
    /** süren modül komutu ve bekleyen istemi */
    flow: null as { title: string; id: string; req: Request | null; draw: ((p: P2 | null) => Sketch) | null; fresh: boolean; dead: boolean; /** hesap sürerken yazılanlar, sırayla */ line: Promise<unknown> } | null,
    flashing: 0,
  });
  const c = work.current;
  Object.assign(c, { open, tool, ids, visible, modes, useZ, keep, form, layer, current, angles, epsg, fence, areas, groups, what, turning, layers });
  const reach = () => settings().snapReach * canvas.current!.pixel();
  const pickReach = () => settings().pickBox * canvas.current!.pixel();
  /** Semt (grad), projenin açı biriminde ve yönünde. */
  const angleOf = (grad: number) => {
    const g = (c.angles.geodetic ? grad : 500 - grad) % 400;
    return c.angles.unit === "grad" ? g : g * 0.9;
  };
  const formatAngle = (grad: number) => `${formatNumber(angleOf(grad), angleDigits(4))}${c.angles.unit === "grad" ? " g" : "°"}`;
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
    const from = req()?.from;
    if (from) return from;
    const v = c.grip >= 0 ? c.grips[c.grip]?.p : c.fenceGrip >= 0 && c.fence ? handlesOf(c.fence.fence)[c.fenceGrip] : null;
    return v ? [v[0], v[1]] : null;
  };
  /** Kutuların ölçtüğü yer: geçici eksenin başı ya da son nokta. */
  const base = () => c.axis?.o ?? last();
  /** İmlecin araçtaki yeri: yakalanan nokta, dik kip ya da kendisi. */
  const aim = (): P2 | null => {
    const q: P2 | null = c.snap ? [c.snap.x, c.snap.y] : c.track ? c.track.p : c.at && guided(c.at);
    const b = base();
    return b && !isFree(c.lock) && wants() === "point" ? locked(b, q, c.lock, c.axis?.turn ?? null) : q;
  };
  /** Kiplerin düzelttiği yer: ızgara, sonra dik ya da kutupsal doğrultu. */
  const guided = (at: P2): P2 => {
    if (req()?.free) return at;
    const from = last();
    const p = c.modes.grid ? toGrid(at, gridStep(canvas.current!.pixel())) : at;
    return !from ? p : c.modes.ortho ? ortho(from, p, c.axis?.turn) : c.modes.polar ? polar(from, p, settings().polarStep, Math.min(3, settings().polarStep / 3), c.axis?.turn) : p;
  };
  const wayOf = (k: Tool = c.tool): OptionId | undefined => c.way[k] ?? WAYS[k]?.[0];
  const isOn = (o: OptionId) => c.on.has(`${c.tool}.${o}`);
  /** Araç şimdi nesne mi istiyor? */
  const picks = (): boolean => (c.tool === "flow" && c.flow?.req?.kind === "object") || (ON_OBJECT.includes(c.tool) && !(THEN_POINT.includes(c.tool) && c.first)) || ((["tangents", "object", "along"] as (OptionId | undefined)[]).includes(wayOf()) && !selecting()) || (c.tool === "leg" && isOn("dropLeg")) || (c.tool === "dim" && dimPicks());
  const wayIs = (...l: OptionId[]) => l.includes(wayOf()!);
  /** Ölçü şimdi yalnız nesne kabul eder. */
  const dimPicks = () => (wayIs("arcLength", "radial", "diametral") ? !c.first : wayIs("baseline", "chain") ? c.based === null : wayIs("angular") && !!c.first && !c.second);
  /** Ölçü nesne de nokta da kabul eder: yakalanan nokta öncedir. */
  const dimEither = () => c.tool === "dim" && !c.points.length && !c.second && (wayIs("smart") || (!c.first && wayIs("horizontal", "vertical", "aligned", "rotated", "angular")));
  const req = () => (c.tool === "flow" ? c.flow?.req ?? null : null);
  /** Bu komutta seçilebilen katmanlar. */
  const seen = (): readonly boolean[] => (c.only ? c.visible.map((v, i) => v && c.only!.includes(c.layers[i]?.name ?? "0")) : c.visible);
  const selecting = (): boolean => c.tool === "flow" ? req()?.kind === "objects" : c.tool === "select" ? c.grip < 0 && c.fenceGrip < 0 : ON_SELECTION.includes(c.tool) && !c.ready;

  /** Seçim penceresi değenleri de alır mı: yolun ortası başladığı yerin ekranda soluna düşüyorsa; Ctrl tersine çevirir. */
  const crossingOf = (path: readonly P2[], turn: number, ctrl: boolean) => {
    const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
    const w = path.map((p) => (p[0] - path[0][0]) * ux + (p[1] - path[0][1]) * uy);
    return (c.modes.fence === "auto" ? Math.min(...w) + Math.max(...w) < 0 : c.modes.fence === "crossing") !== ctrl;
  };
  /** Bulunanların `had` seçimiyle birleşmesi: seçim kipi; Shift çıkarır, Ctrl+Shift tersine çevirir. Yeni kipinde Shift ekler, seçili nesneyi çıkarır. */
  const combined = (found: number[], keys: Keys, had: number[] = c.ids, single = false) => {
    const mode = c.tool === "select" ? c.modes.pick : "add";
    const how = !keys.shift ? mode : keys.ctrl ? "toggle" : mode === "new" ? (single ? "toggle" : "add") : "remove";
    if (how === "new") return found;
    const [old, now] = [new Set(had), new Set(found)];
    if (how === "add") return found.every((i) => old.has(i)) ? had : [...had, ...found.filter((i) => !old.has(i))];
    return [...had.filter((i) => !now.has(i)), ...(how === "toggle" ? found.filter((i) => !old.has(i)) : [])];
  };
  const wants = (): Want => (!c.open || c.confirm || (c.tool === "select" && c.grip < 0 && c.fenceGrip < 0) ? "any" : c.fencing ? "point" : selecting() || picks() ? "object" : c.tool === "flow" && (!req() || ["wait", "choice", "text"].includes(req()!.kind) || req()!.measure === "none") ? "any" : "point");
  /** Süren komutun şimdi istediği, seçenekleri ve boş Enter'ın değeri. */
  const ask = (): Prompt | null => {
    if (!c.open) return null;
    if (c.confirm) return { text: c.confirm.text, options: [], value: "" };
    if (c.corner) return { text: c.tool === "select" ? t("askOpposite") : t("askCornerOf", req()?.text ?? t("askSelect")), options: [], value: "" };
    if (c.tool === "select" && c.grip < 0 && c.fenceGrip < 0) return null;
    const n = c.points.length;
    const gather = selecting();
    if (c.fencing) return { text: t(n ? "askNext" : "askStart"), options: n ? [{ id: "undo", letter: "G", label: t("option_undo") }] : [], value: "" };
    const q = req();
    if (c.tool === "flow" && !gather) {
      if (!q) return { text: c.flow?.title ?? "", options: [], value: "" };
      const l = lettersOf(q.options);
      return { text: q.text, options: q.options.map((o, i) => ({ ...o, letter: l[i].toLocaleUpperCase(locale) })), value: q.value };
    }
    // kipler ve açılıp kapananlar komutun başında ya da her an
    const ways = WAYS[c.tool]?.filter((w) => w !== wayOf()) ?? [];
    const switches = SWITCHES[c.tool] ?? [];
    const [has, letters]: [MessageKey, readonly OptionId[]] = (() => {
      if (c.grip >= 0) return [({ stretch: "askPlace", move: "askTo", rotate: "askAngle2", scale: "askScale", mirror: "askAxis2" } as const)[c.gripWay], ["copy"]];
      if (c.fenceGrip >= 0) return ["askPlace", []];
      if (gather) return [c.tool === "stretch" ? "askStretch" : c.layerPick ? "askLayerObject" : c.removing ? "askRemove" : "askSelect", c.tool === "stretch" ? [] : ["layer", "fencePoly", "fenceRun", c.removing ? "addTo" : "remove", ...(c.previous.length ? (["previous"] as const) : []), ...(c.drawn.length ? (["last"] as const) : []), "all"]];
      switch (c.tool) {
        case "segment": return [n ? "askNext" : "askStart", n > 2 ? ["close", "undo"] : n > 1 ? ["undo"] : []];
        case "line":
        case "polygon": return [n ? "askNext" : "askStart", n > 2 ? ["arc", "close", "undo"] : n ? ["arc", "undo"] : []];
        case "measure":
        case "fencePolygon":
        case "fenceLine": return [n ? "askNext" : "askStart", n ? ["undo"] : []];
        case "area": {
          const signs: OptionId[] = n > 2 || c.sums.length ? ["plus", "minus"] : [];
          return wayOf() === "object" ? [c.minus ? "askAreaMinus" : "askAreaObject", [...signs, "corners"]] : [n ? "askNext" : c.minus ? "askAreaMinusStart" : "askStart", n ? [...signs, "undo"] : [...signs, ...ways]];
        }
        case "angle": return wayOf() === "lines" ? [(["askLine1", "askLine1", "askLine2", "askLine2"] as const)[n], n ? [] : ways] : [n > 1 ? "askSecondArm" : n ? "askFirstArm" : "askApex", n ? ["undo"] : ways];
        case "around": return ["askAround", []];
        case "azimuth": return [n ? "askEnd" : "askStart", []];
        case "fenceRect":
        case "rect": return [n > 1 ? "askSide" : n ? (isOn("turned") ? "askEnd" : "askOpposite") : "askCorner", c.tool === "rect" ? switches : []];
        case "fenceCircle":
        case "circle": {
          const w = wayOf();
          return [w === "tangents" ? (c.first ? "askTangent2" : "askTangent1") : w === "three" || w === "two" ? (n ? "askNext" : "askOnCircle") : n ? (w === "diameter" ? "askDiameter" : "askRadius") : "askCenter", n || c.first ? [] : ways];
        }
        case "regular": return [n ? (isOn("outer") ? "askEdge" : "askRadius") : "askSides", switches];
        case "arc": {
          const w = wayOf();
          return [w === "center" ? (n > 1 ? "askSweep" : n ? "askStart" : "askCenter") : w === "bulge" ? (n > 1 ? "askBulge" : n ? "askEnd" : "askStart") : w === "tangent" ? "askEnd" : n > 1 ? "askEnd" : n ? "askOnArc" : "askStart", n ? [] : ways];
        }
        case "spline": return [n ? "askNext" : "askStart", [...(n > 2 ? (["close"] as const) : []), ...(n ? (["undo"] as const) : []), ...switches]];
        case "ellipse": return [n > 3 ? "askTo2" : n > 2 ? "askFrom2" : n > 1 ? "askHalf" : n ? "askAxisEnd" : "askCenter", switches];
        case "cloud": {
          const w = wayOf();
          return [w === "object" ? "askRing" : w === "free" ? "askFree" : w === "corners" ? (n ? "askNext" : "askStart") : n ? "askOpposite" : "askCorner", n ? (w === "corners" ? (n > 2 ? ["close", "undo"] : ["undo"]) : []) : ways];
        }
        case "text": return ["askPlace", []];
        case "dim": {
          if (dimPicks()) return [wayIs("baseline", "chain") ? "askDimBase" : wayIs("angular") ? "askDimSecond" : "askDimObject", n || c.first ? [] : ways];
          const need = wayIs("ordinate") ? 1 : wayIs("angular") ? 3 : 2;
          return [wayIs("baseline", "chain") ? "askNext" : c.first || c.second || n >= need ? "askDimPlace" : n ? "askNext" : wayIs("ordinate") ? "askPoint" : "askDimFirst", n || c.first ? [] : ways];
        }
        case "mtext": return [n ? "askOpposite" : "askCorner", []];
        case "leader": return [n ? "askNotePlace" : "askArrow", []];
        case "leg": return [isOn("dropLeg") ? "askLegOff" : c.first ? "askArrow" : "askLeader", c.first ? [] : switches];
        case "symbol": return [n ? "askEnd" : wayIs("slope") ? "askStart" : "askPlace", n ? [] : ways];
        case "table":
        case "attribute": return ["askPlace", []];
        case "insert": return [n ? "askAngle2" : "askPlace", n ? [] : switches];
        case "define": return ["askBase", []];
        case "pin": return [c.first ? "askPinTo" : "askPinBlock", []];
        case "xline":
        case "ray": return [wayOf() === "through" || c.tool === "ray" ? (n ? "askThrough" : "askStart") : "askPlace", n ? [] : ways];
        case "hatch": return [c.placing ? "askOrigin" : "askInside", ["origin"]];
        case "stretch": return [n ? "askTo" : "askBase", []];
        case "align": return [n % 2 ? "askPairTo" : "askPairFrom", [...switches, ...(n ? (["undo"] as const) : [])]];
        case "array": return [wayOf() === "polar" ? "askCenter" : wayOf() === "along" ? "askAlong" : "askApply", ways];
        case "pline": return ["askPline", ["reverse", "decurve", "width", "clean", "close", "open"]];
        case "corner": return [c.first ? "askSecond" : "askFirst", []];
        case "chamfer": return [c.first ? "askSecond" : "askChamfer", []];
        case "break": return [c.first ? "askBreak2" : "askBreak1", []];
        case "fenceMove":
        case "fenceCopy": return [n ? "askTo" : "askBase", []];
        case "fenceObject": return ["askFence", []];
        case "move":
        case "copy": return [n ? "askTo" : "askBase", [...switches]];
        case "mirror": return [n ? "askAxis2" : "askAxis1", ["copy"]];
        case "rotate": return [n > 3 ? "askEdge4" : n > 2 ? "askEdge3" : n > 1 ? (isOn("reference") ? "askEdge2" : "askAngle2") : n ? (isOn("reference") ? "askEdge1" : "askAngle") : "askCenter", switches];
        case "scale": return [n > 3 ? "askEdge4" : n > 2 ? "askEdge3" : n > 1 ? (isOn("reference") ? "askEdge2" : "askScale2") : n ? (isOn("reference") ? "askEdge1" : "askScale") : "askBase", switches];
        case "offset": return [c.first ? (isOn("through") ? "askThrough" : "askSide") : "askOffset", switches];
        case "parallel": return [c.first ? "askSide" : "askOffset", switches];
        case "fillet": return [c.first ? "askSecond" : "askFillet", []];
        case "match": return [c.first ? "askMatch" : "askSource", []];
        case "trim": return ["askTrim", ["toExtend"]];
        case "extend": return ["askExtend", ["toTrim"]];
        case "split":
        case "addVertex":
        case "above": return ["askObject", []];
        default: return ["askPlace", []];
      }
    })();
    const copying = c.tool === "mirror" ? c.keep : c.copies;
    const flipped = (id: OptionId) => id !== "copy" && switches.includes(id) && isOn(id);
    const more: readonly OptionId[] = LOOPS.includes(c.tool) && c.made && !c.first && !letters.includes("undo") ? [...letters, "undo"] : letters;
    const options = more.map((id) => ({ id, letter: LETTERS[id][locale === "tr" ? 0 : 1].toLocaleUpperCase(locale), label: id === "arc" && c.curved && c.tool !== "ellipse" ? t("optionLine") : id === "copy" && copying ? t("optionMove") : `${t(`option_${id}`)}${flipped(id) ? " ✓" : ""}` }));
    if (q && gather) {
      const own = lettersOf(q.options, options.map((o) => o.letter));
      return { text: c.layerPick || c.removing ? t(has) : q.text, options: [...options, ...q.options.map((o, i) => ({ ...o, letter: own[i].toLocaleUpperCase(locale) }))], value: "" };
    }
    const d = fallback();
    const value = (c.tool === "offset" || c.tool === "parallel") && !c.first && !isOn("through") ? c.form.distance : (c.tool === "fillet" && !c.first) || (c.tool === "circle" && wayOf() === "tangents") ? c.form.radius : c.tool === "chamfer" && !c.first ? c.form.bevel1 : c.tool === "ellipse" && n > 1 ? "" : c.tool === "regular" && !n ? c.form.sides : d === null ? "" : formatExact(d);
    return { text: t(has), options, value };
  };
  /** Boş Enter'ın değeri: son kullanılan yarıçap, açı ya da katsayı. */
  const fallback = () => (c.points.length === 1 && !(c.tool === "circle" && wayOf() !== "radius") && !isOn("reference") && c.past[c.tool]) || null;
  /** Yakalananın adı ve kotunun nereden geldiği. */
  const snapText = (s: Snap) => [`${t(`snap_${s.kind}`)}${s.label ? ` ${s.label}` : ""}`, s.from ? `Z ${formatNumber(s.z, 2)} (${t(s.from === "surface" ? "heightSurface" : "heightObject")})` : ""].filter(Boolean).join(" · ");
  /** İmlecin altındaki nesne: tür, katman, ayırt edilemeyen ötekilerin sayısı. */
  const underText = () => {
    if (c.lockedLayer) return t("pickLocked", c.lockedLayer);
    const o = c.under[c.turnAt];
    if (!o) return "";
    const more = c.ties > 1 ? `+${c.ties - 1}` : "";
    return [`${t(`kind_${o.kind}` as MessageKey)} · ${o.layer}`, more].filter(Boolean).join("  ");
  };
  /** İmlecin yanındaki yazı: süren işin adı, istemi, altındaki nesne ve yakalanan nokta. */
  const badge = () => {
    if (!c.open) return "";
    if (c.preview !== null) return t("selectedMany", formatCount(c.preview));
    const p = ask();
    return [
      c.modes.tip && p && (c.tool !== "select" || c.confirm) ? `${p.text}${p.value ? ` <${p.value}>` : ""}` : c.tool === "flow" ? (c.flow?.title ?? "") : c.tool !== "select" ? t(key(c.tool)) : "", underText(), c.once && !c.snap ? t(`snap_${c.once}`) : "", c.snap ? snapText(c.snap) : "",
      c.tentative ? t("tentativeBadge") : "", !c.snap && c.track ? [...new Set(c.track.rays.map((r) => r.kind))].map((k) => t(`snap_${k}`)).join(" + ") : "",
    ].filter(Boolean).join(" · ");
  };
  /** Seçili nesnenin imlece yakın tutamağı; yoksa −1. */
  const gripAt = (p: P2 | null) => {
    if (!p || c.tool !== "select" || !c.grips.length) return -1;
    const max = GRIP * canvas.current!.pixel();
    let [best, k] = [Infinity, -1];
    // aynı uzaklıkta köşe, kenar ortasından öncedir
    c.grips.forEach((g, i) => {
      const d = distance(g.p, p) + (g.kind === "vertex" ? 0 : max * 1e-6);
      if (d < best) [best, k] = [d, i];
    });
    return best <= max && !c.grips[k].locked ? k : -1;
  };
  const fenceGripAt = (p: P2 | null) => {
    if (!p || !c.open || c.tool !== "select" || !c.fence) return -1;
    const far = handlesOf(c.fence.fence).map((v) => distance(v, p));
    const least = Math.min(...far);
    return least <= GRIP * canvas.current!.pixel() ? far.indexOf(least) : -1;
  };

  /** Seçimin aracın şimdiki yerindeki hali. */
  const moved = (p: P2): P2[][] | null => {
    if (c.tool === "paste") return c.clip.map((l) => l.map(([x, y]): P2 => [x + p[0], y + p[1]]));
    const [a, b] = c.points;
    if (a && (c.tool === "fenceMove" || c.tool === "fenceCopy")) return (c.parts?.parts ?? []).map((l) => l.map(([x, y]): P2 => [x + p[0] - a[0], y + p[1] - a[1]]));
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

  /** İmlecin yanındaki kutuların gösterdiği. */
  const boxOf = (b: P2, p: P2 | null) => {
    const d = settings().digits;
    const [w, l] = [p ? [p[0] - b[0], p[1] - b[1]] : [0, 0], c.lock];
    if (c.box2 === "rect") {
      const [u, v] = axes(c.axis?.turn ?? null);
      const [a, r] = [w[0] * u[0] + w[1] * u[1], w[0] * v[0] + w[1] * v[1]];
      return { labels: (c.axis ? [t("accuAhead"), t("accuRight")] : ["ΔE", "ΔN"]) as [string, string], values: [formatNumber(a, d), formatNumber(r, d)] as [string, string], held: [l.ahead !== null, l.right !== null] as [boolean, boolean] };
    }
    return { labels: [t("accuLength"), t("accuAngle")] as [string, string], values: [formatNumber(Math.hypot(w[0], w[1]), d), p && distance(b, p) ? formatNumber(turnTo(b, p), 4) : "–"] as [string, string], held: [l.length !== null, l.angle !== null] as [boolean, boolean] };
  };
  /** `b`'den `p`'ye açı: projenin biriminde ve yönünde; geçici eksende ileriden ölçülür. */
  const turnTo = (b: P2, p: P2) => {
    const grad = azimuth(b, p);
    if (!c.axis) return angleOf(grad);
    const from = ((((100 - (c.axis.turn * 200) / Math.PI) % 400) + 400) % 400);
    const right = (grad - from + 400) % 400;
    const g = c.angles.geodetic ? right : (400 - right) % 400;
    return c.angles.unit === "grad" ? g : g * 0.9;
  };
  /** Kutuya yazılan açının doğrultusu, radyan; `g` ve `°` projenin birimini ezer. */
  const headingOf = (text: string) => {
    const unit = /g$/i.test(text) ? Math.PI / 200 : /°$/.test(text) || c.angles.unit === "degree" ? Math.PI / 180 : Math.PI / 200;
    const a = (parseNumber(text.replace(/[g°]$/i, "")) ?? NaN) * unit;
    if (c.axis) return c.axis.turn + (c.angles.geodetic ? -a : a);
    return c.angles.geodetic ? Math.PI / 2 - a : a;
  };
  const hold = (k: 0 | 1, text: string | null) => {
    const rect = c.box2 === "rect";
    const v = text === null ? null : rect || !k ? parseNumber(text) : headingOf(text);
    const field = rect ? (k ? "right" : "ahead") : k ? "angle" : "length";
    c.lock = { ...c.lock, [field]: v === null || Number.isNaN(v) ? null : v };
    paint();
  };
  /** Kutuda Enter: gösterilen nokta alınır. */
  const accept = (text: string | null): unknown => {
    if (text) return enter(text);
    const p = aim();
    if (!p) return setNote(t("editBadInput"));
    onStep({ kind: "point", p, z: null, form: c.form });
    canvas.current?.reveal(p);
    return step(p, null);
  };
  const axis = async (what: "align" | "move" | "clear") => {
    // komut arama kutusundan verildiyse imleç çizimden çıkmıştır
    const from = c.at ?? c.seen;
    if (what === "clear") c.axis = null;
    else if (!from) return;
    else if (what === "move") {
      const p = c.snap ? ([c.snap.x, c.snap.y] as P2) : from;
      c.axis = { o: p, turn: c.axis?.turn ?? 0 };
    } else {
      const [edge] = await editSnaps({ x: from[0], y: from[1], max: reach(), from: null, visible: c.visible, kinds: [], order: [], only: "nearest", surface: false });
      const own = edge ? edge.dir : selectedEdge(from);
      if (own === null || own === undefined) return setNote(t("axisNoEdge"));
      // yinelenince ters yöne bakar
      const same = c.axis && Math.abs(Math.sin(c.axis.turn - own)) < 1e-12 && Math.cos(c.axis.turn - own) > 0;
      c.axis = { o: c.axis?.o ?? null, turn: same ? own + Math.PI : own };
      c.box2 = "rect";
    }
    c.lock = FREE;
    paint();
  };
  /** Seçili çizginin imlece en yakın kenarının doğrultusu. */
  const selectedEdge = (p: P2) => {
    const v = c.single?.vertices ?? [];
    const edges = v.map((a, i) => [a, v[i + 1] ?? (c.single!.closed ? v[0] : a)] as const).filter(([a, b]) => distance(a, b) > 0);
    const far = edges.map(([a, b]) => {
      const l = distance(a, b);
      const k = Math.min(l, Math.max(0, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / l)) / l;
      return distance(p, [a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1])]);
    });
    const e = edges[far.indexOf(Math.min(...far))];
    return e ? Math.atan2(e[1][1] - e[0][1], e[1][0] - e[0][0]) : null;
  };

  const paint = useCallback(() => {
    const [SELECTED, DRAFT, SNAP] = [theme("select"), theme("change"), theme("snap")];
    const s: Sketch = { shapes: [], marks: [] };
    const line = (points: P2[], color: string, more = {}) => points.length > 1 && s.shapes.push({ points, color, ...more });
    let measure = "";
    const FENCE = theme("fence");
    if (c.fence) {
      const f = c.fenceGrip >= 0 && c.at ? reshape(c.fence.fence, c.fenceGrip, aim() ?? c.at) : c.fence.fence;
      const { points, closed } = outlineOf(f);
      line(points, FENCE, { dashed: true, closed, width: 1.5 });
      c.hotFence = c.fenceGrip < 0 ? fenceGripAt(c.at) : -1;
      if (c.open && c.tool === "select") handlesOf(f).forEach((at, i) => s.marks.push({ at, color: FENCE, square: true, hot: i === c.hotFence || i === c.fenceGrip }));
    }
    let box: Parameters<BoxHandle["show"]>[0] = null;
    if (c.open) {
      const p = aim();
      for (const l of c.first?.shape ?? []) line(l, SELECTED);
      // çizginin kendisini çizici, seçim renginde çizer (`picked`)
      if (c.single?.closed) for (const l of c.outline) line(l, "transparent", { fill: theme("select-fill") });
      c.hot = c.grip < 0 ? gripAt(c.at) : -1;
      const over = c.single ? c.grips[c.grip >= 0 ? c.grip : c.hot] : undefined;
      setNear(over?.kind === "vertex" ? over.index : null);
      const corners = c.single?.vertices ?? [];
      if (c.edge && corners[c.edge.index]) {
        const [a, b] = [corners[c.edge.index], corners[(c.edge.index + 1) % corners.length]];
        line([[a[0], a[1]], [b[0], b[1]]], SNAP, { width: 3 });
      }
      if (c.tool === "select") c.grips.slice(0, GRIPS).forEach((g, i) => s.marks.push({ at: [g.p[0], g.p[1]], color: i === c.grip ? DRAFT : g.locked ? theme("faint") : g.kind === "vertex" ? SELECTED : theme("select-light"), square: true, hot: i === c.hot }));
      // tutamacın üstünde
      if (c.mark !== null && corners[c.mark]) s.marks.push({ at: [corners[c.mark][0], corners[c.mark][1]], color: SNAP, square: true, hot: true });
      const v = c.points;
      // yarı saydam: imlece bağlı, henüz kesin olmayan kısım
      const LOOSE = `${DRAFT}80`;
      const pending = pendingAt(p);
      if (!pending) [c.trial, c.asking] = [null, ""];
      const tried = c.trial && !moving() ? c.trial.lines : null;
      for (const l of tried ?? []) line(l, DRAFT, { width: 1.5 });
      for (const [a, b] of c.gaps) {
        line([a, b], theme("bad"), { dashed: true });
        const r = Math.max(distance(a, b) / 2, 9 * canvas.current!.pixel());
        line(circle([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], r), theme("bad"), { width: 2.5 });
      }
      if (c.cut) line(c.cut, c.tool === "cloud" ? DRAFT : theme("bad"), { dashed: true });
      if (c.area2 && c.tool === "stretch") line(c.area2, theme("crossing"), { closed: true, dashed: true, width: 1 });
      if (c.tool === "align") for (let i = 0; i + 1 < v.length; i += 2) line([[v[i][0], v[i][1]], [v[i + 1][0], v[i + 1][1]]], SNAP, { dashed: true, width: 1 });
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
          if (v.length > 1 && (c.tool === "area" || c.tool === "polygon" || c.tool === "fencePolygon")) {
            line([p, [v[0][0], v[0][1]]], LOOSE);
            line(flatten([...bent, q]), "transparent", { fill: `${DRAFT}22`, closed: true });
          }
        } else if (((c.tool === "rect" && !isOn("turned")) || c.tool === "fenceRect") && v[0]) !tried && line([[v[0][0], v[0][1]], [p[0], v[0][1]], p, [v[0][0], p[1]]], LOOSE, { closed: true });
        else if (((c.tool === "circle" && wayOf() === "radius") || c.tool === "fenceCircle") && v[0]) !tried && line(circle([v[0][0], v[0][1]], distance(v[0], p)), LOOSE);
        else if (c.tool === "regular" && v[0] && !isOn("outer")) !tried && line(ngon([v[0][0], v[0][1]], p, sides()), LOOSE, { closed: true });
        else if (c.tool === "arc" && v.length && wayOf() === "three") !tried && line(v.length > 1 ? arc3([v[0][0], v[0][1]], [v[1][0], v[1][1]], p) : [[v[0][0], v[0][1]], p], LOOSE);
        else if (v.length) line([[v.at(-1)![0], v.at(-1)![1]], p], LOOSE, { dashed: true });
        const from = last();
        if (from && c.tool !== "text") measure = `${withUnit("length", distance(from, p), 3)} · ${formatAngle(azimuth(from, p))}`;
        if (c.tool === "angle" && v.length > 1 && wayOf() !== "lines") measure = formatAngle(turnAt([v[0][0], v[0][1]], [v[1][0], v[1][1]], p));
        if ((c.tool === "measure" || c.tool === "area") && v.length > 1) {
          const all = flatten([...v, q]);
          let total = 0;
          for (let i = 1; i < all.length; i++) total += distance(all[i - 1], all[i]);
          measure += ` · ${t("editTotal")} ${withUnit("length", total, 3)} · ${t("editArea")} ${withUnit("area", Math.abs(area(all)), 2)}`;
        }
      }
      if (c.fencing) {
        line(v.map((q): P2 => [q[0], q[1]]).concat(p ? [p] : []), FENCE, { dashed: true, closed: c.fencing === "fencePoly", width: 1.5, ...(c.fencing === "fencePoly" ? { fill: `${FENCE}1a` } : {}) });
      }
      const extra = c.tool === "flow" ? c.flow?.draw?.(wants() === "point" ? p : null) : null;
      if (extra) [s.shapes, s.marks] = [[...s.shapes, ...extra.shapes], [...s.marks, ...extra.marks]];
      if (c.tool === "flow" && req()?.mark) s.marks.push({ at: req()!.mark!, color: DRAFT, hot: true });
      if (c.tool === "flow") for (const v0 of c.points) s.marks.push({ at: [v0[0], v0[1]], color: DRAFT });
      for (const x of c.tool === "flow" ? [] : v) s.marks.push({ at: [x[0], x[1]], color: DRAFT });
      for (const a of c.sums) for (const l of a.shape) line(l, a.minus ? theme("bad") : DRAFT, { closed: true, fill: `${a.minus ? theme("bad") : DRAFT}22` });
      if (c.tool === "around" && c.nearby) {
        const n = c.nearby;
        const word = (at: P2, label: string) => s.marks.push({ at, color: SNAP, label, plain: true, mono: true });
        n.sides.forEach((d, i) => {
          if (d === null) return;
          const to: P2 = [n.at[0] + [1, 0, -1, 0][i] * d, n.at[1] + [0, 1, 0, -1][i] * d];
          line([n.at, to], SNAP, { dashed: true, width: 1 });
          word([(n.at[0] + to[0]) / 2, (n.at[1] + to[1]) / 2], `${formatNumber(d, 3)}`);
        });
        if (n.near) {
          line([n.at, n.near.at], DRAFT);
          measure = `⊥ ${withUnit("length", n.near.distance, 3)} · ${t("editLength")} ${withUnit("length", n.near.length, 3)}`;
        }
        if (n.area !== null) measure += ` · ${t("editArea")} ${withUnit("area", n.area, 2)}`;
      }
      if (c.parts) {
        for (const l of c.parts.rest) line(l, theme("faint"), { width: 1 });
        for (const l of c.parts.parts) line(l, FENCE);
      }
      const window = c.box ?? (c.corner && c.at ? { path: [c.corner.a, c.at], turn: c.corner.turn, ctrl: false } : null);
      if (window) {
        const { path, turn } = window;
        const crossing = crossingOf(path, turn, window.ctrl);
        const color = theme(crossing ? "crossing" : "select");
        const [a, b] = path;
        // ekranın yatayına göre köşeler
        const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
        const w = (b[0] - a[0]) * ux + (b[1] - a[1]) * uy;
        line(path.length > 2 ? path : [a, [a[0] + w * ux, a[1] + w * uy], b, [b[0] - w * ux, b[1] - w * uy]], color, { closed: true, width: 1, dashed: crossing, fill: `${color}1a` });
      }
      for (const q of c.acquired) s.marks.push({ at: q.p, color: SNAP, cross: true });
      if (!c.snap) for (const q of c.track?.rays ?? []) line([q.p, c.track!.p], SNAP, { dotted: true, width: 1 });
      if (c.axis && wants() === "point") {
        const o = base() ?? p;
        const px = canvas.current!.pixel();
        const [u, right] = axes(c.axis.turn);
        if (o) {
          line([o, [o[0] + 70 * px * u[0], o[1] + 70 * px * u[1]]], theme("bad"));
          line([o, [o[0] + 35 * px * right[0], o[1] + 35 * px * right[1]]], theme("good"));
        }
      }
      if (c.tentative) s.marks.push({ at: c.tentative.p, color: SNAP, glyph: c.tentative.snap?.kind ?? "track" });
      if (c.snap) s.marks.push({ at: [c.snap.x, c.snap.y], color: SNAP, glyph: c.snap.kind, label: snapText(c.snap) });
      const b = base();
      if (b && c.modes.tip && wants() === "point" && (c.grip >= 0 || c.fenceGrip >= 0 || c.fencing || BOXED.includes(c.tool) || (c.tool === "flow" && req()?.kind === "point"))) box = boxOf(b, p);
    }
    boxes.current?.show(box);
    if (measured.current) measured.current.value = measure;
    canvas.current?.want(wants(), c.tool === "trim" && wants() === "object");
    canvas.current?.badge(badge(), c.open && !!c.lockedLayer);
    const prompt = ask();
    const asked = JSON.stringify(prompt);
    if (asked !== c.prompt) {
      c.prompt = asked;
      onPrompt(prompt);
    }
    for (const { p } of c.loose.slice(0, GRIPS)) s.marks.push({ at: p, color: theme("bad"), plain: true, label: `⚠ ${t("noteLoose")}`, down: 14 });
    canvas.current?.sketch(s, 1);
    if (section.current) Object.assign(section.current.dataset, { lines: String(c.trial?.lines.length ?? 0), trial: c.asking, grip: c.grip < 0 ? "" : c.gripWay });
    void tryout();
  }, []);
  useEffect(paint);
  useEffect(() => setBoxHost(canvas.current?.boxes() ?? null), []);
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

  /** Taşınan şekil arayüzde çizilir: çok nesnede de imlecin gerisinde kalmaz. */
  const moving = () => ["move", "copy", "mirror"].includes(c.tool) || (["rotate", "scale"].includes(c.tool) && !isOn("reference"));
  const numberOf = (k: keyof Form) => parseNumber(c.form[k]) ?? 0;
  /** Tarama alanlarının deseni. */
  const fillOf = (f: Form = c.form): FillStyle => {
    const n = (k: keyof Form) => parseNumber(f[k]) ?? NaN;
    return { name: f.pattern, angle: n("patternAngle"), scale: n("patternScale"), origin: [n("originX"), n("originY")], transparency: n("transparency") };
  };
  /** Dizi alanlarının kuralı. */
  const specOf = (center: P2 | null): ArraySpec => {
    const [count, sweep, spacing] = [Math.round(numberOf("count")), numberOf("sweep"), parseNumber(c.form.spacing)];
    if (wayOf("array") === "polar") return { kind: "polar", c: center ?? [0, 0], count, step: Math.abs(sweep) >= 360 ? sweep / count : sweep / (count - 1), rotate: c.turning };
    if (wayOf("array") === "along") return { kind: "path", count, spacing, align: c.turning };
    return { kind: "rect", rows: Math.round(numberOf("rows")), columns: Math.round(numberOf("columns")), u: [numberOf("dx"), 0], v: [0, numberOf("dy")] };
  };
  const cloudSize = () => numberOf("size");
  /**
   * İmleç `p`'deyken tıklansa gidecek istek. Önizleme bu isteği dener, tıklama aynısını gönderir. `done`: tıklama işi
   * bitirir; değilse nokta alınır, araç sürer. `value`: komut satırına yazılan sayı.
   */
  const pendingAt = (p: P2 | null, height = z(), value: number | null = null): { r: Change; done: boolean } | null => {
    const v = c.points;
    const at = (i: number): P2 => [v[i][0], v[i][1]];
    const end = (r: Change) => ({ r, done: true });
    const layer = c.layer;
    if (c.confirm) return null;
    if (c.edge && c.ids.length === 1 && c.tool === "select" && c.grip < 0) {
      const area = parseNumber(c.edge.area);
      return area && area > 0 ? end({ cmd: "edgeArea", id: c.ids[0], index: c.edge.index, area }) : null;
    }
    if (c.grip >= 0) {
      const g = c.grips[c.grip];
      if (!g || !p) return null;
      const o: P2 = [g.p[0], g.p[1]];
      const copy = c.copies || c.ctrl;
      if (c.gripWay === "stretch") {
        // seçilenlerin aynı yerdeki tutamakları birlikte taşınır
        const items = [g, ...c.grips.filter((q) => q !== g && !q.locked && q.kind === "vertex" && g.kind === "vertex" && distance(q.p, g.p) <= SAME)].map(({ id, kind, index }) => ({ id, kind, index }));
        return end({ cmd: "grip", items, to: p, ...(c.useZ && c.snap?.from ? { z: c.snap.z } : {}), copy, shared: settings().shared && g.kind === "vertex" });
      }
      if (!distance(o, p) && value === null) return null;
      if (c.ids.length > TRIED && value === null && c.gripWay !== "move") return null;
      if (c.gripWay === "move") return end({ cmd: "move", ids: c.ids, d: [p[0] - o[0], p[1] - o[1]], copy });
      if (c.gripWay === "mirror") return end({ cmd: "mirror", ids: c.ids, a: o, b: p, copy });
      if (c.gripWay === "rotate") return end({ cmd: "rotate", ids: c.ids, c: o, deg: value ?? (Math.atan2(p[1] - o[1], p[0] - o[0]) * 180) / Math.PI, copy });
      // seçimin tutamağa en uzak noktası imlecin uzaklığına gelir
      const far = Math.max(...c.outline.flatMap((l) => l.map((q) => distance(q, o))));
      return far || value !== null ? end({ cmd: "scale", ids: c.ids, c: o, k: value ?? distance(o, p) / far, copy }) : null;
    }
    const over = c.hoverId !== null && c.at ? { id: c.hoverId, at: c.at } : null;
    if (c.tool === "circle" && wayOf() === "tangents")
      return c.first && over ? end({ cmd: "add", shapes: [{ kind: "tangent", a: c.first.id, pa: c.first.at, b: over.id, pb: over.at, r: value ?? numberOf("radius") }], layer }) : null;
    if (c.tool === "cloud" && wayOf() === "object") return over && end({ cmd: "cloudOf", ids: [over.id], size: cloudSize(), keep: false });
    if (c.tool === "cloud" && wayOf() === "free") return c.cut && c.cut.length > 2 ? end({ cmd: "add", shapes: [{ kind: "cloud", ring: c.cut, size: cloudSize() }], layer }) : null;
    if (c.tool === "text" && (c.form.align !== "0,0" || c.form.style || c.form.text.includes("{"))) return p && linePending(p);
    if (DRAWS.includes(c.tool)) {
      const s = shapeOf({ tool: c.tool, way: wayOf(), on: isOn, points: v, form: { size: cloudSize(), corner: numberOf("corner"), sides: sides(), width: numberOf("width"), width2: numberOf("width2") }, tail: c.tail }, p, height, value);
      const guide = c.tool === "xline" || c.tool === "ray";
      return s && { r: { cmd: "add", shapes: [s.shape], layer: guide ? GUIDES : layer }, done: s.done };
    }
    if (c.tool === "trim" || c.tool === "extend") {
      const extend = (c.tool === "extend") !== c.shift;
      if (c.cut) return end({ cmd: "trimLine", path: c.cut, extend, visible: c.visible });
      return over && end({ cmd: extend ? "extend" : "trim", id: over.id, x: over.at[0], y: over.at[1], visible: c.visible });
    }
    if (CORNERS.includes(c.tool)) return c.first && over ? end({ cmd: "fillet", a: c.first.id, pa: c.first.at, b: over.id, pb: over.at, r: c.tool === "fillet" ? numberOf("radius") : 0, ...(c.tool === "chamfer" ? { chamfer: [numberOf("bevel1"), numberOf("bevel2")] as P2 } : {}) }) : null;
    if (c.tool === "array" && c.ready) {
      const w = wayOf();
      // düzenlenen dizinin merkezi ve yolu bellidir
      if (c.series !== null) return end({ cmd: "seriesEdit", id: c.series, spec: specOf(c.points[0] ? at(0) : null) });
      if (w === "along") return over && !c.ids.includes(over.id) ? end({ cmd: "series", ids: c.ids, path: over.id, spec: specOf(null) }) : null;
      return w === "polar" && !p ? null : end({ cmd: "series", ids: c.ids, path: null, spec: specOf(p) });
    }
    if (c.tool === "align" && c.ready) {
      const all = p && v.length % 2 ? [...v, p] : v;
      const pairs = Array.from({ length: all.length >> 1 }, (_, i): [P2, P2] => [[all[2 * i][0], all[2 * i][1]], [all[2 * i + 1][0], all[2 * i + 1][1]]]);
      return pairs.length ? { r: { cmd: "align", ids: c.ids, pairs, scale: isOn("resize"), copy: c.copies }, done: !p } : null;
    }
    if (!p) return null;
    if (NOTES.includes(c.tool) || c.tool === "leg" || c.tool === "pin" || c.tool === "define") return notePending(p, over);
    if (c.tool === "hatch") return c.placing ? null : end({ cmd: "hatch", at: p, area: canvas.current!.seen(), visible: c.visible, style: fillOf(), layer });
    if (THEN_POINT.includes(c.tool)) {
      if (!c.first) return null;
      const id = c.first.id;
      if (c.tool === "break") return end({ cmd: "break", id, a: c.first.at, b: p });
      const through = c.tool === "offset" && isOn("through");
      const d = through ? 1 : numberOf("distance");
      if (!(d > 0)) return null;
      return end({ cmd: "offset", id, distance: d, side: p, ...(through ? { through: p } : {}), replace: c.tool === "parallel" ? !c.copies : isOn("erase"), ...(c.tool === "offset" && isOn("current") ? { layer } : {}), count: c.tool === "offset" && !through ? Math.max(1, Math.round(numberOf("times"))) : 1 });
    }
    if (!v.length || selecting()) return null;
    const d: P2 = [p[0] - v[0][0], p[1] - v[0][1]];
    switch (c.tool) {
      case "stretch": return c.area2 && end({ cmd: "stretch", ids: c.ids, area: c.area2, d });
      case "move": return end({ cmd: "move", ids: c.ids, d, copy: false });
      case "copy": return isOn("series") ? end({ cmd: "series", ids: c.ids, path: null, spec: { kind: "rect", rows: 1, columns: Math.round(numberOf("count")), u: d, v: [0, 0] } }) : end({ cmd: "move", ids: c.ids, d, copy: true });
      case "mirror": return distance(at(0), p) ? end({ cmd: "mirror", ids: c.ids, a: at(0), b: p, copy: c.keep }) : null;
      case "rotate":
      case "scale": {
        const [n, ref, turning] = [v.length, isOn("reference"), c.tool === "rotate"];
        const of = (a: P2, b: P2) => (turning ? (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI : distance(a, b));
        const done = (k: number) => end(turning ? { cmd: "rotate", ids: c.ids, c: at(0), deg: k, copy: c.copies } : { cmd: "scale", ids: c.ids, c: at(0), k, copy: c.copies });
        if (value !== null && n === (ref ? 3 : 1)) return done(!ref ? value : turning ? value - of(at(1), at(2)) : value / of(at(1), at(2)));
        const [a, b] = ref ? (n > 3 ? [of(at(1), at(2)), of(at(3), p)] : [0, 0]) : n > 1 ? [of(at(0), at(1)), of(at(0), p)] : [0, 0];
        return (turning ? n > (ref ? 3 : 1) : a && b) ? done(turning ? b - a : b / a) : null;
      }
    }
    return null;
  };
  /** Hizalı, biçemli ya da alanlı tek satır yazı. */
  const linePending = (p: P2): { r: Change; done: boolean } | null => {
    const [height, rot] = [parseNumber(c.form.height), parseAngle(c.form.angle || "0")];
    if (!c.form.text.trim() || !height || !(height > 0) || Number.isNaN(rot)) return null;
    return { r: { cmd: "note", job: { op: "line", p, height, rot, text: c.form.text, align: c.form.align.split(",").map(Number) as P2, style: c.form.style || null, layer: c.layer } }, done: true };
  };
  /** Ölçü, işaret çizgisi, sembol, tablo ve blok: imleç `p`'deyken tıklansa gidecek istek. */
  const notePending = (p: P2, over: { id: number; at: P2 } | null): { r: Change; done: boolean } | null => {
    const f = c.form;
    const layer = c.layer;
    const v = c.points.map((q): P2 => [q[0], q[1]]);
    const end = (job: NoteJob, from?: BlockFrom[]) => ({ r: { cmd: "note", job, ...(from?.length ? { blocks: from } : {}) } as Change, done: true });
    const height = parseNumber(f.height);
    const tall = height && height > 0 ? height : null;
    switch (c.tool) {
      case "dim": {
        const kind = DIM_KINDS[wayOf()!]!;
        const extra = { ...(f.dimStyle ? { style: f.dimStyle } : {}), ...(f.dimText.trim() ? { text: f.dimText.trim() } : {}), ...(kind === "rotated" ? { angle: numberOf("turn") } : {}), layer };
        if (kind === "baseline" || kind === "chain") return c.based === null ? null : end({ op: "dim", kind, picks: [{ p }], place: p, base: c.based, ...extra });
        const objects = [c.first, c.second].filter((o) => o !== null).map((o) => ({ p: o.at, id: o.id }));
        // imlecin altındaki ikinci nesneyle açı
        if (c.first && !c.second && over && over.id !== c.first.id && wayIs("smart", "angular")) return { r: end({ op: "dim", kind, picks: [...objects, { p: over.at, id: over.id }], place: p, ...extra }).r, done: false };
        const need = kind === "ordinate" ? 1 : kind === "angle" ? 3 : 2;
        const ready = objects.length ? kind !== "angle" || objects.length === 2 : v.length >= need;
        return ready ? end({ op: "dim", kind, picks: objects.length ? objects : v.slice(0, need).map((p) => ({ p })), place: p, ...extra }) : null;
      }
      case "leader":
        if (!v.length || !distance(v[0], p) || !(f.leaderText.trim() || f.leaderBlock)) return null;
        return end({ op: "leader", points: [p, v[0]], text: f.leaderText.replaceAll("\\P", "\n"), block: f.leaderBlock || null, style: f.dimStyle, height: null, layer });
      case "leg": return c.first && end({ op: "leg", id: c.first.id, to: p });
      case "pin": return c.first && end({ op: "pin", id: c.first.id, to: p });
      case "symbol": {
        const sign = ({ level: "level", slope: "slope", station: "control" } as const)[wayOf() as "level" | "slope" | "station"];
        if (!tall || (sign === "slope" && (!v.length || !distance(v[0], p)))) return null;
        return end({ op: "symbol", sign, points: sign === "slope" ? [v[0], p] : [p], height: tall, style: f.dimStyle, layer });
      }
      case "table": {
        const of = f.table ? (JSON.parse(f.table) as { cells: string[][]; data?: TableData; uses?: number[] }) : null;
        return of && tall ? end({ op: "table", p, height: tall, layer, ...of }) : null;
      }
      case "attribute": {
        const rot = parseAngle(f.angle || "0");
        return tall && f.tag.trim() && !Number.isNaN(rot) ? end({ op: "attribute", p, height: tall, rot, tag: f.tag.trim(), prompt: f.prompt, default: f.default, hidden: !!f.hidden, layer }) : null;
      }
      case "define": return c.ready && f.block.trim() ? end({ op: "define", name: f.block.trim(), base: p, ids: c.ids, convert: !!f.convert, layer }) : null;
      case "insert": {
        const [k, turned] = [parseNumber(f.grow), parseAngle(f.angle || "0")];
        if (!f.block || !k || !(k > 0) || Number.isNaN(turned)) return null;
        const aimed = isOn("aimed");
        const rot = aimed && v.length ? (distance(v[0], p) ? (Math.atan2(p[1] - v[0][1], p[0] - v[0][0]) * 180) / Math.PI : null) : turned;
        if (rot === null) return null;
        const seat: Seat = { p: v[0] ?? p, scale: [isOn("flip") ? -k : k, k], rot };
        const job: NoteJob = { op: "place", name: f.block, seats: [seat], layer, values: f.values ? (JSON.parse(f.values) as Record<string, string>) : {}, relative: isOn("relative"), tie: isOn("tie") };
        return { r: end(job, f.from ? [JSON.parse(f.from) as BlockFrom] : []).r, done: !aimed || v.length > 0 };
      }
    }
    return null;
  };
  /** İlk nesneden sonra imlecin altındaki, onunla ölçülebiliyorsa. */
  const measurable = async (at: P2): Promise<Candidate | null> => {
    const o = await underAt(at);
    if (!o || !c.first) return o;
    if (o.id === c.first.id) return null;
    const r = notePending(at, { id: o.id, at });
    return r && !r.done && (await editTrial(r.r).catch(() => null)) ? o : null;
  };
  /** Bekleyen isteği dener; imleç bu sırada kaydıysa yeniden. Aynı anda tek deneme. */
  const tryout = async () => {
    if (c.trying) return;
    c.trying = true;
    try {
      for (;;) {
        const r = c.open && c.live && c.ids.length <= TRIED ? pendingAt(aim())?.r : undefined;
        const asking = r ? JSON.stringify(r) : "";
        if (asking === c.asking && (asking || !c.trial)) break;
        const found = r ? await editTrial(r).catch(() => null) : null;
        if (!c.live) return;
        [c.asking, c.trial] = [asking, found];
        c.gaps = c.tool === "hatch" ? (found?.report?.gaps ?? []) : [];
        paint();
      }
      showTrial(c.trial);
    } finally {
      c.trying = false;
    }
  };
  /** Panelde etkilenecekler; aynıysa yeniden çizilmez. */
  const showTrial = (t: Trial | null) => {
    const { labels, fills, arrays, broken, effects } = t ?? { labels: 0, fills: 0, arrays: 0, broken: 0, effects: [] };
    const next = t && { labels, fills, arrays, broken, effects, removed: t.removed.length };
    const key = JSON.stringify(next);
    if (key === c.shown) return;
    c.shown = key;
    setTrial(next);
  };
  /** Bağlı nesne ya da hesap etkileniyorsa önce söyler, Enter ile yapar. */
  const guarded = async (r: Extract<Change, { cmd: "delete" | "explode" }>, after: "select" | "clear") => {
    const found = r.ids.length <= WARNED ? await editTrial(r).catch(() => null) : null;
    const told = found ? effectsOf(found) : [];
    if (!told.length) return act(r, after);
    showTrial(found);
    c.confirm = { text: t(r.cmd === "delete" ? "affectDelete" : "affectExplode", formatCount(r.ids.length), told.join(", ")), run: () => act(r, after) };
    setNote(c.confirm.text);
    paint();
  };

  /** Yakalama adayları: önce çizilen taslağın kendi köşeleri, sonra çizim. */
  const snapsAt = async (at: P2, max: number): Promise<Snap[]> => {
    if (!c.modes.snap && !c.once) return [];
    // son köşe yakalanmaz: aynı yere ikinci nokta konmaz
    const own = (!c.once || c.once === "end") && PATHS.includes(c.tool) ? c.points.slice(0, -1).find((v) => distance(v, at) <= max) : undefined;
    const list: Snap[] = own ? [{ kind: "end", x: own[0], y: own[1], z: own[2], from: "object", dir: null, label: null }] : [];
    const core = (k: SnapKind): boolean => (CORE_SNAPS as readonly string[]).includes(k);
    const { snaps, snapOrder } = settings();
    const kinds = snaps.filter(core);
    if (c.once ? !core(c.once) : !kinds.length) return list;
    return [...list, ...(await editSnaps({ x: at[0], y: at[1], max, from: last(), visible: c.visible, kinds, order: snapOrder.filter(core), only: c.once, surface: kinds.includes("surface") }).catch(() => []))];
  };
  /** İmlecin yakaladığı nokta ve oturduğu hiza. */
  const resolve = async (at: P2) => {
    if (req()?.free) return void ([c.snap, c.track] = [null, null]);
    const max = reach();
    const found = await snapsAt(at, max);
    // yüzey her yerde vardır: yer tutmaz, yalnız kotu verir
    const list = found.filter((s) => s.kind !== "surface" || c.once);
    const k = list.map((s) => `${s.kind}${s.x},${s.y}`).join(";");
    if (k !== c.snapKey) [c.snapKey, c.snapAt] = [k, 0];
    c.snaps = list;
    c.snap = list[c.snapAt % (list.length || 1)] ?? null;
    c.track = null;
    if (c.snap && c.snap.kind !== "nearest") return;
    const o = settings();
    const aid = (k: "extension" | "parallel") => (c.once ? c.once === k : c.modes.snap && o.snaps.includes(k));
    const from = last();
    const turn = c.axis?.turn ?? 0;
    const rays = raysOf(c.acquired, { track: c.modes.track && !c.once, extension: aid("extension"), parallel: aid("parallel"), step: c.modes.polar ? o.polarStep : null, from, turn });
    if (!rays.length) return;
    // nokta bir doğrultuya bağlıysa hizayla o doğrultuda kesişir
    const b = base();
    const g = guided(at);
    const only: Ray | null = b && c.lock.angle !== null ? { p: b, d: unit(c.lock.angle), kind: "track" } : from && (c.modes.ortho || (c.modes.polar && (g[0] !== at[0] || g[1] !== at[1]))) && distance(from, g) ? { p: from, d: c.modes.ortho && !turn ? (g[1] === from[1] ? [1, 0] : [0, 1]) : [(g[0] - from[0]) / distance(from, g), (g[1] - from[1]) / distance(from, g)], kind: "track" } : null;
    c.track = align(only ? g : at, rays, max, only);
    if (c.track) c.snap = null;
  };
  /** Yakalanan noktanın üstünde durunca nokta edinilir. */
  const dwell = () => {
    const [s, d, o] = [c.snap, c.dwell, settings()];
    const k = s && wants() === "point" ? `${s.x},${s.y}` : "";
    if (k === d.key) return;
    clearTimeout(d.timer);
    d.key = k;
    if (!s || !k) return;
    const line = s.kind === "nearest";
    if (line ? !(o.snaps.includes("parallel") || c.once === "parallel") : !(c.modes.track || o.snaps.includes("extension") || o.snaps.includes("parallel"))) return;
    d.timer = window.setTimeout(() => {
      if (!c.live || c.dwell.key !== k) return;
      const p: P2 = [s.x, s.y];
      c.acquired = [...c.acquired.filter((q) => q.p[0] !== p[0] || q.p[1] !== p[1]), { p, dir: s.dir, end: s.kind === "end", line }].slice(-ACQUIRED);
      paint();
    }, DWELL);
  };
  /** Kutudaki adaylar: sıradaki, Shift+Boşluk ile değişir. */
  const underAt = async (p: P2, max = pickReach()) => {
    const o = settings();
    const r = await editChoose({ x: p[0], y: p[1], max, pixel: canvas.current!.pixel(), visible: c.layerPick ? c.visible : seen(), selected: c.ids.length > SENT ? [] : c.ids, fill: o.pickFill, areas: o.pickInside && !picks() ? c.areas : [] }).catch((): Under => ({ list: [], ties: 0, locked: null }));
    if (r.list.length !== c.under.length || r.list.some((q, i) => q.id !== c.under[i].id)) c.turnAt = 0;
    // komutun istediği tür, üstündeki başka türün altında kalmaz
    const kinds = req()?.kinds;
    const fit = kinds && !c.layerPick ? r.list.filter((q) => kinds.includes(q.kind)) : [];
    if (fit.length && fit.length < r.list.length) [r.list, r.ties] = [fit, Math.min(r.ties, fit.length)];
    [c.under, c.ties, c.lockedLayer] = [r.list, r.ties, r.locked ?? ""];
    return r.list[c.turnAt] ?? null;
  };
  /** İmlecin altındakini vurgular. */
  const highlight = async (id: number | null) => {
    if (id === c.hoverId) return;
    c.hoverId = id;
    const glow = id === null || c.ids.includes(id) ? null : await editGlow([id]).catch(() => null);
    // bu sırada seçildiyse ya da araç değiştiyse vurgulanmaz
    if (c.live && c.hoverId === id) canvas.current?.hover(glow);
  };
  /** İmlecin altında ne var: araç nokta istiyorsa yakalama, nesne istiyorsa nesne. Aynı anda tek istek. */
  const seek = useCallback(async () => {
    if (c.seeking) return;
    c.seeking = true;
    try {
      for (;;) {
        const { at, tool } = c;
        const object = c.open && at && !c.confirm && !c.box && !c.corner && (selecting() || picks());
        if (object) [c.snap, c.track] = [null, null];
        else [c.under, c.ties, c.lockedLayer] = [[], 0, ""];
        let o = object ? await underAt(at) : null;
        if (c.open && at && !object && wants() === "point") {
          await resolve(at);
          if (dimEither() && (!c.snap || c.snap.kind === "nearest")) o = await measurable(at);
        } else [c.snap, c.track] = [null, null];
        // pencere sürerken vurgu onun aldıklarıdır
        if (!c.box && !c.corner) await highlight(o?.id ?? null);
        if (!c.live) return;
        if (c.at !== at || c.tool !== tool) continue;
        dwell();
        paint();
        return;
      }
    } finally {
      c.seeking = false;
    }
  }, []);
  const framed = (path: P2[], crossing: boolean, turn: number) =>
    path.length > 2 ? editFenced({ kind: "polygon", points: path.map(([x, y]) => [x, y, 0]) }, crossing ? "crossing" : "inside", seen()) : editWindow(path[0], path[1], crossing, turn, seen());
  /** Süren pencerenin alacakları vurgulanır; aynı anda tek istek. */
  const preview = async () => {
    if (c.previewing) return;
    c.previewing = true;
    try {
      for (;;) {
        const w = c.box ?? (c.corner && c.at ? { path: [c.corner.a, c.at], turn: c.corner.turn, ctrl: false } : null);
        if (!w) break;
        const crossing = crossingOf(w.path, w.turn, w.ctrl);
        const found = await framed(w.path, crossing, w.turn).catch(() => []);
        const glow = found.length && found.length <= GLOWS ? await editGlow(found).catch(() => null) : null;
        if (!c.live || (!c.box && !c.corner)) break;
        c.preview = found.length;
        canvas.current?.hover(glow);
        paint();
        const now = c.box ?? (c.corner && c.at ? { path: [c.corner.a, c.at], ctrl: false } : null);
        if (now && now.path.length === w.path.length && now.path.at(-1)![0] === w.path.at(-1)![0] && now.path.at(-1)![1] === w.path.at(-1)![1] && now.ctrl === w.ctrl) return;
      }
      c.preview = null;
      c.hoverId = null;
      canvas.current?.hover(null);
      paint();
    } finally {
      c.previewing = false;
    }
  };

  /** Seçimi verilen katmanlarla sınırlar; null: hepsi. */
  const restrict = (only: string[] | null) => {
    if (only === c.only) return;
    c.only = only;
    onOnly(only);
    if (only) onLog(t("layerOnly", only.join(", ")), "result");
  };
  /** Araç durumunu sıfırlar; seçim kalır. */
  const reset = () => {
    Object.assign(c, { layerPick: false, fencing: "", removing: false, whole: [] });
    restrict(null);
    canvas.current?.hover(null);
    clearTimeout(c.dwell.timer);
    Object.assign(c, { points: [], first: null, second: null, grip: -1, ready: c.ids.length > 0, snap: null, hoverId: null, box: null, once: null, curved: false, ...LOOSENED, axis: null, under: [], ties: 0, lockedLayer: "", corner: null, preview: null, fenceGrip: -1, parts: null, confirm: null, cut: null, area2: null, gaps: [], sums: [], minus: false, nearby: null, placing: false, series: null, gripWay: "stretch", trial: null, asking: "", edge: null });
    setEdge(null);
    showTrial(null);
    c.dwell = { key: "", timer: 0 };
    setStack(null);
  };
  /** Süren kopyalamanın bütün kopyaları tek adım olur. */
  const seal = () => {
    const [from, count] = [c.from, c.made];
    c.made = 0;
    if (count > 1) void act({ cmd: "merge", from, done: { cmd: c.tool === "copy" ? "copy" : c.did, count: count * (c.tool === "copy" ? c.ids.length : 1), value: null, name: null } }, "keep");
  };
  const choose = (next: Tool): void => {
    const { flow } = c;
    if (flow && !flow.dead) {
      // yeni komut süreni bırakır
      flow.dead = true;
      flow.req?.reject(new Cancelled());
      flow.req = null;
    }
    c.flow = null;
    seal();
    (document.activeElement as HTMLElement | null)?.blur();
    c.tool = next;
    reset();
    setTool(next);
    onTool(next);
    showNote("");
    if ((next === "fenceMove" || next === "fenceCopy") && !c.fence) return choose("select"), setNote(t("fenceNone"));
    if (next === "fenceMove" || next === "fenceCopy") void showParts();
    // esnetme penceresini kendisi ister; tek kipli dizi ve tarama seçimle başlar
    if (next === "stretch") c.ready = false;
    if (next === "dim" && (c.single?.note?.shape.kind === "linear" || c.single?.note?.shape.kind === "aligned")) c.based = c.ids[0];
    if (next === "array") void loadSeries();
    // eski sonuç yeni ölçünün yerini kapatmasın
    if (MEASURES.includes(next)) onMeasured(null);
    if (next === "hatch" && c.ids.length) void hatchSelection();
    if (next === "arc") void findTail();
    if (next !== "select" && next !== "flow") onLog(`${t(key(next)).toLocaleUpperCase(locale)} › ${t(ON_SELECTION.includes(next) && !c.ready ? "editSelectFirst" : (`${key(next)}Hint` as MessageKey))}`, undefined, { command: key(next) });
    // süren çizim yarım kalmasın diye komut bitince istem hemen kalkar
    paint();
  };
  /** Seçili alanın sonucu. */
  const report = (info: Info) => {
    const s = info.single;
    if (info.area === null) return info.length === null ? undefined : onLog(t("lengthResult", withUnit("length",info.length, 3)), "result");
    if (!s) return onLog(t("areaMany", withUnit("area",info.area, 2), formatCount(info.count)), "result");
    const [area, length] = [withUnit("area", info.area, 2), withUnit("length", info.length ?? 0, 2)];
    onLog(s.curved ? t("areaCurved", area, length) : t("areaResult", area, length, formatCount(s.vertices.length)), "result");
  };
  const ringOf = (v: readonly Vertex[]) => v.map((q): [number, number, number] => [q[0], q[1], q[3]]);
  /** Süren alanı parçalara katar. */
  const keepPart = () => {
    if (c.points.length > 2) c.sums = [...c.sums, { ring: ringOf(c.points), minus: c.minus, shape: [flatten(c.points, true)] }];
    [c.points, c.curved] = [[], false];
  };
  const both = (grad: number) => `${formatNumber(grad, 4)} g · ${formatNumber(grad * 0.9, 4)}°`;
  /** Kırık çizgi: kenar kenar ve toplam; kotlar yakalanan nesneden ya da yüzeyden. */
  const measuredPath = async (points: [number, number, number | null][], title = t("editMeasure")) => {
    const r = await measureJob<{ legs: Leg[]; flat: number; slope: number | null }>({ do: "path", points }).catch(() => null);
    if (!r?.legs.length) return;
    const m = (v: number | null, d = 3) => (v === null ? "–" : withUnit("length", v, d));
    const one = r.legs.length === 1 ? r.legs[0] : null;
    onMeasured({
      title,
      flat: r.flat,
      rows: [[t("measureFlat"), m(r.flat)], [t("measureSlope"), m(r.slope)], ...(one ? ([["ΔE", m(one.de)], ["ΔN", m(one.dn)], ["ΔZ", m(one.dz)], [t("measureAzimuth"), both(one.azimuth)], [t("measureGrade"), one.grade === null ? "–" : `%${formatNumber(one.grade, 2)}`]] as [string, string][]) : [])],
      ...(one ? {} : { table: { head: ["#", t("measureFlat"), t("measureAzimuth"), "ΔZ"], rows: r.legs.map((l, i) => [String(i + 1), formatNumber(l.flat, 3), formatNumber(l.azimuth, 4), l.dz === null ? "–" : formatNumber(l.dz, 3)]) } }),
      write: () => void (async () => {
        // yakalanan köşelere bağlı ölçüler; hepsi tek adımdır
        const from = c.revision;
        const legs = points.slice(1).map((q, i) => [points[i], q]).slice(0, EDGES);
        for (const [a, b] of legs) {
          const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
          const off = numberOf("height") * 2;
          await act({ cmd: "note", job: { op: "dim", kind: "aligned", picks: [{ p: [a[0], a[1]] }, { p: [b[0], b[1]] }], place: [(a[0] + b[0]) / 2 - ((b[1] - a[1]) * off) / l, (a[1] + b[1]) / 2 + ((b[0] - a[0]) * off) / l], layer: c.layer } }, "keep");
        }
        if (legs.length > 1) await act({ cmd: "merge", from, done: { cmd: "note", count: legs.length, value: null, name: null } }, "keep");
      })(),
    });
  };
  /** Alan: düzlemde ve elipsoitte. */
  const measuredArea = async (sums: readonly (AreaPart & { shape: P2[][] })[]) => {
    const parts = sums.map(({ ring, ids, minus }) => ({ ring, ids, minus }));
    const r = await measureJob<{ area: number; perimeter: number; ellipsoid: number | null; count: number }>({ do: "area", parts, crs: c.epsg }).catch((e) => (setNote(errorText(e)), null));
    if (!r) return;
    if (sums.length > 1) onLog(t("areaSum", withUnit("area",r.area, 2), formatCount(r.count)), "result");
    const ids = sums.flatMap((a) => (a.minus ? [] : (a.ids ?? [])));
    const bound = ids.length > 0 && ids.length === sums.length;
    const first = sums.find((a) => a.ring)?.ring;
    onMeasured({
      title: t("editArea"),
      rows: [[t("measurePlane"), withUnit("area", r.area, 3)], [t("measureEllipsoid"), r.ellipsoid === null ? "–" : withUnit("area", r.ellipsoid, 3)], [t("measureRound"), withUnit("length", r.perimeter, 3)], ...(r.count > 1 ? ([[t("measureParts"), formatCount(r.count)]] as [string, string][]) : [])],
      write: () => {
        const [height, digits] = [parseNumber(c.form.height) ?? 2, Math.round(numberOf("digits"))];
        if (bound) return void act({ cmd: "label", ids, area: true, height, digits, layer: c.layer, linked: true }, "keep");
        if (!first) return;
        const at = insideOf(first.map(([x, y]): P2 => [x, y]));
        void act({ cmd: "note", job: { op: "line", p: at, height, rot: 0, text: withUnit("area", r.area, digits), align: [1, 2], style: null, layer: c.layer } }, "keep");
      },
    });
  };
  /** Yerin koordinatı, yüzey kotu, coğrafi konumu ve en yakın nokta. */
  const identified = async (p: P2, level: number | null) => {
    const r = await measureJob<{ z: number | null; geo: P2 | null; near: { name: string; distance: number } | null; scale: number | null }>({ do: "at", at: p, crs: c.epsg, visible: c.visible }).catch(() => null);
    if (!r) return;
    const d = settings().digits;
    if (r.near) onLog(t("identifyNear", r.near.name, withUnit("length",r.near.distance, 3)), "result");
    onMeasured({
      title: t("editIdentify"),
      at: p,
      rows: [[t("east"), formatNumber(p[0], d)], [t("north"), formatNumber(p[1], d)], ["Z", level === null ? "–" : `${formatNumber(level, 3)} m`], [t("identifySurface"), r.z === null ? "–" : `${formatNumber(r.z, 3)} m`],
        ...(r.geo ? ([[t("latitude"), `${formatNumber(r.geo[0], 8)}°`], [t("longitude"), `${formatNumber(r.geo[1], 8)}°`]] as [string, string][]) : []),
        [t("identifyNearest"), r.near ? `${r.near.name} · ${withUnit("length", r.near.distance, 3)}` : "–"], ...(r.scale === null ? [] : ([[t("identifyScale"), formatNumber(r.scale, 8)]] as [string, string][]))],
    });
  };
  /** Adı verilen iki nokta arasında semt ve mesafe; başka bir yazıysa yanlış. */
  const inverse = async (s: string): Promise<boolean> => {
    const names = s.trim().split(/\s+/);
    if (names.length !== 2 || names.some((n) => !/\d/.test(n))) return false;
    const r = await measureJob<{ from: string; to: string; azimuth: number; distance: number; at: [P2, P2]; dz: number | null }>({ do: "inverse", from: names[0], to: names[1] }).catch(() => null);
    if (!r) return false;
    onLog(t("inverseResult", r.from, r.to, withUnit("length",r.distance, 3), formatAngle(r.azimuth)), "result");
    const z = await Promise.all(names.map((n) => editNamed(n).then((q) => q[2] || null, () => null)));
    void measuredPath([[...r.at[0], z[0]], [...r.at[1], z[1]]], `${r.from} → ${r.to}`);
    return true;
  };
  /** Seçilenlerin geometri dökümü; panoya kopyalanır. */
  const listed = async (ids: number[]) => {
    const l = await measureJob<{ type: string; layer: string; points: [number, number, number | null][]; name: string | null; text: string | null; length: number | null; area: number | null }[]>({ do: "list", ids, limit: 200 }).catch(() => null);
    if (!l?.length) return;
    const d = settings().digits;
    const many = l.length > 1;
    onMeasured({
      title: t("editList"),
      rows: [[t("listObjects"), formatCount(ids.length)], ...(many ? [] : ([[t("editLayerOf"), l[0].layer], ...(l[0].name ? [[t("importNo"), l[0].name]] : []), ...(l[0].length === null ? [] : [[t("editLength"), withUnit("length", l[0].length, 3)]]), ...(l[0].area === null ? [] : [[t("editArea"), withUnit("area", l[0].area, 3)]])] as [string, string][]))],
      table: { head: ["#", ...(many ? [t("editLayerOf")] : []), t("east"), t("north"), "Z"], rows: l.flatMap((o, i) => o.points.map((p, k) => [many ? `${i + 1}.${k + 1}` : String(k + 1), ...(many ? [o.layer] : []), formatNumber(p[0], d), formatNumber(p[1], d), p[2] === null ? "–" : formatNumber(p[2], d)])) },
    });
  };
  /** Hızlı ölç: imleç yürüdükçe, aynı anda tek istek. */
  const lookAround = async () => {
    if (c.around) return;
    c.around = true;
    try {
      for (;;) {
        const [at, tool] = [c.at, c.tool];
        if (!at || tool !== "around") return void (c.nearby = null);
        const reach = Math.max(20, 400 * canvas.current!.pixel());
        const r = await measureJob<Omit<Nearby, "at">>({ do: "around", at, reach, visible: c.visible }).catch(() => null);
        if (!c.live || c.tool !== "around") return;
        c.nearby = r && { ...r, at };
        paint();
        if (c.at === at) return;
      }
    } finally {
      c.around = false;
    }
  };
  /** `keep`: önceki seçim geçmişe yazılır. */
  const select = async (next: number[], keep = true) => {
    if (keep && (next.length !== c.ids.length || next.some((id, i) => id !== c.ids[i]))) {
      c.picked = [...c.picked, c.ids].slice(-PAST);
      if (c.ids.length) c.previous = c.ids;
    }
    c.ids = next;
    if (selecting()) req()?.change?.(next);
    if (c.edge || c.mark !== null) [c.edge, c.mark] = [null, null];
    setEdge(null);
    setIds(next);
    setProps({});
    const [outline, info, grips] = next.length ? await Promise.all([editOutline(next), editInfo(next), editGrips(next, settings().gripLimit)]).catch(() => [[], null, []] as const) : [[], null, []];
    const glow = next.length ? await editGlow([...next, info?.single?.title_id ?? []].flat()).catch(() => null) : null;
    if (!c.live || c.ids !== next) return;
    canvas.current?.picked(glow);
    c.outline = outline as P2[][];
    c.grips = grips as Grip[];
    c.single = info?.single ?? null;
    c.area = info?.area ?? null;
    c.info = info;
    if (c.grip >= c.grips.length) c.grip = -1;
    setInfo(info);
    onSelected(kindOf(info), info?.count ?? 0, info);
    setHeights({ own: true, z: [] });
    if (info?.count) {
      const title = info.single ? titleOf(info.single) : t("selectedMany", formatCount(info.count));
      if (c.tool === "select") {
        onLog(`${t("editSelection").toLocaleUpperCase(locale)} › ${t("selectedLog", info.single ? title : summaryOf(info))}`);
        report(info);
      }
    }
    paint();
  };
  /** Komutun kabul ettiği türdekiler; uymayanların sayısı yazılır. */
  const fitting = async (ids: number[], quiet = false): Promise<number[]> => {
    const kinds = req()?.kinds;
    if (!kinds || !ids.length) return ids;
    const ok = new Set((await Promise.all(kinds.map((k) => editNarrow(ids, k)))).flat());
    const left = ids.filter((i) => ok.has(i));
    if (left.length < ids.length && !quiet) onLog(t("foundUnfit", formatCount(ids.length - left.length)));
    return left;
  };
  /** Bulunanları seçime katar ya da çıkarır; ne bulunduğunu ve toplamı yazar. */
  const gain = async (found: number[], keys: Keys, had: number[] = c.ids, single = false) => {
    const fit = await fitting(found);
    const next = c.removing && !keys.shift ? had.filter((i) => !fit.includes(i)) : combined(fit, keys, had, single);
    const flow = c.flow;
    await select(next);
    if (flow !== c.flow) return;
    const away = had.length > next.length;
    if (away) c.whole = [];
    if (!found.length) return onLog(t("foundNone", formatCount(next.length)));
    const changed = away ? had.filter((i) => !next.includes(i)) : fit;
    if (!changed.length && !next.length) return;
    const kinds = changed.length ? Object.keys((await editInfo(changed).catch(() => null))?.kinds ?? {}) : [];
    const what = kinds.length === 1 ? `${formatCount(changed.length)} ${t(`kind_${kinds[0]}` as MessageKey).toLocaleLowerCase(locale)}` : t("objectCount", formatCount(changed.length));
    onLog(t(away ? "foundRemoved" : "foundTotal", what, formatCount(next.length)), "result");
  };
  /** Bekleyen istemi yanıtlar. */
  const answer = (v: unknown) => {
    const q = req();
    if (!q) return;
    c.flow!.req = null;
    Object.assign(c, { points: [], fencing: "", layerPick: false, removing: false, hoverId: null });
    canvas.current?.hover(null);
    q.resolve(v);
    paint();
  };
  /** Komutun istemlerini kuran arabirim. */
  const ioOf = (flow: NonNullable<typeof c.flow>): Io => {
    const put = <T,>(q: Omit<Request, "resolve" | "reject">) => new Promise<T>((resolve, reject) => {
      if (flow.dead || c.flow !== flow) return reject(new Cancelled());
      flow.req = { ...q, resolve: resolve as (v: unknown) => void, reject };
      c.points = [];
      c.snap = null;
      setTurned((n) => n + 1);
      paint();
      void seek();
    });
    return {
      async objects(text, o = {}) {
        const had = flow.fresh ? c.ids : [];
        flow.fresh = false;
        const p = put<{ ids: number[]; layers: string[]; option?: string }>({ kind: "objects", text, options: o.options ?? [], value: "", fallback: null, kinds: o.kinds, change: o.change });
        c.whole = [...(o.start?.layers ?? [])];
        if (o.start) await select([...o.start.ids]);
        else if (had.length) {
          const fit = await fitting(had);
          if (fit.length !== c.ids.length) await select(fit);
          if (fit.length) {
            onLog(t("foundTotal", t("objectCount", formatCount(fit.length)), formatCount(fit.length)), "result");
            answer({ ids: fit, layers: [] });
          }
        } else if (c.ids.length) await select([]);
        return p;
      },
      async object(text, o = {}) {
        const had = flow.fresh && !o.fresh ? c.ids : [];
        flow.fresh = false;
        if (had.length === 1) {
          const info = await editInfo(had).catch(() => null);
          const kind = Object.keys(info?.kinds ?? {})[0] ?? "";
          const v = info?.single?.vertices[0];
          if (info?.single && (!o.kinds || o.kinds.includes(kind))) return { id: had[0], at: v ? [v[0], v[1]] : [0, 0], kind, layer: info.layer ?? "0" } satisfies Hit;
        }
        return put({ kind: "object", text, options: o.options ?? [], value: "", fallback: null, kinds: o.kinds });
      },
      point: (text, o = {}) => put({ kind: "point", text, options: o.options ?? [], value: o.value ?? "", fallback: null, from: o.from, free: o.free }),
      number: (text, value, o = {}) => put({ kind: "number", text, options: o.options ?? [], value: value === null ? "" : formatNumber(value, o.digits ?? 3), fallback: value, from: o.from, measure: o.measure ?? "none", live: o.live, mark: o.mark }),
      text: (text, value, o = {}) => put<string | { option: string }>({ kind: "text", text, options: o.options ?? [], value, fallback: value }).then((v) => (typeof v === "string" ? v : v.option)),
      choice: (text, options, value) => put<{ option: string }>({ kind: "choice", text, options, value: options.find((x) => x.id === value)?.label ?? "", fallback: { option: value } }).then((v) => v.option),
      draw(f) {
        flow.draw = f;
        paint();
      },
      repaint: () => c.flow === flow && paint(),
      log: (text, bad) => onLog(text, bad ? "error" : "result"),
      flash(ids) {
        clearTimeout(c.flashing);
        void editGlow(ids.slice(0, GLOWS)).then((g) => {
          canvas.current?.hover(g);
          c.flashing = window.setTimeout(() => c.live && canvas.current?.hover(null), 1800);
        }, () => {});
      },
      wait: (p) => Promise.race([p, put<never>({ kind: "wait", text: flow.title, options: [], value: "", fallback: null })]).then((v) => {
        if (flow.req?.kind === "wait") flow.req = null;
        if (flow.dead) throw new Cancelled();
        return v;
      }),
    };
  };
  const runFlow = async (title: string, id: string, f: Flow): Promise<boolean> => {
    choose("flow");
    const flow: NonNullable<typeof c.flow> = { title, id, req: null, draw: null, fresh: true, dead: false, line: Promise.resolve() };
    c.flow = flow;
    onLog(title.toLocaleUpperCase(locale), undefined, { command: id });
    paint();
    let ok = true;
    try {
      await f(ioOf(flow));
    } catch (e) {
      ok = false;
      if (!(e instanceof Cancelled)) setNote(typeof e === "string" ? e : errorText(e));
    }
    if (c.flow === flow) {
      flow.dead = true;
      // bitince seçim kalkar, alışılmış komutlardaki gibi
      if (c.ids.length) await select([]);
      choose("select");
    }
    return ok;
  };
  const aimEdge = (e: EdgeGoal | null) => {
    c.edge = e;
    setEdge(e);
    setNote("");
    paint();
  };
  /** Hedef alan: seçilen kenar kendine paralel taşınır. */
  const reachArea = async () => {
    const r = pendingAt(null)?.r;
    if (r?.cmd !== "edgeArea") return;
    const s = await act(r, "select");
    if (s) onLog(t("areaReached", withUnit("area",s.report?.area ?? r.area, 4)), "result");
  };
  /** İstekler sırayla gider; hata panelde yazılır. */
  const act = async (asked: Change, after: "select" | "clear" | "keep" = "clear"): Promise<EditState | null> => {
    const { color, linetype, lineweight } = c.current;
    const { tool } = c;
    // geçerli özellikler; yardımcı çizgi katmanınınkini alır
    const request: Change = asked.cmd === "add" && asked.layer !== GUIDES ? { ...asked, ...(color === null || color === 256 ? {} : { color }), ...(!linetype || linetype === "ByLayer" ? {} : { linetype }), ...(lineweight === null || lineweight === -1 ? {} : { lineweight }) } : asked;
    const job = c.chain.then(() => run(request));
    c.chain = job.catch(() => {});
    try {
      const s = await job;
      // yinelenen komutun adımları sayılır: içindeyken U sonuncuyu, bitince Ctrl+Z bütününü geri alır
      if (LOOPS.includes(tool) && request.cmd !== "undo" && request.cmd !== "merge" && s.revision !== c.revision) {
        if (!c.made) c.from = c.revision;
        [c.made, c.did] = [c.made + 1, request.cmd];
      }
      c.revision = s.revision;
      if (s.broken) setNote(t("linksBroken", formatCount(s.broken)));
      else if (s.skipped) setNote(t("editSkipped", formatCount(s.skipped)));
      else showNote("");
      if (request.cmd === "add" || request.cmd === "paste") c.drawn = s.added;
      if (request.cmd === "add") c.ended = endOf(request.shapes.at(-1));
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
    // kot: yazılan, yakalanan nesneninki, açıksa yüzeyinki, alandaki
    const caught = c.useZ && c.snap?.from ? c.snap.z : null;
    const ground = height === null && caught === null && c.useZ && c.modes.snap && settings().snaps.includes("surface") ? (await terrainHeights([p]).catch(() => [null]))[0] : null;
    const known = height ?? caught ?? ground;
    Object.assign(c, LOOSENED);
    if (c.axis) c.axis = { ...c.axis, o: null };
    const h = known ?? z();
    if (c.fencing) {
      v.push([p[0], p[1], h, 0]);
      return paint();
    }
    const q0 = req();
    if (q0?.kind === "point") return answer({ p, z: known });
    if (q0?.kind === "number") {
      if (q0.measure === "level") return known === null ? setNote(t("surfOutsideHere")) : answer(known);
      const from = q0.from ?? (v[0] && ([v[0][0], v[0][1]] as P2));
      if (!from) v.push([p[0], p[1], h, 0]);
      else if (distance(from, p)) return answer(q0.measure === "angle" ? azimuth(from, p) : distance(from, p));
      return paint();
    }
    if (c.tool === "flow") return;
    if (c.fenceGrip >= 0 && c.fence) {
      onFence({ ...c.fence, fence: reshape(c.fence.fence, c.fenceGrip, p) });
      c.fenceGrip = -1;
      return paint();
    }
    const q: Vertex = [p[0], p[1], h, 0];
    const pending = pendingAt(p, h);
    if (c.grip >= 0) {
      if (!pending) return;
      const r = pending.r.cmd === "grip" && known !== null ? { ...pending.r, z: known } : pending.r;
      [c.grip, c.trial] = [-1, null];
      return void (await act(r, "select"));
    }
    if (pending?.done) return commit(pending.r, p);
    const at = (i: number): P2 => [v[i][0], v[i][1]];
    switch (c.tool) {
      case "azimuth": {
        if (!v.length) v.push(q);
        else {
          const a = at(0);
          c.points = [];
          onLog(t("measureResult", withUnit("length",distance(a, p), 3), formatAngle(azimuth(a, p))), "result");
          void measuredPath([[...a, v[0][2] || null], [...p, known]]);
        }
        break;
      }
      case "angle": {
        const b = v.at(-1);
        if (b && b[0] === q[0] && b[1] === q[1]) return;
        v.push(q);
        const two = wayOf() === "lines";
        if (v.length < (two ? 4 : 3)) break;
        const [o, a, d, e] = [at(0), at(1), at(2), two ? at(3) : at(2)];
        // iki doğrunun açısı yönsüzdür: küçüğü
        const g = two ? lineAngle(o, a, d, e) : turnAt(o, a, d);
        c.points = [];
        const [own, rest] = [`${formatNumber(c.angles.unit === "grad" ? g : g * 0.9, 4)}${c.angles.unit === "grad" ? " g" : "°"}`, two ? 200 - g : 400 - g];
        onLog(t("angleResult", own, c.angles.unit === "grad" ? `${formatNumber(g * 0.9, 4)}°` : `${formatNumber(g, 4)} g`), "result");
        onMeasured({
          title: t("editAngle"),
          rows: [[t("measureAngle"), `${formatNumber(g, 4)} g`], [t("measureDegrees"), `${formatNumber(g * 0.9, 4)}°`], [t(two ? "measureSupplement" : "measureRest"), `${formatNumber(rest, 4)} g`]],
          write: two ? undefined : () => {
            const m = [0, 1].map((k) => (a[k] + d[k]) / 2) as P2;
            void act({ cmd: "note", job: { op: "dim", kind: "angle", picks: [{ p: o }, { p: a }, { p: d }], place: m, layer: c.layer } }, "keep");
          },
        });
        break;
      }
      case "around": {
        const n = c.nearby;
        if (!n) break;
        const m = (d: number | null) => (d === null ? "–" : withUnit("length", d, 3));
        onMeasured({ title: t("editAround"), rows: [["→", m(n.sides[0])], ["↑", m(n.sides[1])], ["←", m(n.sides[2])], ["↓", m(n.sides[3])], [t("aroundNear"), m(n.near?.distance ?? null)], [t("editLength"), m(n.near?.length ?? null)], [t("editArea"), n.area === null ? "–" : withUnit("area", n.area, 2)]] });
        break;
      }
      case "identify": {
        const level = known ?? (await terrainHeights([p]).catch(() => [null]))[0] ?? (c.snap ? c.snap.z : null);
        onLog(t("identifyResult", formatNumber(p[0], settings().digits), formatNumber(p[1], settings().digits), level === null ? "–" : formatNumber(level, 3)), "result");
        void identified(p, level);
        break;
      }
      case "paste": {
        if (await act({ cmd: "paste", at: p }, "select")) choose("select");
        return;
      }
      case "fenceRect": {
        if (!v.length) v.push(q);
        else {
          const [x, y] = at(0);
          if (x === p[0] || y === p[1]) return;
          return setFence({ kind: "polygon", points: [[x, y, 0], [p[0], y, 0], [p[0], p[1], 0], [x, p[1], 0]] });
        }
        break;
      }
      case "fenceCircle": {
        if (!v.length) v.push(q);
        else if (distance(v[0], p)) return setFence({ kind: "circle", c: at(0), r: distance(v[0], p) });
        break;
      }
      case "fenceMove":
      case "fenceCopy": {
        if (!v.length) v.push(q);
        else {
          const f = c.fence!;
          const s = await act({ cmd: "fenceMove", fence: f.fence, mode: f.mode, visible: c.visible, d: [p[0] - v[0][0], p[1] - v[0][1]], copy: c.tool === "fenceCopy" }, "select");
          c.points = [];
          if (s) return choose("select");
        }
        break;
      }
      case "segment":
      case "line":
      case "polygon":
      case "fencePolygon":
      case "fenceLine":
      case "area":
      case "measure": {
        const b = v.at(-1);
        if (b && b[0] === q[0] && b[1] === q[1]) return;
        if (b && c.curved) b[3] = tangentBulge(v, p);
        // ilk noktaya dönülürse kapanır
        if ((c.tool === "segment" || c.tool === "line" || c.tool === "polygon" || c.tool === "fencePolygon") && v.length > 2 && v[0][0] === q[0] && v[0][1] === q[1]) return close();
        v.push(q);
        break;
      }
      case "point": {
        const { name, code } = c.form;
        // numara projede tekildir
        const used = name.trim() ? await survey<{ taken: boolean; next: string }>({ do: "name", name }).catch(() => null) : null;
        if (used?.taken) {
          setForm((f) => ({ ...f, name: used.next }));
          c.form = { ...c.form, name: used.next };
          return setNote(t("pointTaken", name.trim(), used.next));
        }
        if (await add({ kind: "point", p: [p[0], p[1], h], name, code })) setForm((f) => ({ ...f, name: nextName(name) }));
        break;
      }
      case "mtext": {
        if (!v.length) {
          v.push(q);
          break;
        }
        const [a, height, rot] = [at(0), parseNumber(c.form.height) ?? 0, parseAngle(c.form.angle || "0")];
        if (!(height > 0) || Number.isNaN(rot)) return setNote(t("edit_invalid"));
        return write([Math.min(a[0], p[0]), Math.max(a[1], p[1])], Math.round(Math.abs(a[0] - p[0]) * 1000) / 1000, height, rot);
      }
      case "text": {
        const height = parseNumber(c.form.height);
        const rot = parseAngle(c.form.angle || "0");
        if (!c.form.text.trim() || !height || !(height > 0) || Number.isNaN(rot)) return setNote(t("editTextFirst"));
        await add({ kind: "text", p: [p[0], p[1], h], height, rot, text: c.form.text });
        break;
      }
      case "hatch": {
        // tarama deseninin başlangıcı
        c.placing = false;
        const next = { ...c.form, originX: formatExact(p[0]), originY: formatExact(p[1]) };
        setForm((c.form = next));
        break;
      }
      case "offset":
      case "parallel": return setNote(t("editDistanceFirst"));
      case "array":
      case "pline": return;
      default:
        if (!pending && noteMissing(v.length)) return setNote(noteMissing(v.length));
        // aynı yere ikinci nokta konmaz; ayrı işi olan noktalar (merkez ile kenarın başı, eşleşen çift) çakışabilir
        if (!v.length || distance(v.at(-1)!, q) || c.tool === "align" || (isOn("reference") && v.length % 2)) v.push(q);
    }
    paint();
  };
  /** Alanı boş kalan aracın söyleyeceği. */
  const noteMissing = (n: number): string => {
    const f = c.form;
    const bad = NOTES.includes(c.tool) && !((parseNumber(f.height) ?? 0) > 0) && !["dim", "insert", "leader"].includes(c.tool);
    if (c.tool === "leader" && !f.leaderText.trim() && !f.leaderBlock) return t("leaderFirst");
    if (c.tool === "define") return t(f.block.trim() ? "edit_invalid" : "blockNameFirst");
    if (c.tool === "attribute") return t(f.tag.trim() ? "edit_invalid" : "attributeFirst");
    if (c.tool === "insert") return !f.block ? t("blockFirst") : !n && isOn("aimed") && (parseNumber(f.grow) ?? 0) > 0 ? "" : t("edit_invalid");
    if (c.tool === "table") return t(f.table ? "edit_invalid" : "tableFirst");
    return bad ? t("edit_invalid") : "";
  };
  /** Çok satırlı yazının düzenleyicisi `p`'de (sol üst) açılır. */
  const write = (p: P2, width: number, height: number, rot = 0) => {
    openPara(null, { raw: "", height, rot, width, spacing: 1, attach: 1, style: c.form.style || null, columns: null }, p, c.layer);
  };
  const openPara = (id: number | null, start: Omit<Para, "p">, p: P2, layer: string) => {
    const r = canvas.current!.boxes().parentElement!.getBoundingClientRect();
    const [x, y] = projector(canvas.current!.view())(p[0], p[1]);
    setPara({ id, start, p, layer, at: [r.left + x, r.top + y], scale: 1 / canvas.current!.pixel() });
  };
  const savePara = async (s: Omit<Para, "p">) => {
    const { id, p, layer } = para!;
    setPara(null);
    const { raw, ...rest } = s;
    const job: NoteJob = { op: "para", p, text: raw, ...rest, layer, ...(id === null ? {} : { id }) };
    if (id === null) onStep({ kind: "note", job });
    await act({ cmd: "note", job }, id === null ? "keep" : "select");
    if (id === null && c.tool === "mtext") choose("select");
  };
  /** Notun ya da çok satırlı yazının düzenleyicisi; başka nesnede yanlış. */
  const editNote = async (id: number) => {
    const of = await noteAsk<NoteOf>({ op: "of", id }).catch(() => null);
    if (!of) return false;
    if (of.para) return openPara(id, of.para, of.para.p, of.layer ?? c.layer), true;
    if (of.note && of.note.shape.kind !== "pin") return setNoted({ id, of }), true;
    return false;
  };
  /** Bekleyen isteği uygular ve aracı sıradaki işe hazırlar. */
  const commit = async (r: Change, p: P2 | null): Promise<unknown> => {
    const { tool, points } = c;
    [c.trial, c.asking, c.cut] = [null, "", null];
    if (r.cmd === "hatch") {
      const found = await editTrial(r).catch((e) => (setNote(errorText(e)), null));
      if (!found) return;
      if (found.report?.gaps?.length) {
        c.gaps = found.report.gaps;
        setNote(t("hatchGaps", formatCount(c.gaps.length)));
        return paint();
      }
      await act(r, "keep");
      return paint();
    }
    if (tool === "copy" && r.cmd === "move") {
      await act(r, "keep");
      return paint();
    }
    if (p && points.length && (tool === "circle" || tool === "regular") && (tool === "regular" || wayOf() === "radius")) c.past[tool] = distance(points[0], p);
    if (r.cmd === "rotate") c.past.rotate = r.deg;
    if (r.cmd === "scale") c.past.scale = r.k;
    // yardımcı çizgi aynı noktadan yenileriyle sürer
    c.points = tool === "ray" || tool === "xline" ? points : [];
    [c.first, c.second] = [null, null];
    if (!ON_SELECTION.includes(tool)) {
      const s = await act(r, THEN_POINT.includes(tool) || DRAWS.includes(tool) || NOTES.includes(tool) ? "keep" : "clear");
      if (tool === "dim") {
        if (s) c.based = s.added[0] ?? null;
        else if (wayIs("baseline", "chain")) c.based = null;
        if (s?.report?.value) onLog(t("dimResult", s.report.value), "result");
      }
      if ((tool === "table" || ONCE.includes(tool)) && s) return choose("select");
      return paint();
    }
    const s = await act(r, "select");
    if (!s) return paint();
    if (s.report) {
      const { rotation, scale, m0, residuals } = s.report;
      onLog(t("alignResult", formatNumber(rotation / 0.9, 4), formatNumber(scale, 8), m0 === null ? "–" : `${formatNumber(m0 * 1000, 1)} mm`), "result");
      if (m0 !== null) residuals.forEach(([x, y], i) => onLog(t("alignResidual", String(i + 1), formatNumber(x * 1000, 1), formatNumber(y * 1000, 1)), "result"));
    }
    if (tool !== "pline") choose("select");
  };
  /** Son çizilenin ucu ve oradaki doğrultusu: teğet devam. */
  const findTail = async () => {
    c.tail = null;
    let end = c.ended;
    if (!end && c.drawn.length) {
      const l = await editOutline(c.drawn.slice(-1)).catch((): P2[][] => []);
      end = l.at(-1)?.at(-1) ?? null;
    }
    const [s] = end ? await editSnaps({ x: end[0], y: end[1], max: SAME, from: null, visible: c.visible, kinds: [], order: [], only: "end", surface: false }).catch(() => []) : [];
    if (s && s.dir !== null) c.tail = { p: [s.x, s.y], dir: s.dir };
    paint();
  };
  /** Seçilen nesne bir dizideyse alanlara kuralı gelir; değişiklik o diziyi yeniler. */
  const loadSeries = async () => {
    const id = c.ids[0];
    const found = id === undefined ? null : await editSeriesOf(id).catch(() => null);
    if (!found || c.tool !== "array") return;
    const { spec } = found;
    const f = { ...c.form };
    if (spec.kind === "rect") Object.assign(f, { rows: String(spec.rows), columns: String(spec.columns), dx: formatExact(spec.u[0]), dy: formatExact(spec.v[1]) });
    else f.count = String(spec.count);
    if (spec.kind === "polar") {
      f.sweep = formatExact(Math.abs(spec.step * spec.count - 360) < 1e-9 ? 360 : spec.step * (spec.count - 1));
      c.points = [[spec.c[0], spec.c[1], 0, 0]];
    }
    if (spec.kind === "path") f.spacing = spec.spacing === null ? "" : formatExact(spec.spacing);
    if (spec.kind !== "rect") setTurning((c.turning = spec.kind === "polar" ? spec.rotate : spec.align));
    c.way.array = ({ rect: "rows", polar: "polar", path: "along" } as const)[spec.kind];
    [c.series, c.ready] = [id, true];
    setForm((c.form = f));
    setTurned((n) => n + 1);
  };
  /** Seçili kapalı nesneler taranır. */
  const hatchSelection = async () => {
    const s = await act({ cmd: "hatch", ids: c.ids, style: fillOf(), layer: c.layer }, "keep");
    if (!s) setNote(t("hatchOpen"));
    choose("select");
    if (!s) showNote(t("hatchOpen"));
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
  const widened = (points: Vertex[]): Shape => {
    const w: P2 = [numberOf("width"), numberOf("width2")];
    return { kind: "path", points, ...(c.tool !== "segment" && (w[0] > 0 || w[1] > 0) ? { widths: points.map(() => w) } : {}) };
  };
  const keepPath = () => {
    const points = c.points;
    c.points = [];
    if (points.length < 2) return;
    void (c.tool === "segment" ? act({ cmd: "add", shapes: points.slice(1).map((q, i): Shape => ({ kind: "path", points: [points[i], q] })), layer: c.layer }, "keep") : add(widened(points)));
  };
  const setFence = (f: FenceShape) => {
    // çit değişse de kipi kalır
    onFence({ name: "", fence: f, mode: c.fence?.mode ?? "inside" });
    onLog(t("fenceSet", t(`fence_${c.fence?.mode ?? "inside"}`)), "result");
    choose("select");
  };
  /** Kırpan çitin parçaları ekranda gösterilir. */
  const showParts = async () => {
    const f = c.fence!;
    const p = await editFencePreview(f.fence, f.mode, c.visible).catch((e) => (setNote(errorText(e)), null));
    if (p) c.parts = { parts: p.parts, rest: p.rest };
    paint();
    return p;
  };
  const fenceAct = async (what: "delete" | "export" | "select", path?: string) => {
    const f = c.fence;
    if (!f) return setNote(t("fenceNone"));
    if (c.tool !== "select") choose("select");
    if (what === "select") return select(await editFenced(f.fence, f.mode, c.visible));
    const run = async () => {
      if (what === "delete") return act({ cmd: "fenceDelete", fence: f.fence, mode: f.mode, visible: c.visible });
      onLog(t("fenceExported", formatCount(await exportFence(f.fence, f.mode, c.visible, path!))), "result");
    };
    if (!clips(f.mode)) return run();
    // kesilen parçalar önce gösterilir, Enter ile uygulanır
    const p = await showParts();
    if (!p) return;
    if (!p.count) return (c.parts = null), setNote(t("fenceEmpty"));
    c.confirm = { text: [t("fenceConfirm", formatCount(p.count), formatCount(p.cut)), p.whole ? t("fenceWhole", formatCount(p.whole)) : ""].filter(Boolean).join(" "), run };
    paint();
  };
  const settleFence = async (go: boolean) => {
    const { confirm } = c;
    [c.confirm, c.parts] = [null, null];
    paint();
    if (go) await confirm!.run();
  };
  const close = () => {
    const points = c.points;
    if (c.tool === "fencePolygon" && points.length > 2) return setFence({ kind: "polygon", points: points.map(([x, y, , b]) => [x, y, b]) });
    if (c.tool === "spline" || c.tool === "cloud") {
      const r = pendingAt(null)?.r;
      if (r?.cmd !== "add" || points.length < 3) return;
      c.points = [];
      return void act({ ...r, shapes: r.shapes.map((s) => (s.kind === "spline" ? { ...s, closed: true } : s)) }, "keep").then(paint);
    }
    if (points.length < 3 || !["segment", "line", "polygon"].includes(c.tool)) return;
    if (c.tool === "segment") {
      points.push([...points[0]]);
      keepPath();
      return choose("select");
    }
    if (c.curved) points[points.length - 1][3] = tangentBulge(points, [points[0][0], points[0][1]]);
    c.points = [];
    void add({ ...widened(points), closed: true } as Shape);
    choose("select");
  };
  /** Seçme çitinin aldıkları seçime katılır. */
  const closeFence = async () => {
    const [how, points] = [c.fencing, c.points];
    [c.fencing, c.points] = ["", []];
    paint();
    const poly = how === "fencePoly";
    if (points.length < (poly ? 3 : 2)) return;
    const at = points.map(([x, y]): [number, number, number] => [x, y, 0]);
    await gain(await whole(await editFenced(poly ? { kind: "polygon", points: at } : { kind: "line", points: at }, poly ? "inside" : "crossing", seen())), NONE);
  };
  /** Enter, boşluk, sağ tık › Bitir: komutu bitirir; komut yoksa sonuncuyu yineler. */
  const finish = () => {
    if (!c.open) return;
    const points = c.points;
    if (c.confirm) return settleFence(true);
    if (c.fencing) return void closeFence();
    if (c.layerPick) return (c.layerPick = false), paint();
    if (c.tool === "flow") {
      const q = req();
      if (!q || q.kind === "wait") return void queued(finish);
      if (c.corner) return void ((c.corner = null), preview(), paint());
      onStep({ kind: "finish" });
      return answer(q.kind === "objects" ? { ids: c.ids, layers: c.whole } : q.fallback);
    }
    if (c.tool === "select") {
      if (c.corner) return cancel();
      if (c.grip < 0 && c.fenceGrip < 0) return onRepeat();
      onStep({ kind: "finish" });
      reset();
      return paint();
    }
    onStep({ kind: "finish" });
    if (selecting() && c.ids.length && c.tool !== "stretch") {
      c.ready = true;
      if (c.tool === "array") void loadSeries();
      return paint();
    }
    if (c.ready || c.tool === "spline" || c.tool === "cloud") {
      const r = ["spline", "cloud", "align", "array"].includes(c.tool) && pendingAt(null);
      if (r) return commit(r.r, null);
    }
    const d = fallback();
    if (d !== null) {
      const o: P2 = [points[0][0], points[0][1]];
      return c.tool === "circle" || c.tool === "regular" ? step([o[0] + d, o[1]], null) : apply(o, d);
    }
    if ((c.tool === "polygon" || c.tool === "fencePolygon") && points.length > 2) return close();
    if (c.tool === "fenceLine" && points.length > 1) return setFence({ kind: "line", points: points.map(([x, y, , b]) => [x, y, b]) });
    if (c.tool === "area" && c.sums.length) {
      keepPart();
      void measuredArea(c.sums);
    } else if ((c.tool === "area" || c.tool === "measure") && points.length > 1) {
      if (c.tool === "measure") void measuredPath(flatten(points).map((q, i): [number, number, number | null] => [q[0], q[1], !i ? points[0][2] || null : i === flatten(points).length - 1 ? points.at(-1)![2] || null : null]));
      else if (points.length > 2) void measuredArea([{ ring: ringOf(points), shape: [] }]);
      const all = flatten(points, c.tool === "area");
      let total = 0;
      for (let i = 1; i < all.length; i++) total += distance(all[i - 1], all[i]);
      if (c.tool === "area" && points.length > 2) onLog(t("areaResult", withUnit("area",Math.abs(area(all)), 2), withUnit("length",total, 2), formatCount(points.length)), "result");
      else if (points.length === 2) onLog(t("measureResult", withUnit("length",total, 3), formatAngle(azimuth([points[0][0], points[0][1]], [points[1][0], points[1][1]]))), "result");
      else onLog(t("measureTotal", withUnit("length",total, 3), formatCount(points.length - 1)), "result");
    }
    if (c.tool === "line" || c.tool === "segment") keepPath();
    choose("select");
  };
  /** Esc: çizginin biten parçaları kalır; komut yoksa seçim kalkar. */
  const cancel = () => {
    if (c.confirm) return void settleFence(false);
    if (c.corner) {
      c.corner = null;
      void preview();
      return paint();
    }
    if (c.fencing) return ([c.fencing, c.points] = ["", []]), paint();
    if (c.layerPick) return (c.layerPick = false), paint();
    if (c.tool === "select") {
      if (c.grip < 0 && c.fenceGrip < 0) return onNothing(), void select([]);
      reset();
      return paint();
    }
    onStep({ kind: "cancel" });
    if (c.tool === "line" || c.tool === "segment") keepPath();
    if (c.tool === "flow") void select([]);
    choose("select");
  };
  /** Son girdiyi geri alır; geri alınacak girdi yoksa yanlış. */
  const back = () => {
    const v = c.points;
    if (c.cut) c.cut = null;
    if (c.tool === "flow" && !v.length) {
      const q = req();
      if (!q?.options.some((o) => o.id === "undo")) return false;
      return answer({ option: "undo" }), true;
    }
    if (c.second) c.second = null;
    else if (c.first) c.first = null;
    else if (LOOPS.includes(c.tool) && c.made && (!v.length || c.tool === "copy" || c.tool === "xline" || c.tool === "ray")) {
      c.made--;
      void act({ cmd: "undo" }, "keep");
    } else if (c.grip >= 0) c.grip = -1;
    else if (c.fenceGrip >= 0) c.fenceGrip = -1;
    else if (v.length) {
      v.pop();
      if (v.length) v[v.length - 1][3] = 0;
      else c.curved = false;
    } else if (c.sums.length) c.sums = c.sums.slice(0, -1);
    else return false;
    paint();
    return true;
  };

  const object = async (p: P2, max = pickReach()) => {
    const { shift } = c;
    onStep({ kind: "object", p, max, shift, form: c.form });
    const id = (await underAt(p, max))?.id ?? null;
    if (id === null) return setNote(c.lockedLayer ? t("pickLocked", c.lockedLayer) : t("editNothing"));
    setNote("");
    if (c.tool === "flow") {
      const [q, o] = [req(), c.under[c.turnAt]];
      if (q?.kinds && !q.kinds.includes(o.kind)) return setNote(t("flowKind", t(`kind_${o.kind}` as MessageKey)));
      return answer({ id, at: p, kind: o.kind, layer: o.layer } satisfies Hit);
    }
    const target = { id, x: p[0], y: p[1] };
    // önizlemenin baktığı nesne tıklananınkidir
    [c.hoverId, c.at, c.shift] = [id, p, shift];
    if (["trim", "extend", "cloud", "array"].includes(c.tool)) {
      const r = pendingAt(p);
      return r ? commit(r.r, null) : setNote(t("edit_unsupported"));
    }
    switch (c.tool) {
      case "split":
      case "addVertex": {
        const s = c.modes.snap ? await editSnap(p[0], p[1], reach(), null, c.visible).catch(() => null) : null;
        const at = s ? { id, x: s.x, y: s.y } : target;
        return void (await act({ cmd: c.tool === "split" ? "split" : "insertVertex", ...at }, "select"));
      }
      case "fenceObject":
        return setFence(await editFenceOf(id));
      case "above":
        if (!c.ids.length) return setNote(t("editSelectFirst"));
        await act({ cmd: "arrange", ids: c.ids, front: true, of: id }, "keep");
        return choose("select");
      case "offset":
      case "parallel":
      case "break":
        c.first = { id, at: p, shape: await editOutline([id]) };
        return paint();
      case "leg": {
        if (!isOn("dropLeg")) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        const { note } = await noteAsk<NoteOf>({ op: "of", id });
        if (note?.shape.kind !== "leader") return setNote(t("edit_unsupported"));
        const far = note.points.map((q, i) => (i ? distance(q, p) : Infinity));
        await act({ cmd: "note", job: { op: "leg", id, to: p, remove: far.indexOf(Math.min(...far)) } }, "keep");
        return;
      }
      case "pin":
        c.first = { id, at: p, shape: await editOutline([id]) };
        return paint();
      case "area": {
        if (c.sums.some((a) => a.ids?.includes(id))) return setNote(t("areaTwice"));
        // kapalı değilse çekirdek söyler
        const bad = await measureJob({ do: "area", parts: [{ ids: [id] }], crs: 0 }).then(() => "", errorText);
        if (bad) return setNote(bad);
        c.sums = [...c.sums, { ids: [id], minus: c.minus, shape: await editOutline([id]) }];
        return paint();
      }
      case "dim":
        if (wayIs("baseline", "chain")) {
          const { note } = await noteAsk<NoteOf>({ op: "of", id });
          if (note?.shape.kind !== "linear" && note?.shape.kind !== "aligned") return setNote(t("dimBaseOnly"));
          c.based = id;
        } else if (c.first) {
          if (id === c.first.id) return setNote(t("dimSecond"));
          c.second = { id, at: p };
        } else c.first = { id, at: p, shape: await editOutline([id]) };
        await highlight(null);
        return paint();
      case "match": {
        if (!c.first) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        if (id !== c.first.id) await act({ cmd: "match", from: c.first.id, ids: [id], what: c.what }, "keep");
        return;
      }
      case "circle":
      case "corner":
      case "chamfer":
      case "fillet": {
        if (!c.first) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        const r = pendingAt(p);
        if (r) await commit(r.r, null);
      }
    }
  };
  const NONE: Keys = { shift: false, ctrl: false };
  /** Pencerenin ya da kementin aldıkları seçime katılır. */
  const take = async (path: P2[], crossing: boolean, keys: Keys, turn: number) => {
    if (c.tool === "stretch") crossing = true;
    const had = c.corner?.had ?? c.ids;
    [c.corner, c.box] = [null, null];
    onStep({ kind: "window", a: path[0], b: path.at(-1)!, path: path.length > 2 ? path : undefined, crossing, shift: keys.shift, ctrl: keys.ctrl, turn });
    const found = await framed(path, crossing, turn);
    if (c.tool === "stretch") {
      if (!found.length) return setNote(t("editNothing")), void preview();
      const [a, b] = path;
      const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
      const w = (b[0] - a[0]) * ux + (b[1] - a[1]) * uy;
      await select(found);
      [c.area2, c.ready] = [path.length > 2 ? path : [a, [a[0] + w * ux, a[1] + w * uy], b, [b[0] - w * ux, b[1] - w * uy]], true];
      paint();
    } else await gain(await whole(found), keys, had);
    void preview();
  };
  /** Gruplar açık değilse üyeyle birlikte grubu. */
  const whole = async (ids: number[]) => (c.groups && c.modes.groups && ids.length ? editWithGroups(ids) : ids);
  const pickId = async (id: number, keys: Keys) => {
    canvas.current?.hover(null);
    c.hoverId = null;
    c.turnAt = 0;
    await gain(await whole([id]), keys, c.ids, true);
  };
  const pick = async (p: P2, keys: Keys, turn = 0, max = pickReach()) => {
    if (c.corner) {
      const { a, turn } = c.corner;
      if (distance(a, p) / canvas.current!.pixel() < 2) return;
      return take([a, p], crossingOf([a, p], turn, keys.ctrl && !keys.shift), keys, turn);
    }
    onStep({ kind: "pick", p, max, shift: keys.shift, ctrl: keys.ctrl, form: c.form });
    // çıkarma kipinde tutamak değil nesnenin kendisi tıklanır
    if (c.tool === "select" && !keys.shift && (c.modes.pick === "add" || c.modes.pick === "new")) {
      const [k, f] = [gripAt(p), fenceGripAt(p)];
      if (k >= 0) [c.grip, c.gripWay, c.copies] = [k, "stretch", false];
      else if (f >= 0) c.fenceGrip = f;
      if (k >= 0 || f >= 0) return paint();
      const grip = !c.ids.length && onHandle(p, max);
      if (grip) return grip();
    }
    let found = c.tool === "stretch" ? null : await underAt(p, max);
    // Katman: tıklanan nesnenin katmanı; sınırdayken başka katmandaki nesneye tıklamak onu da ekler
    if (c.layerPick || (c.only && !found && !keys.shift)) {
      const had = c.layerPick;
      c.layerPick = true;
      found = await underAt(p, max);
      c.layerPick = false;
      if (found) return restrict([...(c.only ?? []).filter((l) => l !== found!.layer), found.layer]), c.ids.length && !had ? undefined : paint();
      if (had) return (c.layerPick = true), setNote(t("editNothing"));
    }
    if (found && c.ties > 1 && !c.turnAt && settings().pickList) {
      const at = canvas.current!.boxes().getBoundingClientRect();
      return setStack({ x: at.x, y: at.y, list: c.under, keys });
    }
    if (found) return pickId(found.id, keys);
    if (c.lockedLayer) return setNote(t("pickLocked", c.lockedLayer));
    if (c.tool === "select" && !keys.shift && c.modes.pick !== "remove") {
      const show = await onEmpty(p, max);
      if (show) {
        await select([]);
        return show(), paint();
      }
    }
    // boş yer: seçim kalkar ve pencerenin ilk köşesi olur
    if (!settings().clickNew || c.tool === "stretch") c.corner = { a: p, had: keys.shift || c.tool !== "select" || c.modes.pick !== "new" ? c.ids : [], turn };
    if (!keys.shift && c.tool === "select") onNothing(), await select([]);
    paint();
  };
  /** Çekilen yolun değdiği nesneler kırpılır (uzatılır) ya da yol bulut olur. */
  const cutBy = async (path: P2[], shift: boolean) => {
    [c.cut, c.shift] = [path, shift];
    const r = pendingAt(null);
    c.cut = null;
    onStep({ kind: "cut", path, shift, form: c.form });
    if (r) await act(r.r, "keep");
    paint();
  };
  /** Tıklamalar sırayla işlenir: yakalama sonucu beklenir. */
  const click = async (p: Point, keys: Keys, turn = 0) => {
    if (!c.open || c.confirm) return;
    const at: P2 = [p.x, p.y];
    [c.at, c.shift, c.ctrl] = [at, keys.shift, keys.ctrl];
    if (c.edge && c.single) {
      // alan hedefinin kenarı çizimden seçilir
      const v = c.single.vertices;
      const to = v.map((a, i) => {
        const b = v[(i + 1) % v.length];
        const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
        const k = Math.max(0, Math.min(1, ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
        return Math.hypot(a[0] + k * dx - at[0], a[1] + k * dy - at[1]);
      });
      return aimEdge({ ...c.edge, index: to.indexOf(Math.min(...to)) });
    }
    if (selecting() && !c.fencing) return pick(at, keys, turn);
    if (c.tool === "flow" && wants() === "any") return;
    if (picks()) return object(at);
    // tuş, tıklama işlenirken bırakılabilir
    if (c.grip >= 0 && keys.ctrl && !c.copies) applyOption("copy");
    await resolve(at);
    if (dimEither() && !c.once && (!c.snap || c.snap.kind === "nearest") && (await measurable(at))) return object(at);
    if (c.tool === "dim") await highlight(null);
    // istenen tür burada yoksa nokta alınmaz
    if (c.once && !c.snap && !c.track) return setNote(t("snapOnceNone", t(`snap_${c.once}`)));
    let q = aim();
    if (!q) return;
    if (settings().tentative) {
      const near = c.tentative && distance(c.tentative.p, at) <= reach();
      if (!near) {
        c.tentative = { p: q, snap: c.snap };
        return paint();
      }
      [q, c.snap] = [c.tentative!.p, c.tentative!.snap];
    }
    onStep({ kind: "point", p: q, z: c.useZ && c.snap?.from ? c.snap.z : null, form: c.form });
    return step(q, null);
  };
  /** Çift tık: nesnenin düzenleyicisi. */
  const double = async (p: Point, own?: (kind: string) => boolean) => {
    if (c.tool !== "select" || c.grip >= 0 || c.fenceGrip >= 0) return click(p, NONE);
    const o = await underAt([p.x, p.y]);
    if (!o) return own?.("") ? void (c.corner = null) : click(p, NONE);
    c.corner = null;
    await select([o.id]);
    const kinds = Object.keys(c.info?.kinds ?? {});
    if (kinds.length === 1 && own?.(kinds[0])) return;
    if (WRITTEN.includes(kinds[0])) await modify(o.id);
    else onProperties();
  };
  const modify = async (id: number) => {
    const found = await editInfo([id]);
    if (found.locked || (await editNote(id)) || !found.single) return;
    setEditor({ id, info: found });
  };
  /** Önceki seçime döner; bu arada değişen nesnenin yerine yenisi gelir. */
  const selectBack = async () => {
    const before = c.picked.at(-1);
    if (!before) return setNote(t("selectBackNone"));
    c.picked = c.picked.slice(0, -1);
    await select(await editHeirs(before), false);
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

  /** Çizimden, yoldan ya da başka sistemden bulunan yer. */
  const addressed = async (s: string): Promise<[number, number, number | null] | null> => {
    const a = parseAddress(s);
    if (!a) return null;
    if (a.kind === "station") return editStation(a.at, a.side);
    if (a.kind === "wgs") {
      const [x, y] = await crsPoints(c.epsg, false, [a.lat, a.lon]);
      return Number.isFinite(x) && Number.isFinite(y) ? [x, y, null] : null;
    }
    if (a.kind === "axis") {
      const b = base();
      const v = c.points;
      const [p, q] = [v.at(-2), v.at(-1)];
      const turn = c.axis?.turn ?? (p && q ? Math.atan2(q[1] - p[1], q[0] - p[0]) : null);
      if (!b || turn === null) return null;
      const [x, y] = locked(b, null, { ...FREE, ahead: a.ahead, right: a.right }, turn)!;
      return [x, y, null];
    }
    const [x, y, z] = await editNamed(a.name).catch(async (e) => {
      // adında "+5d" geçen nokta
      if (a.dx || a.dy) return editNamed(s.trim()).then(([x, y, z]) => [x - a.dx, y - a.dy, z]);
      throw e;
    });
    return [x + a.dx, y + a.dy, z || null];
  };
  /** Komutun hesabı sürerken yazılan ya da basılan, istem gelince işlenir. */
  const queued = (f: () => unknown): boolean => {
    const { flow } = c;
    if (c.tool !== "flow" || !flow || flow.dead || (flow.req && flow.req.kind !== "wait")) return false;
    const ready = async () => {
      while (c.flow === flow && !flow.dead && (!flow.req || flow.req.kind === "wait")) await new Promise((r) => setTimeout(r, 20));
      if (c.flow === flow && !flow.dead) await f();
    };
    flow.line = flow.line.then(ready, ready);
    return true;
  };
  const enter = async (s: string): Promise<unknown> => {
    if (queued(() => enter(s))) return;
    const from = last();
    if (!s) return finish();
    const q0 = req();
    if (q0?.kind === "text") return onStep({ kind: "text", text: s }), answer(s);
    if (q0?.kind === "number") {
      // P47 gibi bir ad kotunu verir; iki sayı ya da @ noktadır
      const n = q0.measure === "angle" ? parseAngle(s) : parseNumber(s.replace(/^[%+]/, ""));
      if (n !== null && Number.isFinite(n)) return onStep({ kind: "text", text: s }), showNote(""), answer(n);
      const at = q0.measure === "level" ? await editNamed(s).catch(() => null) : null;
      return at ? answer(at[2]) : setNote(t("flowValue"));
    }
    if (c.tool === "azimuth" && !c.points.length && (await inverse(s))) return choose("select");
    const point = wants() === "point";
    const turned = point ? parseLock(s) : null;
    if (turned !== null) {
      if (!from) return setNote(t("lockNoFrom"));
      onStep({ kind: "text", text: s });
      showNote("");
      c.lock = { ...FREE, angle: turned };
      if (c.at) await resolve(c.at);
      return paint();
    }
    // "0+420" aynı zamanda toplamadır: yol yoksa sayı sayılır
    if (point && /^(-?\d+\+\d{3}(\D|$)|wgs|ileri|geri|forward|fwd|back)/i.test(s)) {
      if (parseAddress(s)?.kind === "axis" && !c.axis && c.points.length < 2) return setNote(t("axisFirst"));
      const at = await addressed(s).catch((e) => (/^-?\d+\+\d{3}([.,]\d+)?$/.test(s) && c.points.length ? null : e));
      if (Array.isArray(at)) return showNote(""), place([at[0], at[1]], at[2]);
      if (at) return setNote(errorText(at));
    }
    // hizadayken sayı, hizanın başından uzaklıktır
    const ray = point && c.track?.rays.length === 1 && !c.snap ? c.track.rays[0] : null;
    if (ray) {
      const n = parseInput(s, from, true);
      const along = (c.track!.p[0] - ray.p[0]) * ray.d[0] + (c.track!.p[1] - ray.p[1]) * ray.d[1];
      if (n && "number" in n && along) return showNote(""), place([ray.p[0] + Math.sign(along) * n.number * ray.d[0], ray.p[1] + Math.sign(along) * n.number * ray.d[1]], null);
    }
    const own = ({ offset: "distance", parallel: "distance", fillet: "radius", chamfer: "bevel1", circle: "radius", regular: "sides" } as Partial<Record<Tool, keyof Form>>)[c.tool];
    const asks = !!own && (c.tool === "circle" ? wayOf() === "tangents" : c.tool !== "regular" || !c.points.length);
    const p = parseInput(s, from, asks || (c.points.length > 0 && ["circle", "scale", "rotate", "regular", "arc", "ellipse"].includes(c.tool)) || c.grip >= 0);
    const spot = !!p && "point" in p;
    const angle = c.tool === "rotate" && !spot ? parseAngle(s) : NaN;
    showNote("");
    if (asks && p && "number" in p && p.number >= 0) {
      onStep({ kind: "text", text: s });
      const n = formatExact(p.number);
      c.form = { ...c.form, [own]: n, ...(own === "bevel1" ? { bevel2: n } : {}) };
      setForm(c.form);
      return paint();
    }
    // işin beklediği tek sayı: açı, yarıçap, yarı eksen ya da katsayı
    const turned2 = c.grip >= 0 ? c.gripWay === "rotate" : c.tool === "rotate" || (c.tool === "arc" && wayOf() === "center");
    const given = spot ? NaN : turned2 ? parseAngle(s) : p && "number" in p ? p.number : NaN;
    const single = c.grip >= 0 ? c.gripWay === "rotate" || c.gripWay === "scale" : (["rotate", "scale"].includes(c.tool) && isOn("reference") && c.points.length === 3) || (c.points.length === 2 && ((c.tool === "arc" && (wayOf() === "center" || wayOf() === "bulge")) || c.tool === "ellipse"));
    if (single && !Number.isNaN(given)) {
      const at = aim() ?? c.seen ?? from!;
      const r = pendingAt(at, z(), given);
      if (!r) return setNote(t("edit_invalid"));
      onStep({ kind: "text", text: s });
      if (c.grip >= 0) {
        [c.grip, c.trial] = [-1, null];
        return act(r.r, "select");
      }
      if (r.done) return commit(r.r, null);
      // elips yayında yarı eksen: yönü dik, boyu yazılan nokta
      const [o, a] = [c.points[0], c.points[1]];
      const l = distance(o, a);
      c.points.push([o[0] - ((a[1] - o[1]) * given) / l, o[1] + ((a[0] - o[0]) * given) / l, o[2], 0]);
      return paint();
    }
    if (c.points.length === 1 && !Number.isNaN(angle)) {
      onStep({ kind: "text", text: s });
      return apply(last()!, angle);
    }
    if (picks() || selecting()) return setNote(t("editBadInput"));
    if (p && "point" in p) return place([p.point[0], p.point[1]], p.point[2]);
    if (p && from && (c.points.length || c.grip >= 0 || c.fenceGrip >= 0)) {
      const a = aim();
      if (c.tool === "scale" && c.points.length === 1) {
        onStep({ kind: "text", text: s });
        return apply([c.points[0][0], c.points[0][1]], p.number);
      }
      if ((c.tool === "circle" && wayOf() !== "three") || c.tool === "regular") return place([from[0] + p.number, from[1]], null);
      // imlecin gösterdiği yönde uzunluk
      const d = c.lock.angle === null ? null : unit(c.lock.angle);
      if (d) {
        const way = a && (a[0] - from[0]) * d[0] + (a[1] - from[1]) * d[1] < 0 ? -1 : 1;
        return place([from[0] + way * p.number * d[0], from[1] + way * p.number * d[1]], null);
      }
      if (a && distance(from, a)) return place([from[0] + ((a[0] - from[0]) * p.number) / distance(from, a), from[1] + ((a[1] - from[1]) * p.number) / distance(from, a)], null);
    }
    if (point && !p && /\p{L}/u.test(s)) {
      const at = await addressed(s).catch(() => null);
      return at ? place([at[0], at[1]], at[2]) : setNote(t("pointUnknown", s));
    }
    setNote(t("editBadInput"));
  };
  const remove = () => {
    if (c.grip >= 0) {
      const g = c.grips[c.grip];
      c.grip = -1;
      if (g.kind === "vertex") void act({ cmd: "vertex", id: g.id, index: g.index, to: null }, "select");
      else paint();
    } else if (c.confirm) then(() => settleFence(true));
    else if (c.ids.length) then(() => guarded({ cmd: "delete", ids: c.ids }, "clear"));
  };
  /** İstemdeki seçenekler, iki dildeki harfleriyle. */
  const option = (letter: string) => {
    const l = letter.toLocaleLowerCase(locale);
    // tam adı da yazılabilir; serbest yazı isteminde tek harf yazının kendisidir
    if (l.length > 1 || req()?.kind === "text") {
      const whole = ask()?.options.find((o) => fold(o.label.split(":")[0].trim()) === fold(letter.trim()));
      if (whole) applyOption(whole.id as OptionId);
      return !!whole;
    }
    const list = ask()?.options;
    const has = (o: { id: string; letter: string }, f: (s: string) => string) => f(`${c.tool === "flow" ? o.letter : ""}${LETTERS[o.id as OptionId] ?? ""}`).includes(f(l));
    const o = list?.find((o) => o.letter.toLocaleLowerCase(locale) === l) ?? list?.find((o) => has(o, (s) => s.toLocaleLowerCase(locale))) ?? list?.find((o) => has(o, fold));
    if (o) applyOption(o.id as OptionId);
    return !!o;
  };
  const applyOption = (id: OptionId) => {
    const o = { id };
    const q = req();
    if (q?.options.some((o) => o.id === id)) {
      onStep({ kind: "option", text: ask()!.options.find((o) => o.id === id)!.letter });
      return answer(q.kind === "objects" ? { ids: c.ids, layers: c.whole, option: id } : { option: id });
    }
    onStep({ kind: "option", text: LETTERS[id][0] });
    if (selecting() && !c.fencing && c.tool !== "select") {
      if (id === "layer") return (c.layerPick = !c.layerPick), paint();
      if (id === "fencePoly" || id === "fenceRun") return ([c.fencing, c.points, c.corner] = [id, [], null]), paint();
      if (id === "remove" || id === "addTo") return (c.removing = id === "remove"), paint();
      if (id === "all") return void (clicks.current = clicks.current.then(async () => {
        const [only, found] = [c.only, await editAll(seen())];
        await gain(found, NONE);
        // bütünüyle verilen katmanın kuralı katmandır: sonradan eklenen de girer
        if (only && !c.removing) c.whole = [...new Set([...c.whole, ...only])];
      }));
    }
    if (o.id === "previous" || o.id === "last") void (clicks.current = clicks.current.then(async () => gain(await editHeirs(o.id === "last" ? c.drawn : c.previous), NONE)));
    else if (c.tool === "pline") onPline(id);
    else if (o.id === "close") close();
    else if (o.id === "undo") back();
    else if (o.id === "plus" || o.id === "minus") {
      keepPart();
      c.minus = o.id === "minus";
    } else if (o.id === "arc" && c.tool !== "ellipse") c.curved = !c.curved;
    else if (o.id === "toTrim" || o.id === "toExtend") choose(o.id === "toTrim" ? "trim" : "extend");
    else if (o.id === "origin") c.placing = !c.placing;
    else if (WAYS[c.tool]?.includes(o.id as OptionId)) {
      if (c.tool === "area") keepPart();
      c.way[c.tool] = o.id as OptionId;
      [c.points, c.first, c.second] = [[], null, null];
      if (o.id === "tangent") void findTail().then(() => c.tail || setNote(t("arcNoTail")));
    } else if (o.id !== "copy") {
      const k = `${c.tool}.${o.id}`;
      const had = c.on.delete(k);
      if (o.id === "round" || o.id === "bevel") ["rect.round", "rect.bevel"].forEach((q) => c.on.delete(q));
      if (!had) c.on.add(k);
      if (o.id === "turned") c.points = [];
    } else if (c.tool === "mirror") setKeep((c.keep = !c.keep));
    else c.copies = !c.copies;
    setTurned((n) => n + 1);
    paint();
  };
  /** Seçili çoklu çizgilere uygulanan düzenleme. */
  const onPline = (what: OptionId) => {
    const op: PlineOp | null = what === "width" ? { op: "width", start: numberOf("width"), end: numberOf("width2") } : what === "clean" ? { op: "clean", tol: Math.max(1e-9, numberOf("tol")) } : what === "reverse" || what === "decurve" || what === "close" || what === "open" ? { op: what } : null;
    if (op && c.ids.length) void act({ cmd: "pline", ids: c.ids, op }, "select");
  };
  /** Tutamağın işi: Esnet › Taşı › Döndür › Ölçekle › Aynala. */
  const cycleGrip = () => {
    c.gripWay = GRIP_WAYS[(GRIP_WAYS.indexOf(c.gripWay) + 1) % GRIP_WAYS.length];
    paint();
  };
  const undo = (cmd: "undo" | "redo") => {
    // komut sürerken önce son girdi geri alınır
    if ((cmd === "undo" && back()) || c.tool === "flow") return;
    reset();
    void act({ cmd });
  };

  useImperativeHandle(ref, () => ({
    cursor(p) {
      c.at = p && [p.x, p.y];
      if (p) c.seen = [p.x, p.y];
      if (!c.open) return;
      if (!p) [c.snap, c.track] = [null, null];
      paint();
      if (c.corner) void preview();
      if (c.tool === "around") void lookAround();
      void seek();
    },
    click: (p, keys, turn) => then(() => click(p, keys, turn)),
    double: (p, own) => then(() => double(p, own)),
    window(path, done, keys, turn) {
      // kırpma ve serbest bulut çekilen yolla çalışır
      if (c.open && !c.confirm && (c.tool === "trim" || c.tool === "extend" || (c.tool === "cloud" && wayOf() === "free"))) {
        [c.cut, c.shift] = [path, keys.shift];
        if (!done) return paint();
        return then(() => cutBy(path, keys.shift));
      }
      if (!c.open || !selecting() || c.confirm) return;
      const ctrl = keys.ctrl && !keys.shift;
      c.box = done ? null : { path, turn, ctrl };
      paint();
      if (!done) return void preview();
      // soldan sağa: içindekiler; sağdan sola: değenler de
      const crossing = crossingOf(path, turn, ctrl);
      then(() => take(path, crossing, keys, turn));
    },
    finish: () => void (clicks.current = clicks.current.then(finish)),
    choose(next) {
      if (next === "area" && info?.area != null && ids.length) return void measuredArea(ids.map((id) => ({ ids: [id], shape: [] }))), report(info);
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
      else if (what === "lock" || what === "unlock") void act({ cmd: "lock", ids: c.ids, on: what === "lock" }, "select");
      else if (what === "seriesBreak") void (c.ids.length && act({ cmd: "seriesBreak", id: c.ids[0] }, "select"));
      else if (what === "explode") then(() => guarded({ cmd: "explode", ids: c.ids }, "select"));
      else if (what === "join") void act({ cmd: "join", ids: c.ids, tol: Math.max(0, numberOf("tol")) }, "select");
      else if (what === "reverse" || what === "decurve" || what === "clean") onPline(what);
      else if (what === "all") void editAll(c.visible).then((l) => select(l), () => {});
      else void act({ cmd: what, ids: c.ids }, "select");
    },
    selectBack: () => then(selectBack),
    fenceAct: (what, path) => then(() => fenceAct(what, path)),
    axis: (what) => then(() => axis(what)),
    gathering: () => c.open && (c.tool === "flow" ? req()?.kind === "objects" && !c.fencing : ON_SELECTION.includes(c.tool) && !c.ready) && c.ids.length > 0 && !c.corner,
    optionOf(id) {
      if (ask()?.options.some((o) => o.id === id)) applyOption(id as OptionId);
    },
    flow: runFlow,
    asks: () => !!c.flow?.req,
    enter: (s) => void (clicks.current = clicks.current.then(() => enter(s)).catch((e) => setNote(errorText(e)))),
    option,
    inverse,
    back: () => void (clicks.current = clicks.current.then(back)),
    cancel: () => void (clicks.current = clicks.current.then(cancel)),
    busy: () => c.open && (c.tool !== "select" || c.grip >= 0 || c.fenceGrip >= 0 || !!c.confirm || !!c.corner),
    wantsPoint: () => c.open && wants() === "point",
    wantsText: () => c.open && req()?.kind === "text",
    once(kind) {
      c.once = kind;
      paint();
      void seek();
    },
    grip: () => (c.open && c.tool === "select" && c.grip < 0 ? gripAt(c.at) : -1),
    gripKind: (k) => c.grips[k]?.kind ?? "vertex",
    atGrip(k, what) {
      const g = c.grips[k];
      if (!g) return;
      if (what === "move") {
        [c.grip, c.gripWay, c.copies] = [k, "stretch", false];
        return paint();
      }
      const { id, index } = g;
      if (g.kind === "mid") return void act(what === "add" ? { cmd: "insertVertex", id, x: g.p[0], y: g.p[1] } : { cmd: "bend", id, index, arc: what === "arc" }, "select");
      if (g.kind !== "vertex") return;
      if (what === "delete") return void act({ cmd: "vertex", id, index, to: null }, "select");
      then(async () => {
        const single = c.single ?? (await editInfo([id])).single;
        const v = single?.vertices ?? [];
        // son köşede bir önceki kenar
        const side = v[index + 1] || single?.closed ? index : index - 1;
        const mid = c.grips.find((q) => q.id === id && q.kind === "mid" && q.index === side);
        if (what === "add") await (mid && act({ cmd: "insertVertex", id, x: mid.p[0], y: mid.p[1] }, "select"));
        else await act({ cmd: "bend", id, index: side, arc: what === "arc" }, "select");
      });
    },
    kinds: () => c.info?.kinds ?? {},
    list() {
      const i = c.info;
      if (!i?.count) return setNote(t("editSelectFirst"));
      void listed(c.ids);
      onLog([i.single ? titleOf(i.single) : Object.entries(i.kinds).map(([k, n]) => `${t(`kind_${k}` as MessageKey)}: ${formatCount(n)}`).join(", "), `${t("editLayerOf")}: ${i.layer ?? t("editMixed")}`].join(" · "), "result");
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
      if ("form" in s) setForm((c.form = { ...FORM, ...s.form }));
      if (s.kind === "object") c.shift = s.shift;
      if (s.kind === "cut") await cutBy(s.path, s.shift);
      c.snap = null;
      if (s.kind === "note") await act({ cmd: "note", job: s.job }, "keep");
      else if (s.kind === "point") await step(s.p, s.z);
      else if (s.kind === "text") await enter(s.text);
      else if (s.kind === "option") option(s.text);
      else if (s.kind === "object") await object(s.p, s.max);
      else if (s.kind === "pick") await pick(s.p, { shift: s.shift, ctrl: !!s.ctrl }, 0, s.max);
      else if (s.kind === "window") await take(s.path ?? [s.a, s.b], s.crossing, { shift: s.shift, ctrl: !!s.ctrl }, s.turn);
      else if (s.kind === "finish") await finish();
      else if (s.kind === "cancel") cancel();
      await c.chain;
    },
    selected: () => c.ids,
    bring(tool, form, way) {
      setForm((c.form = { ...c.form, ...form }));
      if (way) c.way[tool] = way;
      choose(tool);
    },
    drop: (on) => then(async () => {
      if (on && c.at) {
        c.on.delete("insert.aimed");
        await click({ x: c.at[0], y: c.at[1] }, NONE);
      }
      choose("select");
    }),
    note: (job, after = "keep") => {
      const r = clicks.current.then(() => act({ cmd: "note", job }, after));
      clicks.current = r.catch(() => {});
      return r;
    },
    modify: () => then(async () => (c.ids.length === 1 ? modify(c.ids[0]) : setNote(t("editSelectFirst")))),
    select: (ids) => then(() => select(ids)),
    quick: doQuick,
    prop: (change) => setProp(change),
    addLayer: (name, color) => void act({ cmd: "layer", name, color }, "keep").then((s) => {
      const found = s?.layers.find((l) => l.name.toLocaleUpperCase(locale) === name.toLocaleUpperCase(locale));
      if (found) onLayer(found.name);
    }),
  }));

  // bağı kopan notlar çizimde işaretlenir
  useEffect(() => {
    if (!broken) {
      if (c.loose.length) (c.loose = []), paint();
      return;
    }
    let live = true;
    noteAsk<{ id: number; p: P2 }[]>({ op: "broken" }).then((l) => live && ((c.loose = l), paint()), () => {});
    return () => void (live = false);
  }, [broken, revision]);
  // tarama deseni ilk gereksinimde
  useEffect(() => {
    if ((tool === "hatch" || info?.single?.fill) && patterns.length < 2) editPatterns().then((l) => c.live && setPatterns(l), () => {});
  }, [tool, info]);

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
  /** Üst üste nesnelerde sıradaki vurgulanır; tıklama onu alır. */
  const cycle = () => {
    if (c.under.length < 2) return;
    c.turnAt = (c.turnAt + 1) % c.under.length;
    void highlight(c.under[c.turnAt].id);
    paint();
  };
  /** Tab: aynı yerdeki öteki yakalama, yoksa kutular. */
  const tab = () => {
    if (c.snaps.length > 1 && c.snap) {
      c.snapAt = (c.snapAt + 1) % c.snaps.length;
      c.snap = c.snaps[c.snapAt];
      paint();
      return true;
    }
    if (!boxes.current?.shown()) return false;
    boxes.current.focus(0);
    return true;
  };
  const actions = useRef({ finish, back, cancel, option, cycle, tab, cycleGrip });
  actions.current = { finish, back, cancel, option, cycle, tab, cycleGrip };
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
      else if (e.key === " " && e.shiftKey) {
        e.preventDefault();
        actions.current.cycle();
      } else if (e.key === " " && c.grip >= 0) {
        e.preventDefault();
        actions.current.cycleGrip();
      } else if (e.key === "Tab" && actions.current.tab()) e.preventDefault();
      else if (/^[\d.\-+]$/.test(e.key) && boxes.current?.shown() && (!c.track || c.snap)) boxes.current.focus(0);
      else if ((e.key === "Enter" || e.key === " ") && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault();
        then(() => actions.current.finish());
      } else if (e.key === "Backspace") then(() => c.points.length > 0 && actions.current.back());
      else if (e.key.length === 1 && a.option(e.key)) e.preventDefault();
      // yazılan karakter komut satırına düşer
      else if (/^[\p{L}\d@+\-.]$/u.test(e.key)) input.current?.focus();
    };
    // Shift kırpma ile uzatmayı, Ctrl taşıma ile kopyayı değiştirir: önizleme hemen uyar
    const held = (e: KeyboardEvent) => {
      if (e.shiftKey === c.shift && e.ctrlKey === c.ctrl) return;
      [c.shift, c.ctrl] = [e.shiftKey, e.ctrlKey];
      if (c.grip >= 0 || c.tool === "trim" || c.tool === "extend") paint();
    };
    // yazılan değerin önizlemesi, Enter'dan önce
    const typed = (e: Event) => {
      if (e.target !== input.current || !req()?.live) return;
      const v = parseNumber(input.current!.value.trim());
      req()!.live!(v !== null && Number.isFinite(v) ? v : null);
    };
    document.addEventListener("input", typed);
    addEventListener("keydown", down);
    addEventListener("keydown", held);
    addEventListener("keyup", held);
    return () => {
      document.removeEventListener("input", typed);
      removeEventListener("keydown", down);
      removeEventListener("keydown", held);
      removeEventListener("keyup", held);
    };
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
  const zeroUp = (s: string) => (parseNumber(s) ?? 0) >= 0;
  const counts = (s: string) => Number.isInteger(parseNumber(s)) && positive(s);
  /** Desen, ölçek, açı, saydamlık ve başlangıç. */
  const fillFields = (
    <>
      <label className="field">{t("hatchPattern")}<select aria-label={t("hatchPattern")} value={form.pattern} onChange={(e) => setForm({ ...form, pattern: e.target.value })}>{patterns.map((p) => <option key={p} value={p}>{p === "SOLID" ? t("hatchSolid") : p}</option>)}</select></label>
      <div className="pair">
        {field("patternScale", t("hatchScale"), positive)}
        {field("patternAngle", t("hatchAngle"))}
        {field("transparency", t("hatchTransparency"), (s) => zeroUp(s) && (parseNumber(s) ?? 0) <= 90)}
        <span />
        {field("originX", t("hatchOriginX"))}
        {field("originY", t("hatchOriginY"))}
      </div>
    </>
  );
  const chips = [...(WAYS[tool] ?? []).map((k) => ({ k, on: wayOf(tool) === k })), ...(SWITCHES[tool] ?? []).filter((k) => k !== "copy").map((k) => ({ k, on: c.on.has(`${tool}.${k}`) }))];
  const effects = trial ? effectsOf(trial) : [];
  const setProp = (change: Omit<Extract<Change, { cmd: "props" }>, "cmd" | "ids">) => then(() => act({ cmd: "props", ids: c.ids, ...change }, "select"));
  const s = info?.single;
  const apply1 = () => {
    const [height, z] = [props.height, props.z].map((v) => (v === undefined ? undefined : parseNumber(v) ?? undefined));
    if ([height, z].some(Number.isNaN)) return setNote(t("edit_invalid"));
    setProp({ height, z, text: props.text });
  };
  const label = (areas: boolean) => {
    const [height, digits] = [parseNumber(form.height), parseNumber(form.digits)];
    if (!height || !(height > 0) || digits === null || !(digits >= 0 && digits <= 6)) return setNote(t("edit_invalid"));
    void act({ cmd: "label", ids: c.ids, area: areas, height, digits: Math.round(digits), layer, linked: true, ...(areas && form.labelForm.trim() ? { form: form.labelForm.trim() } : {}) }, "keep");
  };

  const closed = !!s?.closed;
  const title = !info?.count ? "" : s ? titleOf(s) : t("selectedMany", formatCount(info.count));
  const kind = s ? (closed && /Polyline$/.test(s.kind) ? t("kindClosed") : t(`kind_${s.kind}` as MessageKey)) : "";
  /** Bağlam çubuğu: seçilenin adı ve türünün işleri. */
  const selectionBar = (
    <div className="quick" role="toolbar" aria-label={t("editSelection")}>
      <span className="picks" role="group" aria-label={t("pickMode")}>{PICKS.map((k) => <button key={k} data-command={`pick:${k}`} aria-pressed={modes.pick === k} title={t(`pick_${k}`)} aria-label={t(`pick_${k}`)} onClick={() => onModes({ pick: k })}>{PICK_SIGNS[k]}</button>)}</span>
      <strong title={info && !s ? summaryOf(info) : undefined}>{title}</strong>
      {QUICK[kindOf(info) || "other"].map((k) => <button key={k} data-command={quickId(k)} onClick={() => doQuick(k)}>{quickTitle(k)}</button>)}
    </div>
  );
  const drawing = DRAWS.includes(tool);
  const fenceBar = fence && (
    <div className="quick fencebar" data-shape={JSON.stringify(fence.fence)} role="toolbar" aria-label={t("fence")}>
      <strong>{fence.name || t("fence")} · {t(`fence_${fence.mode}`)}</strong>
      <button data-command="editFenceCopy" onClick={() => choose("fenceCopy")}>{t("editCopy")}</button>
      <button data-command="editFenceMove" onClick={() => choose("fenceMove")}>{t("editMove")}</button>
      <button data-command="fenceDelete" onClick={() => then(() => fenceAct("delete"))}>{t("editDelete")}</button>
      <button data-command="fenceSelect" onClick={() => then(() => fenceAct("select"))}>{t("editSelect")}</button>
      <button data-command="fenceClear" onClick={() => onFence(null)}>{t("fenceClear")}</button>
    </div>
  );
  /** Çift tık düzenleyicisinin değiştirdiği yazılar; hepsi geçmişte tek adımdır. */
  const saveObject = async (id: number, info: Info, list: { id: number | null; text: string }[]) => {
    setEditor(null);
    const from = c.revision;
    const own = info.single!.text !== null;
    let made = 0;
    let state: EditState | null = null;
    for (const { id: of, text } of list) {
      if (of === null) state = await act({ cmd: "add", shapes: [{ kind: "text", p: [...insideOf(c.outline[0] ?? []), 0], height: parseNumber(c.form.height) || 2, text, align: [1, 2] }], layer: info.layer ?? c.layer }, "keep");
      else state = await act({ cmd: "props", ids: [of], text }, own ? "select" : "keep");
      if (!state) return;
      made++;
    }
    if (made > 1) await act({ cmd: "merge", from, done: { cmd: "props", count: made, value: null, name: null } }, "keep");
    if (!own) await select(await editHeirs([id]), false);
  };

  return (
    <aside className="properties edit" data-count={ids.length} data-ids={ids.slice(0, 50).join(" ")} aria-label={t("properties")} hidden={covered}>
      {open && bar && tool === "select" && createPortal(<>{!!info?.count && selectionBar}{fence && fenceBar}</>, bar)}
      {boxHost && createPortal(<AccuBox ref={boxes} onHold={hold} onAccept={(s) => then(() => accept(s))} onCancel={() => ((c.lock = FREE), paint())} onSwap={() => ((c.box2 = c.box2 === "rect" ? "polar" : "rect"), (c.lock = FREE), paint())} onAxis={(what) => then(() => axis(what))} />, boxHost)}
      {stack && createPortal(
        <div className="menu context stack" role="menu" aria-label={t("pickStack")} style={{ left: Math.min(stack.x, innerWidth - 260), top: Math.min(stack.y, innerHeight - 40 * stack.list.length) }} onPointerLeave={() => void highlight(null)}>
          {stack.list.map((o) => <button key={o.id} role="menuitem" onPointerEnter={() => void highlight(o.id)} onClick={() => (setStack(null), then(() => pickId(o.id, stack.keys)))}><span className="name">{t(`kind_${o.kind}` as MessageKey)} · {o.layer}</span>{o.length !== null && <kbd>{withUnit("length", o.length, 2)}</kbd>}</button>)}
        </div>, document.body)}
      {editor && createPortal(<ObjectDialog id={editor.id} info={editor.info} onClose={() => setEditor(null)} onSave={(list) => void saveObject(editor.id, editor.info, list)} />, document.body)}
      {noted && createPortal(<NoteEditor note={noted.of.note!} value={noted.of.value} tables={tables} onClose={() => setNoted(null)} onSave={(change) => (setNoted(null), void act({ cmd: "note", job: { op: "edit", id: noted.id, ...change } }, "select"))} />, document.body)}
      {para && createPortal(<TextEditor start={para.start} at={para.at} scale={para.scale} styles={tables.texts} onClose={() => (setPara(null), c.tool === "mtext" && choose("select"))} onSave={(s) => void savePara(s)} />, document.body)}
      {tool !== "select" && tool !== "flow" && (
        <section className="tooling" ref={section}>
          <h2 className="sec">{t(key(tool))}</h2>
          <p className="hint" role="note">{t(selecting() ? "editSelectFirst" : (`${key(tool)}Hint` as MessageKey))}</p>
          {drawing && (
            <div className="pair">
              {field("z", t("editZ"))}
              {tool === "point" && field("name", t("editName"), () => true)}
              {tool === "point" && field("code", t("editCode"), () => true)}
              {tool === "text" && field("height", t("editHeight"), positive)}
              {tool === "text" && field("angle", t("textAngle"), (s) => !Number.isNaN(parseAngle(s || "0")))}
            </div>
          )}
          {chips.length > 0 && <div className="chips" role="group" aria-label={t("toolWays")}>{chips.map(({ k, on }) => <button key={k} data-command={`option:${k}`} aria-pressed={on} onClick={() => on && WAYS[tool]?.includes(k) ? undefined : applyOption(k)}>{t(`option_${k}`)}</button>)}</div>}
          <NoteFields tool={tool} way={wayOf(tool)} form={form} set={(f) => setForm((c.form = { ...c.form, ...f }))} tables={tables} revision={revision} />
          {(tool === "line" || tool === "polygon" || tool === "pline") && <div className="pair">{field("width", t("editWidth"), zeroUp)}{field("width2", t("editWidth2"), zeroUp)}</div>}
          {tool === "rect" && (c.on.has("rect.round") || c.on.has("rect.bevel")) && field("corner", t("editCorner1"), positive)}
          {tool === "cloud" && field("size", t("cloudSize"), positive)}
          {tool === "circle" && wayOf(tool) === "tangents" && field("radius", t("editRadius"), positive)}
          {tool === "chamfer" && <div className="pair">{field("bevel1", t("editBevel1"), zeroUp)}{field("bevel2", t("editBevel2"), zeroUp)}</div>}
          {tool === "copy" && c.on.has("copy.series") && field("count", t("arrayCopies"), counts)}
          {tool === "array" && (
            <>
              {wayOf(tool) === "rows"
                ? <div className="pair">{field("rows", t("arrayRows"), counts)}{field("columns", t("arrayColumns"), counts)}{field("dx", t("arrayX"))}{field("dy", t("arrayY"))}</div>
                : <div className="pair">{field("count", t("arrayCount"), (s) => counts(s) && parseNumber(s) !== 1)}{wayOf(tool) === "polar" ? field("sweep", t("arraySweep")) : field("spacing", t("arraySpacing"), (s) => !s.trim() || positive(s))}</div>}
              {wayOf(tool) !== "rows" && check(t("arrayTurn"), turning, setTurning)}
              <div className="tools"><button data-command="commandFinish" onClick={() => then(() => finish())}>{t(c.series === null ? "editApply" : "arrayUpdate")}</button></div>
            </>
          )}
          {tool === "pline" && (
            <>
              {field("tol", t("cleanTol"), positive)}
              <div className="tools">{(["reverse", "decurve", "width", "clean", "close", "open"] as const).map((k) => <button key={k} data-command={`option:${k}`} disabled={!ids.length} onClick={() => applyOption(k)}>{t(`option_${k}`)}</button>)}</div>
            </>
          )}
          {tool === "hatch" && fillFields}
          {tool === "match" && <div role="group" aria-label={t("matchWhat")}>{TRAITS.map((k) => <span key={k}>{check(t(`trait_${k}`), what.includes(k), (on) => setWhat(on ? [...what, k] : what.filter((w) => w !== k)))}</span>)}</div>}
          {tool === "offset" && field("times", t("offsetTimes"), counts)}
          {(tool === "offset" || tool === "parallel") && field("distance", t("editDistance"), positive)}
          {tool === "regular" && field("sides", t("editSides"), (s) => (parseNumber(s) ?? 0) >= 3)}
          {tool === "fillet" && field("radius", t("editRadius"), (s) => (parseNumber(s) ?? 0) >= 0)}
          {tool === "mirror" && check(t("editKeep"), keep, setKeep)}
          {(drawing || MEASURES.includes(tool)) && check(t("editSnapZ"), useZ, setUseZ, t("editSnapZTitle"))}
        </section>
      )}
      {trial && (effects.length > 0 || trial.removed > 0) && (
        <section className="effects" aria-label={t("effectTitle")} data-effects={trial.effects.join(" ")} data-removed={trial.removed}>
          <strong>{t("effectTitle")}</strong>
          {trial.removed > 0 && <p className="hint">{t("effectObjects", formatCount(trial.removed))}</p>}
          <ul>{effects.map((e) => <li key={e}>{e}</li>)}</ul>
        </section>
      )}
      {note && <p className="warn" role="status">{note}</p>}
      {!info?.count ? (tool === "select" || tool === "flow") && summary : (
        <>
          <Properties key={ids.length === 1 ? ids[0] : "many"} info={info} title={title} kind={kind} layers={layers} fields={fields ?? []} heights={heights} surface={surface} near={near} edge={edge} scale={linetypeScale}
            onNarrow={(k) => void editNarrow(ids, k).then((l) => select(l), () => {})} onProp={setProp} onVertex={(index, to) => void act({ cmd: "vertex", id: ids[0], index, to }, "select")} onFields={onFields} onScale={(value) => void act({ cmd: "linetypeScale", value }, "keep")}
            onMark={(i) => ((c.mark = i), paint())} onShow={(at) => canvas.current?.reveal(at, true)} onEdge={aimEdge} onReach={reachArea} />
          <NotePart info={info} id={ids[0]} tables={tables} onEdit={() => then(() => modify(ids[0]))} onNote={(job, after = "select") => void act({ cmd: "note", job }, after)} onDrop={() => (c.on.add("leg.dropLeg"), choose("leg"))} onLeg={() => (c.on.delete("leg.dropLeg"), choose("leg"), (c.first = { id: ids[0], at: [0, 0], shape: [] }), paint())} />
          <details>
            <summary>{t("propEdit")}</summary>
            <form onSubmit={(e) => (e.preventDefault(), apply1())}>
              {s?.text != null && (
                <label className="field">{t("editText")}<input disabled={s.linked} title={s.linked ? t("linkedHint") : undefined} value={props.text ?? s.text} onChange={(e) => setProps({ ...props, text: e.target.value })} /></label>
              )}
              {s?.linked && <div className="tools"><button type="button" onClick={() => setProp({ text: s.text ?? "", unlink: true })}>{t("unlink")}</button></div>}
              <div className="pair">
                {(info.height !== null || "Text" in info.kinds || "MText" in info.kinds) && (
                  <label className="field">{t("editHeight")}<input placeholder={t("editMixed")} value={props.height ?? (info.height === null ? "" : formatExact(info.height))} onChange={(e) => setProps({ ...props, height: e.target.value })} /></label>
                )}
                {s?.width != null && (
                  <label className="field">{t("editWidth")}<input name="width" defaultValue={formatExact(s.width)} key={`${ids[0]}`} onBlur={(e) => {
                    const w = parseNumber(e.target.value);
                    if (w !== null && w >= 0 && w !== s.width) void act({ cmd: "pline", ids, op: { op: "width", start: w, end: w } }, "select");
                  }} /></label>
                )}
                <label className="field">
                  {t("editSetZ")}
                  <input placeholder={info.level === null ? t("editMixed") : undefined} value={props.z ?? (info.level === null ? "" : formatExact(info.level))} onChange={(e) => setProps({ ...props, z: e.target.value })} />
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
                {info.area !== null && <label className="field" title={t("labelFormHint")}>{t("labelForm")}<input value={form.labelForm} placeholder={s?.form ?? "{malik} · {alan} m²"} onChange={(e) => setForm({ ...form, labelForm: e.target.value })} /></label>}
                <div className="tools">
                  <button data-command="editLabelLengths" onClick={() => label(false)}>{t("editLabelLengths")}</button>
                  <button data-command="quickArea" disabled={info.area === null} onClick={() => label(true)}>{t("editLabelArea")}</button>
                </div>
              </>
            )}
            {s?.fill && (
              <>
                {fillFields}
                <div className="tools">
                  <button onClick={() => setForm({ ...form, pattern: s.fill!.name, patternScale: formatExact(s.fill!.scale), patternAngle: formatExact(s.fill!.angle), transparency: formatExact(s.fill!.transparency), originX: formatExact(s.fill!.origin[0]), originY: formatExact(s.fill!.origin[1]) })}>{t("hatchRead")}</button>
                  <button data-act="hatchEdit" onClick={() => void act({ cmd: "hatchEdit", ids, style: fillOf() }, "select")}>{t("hatchApply")}</button>
                </div>
              </>
            )}
            {s?.series && <div className="tools"><button data-command="editArray" onClick={() => choose("array")}>{t("arrayEdit")}</button><button data-command="arrayBreak" onClick={() => void act({ cmd: "seriesBreak", id: ids[0] }, "select")}>{t("arrayBreak")}</button></div>}
            <div className="tools">
              <button data-command="editLock" onClick={() => void act({ cmd: "lock", ids, on: true }, "select")}>{t("editLock")}</button>
              <button data-command="editUnlock" disabled={!info.locked} onClick={() => void act({ cmd: "lock", ids, on: false }, "select")}>{t("editUnlock")}</button>
              <button data-command="editExplode" onClick={() => then(() => guarded({ cmd: "explode", ids }, "select"))}>{t("editExplode")}</button>
              <button data-command="editJoin" disabled={ids.length < 2} onClick={() => void act({ cmd: "join", ids, tol: 1e-3 }, "select")}>{t("editJoin")}</button>
            </div>
          </details>
        </>
      )}
    </aside>
  );
}
