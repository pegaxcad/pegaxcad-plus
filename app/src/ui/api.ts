import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { decode, type Drawing } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";

export const pickFile = () => open({ multiple: false, filters: [{ name: t("drawingFiles"), extensions: ["dxf", "dwg", "ncz"] }] });

export const openDrawing = async (path: string): Promise<Drawing> => decode(await invoke<ArrayBuffer>("open_drawing", { path }));

/**
 * Biçimi uzantı belirler (`pegax_io::Format`). Öneri: NCZ çiziminde `<ad>-plus.ncz`, ötekilerde `<ad>-2000.dwg`; asıl
 * dosyanın üstüne yanlışlıkla yazılmasın.
 */
export const pickSavePath = (path: string) => {
  const dwg = { name: t("dwg2000"), extensions: ["dwg"] };
  const ncz = { name: t("ncz"), extensions: ["ncz"] };
  const base = path.replace(/\.[^.\\/]*$/, "");
  const netcad = /\.ncz$/i.test(path);
  return save({ defaultPath: base + (netcad ? "-plus.ncz" : "-2000.dwg"), filters: netcad ? [ncz, dwg] : [dwg, ncz] });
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
}
/** `pegax_terrain::Report` */
export interface TerrainReport {
  surface: { triangles: number; vertices: number; area: number; zMin: number; zMax: number; slopeAreas: number[]; duplicates: number; failedBreaklines: number } | null;
  quality: { longEdge: number; thin: number; spikes: number; steep: number; flat: number } | null;
  volume: { cut: number; fill: number; cutArea: number; fillArea: number; area: number; cell: number } | null;
  contours: number;
  interval: number;
  tooManyContours: boolean;
  overlayChanged: boolean;
}
export const terrainChoices = () => invoke<Choice[]>("terrain_choices");
export const terrainUpdate = (settings: TerrainSettings) => invoke<TerrainReport>("terrain_update", { settings });
export const terrainOverlay = async (): Promise<Drawing> => decode(await invoke<ArrayBuffer>("terrain_overlay"));
export const terrainAt = (x: number, y: number) => invoke<{ z: number; slope: number | null; aspect: number | null } | null>("terrain_at", { x, y });

export const saveDrawing = (path: string) => invoke<{ written: number; dropped: number; outlined: number }>("save_drawing", { path });

const CODES = ["io", "binary_dxf", "not_drawing", "dwg_version", "dwg_corrupt", "save_io", "too_large", "ncz_truncated", "too_many_layers"];

/** Rust hatası {code, detail} olarak gelir. */
export function errorText(e: unknown): string {
  const { code, detail } = (e ?? {}) as { code?: string; detail?: string };
  return code && CODES.includes(code) ? t(`error_${code}` as MessageKey, detail) : t("error_unknown", e instanceof Error ? e.message : String(e));
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
