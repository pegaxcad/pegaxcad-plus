/**
 * Modül komutlarının akışı (`docs/v4.md`): komut, istemleri sırayla bekleyen bir işlevdir. İstem, seçim, yakalama,
 * değer girme, bitirme ve önizleme çizim komutlarınınkiyle aynı koddur (`EditPanel.tsx`).
 */
import type { P2 } from "./api";
import type { Sketch } from "./Canvas";

/** Esc ile ya da başka komutla bırakıldı: çizim ve proje komutun başındaki haline döner. */
export class Cancelled extends Error {}

export interface FlowOption { id: string; label: string }
export interface Picked {
  ids: number[];
  /** `Tümü` ile bütünüyle verilen katmanlar; tek tek ya da pencereyle seçilende boş */
  layers: string[];
}
/** İstemin yanıtı: nokta, nesne ya da seçenek; null boş Enter'dır. */
export type Answer<T> = T | { option: string } | null;
export interface Hit { id: number; at: P2; kind: string; layer: string }
export interface Spot { p: P2; z: number | null }
/** Sayı çizimde nasıl gösterilir: iki nokta arası, semt, noktanın kotu ya da gösterilmez. */
export type Measure = "distance" | "angle" | "level" | "none";

export interface Io {
  /** Nesne kümesi. Komuttan önce seçilenler kullanılır, uymayan türler atılıp sayısı yazılır. */
  objects(text: string, o?: { kinds?: readonly string[]; options?: readonly FlowOption[]; start?: Picked; /** seçim değiştikçe */ change?(ids: number[]): void }): Promise<Picked & { option?: string }>;
  /** Tek nesne; seçili tek uygun nesne varsa sorulmaz. */
  object(text: string, o?: { kinds?: readonly string[]; options?: readonly FlowOption[]; fresh?: boolean }): Promise<Answer<Hit>>;
  point(text: string, o?: { options?: readonly FlowOption[]; from?: P2; value?: string; /** yakalama ve ızgara karışmaz: tıklanan yerdeki şey aranır */ free?: boolean }): Promise<Answer<Spot>>;
  /** Boş Enter `value`'yu verir; değer yoksa null. */
  number(text: string, value: number | null, o?: { options?: readonly FlowOption[]; from?: P2; measure?: Measure; digits?: number; /** değer yazıldıkça; anlaşılmıyorsa null */ live?(v: number | null): void; /** sorulan yer */ mark?: P2 }): Promise<Answer<number>>;
  /** Yazı; boş Enter `value`'dur. */
  text(text: string, value: string, o?: { options?: readonly FlowOption[] }): Promise<string>;
  choice(text: string, options: readonly FlowOption[], value: string): Promise<string>;
  /** İmlece bağlı önizleme; null kaldırır. */
  draw(f: ((p: P2 | null) => Sketch) | null): void;
  /** Çizim değişince (hesap bitince) önizlemeyi yeniden çizer. */
  repaint(): void;
  log(text: string, bad?: boolean): void;
  /** Nesneleri kısa süre vurgular. */
  flash(ids: number[]): void;
  /** Uzun iş; Esc beklemeden bırakır. */
  wait<T>(p: Promise<T>): Promise<T>;
}
export type Flow = (io: Io) => Promise<unknown>;

/** Bekleyen istem. */
export interface Request {
  kind: "objects" | "object" | "point" | "number" | "text" | "choice" | "wait";
  text: string;
  options: readonly FlowOption[];
  /** boş Enter'ın değeri, yazılı */
  value: string;
  fallback: unknown;
  kinds?: readonly string[];
  measure?: Measure;
  from?: P2;
  free?: boolean;
  change?(ids: number[]): void;
  live?(v: number | null): void;
  mark?: P2;
  resolve(v: unknown): void;
  reject(e: unknown): void;
}
export const chose = <T extends object>(a: Answer<T>): a is { option: string } => !!a && "option" in a;
export const optionIn = (a: Answer<number>): string => (a && typeof a === "object" ? a.option : "");

const FOLD: Record<string, string> = { ç: "c", ğ: "g", ı: "i", ö: "o", ş: "s", ü: "u", i: "i" };
export const fold = (s: string) => s.toLocaleLowerCase("tr").replace(/[çğıöşü]/g, (c) => FOLD[c]);
/** Seçeneklerin harfleri: adının henüz alınmamış ilk harfi. */
export function lettersOf(options: readonly FlowOption[], taken: readonly string[] = []): string[] {
  const used = new Set(taken.map(fold));
  return options.map((o) => {
    const c = [...o.label.toLocaleLowerCase("tr")].find((c) => /[\p{L}\d]/u.test(c) && !used.has(fold(c))) ?? "";
    used.add(fold(c));
    return c;
  });
}

/** Köşe köşe gösterilen çizgi; `U` son köşeyi alır, `K` kapatır, Enter bitirir. */
export async function path(io: Io, first: string, next: string, o: { min?: number; /** bu sayıya varınca biter */ max?: number; close?: string; undo: string; sketch?: (points: P2[], p: P2 | null) => Sketch; start?: P2; /** başka yol: `option` ile döner */ more?: readonly FlowOption[] }): Promise<{ points: P2[]; z: (number | null)[]; closed: boolean; option?: string } | null> {
  const points: P2[] = o.start ? [o.start] : [];
  const z: (number | null)[] = o.start ? [null] : [];
  const min = o.min ?? 2;
  if (o.sketch) io.draw((p) => o.sketch!(points, p));
  for (;;) {
    const options = [...(points.length ? [{ id: "undo", label: o.undo }] : []), ...(o.close && points.length > 2 ? [{ id: "close", label: o.close }] : []), ...(points.length ? [] : (o.more ?? []))];
    const a = await io.point(points.length ? next : first, { options, from: points.at(-1) });
    if (!a || (chose(a) && a.option === "close")) {
      io.draw(null);
      return points.length >= min ? { points, z, closed: !!a } : null;
    }
    if (chose(a) && a.option !== "undo") return io.draw(null), { points, z, closed: false, option: a.option };
    if (chose(a)) points.pop(), z.pop();
    else if (!points.length || points.at(-1)![0] !== a.p[0] || points.at(-1)![1] !== a.p[1]) points.push(a.p), z.push(a.z);
    if (points.length === o.max) return io.draw(null), { points, z, closed: false };
  }
}
