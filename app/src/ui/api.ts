import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { decode, type Drawing } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";

export const pickFile = () => open({ multiple: false, filters: [{ name: t("drawingFiles"), extensions: ["dxf", "dwg"] }] });

export const openDrawing = async (path: string): Promise<Drawing> => decode(await invoke<ArrayBuffer>("open_drawing", { path }));

/** Öneri: çizimin yanında `<ad>-2000.dwg`; asıl dosyanın üstüne yanlışlıkla yazılmasın. */
export const pickSavePath = (path: string) =>
  save({ defaultPath: path.replace(/\.[^.\\/]*$/, "") + "-2000.dwg", filters: [{ name: t("dwg2000"), extensions: ["dwg"] }] });

export const saveDrawing = (path: string) => invoke<{ written: number; dropped: number }>("save_drawing", { path });

const CODES = ["io", "binary_dxf", "not_drawing", "dwg_version", "dwg_corrupt", "save_io", "too_large"];

/** Rust hatası {code, detail} olarak gelir. */
export function errorText(e: unknown): string {
  const { code, detail } = (e ?? {}) as { code?: string; detail?: string };
  return code && CODES.includes(code) ? t(`error_${code}` as MessageKey, detail) : t("error_unknown", e instanceof Error ? e.message : String(e));
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
