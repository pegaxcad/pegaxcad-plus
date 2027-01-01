import { invoke } from "@tauri-apps/api/core";
import { appLocalDataDir, join } from "@tauri-apps/api/path";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { decodeScene } from "../drawing/scene";
import { decode, type Drawing } from "../drawing/wire";
import { NOTHING, type Hidden } from "../render/plan";
import { report } from "./faults";
import type { Units } from "./units";
import { formatCount, formatTime, t, type MessageKey } from "../i18n";

const LANDXML = ["xml", "landxml"];
const DRAWINGS = ["dxf", "dwg", "ncz", ...LANDXML];
const PROJECT = "pegax";
/** Çizim ya da proje. */
export const pickFile = () => open({ multiple: false, filters: [{ name: t("openFiles"), extensions: [...DRAWINGS, PROJECT] }] });
/** Projenin bulunamayan çizimi. */
export const pickDrawing = (title: string) => open({ title, multiple: false, filters: [{ name: t("drawingFiles"), extensions: DRAWINGS }] });
export const isProject = (path: string) => path.toLowerCase().endsWith(`.${PROJECT}`);

/** Kaydedilmemiş çalışma bırakılsın mı? */
export const confirmDiscard = () => confirm(t("unsavedText"), { title: t("unsavedTitle"), kind: "warning", okLabel: t("unsavedDiscard"), cancelLabel: t("unsavedKeep") });

/** `pegax_project::Project`; içeriğini Rust yorumlar. */
export type Project = { crs: number; terrainOpen: boolean };
export const projectOpen = (path: string) => invoke<{ project: Project; drawing: string | null; wanted: string; blank: boolean }>("project_open", { path });
/** `pegax_project::Restored` */
export type Restored = { visible: boolean[]; terrain: TerrainSettings | null; modules: Modules; missing: string[]; changed: boolean; /** çizim değiştiği için uygulanamayan silme sayısı */ skipped: number };
export const projectRestore = (project: Project) => invoke<Restored>("project_restore", { project });
/** `pegax_project::State` */
export type WorkState = { crs: number; visible: boolean[]; terrainOpen: boolean; terrain: TerrainSettings | null; modules: Modules };
/** `pegax_project::Modules`: dokunulmamış modülün ayarı yok */
export type Modules = { plot?: PlotSettings; survey?: SurveySettings; cadastre?: CadastreSettings; utility?: UtilitySettings; junction?: JunctionSettings; /** 3B görünümde yükseltilen yapılar */ buildings?: Buildings; volume?: VolumeSettings; pit?: PitSettings; grading?: GradingSettings; /** kazı modülü */ dig?: DigSettings; views?: SavedView[]; queries?: SavedQuery[]; fences?: SavedFence[]; /** çizimde duran çit */ fence?: SavedFence; angles?: Angles; layerStates?: LayerSetup[]; layerFilters?: LayerFilter[]; layerGroups?: LayerGroup[]; /** çizimin uyacağı katman standardı */ standard?: Standard; /** ek veri alanları */ dataFields?: string[]; /** nokta kodunun sembolü; boş blok: sembolsüz */ codeRules?: { code: string; block: string }[]; /** seçilen datum parametreleri (EPSG işlem kodu) */ shifts?: number[]; references?: Attached[]; /** paftalar */ sheets?: Sheet[]; /** adla saklanan sayfa ayarları */ setups?: SheetSetup[]; /** kurulduğu paket */ package?: PackageStamp; /** gösterim birimleri */ units?: Units; /** işlem günlüğü */ journal?: Act[] };
/** `pegax_project::Act`: günlüğün satırı */
export interface Act { at: number; who: string; cmd: string; count?: number; name?: string }
export interface PackageStamp { name: string; version: number }
/** `live`: canlı küme, çizim değiştikçe yenilenir */
export interface SavedQuery { name: string; text: string; live: boolean; /** nokta grubu: üyelerin çizimdeki rengi */ color?: string }
export interface SavedFence { name: string; fence: FenceShape; mode: FenceMode }
/** Projenin açı birimi ve yönü; `geodetic`: kuzeyden saat yönünde, değilse doğudan saat yönünün tersine. */
export interface Angles { unit: "grad" | "degree"; geodetic: boolean }
/** `pegax_edit::Fence`; çokgenin noktası x, y, kabarıklık */
export type FenceShape = { kind: "polygon" | "line"; points: [number, number, number][] } | { kind: "circle"; c: P2; r: number };
export type FenceMode = "inside" | "crossing" | "clip" | "outside" | "outsideCrossing" | "outsideClip";
/** `pegax_project::SavedView`: adlandırılmış görünüm. `key`: Alt ile basılan rakam ya da boş; `hidden`: kapalı katmanların adları */
export interface SavedView { name: string; key: string; x: number; y: number; scale: number; turn: number; hidden: string[] }
/** `pegax_project::recovery::Found` */
export type Found = { id: string; saved: number; file: string | null; drawing: string; newer: boolean; own: boolean };
/** `tab`: sekmenin numarası; her sekmenin kendi kopyası vardır. */
export const recoveryList = (tab: number) => invoke<Found[]>("recovery_list", { tab });
/** Kopyayı üstlenir; açma tamamlanamazsa `recoveryRelease`. */
export const recoveryOpen = (id: string, tab: number) =>
  invoke<{ project: Project; drawing: string | null; wanted: string; blank: boolean; file: string | null; newer: boolean }>("recovery_open", { id, tab });
export const recoveryRelease = (tab: number) => invoke<void>("recovery_release", { tab });
export const recoveryDiscard = (id: string, tab: number) => invoke<void>("recovery_discard", { id, tab });
export const recoveryWrite = (tab: number, file: string | null, work: WorkState) => invoke<void>("recovery_write", { tab, file, work });
export const recoveryClear = (tab: number) => invoke<void>("recovery_clear", { tab });
/** `pegax_project::recovery::Backup` */
export interface Backup { id: string; saved: number; file: string | null; drawing: string; size: number }
export const backupWrite = (tab: number, file: string | null, work: WorkState, keep: number) => invoke<Backup>("backup_write", { tab, file, work, keep });
export const backupList = (tab: number) => invoke<Backup[]>("backup_list", { tab });
export const backupOpen = (id: string, tab: number) => invoke<Awaited<ReturnType<typeof recoveryOpen>>>("backup_open", { id, tab });
/** İşletim sistemindeki kullanıcı. */
export const userName = () => invoke<string>("user_name");
/** Programla gelen örnek çizimler; `sampleOpen` kullanıcının klasörüne çıkarıp yerini verir. */
export const SAMPLES = ["harita", "yol", "altyapi", "kazi"] as const;
export const sampleOpen = (name: string) => invoke<string>("sample_open", { name });
export const tabSelect = (tab: number) => invoke<void>("tab_select", { tab });
/** Temizlenmemiş kurtarma kopyası diskte kalır. */
export const tabClose = (tab: number) => invoke<void>("tab_close", { tab });
export const tabsReset = () => invoke<void>("tabs_reset");
/** `path` açılırken: kurtarma kopyası mı, kayıtlı hali mi? */
export const confirmRecover = (name: string, f: Found) =>
  confirm(`${t("recoverText", name, formatTime(f.saved))}${f.newer ? ` ${t("recoveryNewer")}` : ""}`, { title: t("recovery"), kind: "warning", okLabel: t("recoveryOpen"), cancelLabel: t("recoverNot") });
/** Programın birlikte açılması istenen dosya; bir kez verilir. */
export const startupFile = () => invoke<string | null>("startup_file");
export const confirmDelete = (name: string) =>
  confirm(t("recoveryDeleteText", name), { title: t("recovery"), kind: "warning", okLabel: t("recoveryDelete"), cancelLabel: t("unsavedKeep") });
/** Güzergâhı alınacak dosya. */
export const pickLandXml = () => open({ title: t("roadImportTitle"), multiple: false, filters: [{ name: "LandXML", extensions: LANDXML }] });
/** `pegax_landxml::Route`; engeli varsa `pis` boş */
export interface Route {
  name: string;
  profile: string;
  start: number;
  equations: Equation[];
  pis: RoadSettings["pis"];
  pvis: RoadSettings["pvis"];
  obstacle: RouteNote | null;
  remarks: RouteNote[];
}
/** `pegax_landxml::Obstacle` ya da `Remark` */
export type RouteNote = { kind: string; s?: number; distance?: number; name?: string; count?: number };
export const landxmlRoutes = (path: string) => invoke<Route[]>("landxml_routes", { path });
/** Çizim okunurken çıkan notlar (`pegax_model::document::Note`), çevrilmiş. */
export const drawingNotes = async () =>
  (await invoke<[code: string, args: string[]][]>("drawing_notes")).map(([code, args]) => t(`note_${code}` as MessageKey, ...args));
/** Yazılan yolu verir. */
export const projectSave = (path: string, work: WorkState) => invoke<string>("project_save", { path, work });
/** `path`: açık çizim ya da proje; yanına, onun adıyla önerilir. */
export const pickProjectPath = (path: string) =>
  save({ defaultPath: `${(path || t("untitled")).replace(/\.[^.\\/]*$/, "")}.${PROJECT}`, filters: [{ name: t("projectFiles"), extensions: [PROJECT] }] });

/** `path` yoksa boş çizim. */
/** Çizimi sekmeye okur ve ona geçer. */
/** Büyük çizim açılırken gösterilecek seyrek görüntü; yoksa null. */
export const drawingGlimpse = async (path: string): Promise<Drawing | null> => {
  const b = await invoke<ArrayBuffer>("drawing_glimpse", { path });
  return b.byteLength ? decode(b) : null;
};
export const openDrawing = async (path: string | null, tab: number): Promise<Drawing> => decode(await invoke<ArrayBuffer>("open_drawing", { path, tab }));

/**
 * Biçimi uzantı belirler (`pegax_io::Format`). Öneri: NCZ çiziminde `<ad>-plus.ncz`, ötekilerde `<ad>-2000.dwg`; asıl
 * dosyanın üstüne yanlışlıkla yazılmasın. `suffix`: yol ya da yüzey; LandXML de olur.
 */
/** `pegax_project::part`: yol, yüzey ve kazının kendi dosyası */
export type PartKind = "road" | "surface" | "dig";
export interface PartFile { kind: PartKind; name: string; epsg: number; differs: boolean; value: Record<string, unknown>; /** yüzeyin üçgenlerinin konduğu katman */ layer: number | null }
const PARTS: Record<PartKind, string> = { road: "pegaxyol", surface: "pegaxyuzey", dig: "pegaxkazi" };
export const isPart = (path: string) => Object.values(PARTS).some((e) => path.toLowerCase().endsWith(`.${e}`));
export const pickPartPath = (kind: PartKind, name: string) =>
  save({ defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "-")}.${PARTS[kind]}`, filters: [{ name: t(`part_${kind}`), extensions: [PARTS[kind]] }] });
/** Yüzeyin ya da yolun kaydedileceği yer: kendi dosyası, LandXML, DWG ya da NCZ. Hangisi olduğunu uzantı söyler. */
export const pickCalcPath = (kind: "road" | "surface", name: string) =>
  save({ defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "-")}.${PARTS[kind]}`, filters: [{ name: t(`part_${kind}`), extensions: [PARTS[kind]] }, { name: "LandXML", extensions: ["xml"] }, { name: t("dwg2000"), extensions: ["dwg"] }, { name: t("ncz"), extensions: ["ncz"] }, { name: "DXF R2000", extensions: ["dxf"] }] });
export const pickPart = () => open({ title: t("c_partAdd"), multiple: false, filters: [{ name: t("partFiles"), extensions: Object.values(PARTS) }] });
export const partSave = (path: string, kind: PartKind, name: string, epsg: number, value: unknown, surface: number | null = null) => invoke<null>("task", { task: { module: "part", job: { do: "save", path, kind, name, epsg, value, surface } } });
export const partRead = (path: string, epsg: number, convert: boolean, shifts: readonly number[]) => invoke<PartFile>("task", { task: { module: "part", job: { do: "read", path, epsg, convert, shifts } } });
/** Çift tıklanıp bu pencereye bırakılan parça dosyaları. */
export const partsWaiting = () => invoke<string[]>("parts_waiting");
export const confirmConvert = (name: string, from: string, to: string) => confirm(t("partDiffers", name, from, to), { title: t("c_partAdd"), kind: "warning", okLabel: t("partConvert"), cancelLabel: t("unsavedKeep") });

export const pickSavePath = (path: string, suffix?: string) => {
  const dwg = { name: t("dwg2000"), extensions: ["dwg"] };
  const ncz = { name: t("ncz"), extensions: ["ncz"] };
  const base = (path || t("untitled")).replace(/\.[^.\\/]*$/, "");
  const dxf = { name: "DXF R2000", extensions: ["dxf"] };
  const netcad = /\.ncz$/i.test(path);
  return save({ defaultPath: base + (suffix ?? (!path ? "" : netcad ? "-plus" : "-2000")) + (netcad ? ".ncz" : ".dwg"), filters: [...(netcad ? [ncz, dwg] : [dwg, ncz]), dxf, ...(suffix ? [{ name: "LandXML", extensions: ["xml"] }] : [])] });
};

export type Crs = [epsg: number, name: string, country: string];
export const crsList = () => invoke<Crs[]>("crs_list");

/** İmlecin WGS84 yeri; `undulation` geoit yüksekliği (m). */
export type Place = { lat: number; lon: number; inside: boolean; undulation: number | null; model: string };
export const locate = (epsg: number, east: number, north: number) => invoke<Place | null>("locate", { epsg, east, north });

/** `pegax_terrain::Source` */
export type Source = { kind: "named"; id: number } | { kind: "none" } | { kind: "triangles" | "points"; layer: number | null };
export type Choice = { source: Source; layer: string; count: number; lines: number };
/** Yüzeyin planda boyanışı. */
export type Shade = "none" | "slope" | "aspect" | "level";
export type P3 = [number, number, number];
/** `pegax_terrain::Input`: adlı yüzeyin verisi */
export type Input = { kind: "points" | "contours" | "triangles"; layer: number | null } | { kind: "group"; name: string } | { kind: "surface"; id: number }
  /** seçilen nesneler: gizli grubun (`*…`) üyeleri; `zero`: kotu 0 olanlar da alınır */
  | { kind: "objects"; group: string; zero?: boolean };
/** `pegax_terrain::Style`; renk ve kalınlık sırası ara, ana, yarım eğri */
export interface SurfaceStyle {
  interval: number | null; major: number; half: boolean; halfGap: number; smooth: number; labels: boolean; labelGap: number; labelHeight: number;
  colors: [number | null, number | null, number | null]; weights: [number, number, number]; triangles: boolean; shade: Shade; vertexLevels: boolean;
}
export const PLAIN_STYLE: SurfaceStyle = { interval: null, major: 5, half: false, halfGap: 20, smooth: 0, labels: true, labelGap: 0, labelHeight: 0, colors: [null, null, null], weights: [0, 0, 0], triangles: false, shade: "none", vertexLevels: false };
/** `pegax_terrain::Named` */
export interface NamedSurface { id: number; name: string; inputs: Input[]; breaklines: boolean; breaks?: P3[][]; maxEdge: number; fit: boolean; outer?: P2[]; holes?: P2[][]; hide?: P2[][]; style?: SurfaceStyle }
export interface NamedRoad { id: number; name: string; road: RoadSettings }
/** `pegax_terrain::Settings` */
export interface TerrainSettings {
  ground: Source;
  breaklines: boolean;
  maxEdge: number;
  /** null: önerilen */
  interval: number | null;
  reference: { kind: "none" } | { kind: "level"; z: number } | { kind: "surface"; source: Source };
  /** kazı ve dolgunun sınırı; boşsa bütün ortak alan */
  boundary: P2[];
  showTriangles: boolean;
  shade: Shade;
  /** adsız zeminin eğrileri; adlı yüzeyinki kendisindedir */
  style?: SurfaceStyle;
  surfaces?: NamedSurface[];
  quality: boolean;
  edits: Edit[];
  /** boş hat: kesit yok; station null: en kesit yok */
  section: { path: [number, number][]; station: number | null; half: number };
  road: RoadSettings | null;
  /** çalışılan yolun kimliği ve adı; öteki yollar */
  roadId?: number;
  roadName?: string;
  roads?: NamedRoad[];
}

/** Yolun sayı ayarları; null: el kitabının önerisi (`RoadReport.used`). */
import type { Equation } from "./stations";

export const ROAD_NUMBERS = [
  "speed", "emax", "median", "lanes", "shoulder", "crossfall", "pavement", "layerSlope", "ditchDepth", "ditchWidth", "ditchSlope", "cutSlope", "fillSlope",
  "cutBenchHeight", "cutBenchWidth", "fillBenchHeight", "fillBenchWidth", "benchSlope", "topsoil", "interval", "compaction",
] as const;
export type RoadNumber = (typeof ROAD_NUMBERS)[number];
/** `pegax_calc::road::Layer`; m, t/m³ */
export interface RoadLayer { name: string; thickness: number; shoulder: boolean; extra: number; density: number | null }
/** `pegax_calc::road::Road` */
export type RoadSettings = Record<RoadNumber | "station", number | null> & {
  pis: {
    x: number; y: number; r: number | null; ls: number | null;
    /** çıkış klotoidi; null: girişinki */
    ls2: number | null;
    /** ikinci daire; null: tek daire */
    r2: number | null;
    /** iki daire arasındaki klotoid ve birinci dairenin yay boyu */
    lm: number | null; la: number | null;
    /** dairelerin deveri, %; null: tasarım hızından */
    e: number | null; e2: number | null;
  }[];
  /** yolun başındaki istasyon; `pvis` ve `station` buna göredir */
  start: number;
  /** istasyon eşitlikleri; `at` kesintisiz istasyon */
  equations: Equation[];
  pvis: { s: number; z: number; l: number | null; /** kurp boyu yerine K; sonraki kolun kilitli eğimi, % */ k?: number; grade?: number }[];
  /** üstyapı tabakaları, üstten alta */
  layers: RoadLayer[];
  /** ek şerit ve cepler; genişlik [sol, sağ], istasyonlar `start`'a göre */
  laneChanges: { width: P2; s0: number; s1: number; taper: [number | null, number | null] }[];
  class: string;
  topo: string;
  superelevation: boolean;
  widening: boolean;
  curveCorrection: boolean;
} & Partial<RoadMore>;
/** `pegax_calc::road::Part`: banketten sonra eklenen parça */
export interface RoadPart { kind: string; width: number; slope: number; height: number; depth: number }
/** `pegax_calc::road::TypeRange` */
export interface RoadType { name: string; s0: number; s1: number; transition: number; median: number | null; lanes: number | null; shoulder: number | null; parts: [RoadPart[], RoadPart[]] | null }
/** `pegax_calc::slope::SlopeRule` */
export interface SlopeRule { name: string; cut: boolean; layer: number | null; height: [number | null, number | null]; km: [number | null, number | null]; side: number | null; slope: number; step: number; benchHeight: number; benchWidth: number; benchSlope: number }
export interface Stratum { name: string; depth: number; /** adlı yüzeyin kimliği */ surface: number | null }
/** Şevin sınırı; `side` 0 sol, 1 sağ */
export interface SlopeLimit { s0: number; s1: number; side: number; distance: number }
/** Yolun arayüzde yazılı hale çevrilmeyen ayarları (`pegax_calc::road::Road`) */
export interface RoadMore {
  strata: Stratum[]; slopeRules: SlopeRule[]; limits: SlopeLimit[]; wallStep: number | null; wallMost: number | null;
  parts: [RoadPart[], RoadPart[]]; types: RoadType[]; fixed: [s: number, z: number][];
  links: { road: number; end: boolean; grade: number }[]; depots: { name: string; s: number; volume: number }[];
}
/** `pegax_terrain::road::RoadReport`; istasyonlar kesintisizdir (`Stations` yazar) */
export interface RoadReport {
  used: Record<RoadNumber | "maxGrade", number>;
  problems: { kind: string; at?: number; missing?: number; max?: number }[];
  length: number;
  curves: {
    at: number; r: number; r2: number; ls: number; lm: number; ls2: number; delta: number; dir: number; t: number; t2: number; external: number;
    ts: number; sc: number; m1: number; m2: number; cs: number; st: number;
  }[];
  /** `curves` sırasıyla iki dairenin deveri, % */
  rates: [number, number][];
  pvis: { s: number; z: number; l: number }[];
  issues: { s0: number; s1: number; severity: "info" | "warning" | "error"; rule: string; values: (number | null)[]; reference: string }[];
  /** çiğnenmeyen ana koşullar (`pegax_calc::check::Passed`) */
  passed: { rule: string; values: number[] }[];
  cut: number;
  fill: number;
  strip: number;
  balance: number;
  sections: number;
  open: number;
  missing: number;
  /** geçiş görüşü olan yerlerin yüzdesi; bölünmüş yolda null */
  passing: number | null;
  cross: { s: number; cut: number; fill: number; strip: number; ends: ("cut" | "fill" | "open")[] } | null;
  /** üstyapı metrajı, `layers` sırasıyla; `rest` tabakaların yanında kalan dolgu */
  pavement: { layers: { area: number; volume: number; mass: number | null }[]; rest: number };
  /** `laneChanges` sırasıyla, yazılmamış kamanın boyu */
  tapers: number[];
}
/** `pegax_terrain::Tool` */
export type EditTool = "flip" | "removeVertex" | "setZ" | "removeTriangle" | "addPoint" | "movePoint" | "addTriangle" | "raise" | "trim";
/** `pegax_terrain::SourceEdit` */
export interface Edit { source: Source; tool: EditTool; x: number; y: number; z: number | null; to?: P2[]; /** otomatik düzeltmeden */ auto?: boolean }
/** `pegax_terrain::Pick`: aracın bulduğu köşe, kenar ya da üçgen */
export interface Pick { x: number; y: number; z: number; shape: [number, number][] }
/** `pegax_terrain::Report` */
export interface TerrainReport {
  surface: { triangles: number; vertices: number; area: number; zMin: number; zMax: number; slopeAreas: number[]; /** düz, sonra kuzeyden saat yönünde */ aspectAreas: number[]; slopeColors: number[]; aspectColors: number[]; duplicates: number; failedBreaklines: number } | null;
  quality: { longEdge: number; thin: number; spikes: number; steep: number; flat: number } | null;
  volume: { cut: number; fill: number; cutArea: number; fillArea: number; area: number; cell: number } | null;
  contours: number;
  interval: number;
  tooManyContours: boolean;
  overlayChanged: boolean;
  skippedEdits: number[];
  sectionsChanged: boolean;
  crossArea: { cut: number; fill: number } | null;
  road: RoadReport | null;
  /** bütün yollar, kimlik sırasıyla */
  roads: RoadLine[];
  roadChanged: boolean;
  surfaces: { id: number; info: { triangles: number; vertices: number; area: number } | null; cycle: boolean; skipped: number[] }[];
  /** kot boyamasının bantları */
  bands: { from: number; to: number; color: number; area: number }[];
}
/** `pegax_terrain::RoadLine` */
export interface RoadLine { id: number; name: string; length: number; cut: number; fill: number; balance: number; errors: number; warnings: number; problems: { kind: string; at?: number }[]; cycle: boolean; grade: number; radius: number | null }
/** `pegax_terrain::Problem` */
export interface SurfaceProblem { kind: "long" | "thin" | "spike" | "steep" | "flat" | "doubt"; x: number; y: number; z: number; expected?: number; times?: number; place?: "inside" | "edge" | "breakline" }
export interface Repair { long: number; trim: boolean; spikes: boolean; flat: boolean; ridge: boolean; thin: boolean; angle: number }
export type SurfaceCount = Record<"triangles" | "vertices" | "area" | "long" | "thin" | "spikes" | "steep" | "flat", number>;
export interface Proposal { edits: Omit<Edit, "source">[]; before: SurfaceCount; after: SurfaceCount; cut: number; fill: number; long: number; gone: [P2, P2, P2][] }
export interface Compared { count: number; outside: number; mean: number; rms: number; max: number; rows: [id: number, name: string, x: number, y: number, z: number, diff: number][] }
export const terrainChoices = () => invoke<Choice[]>("terrain_choices");
/** null: hesap yarıda bırakıldı (`terrainInterrupt` ya da çizim değişti). */
export const terrainUpdate = (settings: TerrainSettings) => invoke<TerrainReport | null>("terrain_update", { settings });
export const terrainInterrupt = () => invoke<void>("terrain_interrupt");
export const terrainOverlay = async (): Promise<Drawing> => decode(await invoke<ArrayBuffer>("terrain_overlay"));
/** Üç boyutlu görünüm: `visible` katmanlar araziye serilir, `utility` verilirse borular eklenir. Yüzey yoksa null. */
/** Üç boyutlu görünümde yükseltilen yapılar: kapalı çizgilerin katmanı, yazılmamış yükseklik ve kat yüksekliği (m). */
export interface Buildings { layer: string; height: number; floor: number }
export interface SceneQuery { visible: readonly boolean[] | null; objects: boolean; utility: UtilitySettings | null; buildings: Buildings | null; difference: boolean }
export const solidScene = async (query: SceneQuery) => decodeScene(await invoke<ArrayBuffer>("scene", { query }));
/** Kurulmuş zeminin verilen yerlerdeki kotu; dışında null. */
export const terrainHeights = (points: P2[]) => invoke<(number | null)[]>("terrain_heights", { points });
export const terrainAt = (x: number, y: number) => invoke<{ z: number; slope: number | null; aspect: number | null } | null>("terrain_at", { x, y });

export const terrainPick = (tool: EditTool, x: number, y: number, max: number) => invoke<Pick | null>("terrain_pick", { tool, x, y, max });

/** Kesit: yatay uzaklığa karşı kot. Yüzey dışında NaN; `reference` karşılaştırma yoksa boş. */
export interface Section { d: Float64Array; z: Float64Array; reference: Float64Array; breaks: Float64Array; /** `reference`'ın uzaklıkları; yoksa `d` */ referenceD?: Float64Array }
/** Boy ve en kesit (`pegax_terrain::section::encode`); olmayan null. */
export async function terrainSections(): Promise<[along: Section | null, across: Section | null]> {
  const v = new Float64Array(await invoke<ArrayBuffer>("terrain_sections"));
  let at = 0;
  const take = (n: number) => v.subarray(at, (at += n));
  const read = () => {
    const [n, compared, breaks] = take(3);
    const s = { d: take(n), z: take(n), reference: take(n * compared), breaks: take(breaks) };
    return n ? s : null;
  };
  return [read(), read()];
}

type Saved = { written: number; dropped: number; outlined: number };
/** Kübaj satırı: istasyon, zemin, kırmızı kot, kazı ve dolgu alanı, kazı ve dolgu hacmi, kütle, sıyırma alanı ve hacmi. */
const ROW = 10;
export type RoadRow = [s: number, ground: number, z: number, cut: number, fill: number, cutVolume: number, fillVolume: number, mass: number, strip: number, stripVolume: number];
export interface Road {
  axis: [number, number][];
  /** sol ve sağ kenar */
  edges: [number, number][][];
  /** şev uçları; açık yerlerde bölünmüş */
  toes: [number, number][][];
  /** palyelerin iç ve dış kenarları */
  benches: [number, number][][];
  profile: Section;
  rows: RoadRow[];
  mass: Section;
  /** duruşta görülen mesafe: `z` ileri, `reference` geri gidişte */
  sight: Section;
  /** iki yönde gerekenin büyüğü; uzaklıkları `sight.d` */
  sightNeeded: Float64Array;
  cross: Section | null;
  /** en kesitin sıyrılmış zemini; sıyırma yoksa null */
  stripped: { d: Float64Array; z: Float64Array } | null;
  /** `axis` noktalarının istasyonu */
  stations: Float64Array;
  /** dever diyagramı: istasyon, sol ve sağ yanın dışarı doğru eğimi (ondalık) */
  bank: [number, number, number][];
  /** kübaj satırlarında sol ve sağ platform kenarı, şev ucu; `kind`: 1 kazı, −1 dolgu, 0 açık */
  slopes: { edge: P2; toe: P2; kind: number }[][];
}
/** Yol (`pegax_terrain::road::encode`); yoksa null. */
export async function terrainRoad(): Promise<Road | null> {
  const v = new Float64Array(await invoke<ArrayBuffer>("terrain_road"));
  let at = 0;
  const next = () => {
    const n = v[at++];
    return v.subarray(at, (at += n));
  };
  const none = new Float64Array(0);
  const pairs = (a: Float64Array) => Array.from({ length: a.length / 2 }, (_, i): [number, number] => [a[2 * i], a[2 * i + 1]]);
  const [axis, left, right, toeL, toeR] = [next(), next(), next(), next(), next()].map(pairs);
  const [d, z, reference, table, ground, design, benches, seen, stripped, stations, bank, slopes] = Array.from({ length: 12 }, next);
  if (!axis.length) return null;
  /** NaN'da bölünen çizgiler */
  const split = (line: [number, number][]) => {
    const parts: [number, number][][] = [];
    let part: [number, number][] = [];
    for (const p of line) {
      if (p[0] === p[0]) part.push(p);
      else if (part.length) (parts.push(part), (part = []));
    }
    if (part.length) parts.push(part);
    return parts;
  };
  const rows = Array.from({ length: table.length / ROW }, (_, i) => Array.from(table.subarray(ROW * i, ROW * (i + 1))) as RoadRow);
  const column = (a: Float64Array, k: number, n = 2) => Float64Array.from({ length: a.length / n }, (_, i) => a[n * i + k]);
  const [s, ahead, back, needAhead, needBack] = [0, 1, 2, 3, 4].map((k) => column(seen, k, 5));
  return {
    stations,
    bank: Array.from({ length: bank.length / 3 }, (_, i): [number, number, number] => [bank[3 * i], bank[3 * i + 1], bank[3 * i + 2]]),
    slopes: Array.from({ length: slopes.length / 10 }, (_, i) => [0, 1].map((k) => {
      const p = (n: number): P2 => [slopes[10 * i + 4 * k + n], slopes[10 * i + 4 * k + n + 1]];
      return { edge: p(0), toe: p(2), kind: slopes[10 * i + 8 + k] };
    })),
    axis, edges: [left, right], toes: [toeL, toeR].flatMap(split), benches: split(pairs(benches)), rows,
    profile: { d, z, reference, breaks: none },
    mass: { d: Float64Array.from(rows, (r) => r[0]), z: Float64Array.from(rows, (r) => r[7]), reference: none, breaks: none },
    sight: { d: s, z: ahead, reference: back, breaks: none },
    sightNeeded: needAhead.map((v, i) => Math.max(v, needBack[i])),
    stripped: stripped.length ? { d: column(stripped, 0), z: column(stripped, 1) } : null,
    cross: design.length ? { d: column(ground, 0), z: column(ground, 1), referenceD: column(design, 0), reference: column(design, 1), breaks: none } : null,
  };
}

/** Yolun kesintisiz `s` istasyonundaki en kesit (`pegax_terrain::road::encode_cross`); yol yoksa null. */
export async function terrainCross(s: number): Promise<{ cross: Section; stripped: { d: Float64Array; z: Float64Array } | null } | null> {
  const v = new Float64Array(await invoke<ArrayBuffer>("terrain_cross", { s }));
  let at = 0;
  const [ground, design, stripped] = [0, 1, 2].map(() => {
    const n = v[at++];
    const pairs = v.subarray(at, (at += n));
    return [0, 1].map((k) => pairs.filter((_, i) => i % 2 === k));
  });
  if (!design[0].length) return null;
  return { cross: { d: ground[0], z: ground[1], referenceD: design[0], reference: design[1], breaks: new Float64Array(0) }, stripped: stripped[0].length ? { d: stripped[0], z: stripped[1] } : null };
}

/** `pegax_project::Task` */
const task = <T>(module: string, rest: object) => invoke<T>("task", { task: { module, ...rest } });
/** `pegax_project::surface::Job`; `id` null: zemin */
export const surfaceJob = <T>(job: { do: "take" | "members" | "problems" | "outline" | "propose" | "compare" | "water" | "rings" | "lines" | "grade" | "contours" | "legend" | "simplify" } & Record<string, unknown>) => task<T>("surface", { job });
/** Seçilenlerden kurulacak yüzey: alınanlar, alınmayanlar ve sonucu. */
export interface Taken {
  points: number; lines: number; faces: number; /** kotsuz nesne, uymayan tür */ flat: number; unfit: number; zeros: number; zeroIds: number[]; /** 0 kotlular ötekilerden belirgin uzak */ doubtful: boolean; zero: boolean;
  suggested: number; edge: number; vertices: number; triangles: number; /** sınırın sildiği üçgen; üçgensiz kalan nokta */ removed: number; lonely: number; /** yüzeyin içinde kalan alınmamış noktalar */ left: number[]; edges: [P2, P2][];
}
/** `pegax_project::points::Job` */
export const pointJob = <T>(job: { do: "list" | "preview" | "apply" | "set" | "make" | "find" | "original" } & Record<string, unknown>) => task<T>("points", { job });
/** `pegax_project::tags::Job` */
export const tagJob = <T>(job: { do: "seen" | "write" } & Record<string, unknown>) => task<T>("tags", { job });
/** `pegax_project::road::Job` */
export const roadJob = <T>(job: { do: string } & Record<string, unknown>) => task<T>("road", { job });
/** `pegax_calc::dig` */
export type DigKind = "foundation" | "platform" | "trench" | "line";
/** `width` 0: şev; değilse palye, `grade` %, artı içe */
export interface SlopeRow { slope: number; height: number; width: number; grade: number }
export interface SlopeShape { slope: number; benchHeight: number; benchWidth: number; benchGrade: number; rows: SlopeRow[] }
export interface DigEdge { edge: number; slope: number | null; benchHeight: number | null; benchWidth: number | null; shored: boolean; vertical: boolean }
export interface DigArea {
  name: string; kind: DigKind; ring: P2[]; level: number | null; fall: number; drain: number; lean: number; gap: number; path: [number, number, number | null][]; width: number; slope: number; fillSlope: number; benchHeight: number; benchWidth: number;
  rules: SlopeRule[]; edges: DigEdge[]; steps: { ring: P2[]; level: number | null }[]; ramps: { edge: number; at: number; width: number; grade: number; turn: number }[];
  /** köşe kotları; boş köşe komşuları arasında doğrusaldır */
  levels: (number | null)[]; /** hattın sola ve sağa genişliği */ widths: P2 | null; cutShape: SlopeShape | null; fillShape: SlopeShape | null; /** hattın sağ yanı ayrıysa */ right: { cut: SlopeShape | null; fill: SlopeShape | null };
}
export interface RoadBench { road: number | null; from: number | null; to: number | null; width: number | null; depth: number | null; cut: number; fill: number }
export interface DigStage { name: string; backfill: boolean; areas: DigArea[]; roads: RoadBench[] }
export interface DigSettings { stages: DigStage[]; parcel: Area; soils: Soil[]; strata: Stratum[]; surface: number | null; section: [P2, P2] | null; interval: number; layer: string; prefix: string; measured: number | null; applied: number | null }
export interface DigPart {
  cut: number; fill: number; baseArea: number; topArea: number; /** kazı ve dolgu şevlerinin plan alanı */ slopes: P2; depth: P2; base: P2[]; mouth: P2[][]; hatch: [P2, P2][]; hatchFill: [P2, P2][]; shored: [edge: number, length: number, area: number][]; steep: [edge: number, depth: number][];
  over: { edge: number; distance: number; ends: [P2, P2]; from: number | null }[]; clipped: boolean;
}
export interface DigResult {
  stages: { cut: number; fill: number; common: number; soils: number[]; structure: number; parts: DigPart[] }[]; view: [number, number, number, number]; cell: number;
  section: { ends: [P2, P2]; rows: (number | null)[][] };
}
export interface DigFound { prefix: string; prefixes: [string, number][]; repeated: number; areas: { id: number; name: string; area: number; ring: P2[]; level: number | null; levels: number[] }[] }
export interface Interim { cutDone: number; cutLeft: number; cutOver: number; fillDone: number; fillLeft: number; fillOver: number; area: number; unknown: number }
/** `pegax_project::dig::Job` */
export const digJob = <T>(job: { do: string } & Record<string, unknown>) => task<T>("dig", { job });
/** `pegax_project::package::Package`: proje şablonu ve standart paketi; içeriğini Rust yorumlar. */
export interface Package { name: string; version: number; description: string; crs?: number; units?: Units; section?: Template; blocks?: { name: string }[]; standard?: { layers: unknown[] }; queries?: unknown[]; sheets?: unknown[] }
export interface PackageRow { group: "ready" | TemplateGroup; package: Package }
/** `pegax_project::package::Applied` */
export type Applied = Record<"layers" | "styles" | "blocks" | "queries" | "sheets" | "settings", number>;
export const packageJob = <T>(job:
  | { do: "extract"; name: string; modules: Modules } | { do: "apply"; package: Package; modules: Modules; replace?: boolean; attempt?: boolean }
  | { do: "list"; folder: string } | { do: "store"; folder: string; group: TemplateGroup; package: Package; was: [TemplateGroup, string] | null } | { do: "remove"; folder: string; group: TemplateGroup; name: string }
  | { do: "write"; path: string; package: Package } | { do: "read"; path: string }) => task<T>("package", { job });
export const packageFolder = async () => join(await appLocalDataDir(), "paketler");
const packageFiles = () => [{ name: t("packageFiles"), extensions: ["pegaxsablon"] }];
export const pickPackage = () => open({ title: t("packageRead"), multiple: false, filters: packageFiles() });
export const pickPackagePath = (name: string) => save({ defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "-")}.pegaxsablon`, filters: packageFiles() });

/** `pegax_project::compare` */
export interface DiffRow { what: "added" | "removed" | "changed"; kind: string; layer: string; id: number | null; old: number | null; how: string[]; box: [number, number, number, number]; shift: number | null; area: P2 | null; text: [string, string] | null; layers: [string, string] | null }
export interface DiffSum { name: string; count: P2; length: P2; area: P2 }
export interface Difference { counts: [number, number, number]; same: number; rows: DiffRow[]; layers: DiffSum[]; total: DiffSum; ground: { cut: number; fill: number; area: number } | null; figures: { name: string; value: [number | null, number | null] }[] }
export const compareWith = (path: string, state: WorkState, tolerance: number) => task<Difference>("compare", { job: { do: "compare", path, state, tolerance } });
export const compareClear = () => task<null>("compare", { job: { do: "clear" } });
export const comparisonView = async (): Promise<Drawing> => decode(await invoke<ArrayBuffer>("comparison"));
export const pickOlder = () => open({ title: t("comparePick"), multiple: false, filters: [{ name: t("openFiles"), extensions: [...DRAWINGS, PROJECT] }] });
/** Dosya denetiminin sonucu; `damage` yoksa dosya sağlamdır. */
export interface FileCheck { objects: number; layers: number; blocks: number; damage: { objects: number; suspect: number; scanned: boolean; missing: number } | null }
export const checkFile = (path: string) => task<FileCheck>("check", { path });
export const pickCheck = () => open({ title: t("checkPick"), multiple: false, filters: [{ name: t("drawingFiles"), extensions: ["dwg", "ncz", "dxf"] }] });

/** Çıktıyı sistemin görüntüleyicisinde açar. */
export const showOutput = (path: string) => invoke<void>("show_output", { path });

export type Paper = "A0" | "A1" | "A2" | "A3" | "A4";
/** `pegax_plot::Settings` */
export interface PlotSettings {
  paper: Paper; landscape: boolean;
  /** 1/ölçek */
  scale: number; profileScale: number; profileHeight: number; crossScale: number;
  split: "one" | "grid" | "strip";
  /** tek paftanın ortası; null: çizimin ortası */
  center: P2 | null;
  grid: boolean; pointLabels: boolean; black: boolean; terrain: boolean; key: boolean;
  /** çizimde kalınlığı yazılmamış çizgi, mm */
  lineWidth: number;
  project: string; title: string; owner: string; drawn: string; checked: string; approved: string; date: string;
  /** en kesit şablonu, bütünüyle */
  template?: Template | null;
  /** paftada kapalı katmanlar; yoksa penceredeki görünürlük geçerlidir */
  hidden?: string[] | null;
}
/** `pegax_plot::template` */
export interface TemplateBand {
  title: string; value: string; format: string; feet: boolean;
  /** yazı ve satır yüksekliği, mm */
  text: number; height: number;
  vertical: boolean; layer: string; breaks: boolean; toes: boolean; ground: boolean; every: number | null;
}
export interface Template {
  name: string; kind: "road" | "sewer"; version: number; paper: Paper; landscape: boolean; scale: number; title: string; note: string; boxes: string[];
  ground: boolean; design: boolean; hatch: boolean; slopes: boolean; bands: TemplateBand[];
  block?: { size: P2; lines: P2[][]; texts: [P2, string, number, number][] } | null;
  feet: boolean; decimal: string;
}
export type TemplateMark =
  | { kind: "line"; points: P2[]; width: number; color: number; dash: number[]; layer: string }
  | { kind: "area"; points: P2[]; color: number; layer: string }
  | { kind: "text"; at: P2; text: string; h: number; rot: number; align: P2; color: number; layer: string };
export type TemplatePreview = {
  count: number; /** çizimde kesit yok, örnek gösteriliyor */ sample: boolean; name: string; size: P2; marks: TemplateMark[]; bands: [number, number, number, number][];
  /** yazı tipinde büyük harf / em */
  cap: number; layout: { pages: number; columns: number; rows: number; first: number; large: number };
};
export type TemplateGroup = "company" | "client";
export type TemplateJob =
  | { do: "preview"; template: Template; settings: PlotSettings; words: Record<string, string>; at: number; utility: UtilitySettings | null }
  | { do: "list"; folder: string } | { do: "store"; folder: string; group: TemplateGroup; template: Template; was: [TemplateGroup, string] | null } | { do: "remove"; folder: string; group: TemplateGroup; name: string }
  | { do: "write"; path: string; template: Template } | { do: "read"; path: string } | { do: "extract"; path: string } | { do: "title"; path: string; unit: number };
export const templateJob = <T>(job: TemplateJob) => task<T>("template", { job });
export const templateFolder = async () => join(await appLocalDataDir(), "sablonlar");
const TEMPLATE = "pegaxkesit";
const templateFiles = () => [{ name: t("tplFiles"), extensions: [TEMPLATE] }];
export const pickTemplate = () => open({ title: t("tplRead"), multiple: false, filters: templateFiles() });
export const pickTemplatePath = (name: string) => save({ defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "-")}.${TEMPLATE}`, filters: templateFiles() });
/** Örnek pafta ya da antet. */
export const pickFrom = (title: string) => open({ title, multiple: false, filters: [{ name: t("drawingFiles"), extensions: ["dwg", "dxf", "ncz"] }] });
/** Onay penceresi; başlığı işin adıdır. */
export const confirmAct = (title: string, text: string) => confirm(text, { title: title.replace(/…$/, ""), kind: "warning", okLabel: t("tplYes"), cancelLabel: t("unsavedKeep") });
export const confirmRemove = (text: string) => confirm(text, { title: t("template"), kind: "warning", okLabel: t("tplYes"), cancelLabel: t("unsavedKeep") });
export type PlotJob = { view: "plan" | "profile" | "cross"; settings: PlotSettings; words: Record<string, string>; visible: readonly boolean[]; /** kanal kesiti şablonu için */ utility?: UtilitySettings; /** plan paftalarının arka plan haritaları: JPEG, base64 */ maps?: { image: string; credit: string }[] };
/** `pegax_project::Output` */
export type PlotOutput = { pages: number; sheets: { name: string; corners: P2[] }[]; fit: number | null; large: number };
/** `path` yoksa yalnız paftaların yeri ve sayısı. */
export const plot = (job: PlotJob, path: string | null = null) => task<PlotOutput>("plot", { job, path });
/** Rapor ya da liste; `kinds`: ilki önerilen uzantı. */
export const pickOutput = (path: string, suffix: string, kinds: readonly string[]) =>
  save({ defaultPath: `${(path || t("untitled")).replace(/\.[^.\\/]*$/, "")}-${suffix}.${kinds[0]}`, filters: kinds.map((k) => ({ name: k.toUpperCase(), extensions: [k] })) });
/** Yalnız TXT ve CSV. */
export const writeText = (path: string, text: string) => task<null>("write", { path, text });

/** `pegax_survey::points::Column` */
export type Column = "skip" | "name" | "east" | "north" | "z" | "code" | "lat" | "lon" | "height" | "note" | "source";
export type PointFormat = { separator: "tab" | "semicolon" | "comma" | "space"; columns: Column[]; skip: number; decimals: number; decimal?: "point" | "comma"; /** yoksa tahmin */ encoding?: "utf8" | "windows1254" | null };
/** `pegax_survey::Settings` */
export interface SurveySettings {
  /** ölçü defterinin metni (`pegax_survey::book`) */
  book: string; angle: "gon" | "degree";
  /** cc; mm; ppm; mm */
  direction: number; distance: number; distancePpm: number; centering: number; refraction: number;
  /** ppm */
  scale: number;
  route: string; back: string; ahead: string; format?: PointFormat; geoid: boolean; average: boolean; pairs: string; affine: boolean; layer: string;
}
/** Okunamayan satır ve yanlış hücresi. */
export interface PointFault { line: number; column: Column; text: string }
export type SurveyPreview = { format: PointFormat; rows: string[][]; count: number; bad: number[]; faults: PointFault[]; /** Y ile X yer değiştirmiş görünüyor */ swapped: boolean; encoding: "utf8" | "windows1254"; repeats: { name: string; count: number; spread: number; dz: number }[]; book?: [string, SurveySettings["angle"]] };
type Quality = { s0: number; dof: number; limit: number | null };
/** `pegax_survey::Solution` */
export interface SurveySolution {
  points: { name: string; kind: "known" | "adjusted" | "detail"; at: P2; z: number | null; code: string; s: P2 | null; ellipse: [number, number, number] | null; sz: number | null }[];
  residuals: { kind: "direction" | "distance" | "height"; from: string; to: string; value: number; v: number; r: number; tau: number | null; out: boolean }[];
  plan: Quality | null; height: Quality | null;
  checks: { station: string; turn: number | null; collimation: number | null; index: number | null; spread: number; worst: string }[];
  missing: string[]; bad: number[];
}
type Close = { value: number; limit: number; ok: boolean };
export interface Traverse {
  legs: { name: string; angle: number | null; azimuth: number | null; length: number | null; difference: number | null; at: P2; z: number | null }[];
  length: number; angle: Close | null; across: Close | null; along: Close | null; height: Close | null;
}
export type SurveyFit = { fit: { scale: P2; turn: number; residuals: P2[]; s0: number | null; /** dışlanması önerilen nokta */ suspect: number | null } | null; names: string[]; bad: number[] };
/** `missing`: geoidi bilinmeyen ya da dönüştürülemeyen */
export type SurveyDrawn = { added: number; replaced: number; missing: number; /** çakışan numarası yüzünden alınmayan ve yeni numara alan */ skipped?: number; renamed?: number };
/** İçe aktarmadan önceki denetim; `from` listedeki, `at` çizimin sistemindeki değer. */
export interface PointCheck {
  utf8: boolean; format: PointFormat; count: number; bad: number[]; missing: number; geographic: boolean; ellipsoidal: boolean; outside: number;
  repeats: SurveyPreview["repeats"]; levels: { index: number; name: string; at: P2; dz: number }[];
  rows: { index: number; name: string; from: P2; h: number | null; at: P2; z: number | null; code: string; state: "good" | "repeat" | "level" | "outside" }[];
  points: P2[]; faults: PointFault[]; swapped: boolean; encoding: "utf8" | "windows1254"; /** projede zaten kullanılan numara */ taken: number;
}
type SurveyJob =
  | { do: "read"; path: string; format: PointFormat | null }
  | { do: "import"; path: string; format: PointFormat | null; crs: number; geoid: boolean; average: boolean; layer: string; source?: number | null; merge?: string[]; skip?: number[]; clash?: "skip" | "replace" | "renumber"; group?: string | null; shifts?: readonly number[] }
  | { do: "name"; name: string }
  | { do: "check"; path: string; format: PointFormat | null; source: number | null; crs: number; geoid: boolean; shifts?: readonly number[] }
  | { do: "export"; path: string; format: PointFormat; crs: number; visible: readonly boolean[]; scope?: ExportScope; to?: number | null; shifts?: readonly number[]; head?: string[] }
  | { do: "known" | "apply"; settings: SurveySettings; visible: readonly boolean[] }
  | { do: "solve" | "traverse" | "fit"; settings: SurveySettings }
  | { do: "draw"; settings: SurveySettings; layer: string; route: boolean }
  | { do: "scale"; settings: SurveySettings; crs: number };
/** `pegax_project::survey::Job` */
export const survey = <T>(job: SurveyJob) => task<T>("survey", { job });
/** `pegax_project::measure`: ölçme ve koordinat araçları */
export interface AreaPart { /** x, y, kabarıklık */ ring?: [number, number, number][]; ids?: number[]; /** çıkarılır */ minus?: boolean }
export type NamedPoint = [name: string, a: number, b: number, z: number | null];
export interface Converted { name: string; at: P2; z: number | null; /** izdüşüm ölçeği; ppm */ scale: number | null; ground: number | null; inside: boolean }
export interface ShiftSet { code: number; name: string; area: string; /** m; bilinmiyorsa null */ accuracy: number | null; seven: boolean; t: number[]; r: number[]; ds: number; frame: boolean; chosen: boolean }
export interface Leg { flat: number; slope: number | null; de: number; dn: number; dz: number | null; azimuth: number; /** % */ grade: number | null }
export interface StakeRow { name: string; code: string; at: P2; z: number | null; azimuth: number; distance: number; /** bakılan noktadan */ angle: number | null }
type MeasureJob =
  | { do: "path"; points: [number, number, number | null][] }
  | { do: "area"; parts: AreaPart[]; crs: number }
  | { do: "at"; at: P2; crs: number; visible: readonly boolean[] }
  | { do: "around"; at: P2; reach: number; visible: readonly boolean[] }
  | { do: "list"; ids: number[]; limit: number }
  | { do: "inverse"; from: string; to: string }
  | { do: "stakeout"; station: string; back: string | null; ids: number[]; visible: readonly boolean[] }
  | { do: "convert"; points: NamedPoint[]; from: number; to: number; shifts: readonly number[]; geoid: number }
  | { do: "shifts"; crs: number }
  | { do: "move"; from: number; to: number; shifts: readonly number[] };
export const measureJob = <T>(job: MeasureJob) => task<T>("measure", { job });
/** `pegax_project::exchange` */
export type ExportScope = { kind: "all" } | { kind: "ids"; ids: number[] } | { kind: "set"; name: string } | { kind: "fence"; fence: FenceShape; mode: FenceMode };
export interface Peeked { points: number; lines: number; areas: number; others: number; skipped: number; epsg: number | null; geographic: boolean; /** nokta listesi */ list: boolean }
type ExchangeJob =
  | { do: "peek"; path: string }
  | { do: "import"; path: string; source: number | null; crs: number; shifts: readonly number[] }
  | { do: "export"; path: string; scope: ExportScope; visible: readonly boolean[]; crs: number; to: number | null; title: string; area: string; shifts: readonly number[] }
  | { do: "table"; path: string; title: string; head: string[]; rows: (string | number | null)[][]; decimals: number; comma: boolean };
export const exchange = <T>(job: ExchangeJob) => task<T>("exchange", { job });
/** `pegax_project::CadastreSettings` */
export interface CadastreSettings {
  parcels: string;
  names: string;
  network: boolean;
  /** tapu yüzölçümleri, `parsel alan [terk=m²] [muaf]` */
  titles: string;
  accuracy: number;
  zone: string;
  margin: number;
  public: string[];
  site: string;
  plots: string;
  plotNames: string;
  limit: number;
  lots: string;
}
export type ParcelList = { /** komşular arasındaki boşluk ve bindirme */ flaws: { gap: boolean; area: number; at: P2; names: string[]; rings: P2[][] }[]; rows: { name: string; named: boolean; area: number; /** çevre */ round: number; title: number | null; range: P2; ok: boolean | null; at: P2 }[]; count: number; area: number; bad: number[]; unknown: string[] };
export type ParcelSplit = { name: string; area: number; line: [P2, P2]; rows: { name: string; area: number; parts: number; at: P2; rings: P2[][] }[] };
export type ParcelMerge = { name: string; area: number; sum: number; ready: boolean; rows: { name: string; area: number; at: P2 }[]; rings: P2[][] };
export type ParcelTaking = { rows: { name: string; area: number; title: number | null; taken: number; left: number; pieces: number; at: P2; rings: P2[][] }[]; zone: number; /** şev ucu bulunamayan kesit */ open: number; bad: number[] };
export interface Arrangement {
  site: number; registered: number; computed: number; public: number; free: number; plotted: number; need: number; rate: number; wanted: number; missing: number; surplus: number; gap: number;
  parcels: { name: string; area: number; computed: number; ceded: number; exempt: boolean; public: number; cut: number; taken: number; left: number; at: P2 }[];
  plots: { name: string; area: number; at: P2 }[];
  /** kadastro parselinin ve imar parselinin sırası, 0,01 m² */
  lots: [number, number, number][];
  bad: number[]; badLots: number[];
}
export type SplitWay = "parallel" | "across" | "point";
export type SplitBy = "count" | "areas" | "widths";
type CadastreJob =
  | { do: "list"; settings: CadastreSettings }
  | { do: "split"; settings: CadastreSettings; at: P2; near: number; way: SplitWay; by: SplitBy; sizes: number[]; draw: boolean }
  | { do: "merge"; settings: CadastreSettings; at: P2[]; draw: boolean }
  | { do: "taking" | "arrange"; settings: CadastreSettings; draw: string | null };
/** `pegax_project::cadastre::Job` */
export const cadastre = <T>(job: CadastreJob) => task<T>("cadastre", { job });
/** `pegax_project::UtilitySettings` */
export type UtilityNet = "sewer" | "storm" | "water";
export type UtilityNodeEdit = { at: P2; ground: number | null; /** L/s */ load: number | null; outlet: boolean; /** deponun su kotu */ head: number | null; /** çıkan borunun akar kotu */ invert?: number | null };
export type UtilityPipeEdit = { at: P2; /** mm */ d: number | null; /** ‰ */ slope: number | null; /** L/s, m */ pump: P2 | null; reverse: boolean };
/** Altından geçilecek mevcut hat: dış çapı (mm) ve örtüsü. */
export type Crossing = { layer: string; d: number; cover: number };
export interface GravitySettings {
  layer: string; names: string; spacing: number; sizes: string; fill: number; speed: P2; cover: number; depth: number; n: number; slopes: P2 | null;
  population: number; perHead: number; industry: number; area: number;
  rain: string; entry: number; runoff: number; basins: string;
  /** L/s · 100 m */
  along: number;
  side: number; bed: number; width: number; sand: number; rock: number; shore: number; paving: number;
  /** dış çap / iç çap; bacada düşü; kesişen hatla açıklık */
  outer: number; drop: number; crossings: Crossing[]; clear: number;
  /** mukayesenin dayandığı keşif metrajı */
  agreed: Record<string, number> | null;
  nodes: UtilityNodeEdit[]; pipes: UtilityPipeEdit[];
}
export interface WaterSettings {
  layer: string; names: string; sizes: string; darcy: boolean; rough: number; population: number; perHead: number; peak: number; pressure: P2; speed: number; cover: number;
  side: number; bed: number; nodes: UtilityNodeEdit[]; pipes: UtilityPipeEdit[];
}
export interface UtilitySettings { sewer: GravitySettings; storm: GravitySettings; water: WaterSettings }
export interface UtilityNode {
  name: string; at: P2; ground: number | null; load: number;
  /** çizimde sürüklenebilir */
  loose: boolean;
  invert?: number; depth?: number; outlet?: boolean;
  head?: number; pressure?: number; demand?: number; tank?: boolean; flag?: "low" | "high" | null;
}
export interface UtilityMeet { /** `crossings` içindeki sırası */ of: number; at: P2; s: number; top: number; bottom: number; gap: number }
export interface UtilityBill { lengths: P2[]; cut: number; bore: number; soil: number; rock: number; sand: number; fill: number; shore: number; paving: number; manholes?: number; deep?: number }
export interface UtilityPipe {
  ends: P2; at: P2; line: P2[]; length: number;
  /** akış yönünde düğüm sıraları */
  from?: number; to?: number;
  d?: number; q?: number; v?: number; flags?: string[];
  slope?: number; up?: number; down?: number; fill?: number; qFull?: number; vFull?: number; time?: number; /** en az örtü, m */ cover?: number; crossings?: UtilityMeet[];
  loss?: number; unit?: number; pump?: boolean;
}
/** `solved` değilse yalnız yerler vardır: `missing` bacanın zemin kotu yok. */
export interface UtilityResult { solved: boolean; missing: number; /** çözülemediyse nedeni */ fault?: { code: string; detail: string } | null; nodes: UtilityNode[]; pipes: UtilityPipe[]; out?: number; source?: number[]; bill?: UtilityBill }
export interface UtilityProfile { nodes: { s: number; at: P2; name: string; ground: number; invert: number; /** elle verilen akar */ given: number | null }[]; crossings: UtilityMeet[]; pipes: { s: P2; up: number; down: number; d: number; slope: number; water: number }[]; ground: P2[]; length: number }
type UtilityJob = { net: UtilityNet; settings: UtilitySettings } & (
  | { do: "solve"; draw: string | null; shift?: [P2, P2] | null }
  | { do: "profile"; from: P2; draw: { at: P2; layer: string; vertical: number; words: [string, string, string, string] } | null; shift?: [P2, P2] | null }
  | { do: "around" }
  | { do: "move"; from: P2; to: P2 }
  | { do: "sheet"; from: P2; plot: PlotSettings; words: Record<string, string>; path: string }
  | { do: "export"; name: string; path: string }
);
/** `pegax_project::utility::Job` */
export const utility = <T>(job: UtilityJob) => task<T>("utility", { job });
/** `pegax_project::JunctionSettings`; `dir` doğudan saat yönünün tersine derece, sol ve sağ kavşaktan dışarı bakana göre */
export type JunctionKind = "plain" | "round" | "none";
export interface JunctionArmEdit { dir: number; left: number | null; right: number | null; radius: number | null; yields: boolean | null }
export interface JunctionEdit { at: P2; kind: JunctionKind; arms: JunctionArmEdit[]; outer: number | null }
export interface JunctionSettings {
  layer: string; half: number; radius: number; reach: number; outer: number; ring: number; apron: number; entry: number; exit: number; splitter: P2; leftHand: boolean;
  speed: number; gap: number; junctions: JunctionEdit[];
}
export interface Junction {
  name: string; at: P2; kind: JunctionKind; sight: P2[][];
  arms: { dir: number; left: number; right: number; radius: number; yields: boolean; length: number }[];
  /** çözülemeyen ya da düzenlenmeyen kavşakta yoktur */
  area?: number; islandArea?: number; kerbs?: P2[][]; islands?: P2[][]; layers?: { name: string; volume: number; mass: number | null }[]; speed?: number;
  problem?: { kind: "short" | "overlap" | "size" | "invalid"; arm?: number; need?: number; have?: number };
}
export interface JunctionResult { junctions: Junction[]; sight: number }
/** `pegax_project::junction::Job` */
export const junction = (job: { do: "solve"; settings: JunctionSettings; draw: string | null }) => task<JunctionResult>("junction", { job });
/** Nokta listesi ya da alet dosyası. */
export const pickSurvey = () => open({ title: t("surveyOpenTitle"), multiple: false, filters: [{ name: t("surveyFiles"), extensions: ["txt", "csv", "ncn", "xyz", "xlsx", "gsi", "sdr", "raw", "dat", "asc", "pnt", "nmea", "kml", "kmz", "geojson", "json", "shp", "dxf", "dwg", "ncz", "xml"] }, { name: t("allFiles"), extensions: ["*"] }] });

/** Çizimden alınan kapalı çizgi (`pegax_project::site`). */
export interface Area { name: string; ring: P2[] }
export interface ClosedShape extends Area { layer: string; area: number }
export interface VolumeSettings { reference: boolean; level: number | null; area: Area; step: number; section: number | null }
export interface Soil { name: string; to: number | null; swell: number }
export interface PitSettings {
  foundation: Area; parcel: Area; level: number | null; lean: number; gap: number; slope: number; berm: boolean; bermHeight: number; bermWidth: number; upper: number;
  borehole: string; soils: Soil[]; sections: [number | null, number | null]; interval: number;
}
export interface Platform { name: string; ring: P2[]; z: number | null; fall: number }
export interface GradingSettings {
  pads: Platform[]; parcel: Area; cut: number; fill: number; drain: number; gate: P2 | null; section: number | null; excavators: number; rate: number; hours: number;
  capacity: number; swell: number; fixed: number; speed: number; alternatives: { name: string; pads: Platform[] }[];
}
/** `data`: küçük uçlu f32, base64; satırlar güneyden */
export interface SiteRaster { origin: P2; cell: number; nx: number; ny: number; data: string }
export interface Levels { interval: number; lines: { z: number; points: P2[] }[] }
type Box = [number, number, number, number];
/** null: iki parça arasındaki boşluk */
export type Gapped = [number, number | null][];
export interface VolumeResult {
  ring: P2[]; area: number; level: number; surface: boolean; balanced: number; cut: number; fill: number; cutArea: number; fillArea: number; covered: number; zero: P2[][];
  check: { cut: number; fill: number; count: number }; section: { at: number; ends: [P2, P2]; ground: Gapped; design: Gapped; cut: number; fill: number };
  diff: SiteRaster; mesh: Box[]; points: number; angle: number;
}
/** uzaklık, zemin, tasarım */
export type Row = [number, number, number];
export interface PitResult {
  level: number; bottom: number; base: P2[]; volume: number; baseArea: number; topArea: number; depth: P2; soils: number[]; cell: number; bermLength: number;
  mouth: P2[][]; berms: P2[][]; hatch: [P2, P2][]; over: { edge: number; facing: number; distance: number; length: number }[]; clipped: boolean;
  sections: [{ ends: [P2, P2]; rows: Row[] }, { ends: [P2, P2]; rows: Row[] }]; at: P2; contours: Levels; view: Box;
}
export interface GradingResult {
  levels: number[]; cut: number; fill: number; cutArea: number; fillArea: number; pads: P2[]; areas: number[]; wall: { height: number; length: number; lines: P2[][] };
  outside: { area: number; height: number }; overlap: P2[]; clipped: boolean; cell: number;
  moves: { from: number | null; to: number | null; volume: number; length: number; line: [P2, P2] }[]; gate: P2; view: Box; at: number;
  work: { daily: number; days: number; trips: P2; average: number; cycle: number; trucks: number }; section: { ends: [P2, P2]; rows: Row[] };
  ground: SiteRaster; design: SiteRaster; old: Levels; new: Levels; stages: [number | null, number | null][];
}
type SiteDraw = { layer: string; lines: string[] } | null;
const site = <T>(job: object) => task<T>("site", { job });
export const siteShapes = () => site<{ shapes: ClosedShape[]; more: boolean }>({ do: "shapes" });
export const siteVolume = (settings: VolumeSettings, draw: SiteDraw = null) => site<VolumeResult>({ do: "volume", settings, draw });
export const sitePit = (settings: PitSettings, draw: SiteDraw = null) => site<PitResult>({ do: "pit", settings, draw });
export const siteGrading = (settings: GradingSettings, fast: boolean, draw: SiteDraw = null) => site<GradingResult>({ do: "grading", settings, fast, draw });
export const siteBalance = (settings: GradingSettings) => site<{ by: number }>({ do: "balance", settings });
export const siteSections = (settings: PitSettings, sheet: PlotSettings, words: Record<string, string>, path: string) =>
  site<{ pages: number; sections: number; large: number }>({ do: "sections", settings, sheet, words, path });
/** `pegax_plot::report::Report` */
/** `pegax_project::road::Job` */
export const roadContours = () => roadJob<{ view: [number, number, number, number]; contours: { interval: number; lines: { z: number; points: P2[] }[] } }>({ do: "contours" });
export const roadBalance = (pvi: number | null) => roadJob<{ by: number; pvis: { s: number; z: number; l: number | null }[] }>({ do: "balance", pvi });
export const roadStakes = (step: number) => roadJob<{ s: number; name: string; p: P2; z: number; azimuth: number; edges: [number, number, number][] }[]>({ do: "stakes", step });
export const roadDraw = () => roadJob<{ count: number }>({ do: "draw" });
export type ReportShape = { points: (readonly [number, number | null])[]; color?: number; fill?: number; width?: number; dashed?: boolean };
export type ReportBlock =
  | { kind: "heading" | "text"; text: string }
  | { kind: "rows"; rows: [string, string][] }
  | { kind: "table"; head: string[]; rows: string[][] }
  | { kind: "figure"; height: number; stretch: number; shapes: ReportShape[]; notes?: { at: P2; text: string }[] };
export const writeReport = (path: string, report: { title: string; subtitle: string; footer: string; blocks: ReportBlock[] }) => task<null>("report", { path, report });

export const pickPdfPath = (path: string, suffix: string) =>
  save({ defaultPath: `${(path || t("untitled")).replace(/\.[^.\\/]*$/, "")}-${suffix}.pdf`, filters: [{ name: "PDF", extensions: ["pdf"] }] });

export const terrainSave = (path: string, road = false) => invoke<Saved>("terrain_save", { path, road });
export const saveDrawing = (path: string) => invoke<Saved>("save_drawing", { path });

/** Uygulamanın alt köşesindeki ileti. */
export type Message = { kind: "error" | "done"; title: string; text: string };

export function savedMessage(name: string, { written, dropped, outlined }: Saved): Message {
  const text = [t("savedObjects", formatCount(written))];
  if (dropped) text.push(t("savedDropped", formatCount(dropped)));
  if (outlined) text.push(t("savedOutlined", formatCount(outlined)));
  return { kind: "done", title: t("saved", name), text: text.join(" ") };
}

const CODES = ["point_clash", "point_original", "point_many", "water_none", "closed_line", "line_level", "nothing_drawn", "road_apart", "road_shape", "road_no_zero", "road_no_fit", "road_no_radius", "road_problem", "road_no_edge", "road_no_level", "road_split_end", "road_split_spiral", "road_join_apart", "road_join_bent", "road_join_level", "road_none", "dig_invalid", "dig_shape", "dig_stratum", "dig_no_line", "dig_no_pad", "dig_measured", "dig_mesh", "exchange", "exchange_crs", "exchange_empty", "measure_open", "measure_name", "in_place", "io", "binary_dxf", "not_drawing", "dwg_version", "dwg_corrupt", "save_io", "too_large", "ncz_truncated", "not_landxml", "landxml_truncated", "landxml_corrupt", "too_many_layers", "project_corrupt", "project_newer", "plot_empty", "plot_many", "plot_height", "plot_road", "invalid", "show", "survey_known", "survey_singular", "survey_diverged", "survey_large", "survey_route", "survey_start", "survey_angle", "survey_distance", "survey_pairs", "survey_points", "survey_crs", "cad_layer", "cad_empty", "cad_nothing", "cad_too_much", "cad_unseen", "cad_holes", "cad_apart", "cad_road", "cad_outside", "cad_large", "cad_over", "util_sizes", "util_rain", "util_many", "util_ground", "util_no_tank", "util_unsupplied", "util_diverged", "jun_lines", "jun_none", "jun_many", "jun_empty", "site_no_ground", "site_ground", "site_shape", "site_open", "site_reference", "site_pad", "site_many", "standard_exists", "standard_file", "library_exists", "library_file", "ref_none", "ref_picture", "ref_system", "ref_pairs", "plot_busy", "plot_pixels", "plot_small", "package_file", "package_exists", "compare_drawing", "check_unreadable", "internal"];

/** Rust hatası {code, detail} olarak gelir. */
export function errorText(e: unknown): string {
  // arayüzün kendi hatası kullanıcıya söylenir ama izi de kalsın
  if (e instanceof Error) report("yakalandı", e, { quiet: true });
  const { code, detail, text } = (e ?? {}) as { code?: string; detail?: string; /** kullanıcıya söylenecek söz: hata değil, yapılamayan iş */ text?: string };
  if (text) return text;
  if (code === "edit") return t(`edit_${detail}` as MessageKey);
  return code && CODES.includes(code) ? t(`error_${code}` as MessageKey, detail) : t("error_unknown", e instanceof Error ? e.message : String(e));
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() || t("untitled");

export type P2 = [number, number];
/** `pegax_edit::Shape` */
export type Shape =
  | { kind: "path"; /** x, y, kot, kabarıklık */ points: [number, number, number, number][]; closed?: boolean; /** köşeden çıkan parçanın başı ve sonu, m */ widths?: P2[] }
  | { kind: "sector"; c: P2; r: number; /** derece; `sweep` işaretli */ start: number; sweep: number; z?: number }
  | { kind: "spline"; points: [number, number, number][]; closed?: boolean; /** noktalardan geçer; yoksa noktalar eğriyi çeker */ fit: boolean }
  | { kind: "ellipse"; c: P2; /** büyük eksenin ucu, merkeze göre */ axis: P2; ratio: number; from?: number; to?: number; z?: number }
  | { kind: "cloud"; ring: P2[]; size: number }
  | { kind: "ray"; p: [number, number, number]; d: P2; both: boolean }
  | { kind: "tangent"; a: number; pa: P2; b: number; pb: P2; r: number }
  | { kind: "circle"; c: P2; r: number; z?: number }
  | { kind: "arc"; a: P2; b: P2; c: P2; z?: number }
  | { kind: "fill"; points: P2[] }
  | { kind: "point"; p: [number, number, number]; name?: string; code?: string }
  | { kind: "text"; p: [number, number, number]; height: number; rot?: number; text: string; align?: [number, number] };
type Seen = { visible: readonly boolean[] };
/** Taramanın deseni (`pegax_edit::patterns::Fill`); açı derece, saydamlık yüzde. */
export interface FillStyle { name: string; angle: number; scale: number; origin: P2; transparency: number }
/** Dizinin kuralı (`pegax_edit::bond::Spec`). */
export type ArraySpec =
  | { kind: "rect"; rows: number; columns: number; u: P2; v: P2 }
  | { kind: "polar"; c: P2; count: number; step: number; rotate: boolean }
  | { kind: "path"; count: number; spacing: number | null; align: boolean };
export type PlineOp = { op: "reverse" | "decurve" | "close" | "open" } | { op: "width"; start: number; end: number; index?: number } | { op: "clean"; tol: number };
/** Eşlenebilecek özellikler. */
export const TRAITS = ["layer", "color", "linetype", "lineweight", "height", "style", "width", "fill"] as const;
export type Trait = (typeof TRAITS)[number];
export const FLAWS = ["zero", "twin", "overlap", "vertex"] as const;
export type Flaw = (typeof FLAWS)[number];
/** Seçilinin tutamağı. */
export interface Grip { id: number; kind: "vertex" | "mid" | "center" | "radius" | "axis" | "way"; index: number; p: [number, number, number]; locked: boolean }
/** Çizimi değiştiren istekler (`pegax_edit::Request`); yanıtları `EditState`. */
export type Change =
  | { cmd: "state" | "undo" | "redo" }
  | { cmd: "add"; shapes: Shape[]; layer: string; color?: number | null; linetype?: string | null; lineweight?: number | null }
  | { cmd: "delete" | "explode"; ids: number[] }
  | { cmd: "join"; ids: number[]; tol?: number }
  | { cmd: "stretch"; ids: number[]; area: P2[]; d: P2 }
  | { cmd: "align"; ids: number[]; pairs: [P2, P2][]; scale: boolean; copy: boolean }
  | { cmd: "series"; ids: number[]; path: number | null; spec: ArraySpec }
  | { cmd: "seriesEdit"; id: number; spec: ArraySpec }
  | { cmd: "seriesBreak"; id: number }
  | { cmd: "hatch"; at?: P2; area?: [number, number, number, number]; visible?: readonly boolean[]; ids?: number[]; style: FillStyle; layer: string }
  | { cmd: "hatchEdit"; ids: number[]; style: FillStyle }
  | { cmd: "cloudOf"; ids: number[]; size: number; keep: boolean }
  | ({ cmd: "trimLine"; path: P2[]; extend: boolean } & Seen)
  | { cmd: "break"; id: number; a: P2; b: P2 }
  | { cmd: "pline"; ids: number[]; op: PlineOp }
  | { cmd: "match"; from: number; ids: number[]; what: readonly Trait[] }
  | { cmd: "lock"; ids: number[]; on: boolean }
  | ({ cmd: "clean"; ids?: number[]; tol: number; what: readonly Flaw[] } & Seen)
  | { cmd: "grip"; items: { id: number; kind: Grip["kind"]; index: number }[]; to: P2; z?: number; copy: boolean; shared: boolean }
  | { cmd: "move"; ids: number[]; d: P2; copy: boolean }
  | { cmd: "rotate"; ids: number[]; c: P2; deg: number; copy: boolean }
  | { cmd: "scale"; ids: number[]; c: P2; k: number; copy: boolean }
  | { cmd: "mirror"; ids: number[]; a: P2; b: P2; copy: boolean }
  | { cmd: "offset"; id: number; distance: number; side: P2; /** uzaklık bu noktaya kadar */ through?: P2; replace?: boolean; layer?: string; count?: number }
  | ({ cmd: "trim" | "extend"; id: number; x: number; y: number } & Seen)
  | { cmd: "split" | "insertVertex"; id: number; x: number; y: number }
  | { cmd: "fillet"; a: number; pa: P2; b: number; pb: P2; r: number; chamfer?: P2; index?: number }
  | { cmd: "vertex"; id: number; index: number; to: [number, number, number] | null; shared?: boolean }
  | { cmd: "props"; ids: number[]; layer?: string; color?: number; height?: number; z?: number; text?: string; /** `ByLayer`, `ByBlock` ya da adı */ linetype?: string; linetypeScale?: number; /** 1/100 mm; −1 katmandan, −2 bloktan, −3 varsayılan */ lineweight?: number; /** yüzde; −1 katmandan, −2 bloktan */ transparency?: number; /** ek veri; boş değer siler */ data?: [string, string][]; /** bağlı etiketin bağını koparır */ unlink?: boolean }
  | { cmd: "edgeArea"; id: number; /** kenarın ilk köşesi */ index: number; area: number }
  | { cmd: "layers"; list: [string, LayerStyle][] }
  | { cmd: "renameLayers"; list: [string, string][] }
  | { cmd: "mergeLayers"; names: string[]; to: string }
  | { cmd: "deleteLayers"; names: string[] }
  | { cmd: "linetypeScale"; value: number }
  | { cmd: "label"; ids: number[]; area: boolean; height: number; digits: number; layer: string; /** nesne değişince yenilenir */ linked?: boolean; /** alan etiketinin kalıbı: `{malik} · {alan} m²` */ form?: string }
  | { cmd: "array"; ids: number[]; rows: number; columns: number; d: P2 }
  | { cmd: "bend"; id: number; index: number; arc: boolean }
  | { cmd: "paste"; at: P2 }
  | { cmd: "renameLayer" | "mergeLayer"; name: string; to: string }
  | { cmd: "goto"; revision: number }
  | { cmd: "merge"; from: number; done: StepDone }
  | { cmd: "group"; name: string; /** boşsa grup dağılır */ ids: number[] }
  | ({ cmd: "fenceDelete"; fence: FenceShape; mode: FenceMode } & Seen)
  | ({ cmd: "fenceMove"; fence: FenceShape; mode: FenceMode; d: P2; copy: boolean } & Seen)
  | { cmd: "arrange"; ids: number[]; front: boolean; of?: number | null }
  | { cmd: "arrangeAll"; what: "hatches" | "texts"; front: boolean }
  | { cmd: "veil"; ids: number[]; only: boolean }
  | { cmd: "unveil" }
  | ({ cmd: "layer"; name: string } & LayerStyle)
  | { cmd: "note"; job: NoteJob; /** çizimde olmayan bloğun geldiği yer */ blocks?: BlockFrom[] };
/** Blok kütüphanesindeki yer: hazır sembol ya da dosya; `name` boşsa dosyanın bütünü. */
export type BlockFrom = { symbol: string } | { file: { path: string; name: string } };
/** `pegax_edit::job::DimKind` */
export type DimKind = "auto" | "horizontal" | "vertical" | "aligned" | "rotated" | "angle" | "arcLength" | "radius" | "diameter" | "ordinate" | "baseline" | "chain";
export type Sign = "level" | "slope" | "control";
/** Tablonun canlı verisi. */
export type TableData = { of: "points" | "corners" | "attributes" } | { of: "named"; name: string };
export interface TextSearch { find: string; exact: boolean; word: boolean; ids: number[]; visible: readonly boolean[] }
export interface Seat { p: P2; scale?: P2; rot?: number }
/** Çizimi değiştiren yazı, ölçü ve blok işleri (`pegax_edit::job::Job`). */
export type NoteJob =
  | { op: "dim"; kind: DimKind; picks: { p: P2; id?: number }[]; place: P2; angle?: number; style?: string; text?: string; base?: number; layer: string }
  | { op: "dimEdges"; ids: number[]; distance: number; style: string; layer: string }
  | { op: "leader"; points: P2[]; text: string; block: string | null; style: string; height: number | null; layer: string }
  | { op: "leg"; id: number; to: P2; remove?: number }
  | { op: "symbol"; sign: Sign; points: P2[]; angle?: number; height: number; style: string; layer: string }
  | { op: "paper"; ids: number[]; mm?: number; on: boolean } | { op: "scale"; to: number }
  | { op: "table"; p: P2; cells: string[][]; height: number; data?: TableData; uses?: number[]; layer: string }
  | { op: "line"; p: P2; height: number; rot: number; text: string; align: P2; style: string | null; layer: string }
  | { op: "para"; p: P2; text: string; height: number; width: number; rot?: number; attach: number; spacing?: number; columns?: P2 | null; style: string | null; layer: string; id?: number }
  | { op: "edit"; id: number; shape?: object; style?: string; text?: string; height?: number }
  | { op: "reconnect" | "unpin"; ids: number[] }
  | { op: "setTables"; tables: Tables }
  | { op: "labelAll"; style: string; ids?: number[]; visible?: readonly boolean[] }
  | { op: "declutter"; ids?: number[] }
  | { op: "replace"; search: TextSearch; to: string }
  | { op: "define"; name: string; base: P2; ids: number[]; convert: boolean; layer: string }
  | { op: "attribute"; p: P2; height: number; rot?: number; tag: string; prompt: string; default: string; hidden: boolean; layer: string }
  | { op: "place"; name: string; seats: Seat[]; layer: string; values: Record<string, string>; relative: boolean; tie: boolean }
  | { op: "codes"; rules: { code: string; block: string }[]; scale: number; ids: number[]; layer: string }
  | { op: "pin"; id: number; to: P2 }
  | { op: "purge"; names: string[] }
  | { op: "open"; id: number }
  | { op: "close"; save: boolean }
  | { op: "setAttributes"; id: number; values: Record<string, string> };
/** Yalnız okuyan işler. */
export type NoteQuestion =
  | { op: "of"; id: number } | { op: "broken" | "tables" | "codeList" } | { op: "find"; search: TextSearch } | { op: "blocks"; lines?: boolean } | { op: "blockFields" | "attributeTable"; name: string };
export interface TextStyle { name: string; font: string; big_font: string; height: number; width: number; oblique: number; flags: number; generation: number }
export const TIPS = ["arrow", "open", "tick", "dot", "none"] as const;
export interface DimStyle {
  name: string; /** 1/N; boylar kâğıtta mm */ scale: number; tip: (typeof TIPS)[number]; tipSize: number; height: number; gap: number; beyond: number; offset: number; digits: number; angleDigits: number;
  unit: "m" | "cm" | "mm" | "km"; suffix: boolean; angleUnit: "grad" | "deg" | "dms"; tolerance: P2 | null; /** yazı hep yatay */ flat: boolean; /** arazi uzunluğu */ ground: boolean; comma: boolean; color: number; textColor: number; textStyle: string | null;
}
export type LabelTarget = "area" | "edges" | "point" | "line";
export interface LabelStyle { name: string; target: LabelTarget; form: string; digits: number; height: number; /** boşsa kaynağınki */ layer: string; textStyle: string | null; d: P2 }
/** `pegax_edit::Tables`; `auto`: yeni nesne kendiliğinden etiketlenir */
export interface Tables { texts: TextStyle[]; dims: DimStyle[]; labels: LabelStyle[]; auto: { style: string; layer: string }[]; /** çizimin ölçeği, 1:N; yoksa 1000 */ scale?: number }
export const NO_TABLES: Tables = { texts: [], dims: [], labels: [], auto: [] };
/** `pegax_edit::Note` */
export interface Note {
  shape: { kind: "linear" | "aligned" | "angle" | "arcLength" | "radius" | "diameter" | "ordinate" | "leader" | "table" | "symbol" | "pin" | "field"; block?: string; cells?: string[][]; widths?: number[]; angle?: number; data?: TableData; sign?: Sign; form?: string };
  points: P2[]; style?: string; text?: string; height?: number; broken?: boolean; uses?: number[];
}
export interface Para { raw: string; height: number; rot: number; width: number; spacing: number; attach: number; style: string | null; p: P2; columns: P2 | null }
export interface NoteOf { note: Note | null; value: number | null; para: Para | null; layer: string | null }
export interface BlockRow { name: string; count: number; dynamic: boolean; attributes: string[]; lines: P2[][] }
export interface BlockField { tag: string; prompt: string; default: string; hidden: boolean }
export interface TextHit { id: number; text: string; count: number; linked: boolean }
export interface AttributeTable { tags: string[]; rows: { id: number; p: P2; values: string[] }[] }
export const noteAsk = <T>(job: NoteQuestion) => edit<T>({ cmd: "note", job });
/** `pegax_project::notes`: çizimin dışına bakan işler. */
export type NotesJob =
  | { do: "refresh"; epsg: number; fields: Record<string, string>; utility: UtilitySettings | null; words: string[] }
  | { do: "symbols" }
  | { do: "library"; folders: string[] }
  | { do: "contents"; path: string }
  | { do: "store"; name: string; path: string; replace?: boolean }
  | { do: "spell"; search: TextSearch; languages: ("tr" | "en")[]; known: string[] }
  | { do: "suggest"; word: string; languages: ("tr" | "en")[] };
export const SYMBOL_GROUPS = ["control", "utility", "nature", "road", "site"] as const;
export interface MapSymbol { name: string; tr: string; en: string; group: (typeof SYMBOL_GROUPS)[number]; codes: string[]; lines: P2[][] }
/** Kütüphane dosyasındaki bloklar; `whole`: bloksuz dosyanın kendisi. */
export interface LibraryFile { blocks: BlockRow[]; whole: { name: string; lines: P2[][] } | null }
export const notesJob = <T>(job: NotesJob) => task<T>("notes", { job });
/** Klasör seçtirir. */
export const pickFolder = async () => {
  const p = await open({ directory: true });
  return typeof p === "string" ? p : null;
};
export const pickBlockPath = (name: string) => save({ defaultPath: `${name}.dwg`, filters: [{ name: "DWG", extensions: ["dwg"] }] });
/** Dosyadaki bloğun üstüne yazılsın mı? */
export const confirmReplace = (name: string) => confirm(t("libraryReplaceText", name), { title: t("libraryStore"), kind: "warning", okLabel: t("libraryReplace"), cancelLabel: t("dialogCancel") });
/** DWG R2000'e yazılamayan dinamik blok parametreleri kayıttan önce söylenir. */
export const confirmDynamic = (names: readonly string[]) => confirm(t("dynamicSave", names.slice(0, 12).join(", ")), { title: t("blocks"), kind: "warning", okLabel: t("dialogSave"), cancelLabel: t("dialogCancel") });
/** `pegax_edit::LayerStyle`: yazılmayan özellik değişmez. */
export interface LayerStyle { color?: number; lineweight?: number; linetype?: string; locked?: boolean; frozen?: boolean; plot?: boolean; transparency?: number; description?: string }
/** Katmanın bugünkü hali. `gone`: silindi, satırı yer tutar (numaralar değişmesin). */
export interface LayerRow { name: string; color: number; visible: boolean; count: number; locked: boolean; lineweight: number; linetype: string; frozen: boolean; plot: boolean; transparency: number; description?: string; gone?: boolean }
export interface LayerSetup { name: string; layers: [string, boolean, LayerStyle][] }
export const LAYER_STATES = ["used", "empty", "hidden", "frozen", "locked", "noPlot", "current", "odd"] as const;
export type LayerMark = (typeof LAYER_STATES)[number];
export interface LayerFilter { name: string; text: string; states: LayerMark[]; linetype: string; color: string }
export interface LayerGroup { name: string; layers: string[] }
/** `pegax_project::Standard` */
export interface LayerRule { name: string; aliases?: string[]; color?: number; linetype?: string; lineweight?: number; description?: string; kinds?: string[] }
export interface Standard { name: string; description: string; byLayer: boolean; layers: LayerRule[]; styles?: Tables }
export interface StandardReport { layers: { name: string; unknown: boolean; to: string | null; props: ("color" | "linetype" | "lineweight")[] }[]; own: number; kind: number; ids: number[] }
/** Geçmişteki adımın özeti (`pegax_edit::Done`). */
export interface StepDone { cmd: string; count: number; value: number | null; name: string | null }
/** `at`: uygulanmış adım sayısı; `first`: ilk adımdan önceki halin numarası */
export interface History { steps: (StepDone & { id: number })[]; at: number; first: number }
/** `pegax_edit::request::State` */
export interface EditState {
  revision: number;
  canUndo: boolean;
  canRedo: boolean;
  stale: boolean;
  /** geçici olarak gizlenen nesne var */
  veiled: boolean;
  hidden: Hidden;
  layers: LayerRow[];
  /** çizgi tiplerinin genel ölçeği */
  linetypeScale: number;
  added: number[];
  skipped: number;
  /** kaynağını yitirip düz yazı olan etiketler */
  broken: number;
  /** nesnesine bağlı etiketler */
  linked: number;
  /** canlı kümeler ve üye sayıları */
  sets: LiveSet[];
  groups: number;
  /** yerinde düzenlenen blok */
  opened?: string | null;
  /** ölçü, tablo, sembol ve işaret çizgisi sayısı; bağı kopanlar */
  notes?: P2;
  /** hizalamanın bulduğu dönüşüm */
  report?: Fitted & NoteReport & { /** birleştirme ve silmede: değişmeyen nesne, silinemeyen katman */ skipped?: number; kept?: number; /** ters alanda bulunan alan */ area?: number };
}
/** Yazı, ölçü ve blok işlerinin raporu. `value`: ölçünün yazısı; `left`: yeri ya da sembolü bulunamayan */
export interface NoteReport { value?: string; count?: number; left?: number; broken?: number; /** elle taşınmış, yerinde kalan etiket; yer bulamayan */ locked?: number; overlaps?: number }
export interface Fitted { scale: number; /** derece */ rotation: number; residuals: P2[]; m0: number | null }
/** Denenen değişikliğin sonucu; çizim değişmez (`pegax_edit::Trial`). */
export interface Trial {
  lines: P2[][];
  removed: number[];
  /** değişecek bağlı etiket, tarama, dizi; bağı kopacak olanlar */
  labels: number;
  fills: number;
  arrays: number;
  broken: number;
  /** yeniden hesaplanacaklar */
  effects: ("surface" | "contours" | "volume" | "sections" | "road")[];
  /** hizalamanın sonucu ya da tarama sınırının açık yerleri */
  report: { report?: Fitted; gaps?: [P2, P2][] } | null;
}
export interface LiveSet { name: string; count: number }
export const NO_EDIT = { revision: 0, canUndo: false, canRedo: false, veiled: false, linetypeScale: 1, additions: null as Drawing | null, hidden: NOTHING, linked: 0, sets: [] as LiveSet[], groups: 0, opened: null as string | null, notes: [0, 0] as P2 };
/** Rust'un aradığı yakalama türleri (`pegax_edit::SnapKind`), sonra arayüzün izlemeyle bulduğu ikisi. */
export const CORE_SNAPS = ["end", "intersection", "node", "insertion", "corner", "station", "center", "centroid", "mid", "quadrant", "perpendicular", "tangent", "apparent", "nearest", "surface"] as const;
export const SNAP_KINDS = [...CORE_SNAPS, "extension", "parallel"] as const;
export type SnapKind = (typeof SNAP_KINDS)[number];
/** `from`: kotun geldiği yer; `dir`: nesnenin o noktadaki doğrultusu (rad), uçta dışarı doğru; `label`: nokta no, parsel köşesi, km */
export interface Snap { kind: SnapKind | "track"; x: number; y: number; z: number; from: "object" | "surface" | null; dir: number | null; label: string | null }
export interface Info {
  count: number;
  kinds: Record<string, number>;
  layer: string | null;
  color: number | null;
  /** null: nesneler ayrı değer taşır; özel değerler `props` isteğindeki gibi */
  linetype: string | null;
  linetypeScale: number | null;
  lineweight: number | null;
  transparency: number | null;
  vertices: number;
  /** en düşük ve en yüksek kot */
  levels: P2 | null;
  level: number | null;
  height: number | null;
  /** baştan sona, % */
  slope: number | null;
  data: [string, string | null][];
  length: number | null;
  area: number | null;
  /** kendisi kilitli olanlar */
  locked: number;
  single: { fill: FillStyle | null; /** sınırına bağlı tarama */ bound: boolean; cloud: P2[] | null; /** içinde olduğu dizi */ series: ArraySpec | null; width: number | null; widths: number[] | null;  kind: string; vertices: [number, number, number][]; closed: boolean; text: string | null; height: number | null; radius: number | null; name: string | null; code: string | null; /** yay parçası var */ curved: boolean; /** başka nesneden türetilen yazı */ linked: boolean; /** o yazının kalıbı */ form?: string | null; /** kapalı alanın içindeki yazı */ title: string | null; title_at: P2 | null; /** o yazının kimliği */ title_id: number | null; note?: Note | null; /** ölçünün değeri: m ya da derece */ measured?: number | null; /** etiketin stili ve yeri */ label?: { style?: string | null; form?: string | null; at?: P2 | null; placed?: boolean } | null; /** kullanıcı bloğunun adı */ block?: string | null; /** bloğun öznitelikleri: kimlik, etiket, değer */ attributes?: [number, string, string][] } | null;
}
const edit = <T>(request: object) => invoke<T>("edit", { request });
/** `pegax_project::layers` */
export interface LayerSummary { kinds: Record<string, number>; closed: number; area: number; flat: number }
type LayerRing = { id: number; ring: P2[] };
export interface LayerLevels {
  prefix: string; prefixes: [string, number][]; texts: number; layers: string[]; repeated: number; total: number;
  items: (LayerRing & { z: number })[]; conflicts: LayerRing[]; missing: LayerRing[];
}
export const layerJob = <T>(job: { do: "names"; dwg?: boolean } | { do: "check"; standard: Standard } | { do: "conform"; standard: Standard; only?: string[] } | { do: "extract"; name: string } | { do: "library"; job: StandardJob } | { do: "styles"; standard: Standard; replace?: boolean } | { do: "summary"; layer: string } | { do: "levels"; layer: string; prefix: string | null } | { do: "setLevels"; layer: string; prefix: string }) => task<T>("layers", { job });
export type StandardJob =
  | { do: "list"; folder: string }
  | { do: "store"; folder: string; group: TemplateGroup; standard: Standard; was: [TemplateGroup, string] | null }
  | { do: "remove"; folder: string; group: TemplateGroup; name: string }
  | { do: "write"; path: string; standard: Standard }
  | { do: "read"; path: string };
export const standardJob = async <T>(job: StandardJob) => layerJob<T>({ do: "library", job });
const standardFiles = () => [{ name: t("stdFiles"), extensions: ["pegaxkatman"] }];
export const pickStandard = () => open({ title: t("stdRead"), multiple: false, filters: standardFiles() });
export const pickStandardPath = (name: string) => save({ defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "-")}.pegaxkatman`, filters: standardFiles() });
export const standardFolder = async () => join(await appLocalDataDir(), "standartlar");
/** Kaydederken değişecek katman adları gösterilir; doğru: kaydedilsin. */
export const confirmNames = (list: readonly [string, string][], ncz: boolean) =>
  confirm(`${t(ncz ? "layersNcz" : "layersDwg")}\n${list.slice(0, 12).map(([a, b]) => `${a} → ${b}`).join("\n")}${list.length > 12 ? `\n${t("layersMore", formatCount(list.length - 12))}` : ""}`, { title: t("layers"), kind: "warning", okLabel: t("dialogSave"), cancelLabel: t("dialogCancel") });
export const layerLinetypes = () => edit<string[]>({ cmd: "linetypes" });
export const layersOf = (ids: number[]) => edit<number[]>({ cmd: "layersOf", ids });
export const change = ({ blocks, ...c }: Change & { blocks?: BlockFrom[] }) => (blocks?.length ? task<EditState>("notes", { job: { do: "place", from: blocks, request: c } }) : edit<EditState>(c));
/** En yakın yakalama noktası, varsayılan türlerle. */
export const editSnap = (x: number, y: number, max: number, from: P2 | null, visible: readonly boolean[]) => edit<Snap | null>({ cmd: "snap", x, y, max, from, visible });
/** Bütün adaylar, öncelik sırasıyla. `kinds` boşsa varsayılan türler; `only`: tek seferlik yakalama; `surface`: kotsuz nesnede kot yüzeyden. */
export const editSnaps = (q: { x: number; y: number; max: number; from: P2 | null; visible: readonly boolean[]; kinds: readonly SnapKind[]; order: readonly SnapKind[]; only: SnapKind | null; surface: boolean }) => edit<Snap[]>({ cmd: "snaps", ...q });
/** Tıklamanın adayları. `ties`: baştan kaçı birbirinden ayırt edilemez; `locked`: yalnız kilitli nesne varsa katmanı. */
export interface Candidate { id: number; kind: string; layer: string; length: number | null }
export interface Under { list: Candidate[]; ties: number; locked: string | null }
export const editChoose = (q: { x: number; y: number; max: number; pixel: number; visible: readonly boolean[]; selected: number[]; fill: boolean; areas: string[] }) => edit<Under>({ cmd: "choose", ...q });
export const editFenced = (fence: FenceShape, mode: FenceMode, visible: readonly boolean[]) => edit<number[]>({ cmd: "fenced", fence, mode, visible });
/** Kapalı nesneden çit. */
export const editFenceOf = (id: number) => edit<FenceShape>({ cmd: "fenceOf", id });
/** `parts`: işlenecek parçalar, `rest`: kalanlar; `cut`: kesilen, `whole`: kesilemeyen nesne sayısı. */
export const editFencePreview = (fence: FenceShape, mode: FenceMode, visible: readonly boolean[]) => edit<{ parts: P2[][]; rest: P2[][]; count: number; cut: number; whole: number }>({ cmd: "fencePreview", fence, mode, visible });
export const exportFence = (fence: FenceShape, mode: FenceMode, visible: readonly boolean[], path: string) => task<number>("fence", { fence, mode, visible, path });
/** Sorgudaki yanlışın yeri: `from`–`to` harfleri. */
export interface QueryError { code: "empty" | "field" | "kind" | "number" | "operator" | "join" | "end" | "missing" | "quote" | "char" | "value" | "color" | "target" | "open"; from: number; to: number }
export const editAsk = (text: string, visible: readonly boolean[], selection: number[], fence: FenceShape | null) => edit<{ ids: number[] } | { error: QueryError }>({ cmd: "ask", text, visible, selection, fence });
/** Canlı kümeleri kurar. */
export const editSets = (list: [string, string][]) => edit<LiveSet[]>({ cmd: "sets", list });
export const editMembers = (name: string) => edit<number[]>({ cmd: "members", name });
export const editGroups = () => edit<{ name: string; ids: number[] }[]>({ cmd: "groups" });
/** Seçime üyelerin grupları da katılır. */
export const editWithGroups = (ids: number[]) => edit<number[]>({ cmd: "withGroups", ids });
/** Verilenlerden yaşayanlar ve değişenlerin yerine geçenler. */
export const editHeirs = (ids: number[]) => edit<number[]>({ cmd: "heirs", ids });
/** Adı verilen nokta. */
export const editNamed = (name: string) => edit<[number, number, number]>({ cmd: "named", name });
/** Eksenin yazılan km'si; `side`: sağa uzaklık. */
export const editStation = (at: number, side: number) => edit<[number, number, number | null]>({ cmd: "station", at, side });
export const editHistory = () => edit<History>({ cmd: "history" });
/** Seçimle aynı türdekilerden `by`'daki özellikleri de eşleşenler. */
export const LIKES = ["layer", "color", "linetype", "block", "code"] as const;
export type Like = (typeof LIKES)[number];
export const editSimilar = (ids: number[], visible: readonly boolean[], by: readonly Like[]) => edit<number[]>({ cmd: "similar", ids, visible, by });
export const editNarrow = (ids: number[], kind: string) => edit<number[]>({ cmd: "narrow", ids, kind });
/** Panoya kopyalar; sayısını verir. */
export const editClip = (ids: number[]) => edit<number>({ cmd: "clip", ids });
/** Panodakilerin çizgileri, yapıştırılacak noktaya göre. */
export const editClipOutline = () => edit<P2[][]>({ cmd: "clipOutline" });
export const editPick = (x: number, y: number, max: number, visible: readonly boolean[]) => edit<number | null>({ cmd: "pick", x, y, max, visible });
/** `turn`: pencerenin yatay kenarının doğrultusu, radyan. */
export const editWindow = (a: P2, b: P2, crossing: boolean, turn: number, visible: readonly boolean[]) => edit<number[]>({ cmd: "window", a, b, crossing, turn, visible });
/** Nesnelerin kapsadığı kutu. */
export const editExtent = (ids: number[]) => edit<[number, number, number, number] | null>({ cmd: "extent", ids });
export const editAll = (visible: readonly boolean[]) => edit<number[]>({ cmd: "all", visible });
export const editOutline = (ids: number[]) => edit<P2[][]>({ cmd: "outline", ids });
export const editTrial = ({ blocks, ...request }: Change & { blocks?: BlockFrom[] }) => (blocks?.length ? task<Trial>("notes", { job: { do: "place", from: blocks, request, preview: true } }) : edit<Trial>({ cmd: "preview", request }));
/** Seçimin tutamakları; `limit`'ten çok nesnede yok. */
export const editGrips = (ids: number[], limit: number) => edit<Grip[]>({ cmd: "grips", ids, limit });
export const editPatterns = () => edit<string[]>({ cmd: "patterns" });
export const editSeriesOf = (id: number) => edit<{ spec: ArraySpec; ids: number[]; path: number | null } | null>({ cmd: "seriesOf", id });
export const editAudit = (ids: number[], visible: readonly boolean[], tol: number) => edit<{ zero: number[]; twins: [number, number][]; overlaps: number[][]; vertices: [number, number][] }>({ cmd: "audit", ids, visible, tol });
export const editInfo = (ids: number[]) => edit<Info>({ cmd: "info", ids });
/** Nesnelerin ekran geometrisi: seçim ve vurgu. */
/** Referans çizimler tek çizimde; katman adları `numara|ad`. */
export const referencesView = async (): Promise<Drawing> => decode(await invoke<ArrayBuffer>("references"));
export const editGlow = async (ids: number[]): Promise<Drawing> => decode(await invoke<ArrayBuffer>("glow", { ids }));
/** Kutudaki nesnelerin kutuya göre kesin geometrisi; çok nesne varsa null. */
export const editDetail = async (area: [number, number, number, number]): Promise<Drawing | null> => {
  const b = await invoke<ArrayBuffer>("detail", { area });
  return b.byteLength ? decode(b) : null;
};
/** Enlem/boylam ↔ sistem koordinatı, ikişer ikişer dizili. */
export const crsPoints = (epsg: number, inverse: boolean, points: number[]) => invoke<number[]>("crs_points", { epsg, inverse, points });
/** Grid kuzeyinin coğrafi kuzeyden farkı, radyan. */
export const crsConvergence = (epsg: number, east: number, north: number) => invoke<number | null>("crs_convergence", { epsg, east, north });
/** Ctrl+K'nın bulduğu nokta ya da yazı. */
export interface FoundObject { id: number; point: boolean; name: string; layer: string; x: number; y: number }
export const editFind = (text: string, limit: number) => edit<FoundObject[]>({ cmd: "find", text, limit });
/** Noktayı içine alan en küçük kapalı çizgi. */
export const editAround = (x: number, y: number) => edit<number | null>({ cmd: "around", x, y });
/** Katman adı ve nokta sayısı, çoktan aza. */
export const editPoints = () => edit<[string, number][]>({ cmd: "points" });
/** Eklenenler ya da (`redraw`) bütün çizim. */
export const editView = async (redraw: boolean): Promise<Drawing> => decode(await invoke<ArrayBuffer>("edit_view", { redraw }));

/** `pegax_project::refs::Attached` */
export interface Attached {
  id: number; path: string; /** proje klasörüne göre; kaydederken yazılır */ relative?: string; absolute: boolean;
  /** başka projeye referans verilince onunla gitmez */ overlay: boolean;
  visible: boolean; /** yoksa dosyada yazan */ crs?: number; /** PDF sayfası, 0'dan */ page: number;
  /** dosyanın koordinatından çizime: x = [0]a + [1]b + [2], y = [3]a + [4]b + [5] */ place?: number[];
  clip?: P2[]; inverse: boolean; hidden?: string[]; alpha: number;
}
export type RefState = "loaded" | "missing" | "failed" | "changed";
export interface RefRow {
  id: number; state: RefState; error: string; from: number | null; lost: number; file: string | null; /** beklenen doğruluk, m */ accuracy: number | null; method: "projection" | "helmert7" | "shift3" | null;
  layers?: { name: string; color: number; count: number }[]; count?: number; box?: [number, number, number, number] | null; size?: P2; pages?: number; /** sol üst, sağ üst, sol alt */ corners?: [P2, P2, P2] | null;
}
export interface RefFit { place: number[]; crs: number; residuals: P2[]; /** fazla nokta yoksa yok */ s0: number | null; scale: P2; turn: number; suspect: number | null }
type RefsJob =
  | { do: "set"; list: readonly Attached[]; crs: number; shifts: readonly number[]; base: string | null; reload: readonly number[] }
  | { do: "check" } | { do: "picture"; id: number } | { do: "bind"; id: number } | { do: "fit"; id: number; pairs: readonly (readonly [P2, P2])[]; affine: boolean };
export const refsJob = <T>(job: RefsJob) => task<T>("refs", { job });
const REFERENCES = ["dwg", "dxf", "ncz", PROJECT, "tif", "tiff", "png", "jpg", "jpeg", "pdf"];
export const pickReference = (title: string) => open({ title, multiple: false, filters: [{ name: t("refFiles"), extensions: REFERENCES }] });

export type Tone = "color" | "black" | "gray";
/** Çizgi tablosunun satırı; ilk uyan geçerlidir. */
export interface Pen { color: string; layer: string; /** mm */ width?: number; ink: string }
/** `pegax_plot::layout` */
export interface SheetSetup { name: string; paper: Paper; landscape: boolean; tone: Tone; lineWidth: number; pens: Pen[]; frame: boolean }
export interface SheetPort {
  name: string; /** kâğıttaki köşeleri, mm, sol alttan */ frame: P2[]; view: { kind: "plan" } | { kind: "profile"; from: number; to: number };
  center: P2; scale: number; /** derece */ rot: number; locked: boolean; hidden: string[]; grid: boolean; border: boolean; pointLabels: boolean; terrain: boolean;
}
export interface SheetText { p: P2; text: string; /** mm */ h: number; rot: number }
export interface Sheet { name: string; number?: string; setup: SheetSetup; ports: SheetPort[]; texts?: SheetText[]; tile?: { bounds: number[]; neighbors: string[] }; contents: boolean }
export interface SheetSet { list: readonly Sheet[]; settings: PlotSettings; words: Record<string, string>; crs: number; shifts: readonly number[] }
export const SHEET_FORMATS = ["pdf", "png", "tiff", "svg"] as const;
export type SheetFormat = (typeof SHEET_FORMATS)[number];
export interface BatchState { running: boolean; total: number; done: number; now: string; files: string[]; errors: { name: string; code: string; detail: string }[]; cancelled: boolean }
type SheetsJob =
  | { do: "show"; set: SheetSet; index: number; dpi: number }
  | { do: "write"; set: SheetSet; which: readonly number[]; format: SheetFormat; path: string; dpi: number; apart: boolean }
  | { do: "status" } | { do: "cancel" }
  | { do: "tiles"; area: readonly number[]; scale: number; setup: SheetSetup; crs: number; shifts: readonly number[] }
  | { do: "along"; scale: number; setup: SheetSetup; name: string; words: Record<string, string> }
  | { do: "take"; path: string };
export const sheetsJob = <T>(job: SheetsJob) => task<T>("sheets", { job });
export const pickProject = (title: string) => open({ title, multiple: false, filters: [{ name: t("projectFiles"), extensions: [PROJECT] }] });

/** `pegax_calc::bands` */
export type Band = "curve" | "superelevation" | "vertical" | "sight" | "water";
export type Fix = { kind: "length"; pvi: number; l: number } | { kind: "radius"; pi: number; r: number };
export interface BandCell { s0: number; s1: number; severity: "info" | "warning" | "error" | null; issues: number[]; value: number | null; fix: Fix | null }
export type Bands = { band: Band; cells: BandCell[] }[];
export interface Strip { rows: { s: number; rules: [number[], number[]]; walls: [number, number]; cut: [boolean, boolean] }[]; classes: number[]; rules: SlopeRule[] }
