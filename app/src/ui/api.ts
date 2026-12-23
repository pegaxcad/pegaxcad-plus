import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { decode, type Drawing } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";

export const pickFile = () => open({ multiple: false, filters: [{ name: t("dxfFiles"), extensions: ["dxf"] }] });

export const openDrawing = async (path: string): Promise<Drawing> => decode(await invoke<ArrayBuffer>("open_drawing", { path }));

/** Rust hatası {code, detail} olarak gelir. */
export function errorText(e: unknown): string {
  const { code, detail } = (e ?? {}) as { code?: string; detail?: string };
  const key = `error_${code}` as MessageKey;
  return code === "io" || code === "binary_dxf" || code === "not_dxf" ? t(key, detail) : t("error_unknown", e instanceof Error ? e.message : String(e));
}

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
