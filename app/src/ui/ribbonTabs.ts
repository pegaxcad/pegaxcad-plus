/**
 * Şeridin düzeni (tasarim/v3/ekranlar): hangi komut hangi sekmede, büyük mü küçük mü, hangisinin okunda ne açılır.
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
  /** her genişlikte yalnız simge (tasarım 14): modül düğmelerine yer kalır */
  icons?: boolean;
}
export interface Tab { id: string; title: MessageKey; groups: Group[]; /** yalnız kendi nesnesi seçiliyken durur */ context?: boolean }

const big = (id: string, more?: Entry[], label?: MessageKey): Item => ({ id, big: true, more, label });
const as = (id: string, label: MessageKey, more?: Entry[]): Item => ({ id, label, more });
const later = (label: MessageKey, icon: string, large = false): Item => ({ label, icon, later: true, big: large });

const FENCE: Entry[] = ["editFencePolygon", "editFenceCircle", "editFenceLine", "editFenceObject", null, "fenceSelect", "editFenceCopy", "editFenceMove", "fenceDelete", "fenceExport", null, "fenceSave", "fenceClear", "fence:*", "fenceForget:*"];
const LAYERS: Entry[] = ["layerIsolateFade", "layerIsolateEnd", null, "layerCurrent", "layerRename", "layerMerge", null, "layerStateSave", "layerState:*", null, "standardShow", "standardFix", "standardSelect", null, "veilOnly", "veilHide", "veilEnd"];
const WALL = later("laterWall", "istinat", true);
const FOOTING = later("laterFooting", "temel");
const CULVERT = later("laterCulvert", "menfez");

/* iki çalışma alanında da olan gruplar */
const PICK: Group = { title: "groupPick", rest: ["selectAll", "selectBack", "similarChoose", null, { title: "querySaved", sub: ["query:*"] }, { title: "sets", sub: ["set:*"] }, { title: "groups", sub: ["groupMake", "groupBreak", "group:*"] }], items: [
  big("editSelect"), as("editFenceRect", "fence", FENCE), as("selectQuery", "ribbonQuery"), "selectSimilar",
] };
const DRAW: Group = { title: "tabDraw", rest: ["editPolygon", "editRegular", "editEllipse", "editSpline", "editCloud", null, "editXline", "editRay", null, "editPline", "taskImport", "pointGroup"], items: [
  big("editSegment", ["editXline", "editRay"]), big("editLine", ["editPolygon", "editSpline", "editCloud", null, "editPline"]),
  { id: "editCircle", more: ["editEllipse"] }, { id: "editArc", more: ["editSpline"] }, { id: "editRect", more: ["editRegular", "editPolygon"] },
  { id: "editHatch", more: ["orderHatches"] }, "editPoint",
] };
const CLIP: Group = { title: "groupClipboard", items: [big("editPaste", undefined, "menuPaste"), as("clipCopy", "menuCopy"), "clipCut", "editDelete"] };
const LAYER: Group = { title: "groupLayers", boxes: true, rest: LAYERS, items: [big("layers"), as("layerIsolate", "menuIsolate"), as("layerOfSelection", "ribbonCurrent"), "editMatch"] };
const MOVE: (string | Item)[] = [big("editMove"), "editCopy", "editRotate", "editScale", "editMirror", "editStretch", "editAlign", { id: "editArray", more: ["arrayBreak"] }, "editParallel"];
const SHAPE: (string | Item)[] = [as("editOffset", "ribbonOffset"), "editTrim", "editExtend", as("editFillet", "ribbonFillet"), "editChamfer", as("editCorner", "ribbonCorner"), "editSplit", "editBreak", "editAddVertex", "editJoin", "editExplode", as("editPline", "ribbonPline")];
const FIX: Entry[] = ["editLock", "editUnlock", null, "editTransform", "cleanDrawing"];
const ORDER: Group = { title: "groupOrder", items: [as("orderFront", "ribbonFront"), as("orderBack", "ribbonBack"), as("editAbove", "ribbonAbove"), as("orderHatches", "ribbonHatches"), as("orderTexts", "ribbonTexts")] };
const WRITING: Group = { title: "groupWriting", rest: ["drawingScale", "paperOn", "paperOff"], items: [big("editText"), as("editMtext", "ribbonMtext"), "editTable", as("textFind", "ribbonFind"), as("textSpell", "ribbonSpell"), as("styles", "ribbonStyles"), as("editSymbol", "ribbonSymbol")] };
const NOTES: Group = { title: "groupNotes", rest: ["editPin", "noteUnpin", null, "notesBroken", "noteReconnect"], items: [big("editDim", [{ title: "dimKinds", sub: ["dim:*"] }]), as("dimEdges", "ribbonEdges"), as("editLeader", "ribbonLeader"), "editLeg", as("labelAll", "ribbonLabel"), as("labelAreas", "ribbonAreas"), as("labelLevels", "ribbonLevels"), "declutter"] };
const BLOCK: Group = { title: "menuBlock", rest: ["blockOpen", "blockClose", "blockDiscard", null, "attributeTable"], items: [big("editInsert", ["blocks", "blockOpen"]), as("editDefine", "ribbonMake"), "editAttribute", as("blocks", "ribbonLibrary")] };
const REFS: Group = { title: "refs", items: [big("refs"), "refAttach", as("refReloadAll", "ribbonReload")] };
const MEASURE: Group = { title: "groupMeasuring", items: [big("editMeasure"), "editArea", "editAzimuth", "editAngle", "editAround", "editIdentify", "editList", "calculator"] };
const COMPARE: Group = { title: "groupDifference", items: [big("compare", undefined, "ribbonCompare"), "taskExport"] };
const VIEW: Tab = { id: "view", title: "menuView", groups: [
  { title: "groupCursor", items: [big("cursor", ["cursorSet:*"]), "cursorEndless", "modeSnap", "modeTip"] },
  { title: "groupTags", rest: ["tag_*"], items: [big("tags", ["tagSet:*"]), "show_weights", "thickPicked"] },
  { title: "groupZoom", rest: ["zoomScale", "viewTurn"], items: [big("zoomAll", undefined, "menuZoomAll"), as("zoomWindow", "ribbonWindow"), as("zoomSelected", "ribbonSelected"), "pan", as("zoomPrevious", "ribbonPrevious"), as("zoomNext", "ribbonNext"), "viewNorth"] },
  { title: "groupVeil", items: [big("veilOnly", undefined, "menuIsolate"), as("veilHide", "menuHide"), "veilEnd"] },
  { title: "groupPanes", items: ["panes_1", "panes_2", { id: "panes_3", more: ["panes_4"] }] },
  { title: "groupSolid", items: ["solid", { label: "solidViews", icon: "bakis", more: ["solidView_*"] }, { label: "axis", icon: "eksen-tasi", more: ["axis_align", "axis_move", "axis_clear"] }] },
  { title: "groupShown", items: ["show_fills", "show_texts", as("modeMesh", "modeGrid"), "show_numbers", "show_heights"] },
  { title: "views", items: ["viewSave", { id: "viewsManage", more: ["view:*"] }] },
  { title: "groupMap", items: ["mapNone", "mapStreet", "mapSatellite"] },
  { title: "groupModes", items: [{ label: "groupModes", icon: "durum-yakalama", more: ["modeSnap", "modeTrack", "modeOrtho", "modePolar", "modeGrid", "modeMesh", "modeTip", "modeGroups"] }] },
] };
const MANAGE: Group[] = [
  { title: "groupProgram", items: [big("settings"), "customize", "extensions", "settingsExport", "settingsImport", "packages"] },
  { title: "workspaces", items: [{ label: "ribbonLayouts", icon: "calisma-alani", more: ["spaceSite", "spaceDraw", null, "workMap", "workVolume", "workRoad", "workUtility", null, "workspace:*", "workspaceDelete:*"] }, as("workspaceSave", "ribbonLayoutSave"), { label: "panels", icon: "paneller", more: ["panel:*", null, "window:*", null, "layoutReset"] }] },
  { title: "groupFiles", items: ["fileCheck", "cleanDrawing", "backups"] },
  { title: "groupHistory", items: ["historyOpen", "journal", "commandHistory"] },
  { title: "macros", items: ["macroRecord", "macroStop", { label: "macros", icon: "makro", more: ["macro:*", "macroDelete:*"] }] },
];
const OUTPUT: Tab = { id: "output", title: "tabOutput", groups: [
  { title: "sheetList", rest: ["sheetRename", "sheetCopy", "sheetLeft", "sheetRight", null, "sheetRemove"], items: [big("sheetNew"), as("plot", "ribbonPlan"), as("sheetTiles", "ribbonTiles"), as("sheetAlong", "ribbonAlong"), "sheetContents", as("sheetCopy", "menuCopy"), as("sheetRemove", "editDelete")] },
  { title: "groupOutput", items: [big("print"), "printAll", as("printStop", "batchStop"), "template"] },
  { title: "groupSend", items: [big("taskExport"), "save"] },
] };

export type Space = "site" | "draw";
/** Çalışma alanlarının sekmeleri: harita ve inşaat, çizim. */
export const SPACES: Record<Space, Tab[]> = {
  site: [
    { id: "home", title: "tabHome", groups: [
      { title: "groupPalettes", items: [big("panel:explorer", undefined, "panelExplorer"), as("panel:side", "properties"), as("panel:layers", "layers"), "pointTable"] },
      { title: "groupGround", rest: ["coords", "editTransform", "survey", "stakeList"], items: [big("points", ["editPoint", "pointTable", "pointGroup", null, "pointCorners", "pointAlong", "pointGrid"], "ribbonPoints"), big("terrain", ["surfaceNew", "surfaceAdd", null, "surfaceRepair", "surfaceCheck"], "ribbonSurfaces"), as("taskImport", "ribbonImport"), "pointGroup", as("points", "ribbonGiveLevel", ["pointDrape", "pointLevelText", "pointSame", "pointRaise"])] },
      { title: "groupDesign", rest: ["utility", "roadMenu", "template"], items: [
        as("cadastre", "wordParcel"), { id: "roadDraw", label: "ribbonAxis", more: ["roadFromLines", "roadZero", "roadFit", "roadImport"] }, as("roadProfile", "ribbonProfile"),
        big("roadMenu", ["roadDraw", "roadSection", "roadSlopes", null, "junction", "roadCheck"], "ribbonRoad"), "roadSection", { id: "dig", label: "ribbonDig", more: ["digPick", "digCollect", "digTrench", "digPlatform", null, "pit", "grading"] }, "junction",
        big("utilityView", ["utility"], "ribbonNetwork"),
      ] },
      { title: "groupSections", items: [as("sectionCut", "ribbonCut"), { id: "roadCross", more: ["template"] }, { id: "taskVolume", label: "ribbonVolumeTable", more: ["roadVolume", "digTable"] }] },
      { ...PICK, icons: true }, { ...DRAW, icons: true },
      { title: "menuChange", icons: true, rest: ["editScale", "editAlign", "editArray", null, "editFillet", "editExtend", "editJoin", "editExplode"], items: ["editMove", "editCopy", "editRotate", "editMirror", as("editOffset", "ribbonOffset"), "editTrim"] },
      LAYER, { ...CLIP, icons: true },
      { title: "tabBuild", icons: true, items: [WALL, FOOTING, CULVERT] },
    ] },
    { id: "insert", title: "tabInsert", groups: [
      { title: "groupData", items: [big("taskImport", undefined, "ribbonImport"), as("coords", "ribbonCoords"), as("editTransform", "ribbonHelmert"), "pointGroup", "roadImport"] },
      REFS, BLOCK,
    ] },
    { id: "annotate", title: "tabNote", groups: [WRITING, NOTES, { title: "groupTags", items: [big("tags", ["tagSet:*"]), "tagsDraw"] }] },
    { id: "change", title: "menuChange", groups: [{ title: "groupTransform", items: MOVE }, { title: "groupShape", rest: FIX, items: [...SHAPE, "editDelete"] }, ORDER] },
    { id: "analyze", title: "tabAnalyze", groups: [
      { title: "explorerVolume", items: [big("taskVolume", undefined, "explorerVolume"), as("pit", "ribbonPit"), as("grading", "ribbonGrading"), as("dig", "ribbonDig"), "roadVolume", as("utilityView", "ribbonNetwork")] },
      { title: "terrain", items: [big("surfaceSlope", ["surfaceAspect", "surfaceLevels"]), "surfaceWater", "surfaceStats", as("sectionCut", "ribbonSection"), as("editSymbol", "ribbonLevel"), as("show_heights", "show_heights")] },
      { title: "cadastre", items: [big("cadastre"), as("taskArea", "ribbonParcelArea"), as("labelAreas", "ribbonAreas"), as("quickSplit", "quickSplit")] },
      COMPARE,
      { title: "groupClaim", items: [later("laterItems", "poz"), later("laterClaim", "hakedis"), "digInterim"] },
    ] },
    VIEW,
    { id: "manage", title: "tabManage", groups: MANAGE },
    OUTPUT,
    { id: "survey", title: "survey", groups: [
      { title: "groupField", items: [big("survey"), "stakeList", "editStakeout"] },
      { title: "groupData", items: [big("taskImport", undefined, "ribbonImport"), as("coords", "ribbonCoords"), as("editTransform", "ribbonHelmert"), "pointGroup", "pointOriginal"] },
      { title: "cadastre", items: [big("cadastre"), as("taskArea", "ribbonParcelArea"), as("quickSplit", "quickSplit")] },
      MEASURE,
    ] },
  ],
  draw: [
    { id: "home", title: "tabHome", groups: [
      PICK, DRAW,
      { title: "menuChange", rest: ["editAlign", "editParallel", "editChamfer", "editCorner", "editExtend", null, "editSplit", "editBreak", "editAddVertex", "editPline", "editJoin", null, { title: "groupOrder", sub: ["orderFront", "orderBack", "editAbove", "orderHatches", "orderTexts"] }, null, ...FIX], items: [
        "editMove", "editCopy", "editStretch", "editRotate", "editMirror", "editScale", "editTrim", as("editFillet", "ribbonFillet"), { id: "editArray", more: ["arrayBreak"] }, "editExplode", as("editOffset", "ribbonOffset"), "editDelete",
      ] },
      { title: "tabNote", rest: ["editMtext", "styles", "labelAll"], items: [big("editText"), big("editDim", [{ title: "dimKinds", sub: ["dim:*"] }], "ribbonDim"), as("dimEdges", "ribbonEdges"), "editLeader", "editTable"] },
      LAYER,
      { title: "menuBlock", items: [big("editInsert", ["blocks", "blockOpen"]), as("editDefine", "ribbonMake"), "editAttribute", as("blocks", "ribbonLibrary")] },
      { title: "groupTools", items: ["editMeasure", "selectSimilar", { id: "groupMake", more: ["groupBreak", "group:*"] }] },
      { title: "groupClipboard", items: [big("editPaste", undefined, "menuPaste"), as("clipCopy", "menuCopy"), "clipCut"] },
      { title: "tabBuild", items: [WALL] },
    ] },
    { id: "insert", title: "tabInsert", groups: [BLOCK, REFS, { title: "groupData", items: [big("taskImport", undefined, "ribbonImport"), as("coords", "ribbonCoords")] }] },
    { id: "annotate", title: "tabNote", groups: [WRITING, NOTES, { title: "groupTags", items: [big("tags", ["tagSet:*"]), "tagsDraw"] }] },
    VIEW,
    { id: "manage", title: "tabManage", groups: [MEASURE, COMPARE, ...MANAGE] },
    OUTPUT,
  ],
};
const PART_FILES: Entry[] = ["save", "taskExport"];
/** Bağlam sekmeleri: yüzey, yol, kazı, nokta ya da parsel seçiliyken en sağda. */
export const CONTEXT: Tab[] = [
  { id: "surface", title: "terrain", context: true, groups: [
    { title: "groupCreate", rest: ["surfaceDelete", "surfaceEdge", "surfaceFit"], items: [big("surfaceNew"), big("surfaceAdd"), { id: "surfaceBreak", more: ["surfaceBreakClear"] }, { id: "surfaceOuter", more: ["surfaceEdge", "surfaceOuterClear"] }, { id: "surfaceHole", more: ["surfaceHide", "surfaceHoleClear"] }] },
    { title: "groupTriangles", rest: ["surfaceEdits"], items: [big("surfaceFlip"), "surfaceTriangleAdd", "surfaceTriangleRemove", "surfaceSimplify"] },
    { title: "groupLevels", items: [big("surfaceSetZ"), "surfacePointAdd", "surfacePointRemove", "surfacePointMove", "surfaceRaise", "surfaceGrade", "surfaceMerge"] },
    { title: "groupCheck", items: [big("surfaceRepair"), big("surfaceCheck", ["surfaceSuspect", "surfaceCompare", "surfaceEdits"])] },
    { title: "groupContours", rest: ["surfaceStyle"], items: [big("surfaceContours", ["surfaceHalf", "surfaceStyle"]), { id: "surfaceLabels", more: ["surfaceStyle"] }, "surfaceSmooth", "surfaceDraw"] },
    { title: "tabAnalyze", items: [big("surfaceSlope"), { id: "surfaceLevels", more: ["surfaceLegend"] }, "surfaceAspect", "surfaceWater"] },
    { title: "groupCompute", items: [big("taskVolume", undefined, "explorerVolume"), as("sectionCut", "ribbonSection"), "surfaceStats", as("solid", "ribbonSolid")] },
    { title: "groupOutput", items: [big("surfaceSave", PART_FILES)] },
  ] },
  { id: "road", title: "roadMenu", context: true, groups: [
    { title: "groupRoute", rest: ["roadNew", "roadFit", "roadImport", "roadDelete"], items: [big("roadDraw", ["roadNew", "roadImport"]), "roadIp", { id: "roadFromLines", more: ["roadFit", "roadImport"] }, "roadZero"] },
    { title: "groupCurve", items: [big("roadCurve", ["roadThrough"]), { id: "roadCurve2", more: ["roadThrough"] }, { id: "roadSuper", more: ["roadWidening"] }] },
    { title: "groupProfile", items: [big("roadGrade", ["roadBalance"]), "roadVertical", "roadProfile", "roadFixLevel"] },
    { title: "groupCross", items: [big("roadSection", ["roadParts"]), big("roadSlopes"), "roadLanes", "roadDitch", "roadTypes"] },
    { title: "junction", items: [big("junction"), "roadLink", { id: "roadSplit", more: ["roadJoin"] }, "roadStations"] },
    { title: "groupCheck", items: [big("roadCheck"), "roadSight", "roadOptions", "roadAsBuilt"] },
    { title: "groupCompute", items: [big("roadVolume", ["roadDepots"]), "roadMass", "roadBalance", "roadPavement"] },
    { title: "groupOutput", items: [big("roadSheets", ["roadCross", "template"]), "stakeList", as("solid", "ribbonSolid"), { id: "roadSave", more: ["roadExpropriate", ...PART_FILES] }] },
  ] },
  { id: "dig", title: "tabDig", context: true, groups: [
    { title: "groupDigArea", items: [big("digPick", ["digStep", "digParcel"]), big("digCollect"), "digLevel", "digPay", "digTrench"] },
    { title: "groupPlatform", items: [big("digPlatform", ["digMove"]), "digRaise", "digBalance", "digRoad"] },
    { title: "groupSlope", items: [big("digSlope", ["digRules"]), big("digEdge"), "digBench", "digShored", "digRamp"] },
    { title: "groupStage", items: [big("digStages"), "digBackfill", "digCommon", "digInterim"] },
    { title: "groupCheck", items: [big("digCheck"), big("digTable", ["digOne"]), "digSection", "digSoils", "digHaul"] },
    { title: "groupOutput", items: [big("digSheets", ["digPlan"]), "digStakes", as("solid", "ribbonSolid"), { id: "digSave", more: ["digMesh", "partAdd", ...PART_FILES] }] },
  ] },
  { id: "parcel", title: "wordParcel", context: true, groups: [
    { title: "wordParcel", items: [big("cadastre"), as("quickSplit", "quickSplit"), as("quickArea", "quickArea"), "editLabelLengths", as("editOffset", "ribbonOffset"), as("quickVolume", "quickVolume")] },
    { title: "groupTransform", items: [big("editMove"), "editCopy", "editRotate", "editDelete"] },
    { title: "menuView", items: [as("zoomSelected", "ribbonSelected"), as("veilOnly", "menuIsolate")] },
  ] },
  { id: "point", title: "wordPoint", context: true, groups: [
    { title: "wordPoint", rest: ["pointOriginal"], items: [big("editPoint", ["pointCorners", "pointAlong", "pointGrid"], "ribbonPut"), big("pointTable"), as("taskImport", "ribbonList"), { label: "ribbonFromLine", icon: "v3/mesafe", more: ["pointCorners", "pointAlong", "pointGrid"] }, as("taskExport", "ribbonPointSave")] },
    { title: "groupCoordinates", items: [big("pointSwap"), "pointShift", { id: "editTransform", label: "ribbonHelmert", more: ["editRotate", "editScale", "coords"] }, "pointRound"] },
    { title: "groupLevel", rest: ["pointTimes", "pointNoLevelSet"], items: [big("pointRaise"), "pointDrape", "pointSame", "pointLevelText"] },
    { title: "groupNames", rest: ["pointNameText"], items: [big("pointNumber"), "pointAffix", "pointReplace", "pointCode"] },
    { title: "groupPickCheck", items: [big("pointCheck"), "pointTwins", "pointNoLevel", { id: "pointGroup", more: ["pointSameName", "pointOdd"] }] },
    { title: "menuView", items: [big("tags", ["tagSet:*"]), "tag_name", "tag_level", "tagsDraw"] },
    { title: "groupClipboard", items: ["editMove", "editCopy", "editDelete"] },
  ] },
];
/** Eski sekmelerin yeni karşılıkları: kayıtlı çalışma alanları ve özel şerit için. */
export const RENAMED: Record<string, string> = { note: "annotate", draw: "home", map: "insert", terrain: "analyze", build: "home", calc: "analyze", road: "home", utility: "home", modules: "home", quantity: "analyze", sheet: "output" };
/** Dosya düğmesinin menüsünde, dosya işlerinden sonra gelenler. */
export const FILE_MORE: Entry[] = [null, "settings", "customize", "extensions", "ext:*", "settingsExport", "settingsImport", null, "search", "helpShortcuts", "helpAbout"];
/** Başlıktaki sabit düğmeler. */
export const QUICK = ["open", "projectSave", "print", "editUndo", "editRedo"];
