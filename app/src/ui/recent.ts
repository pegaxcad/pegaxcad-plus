/** Son açılan dosyalar; başlangıç ekranında ve Dosya menüsünde. */
import { useSyncExternalStore } from "react";

export interface Recent { path: string; at: number }
const KEY = "sonDosyalar";
const MOST = 12;
const read = (): Recent[] => {
  try {
    const l = JSON.parse(localStorage.getItem(KEY) ?? "[]") as Recent[];
    return Array.isArray(l) ? l.filter((r) => typeof r?.path === "string" && Number.isFinite(r.at)) : [];
  } catch {
    return [];
  }
};
let current = read();
const listeners = new Set<() => void>();
const put = (l: Recent[]) => {
  current = l;
  localStorage.setItem(KEY, JSON.stringify(l));
  listeners.forEach((f) => f());
};
export const remember = (path: string) => put([{ path, at: Date.now() }, ...current.filter((r) => r.path !== path)].slice(0, MOST));
export const forget = (path: string) => put(current.filter((r) => r.path !== path));
export const useRecent = () => useSyncExternalStore((f) => (listeners.add(f), () => void listeners.delete(f)), () => current);
