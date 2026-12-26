/** Kullanıcının düzenlediği arayüz: şerit, hızlı erişim çubuğu, sağ tık menüleri, çift tık. Komutlar kimlikleriyle durur. */
import { useSyncExternalStore } from "react";

export interface CustomGroup { title: string; items: string[] }
/** Hazır sekmenin değiştirilmişi (aynı kimlik) ya da kullanıcının sekmesi (`own:…`). */
export interface CustomTab { id: string; title: string; groups: CustomGroup[] }
export type MenuKind = "empty" | "selection";
export interface MenuChange { add: string[]; hide: string[] }
export interface Custom {
  tabs: CustomTab[];
  hidden: string[];
  /** sekmelerin sırası; burada olmayan sonda, kendi sırasında */
  order: string[];
  quick: string[];
  menus: Record<MenuKind, MenuChange>;
  /** nesne türü → komut; türü olmayan düzenleyicisini açar */
  double: Record<string, string>;
}
const NONE: Custom = { tabs: [], hidden: [], order: [], quick: [], menus: { empty: { add: [], hide: [] }, selection: { add: [], hide: [] } }, double: {} };
/** Çift tıkla işi seçilebilen türler; `""` boş yer. */
export const DOUBLE_KINDS = ["", "Text", "MText", "Insert", "LwPolyline", "Line", "Point", "Circle", "Hatch"] as const;
const KEY = "ozellestirme";

const words = (v: unknown): string[] => (Array.isArray(v) ? [...new Set(v.filter((s): s is string => typeof s === "string"))] : []);
const read = (): Custom => {
  try {
    const c = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Custom>;
    const menu = (k: MenuKind): MenuChange => ({ add: words(c.menus?.[k]?.add), hide: words(c.menus?.[k]?.hide) });
    const tabs = (Array.isArray(c.tabs) ? c.tabs : []).filter((k) => typeof k?.id === "string" && typeof k.title === "string" && Array.isArray(k.groups));
    return {
      tabs: tabs.map((k) => ({ id: k.id, title: k.title, groups: k.groups.map((g) => ({ title: String(g?.title ?? ""), items: words(g?.items) })) })),
      hidden: words(c.hidden), order: words(c.order), quick: words(c.quick), menus: { empty: menu("empty"), selection: menu("selection") },
      double: Object.fromEntries(Object.entries(c.double ?? {}).filter(([, v]) => typeof v === "string")),
    };
  } catch {
    return NONE;
  }
};
let current = read();
const listeners = new Set<() => void>();
export const custom = () => current;
export function setCustom(change: Partial<Custom>) {
  current = { ...current, ...change };
  localStorage.setItem(KEY, JSON.stringify(current));
  listeners.forEach((f) => f());
}
export const resetCustom = () => setCustom(NONE);
export const rereadCustom = () => setCustom(read());
export const isCustom = () => JSON.stringify(current) !== JSON.stringify(NONE);
export const useCustom = () => useSyncExternalStore((f) => (listeners.add(f), () => void listeners.delete(f)), custom);

/** Sıraya koyar: `order`'dakiler önce. */
export const ordered = <T extends { id: string }>(list: readonly T[], order: readonly string[]): T[] => {
  const at = (id: string) => (order.includes(id) ? order.indexOf(id) : Infinity);
  return list.map((v, i) => ({ v, i })).sort((a, b) => (at(a.v.id) === at(b.v.id) ? a.i - b.i : at(a.v.id) - at(b.v.id))).map((o) => o.v);
};
