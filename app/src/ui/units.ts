/** Gösterim birimleri: hesap ve girdiler metredir, yalnız ekrana ve rapora yazılan değer çevrilir. */
import { formatNumber } from "../i18n";

export type Measure = "length" | "area" | "volume";
/** `pegax_project::Units`; `digits`: uzunluk, alan, hacim, açı */
export interface Units { length: string; area: string; volume: string; digits: [number, number, number, number] }
export const METRIC: Units = { length: "m", area: "m2", volume: "m3", digits: [3, 2, 2, 4] };

const FOOT = 0.3048;
/** Birimin adı ve metre karşılığı (alanda m², hacimde m³). */
export const UNIT_LIST: Record<Measure, Record<string, readonly [name: string, size: number]>> = {
  length: { m: ["m", 1], km: ["km", 1000], cm: ["cm", 0.01], mm: ["mm", 0.001], ft: ["ft", FOOT] },
  area: { m2: ["m²", 1], da: ["da", 1000], ha: ["ha", 10_000], km2: ["km²", 1e6], ft2: ["ft²", FOOT ** 2], ac: ["ac", 4046.8564224] },
  volume: { m3: ["m³", 1], ft3: ["ft³", FOOT ** 3], yd3: ["yd³", 0.9144 ** 3] },
};
const ORDER: readonly Measure[] = ["length", "area", "volume"];

/** Açık projeninki; seçilmemişse metre ve her yerin kendi basamağı. */
let current: Units | undefined;
export const setUnits = (u: Units | undefined) => void (current = u);

const of = (kind: Measure) => UNIT_LIST[kind][current?.[kind] ?? ""] ?? Object.values(UNIT_LIST[kind])[0];
export const unitName = (kind: Measure) => of(kind)[0];
/** Birimsiz sayı; sütun başlığında `unitName` durur. */
export const inUnit = (kind: Measure, v: number, digits: number) => formatNumber(v / of(kind)[1], current ? (current.digits[ORDER.indexOf(kind)] ?? digits) : digits);
export const withUnit = (kind: Measure, v: number, digits: number) => `${inUnit(kind, v, digits)} ${unitName(kind)}`;
/** Artı eksi işaretli: "+12.5 m³". */
export const signedUnit = (kind: Measure, v: number, digits: number) => `${v < 0 ? "−" : "+"}${withUnit(kind, Math.abs(v), digits)}`;
/** Açının basamağı. */
export const angleDigits = (digits: number) => current?.digits[3] ?? digits;
