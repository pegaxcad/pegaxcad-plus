/**
 * Şeridin düzeni (tasarim/v2/ana-ekran.png): hangi komut hangi sekmede, büyük mü küçük mü, hangisinin okunda ne açılır.
 * Komutların kendisi `App.tsx`'teki kayıttadır; burada yalnız kimlikleri durur. `ad:*`, o adla başlayan bütün komutlardır.
 */
import type { MessageKey } from "../i18n";

/** Açılan menünün satırı: komut, ayırıcı ya da iç öbek. */
export type Entry = string | null | { title: MessageKey; sub: string[] };
export interface Item {
  /** komutun kimliği; yoksa düğmenin tamamı menüyü açar */
  id?: string;
  /** şeritteki kısa adı; yoksa komutunki */
  label?: MessageKey;
  /** 32 piksellik simgeyle, üç satır boyunda */
  big?: boolean;
  more?: Entry[];
  icon?: string;
  /** programda henüz karşılığı olmayan iş: düğmesi durur, basılamaz */
  later?: boolean;
}
export interface Group {
  title: MessageKey;
  items: (string | Item)[];
  /** sağ alttaki ok: grubun geri kalanı; tek komutsa doğrudan çalışır */
  rest?: Entry[];
  /** katman ve özellik kutuları */
  boxes?: boolean;
}
export interface Tab { id: string; title: MessageKey; groups: Group[]; /** yalnız uygun nesne seçiliyken durur */ context?: boolean }

const big = (id: string, more?: Entry[], label?: MessageKey): Item => ({ id, big: true, more, label });
const as = (id: string, label: MessageKey, more?: Entry[]): Item => ({ id, label, more });
const later = (label: MessageKey, icon: string, large = false): Item => ({ label, icon, later: true, big: large });

const FENCE: Entry[] = ["editFencePolygon", "editFenceCircle", "editFenceLine", "editFenceObject", null, "fenceSelect", "editFenceCopy", "editFenceMove", "fenceDelete", "fenceExport", null, "fenceSave", "fenceClear", "fence:*", "fenceForget:*"];
const LAYERS: Entry[] = ["layerIsolateFade", "layerIsolateEnd", null, "layerCurrent", "layerRename", "layerMerge", null, "layerStateSave", "layerState:*", null, "standardShow", "standardFix", "standardSelect"];
const VEIL = ["veilOnly", "veilHide", "veilEnd"];
const REFS: Group = { title: "refs", items: [big("refs"), "refAttach", as("refReloadAll", "ribbonReload")] };
const WALL = later("laterWall", "istinat", true);
const FOOTING = later("laterFooting", "temel");
const CULVERT = later("laterCulvert", "menfez");
const EARTH: Group = { title: "groupEarth", items: [big("taskVolume", undefined, "explorerVolume"), big("pit", undefined, "ribbonPit"), as("grading", "ribbonGrading"), as("sectionCut", "ribbonSection")] };

export const TABS: Tab[] = [
  { id: "home", title: "tabHome", groups: [
    { title: "menuSelection", items: [
      big("editSelect", ["selectAll", "selectBack", "similarChoose", null, "clipCopy", "clipCut", "editPaste", "editDelete", null, { title: "querySaved", sub: ["query:*"] }, { title: "sets", sub: ["set:*"] }, { title: "groups", sub: ["groupMake", "groupBreak", "group:*"] }, { title: "macros", sub: ["macroRecord", "macroStop", "macro:*", "macroDelete:*"] }, null, "historyOpen", "journal"]),
      as("editFenceRect", "fence", FENCE), as("selectQuery", "ribbonQuery"), "selectSimilar",
    ] },
    { title: "tabDraw", rest: ["styles"], items: [
      big("editSegment", ["editXline", "editRay"]), big("editLine", ["editPolygon", "editSpline", "editCloud", null, "editPline"]),
      { id: "editCircle", more: ["editEllipse"] }, { id: "editArc", more: ["editSpline"] }, { id: "editRect", more: ["editRegular", "editPolygon"] },
      { id: "editHatch", more: ["orderHatches"] }, { id: "editPoint", more: ["taskImport", "pointGroup"] }, { id: "editText", more: ["editMtext", "editTable", null, "textFind", "textSpell"] },
    ] },
    { title: "menuChange", rest: ["editScale", "editAlign", "editParallel", "editTransform", null, "editAddVertex", "editPline", "editExplode", null, "editLock", "editUnlock", null, "cleanDrawing"], items: [
      big("editMove"), "editCopy", "editRotate", "editMirror",
      as("editOffset", "ribbonOffset"), { id: "editTrim", more: ["editBreak", "editSplit"] }, { id: "editExtend", more: ["editCorner", "editJoin"] },
      as("editFillet", "ribbonFillet", ["editChamfer"]), "editStretch", { id: "editArray", more: ["arrayBreak"] },
    ] },
    { title: "groupNotes", rest: ["styles", "drawingScale", null, "paperOn", "paperOff", null, "editPin", "noteUnpin", "notesBroken", "noteReconnect"], items: [
      big("editDim", [{ title: "dimKinds", sub: ["dim:*"] }, "dimEdges", null, "editLeader", "editLeg"]),
      "editMeasure", as("editSymbol", "ribbonLevel"), as("labelAll", "ribbonLabel", ["labelAreas", "labelLevels", "declutter"]),
    ] },
    { title: "groupLayers", boxes: true, rest: [...LAYERS, null, ...VEIL], items: [big("layers"), as("layerIsolate", "menuIsolate"), as("layerOfSelection", "ribbonCurrent"), "editMatch"] },
    { title: "menuBlock", rest: ["blockOpen", "blockClose", "blockDiscard", null, "attributeTable"], items: [big("editInsert", ["blocks", "blockOpen"]), as("editDefine", "ribbonMake"), "editAttribute", as("blocks", "ribbonLibrary")] },
    { title: "tabBuild", rest: ["roadMenu", "utilityView", "junction", "template"], items: [WALL, big("pit", ["grading", "taskVolume"], "ribbonPit"), FOOTING, CULVERT, as("sectionCut", "ribbonSection")] },
    { title: "groupQuantity", rest: ["taskArea", "stakeList", "taskExport"], items: [{ label: "groupQuantity", icon: "metraj", big: true, more: ["taskVolume", "roadMenu", "utilityView", "pit", "grading"] }, big("compare", undefined, "ribbonCompare")] },
  ] },
  { id: "draw", title: "tabDraw", groups: [
    { title: "groupLines", items: [big("editSegment"), big("editLine"), "editPolygon", "editRect", "editRegular", "editCircle", "editArc", "editEllipse", as("editSpline", "ribbonSpline"), as("editCloud", "ribbonCloud"), as("editPline", "ribbonPline")] },
    { title: "groupMarkers", items: ["editPoint", "editHatch", "editXline", "editRay"] },
    { title: "groupTransform", items: [big("editMove"), "editCopy", "editRotate", "editScale", "editMirror", "editStretch", "editAlign", "editArray", "editParallel", as("arrayBreak", "ribbonArrayBreak")] },
    { title: "groupShape", rest: ["editMatch", null, "editLock", "editUnlock", null, "editPin", "noteUnpin", null, "cleanDrawing"], items: [as("editOffset", "ribbonOffset"), "editTrim", "editExtend", as("editFillet", "ribbonFillet"), "editChamfer", as("editCorner", "ribbonCorner"), "editSplit", "editBreak", "editAddVertex", "editJoin", "editExplode", "editDelete"] },
    { title: "groupWriting", rest: ["styles", "drawingScale", "paperOn", "paperOff"], items: [big("editText"), as("editMtext", "ribbonMtext"), "editTable", as("textFind", "ribbonFind"), as("textSpell", "ribbonSpell"), as("styles", "ribbonStyles"), as("editSymbol", "ribbonSymbol")] },
    { title: "groupNotes", rest: ["editLeg", "declutter", "notesBroken", "noteReconnect"], items: [big("editDim", [{ title: "dimKinds", sub: ["dim:*"] }]), as("dimEdges", "ribbonEdges"), as("editLeader", "ribbonLeader"), as("labelAll", "ribbonLabel"), as("labelAreas", "ribbonAreas"), as("labelLevels", "ribbonLevels")] },
    { title: "groupOrder", items: [as("orderFront", "ribbonFront"), as("orderBack", "ribbonBack"), as("editAbove", "ribbonAbove"), as("orderHatches", "ribbonHatches"), as("orderTexts", "ribbonTexts")] },
    { title: "groupClipboard", items: [as("editPaste", "menuPaste"), as("clipCopy", "menuCopy"), "clipCut"] },
  ] },
  { id: "map", title: "tabMap", groups: [
    { title: "groupData", items: [big("taskImport", undefined, "ribbonImport"), big("taskExport"), as("coords", "ribbonCoords"), as("editTransform", "ribbonHelmert"), "pointGroup"] },
    { title: "groupField", items: [big("survey"), "stakeList", "editStakeout"] },
    { title: "cadastre", items: [big("cadastre"), as("taskArea", "ribbonParcelArea"), as("labelAreas", "ribbonAreas"), as("quickSplit", "quickSplit")] },
    { title: "groupMeasuring", items: ["editMeasure", "editArea", "editAzimuth", "editAngle", "editAround", "editIdentify", "editList", "calculator"] },
    { title: "groupMap", items: ["mapNone", "mapStreet", "mapSatellite"] },
    REFS,
  ] },
  { id: "terrain", title: "terrain", groups: [
    { title: "ribbonModel", items: [big("terrain"), big("solid")] },
    EARTH,
    { title: "groupHeights", items: [as("labelLevels", "ribbonLevels"), as("editSymbol", "ribbonLevel"), as("show_heights", "show_heights")] },
    { title: "groupSolid", rest: ["solidView_northEast", "solidView_southEast", "solidView_southWest", "solidView_northWest"], items: ["solidView_top", "solidView_north", "solidView_south", "solidView_east", "solidView_west"] },
  ] },
  { id: "build", title: "tabBuild", groups: [
    { title: "groupStructures", items: [WALL, FOOTING, CULVERT] },
    EARTH,
    { title: "terrainSection", items: ["template"] },
  ] },
  { id: "road", title: "roadMenu", groups: [
    { title: "groupDesign", items: [big("roadMenu"), big("junction")] },
    { title: "terrainSection", items: [as("sectionCut", "ribbonSection"), "template", as("sheetAlong", "ribbonAlong")] },
    { title: "groupStake", items: ["stakeList"] },
  ] },
  { id: "utility", title: "utility", groups: [
    { title: "ribbonNetwork", items: [big("utilityView", undefined, "ribbonNetwork"), as("utility", "ribbonNetworkCalc")] },
    { title: "terrainSection", items: [as("sectionCut", "ribbonSection"), "stakeList"] },
  ] },
  { id: "quantity", title: "tabQuantity", groups: [
    { title: "groupQuantity", items: [big("taskVolume", undefined, "explorerVolume"), as("pit", "ribbonPit"), as("grading", "ribbonGrading"), as("roadMenu", "explorerRoad"), as("utilityView", "ribbonNetwork"), as("taskArea", "ribbonParcelArea")] },
    { title: "groupClaim", items: [later("laterItems", "poz"), later("laterClaim", "hakedis")] },
    { title: "groupDifference", items: [big("compare", undefined, "ribbonCompare"), "taskExport", "editTable"] },
  ] },
  { id: "sheet", title: "plot", groups: [
    { title: "sheetList", rest: ["sheetRename", "sheetCopy", "sheetLeft", "sheetRight", null, "sheetRemove"], items: [big("sheetNew"), as("plot", "ribbonPlan"), as("sheetTiles", "ribbonTiles"), as("sheetAlong", "ribbonAlong"), "sheetContents", as("sheetCopy", "menuCopy"), as("sheetRemove", "editDelete")] },
    { title: "groupOutput", items: [big("print"), "printAll", as("printStop", "batchStop"), "template"] },
    REFS,
  ] },
  { id: "view", title: "menuView", groups: [
    { title: "groupZoom", rest: ["zoomScale", "viewTurn"], items: [big("zoomAll", undefined, "menuZoomAll"), as("zoomWindow", "ribbonWindow"), as("zoomSelected", "ribbonSelected"), "pan", as("zoomPrevious", "ribbonPrevious"), as("zoomNext", "ribbonNext"), "viewNorth"] },
    { title: "groupPanes", items: ["panes_1", "panes_2", "panes_3", "panes_4"] },
    { title: "groupShown", items: ["show_weights", "show_fills", "show_texts", "show_numbers", "show_heights", as("modeMesh", "modeGrid")] },
    { title: "groupVeil", items: [as("veilOnly", "menuIsolate"), as("veilHide", "menuHide"), "veilEnd"] },
    { title: "views", items: ["viewSave", { id: "viewsManage", more: ["view:*"] }, { label: "axis", icon: "eksen-tasi", more: ["axis_align", "axis_move", "axis_clear"] }] },
    { title: "workspaces", items: [{ label: "ribbonLayouts", icon: "calisma-alani", more: ["workMap", "workVolume", "workRoad", "workUtility", null, "workspace:*", "workspaceDelete:*"] }, as("workspaceSave", "ribbonLayoutSave"), { label: "panels", icon: "paneller", more: ["panel:*", null, "window:*", null, "layoutReset"] }] },
    { title: "groupModes", items: [{ label: "groupModes", icon: "durum-yakalama", more: ["modeSnap", "modeTrack", "modeOrtho", "modePolar", "modeGrid", "modeMesh", "modeTip", "modeGroups"] }, "commandHistory", "search"] },
    { title: "groupProgram", items: ["settings", "customize", "extensions"] },
  ] },
  { id: "parcel", title: "wordParcel", context: true, groups: [
    { title: "wordParcel", items: [big("cadastre"), as("quickSplit", "quickSplit"), as("quickArea", "quickArea"), "editLabelLengths", as("editOffset", "ribbonOffset"), as("quickVolume", "quickVolume")] },
    { title: "groupTransform", items: [big("editMove"), "editCopy", "editRotate", "editDelete"] },
    { title: "menuView", items: [as("zoomSelected", "ribbonSelected"), as("veilOnly", "menuIsolate")] },
  ] },
];
/** Eski sekmelerin yeni karşılıkları: kayıtlı çalışma alanları için. */
export const RENAMED: Record<string, string> = { note: "draw", change: "home", calc: "terrain", modules: "utility" };
/** Dosya düğmesinin menüsünde, dosya işlerinden sonra gelenler. */
export const FILE_MORE: Entry[] = [null, "settings", "customize", "extensions", "ext:*", "settingsExport", "settingsImport", null, "search", "helpShortcuts", "helpAbout"];
/** Başlıktaki sabit düğmeler. */
export const QUICK = ["open", "projectSave", "editUndo", "editRedo", "print"];
