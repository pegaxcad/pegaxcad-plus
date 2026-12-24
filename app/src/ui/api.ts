import { invoke } from "@tauri-apps/api/core";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { decode, type Drawing } from "../drawing/wire";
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
export const projectOpen = (path: string) => invoke<{ project: Project; drawing: string | null; wanted: string }>("project_open", { path });
/** `pegax_project::Restored` */
export type Restored = { visible: boolean[]; terrain: TerrainSettings | null; missing: string[]; changed: boolean };
export const projectRestore = (project: Project) => invoke<Restored>("project_restore", { project });
/** `pegax_project::State` */
export type WorkState = { crs: number; visible: boolean[]; terrainOpen: boolean; terrain: TerrainSettings | null };
/** `pegax_project::recovery::Found` */
export type Found = { id: string; saved: number; file: string | null; drawing: string; newer: boolean; own: boolean };
export const recoveryList = () => invoke<Found[]>("recovery_list");
/** Kopyayı üstlenir; açma tamamlanamazsa `recoveryRelease`. */
export const recoveryOpen = (id: string) =>
  invoke<{ project: Project; drawing: string | null; wanted: string; file: string | null; newer: boolean }>("recovery_open", { id });
export const recoveryRelease = () => invoke<void>("recovery_release");
export const recoveryDiscard = (id: string) => invoke<void>("recovery_discard", { id });
export const recoveryWrite = (file: string | null, work: WorkState) => invoke<void>("recovery_write", { file, work });
export const recoveryClear = () => invoke<void>("recovery_clear");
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
  save({ defaultPath: `${path.replace(/\.[^.\\/]*$/, "")}.${PROJECT}`, filters: [{ name: t("projectFiles"), extensions: [PROJECT] }] });

export const openDrawing = async (path: string): Promise<Drawing> => decode(await invoke<ArrayBuffer>("open_drawing", { path }));

/**
 * Biçimi uzantı belirler (`pegax_io::Format`). Öneri: NCZ çiziminde `<ad>-plus.ncz`, ötekilerde `<ad>-2000.dwg`; asıl
 * dosyanın üstüne yanlışlıkla yazılmasın. `suffix`: yol ya da yüzey; LandXML de olur.
 */
export const pickSavePath = (path: string, suffix?: string) => {
  const dwg = { name: t("dwg2000"), extensions: ["dwg"] };
  const ncz = { name: t("ncz"), extensions: ["ncz"] };
  const base = path.replace(/\.[^.\\/]*$/, "");
  const netcad = /\.ncz$/i.test(path);
  return save({ defaultPath: base + (suffix ?? (netcad ? "-plus" : "-2000")) + (netcad ? ".ncz" : ".dwg"), filters: [...(netcad ? [ncz, dwg] : [dwg, ncz]), ...(suffix ? [{ name: "LandXML", extensions: ["xml"] }] : [])] });
};

export type Crs = [epsg: number, name: string, country: string];
export const crsList = () => invoke<Crs[]>("crs_list");

/** İmlecin WGS84 yeri; `undulation` geoit yüksekliği (m). */
export type Place = { lat: number; lon: number; inside: boolean; undulation: number | null; model: string };
export const locate = (epsg: number, east: number, north: number) => invoke<Place | null>("locate", { epsg, east, north });

/** `pegax_terrain::Source` */
export type Source = { kind: "none" } | { kind: "triangles" | "points"; layer: number | null };
export type Choice = { source: Source; layer: string; count: number; lines: number };
/** `pegax_terrain::Settings` */
export interface TerrainSettings {
  ground: Source;
  breaklines: boolean;
  maxEdge: number;
  /** null: önerilen */
  interval: number | null;
  reference: { kind: "none" } | { kind: "level"; z: number } | { kind: "surface"; source: Source };
  showTriangles: boolean;
  quality: boolean;
  edits: Edit[];
  /** boş hat: kesit yok; station null: en kesit yok */
  section: { path: [number, number][]; station: number | null; half: number };
  road: RoadSettings | null;
}

/** Yolun sayı ayarları; null: el kitabının önerisi (`RoadReport.used`). */
import type { Equation } from "./stations";

export const ROAD_NUMBERS = [
  "speed", "emax", "median", "lanes", "shoulder", "crossfall", "pavement", "ditchDepth", "ditchWidth", "ditchSlope", "cutSlope", "fillSlope",
  "cutBenchHeight", "cutBenchWidth", "fillBenchHeight", "fillBenchWidth", "benchSlope", "topsoil", "interval", "compaction",
] as const;
export type RoadNumber = (typeof ROAD_NUMBERS)[number];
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
  pvis: { s: number; z: number; l: number | null }[];
  class: string;
  topo: string;
  superelevation: boolean;
  widening: boolean;
  curveCorrection: boolean;
};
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
}
/** `pegax_terrain::Tool` */
export type EditTool = "flip" | "removeVertex" | "setZ" | "removeTriangle";
/** `pegax_terrain::SourceEdit` */
export interface Edit { source: Source; tool: EditTool; x: number; y: number; z: number | null }
/** `pegax_terrain::Pick`: aracın bulduğu köşe, kenar ya da üçgen */
export interface Pick { x: number; y: number; z: number; shape: [number, number][] }
/** `pegax_terrain::Report` */
export interface TerrainReport {
  surface: { triangles: number; vertices: number; area: number; zMin: number; zMax: number; slopeAreas: number[]; duplicates: number; failedBreaklines: number } | null;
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
  roadChanged: boolean;
}
export const terrainChoices = () => invoke<Choice[]>("terrain_choices");
export const terrainUpdate = (settings: TerrainSettings) => invoke<TerrainReport>("terrain_update", { settings });
export const terrainOverlay = async (): Promise<Drawing> => decode(await invoke<ArrayBuffer>("terrain_overlay"));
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
  const [d, z, reference, table, ground, design, benches, seen, stripped] = [next(), next(), next(), next(), next(), next(), next(), next(), next()];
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
    axis, edges: [left, right], toes: [toeL, toeR].flatMap(split), benches: split(pairs(benches)), rows,
    profile: { d, z, reference, breaks: none },
    mass: { d: Float64Array.from(rows, (r) => r[0]), z: Float64Array.from(rows, (r) => r[7]), reference: none, breaks: none },
    sight: { d: s, z: ahead, reference: back, breaks: none },
    sightNeeded: needAhead.map((v, i) => Math.max(v, needBack[i])),
    stripped: stripped.length ? { d: column(stripped, 0), z: column(stripped, 1) } : null,
    cross: design.length ? { d: column(ground, 0), z: column(ground, 1), referenceD: column(design, 0), reference: column(design, 1), breaks: none } : null,
  };
}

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

const CODES = ["io", "binary_dxf", "not_drawing", "dwg_version", "dwg_corrupt", "save_io", "too_large", "ncz_truncated", "not_landxml", "landxml_truncated", "landxml_corrupt", "too_many_layers", "project_corrupt", "project_newer"];

/** Rust hatası {code, detail} olarak gelir. */
export function errorText(e: unknown): string {
  const { code, detail } = (e ?? {}) as { code?: string; detail?: string };
  return code && CODES.includes(code) ? t(`error_${code}` as MessageKey, detail) : t("error_unknown", e instanceof Error ? e.message : String(e));
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
