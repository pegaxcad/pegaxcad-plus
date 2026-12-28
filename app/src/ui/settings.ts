import { useSyncExternalStore } from "react";
import { setLocale, type Locale } from "../i18n";
import { SNAP_KINDS, type Like, type SnapKind } from "./api";
import type { TileSource } from "../render/tiles";

/** Kullanıcının bu bilgisayardaki seçimleri; projeye yazılmaz. */
export interface Settings {
  theme: "dark" | "light";
  /** imleç kolu, ekranın yüzdesi (5–100); 0: 40 piksel */
  cursor: number;
  /** imlecin yanında komut ve yakalama adı */
  badge: boolean;
  /** kilitli katmanın opaklığı, % */
  fade: number;
  /** tekerlek çentiği */
  zoomStep: number;
  /** yakınlaştırma geçişi */
  animate: boolean;
  /** ölçülen ekranda bir milimetredeki CSS pikseli; 0: ölçülmedi (96 dpi sayılır) */
  pxmm: number;
  /** kuzey oku coğrafi kuzeyi gösterir */
  trueNorth: boolean;
  /** kesitte tıklama planı, planda tıklama kesiti kaydırır */
  follow: boolean;
  /** arka plan haritası */
  map: "" | "street" | "satellite";
  /** uydu karolarının adresi: {z}, {x}, {y} */
  satellite: string;
  /** harita paftaya da basılır */
  mapPlot: boolean;
  /** koordinatın durum çubuğundaki ondalık basamağı */
  digits: number;
  angle: "grad" | "degree";
  /** hesapta kullanılan katman kapatılınca: sor, hesapta kalsın, hesaptan çıksın (donsun) */
  hiddenLayer: "ask" | "keep" | "drop";
  /** kısa sağ tık menü açmaz, Enter yerine geçer */
  quickRight: boolean;
  /** seçim kutusunun ve yakalamanın yarı boyu, piksel */
  pickBox: number;
  snapReach: number;
  /** tık yeni seçim başlatır, boş yere tık pencere açmaz (MicroStation); kapalıyken tık ekler (AutoCAD) */
  clickNew: boolean;
  /** bundan çok nesnede tutamak çizilmez */
  gripLimit: number;
  /** tutamakla taşınan köşede birleşen öteki nesneler de gelir */
  shared: boolean;
  /** üst üste nesnelerde tıklayınca liste açılır */
  pickList: boolean;
  /** dolu nesne içinden de seçilir */
  pickFill: boolean;
  /** parsel içine tıklayınca seçilir */
  pickInside: boolean;
  /** benzerini seçte türden başka eşleşmesi gerekenler */
  similarBy: Like[];
  /** açık yakalama türleri */
  snaps: SnapKind[];
  /** yakalama önceliği, önde gelen önce */
  snapOrder: SnapKind[];
  /** ilk tık noktayı gösterir, ikincisi alır */
  tentative: boolean;
  /** kutupsal izlemenin adımı, derece */
  polarStep: number;
  /** blok kütüphanesinin klasörleri */
  blockFolders: string[];
  /** yazım denetiminin dilleri ve kullanıcının sözlüğü */
  spell: ("tr" | "en")[];
  dictionary: string[];
  /** zamanlanmış yedeğin aralığı, dakika; 0: kapalı */
  backup: number;
  /** projenin saklanan yedek sayısı */
  backupKeep: number;
  /** işlem günlüğündeki ad; boşsa işletim sistemindeki kullanıcı */
  who: string;
  /** kritik ayar değişince bildirilir */
  watch: boolean;
  /** ekran etiketleri (`ui/TagsPanel.tsx`): açık olanlar, yazının ekrandaki boyu, kullanıcının takımları */
  tags: TagShow;
  tagSize: number;
  tagsApart: boolean;
  tagSets: { name: string; show: TagShow }[];
  /** seçilen nesne kalın görünür; kalınlığı, piksel */
  thick: boolean;
  thickPx: number;
  /** imlecin çizgisi: kalınlığı (px), görünürlüğü (%), rengi (boş: çizim zeminine göre) */
  cursorWidth: number;
  cursorOpacity: number;
  cursorColor: string;
  pickColor: string;
  /** yakalama işaretinin boyu (px) ve rengi */
  snapMark: number;
  snapColor: string;
  /** yanında yüzey kotu */
  cursorLevel: boolean;
  /** sonsuz imleç yalnız komut sürerken */
  cursorQuiet: boolean;
  /** döndürülmüş görünümde çizimin eksenlerini izler */
  cursorTurn: boolean;
  /** sonsuz imleç kapanınca dönülecek boy */
  cursorBefore: number;
  cursorSets: { name: string; set: Partial<Settings> }[];
}
export const TAGS = ["name", "level", "code", "length", "corner", "bearing", "areaName", "area", "triangle"] as const;
export type TagKind = (typeof TAGS)[number];
/** Açık etiketler (`pegax_edit::Tags`). */
export type TagShow = Record<TagKind, boolean>;
export const tagShow = (...on: TagKind[]) => Object.fromEntries(TAGS.map((k) => [k, on.includes(k)])) as TagShow;
/** İmleç panelinin alanları ve ilk değerleri. */
export const CURSOR_START = {
  cursor: 0, cursorWidth: 1, cursorOpacity: 70, cursorColor: "", pickBox: 6, pickColor: "", snapReach: 10, snapMark: 12, snapColor: "", badge: true, cursorLevel: false, cursorQuiet: false, cursorTurn: true,
} satisfies Partial<Settings>;
/** Varsayılan açık türler ve öncelik (şartname Bölüm 5). */
export const START_SNAPS: SnapKind[] = ["end", "intersection", "node", "insertion", "center", "mid", "quadrant", "perpendicular", "nearest", "extension"];
const DEFAULTS: Settings = { ...CURSOR_START, cursorBefore: 0, cursorSets: [], tags: tagShow(), tagSize: 13, tagsApart: true, tagSets: [], thick: false, thickPx: 4, theme: "dark", fade: 40, zoomStep: 1.25, animate: true, pxmm: 0, trueNorth: true, follow: true, map: "", satellite: "", mapPlot: false, digits: 3, angle: "grad", quickRight: true, clickNew: false, gripLimit: 1000, shared: true, pickList: false, pickFill: false, pickInside: true, similarBy: ["layer"], snaps: START_SNAPS, snapOrder: [...SNAP_KINDS], tentative: false, polarStep: 15, hiddenLayer: "ask", blockFolders: [], spell: ["tr", "en"], dictionary: [], backup: 5, backupKeep: 10, who: "", watch: true };
const KEY = "ayarlar";
const REV = 4;

const read = (): Settings => {
  try {
    const own = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Settings> & { rev?: number };
    // 0.4: kısa sağ tık Enter'dır; eski kullanıcıda bir kez açılır, sonraki seçim kendisinindir
    return { ...DEFAULTS, ...own, ...(own.rev === REV ? {} : { quickRight: true }) };
  } catch {
    return DEFAULTS;
  }
};
let current = read();
const listeners = new Set<() => void>();
const apply = () => void (document.documentElement.dataset.theme = current.theme);
apply();

export const settings = () => current;
export function setSettings(change: Partial<Settings>) {
  current = { ...current, ...change };
  localStorage.setItem(KEY, JSON.stringify({ ...current, rev: REV }));
  apply();
  listeners.forEach((f) => f());
}
/** Varsayılan ayarlar. */
export const START_SETTINGS: Readonly<Settings> = DEFAULTS;
/** Saklananları yeniden okur (dosyadan alınınca). */
export function rereadSettings() {
  current = read();
  setSettings({});
}
/** Dili değiştirir ve arayüzü yeniden çizdirir. */
export function setLanguage(l: Locale) {
  setLocale(l);
  setSettings({});
}
export const useSettings = () => useSyncExternalStore((f) => (listeners.add(f), () => void listeners.delete(f)), settings);

/** 96 dpi: CSS'in milimetresi. */
export const PXMM = 96 / 25.4;
export const pxmm = () => current.pxmm || PXMM;

/** Seçilen arka plan haritası. Hazır uydu kaynağı yoktur: ücretsiz dağıtılabilen bir uydu servisi yok, adresi kullanıcı verir. */
export const mapSource = (s: Settings): TileSource | null =>
  s.map === "street" ? { url: "https://tile.openstreetmap.org/{z}/{x}/{y}.png", credit: "© OpenStreetMap contributors" } : s.map === "satellite" && s.satellite ? { url: s.satellite, credit: "" } : null;
