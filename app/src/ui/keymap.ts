/** Kısa adlar ve kısayol tuşları: varsayılanlar, profiller, tuş basışının yazımı. */
import { useSyncExternalStore } from "react";

/** Komut satırındaki kısa adlar. */
const SHORT: Record<string, string> = {
  editSegment: "l", editLine: "pl", editCircle: "c", editArc: "a", editRect: "rec", editRegular: "pol", editHatch: "h", editPoint: "po", editText: "t dt", editMtext: "mt", editDim: "dim", editLeader: "mld", editInsert: "i", editDefine: "b", editPolygon: "pg",
  editDelete: "e", editMove: "m", editCopy: "co cp", editOffset: "o", editTrim: "tr", editExtend: "ex", editMirror: "mi", editRotate: "ro", editScale: "sc", editArray: "ar", editFillet: "f", editExplode: "x", editJoin: "j", editBreak: "br", editSpline: "spl", editEllipse: "el", editCloud: "revcloud", editXline: "xl", editRay: "ray", editStretch: "s", editAlign: "al", editChamfer: "cha", editPline: "pe",
  editMeasure: "di", editArea: "aa", editList: "li", editIdentify: "id", editMatch: "ma",
  layers: "la", pan: "p", zoomWindow: "z", zoomAll: "ze", editUndo: "u", selectQuery: "fi", refs: "xr", refAttach: "xa", print: "plot", printAll: "publish", sheetNew: "layout", groupMake: "g",
  // modül komutları: Türkçe karakterli yazımı da çalışır (`searchKey`)
  surfaceNew: "ucgen", surfacePoints: "ucgennokta", surfaceAdd: "veriekle", surfaceBreak: "kirikhat", surfaceBreakClear: "kirikhatsil", surfaceOuter: "dissinir", surfaceOuterClear: "dissinirsil", surfaceEdge: "kenarsinir", surfaceHole: "delik", surfaceHide: "gizlibolge", surfaceHoleClear: "deliksil", surfaceFit: "aranokta", surfaceDelete: "yuzeysil", surfaceFlip: "kenarcevir", surfaceTriangleAdd: "ucgenekle", surfaceTriangleRemove: "ucgensil", surfaceSimplify: "sadeucgen", surfaceSetZ: "kotduzelt", surfacePointAdd: "noktaekle", surfacePointRemove: "noktasil", surfacePointMove: "noktatasi", surfaceRaise: "yuzeykaydir", surfaceGrade: "egimver", surfaceMerge: "yuzeybirlestir", surfaceRepair: "yuzeyonar", surfaceCheck: "yuzeydenetle", surfaceSuspect: "suphelikot", surfaceCompare: "kontrololcu", surfaceEdits: "duzeltmeler", surfaceContours: "egriaralik", surfaceStyle: "egristil", surfaceHalf: "yarimegri", surfaceLabels: "egrikot", surfaceSmooth: "egriyumusat", surfaceDraw: "egriciz", surfaceSlope: "egimboya", surfaceAspect: "bakiboya", surfaceLevels: "kotboya", surfaceLegend: "lejant", surfaceWater: "suyolu", surfaceStats: "yuzeybilgi", surfaceGo: "yuzeygit", surfaceShow: "yuzeygoster", surfaceSave: "yuzeykaydet", taskVolume: "kubaj", sectionCut: "kesital",
  pointSwap: "eksendegistir", pointShift: "noktaotele", pointRound: "yuvarla", pointRaise: "kotekle", pointDrape: "yuzeydenkot", pointSame: "aynikot", pointTimes: "kotcarp", pointNoLevelSet: "kotsuzkot", pointLevelText: "yazidankot", pointNumber: "numarala", pointAffix: "onek", pointReplace: "addegistir", pointCode: "kodver", pointNameText: "yazidanad", pointOriginal: "ilkolcu", pointCorners: "kosenokta", pointAlong: "cizgidenokta", pointGrid: "izgaranokta", pointTable: "noktatablo", pointTwins: "ciftnokta", pointSameName: "ayniad", pointNoLevel: "kotsuz", pointOdd: "aykirikot", pointCheck: "noktadenetle",
  roadMenu: "yol", roadNew: "yolyeni", roadDraw: "yolciz", roadIp: "some", roadFromLines: "yolcizgi", roadZero: "sifircizgi", roadFit: "guzergahuydur", roadDelete: "yolsil", roadCurve: "kurp", roadCurve2: "ikikurp", roadThrough: "kurpnokta", roadSuper: "dever", roadWidening: "genisletme", roadGrade: "kirmizi", roadVertical: "duseykurp", roadProfile: "boykesit", roadFixLevel: "kotsabit", roadBalance: "yoldenge", roadSection: "tipkesit", roadParts: "kaldirim", roadSlopes: "yolsev", roadLanes: "ekserit", roadDitch: "hendek", roadTypes: "tipler", roadLink: "yolbagla", roadSplit: "yolbol", roadJoin: "yolbirlestir", roadStations: "istasyon", roadCheck: "yoldenetle", roadSight: "gorus", roadOptions: "yolsecenek", roadAsBuilt: "yapilmis", roadVolume: "yolkubaj", roadDepots: "ariyet", roadMass: "kutle", roadPavement: "ustyapi", roadExpropriate: "yolkamulastirma", roadSave: "yolkaydet", roadCross: "enkesit", roadSheets: "yolpafta", junction: "kavsak",
  dig: "kazi", digPick: "kazicizgi", digTrench: "kanalkazi", digParcel: "kaziparsel", digMove: "kazitasi", digCorners: "kosekot", digRaise: "tabankot", digBalance: "dengele", digSlope: "sev", digBench: "palye", digEdge: "kenarsev", digShored: "dikkenar", digRamp: "rampa", digRules: "sevkural", digStep: "kademe", digTable: "kazimiktar", digOne: "kazibir", digSection: "kazikesit", digCheck: "kazidenetle", digSoils: "zemintur", digStages: "asama", digBackfill: "geridolgu", digCommon: "ortakyer", digInterim: "araalim", digRoad: "kaziyol", digHaul: "tasima", digSheets: "kazipafta", digPlan: "kaziplan", digStakes: "kaziaplikasyon", digMesh: "kazimodel", digSave: "kazikaydet",
  utilityDraw: "boru", utilityMove: "bacatasi", utilityTurn: "akiscevir", utilityNode: "baca", utilityPipe: "borubilgi", utilitySewer: "atiksu", utilityStorm: "yagmursuyu", utilityWater: "icmesuyu", utilityFlows: "debi", utilityDrawOut: "sebekeciz", utilityReport: "sebekerapor",
  junctionDraw: "kavsakciz", junctionTable: "kavsaktablo", junctionSetup: "donelada", utilityFreeze: "capsabitle", utilitySave: "sebekeyaz", surveyKnown: "bilinennokta", surveySolve: "olcuhesap", surveyRoute: "poligongecki", cadastre: "parseller", parcelSplit: "ifraz", parcelMerge: "tevhit", parcelTaking: "kamulastir", parcelShares: "hissetablo",
  layerOn: "katmanac", layerFreezePick: "katmandondur", layerLockPick: "katmankilitle", layerMatch: "katmanesle",
};
const KEYS: Record<string, string> = {
  new: "Ctrl+N", open: "Ctrl+O", projectSave: "Ctrl+S", projectSaveAs: "Ctrl+Alt+S", save: "Ctrl+Shift+S", print: "Ctrl+P", tabNext: "Ctrl+Tab", tabPrevious: "Ctrl+Shift+Tab", tabClose: "Ctrl+W",
  editUndo: "Ctrl+Z", editRedo: "Ctrl+Y", selectBack: "Ctrl+Shift+Z", clipCopy: "Ctrl+C", clipCut: "Ctrl+X", editPaste: "Ctrl+V", selectAll: "Ctrl+A", editDelete: "Del", search: "Ctrl+K",
  commandHistory: "F2", modeSnap: "F3", layerIsolateEnd: "F4", layerIsolate: "Shift+F4", veilEnd: "F6", modeMesh: "F7", modeOrtho: "F8", modeGrid: "F9", modePolar: "F10", modeTrack: "F11", modeTip: "F12",
  "panel:side": "Ctrl+1", zoomAll: "Home", zoomPrevious: "Alt+←", zoomNext: "Alt+→",
};
/** Adı ayrılmış, komutu henüz olmayanlar: şartnamenin hangi adımında geleceği. */
export const LATER: Record<string, number> = {};
/** Aynısı tuşlar için. */
export const LATER_KEYS: Record<string, number> = {};

/** Varsayılandan ayrılanlar; boş yazı: kısayolu yok. */
export interface Profile { name: string; short: Record<string, string>; keys: Record<string, string> }
interface Keymap { active: number; profiles: Profile[] }
/** Netcad'in kısayolları henüz elde değil; o profil şimdilik AutoCAD ile aynıdır. */
const START: Keymap = { active: 0, profiles: [{ name: "AutoCAD", short: {}, keys: {} }, { name: "Netcad", short: {}, keys: {} }] };
const STORE = "kisayollar";

export function readProfile(v: unknown): Profile | null {
  const p = v as Partial<Profile> | null;
  const map = (m: unknown): m is Record<string, string> => !!m && typeof m === "object" && Object.values(m).every((s) => typeof s === "string");
  return p && typeof p.name === "string" && p.name.trim() && map(p.short) && map(p.keys) ? { name: p.name.trim(), short: p.short, keys: p.keys } : null;
}
const read = (): Keymap => {
  try {
    const k = JSON.parse(localStorage.getItem(STORE) ?? "null") as Keymap | null;
    const profiles = k?.profiles.map(readProfile).filter((p) => p !== null) ?? [];
    return profiles.length ? { active: profiles[k!.active] ? k!.active : 0, profiles } : START;
  } catch {
    return START;
  }
};
let current = read();
const listeners = new Set<() => void>();
export const keymap = () => current;
export function setKeymap(k: Keymap) {
  current = k;
  localStorage.setItem(STORE, JSON.stringify(k));
  listeners.forEach((f) => f());
}
/** Saklananları yeniden okur (dosyadan alınınca). */
export const rereadKeymap = () => setKeymap(read());
export const useKeymap = () => useSyncExternalStore((f) => (listeners.add(f), () => void listeners.delete(f)), keymap);

/** Komutun geçerli profildeki kısa adı ve tuşu. `keys`: kaydın kendi tuşu (kayıtlı görünüm). */
export function bindings(id: string, keys?: string): { short: string; keys: string } {
  const p = current.profiles[current.active];
  return { short: p.short[id] ?? SHORT[id] ?? "", keys: p.keys[id] ?? KEYS[id] ?? keys ?? "" };
}
export function assign(id: string, what: "short" | "keys", value: string | null) {
  setKeymap({
    ...current,
    profiles: current.profiles.map((p, i) => {
      if (i !== current.active) return p;
      const { [id]: _, ...rest } = p[what];
      return { ...p, [what]: value === null ? rest : { ...rest, [id]: value } };
    }),
  });
}

const NAMES: Record<string, string> = { ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", Delete: "Del", " ": "Space", "+": "Plus" };
/** Basılan tuşun yazımı: "Ctrl+Shift+S". Yalnız değiştirici basıldıysa boş. */
export function chord(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">): string {
  if (/^(Control|Shift|Alt|Meta|AltGraph|Dead|Unidentified)$/.test(e.key)) return "";
  const key = NAMES[e.key] ?? (e.key.length === 1 ? e.key.toLocaleUpperCase("en") : e.key);
  return [e.ctrlKey || e.metaKey ? "Ctrl" : "", e.altKey ? "Alt" : "", e.shiftKey ? "Shift" : "", key].filter(Boolean).join("+");
}
/** Tek başına harf ve rakam komut satırına yazılır; kısayol olamaz. */
export const assignable = (keys: string) => !!keys && !/^(Shift\+)?(.|Space|Enter|Escape|Tab|Backspace|Plus)$/u.test(keys);
