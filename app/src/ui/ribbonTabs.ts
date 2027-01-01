/**
 * Şeridin düzeni (`docs/v4.md`): hangi komut hangi sekmede, büyük mü küçük mü, hangisinin okunda ne açılır.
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
  /** yazısı yalnız ipucunda */
  bare?: boolean;
  /** programda henüz karşılığı olmayan iş: düğmesi durur, basılamaz */
  later?: boolean;
}
export interface Group {
  title: MessageKey;
  items: (string | Item)[];
  /** sağ alttaki ok: grubun geri kalanı; tek komutsa doğrudan çalışır */
  rest?: Entry[];
  /** katman ya da renk, kalınlık ve çizgi tipi kutuları */
  boxes?: "layer" | "look";
  /** her genişlikte yalnız simge (tasarım 14): modül düğmelerine yer kalır */
  icons?: boolean;
}
export interface Tab { id: string; title: MessageKey; groups: Group[] }

const big = (id: string, more?: Entry[], label?: MessageKey): Item => ({ id, big: true, more, label });
const as = (id: string, label: MessageKey, more?: Entry[]): Item => ({ id, label, more });
const bare = (id: string, more?: Entry[]): Item => ({ id, more, bare: true });
const later = (label: MessageKey, icon: string, large = false): Item => ({ label, icon, later: true, big: large });

const LAYERS: Entry[] = ["layerIsolateFade", "layerIsolateEnd", null, "layerCurrent", "layerRename", "layerMerge", null, "layerStateSave", "layerState:*", null, "standardShow", "standardFix", "standardSelect", null, "layerFreezePick", "layerLockPick", "layerOn"];
const WALL = later("laterWall", "istinat", true);
const FOOTING = later("laterFooting", "temel");
const CULVERT = later("laterCulvert", "menfez");

/* Giriş */
const DRAW: Group = { title: "tabDraw", rest: ["editPolygon", "editRegular", "editEllipse", "editSpline", "editCloud", null, "editXline", "editRay", null, "editPline"], items: [
  big("editSegment", undefined, "ribbonLine"), big("editLine", undefined, "ribbonPolyline"), big("editCircle", ["editCircle", "editEllipse"]), big("editArc", ["editArc", "editSpline"]),
  bare("editRect", ["editRect", "editRegular", "editPolygon"]), bare("editHatch", ["editHatch", "orderHatches"]), bare("editPoint", ["editPoint", "pointCorners", "pointAlong", "pointGrid"]),
] };
const FIX: Entry[] = ["editLock", "editUnlock", null, "editTransform", "cleanDrawing"];
const CHANGE: Group = { title: "menuChange", rest: ["editAlign", "editParallel", "editCorner", null, "editSplit", "editBreak", "editAddVertex", "editPline", "editJoin", null, { title: "groupOrder", sub: ["orderFront", "orderBack", "editAbove", "orderHatches", "orderTexts"] }, null, ...FIX], items: [
  "editMove", "editCopy", "editStretch", "editRotate", "editMirror", "editScale",
  { id: "editTrim", more: ["editTrim", "editExtend"] }, as("editFillet", "ribbonFillet", ["editFillet", "editChamfer", "editCorner"]), { id: "editArray", more: ["editArray", "arrayBreak"] },
  bare("editDelete"), bare("editExplode"), bare("editOffset", undefined),
] };
const DIMS: Entry[] = ["editDim", "dim:*", null, "dimEdges"];
const HOMENOTE: Group = { title: "tabNote", rest: ["styles", "textFind", "textSpell", "labelAll", "editSymbol"], items: [
  big("editText", ["editText", "editMtext"]), big("editDim", DIMS, "ribbonDim"), as("dim:linear", "ribbonLinear", ["dim:*"]), as("editLeader", "ribbonLeader", ["editLeader", "editLeg"]), "editTable",
] };
const LAYER: Group = { title: "groupLayers", boxes: "layer", rest: LAYERS, items: [
  big("layers", undefined, "ribbonLayerProps"), bare("layerOn"), bare("layerIsolate", undefined), bare("layerFreezePick"), bare("layerLockPick"), as("layerOfSelection", "ribbonCurrent"), as("layerMatch", "ribbonLayerMatch"),
] };
const HOMEBLOCK: Group = { title: "menuBlock", rest: ["blocks", null, "blockOpen", "blockClose", "blockDiscard"], items: [big("editInsert", ["editInsert", "blocks"]), as("editDefine", "ribbonMake"), as("blockOpen", "ribbonBlockEdit"), as("editAttribute", "ribbonAttribute", ["editAttribute", "attributeTable"])] };
const LOOKS: Group = { title: "properties", boxes: "look", rest: ["panel:side", null, "show_weights"], items: [big("editMatch", undefined, "ribbonMatch")] };
const PICKS: Entry[] = ["selectAll", "selectBack", "similarChoose", null, { title: "fence", sub: ["editFenceRect", "editFencePolygon", "editFenceCircle", "editFenceLine", "editFenceObject", "fenceSelect", "editFenceCopy", "editFenceMove", "fenceDelete", "fenceExport", "fenceSave", "fenceClear", "fence:*", "fenceForget:*"] }, "editSelect", null, { title: "querySaved", sub: ["query:*"] }, { title: "sets", sub: ["set:*"] }, { title: "groups", sub: ["groupBreak", "group:*"] }, null, "quickArea", "quickVolume", "calculator"];
const TOOLS: Group = { title: "groupTools", rest: PICKS, items: [
  big("editMeasure", ["editMeasure", "editArea", "editAzimuth", "editAngle", "editAround", "editIdentify", "editList"], "ribbonMeasure"), "selectSimilar", as("selectQuery", "ribbonQuick"), as("groupMake", "ribbonGroup"),
] };
const CLIP: Group = { title: "groupClipboard", items: [big("editPaste", undefined, "menuPaste"), bare("clipCut"), bare("clipCopy")] };

const ORDER: Group = { title: "groupOrder", items: [as("orderFront", "ribbonFront"), as("orderBack", "ribbonBack"), as("editAbove", "ribbonAbove"), as("orderHatches", "ribbonHatches"), as("orderTexts", "ribbonTexts")] };
const WRITING: Group = { title: "groupWriting", rest: ["drawingScale", "paperOn", "paperOff"], items: [big("editText"), as("editMtext", "ribbonMtext"), "editTable", as("textFind", "ribbonFind"), as("textSpell", "ribbonSpell"), as("styles", "ribbonStyles"), as("editSymbol", "ribbonSymbol")] };
const NOTES: Group = { title: "groupNotes", rest: ["editLabelLengths", null, "editPin", "noteUnpin", null, "notesBroken", "noteReconnect"], items: [big("editDim", DIMS), as("dimEdges", "ribbonEdges"), as("editLeader", "ribbonLeader"), "editLeg", as("labelAll", "ribbonLabel"), as("labelAreas", "ribbonAreas"), as("labelLevels", "ribbonLevels"), "declutter"] };
const BLOCK: Group = { title: "menuBlock", rest: ["blockOpen", "blockClose", "blockDiscard", null, "attributeTable"], items: [big("editInsert", ["editInsert", "blocks", "codesPlace", "blockOpen"]), as("editDefine", "ribbonMake"), "editAttribute", as("blocks", "ribbonLibrary")] };
const REFS: Group = { title: "refs", items: [big("refs"), "refAttach", as("refReloadAll", "ribbonReload")] };
const VIEW: Tab = { id: "view", title: "menuView", groups: [
  { title: "groupZoom", rest: ["zoomScale", "viewTurn"], items: [big("zoomAll", undefined, "menuZoomAll"), as("zoomWindow", "ribbonWindow"), as("zoomSelected", "ribbonSelected"), "pan", as("zoomPrevious", "ribbonPrevious"), as("zoomNext", "ribbonNext"), "viewNorth"] },
  { title: "panels", items: [as("panel:side", "properties"), as("panel:layers", "layers"), as("panel:explorer", "explorer"), { label: "panels", icon: "paneller", more: ["panel:*", null, "window:*", null, "layoutReset"] }] },
  { title: "groupCursor", items: [big("cursor", ["cursor", "cursorSet:*"]), "cursorEndless", "modeSnap", "modeTip"] },
  { title: "groupTags", rest: ["tag_*"], items: [big("tags", ["tags", "tagSet:*"]), "show_weights", "thickPicked"] },
  { title: "groupVeil", items: [big("veilOnly", undefined, "menuIsolate"), as("veilHide", "menuHide"), "veilEnd"] },
  { title: "groupPanes", items: ["panes_1", "panes_2", { id: "panes_3", more: ["panes_3", "panes_4"] }] },
  { title: "groupSolid", items: ["solid", { label: "solidViews", icon: "bakis", more: ["solidView_*", null, "solidSetup", "solidWindow"] }, { label: "axis", icon: "eksen-tasi", more: ["axis_align", "axis_move", "axis_clear"] }] },
  { title: "groupShown", items: ["show_fills", "show_texts", as("modeMesh", "modeGrid"), "show_numbers", "show_heights"] },
  { title: "views", items: ["viewSave", { id: "viewsManage", more: ["viewsManage", "view:*"] }] },
  { title: "groupMap", items: ["mapNone", "mapStreet", "mapSatellite"] },
  { title: "groupModes", items: [{ label: "groupModes", icon: "durum-yakalama", more: ["modeSnap", "modeTrack", "modeOrtho", "modePolar", "modeGrid", "modeMesh", "modeTip", "modeGroups"] }] },
] };
const MANAGE: Tab = { id: "manage", title: "tabManage", groups: [
  { title: "groupProgram", items: [big("settings"), "customize", "extensions", "settingsExport", "settingsImport", "packages"] },
  { title: "workspaces", items: [{ label: "ribbonLayouts", icon: "calisma-alani", more: ["spaceSite", "spaceDraw", null, "workMap", "workVolume", "workRoad", "workUtility", null, "workspace:*", "workspaceDelete:*"] }, as("workspaceSave", "ribbonLayoutSave"), "layoutReset"] },
  { title: "groupFiles", items: ["fileCheck", "cleanDrawing", "backups"] },
  { title: "groupDifference", items: [big("compare", ["compare", "compareTable"], "ribbonCompare")] },
  { title: "groupHistory", items: ["historyOpen", "journal", "commandHistory"] },
  { title: "macros", items: ["macroRecord", "macroStop", { label: "macros", icon: "makro", more: ["macro:*", "macroDelete:*"] }] },
] };
const OUTPUT: Tab = { id: "output", title: "tabOutput", groups: [
  { title: "sheetList", rest: ["sheetRename", "sheetCopy", "sheetLeft", "sheetRight", null, "sheetPort", "sheetPortRing", "sheetText", "sheetSetup", "sheetTitles", null, "sheetRemove"], items: [big("sheetNew"), as("plot", "ribbonPlan"), as("sheetTiles", "ribbonTiles"), as("sheetAlong", "ribbonAlong"), "sheetContents", as("sheetCopy", "menuCopy"), as("sheetRemove", "editDelete")] },
  { title: "groupOutput", items: [big("print"), "printAll", as("printStop", "batchStop"), "template"] },
  { title: "groupSend", items: [big("taskExport"), "save"] },
] };

const PART_FILES: Entry[] = ["save", "taskExport"];
/** Modül sekmeleri; yolun sırası iş sırasıdır: proje, güzergâh, yatay geometri, profil, platform, dever, şev ve hendek, kübaj, denetim, çıktı. */
const MODULES: Tab[] = [
  { id: "point", title: "wordPoint", groups: [
    { title: "groupCreate", rest: ["pointOriginal"], items: [big("editPoint", ["editPoint", "pointCorners", "pointAlong", "pointGrid"], "ribbonPut"), big("pointTable"), as("taskImport", "ribbonList"), as("taskExport", "ribbonPointSave"), "points"] },
    { title: "groupCoordinates", items: [big("pointSwap"), "pointShift", "pointRound", { id: "editTransform", label: "ribbonHelmert", more: ["editTransform", "coords"] }] },
    { title: "groupLevel", rest: ["pointTimes", "pointNoLevelSet"], items: [big("pointRaise"), "pointDrape", "pointSame", "pointLevelText"] },
    { title: "groupNames", rest: ["pointNameText"], items: [big("pointNumber"), "pointAffix", "pointReplace", "pointCode"] },
    { title: "groupPickCheck", items: [big("pointCheck"), "pointTwins", "pointNoLevel", { id: "pointGroup", more: ["pointGroup", "pointSameName", "pointOdd"] }] },
    { title: "groupTags", items: ["tag_name", "tag_level", "tagsDraw"] },
    { title: "survey", items: [big("survey"), "surveySolve", "surveyRoute", "surveyKnown", "stakeList", "editStakeout"] },
    { title: "cadastre", items: [big("cadastre"), { id: "parcelSplit", more: ["parcelSplit", "parcelMerge"] }, { id: "parcelTaking", more: ["parcelTaking", "parcelArrange", "parcelShares"] }, "parcelSettings", as("taskArea", "ribbonParcelArea"), as("quickSplit", "quickSplit")] },
  ] },
  { id: "surface", title: "ribbonSurfaces", groups: [
    { title: "groupCreate", rest: ["surfacePoints", "surfaceDelete", "surfaceEdge", "surfaceFit", null, "terrain"], items: [big("surfaceNew", undefined, "ribbonBuild"), big("surfaceAdd", ["surfaceAdd", "surfacePoints"]), { id: "surfaceBreak", more: ["surfaceBreak", "surfaceBreakClear"] }, { id: "surfaceOuter", more: ["surfaceOuter", "surfaceEdge", "surfaceOuterClear"] }, { id: "surfaceHole", more: ["surfaceHole", "surfaceHide", "surfaceHoleClear"] }] },
    { title: "groupTriangles", rest: ["surfaceEdits"], items: [big("surfaceFlip"), "surfaceTriangleAdd", "surfaceTriangleRemove", "surfaceSimplify"] },
    { title: "groupLevels", rest: ["surfaceEdits"], items: [big("surfaceSetZ"), "surfacePointAdd", "surfacePointRemove", "surfacePointMove", "surfaceRaise", "surfaceGrade", "surfaceMerge"] },
    { title: "groupCheck", rest: ["surfaceSuspect", "surfaceCompare", "surfaceEdits"], items: [big("surfaceRepair"), big("surfaceCheck", ["surfaceCheck", "surfaceSuspect", "surfaceCompare", "surfaceEdits"])] },
    { title: "groupContours", rest: ["surfaceStyle"], items: [big("surfaceContours", ["surfaceContours", "surfaceHalf", "surfaceStyle"]), { id: "surfaceLabels", more: ["surfaceLabels", "surfaceStyle"] }, "surfaceSmooth", "surfaceDraw"] },
    { title: "tabAnalyze", rest: ["surfaceLegend"], items: [big("surfaceSlope", ["surfaceSlope", "surfaceAspect", "surfaceLevels"]), { id: "surfaceLevels", more: ["surfaceLevels", "surfaceLegend"] }, "surfaceAspect", "surfaceWater"] },
    { title: "groupCompute", rest: ["surfaceShow", "surfaceGo", null, "pit", "grading"], items: [big("taskVolume", ["taskVolume", "pit", "grading"], "ribbonVolume"), as("sectionCut", "ribbonSection"), "surfaceStats", as("solid", "ribbonSolid"), "surfaceGo", "surfaceShow"] },
    { title: "groupOutput", items: [big("surfaceSave", ["surfaceSave", ...PART_FILES], "dialogSave")] },
  ] },
  { id: "road", title: "ribbonRoad", groups: [
    { title: "roadStepProject", rest: ["roadImport", "roadRoutes", "roadDelete", null, ...PART_FILES], items: [big("roadMenu", undefined, "ribbonRoadProps"), "roadNew", "roadSave"] },
    { title: "roadStepRoute", rest: ["roadFit", "roadZero", "roadStations"], items: [big("roadDraw"), "roadIp", as("roadFromLines", "ribbonFromLines")] },
    { title: "roadStepCurve", rest: ["roadCurve2", "roadThrough"], items: [big("roadCurve", undefined, "roadStepCurve")] },
    { title: "roadStepProfile", rest: ["roadBalance"], items: [big("roadProfile"), as("roadGrade", "roadVerticalGeometry"), "roadVertical", "roadFixLevel"] },
    { title: "roadStepPlatform", rest: ["roadParts", "roadPavement"], items: [big("roadSection"), "roadTypes", "roadLanes"] },
    { title: "roadStepSuper", items: ["roadSuper", as("roadWidening", "ribbonWiden")] },
    { title: "roadStepSlope", items: ["roadSlopes", "roadDitch"] },
    { title: "roadStepVolume", items: [big("roadVolume"), as("roadMass", "roadStepMass"), as("roadDepots", "ribbonDepots"), as("roadCross", "roadCross", ["roadCross", "template"])] },
    { title: "junction", rest: ["junctionSetup", "junctionDraw"], items: [{ id: "junction", label: "junction", more: ["junction", "junctionTable", "junctionSetup", "junctionDraw"] }, "roadLink", { id: "roadSplit", more: ["roadSplit", "roadJoin"] }] },
    { title: "groupCheck", icons: true, items: ["roadCheck", "roadSight", { id: "roadOptions", more: ["roadOptions", "roadAsBuilt"] }] },
    { title: "groupOutput", icons: true, items: ["roadSheets", "stakeList", "solid", "roadExpropriate"] },
  ] },
  { id: "dig", title: "tabDig", groups: [
    { title: "groupDigArea", items: [big("dig", ["dig", "digTrench", "digParcel"], "tabDig"), big("digPick"), as("editLine", "digDrawLine"), as("editRect", "editRect"), "digMove"] },
    { title: "groupLevel", rest: ["digLevels"], items: [big("digCorners"), "digRaise", "digBalance"] },
    { title: "groupSlope", rest: ["digRules", "digShape", "digStep"], items: [big("digSlope", ["digSlope", "digRules"]), "digBench", big("digEdge"), "digShored", "digRamp"] },
    { title: "groupCheck", items: [big("digTable", ["digTable", "digOne"], "explorerVolume"), big("digSection"), "digCheck", as("solid", "ribbonSolid"), "digSoils"] },
    { title: "groupStage", items: ["digStages", "digBackfill", "digCommon", "digInterim", "digRoad", "digHaul"] },
    { title: "groupOutput", items: [big("digSheets", ["digSheets", "digPlan"]), "digStakes", "digMesh", { id: "digSave", more: ["digSave", "partAdd", ...PART_FILES] }] },
    { title: "groupClaim", items: [later("laterItems", "poz"), later("laterClaim", "hakedis")] },
    { title: "tabBuild", items: [WALL, FOOTING, CULVERT] },
  ] },
  { id: "utility", title: "ribbonNetwork", groups: [
    { title: "utilityRun", items: [big("utilityDraw", undefined, "utilityDrawShort"), "utilityMove", "utilityTurn", "utilityNode", "utilityPipe"] },
    { title: "groupKind", items: ["utilitySewer", "utilityStorm", "utilityWater"] },
    { title: "groupCompute", items: [big("utility", undefined, "utilityOpen"), big("utilityView"), "utilityFlows", "utilityProfile", "utilityFreeze"] },
    { title: "groupOutput", items: ["utilityDrawOut", "utilityReport", "utilitySave", as("solid", "ribbonSolid")] },
  ] },
];
/** Şerit: bütün sekmeler hep durur, seçim sekmeyi değiştirmez. Çıktı ile Nokta arasında ayırıcı vardır (`MODULE_TABS`). */
export const TABS: Tab[] = [
  { id: "home", title: "tabHome", groups: [DRAW, CHANGE, HOMENOTE, LAYER, HOMEBLOCK, LOOKS, TOOLS, CLIP] },
  { id: "insert", title: "tabInsert", groups: [
    BLOCK, REFS,
    { title: "groupData", items: [big("taskImport", undefined, "ribbonImport"), as("coords", "ribbonCoords"), as("editTransform", "ribbonHelmert"), "pointGroup", "roadImport", "partAdd"] },
  ] },
  { id: "annotate", title: "tabNote", groups: [WRITING, NOTES, ORDER, { title: "groupTags", items: [big("tags", ["tags", "tagSet:*"]), "tagsDraw"] }] },
  VIEW, MANAGE, OUTPUT,
  ...MODULES,
];
export const MODULE_TABS: ReadonlySet<string> = new Set(MODULES.map((k) => k.id));
/** Eski sekmelerin yeni karşılıkları: kayıtlı çalışma alanları ve özel şerit için. */
export const RENAMED: Record<string, string> = { note: "annotate", draw: "home", map: "insert", terrain: "surface", build: "dig", calc: "surface", modules: "home", quantity: "surface", sheet: "output", change: "home", analyze: "surface", survey: "point" };
/** Dosya düğmesinin menüsünde, dosya işlerinden sonra gelenler. */
export const FILE_MORE: Entry[] = [null, "settings", "customize", "extensions", "ext:*", "settingsExport", "settingsImport", null, "search", "helpShortcuts", "faultFile", "helpAbout"];
/** Başlıktaki sabit düğmeler. */
export const QUICK = ["open", "projectSave", "print", "editUndo", "editRedo"];
/** Sekmedeki bütün komutların kimlikleri, bir kez. */
export function tabCommands(k: Tab): string[] {
  const of = (e: Entry | Item): string[] => (!e ? [] : typeof e === "string" ? [e] : "sub" in e ? e.sub : [...(e.id ? [e.id] : []), ...(e.more ?? []).flatMap(of)]);
  return [...new Set(k.groups.flatMap((g) => [...g.items, ...(g.rest ?? [])].flatMap(of)))].filter((id) => !id.includes("*"));
}
