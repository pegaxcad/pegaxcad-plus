import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { FLOWS } from "./flows";
import type { Flow } from "./flow";
import { roadsOf, withRoads } from "./flows/road";
import { useFlows, type Session } from "./flows/run";
import { NOTHING_FOUND, Overlay, type Outcome, type OverlayHandle } from "./Overlay";
import { ResultPanel, type ResultOf } from "./ResultPanel";
import { ThingView } from "./ThingView";
import type { Thing } from "./flows/site";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { View } from "../drawing/view";
import type { Box, Drawing } from "../drawing/wire";
import { isMessage, formatCoord, formatCount, formatDegrees, formatNumber, formatTime, inOther, locale, LOCALES, parseNumber, searchKey, t, type MessageKey } from "../i18n";
import { tagJob,
  change, confirmDiscard, crsConvergence, crsPoints, editAround, editPick, editDetail, editExtent, confirmRecover, crsList, errorText, drawingNotes, fileName, isProject, locate, drawingGlimpse, openDrawing, pickDrawing, pickFile, pickProjectPath, pickSavePath, projectOpen, projectRestore,
  projectSave, landxmlRoutes, partSave, pickCalcPath, pickPartPath, pickLandXml, terrainSave, confirmConvert, isPart, partRead, partsWaiting, pickPart, type DigSettings, recoveryList, recoveryClear, recoveryOpen, recoveryRelease, savedMessage, saveDrawing, startupFile, tabClose, tabSelect, editAsk, editGroups, editMembers, editNarrow, editPoints, editSets, editSimilar, editView, NO_EDIT, confirmNames, layerJob, layersOf, terrainChoices, type LayerRow, type LayerStyle, type StandardReport, type Change, type Crs, type EditState, type Found, type FoundObject, type Message, type Like, type Angles, type SavedFence, type SavedQuery, type SavedView, type Modules, type TerrainReport, type TerrainSettings,
  confirmRemove, type Attached, type SheetSetup, confirmDynamic, editInfo, layerLinetypes, measureJob, type NamedPoint, noteAsk, notesJob, NO_TABLES, pickOutput, writeText, type BlockRow, type Info, type LabelStyle, type Tables, terrainHeights, terrainPick, type P2,
} from "./api";
import {
  backupOpen, backupWrite, checkFile, comparisonView, compareWith, confirmAct, packageFolder, packageJob, pickCheck, pickOlder, sampleOpen, userName,
  type Act, type Applied, type Backup, type Difference, type DiffRow, type Package, type PackageRow, type Shape,
} from "./api";
import { Guard, ranCommand, report, rescueWith, showFaultFile } from "./faults";
import { useAutosave } from "./autosave";
import { ComparePanel, WHATS, type What } from "./ComparePanel";
import { custom, ordered, rereadCustom, useCustom, type MenuKind } from "./custom";
import { CustomDialog } from "./CustomDialog";
import { useExtensions, type Host, type Spec } from "./extensions";
import { ExtensionPanel, ExtensionsDialog, startValues, type Values } from "./ExtensionViews";
import { grown, useJournal } from "./journal";
import { newerPackage, PackageDialog, packageName } from "./PackageDialog";
import { Glimpse } from "./Glimpse";
import { remember } from "./recent";
import { BackupsDialog, JournalDialog } from "./SafetyDialogs";
import { StartScreen } from "./StartScreen";
import { exportSettings, importSettings } from "./transfer";
import { Idle } from "./Properties";
import { METRIC, setUnits, UNIT_LIST, unitName, type Units } from "./units";
import { useWatch, type Watched } from "./watch";
import { Canvas, screenScale, type CanvasHandle, type PaneState } from "./Canvas";
import { SHOW } from "../render/plan";
import { BlockPanel } from "./BlockPanel";
import { AttributesDialog, FindDialog, LabelDialog, readyLabels, SpellDialog, StylesDialog, TableDialog, type NoteRun } from "./NoteDialogs";
import { CoordView } from "./CoordView";
import { CrsPicker } from "./CrsPicker";
import { NameDialog } from "./Dialog";
import { Calculator, MeasureBox, type Measured } from "./MeasureBox";
import { JobPanel, jobOf, JobProvider, JOBS, JobWindow } from "./jobs";
import { DEFAULT_LAYOUT, Dock, DockDrag, DockWindow, Floats, moved, normal, Panel, PANEL_IDS, panelTitle, Slot, type Layout, type PanelId } from "./docks";
import { CommandLine, type Again, type Line, type Prompt } from "./CommandLine";
import { CleanDialog, HistoryDialog, KINDS, ShortcutsDialog } from "./CommandDialogs";
import { HiddenDialog, MergeDialog } from "./LayerDialogs";
import { QueryDialog, SimilarDialog } from "./QueryDialog";
import { ContextMenu, type MenuAt } from "./ContextMenu";
import { bindings, chord, LATER, LATER_KEYS, rereadKeymap, useKeymap } from "./keymap";
import { commandsOf, named, suggest, type Command, type Item, type Menu } from "./commands";
import { parseAddress } from "./draft";
import { EditPanel, OPTIONS, type OptionId, PICKS, quickId, type EditHandle, type MacroStep, type Modes, type Selected, type Tool } from "./EditPanel";
import { ExportDialog, PointGroupDialog, StakeoutDialog } from "./ExchangeDialogs";
import { Explorer, LayerPanel, NO_TERRAIN, type LeafKind } from "./Explorer";
import { ImportView } from "./ImportView";
import { LayersView } from "./LayersView";
import { Header } from "./Header";
import { Icon, iconOf } from "./icons";
import { Palette } from "./Palette";
import { Calibration, SETTING_GROUPS, settingTitle, SettingsView, ViewsDialog, type SettingName } from "./SettingsView";
import { StatusBar } from "./StatusBar";
import { Ribbon, type Look, type RibbonItem, type RibbonTab } from "./Ribbon";
import { FILE_MORE, MODULE_TABS, tabCommands, QUICK, RENAMED, TABS, type Entry, type Item as SpecItem, type Tab as TabSpec } from "./ribbonTabs";
import { Tips } from "./Tips";
import { EarthKey } from "./ViewHead";
import { CADASTRE_DEFAULTS, CadastrePanel } from "./CadastrePanel";
import { UtilityPanel } from "./UtilityPanel";
import { TemplateView } from "./TemplateView";
import { UtilityView } from "./UtilityView";
import { PointsPanel, POINT_MORE, POINT_STEPS } from "./PointsPanel";
import { CURSOR_SETS, cursorSetOn, CursorPanel, TAG_SETS, tagSetOn, TagsPanel, toggleEndless } from "./TagsPanel";
import type { Tag } from "../render/tags";
import { JunctionPanel } from "./JunctionPanel";
import { GradingView } from "./GradingView";
import { PitView } from "./PitView";
import { VolumeView } from "./VolumeView";
import { DIG_ACTS, DigPanel, joinDig } from "./DigPanel";
import { PLOT_DEFAULTS, PlotPanel, plotWords } from "./PlotPanel";
import { SurveyPanel } from "./SurveyPanel";
import { PrintDialog } from "./PrintDialog";
import { RefsPanel, type RefsHandle } from "./RefsPanel";
import { useReferences } from "./references";
import { SheetPanel, type SheetHandle } from "./SheetPanel";
import { fitScale, nameOf, PORT, rectOf, roomOf, scaleOf, SETUP } from "./sheets";
import { useBatch } from "./batch";
import { mapSource, rereadSettings, setLanguage, settings, setSettings, TAGS, useSettings } from "./settings";
import { SolidView, VIEW_NAMES, type SolidHandle } from "./SolidView";
import { TerrainPanel, workOf, type SectionLine, type TerrainHandle } from "./TerrainPanel";

/** TUREF / TM30 */
const DEFAULT_CRS = 5254;
/** Kurtarılan çalışma hiçbir kayıtlı duruma eşit değildir. */
const UNSAVED = { work: "-", state: "-", edit: -1, modules: "-" };
/** Kullanıcının son seçtiği sistem; projenin sistemi bunu değiştirmez. */
const defaultCrs = () => Number(localStorage.getItem("koordinatSistemi")) || DEFAULT_CRS;

/** Adı değişen katmanın gruplardaki, durumlardaki ve paftadaki yeri. Eski ad da durur: geri alınca yine geçerlidir. */
const follow = (m: Modules, to: ReadonlyMap<string, string>): Modules => {
  const both = (l: readonly string[]) => [...new Set(l.flatMap((n) => [n, to.get(n) ?? n]))];
  return {
    ...m,
    ...(m.layerGroups && { layerGroups: m.layerGroups.map((g) => ({ ...g, layers: both(g.layers) })) }),
    ...(m.layerStates && { layerStates: m.layerStates.map((s) => ({ ...s, layers: s.layers.flatMap((l) => (to.has(l[0]) ? [l, [to.get(l[0])!, l[1], l[2]] as typeof l] : [l])) })) }),
    ...(m.plot?.hidden && { plot: { ...m.plot, hidden: both(m.plot.hidden) } }),
    ...(m.views && { views: m.views.map((v) => ({ ...v, hidden: both(v.hidden) })) }),
    ...(m.sheets && { sheets: m.sheets.map((s) => ({ ...s, ports: s.ports.map((p) => ({ ...p, hidden: both(p.hidden) })) })) }),
  };
};

/** Komut geçmişinde tutulan satır. */
const LOG = 200;
const saveModes = (m: Modes) => localStorage.setItem("kipler", JSON.stringify(m));
const ONE_PANE: PaneState[] = [{ visible: [], show: SHOW }];
const START_MODES: Modes = { snap: true, ortho: false, polar: false, grid: false, mesh: false, tip: true, pick: settings().clickNew ? "new" : "add", fence: "auto", track: true, groups: true };
const savedModes = (): Modes => {
  try {
    return { ...START_MODES, ...(JSON.parse(localStorage.getItem("kipler") ?? "{}") as Partial<Modes>) };
  } catch {
    return START_MODES;
  }
};

/** Tek seferlik yakalamalar ve komut satırındaki adları. */
const SNAPS = [["end", ["end", "uc"]], ["mid", ["mid", "ort"]], ["center", ["cen", "mer"]], ["node", ["nod", "nok"]], ["quadrant", ["qua", "cey"]], ["intersection", ["int", "kes"]], ["perpendicular", ["per", "dik"]], ["nearest", ["nea", "yak"]],
  ["tangent", ["tan", "teg"]], ["apparent", ["app", "gor"]], ["insertion", ["ins", "ekl"]], ["centroid", ["gce", "agr"]], ["corner", ["cor", "kos"]], ["station", ["sta", "km"]], ["surface", ["sur", "yuz"]], ["extension", ["ext", "uza"]], ["parallel", ["par"]]] as const satisfies readonly (readonly [string, readonly string[]])[];
/** Kaydedilen komut dizisi. */
interface Macro { name: string; steps: ({ kind: "command"; id: string } | MacroStep)[] }

/** Kaydedilen ekran düzeni: paletlerin yeri, şerit sekmesi. */
interface Workspace { name: string; layout: Layout; ribbon: string }
const stored = <T,>(key: string, none: T): T => {
  try {
    return (JSON.parse(localStorage.getItem(key) ?? "null") as T) ?? none;
  } catch {
    return none;
  }
};
/** Geçerli özellikler baştan katmandandır. */
const BY_LAYER: Look = { color: 256, linetype: "ByLayer", lineweight: -1 };
const store = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));
/** Hazır düzenler; adları çevrilir. */
const WORKSPACES = [
  { key: "workMap", ribbon: "home" },
  { key: "workVolume", ribbon: "surface" },
  { key: "workRoad", ribbon: "road" },
  { key: "workUtility", ribbon: "utility" },
] as const;
/** Kayıtlı görünümün tuşu: Alt ile. */
const VIEW_KEYS = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
/** Seçilene yakınlaşınca seçimin ekrandaki payı. */
const SELECTED_FILL = 0.8;
/** Bunlar açıkken planda nesne seçilir, çizilir ve değiştirilir; ötekiler planın yerini alır. */
const BESIDE: readonly string[] = ["edit", "tags", "cursor", "blocks", "compare", "ext", "points", "dig", "plot", "refs", "survey", "cadastre", "utility", "junction", "result"];

/** Yüzey sekmesinin komutları ve öteki programlardaki adları. */
const SURFACE_ACTS = [
  ["surfaceNew", "createsurface tin"], ["surfaceAdd", "add surface data"], ["surfacePoints", "edit surface points nokta ekle cikar"], ["surfaceBreak", "breakline kirik hat"], ["surfaceBreakClear", ""], ["surfaceOuter", "boundary sinir"], ["surfaceOuterClear", ""], ["surfaceEdge", "max edge length"], ["surfaceHole", "hole bosluk"], ["surfaceHide", "hide boundary"], ["surfaceHoleClear", ""], ["surfaceFit", "minimize flat areas"], ["surfaceDelete", ""],
  ["surfaceFlip", "swap edge"], ["surfaceTriangleAdd", "add line"], ["surfaceTriangleRemove", "delete line"], ["surfaceSimplify", "simplify surface"], ["surfaceSetZ", "modify point"], ["surfacePointAdd", "add point"], ["surfacePointRemove", "delete point"], ["surfacePointMove", "move point"], ["surfaceRaise", "raise lower surface"], ["surfaceGrade", "feature line elevation"], ["surfaceMerge", "paste surface"],
  ["surfaceRepair", "auto repair onarim"], ["surfaceCheck", "audit surface"], ["surfaceSuspect", "outlier"], ["surfaceCompare", "check points stakeout report"], ["surfaceEdits", "definition edits"], ["surfaceContours", "contour esyukselti"], ["surfaceStyle", "surface style"], ["surfaceHalf", "ara egri"], ["surfaceLabels", "contour label"], ["surfaceSmooth", "smooth contours"], ["surfaceDraw", "extract objects"],
  ["surfaceSlope", "slope analysis"], ["surfaceAspect", "aspect analysis"], ["surfaceLevels", "elevation banding hipsometri"], ["surfaceLegend", "legend table"], ["surfaceWater", "water drop"], ["surfaceStats", "surface statistics"], ["surfaceGo", "zoom to surface yuzeye git"], ["surfaceSave", "export surface"],
] as const;
/** Yol sekmesinin komutları; akışları `TerrainPanel` › `roadAct`'tedir. */
const ROAD_ACTS = [
  ["roadNew", "create alignment"], ["roadDraw", "alignment guzergah"], ["roadIp", "pi some"], ["roadFromLines", "alignment from objects"], ["roadZero", "sifir cizgisi"], ["roadFit", "best fit alignment"], ["roadImport", "landxml"], ["roadDelete", ""],
  ["roadCurve", "spiral klotoid kurp"], ["roadCurve2", "compound yumurta"], ["roadThrough", "curve through point"], ["roadSuper", "superelevation dever"], ["roadWidening", "widening"],
  ["roadGrade", "design profile kirmizi cizgi"], ["roadVertical", "vertical curve"], ["roadProfile", "surface profile boy kesit"], ["roadFixLevel", "kot sabitle"], ["roadBalance", "denge"],
  ["roadSection", "assembly tip kesit"], ["roadParts", "sidewalk kaldirim otopark bordur"], ["roadSlopes", "daylight sev"], ["roadLanes", "extra lane cep"], ["roadDitch", "ditch hendek palye"], ["roadTypes", "corridor tip"],
  ["roadLink", "intersection bagla"], ["roadSplit", "split alignment"], ["roadJoin", "join alignment"], ["roadStations", "station equation istasyon"],
  ["roadCheck", "design check kgm"], ["roadSight", "sight distance"], ["roadOptions", "compare alternatif"], ["roadAsBuilt", "as built yapilmis"],
  ["roadVolume", "earthwork kubaj"], ["roadDepots", "borrow dump ariyet depo"], ["roadMass", "mass haul"], ["roadPavement", "material volume ustyapi"], ["roadExpropriate", "row right of way kamulastirma"], ["roadSheets", "en kesit pafta cross section sheets"], ["roadSave", "pegaxyol"],
] as const;
/** Modüllerin sağ tık menüleri; boş dize ayırıcıdır. */
const MENUS = {
  points: ["pointTable", "pointCheck", "taskImport", "tags"],
  point: ["pointRaise", "pointSame", "pointDrape", "pointNumber", "pointCode", "pointShift", "", "pointOriginal", "pointTable", "tags"],
  surface: ["surfaceCheck", "surfaceRepair", "", "surfaceStyle", "surfaceSlope", "surfaceDraw", "surfaceSave"],
  road: ["roadIp", "roadSection", "roadSlopes", "roadLanes", "", "roadCheck", "roadSight", "roadOptions", "", "roadVolume", "roadSplit", "roadSave"],
  pi: ["roadIp", "roadCurve", "roadCurve2", "roadThrough", "roadSuper", "roadWidening"],
  pvi: ["roadVertical", "roadFixLevel", "roadGrade", "roadBalance", "", "roadCheck", "roadMass"],
  dig: ["digPick", "digCorners", "digSlope", "", "digCheck", "digTable", "digSection"],
  digArea: ["digCorners", "digSlope", "digEdge", "digRamp", "digRaise", "digMove", "", "digStages", "digSection", "digCheck", "digTable"],
  digEdge: ["digEdge", "digCorners", "digSlope", "digShored", "digRamp", "", "digSection"],
  node: ["utilityNode", "utilityMove", "utilityTurn", "", "utilityDraw", "utilityDrawOut", "utility"],
  pipe: ["utilityPipe", "utilityDraw", "", "utilityFlows", "utilityDrawOut", "utilityView", "utility"],
  junction: ["junction"],
} as const satisfies Record<string, readonly string[]>;
/** Zemine dayanan bileşenler: arazi hesabı onlarla birlikte kurulur. */
const NEEDS_GROUND: ReadonlySet<string> = new Set(["dig", "utility", "points"]);
/** Ayarları özellikler panelinde duran araçlar. */
const PANEL_TOOLS: ReadonlySet<string> = new Set(["array", "hatch", "match", "pline", "insert", "define", "attribute", "symbol", "leader", "dim", "text", "mtext", "chamfer", "fillet", "offset", "parallel", "regular", "point"]);

/** Aynı dosyanın yolları: Windows'ta harf büyüklüğü ve ayraç ayırmaz. */
const pathKey = (p: string) => (/^([a-z]:|\\\\)/i.test(p) ? p.replaceAll("/", "\\").toLowerCase() : p);

const NO_REFS: readonly Attached[] = [];
const NO_SETUPS: readonly SheetSetup[] = [];
/** Yeni açılan panel kurulduktan sonra. */
const after = (f: () => void) => void setTimeout(f);

/** Bir nokta grubundan ekranda renklenen en çok üye. */
const GROUPED = 5000;
type ToolName = "" | "edit" | "dig" | "coords" | "plot" | "survey" | "cadastre" | "utility" | "junction" | "result" | "solid" | "volume" | "pit" | "grading" | "layers" | "import" | "road" | "sewer" | "template" | "blocks" | "refs" | "sheet" | "compare" | "ext" | "points" | "tags" | "cursor";

/** Arkada duran sekme: dönülünce ekran bıraktığı gibi gelir. Çizimin kendisi ve geri alma geçmişi Rust'tadır (`pegax_project::tabs`). */
interface Parked {
  id: number;
  title: string;
  dirty: boolean;
  drawing: Drawing;
  path: string;
  project: string;
  layers: LayerRow[];
  panes: PaneState[];
  active: number;
  edit: typeof NO_EDIT;
  tool: ToolName;
  terrain: boolean;
  drawTool: Tool;
  layer: string;
  log: Line[];
  modules: Modules;
  work: string;
  saved: { work: string | null; state: string; edit: number; modules: string };
  epsg: number;
  current: Look;
  views: View[];
  /** kurtarma kopyasının içeriği */
  copy: string | null;
  sheetAt: number;
  journal: Act[];
}

/** Sekmenin son yedeği ve yedeklenen hali. */
const backedUp = new Map<number, string>();
/** Eklenti nesnesinin ek verileri; değerler ayrı kayıttır (DWG'de bir kayıt 255 bayttır). */
const EXT_DATA = "EKLENTI";
const EXT_PLACE = "EKLENTI_YERI";

const NO_CURVES: readonly { at: number; ts: number; st: number }[] = [];
/** Son kurulan `App`'in durumu: hata sınırı onu yeniden kurarsa sekmeler buradan gelir, çizimler Rust'tadır. */
let salvage: (() => { front: Parked; parked: Parked[]; order: number[]; last: number } | null) | null = null;
export function App() {
  const [drawing, setDrawing] = useState<Drawing | null>(null);
  const [path, setPath] = useState("");
  const [layers, setLayers] = useState<LayerRow[]>([]);
  /** çizim pencereleri ve geçerlisi; projeye ilkinin katman görünürlüğü yazılır */
  const [panes, setPanes] = useState<PaneState[]>(ONE_PANE);
  const [active, setActive] = useState(0);
  const pane = panes[active] ?? panes[0];
  const setPane = useCallback((change: Partial<PaneState>) => setPanes((all) => all.map((p, i) => (i === latest.current.active ? { ...p, ...change } : p))), []);
  /** geçerli pencerede görünen katmanlar: açık ve donuk değil */
  const visible = useMemo(() => layers.map((l, i) => pane.visible[i] !== false && !l.frozen && !l.gone), [layers, pane.visible]);
  /** listelerde duran katmanlar; silinenin yeri `layers`'ta kalır */
  const listed = useMemo(() => layers.filter((l) => !l.gone), [layers]);
  const frozen = useMemo(() => layers.flatMap((l, i) => (l.frozen ? [i] : [])).join(), [layers]);
  /** hesapta kullanılan, az önce kapatılan katmanlar */
  const [doubted, setDoubted] = useState<string[]>([]);
  /** standart denetiminin sonucu */
  const [odd, setOdd] = useState<StandardReport | null>(null);
  /** katmanlar ekranı bu süzgeçle açılır */
  const layerView = useRef("");
  /** düzenlemenin ekrandaki sonucu ve numarası */
  const [edit, setEdit] = useState(NO_EDIT);
  /** sağdaki araç paneli; aynı anda biri açıktır */
  const [tool, setTool] = useState<ToolName>("");
  /** geçerli sekmenin numarası, arkadakiler ve sekmelerin sırası */
  const [tab, setTab] = useState(1);
  const [parked, setParked] = useState<Parked[]>([]);
  const [order, setOrder] = useState([1]);
  const lastTab = useRef(1);
  /** geçilen sekmede bakılan yer */
  const [views, setViews] = useState<View[] | null>(null);
  const [terrain, setTerrain] = useState(false);
  /** arazi hesabının numarası */
  const [solved, setSolved] = useState(0);
  const [stage, setStage] = useState<HTMLDivElement | null>(null);
  const solidView = useRef<SolidHandle>(null);
  /** arazi panelinin kesit hattı; 3B görünümde kesit düzlemi */
  const [sectionLine, setSectionLine] = useState<SectionLine | null>(null);
  /** çizme ve seçme kipi: bir işin penceresi açıkken de sürer; tam ekran görünümde, paftada ve 3B'de durur */
  const beside = !tool || BESIDE.includes(tool);
  /** seçili çizim aracı, geçerli katman, kipler */
  const [drawTool, setDrawTool] = useState<Tool>("select");
  const [layer, setLayer] = useState("0");
  const [modes, setModes] = useState(savedModes);
  const [log, setLog] = useState<Line[]>([]);
  const [points, setPoints] = useState<[string, number][]>([]);
  const [brief, setBrief] = useState(NO_TERRAIN);

  const [bar, setBar] = useState<HTMLDivElement | null>(null);
  const measure = useRef<HTMLOutputElement>(null);
  const commandInput = useRef<HTMLInputElement>(null);
  const height = useRef<HTMLOutputElement>(null);
  /** şablon düzenleyicisi pafta panelinden açıldı; kapanınca oraya dönülür */
  const fromPlot = useRef(false);



  const refsPanel = useRef<RefsHandle>(null);
  const [sheetSide, setSheetSide] = useState<HTMLElement | null>(null);
  const sheetPanel = useRef<SheetHandle>(null);
  /** açık pafta */
  const [sheetAt, setSheetAt] = useState(0);
  const [profileDock, setProfileDock] = useState<HTMLDivElement | null>(null);
  const [modules, setModules] = useState<Modules>({});
  // gösterim birimleri her yerden okunur
  setUnits(modules.units);
  /** işlem günlüğü: projeyle saklanır, kendisi kaydedilecek değişiklik sayılmaz */
  const journal = useRef<Act[]>([]);
  const [user, setUser] = useState("");
  /** revizyon karşılaştırması */
  const [diff, setDiff] = useState<{ file: string; result: Difference; drawing: Drawing } | null>(null);
  const [diffShown, setDiffShown] = useState<readonly What[]>(WHATS);
  const [tolerance, setTolerance] = useState(1e-4);
  /** açık eklenti paneli, nesnenin değerleri, yerleştirilecek nesne */
  const [extAt, setExtAt] = useState<Spec | null>(null);
  const [extValues, setExtValues] = useState<{ values: Values; ids: number[] } | null>(null);
  const [picks, setPicks] = useState(0);
  const settingsFile = useRef<HTMLInputElement>(null);
  const ownParts = useCustom();
  const editPanel = useRef<EditHandle>(null);
  /** açık proje dosyası; yalnız çizim açıksa boş */
  const [project, setProject] = useState("");
  /** projeden gelen arazi çalışması */
  const [initial, setInitial] = useState<TerrainSettings | null>(null);
  /** şimdiki arazi çalışması (`TerrainPanel.onWork`) */
  const [work, setWork] = useState<string | null>("");
  /** son kaydedilen ya da açılan durum */
  const [saved, setSaved] = useState<{ work: string | null; state: string; edit: number; modules: string }>({ work: "", state: "", edit: 0, modules: "{}" });
  /** süren işin iletisi */
  const [working, setWorking] = useState("");
  /** açılmakta olan büyük çizimin ilk görüntüsü */
  const [glimpse, setGlimpse] = useState<Drawing | null>(null);
  const [message, setMessage] = useState<Message | null>(null);
  const [renderer, setRenderer] = useState("");
  const chosen = useSettings();
  /** kilitli katmanlar soluk çizilir */
  const locked = useMemo(() => layers.map((l) => !!l.locked), [layers]);
  /** grid kuzeyinin coğrafi kuzeyden farkı, radyan; görünümün ortasında */
  const [north0, setNorth] = useState<number | null>(null);
  const northAsked = useRef("");
  const northTurn = chosen.trueNorth ? (north0 ?? 0) : 0;
  const map = useMemo(() => mapSource(chosen), [chosen.map, chosen.satellite]);
  const [layout, showLayout] = useState(() => {
    // eski sürümün düzenindeki kalkmış paneller saklanan kayıttan da düşer
    const [old, l] = [stored<Layout | null>("duzen", null), normal(stored<Layout | null>("duzen", null))];
    if (old && old.rev !== l.rev) store("duzen", l);
    return l;
  });
  const setLayout = useCallback((l: Layout) => {
    store("duzen", l);
    showLayout(l);
  }, []);
  const [workspaces, setWorkspaces] = useState(() => stored<Workspace[]>("calismaAlanlari", []));
  /** şeridin sekmesi; yalnız kullanıcı değiştirir */
  const [ribbonTab, setRibbonTab] = useState("home");
  /** seçilenin rengi, çizgi tipi, kalınlığı: şeritteki kutular */
  const [look, setLook] = useState<Look | null>(null);
  const [linetypes, setLinetypes] = useState<string[]>([]);
  /** yeni nesnenin rengi, çizgi tipi ve kalınlığı */
  const [current, setCurrent] = useState<Look>(BY_LAYER);
  /** oklu düğmenin son kullanılan yolu: düğmenin kimliği → komutunki */
  const [ways, setWays] = useState(() => stored<Record<string, string>>("sonYol", {}));
  /** arazi panelinin sekmesi */
  /** yüzey ya da yol komutu verildiğinde seçili olanlar */
  const kept = useRef<number[]>([]);
  const [pointDock, setPointDock] = useState<HTMLDivElement | null>(null);
  const [digDock, setDigDock] = useState<HTMLDivElement | null>(null);
  const [selected, setSelected] = useState<{ kind: Selected; count: number }>({ kind: "", count: 0 });
  const [palette, setPalette] = useState(false);
  /** açık pencere */
  const [dialog, setDialog] = useState<"" | "packages" | "journal" | "backups" | "customize" | "extensions" | "ruler" | "settings" | "views" | "saveView" | "saveWorkspace" | "turn" | "keys" | "history" | "query" | "similar" | "group" | "fenceSave" | "clean" | "macro" | "renameLayer" | "mergeLayer" | "layerState" | "styles" | "find" | "spell" | "labels" | "table" | "attributes" | "export" | "stakeout" | "print" | "printAll" | "sheetName" | "paper" | "drawingScale" | "pointGroup">("");
  /** yazı, ölçü ve etiket stilleri */
  const [tables, setTables] = useState<Tables>(NO_TABLES);
  const [tableInfo, setTableInfo] = useState<Info | null>(null);
  /** öznitelik tablosunun bloğu */
  const [listing, setListing] = useState("");
  /** adı değişecek ya da birleştirilecek katman */
  const [target, setTarget] = useState("");
  /** açılan sorgu penceresinin ilk yazısı */
  const [asked, setAsked] = useState("");
  const [groups, setGroups] = useState<{ name: string; ids: number[] }[]>([]);
  const [menu, setMenu] = useState<MenuAt | null>(null);
  /** çalışan komutların izi: yineleme, kullanım sayısı, makro kaydı */
  const ran = useRef({ last: "", recent: [] as string[], uses: stored<Record<string, number>>("komutSayisi", {}), steps: null as Macro["steps"] | null, playing: false, typed: false });
  const registry = useRef<Command[]>([]);
  const [macros, setMacros] = useState(() => stored<Macro[]>("makrolar", []));
  const [recording, setRecording] = useState(false);
  /** süren komutun istemi; menü, tıklandığı andakini okur */
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const promptNow = useRef<Prompt | null>(null);
  const [fault, setFault] = useState(0);
  const [tall, setTall] = useState(false);
  const [measured, setMeasured] = useState<Measured | null>(null);
  const [calc, setCalc] = useState(false);
  const [picked, setPicked] = useState<{ value: string; count: number } | null>(null);
  /** hesap makinesinin çizimden beklediği değer */
  const calcWant = useRef<"x" | "y" | "distance" | null>(null);
  /** sağ tıklanan tutamak */
  const gripped = useRef(-1);
  /** ekrandaki arazi sonuçları güncel değil */
  const [outdated, setOutdated] = useState(false);
  useKeymap();
  const [setting, setSetting] = useState<SettingName | null>(null);
  const main = useRef<HTMLDivElement>(null);
  /** açılan çizim sayısı: her çizimde arazi paneli baştan kurulur */
  const [opened, setOpened] = useState(0);
  /** yüzey ve yol planda; arazi paneli kapanınca da durur */
  const [surfaceOn, setSurfaceOn] = useState(true);
  const [overlay, setOverlay] = useState<Drawing | null>(null);
  /** kesit grafiklerinin yeri */
  const [dock, setDock] = useState<HTMLDivElement | null>(null);
  const terrainPanel = useRef<TerrainHandle>(null);
  const canvas = useRef<CanvasHandle>(null);
  const east = useRef<HTMLOutputElement>(null);
  const north = useRef<HTMLOutputElement>(null);
  const lat = useRef<HTMLOutputElement>(null);
  const lon = useRef<HTMLOutputElement>(null);
  const geoid = useRef<HTMLOutputElement>(null);
  const outside = useRef<HTMLSpanElement>(null);
  const [systems, setSystems] = useState<Crs[]>([]);
  const [epsg, setEpsg] = useState(defaultCrs);
  const cursor = useRef({ at: null as { x: number; y: number } | null, epsg, running: false });
  const busy = useRef(false);
  const epsgNow = useRef(epsg);
  epsgNow.current = epsg;
  // sistem değişince harita yeniden oturtulur
  const convert = useCallback((inverse: boolean, points: number[]) => crsPoints(epsg, inverse, points), [epsg]);
  const detail = useCallback((b: Box) => editDetail([b.x0, b.y0, b.x1, b.y1]), []);
  const viewed = useRef(0);
  const retag = useRef(() => {});
  const onView = useCallback((v: View) => {
    if (TAGS.some((k) => settings().tags[k])) {
      clearTimeout(viewed.current);
      viewed.current = window.setTimeout(() => retag.current(), 90);
    }
    if (scaleBox.current && document.activeElement !== scaleBox.current) scaleBox.current.value = formatNumber(screenScale(v), 0);
    scaleText.current = `1:${formatNumber(screenScale(v), 0)}`;
    if (scaleSpan.current) scaleSpan.current.textContent = scaleText.current;
    // açı yavaş değişir: görünümün ortası bir km oynayınca yeniden sorulur
    const key = [epsgNow.current, Math.round(v.x / 1000), Math.round(v.y / 1000)].join();
    if (key === northAsked.current) return;
    northAsked.current = key;
    crsConvergence(epsgNow.current, v.x, v.y).then((a) => northAsked.current === key && setNorth(a), () => {});
  }, []);
  const scaleBox = useRef<HTMLInputElement>(null);
  /** görünüm başlığındaki ölçek; başlık yeniden kurulunca son değerle gelir */
  const scaleSpan = useRef<HTMLElement | null>(null);
  const scaleText = useRef("");
  useEffect(() => void (drawing && layerLinetypes().then(setLinetypes, () => {})), [drawing, !!look]);

  const applyCrs = useCallback((epsg: number) => {
    setEpsg(epsg);
    cursor.current.epsg = epsg;
    void updatePlace();
  }, []);

  const state = JSON.stringify([epsg, panes[0].visible]);
  // proje açılmadıkça katman ve sistem değişikliği sorulmaz: yalnız çizime bakan kullanıcı uyarı görmesin
  const dirty = !!drawing && (work !== saved.work || edit.revision !== saved.edit || JSON.stringify(modules) !== saved.modules || (!!project && state !== saved.state));
  /** tam ekran hesap ekranı açık */
  const space = tool === "volume" || tool === "pit" || tool === "grading" || tool === "layers" || tool === "import" || tool === "coords" || tool === "road" || tool === "sewer" || tool === "template";
  const title = !drawing ? "" : project ? fileName(project) : path && !isProject(path) ? t("imported", fileName(path)) : fileName(path);
  const lastWork = useRef("");
  if (work !== null) lastWork.current = work;
  const now = { sheetAt, extAt, dirty, path, project, epsg, panes, active, terrain, work, drawing, revision: edit.revision, saved, modules, opened, tab, parked, order, title, layers, edit, tool, drawTool, layer, current, log, space, modes, who: chosen.who.trim() || user };
  const latest = useRef(now);
  latest.current = now;
  const who = chosen.who.trim() || user;
  const act1 = (cmd: string, more: Partial<Act> = {}): Act => ({ at: Date.now(), who: latest.current.who, cmd, ...more });
  const autosave = useAutosave(
    dirty,
    work === null ? null : JSON.stringify([path, project, state, work, terrain, edit.revision, modules]),
    () => ({ project: latest.current.project, work: workState() }),
    (e) => setMessage({ kind: "error", title: t("recoveryFailed"), text: errorText(e) }),
  );
  /** Kaydedilecek durum; `work` geçerliyken. */
  const workState = () => {
    const { epsg, panes, terrain, work, modules } = latest.current;
    return { crs: epsg, visible: [...panes[0].visible], terrainOpen: terrain, terrain: work ? (JSON.parse(work) as TerrainSettings) : null, modules: { ...modules, ...(journal.current.length && { journal: journal.current }) } };
  };

  /** Düzenlemeden sonraki hali ekrana getirir. `of`: düzenlenen çizim; bu sırada başka sekmeye geçildiyse gösterilmez, dönünce gelir. */
  /** Ekran etiketleri: görünen yerden, görünüm durunca ya da çizim değişince aynı karede yeniden bulunur. */
  const [tags, setTags] = useState<readonly Tag[]>([]);
  const tagsAsked = useRef(0);
  const readTags = async (visible: readonly boolean[]) => {
    const look = settings();
    if (!canvas.current || !TAGS.some((k) => look.tags[k])) return [];
    const [x0, y0, x1, y1] = canvas.current.seen();
    // kaydırınca kenar boş kalmasın diye yanlardan biraz fazlası
    const [w, h] = [(x1 - x0) * 0.15, (y1 - y0) * 0.15];
    return tagJob<Tag[]>({ do: "seen", show: look.tags, seen: [x0 - w, y0 - h, x1 + w, y1 + h], pixel: 1 / canvas.current.view().scale, size: look.tagSize, apart: look.tagsApart, visible }).catch((): Tag[] => []);
  };
  retag.current = () => {
    const mine = ++tagsAsked.current;
    void readTags(latest.current.panes[latest.current.active]?.visible ?? []).then((l) => mine === tagsAsked.current && setTags((was) => (was.length || l.length ? l : was)));
  };
  const showEdit = async (s: EditState, of?: number) => {
    const left = () => of !== undefined && of !== latest.current.opened;
    if (left()) return;
    const mine = ++tagsAsked.current;
    const [d, labels] = await Promise.all([editView(s.stale), readTags(s.layers.map((l, i) => latest.current.panes[latest.current.active]?.visible[i] ?? l.visible))]);
    if (left()) return;
    if (mine === tagsAsked.current) setTags(labels);
    setLayers(s.layers);
    setLayer((was) => (s.layers.some((l) => l.name === was && !l.gone) ? was : (s.layers.find((l) => l.name === "0" && !l.gone) ?? s.layers.find((l) => !l.gone))?.name ?? "0"));
    setPanes((all) => all.map((p) => ({ ...p, visible: s.layers.map((l, i) => p.visible[i] ?? l.visible) })));
    if (s.stale) setDrawing(d);
    setEdit({ ...s, opened: s.opened ?? null, notes: s.notes ?? [0, 0], additions: s.stale ? null : d, hidden: s.stale ? NO_EDIT.hidden : s.hidden });
  };
  const runEdit = useCallback(async (c: Change) => {
    const of = latest.current.opened;
    const s = await change(c);
    await showEdit(s, of);
    const list = c.cmd === "renameLayers" ? c.list : c.cmd === "renameLayer" ? [[c.name, c.to] as const] : [];
    if (list.length && latest.current.opened === of) setModules((m) => follow(m, new Map(list)));
    return s;
  }, []);

  // takım, boy, katman ya da yüzey değişince
  useEffect(() => retag.current(), [chosen.tags, chosen.tagSize, chosen.tagsApart, panes, active, solved, opened, drawing]);

  /** Modülün değiştirdiği çizimi ekrana getirir. */
  const refresh = useCallback(async () => {
    const of = latest.current.opened;
    await showEdit(await change({ cmd: "state" }), of);
  }, []);

  // çizimin dışındaki değerler: tarih, proje adı, zemin, yol ve borular
  const dated = new Intl.DateTimeFormat("tr", { day: "2-digit", month: "2-digit", year: "numeric" }).format(new Date());
  const facts = useRef("");
  const reached = JSON.stringify([opened, epsg, project || path, modules.utility ?? null, solved, dated]);
  useEffect(() => {
    if (!drawing || facts.current === reached) return;
    facts.current = reached;
    const of = opened;
    const words = t("tableWords").split("|");
    notesJob<{ count: number; state: EditState | null }>({ do: "refresh", epsg, fields: { TARIH: dated, PROJE_ADI: fileName(project || path).replace(/\.[^.]*$/, "") }, utility: modules.utility ?? null, words })
      .then((r) => (r.state ? showEdit(r.state, of) : undefined), (e) => addLog(errorText(e), "error"));
  }, [reached, !!drawing]);
  useEffect(() => {
    if (!drawing) return setTables(NO_TABLES);
    let live = true;
    noteAsk<Tables>({ op: "tables" }).then((s) => live && setTables((was) => (JSON.stringify(was) === JSON.stringify(s) ? was : s)), () => {});
    return () => void (live = false);
  }, [opened, edit.revision, !!drawing]);

  const closeNow = useRef<() => Promise<unknown>>(() => Promise.resolve());
  /** Geçerli sekmeyi arkaya alınacak haliyle verir; bekleyen kurtarma kopyası yazılır. */
  const park = async (): Promise<Parked | null> => {
    await closeNow.current();
    // çekirdekteki son adım ekrana gelmeden çıkılırsa kurtarma kopyası onu kaçırır
    if (latest.current.drawing) {
      await editPanel.current?.settle();
      const s = await change({ cmd: "state" });
      if (s.revision !== latest.current.edit.revision) {
        await showEdit(s);
        await new Promise((r) => setTimeout(r));
      }
    }
    const copy = await autosave.leave();
    const { drawing, tab: id, title, dirty, path, project, layers, panes, active, edit, tool, terrain, drawTool, layer, log, modules, saved, epsg, sheetAt, current } = latest.current;
    return drawing && { id, title, dirty, drawing, path, project, layers, panes, active, edit, tool, terrain, drawTool, layer, log, modules, work: lastWork.current, saved, epsg, current, views: canvas.current!.views(), copy, sheetAt, journal: journal.current };
  };
  /** Arkadaki sekmeyi öne getirir; `kept`: yerine arkaya geçen. */
  const show = async (p: Parked, kept: Parked | null) => {
    await tabSelect(p.id);
    autosave.enter(p.id, p.copy);
    setParked((all) => [...all.filter((o) => o.id !== p.id), ...(kept ? [kept] : [])]);
    setTab(p.id);
    setMessage(null);
    setOverlay(null);
    setViews(p.views);
    setOpened((n) => n + 1);
    setDrawing(p.drawing);
    setLayers(p.layers);
    setEdit(p.edit);
    setPanes(p.panes);
    setActive(p.active);
    setTool(p.tool);
    setSheetAt(p.sheetAt);
    setDrawTool(p.drawTool);
    setLayer(p.layer);
    setCurrent(p.current);
    setBrief(NO_TERRAIN);
    setLog(p.log);
    setPath(p.path);
    setProject(p.project);
    setInitial(p.work ? (JSON.parse(p.work) as TerrainSettings) : null);
    setWork(p.work);
    setModules(p.modules);
    journal.current = p.journal;
    setTerrain(p.terrain);
    setSaved(p.saved);
    applyCrs(p.epsg);
    // arkaya alınırken süren düzenleme varsa sonucu şimdi gelir
    const s = await change({ cmd: "state" });
    if (s.revision !== p.edit.revision) await showEdit(s);
  };
  /** Sekme işleri sırayla: biri sürerken ötekisi başlamaz. */
  const onTabs = async (run: () => Promise<void>) => {
    if (busy.current) return;
    busy.current = true;
    try {
      await run();
    } catch (e) {
      setMessage({ kind: "error", title: t("tabs"), text: errorText(e) });
    } finally {
      autosave.release();
      busy.current = false;
    }
  };
  const goTab = useCallback((id: number) => onTabs(async () => {
    const p = latest.current.parked.find((p) => p.id === id);
    if (p) await show(p, await park());
  }), []);
  /** Sıradaki sekme; `by` −1 ise önceki. */
  const stepTab = useCallback((by: number) => {
    const { order, tab } = latest.current;
    void goTab(order[(order.indexOf(tab) + by + order.length) % order.length]);
  }, []);
  const closeTab = useCallback((id: number) => onTabs(async () => {
    const other = latest.current.parked.find((p) => p.id === id);
    if (other && !other.dirty) {
      await tabClose(id);
      backedUp.delete(id);
      setParked((all) => all.filter((p) => p.id !== id));
      return setOrder((all) => all.filter((n) => n !== id));
    }
    // kaydedilmemiş sekme, ne kapandığı görülsün diye öne gelir
    if (other) await show(other, await park());
    await closeNow.current();
    if (!latest.current.drawing || ((other?.dirty ?? latest.current.dirty) && !(await confirmDiscard()))) return;
    autosave.hold();
    await autosave.clear();
    const { order, parked } = latest.current;
    const rest = order.filter((n) => n !== id);
    const next = parked.find((p) => p.id === rest[Math.min(order.indexOf(id), rest.length - 1)]);
    setOrder(next ? rest : [id]);
    if (next) await show(next, null);
    else {
      setDrawing(null);
      setLayers([]);
      setEdit(NO_EDIT);
      setPanes(ONE_PANE);
      setActive(0);
      setOverlay(null);
      setBrief(NO_TERRAIN);
      setLog([]);
      setPath("");
      setProject("");
      setInitial(null);
      setWork("");
      journal.current = [];
      setModules({});
      setMessage(null);
      setOpened((n) => n + 1);
      setSaved({ work: "", state: "", edit: 0, modules: "{}" });
    }
    await tabClose(id);
    backedUp.delete(id);
  }), []);

  /** Dosya seçtirip açar; `path` verilirse onu, `copy` verilirse kurtarma kopyasını, `blank` ise boş çizimi açar. */
  const openFile = useCallback(async ({ path: given, copy, blank, backup, pack }: { path?: string; copy?: Found; blank?: boolean; /** zamanlanmış yedek */ backup?: Backup; /** yeni çizimin şablonu */ pack?: Package } = {}) => {
    if (busy.current) return;
    busy.current = true;
    let name = "";
    /** yarıda kalırsa bırakılacak yeni sekme */
    let fresh = 0;
    let adopted = false;
    let kept: Parked | null = null;
    try {
      const { drawing: shown, tab: old, parked } = latest.current;
      const picked = blank ? "" : backup ? (backup.file ?? backup.drawing) : copy ? (copy.file ?? copy.drawing) : (given ?? (await pickFile()));
      if (picked === null) return;
      name = fileName(picked);
      // açık dosya: sekmesine geçilir; zaten önündeyse diskteki hali yeniden okunur
      const holds = (p: { project: string; path: string }) => !!picked && !copy && !backup && pathKey(p.project || p.path) === pathKey(picked);
      const there = !(shown && holds(latest.current)) && parked.find(holds);
      if (there) return void (await show(there, await park()));
      const { dirty, path: at, project: of } = latest.current;
      const replace = !shown || holds(latest.current) || (!dirty && !at && !of);
      // üstüne açılan dosyanın açık kutusu önce bırakılır
      if (replace) await closeNow.current();
      if (replace && latest.current.dirty && !(await confirmDiscard())) return;
      if (!replace) fresh = ++lastTab.current;
      const tab = fresh || old;
      // çöken çalışma, dosya başlangıç ekranı görülmeden açılınca da önerilir; şimdi bırakılan çalışma önerilmez
      const same = (f: Found) => pathKey(f.file ?? f.drawing) === pathKey(picked) && !(f.own && latest.current.path);
      const left = copy || blank || backup ? undefined : (await recoveryList(tab).catch(() => [])).find(same);
      if (left && (await confirmRecover(name, left))) copy = left;
      setWorking(t("loading", name));
      setMessage(null);
      const recovered = backup ? await backupOpen(backup.id, tab) : copy && (await recoveryOpen(copy.id, tab));
      adopted = !!copy;
      const found = recovered ?? (isProject(picked) ? await projectOpen(picked) : null);
      let path: string | null = picked;
      if (found?.blank) path = "";
      else if (found) {
        path = found.drawing ?? (await pickDrawing(t("projectFind", fileName(found.wanted))));
        if (!path) return setMessage({ kind: "error", title: t("errorTitle", name), text: t("projectNoDrawing", found.wanted) });
      }
      autosave.hold();
      if (fresh) kept = await park();
      let waiting = true;
      if (path) void drawingGlimpse(path).then((g) => waiting && setGlimpse(g), () => {});
      const d = await openDrawing(path || null, tab).finally(() => (waiting = false));
      const restored = found && (await projectRestore(found.project));
      const from = pack && (await packageJob<{ modules: Modules }>({ do: "apply", package: pack, modules: {} })).modules;
      const edited = await change({ cmd: "state" });
      const visible = restored?.visible ?? d.layers.map((l) => l.visible);
      const crs = found?.project.crs ?? pack?.crs ?? defaultCrs();
      const open = found ? found.project.terrainOpen : latest.current.terrain;
      const work = workOf(restored?.terrain ?? null);
      const { journal: acts = [], ...modules }: Modules = restored?.modules ?? { ...from, ...(pack?.section && { plot: { ...PLOT_DEFAULTS, ...from?.plot, template: pack.section } }) };
      journal.current = found ? grown(acts, act1(backup ? "restore" : "open", { name: backup ? formatTime(backup.saved) : name })) : [];
      if (fresh) {
        autosave.enter(tab, null);
        setTab(tab);
        setOrder((all) => [...all, tab]);
        if (kept) setParked((all) => [...all, kept!]);
        fresh = 0;
      }
      setViews(null);
      setOverlay(null);
      setOpened((n) => n + 1);
      setDrawing(d);
      setLayers(edited.layers);
      setEdit(NO_EDIT);
      setPanes([{ visible, show: SHOW }]);
      setActive(0);
      if (edited.revision) await showEdit(edited);
      else setEdit({ ...NO_EDIT, linetypeScale: edited.linetypeScale, linked: edited.linked, notes: edited.notes ?? [0, 0] });
      if (blank) setTool("");
      setDrawTool("select");
      setLayer(d.layers.some((l) => l.name === "0") ? "0" : (d.layers[0]?.name ?? "0"));
      setBrief(NO_TERRAIN);
      setLog([]);
      setPath(path);
      setProject(recovered ? (recovered.file ?? "") : found ? picked : "");
      setInitial(restored?.terrain ?? null);
      setWork(work);
      setModules(modules);
      setTerrain(open);
      applyCrs(crs);
      setSaved(copy || backup ? UNSAVED : { work, state: JSON.stringify([crs, visible]), edit: edited.revision, modules: JSON.stringify(modules) });
      if (copy) autosave.adopt();
      adopted = false;
      const notes = copy ? [t("recoveredText")] : backup ? [t("backupOpened", formatTime(backup.saved))] : [];
      if (picked && !copy && !backup) remember(picked);
      if (recovered?.newer) notes.push(t("recoveredNewer"));
      if (restored?.changed) notes.push(t("projectChanged"));
      if (restored?.skipped) notes.push(t("projectSkipped", formatCount(restored.skipped)));
      if (restored?.missing.length) notes.push(t("projectMissing", restored.missing.join(", ")));
      notes.push(...(await drawingNotes()));
      if (modules.package) after(() => void offerNewer(modules.package!));
      if (notes.length) setMessage({ kind: "done", title: t(copy ? "recovered" : "opened", name), text: notes.join(" ") });
    } catch (e) {
      setMessage({ kind: "error", title: t("errorTitle", name), text: errorText(e) });
    } finally {
      // açılamayan kopya yerinde kalsın; öndeki çizim önde kalsın
      if (fresh) await tabClose(fresh).catch(() => {});
      else if (adopted) await recoveryRelease(latest.current.tab).catch(() => {});
      if (fresh && kept) await tabSelect(kept.id).catch(() => {});
      autosave.release();
      busy.current = false;
      setWorking("");
      setGlimpse(null);
    }
  }, []);

  /** `other`: açık proje olsa da yeri sorulur; sonraki kayıtlar yeni dosyaya gider. */
  const saveProject = useCallback(async (other = false) => {
    const { path, project, epsg, panes, work, drawing, revision, modules } = latest.current;
    if (busy.current || !drawing) return;
    busy.current = true;
    let name = "";
    try {
      if (work === null) return setMessage({ kind: "error", title: t("projectSave"), text: t("projectInvalid") });
      const target = (!other && project) || (await pickProjectPath(project || path));
      if (!target) return;
      name = fileName(target);
      setWorking(t("saving", name));
      setMessage(null);
      await logged();
      const acts = grown(journal.current, act1("save", { name }));
      const { modules: own, ...rest } = workState();
      const written = await projectSave(target, { ...rest, modules: { ...own, journal: acts } });
      journal.current = acts;
      remember(written);
      setProject(written);
      setSaved({ work, state: JSON.stringify([epsg, panes[0].visible]), edit: revision, modules: JSON.stringify(modules) });
      if (target !== project) setMessage({ kind: "done", title: t("saved", fileName(written)), text: t(path && !isProject(path) ? "projectSavedImport" : "projectSavedText") });
    } catch (e) {
      setMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    } finally {
      busy.current = false;
      setWorking("");
    }
  }, []);

  const logged = useJournal(opened, edit.revision, !!drawing, who, (acts) => void (journal.current = grown(journal.current, ...acts)));
  useEffect(() => void userName().then(setUser, () => {}), []);
  const lastViews = useRef<View[] | null>(null);
  useEffect(() => {
    const old = salvage?.();
    salvage = () => {
      const { drawing, tab, parked, order } = latest.current;
      return drawing && { front: { ...latest.current, drawing, id: tab, work: lastWork.current, views: lastViews.current ?? [], copy: null, journal: journal.current }, parked, order, last: lastTab.current };
    };
    if (!old) return;
    lastTab.current = old.last;
    setParked(old.parked);
    setOrder(old.order);
    void onTabs(() => show(old.front, null));
  }, []);

  /** Çalışmayı yedek klasörüne yazar; son yedekten beri değişmediyse yazmaz. */
  const backup = async (always = false) => {
    const { path, project, epsg, panes, work, terrain, revision, modules, drawing, tab, dirty } = latest.current;
    if (!drawing || work === null || busy.current) return;
    const key = JSON.stringify([path, project, epsg, panes[0].visible, work, terrain, revision, modules]);
    if (!always && (!dirty || backedUp.get(tab) === key)) return;
    await backupWrite(tab, project || null, workState(), settings().backupKeep);
    backedUp.set(tab, key);
  };
  const backupNow = useRef(backup);
  backupNow.current = backup;
  useEffect(() => rescueWith(() => backupNow.current(true)), []);
  useEffect(() => {
    if (!(chosen.backup > 0)) return;
    const timer = setInterval(() => void backupNow.current().catch((e) => setMessage({ kind: "error", title: t("backupFailed"), text: errorText(e) })), chosen.backup * 60_000);
    return () => clearInterval(timer);
  }, [chosen.backup]);

  // ekranın gerçek ölçüsü ilk açılışta sorulur
  useEffect(() => void (settings().pxmm || setDialog("ruler")), []);

  /** Yol, yüzey ya da kazı dosyasını açık projeye ekler; proje yoksa yenisi açılır. Sistemi farklıysa sorulur. */
  const addPart = async (given?: string) => {
    const path = given ?? (await pickPart());
    if (!path) return;
    const name = fileName(path);
    try {
      if (!latest.current.drawing) await openFile({ blank: true });
      // yeni sekme çizilsin: sekmenin ayarları okunan parçayı silmesin
      await new Promise((r) => setTimeout(r, 50));
      const { epsg, modules } = latest.current;
      let p = await partRead(path, epsg, false, modules.shifts ?? []);
      if (p.differs) {
        const list = await crsList();
        const called = (c: number) => list.find((k) => k[0] === c)?.[1] ?? `EPSG:${c}`;
        if (!(await confirmConvert(name, called(p.epsg), called(epsg)))) return;
        p = await partRead(path, epsg, true, modules.shifts ?? []);
      }
      if (p.layer !== null) await refresh();
      if (p.kind === "dig") {
        const read = p.value as Partial<DigSettings>;
        setModules((m) => ({ ...m, dig: joinDig(m.dig, read) }));
      } else {
        setTerrain(true);
        // arazi çalışması yeni kurulduysa önce kaynakları okunsun
        for (let k = 0; !terrainPanel.current && k < 50; k++) await new Promise((r) => setTimeout(r, 20));
        if (p.kind === "surface") setSurfaceOn(true);
        await flowsNow.current.apply(t("partAdded", p.name), async (site) => site.put(terrainPanel.current!.add(await site.terrain(), p)));
      }
      setMessage({ kind: "done", title: t("partAdded", p.name), text: t(`part_${p.kind}`) });
    } catch (e) {
      setMessage({ kind: "error", title: t("errorTitle", name), text: errorText(e) });
    }
  };
  const addPartNow = useRef(addPart);
  addPartNow.current = addPart;
  useEffect(() => void startupFile().then((path) => (path ? (isPart(path) ? addPartNow.current(path) : openFile({ path })) : undefined), () => {}), []);
  // başka yerde çift tıklanan parça dosyası bu pencereye düşebilir
  useEffect(() => {
    let live = true;
    const look = async () => {
      for (const p of await partsWaiting().catch(() => [])) if (live) await addPartNow.current(p);
      if (live) setTimeout(() => void look(), 1500);
    };
    void look();
    return () => void (live = false);
  }, []);

  // pencere kapanırken kaydedilmemiş çalışma sorulur
  useEffect(() => {
    const stop = getCurrentWindow().onCloseRequested(async (e) => {
      const { dirty, parked } = latest.current;
      if ((dirty || parked.some((p) => p.dirty)) && !(await confirmDiscard())) return e.preventDefault();
      await autosave.clear();
      for (const p of parked) await recoveryClear(p.id).catch(() => {});
    });
    return () => void stop.then((f) => f());
  }, []);

  const saveFile = useCallback(async () => {
    if (busy.current || !latest.current.drawing) return;
    const { revision } = latest.current;
    busy.current = true;
    let name = "";
    try {
      const target = await pickSavePath(path);
      if (!target) return;
      name = fileName(target);
      // biçimin kabul etmediği katman adları kaydetmeden önce gösterilir
      const ncz = /\.ncz$/i.test(target);
      const renames = ncz || /\.dwg$/i.test(target) ? await layerJob<[string, string][]>({ do: "names", dwg: !ncz }) : [];
      if (renames.length && !(await confirmNames(renames, ncz))) return;
      // R2000 kaydı dinamik bloğun parametrelerini taşımaz
      const dynamic = /\.dwg$/i.test(target) ? (await noteAsk<BlockRow[]>({ op: "blocks" })).filter((b) => b.dynamic).map((b) => b.name) : [];
      if (dynamic.length && !(await confirmDynamic(dynamic))) return;
      setWorking(t("saving", name));
      setMessage(null);
      const done = savedMessage(name, await saveDrawing(target));
      const { linked, notes } = latest.current.edit;
      setMessage({ ...done, text: [done.text, linked ? t("linksSaved", formatCount(linked)) : "", notes[0] ? t("notesSaved", formatCount(notes[0])) : ""].filter(Boolean).join(" ") });
      // proje açık değilse düzenlemeler artık yeni çizimdedir
      if (!latest.current.project) setSaved((s) => ({ ...s, edit: revision }));
    } catch (e) {
      setMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    } finally {
      busy.current = false;
      setWorking("");
    }
  }, [path]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (hotKey.current?.(e)) e.preventDefault();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);

  /** Bütün kısayollar: basılan tuşun komutunu çalıştırır; çalıştıysa doğru. */
  const hotKey = useRef<(e: KeyboardEvent) => boolean>(null);
  const zoomAll = () => (solidView.current ? solidView.current.fit() : canvas.current?.zoomAll());
  /** Üç boyutlu görünümde imlecin altındaki yüzey noktası. */
  const showPoint = useCallback((p: [number, number, number] | null) => {
    east.current!.value = p ? formatCoord(p[0]) : "–";
    north.current!.value = p ? formatCoord(p[1]) : "–";
    height.current!.value = p ? formatNumber(p[2], 2) : "–";
    cursor.current.at = p && { x: p[0], y: p[1] };
    void updatePlace();
  }, []);

  const showCursor = useCallback((p: { x: number; y: number } | null) => {
    const { digits } = settings();
    east.current!.value = p ? formatNumber(p.x, digits) : "–";
    north.current!.value = p ? formatNumber(p.y, digits) : "–";
    if (!p) height.current!.value = "–";
    cursor.current.at = p;
    terrainPanel.current?.cursor(p);
    editPanel.current?.cursor(p);
    void updatePlace();
  }, []);

  /** İmlecin enlemi, boylamı, geoidi. Aynı anda tek istek; bu sırada imleç oynadıysa son yer için yinelenir. */
  const updatePlace = useCallback(async () => {
    const c = cursor.current;
    if (c.running) return;
    c.running = true;
    try {
      for (;;) {
        const { at, epsg } = c;
        const p = at && (await locate(epsg, at.x, at.y).catch(() => null));
        if (c.at !== at || c.epsg !== epsg) continue;
        const put = (o: HTMLOutputElement | null, v: string) => void (o && (o.value = v)); // gezgin kapalı olabilir
        put(lat.current, p ? formatDegrees(p.lat) : "–");
        put(lon.current, p ? formatDegrees(p.lon) : "–");
        put(geoid.current, p && p.undulation !== null ? `${p.undulation.toFixed(2)} m (${p.model})` : "–");
        outside.current!.hidden = !at || !!p?.inside;
        return;
      }
    } finally {
      c.running = false;
    }
  }, []);

  useEffect(() => void crsList().then(setSystems, (e) => setMessage({ kind: "error", title: t("crs"), text: errorText(e) })), []);

  const changeCrs = (epsg: number) => {
    localStorage.setItem("koordinatSistemi", String(epsg));
    applyCrs(epsg);
  };

  const objects = useMemo(() => layers.reduce((n, l) => n + l.count, 0), [layers]);
  useEffect(() => {
    if (!drawing) return setPoints([]);
    let live = true;
    editPoints().then((p) => live && setPoints(p), () => {});
    return () => void (live = false);
  }, [opened, edit.revision]);

  // eski dilde yazılmış iletiler kalmaz
  const spoken = useRef(locale);
  useEffect(() => {
    if (spoken.current === locale) return;
    spoken.current = locale;
    setLog([]);
  });
  const addLog = useCallback((text: string, kind?: Line["kind"], again?: Again) => setLog((l) => [...l, { text, kind, again }].slice(-LOG)), []);
  const showHeight = useCallback((z: number | null) => {
    height.current!.value = z === null ? "–" : formatNumber(z, 2);
    canvas.current?.level(z === null ? "" : formatNumber(z, 2));
  }, []);
  const setMode = (change: Partial<Modes>) =>
    setModes((m) => {
      // orto ile kutupsal aynı anda anlamsızdır
      const next = { ...m, ...change, ...(change.ortho ? { polar: false } : change.polar ? { ortho: false } : {}) };
      saveModes(next);
      return next;
    });
  // canlı kümeler: kayıtlı sorgulardan canlı olanlar
  const live = JSON.stringify((modules.queries ?? []).filter((q) => q.live).map((q) => [q.name, q.text]));
  useEffect(() => {
    if (!drawing) return;
    const of = opened;
    void editSets(JSON.parse(live) as [string, string][]).then((sets) => latest.current.opened === of && setEdit((e) => ({ ...e, sets })), () => {});
  }, [opened, live]);
  // rengi olan canlı kümelerin (nokta grubu) üyeleri çizimin üstünde
  const colored = JSON.stringify((modules.queries ?? []).filter((q) => q.live && q.color).map((q) => [q.name, q.color]));
  useEffect(() => {
    const list = JSON.parse(colored) as [string, string][];
    if (!drawing) return;
    if (!list.length) return canvas.current?.sketch({ shapes: [], marks: [] }, 3);
    let on = true;
    void Promise.all(list.map(async ([name, color]) => {
      const ids = await editMembers(name);
      const l = await measureJob<{ points: [number, number, number | null][] }[]>({ do: "list", ids, limit: GROUPED });
      return l.filter((o) => o.points.length === 1).map((o) => ({ at: [o.points[0][0], o.points[0][1]] as const, color }));
    })).then((m) => on && canvas.current?.sketch({ shapes: [], marks: m.flat() }, 3), () => {});
    return () => void (on = false);
  }, [opened, colored, edit.sets, edit.revision]);
  useEffect(() => {
    if (!drawing || !edit.groups) return setGroups([]);
    let on = true;
    editGroups().then((g) => on && setGroups(g), () => {});
    return () => void (on = false);
  }, [opened, edit.revision, edit.groups]);
  /** içine tıklanınca seçilen alanlar: yalnız kadastro paneli açıkken onun parselleri */
  const areas = useMemo(() => layers.map((l) => l.name).filter((n) => tool === "cadastre" && n === modules.cadastre?.parcels), [layers, modules.cadastre, tool]);
  const chosenPick = useRef(chosen.clickNew);
  useEffect(() => {
    if (chosenPick.current === chosen.clickNew) return;
    chosenPick.current = chosen.clickNew;
    setMode({ pick: chosen.clickNew ? "new" : "add" });
  }, [chosen.clickNew]);
  // standart denetimi: çizim ya da standart değişince
  useEffect(() => {
    const { standard } = modules;
    if (!drawing || !standard) return setOdd(null);
    let on = true;
    const timer = setTimeout(() => void layerJob<StandardReport>({ do: "check", standard }).then((r) => on && setOdd(r), () => on && setOdd(null)), 60);
    return () => ((on = false), clearTimeout(timer));
  }, [opened, edit.revision, modules.standard]);
  const oddCount = odd ? odd.layers.length + odd.own + odd.kind : 0;
  const changeModule = <K extends keyof Modules>(k: K) => (v: Modules[K]) => void (latest.current.opened === opened && setModules((m) => ({ ...m, [k]: v })));

  /** Paketi projeye uygular; çizimi ve ayarları birlikte. Sistem yalnız boş çizimde değişir. */
  const applyPackage = async (p: Package, replace: boolean): Promise<Applied> => {
    const of = latest.current.opened;
    const r = await packageJob<{ applied: Applied; modules: Modules }>({ do: "apply", package: p, modules: latest.current.modules, replace });
    if (of !== latest.current.opened) return r.applied;
    await refresh();
    const section = p.section && (replace || !r.modules.plot?.template);
    setModules({ ...r.modules, ...(section && { plot: { ...PLOT_DEFAULTS, ...r.modules.plot, template: p.section } }) });
    if (p.crs && !latest.current.layers.some((l) => l.count)) applyCrs(p.crs);
    return r.applied;
  };
  /** Projenin paketi kitaplıkta yenilendiyse sorar. */
  const offerNewer = async (stamp: NonNullable<Modules["package"]>) => {
    const of = latest.current.opened;
    const p = newerPackage(await packageJob<PackageRow[]>({ do: "list", folder: await packageFolder() }).catch(() => []), stamp);
    if (!p || of !== latest.current.opened || !(await confirmAct(t("packageNewer", packageName(p.name)), t("packageNewerText", String(stamp.version), String(p.version))))) return;
    await latestPackage.current(p, true).catch((e) => setMessage({ kind: "error", title: t("packages"), text: errorText(e) }));
  };
  const latestPackage = useRef(applyPackage);
  latestPackage.current = applyPackage;

  // karşılaştırma başka çizimde geçersizdir
  useEffect(() => (setDiff(null), setExtAt(null)), [opened]);
  /** Tolerans sorulur, eski çizim seçilir, sonuç penceresi açılır. */
  const compareNow = async () => {
    if (!beside) flushSync(() => setTool(""));
    let file: string | null = null;
    await editPanel.current!.flow(t("compare"), "compare", async (io) => {
      const v = await io.number(t("compareTolerance"), tolerance, { measure: "none", digits: 4 });
      if (typeof v !== "number" || v < 0) return;
      setTolerance(v);
      file = (await io.wait(pickOlder())) ?? null;
      if (file && !(await io.wait(compare(file, v)))) file = null;
    });
    if (file) void openJob("compareTable");
  };
  const compare = async (file: string, tolerance: number) => {
    const of = latest.current.opened;
    try {
      const result = await compareWith(file, workState(), tolerance);
      const drawing = await comparisonView();
      if (of !== latest.current.opened) return false;
      setDiff({ file, result, drawing });
      return true;
    } catch (e) {
      setMessage({ kind: "error", title: t("compare"), text: errorText(e) });
      return false;
    }
  };
  const diffLayers = useMemo(() => diff && diff.drawing.layers.map((l) => diffShown.includes(WHATS[Number(l.name[0])])), [diff, diffShown]);
  const diffOn = tool === "compare" && !!diff;
  // karşılaştırılırken çizimin kendisi soluk durur
  const panesShown = useMemo(() => (diffOn ? panes.map((p) => ({ ...p, faded: layers.map(() => true) })) : panes), [diffOn, panes, layers.length]);
  const showDiff = (r: DiffRow) => {
    const pad = Math.max(r.box[2] - r.box[0], r.box[3] - r.box[1]) ? 0 : 5;
    canvas.current?.zoomBox({ x0: r.box[0] - pad, y0: r.box[1] - pad, x1: r.box[2] + pad, y1: r.box[3] + pad }, SELECTED_FILL / 2);
  };
  const saveText = (suffix: string, text: string) => void pickOutput(project || path, suffix, ["csv"]).then((p) => (p ? writeText(p, text).then(() => addLog(t("saved", fileName(p)), "result")) : undefined)).catch((e) => setMessage({ kind: "error", title: t("errorSaveTitle", suffix), text: errorText(e) }));

  const shifts = modules.shifts ?? [];
  const refs = useReferences({ list: modules.references, crs: epsg, shifts, base: project, opened, on: !!drawing, onError: (e) => addLog(errorText(e), "error") });
  const batch = useBatch((m, failed) => {
    setMessage(m);
    failed.forEach((f) => addLog(f, "error"));
  });
  const sheets = modules.sheets ?? [];
  const words = plotWords(systems.find((c) => c[0] === epsg)?.[1] ?? "");
  /** Çizimin bütünü. */
  const extent = useMemo((): Box | null => {
    const l = [drawing?.view, edit.additions?.view].filter((b) => !!b);
    return l.length ? { x0: Math.min(...l.map((b) => b.x0)), y0: Math.min(...l.map((b) => b.y0)), x1: Math.max(...l.map((b) => b.x1)), y1: Math.max(...l.map((b) => b.y1)) } : null;
  }, [drawing, edit.additions]);
  const openSheet = (i: number) => (setSheetAt(i), setTool("sheet"));
  /** Yeni pafta: bir önceki paftanın sayfa ayarı, modelde bakılan yer. */
  const addSheet = () => {
    const setup = sheets.at(-1)?.setup ?? SETUP;
    const frame = rectOf(roomOf(setup));
    const v = canvas.current!.view();
    changeModule("sheets")([...sheets, { name: "", setup, contents: false, ports: [{ ...PORT, frame, center: [v.x, v.y], rot: (v.turn * 180) / Math.PI, scale: fitScale([0, 0, v.width / v.scale, v.height / v.scale], frame) }] }]);
    openSheet(sheets.length);
  };
  const dropSheet = async () => {
    if (!(await confirmRemove(t("sheetRemoveText", nameOf(sheets, sheetAt))))) return;
    changeModule("sheets")(sheets.filter((_, i) => i !== sheetAt));
    setSheetAt(Math.max(0, sheetAt - 1));
    if (sheets.length === 1) setTool("");
  };
  const moveSheet = (by: number) => {
    const l = [...sheets];
    [l[sheetAt], l[sheetAt + by]] = [l[sheetAt + by], l[sheetAt]];
    changeModule("sheets")(l);
    setSheetAt(sheetAt + by);
  };

  const e = () => editPanel.current;
  /** Modül komutları (`flows/`): istemleri çizim komutlarınınki, bütünü tek adım. */
  const [thing, setThing] = useState<Thing | null>(null);
  const thingNow = useRef(thing);
  const [result, setResult] = useState<ResultOf | null>(null);
  thingNow.current = thing;
  const startAt = useRef<P2 | null>(null);
  const opens = useRef(new Map<string, () => void>());
  const flows = useFlows({
    tab, revision: edit.revision, now: latest, editPanel, terrainPanel, canvas, run: runEdit, refresh, setModules, thing: thingNow,
    onThing: (v) => ((thingNow.current = v), setThing(v)), onSurface: () => setSurfaceOn(true), onWindow: (id) => windowOf(id), onResult: (r) => (setResult(() => r), setTool("result")),
    onPick: (p) => overlayer.current?.pick(p, settings().pickBox * canvas.current!.pixel()) ?? null,
    visible: () => latest.current.panes[latest.current.active]?.visible ?? [], layers: () => latest.current.layers.map((l) => l.name),
    onStart: () => {
      if (!beside) flushSync(() => setTool(""));
    },
  });
  const flowsNow = useRef(flows);
  flowsNow.current = flows;
  useEffect(() => (setThing(null), setResult(null)), [opened, tab]);
  /** Açık işin komutu (`jobs.tsx`); bileşeni `tool` ve `terrain` söyler. */
  const [job, setJob] = useState("");
  const shownJob = drawing ? jobOf(job, tool) : "";
  const shownNow = useRef(shownJob);
  shownNow.current = shownJob;
  /** 3B görünümdeyken açılan kutu ve sonuç penceresi, görünümü kapatmaz */
  const [beneath, setBeneath] = useState(false);
  const in3d = tool === "solid" || (beneath && !!shownJob && JOBS[shownJob].tool === tool);
  const in3dNow = useRef(in3d);
  in3dNow.current = in3d;
  /** Tamam'dan önce bileşenin yapacağı iş. */
  const [closing, setClosing] = useState(false);
  const confirmJob = useRef<(() => unknown) | null>(null);
  const session = useRef<Session | null>(null);
  const keptJob = useRef(false);
  const jobQueue = useRef<Promise<unknown>>(Promise.resolve());
  const queued = (f: () => Promise<unknown>) => (jobQueue.current = jobQueue.current.then(f).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error")));
  const shut = () => {
    const own = JOBS[shownNow.current]?.tool ?? "";
    flushSync(() => {
      setJob("");
      // 3B görünüm ve pafta, üstlerinde açılan kutu kapanınca da durur
      if (in3dNow.current) setTool("solid");
      else if (own && own !== "sheet") setTool("");
    });
  };
  /** Açık pencereyi kapatır: `ok` iken kutudaki değerler tek adım olur, değilse hiçbiri kalmaz. */
  const closeJob = (ok = false) => queued(async () => {
    const own = session.current;
    keptJob.current = false;
    let then: unknown;
    if (own && ok) {
      setClosing(true);
      then = await Promise.resolve(confirmJob.current?.()).finally(() => setClosing(false));
      if (then === false) return;
      if (!(await own.keep())) return void addLog(t("error_invalid"), "error");
      keptJob.current = true;
    } else if (own) await own.drop();
    session.current = null;
    if (shownNow.current) shut();
    if (typeof then === "function") then();
  });
  /** Şablon düzenleyicisi: kesit paftasının yazılan değerleri kalır, düzenleyici kapanınca kutu döner. */
  const openTemplate = () => void queued(async () => {
    await session.current?.keep();
    session.current = null;
    keptJob.current = true;
    shut();
    fromPlot.current = true;
    setTool("template");
  });
  closeNow.current = () => (session.current || shownNow.current ? closeJob() : Promise.resolve());
  const wanted = useRef("");
  /** Komutun penceresini açar; açık iletişim kutusu önce vazgeçilerek kapanır. `then`: bileşen kurulduktan sonra. */
  const openJob = (id: string, then?: () => void) => {
    const own = JOBS[id];
    wanted.current = id;
    return queued(async () => {
      if (!latest.current.drawing || wanted.current !== id) return;
      keptJob.current = false;
      if (session.current) {
        await session.current.drop();
        session.current = null;
      }
      if (editPanel.current?.busy()) editPanel.current.choose("select");
      if (own.tool === "" || NEEDS_GROUND.has(own.tool)) flushSync(() => setTerrain(true));
      if (own.way === "dialog") session.current = await flows.begin(id === "ext" ? (latest.current.extAt?.title ?? id) : (registry.current.find((c) => c.id === id)?.title.replace(/…$/, "") ?? id));
      flushSync(() => {
        setBeneath(in3dNow.current);
        if (own.tool || latest.current.tool !== "edit") setTool(own.tool as ToolName);
        setJob(id);
      });
      await new Promise((r) => setTimeout(r));
      then?.();
    });
  };
  /** Başka iş başlıyor: açık iletişim kutusu vazgeçilir. */
  const leaving = () => !!session.current || (shownNow.current !== "" && JOBS[shownNow.current].way === "dialog");
  /** kazı, şebeke ve kavşağın son sonucu */
  const [solution, setSolution] = useState<TerrainReport | null>(null);
  useEffect(() => setSolution(terrainPanel.current?.report() ?? null), [solved, work, opened]);
  const [outcome, setOutcome] = useState<Outcome>(NOTHING_FOUND);
  useEffect(() => setOutcome(NOTHING_FOUND), [opened]);
  const overlayer = useRef<OverlayHandle>(null);
  // sonuç penceresi açıkken hesap yenilenirse tablosu da yenilenir
  const shownResult = useMemo(() => (typeof result === "function" ? result() : result), [result, solution, solved, edit.revision, modules]);
  /** “Göster”: kutu çekilir, komut satırı sorar; yanıttan sonra ya da Esc'de kutu döner. */
  const [asking, setAsking] = useState(false);
  const showFrom = useCallback(async (f: Flow) => {
    flushSync(() => setAsking(true));
    try {
      await editPanel.current!.flow(t("jobShow"), "show", f);
    } catch (x) {
      addLog(typeof x === "string" ? x : errorText(x), "error");
    } finally {
      setAsking(false);
    }
  }, []);
  /** Tıklanan yerdeki modül nesnesi: planda görünen yüzeyin üçgen kenarı, eğrisi ya da dış sınırı. */
  /** Seçili yolun tutamağı: some önce seçilir, yeniden tıklanınca taşınır; kurbun ortası yarıçapı değiştirir. */
  const handleAt = (p: P2, max: number): (() => void) | null => {
    const g = overlayer.current?.handle(p, max);
    if (!g) return null;
    const now = thingNow.current;
    const same = now?.kind === "pi" && g.thing.kind === "pi" && now.id === g.thing.id && now.at === g.thing.at;
    return () => {
      thingNow.current = g.thing;
      setThing(g.thing);
      if (g.middle) byId("roadThrough").run();
      else if (same) runAt("roadIp", p);
    };
  };
  const thingAt = async (p: P2, max: number, inside = false): Promise<(() => void) | null> => {
    const s = latest.current.work ? (JSON.parse(latest.current.work) as TerrainSettings) : null;
    const show = (v: Thing) => () => ((thingNow.current = v), setThing(v));
    const own = overlayer.current?.pick(p, max, inside);
    if (own) {
      return show(own);
    }
    if (s?.ground.kind === "named" && surfaceOn) {
      const { id } = s.ground;
      const own = s.surfaces?.find((x) => x.id === id);
      const z = await terrainHeights([p, [p[0] - max, p[1]], [p[0] + max, p[1]], [p[0], p[1] - max], [p[0], p[1] + max]]).catch(() => []);
      const known = z.filter((v) => v !== null);
      const step = own?.style?.interval ?? terrainPanel.current?.report()?.interval ?? 0;
      const [a, b] = [Math.min(...(known as number[])), Math.max(...(known as number[]))];
      const line = step > 0 && Math.floor(a / step) !== Math.floor(b / step);
      if (known.length && (known.length < z.length || line || (own?.style?.triangles && (await terrainPick("flip", p[0], p[1], max).catch(() => null))))) return show({ kind: "surface", id });
    }
    return null;
  };
  // menüler, şerit, arama ve komut satırı aynı işleri çalıştırır
  const off = !drawing || !!working;
  // bu ekranlar zemine dayanır; yüzey, arazi paneli ilk açıldığında kurulur
  useEffect(() => {
    if ((["volume", "pit", "grading", "sewer"].includes(tool) || (tool === "template" && work)) && !brief.ground) setTerrain(true);
  }, [tool]);
  const go = (what: typeof tool) => setTool((v) => (v === what ? "" : what));
  /** Zemin kutusu: kaynak, karşılaştırma ve sınır. */
  const openTerrain = () => void openJob("terrain");
  /** Ağaçta seçilen yüzey ya da yol çalışılan olur. */
  const pickGround = (v: { kind: "surface" | "road"; id: number }) => {
    thingNow.current = v;
    setThing(v);
    setTerrain(true);
    void flows.apply(t("explorer"), async (site) => {
      const s = await site.terrain();
      await site.put(v.kind === "surface" ? { ...s, ground: { kind: "named", id: v.id } } : roadsOf(s).some((r) => r.id === v.id) ? withRoads(s, roadsOf(s), v.id) : s);
    }).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"));
  };
  /** Yüzeyi ya da yolu dosyaya yazar; biçimi dosyanın uzantısı söyler. */
  const saveCalc = async (kind: "surface" | "road" | "dig") => {
    setTerrain(true);
    let name = "";
    try {
      if (kind === "dig") {
        const { dig } = latest.current.modules;
        if (!dig?.stages.some((q) => q.areas.length || q.roads.length)) return addLog(t("flNoDig"), "error");
        const title = fileName(project || path).replace(/\.[^.]*$/, "") || t("c_dig");
        const target = await pickPartPath("dig", title);
        if (!target) return;
        name = fileName(target);
        await partSave(target, "dig", title, epsg, dig);
        return setMessage({ kind: "done", title: t("saved", name), text: t("partSaved", title) });
      }
      const s = await terrainPanel.current?.settings();
      if (!s) throw t("flBadSettings");
      const own = s.ground.kind === "named" ? s.surfaces?.find((k) => s.ground.kind === "named" && k.id === s.ground.id) : undefined;
      const value = kind === "road" ? s.road : { ...(own ?? { name: t("surfNewName", "1") }), edits: s.edits?.filter((x) => JSON.stringify(x.source) === JSON.stringify(s.ground)) ?? [] };
      if (kind === "road" ? !s.road?.pis.length : !terrainPanel.current!.report()?.surface) return addLog(t(kind === "road" ? "partNoRoad" : "partNoSurface"), "error");
      const title = kind === "road" ? s.roadName || t("roadUnnamed", String((s.roadId ?? 0) + 1)) : own?.name || t("surfNewName", "1");
      const target = await pickCalcPath(kind, title);
      if (!target) return;
      name = fileName(target);
      if (isPart(target)) {
        await partSave(target, kind, title, epsg, value);
        setMessage({ kind: "done", title: t("saved", name), text: t("partSaved", title) });
      } else setMessage(savedMessage(name, await terrainSave(target, kind === "road")));
    } catch (x) {
      if (typeof x === "string") addLog(x, "error");
      else setMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(x) });
    }
  };
  /** LandXML güzergâhı: tek ve sorunsuzsa hemen alınır, değilse kutuda seçilir. */
  const importRoute = async () => {
    let name = "";
    try {
      const file = await pickLandXml();
      if (!file) return;
      name = fileName(file);
      const found = await landxmlRoutes(file);
      if (!found.length) return setMessage({ kind: "error", title: t("errorTitle", name), text: t("roadNoRoutes") });
      flushSync(() => setTerrain(true));
      const s = await terrainPanel.current!.settings();
      const clean = found.length === 1 && !found[0].obstacle && !found[0].remarks.length && !s?.road?.pis.length;
      const next = clean && terrainPanel.current!.withRoute(found[0]);
      if (next) await flows.apply(t("c_roadImport"), (site) => site.put(next));
      else await openJob("roadRoutes", () => terrainPanel.current?.offer(found));
    } catch (x) {
      setMessage({ kind: "error", title: t("errorTitle", name), text: errorText(x) });
    }
  };
  const openRoad = () => {
    setTerrain(true);
    setTool("road");
  };
  const openSolid = () => {
    if (in3d) return close();
    setTool("solid");
    // yüzey, arazi paneli ilk açıldığında kurulur
    if (!brief.ground) setTerrain(true);
  };
  const pick = (k: Tool) => {
    if (!beside) setTool("edit");
    editPanel.current?.choose(k);
  };
  /** Kayda bir iş: `id` ileti anahtarıdır; anahtardan ayrıysa kimlik ve adını veren işlev. */
  const command = (id: MessageKey | readonly [string, () => string], start: () => void, { keys, ...more }: Partial<Omit<Command, "id" | "title" | "other" | "run" | "short">> & { draws?: boolean } = {}): Command => {
    const [name, text] = typeof id === "string" ? [id, () => t(id)] : id;
    if (FLOWS[name]) opens.current.set(name, start);
    const c: Command = { id: name, title: text(), other: inOther(text), disabled: off, icon: iconOf(name), ...bindings(name, keys), ...more, run: () => exec(c, start) };
    return c;
  };
  /** Adı `c_`, açıklaması `h_` iletisinde duran komut. */
  const own = (id: string, start: () => void, names = "", more: Parameters<typeof command>[2] = {}) => {
    const hint = `h_${id}`;
    const label = `s_${id}`;
    return { ...command([id, () => t(`c_${id}` as MessageKey)], start, { names, ...(isMessage(hint) ? { hint: t(hint) } : {}), ...more }), ...(isMessage(label) ? { label: t(label) } : {}) };
  };
  /** Her iş buradan geçer: son komut, kullanım sayısı, makro kaydı, komut geçmişi. */
  const exec = (c: Command & { draws?: boolean }, open: () => void) => {
    // 3B'de nokta gösterilmez: var olan kesit hattının penceresi görünümün üstünde açılır
    const cut = c.id === "sectionCut" && in3dNow.current && !!latest.current.work && (JSON.parse(latest.current.work) as TerrainSettings).section.path.length > 1;
    const flow = cut ? undefined : FLOWS[c.id];
    const at = startAt.current;
    const begin = flow ? () => void flows.start(c.id, c.title, flow, at).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error")) : JOBS[c.id] ? () => void openJob(c.id, open) : open;
    // aynı anda tek iletişim kutusu durur: başka komut öncekini vazgeçerek kapatır
    const start = !leaving() || (!flow && JOBS[c.id]) ? begin : () => void closeJob().then(begin);
    // geri alınacak adım olup olmadığını Rust bilir: arka arkaya basışta ekrandaki durum geridedir
    if (c.disabled && (off || !/^edit(Undo|Redo)$/.test(c.id))) return;
    ranCommand(c.id);
    const m = ran.current;
    if (!c.silent) {
      m.last = c.id;
      m.recent = [c.id, ...m.recent.filter((id) => id !== c.id)].slice(0, 5);
      m.uses[c.id] = (m.uses[c.id] ?? 0) + 1;
      store("komutSayisi", m.uses);
      if (!c.draws && !m.typed) addLog(`› ${c.title}`, undefined, { command: c.id });
    }
    if (m.steps && !m.playing && !/^(macro|option:|command[A-Z])/.test(c.id)) m.steps.push({ kind: "command", id: c.id });
    try {
      start();
    } catch (e) {
      // yarıda kalan komut bırakılır; değişiklik yapan istek Rust'ta tek adımdır
      report("komut", e, { part: "" });
      editPanel.current?.choose("select");
    }
  };
  const draw = (k: Tool, names = ""): Command => {
    const key = `edit${k[0].toUpperCase()}${k.slice(1)}`;
    return command(key as MessageKey, () => pick(k), { names, draws: true, silent: k === "select", hint: t(`${key}Hint` as MessageKey) });
  };
  /** Akışı olan komutun penceresi: ayrıntılar orada durur. */
  const windowOf = (id: string) => (JOBS[id] ? void openJob(id, opens.current.get(id)) : opens.current.get(id)?.());
  const act = (key: MessageKey, what: Parameters<EditHandle["act"]>[0], names: string, more: Partial<Command> = {}) => command(key, () => editPanel.current?.act(what), { names, ...more });
  const panel = (key: "plot" | "survey" | "cadastre" | "utility" | "junction" | "volume" | "pit" | "grading", names: string) => command(key, JOBS[key] ? () => {} : () => go(key), { names, hint: t(`${key}Title`), on: tool === key });
  const about = async () => setMessage({ kind: "done", title: "PegaXCad+", text: t("helpAboutText", await getVersion().catch(() => "")) });
  const note: NoteRun = async (job, from) => {
    if (!from?.length) return (await editPanel.current?.note(job)) ?? null;
    return runEdit({ cmd: "note", job, blocks: from }).catch((e) => (addLog(errorText(e), "error"), null));
  };
  /** Nesneleri stille etiketler; çizimde olmayan stil eklenir, ikisi tek adımdır. */
  const labelWith = async (style: LabelStyle, ids: number[]): Promise<number | null> => {
    const from = latest.current.edit.revision;
    const fresh = !tables.labels.some((l) => l.name === style.name);
    if (fresh && !(await note({ op: "setTables", tables: { ...tables, labels: [...tables.labels, style] } }))) return null;
    const s = await note({ op: "labelAll", style: style.name, ids, visible: latest.current.panes[latest.current.active].visible.map((v, i) => v && !layers[i]?.frozen && !layers[i]?.gone) });
    if (!s) return null;
    const count = s.report?.count ?? 0;
    if (fresh) await runEdit({ cmd: "merge", from, done: { cmd: "label", count, value: null, name: null } });
    addLog(t("labelled", formatCount(count)), "result");
    return count;
  };
  /** Bütün alanlara alan, bütün noktalara kot. */
  const labelTarget = (target: LabelStyle["target"], field: string, ready: number) => void labelWith(tables.labels.find((l) => l.target === target && l.form.includes(field)) ?? readyLabels()[ready], editPanel.current?.selected() ?? []).catch((e) => addLog(errorText(e), "error"));
  const declutter = async (): Promise<string | null> => {
    const r = (await note({ op: "declutter", ids: [] }))?.report;
    if (!r) return null;
    const text = t("declutterDone", formatCount(r.count ?? 0), formatCount(r.overlaps ?? 0), formatCount(r.locked ?? 0));
    addLog(text, "result");
    return text;
  };
  const chosenIds = () => editPanel.current?.selected() ?? [];
  const onChosen = (f: (ids: number[]) => void) => () => (chosenIds().length ? f(chosenIds()) : addLog(t("editSelectFirst"), "error"));
  /** Aracı kipiyle açar. */
  const bring = (k: Tool, form: Parameters<EditHandle["bring"]>[1], way?: OptionId) => {
    if (!beside) setTool("edit");
    editPanel.current?.bring(k, form, way);
  };
  const dimCommands = (["horizontal", "vertical", "aligned", "rotated", "angular", "arcLength", "radial", "diametral", "ordinate", "baseline", "chain"] as const).map((k) => command([`dim:${k}`, () => t("dimNamed", t(`option_${k}`))], () => bring("dim", {}, k), { names: `dim olcu ${({ horizontal: "dimlinear yatay", vertical: "dimlinear dusey", aligned: "dimaligned", rotated: "dimrotated", angular: "dimangular aci", arcLength: "dimarc yay", radial: "dimradius", diametral: "dimdiameter cap", ordinate: "dimordinate koordinat", baseline: "dimbaseline", chain: "dimcontinue zincir" })[k]}`, draws: true }));
  const noteCommands = [
    draw("text", "text dtext yazi"), draw("mtext", "mtext cok satirli paragraf"),
    null, command("editDim", () => bring("dim", {}, "smart"), { hint: t("editDimHint"), names: "dim olcu akilli", draws: true }), { title: t("dimKinds"), sub: dimCommands },
    command("dimEdges", onChosen((ids) => void note({ op: "dimEdges", ids, distance: (6 * (tables.dims[0]?.scale ?? 1000)) / 1000, style: "", layer })), { hint: t("dimEdgesHint"), names: "toplu kenar olcusu cephe" }),
    draw("leader", "mleader isaret cizgisi ok"), draw("leg", "mleaderedit kol ekle"), draw("symbol", "kot sembolu egim oku nirengi"),
    command("editTable", () => void editInfo(chosenIds()).then((i) => (setTableInfo(i), setDialog("table")), () => (setTableInfo(null), setDialog("table"))), { hint: t("editTableHint"), names: "table tablo excel koordinat ozeti" }),
    null, command("labelAreas", () => labelTarget("area", "{alan", 0), { hint: t("labelAreasHint"), names: "parsel alan etiket" }), command("labelLevels", () => labelTarget("point", "{kot", 2), { hint: t("labelLevelsHint"), names: "nokta kot etiket" }),
    command("labelAll", () => setDialog("labels"), { hint: t("labelAllHint"), names: "etiket label toplu otomatik" }), command("declutter", () => void declutter(), { hint: t("declutterHint"), names: "cakismasiz etiket yerlesim overlap" }),
    null, command("paperOn", onChosen(() => setDialog("paper")), { hint: t("paperOnHint"), names: "annotative olcek bilen kagit boyu" }), command("paperOff", onChosen((ids) => void note({ op: "paper", ids, on: false })), { names: "annotative kagit boyu" }),
    command("drawingScale", () => setDialog("drawingScale"), { hint: t("drawingScaleHint"), names: "cannoscale cizim olcegi annotation" }),
    null, command("textFind", () => setDialog("find"), { hint: t("textFindHint"), names: "find replace bul degistir" }), command("textSpell", () => setDialog("spell"), { hint: t("textSpellHint"), names: "spell yazim denetimi imla" }),
    command("styles", () => setDialog("styles"), { hint: t("stylesHint"), names: "style dimstyle yazi olcu etiket stili" }),
    null, command("notesBroken", () => void noteAsk<{ id: number }[]>({ op: "broken" }).then((l) => (l.length ? found(l.map((o) => o.id)) : addLog(t("notesFine"), "result")), () => {}), { hint: t("notesBrokenHint"), names: "kopuk olcu bag dimdisassociate" }),
    command("noteReconnect", onChosen((ids) => void note({ op: "reconnect", ids }).then((s) => s && addLog(t("reconnected", formatCount(s.notes?.[1] ?? 0)), "result"))), { names: "dimreassociate bagla" }),
  ];
  const blockCommands = [
    command("blocks", () => {}, { hint: t("blocksHint"), on: tool === "blocks", names: "blok kutuphanesi sembol adcenter toolpalettes" }), own("codesPlace", () => {}, "kod sembol"),
    draw("insert", "insert ekle blok"), draw("define", "block blok tanimla"), draw("attribute", "attdef oznitelik"),
    null, command("blockOpen", onChosen((ids) => void note({ op: "open", id: ids[0] })), { hint: t("blockOpenHint"), names: "refedit bedit yerinde duzenle" }),
    command("blockClose", () => void note({ op: "close", save: true }), { disabled: off || !edit.opened, names: "refclose bclose" }), command("blockDiscard", () => void note({ op: "close", save: false }), { disabled: off || !edit.opened, names: "refclose vazgec" }),
    null, draw("pin", "bagla nesneye"), command("noteUnpin", onChosen((ids) => void note({ op: "unpin", ids })), { names: "bagi coz" }),
    command("attributeTable", () => (setListing(""), setDialog("attributes")), { hint: t("attributeTableHint"), names: "eattext dataextraction oznitelik tablosu" }),
  ];
  const tasks: Command[] = [
    command("taskImport", () => setTool("import"), { names: "gnss csv txt import" }),
    command("taskArea", () => setTool("cadastre"), { names: "parsel alan listesi" }),
    command("taskVolume", () => setTool("volume"), { names: "volume kazi dolgu" }),
    command("stakeList", () => setDialog("stakeout"), { hint: t("stakeHint"), names: "aplikasyon listesi stakeout" }),
    command("coords", () => setTool("coords"), { hint: t("coordHint"), on: tool === "coords", names: "koordinat donusum datum geoit dilim epsg transform" }),
    command("pointGroup", () => setDialog("pointGroup"), { hint: t("pointGroupHint"), names: "nokta grubu kod kot" }),
  ];
  const sheetOpen = tool === "sheet" && !!sheets[sheetAt];
  const sheetCommands = [
    command("sheetNew", addSheet, { names: "layout pafta yeni" }),
    command("sheetRename", () => setDialog("sheetName"), { disabled: !sheetOpen, names: "layout pafta ad" }),
    command("sheetCopy", () => {
      const s = sheets[sheetAt];
      changeModule("sheets")([...sheets.slice(0, sheetAt + 1), { ...s, name: t("sheetCopyName", nameOf(sheets, sheetAt)), number: undefined }, ...sheets.slice(sheetAt + 1)]);
      setSheetAt(sheetAt + 1);
    }, { disabled: !sheetOpen, names: "layout pafta kopyala" }),
    command("sheetLeft", () => moveSheet(-1), { disabled: !sheetOpen || !sheetAt, names: "layout pafta sirala" }),
    command("sheetRight", () => moveSheet(1), { disabled: !sheetOpen || sheetAt >= sheets.length - 1, names: "layout pafta sirala" }),
    ...(["port", "ring", "text"] as const).map((k) => command(({ port: "sheetPort", ring: "sheetPortRing", text: "sheetText" } as const)[k], () => sheetPanel.current?.add(k), { disabled: !sheetOpen, hint: t(({ port: "h_sheetPort", ring: "h_sheetPortRing", text: "h_sheetText" } as const)[k]), names: "layout pafta viewport mview" })),
    command("sheetSetup", () => {}, { disabled: !sheetOpen, names: "page setup kagit" }), own("sheetTitles", () => {}, "title block antet", { disabled: !sheetOpen }),
    command("sheetRemove", () => void dropSheet(), { disabled: !sheetOpen, names: "layout pafta sil" }),
  ];
  const setSheets = [
    command("sheetTiles", () => (sheets.length ? openSheet(Math.min(sheetAt, sheets.length - 1)) : addSheet(), after(() => sheetPanel.current?.tiles())), { names: "bolumleme pafta indeksi" }),
    command("sheetAlong", () => (sheets.length ? openSheet(Math.min(sheetAt, sheets.length - 1)) : addSheet(), after(() => sheetPanel.current?.along())), { names: "yol boyunca plan profil" }),
    command("sheetContents", () => {
      changeModule("sheets")([{ name: t("sheetContents"), setup: { ...(sheets[0]?.setup ?? SETUP), frame: true }, contents: true, ports: [] }, ...sheets]);
      openSheet(0);
    }, { hint: t("sheetContentsTitle"), names: "icindekiler pafta listesi sheet set" }),
  ];
  const outputCommands = [
    command("print", () => setDialog("print"), { hint: t("printHint"), names: "plot yazdir cikti pdf png svg", anywhere: true }),
    command("printAll", () => setDialog("printAll"), { hint: t("printAllHint"), names: "publish toplu cikti yayinla", anywhere: true }),
    command("printStop", () => batch.stop(), { disabled: !batch.state?.running, names: "toplu cikti iptal", anywhere: true }),
  ];
  const refCommands = [
    command("refs", () => {}, { hint: t("refsHint"), on: tool === "refs", names: "xref externalreferences dis referans" }),
    command("refAttach", () => void openJob("refs", () => refsPanel.current?.attach()), { hint: t("refAttachHint"), names: "xattach imageattach pdfattach dis referans goruntu" }),
    command("refReloadAll", () => refs.reload((modules.references ?? []).map((r) => r.id)), { disabled: off || !modules.references?.length, names: "xref reload yenile" }),
  ];
  const zoomSelected = () => {
    const ids = editPanel.current?.selected() ?? [];
    if (!ids.length) return addLog(t("editSelectFirst"), "error");
    void zoomTo(ids);
  };
  /** Nesnelerin kutusu ekranın %80'ini doldurur; tek nokta çevresiyle görünür. */
  const zoomTo = async (ids: number[]) => {
    const b = await editExtent(ids);
    if (!b) return;
    const pad = Math.max(b[2] - b[0], b[3] - b[1]) ? 0 : 10;
    canvas.current?.zoomBox({ x0: b[0] - pad, y0: b[1] - pad, x1: b[2] + pad, y1: b[3] + pad }, SELECTED_FILL);
  };
  const veil = (only: boolean) => {
    const ids = editPanel.current?.selected() ?? [];
    if (!ids.length) return addLog(t("editSelectFirst"), "error");
    if (!only) editPanel.current?.select([]);
    void runEdit({ cmd: "veil", ids, only });
  };
  const arrange = (front: boolean) => {
    const ids = editPanel.current?.selected() ?? [];
    if (!ids.length) return addLog(t("editSelectFirst"), "error");
    void runEdit({ cmd: "arrange", ids, front }).catch((e) => addLog(errorText(e), "error"));
  };
  const arrangeAll = (what: "hatches" | "texts", front: boolean) => void runEdit({ cmd: "arrangeAll", what, front }).catch((e) => addLog(errorText(e), "error"));
  const saved0 = modules.views ?? [];
  const saveView = (name: string, key: string) => {
    const { x, y, scale, turn } = canvas.current!.view();
    const v: SavedView = { name, key, x, y, scale, turn, hidden: layers.filter((_, i) => pane.visible[i] === false).map((l) => l.name) };
    // aynı ad ya da tuş yenisinin olur
    changeModule("views")([...saved0.filter((o) => o.name !== name).map((o) => (key && o.key === key ? { ...o, key: "" } : o)), v]);
  };
  const applyView = (v: SavedView) => {
    canvas.current?.show(v);
    const off = new Set(v.hidden);
    setPane({ visible: layers.map((l) => !off.has(l.name)), faded: undefined, before: undefined });
  };
  const split = (n: number) => {
    setPanes((all) => Array.from({ length: n }, (_, i) => all[i] ?? all[Math.min(active, all.length - 1)]));
    setActive((i) => Math.min(i, n - 1));
  };
  const arrangement = (name: string): Workspace => ({ name, layout, ribbon: ribbonTab });
  const applyWorkspace = (w: Workspace) => {
    setLayout(normal(w.layout));
    setRibbonTab(RENAMED[w.ribbon] ?? w.ribbon);
  };
  const openSetting = (k: SettingName | null) => {
    setSetting(k);
    setDialog("settings");
  };
  const seen = panes[active]?.show ?? SHOW;
  const always = { disabled: false } as const;
  const paneCommands = ([1, 2, 3, 4] as const).map((n) => command(`panes_${n}`, () => split(n), { on: panes.length === n, names: "pencere viewport bol" }));
  const showCommands = (["weights", "fills", "texts", "numbers", "heights"] as const).map((k) => command(`show_${k}`, () => setPanes((all) => all.map((p, i) => (i === active ? { ...p, show: { ...p.show, [k]: !p.show[k] } } : p))), { on: seen[k], names: "pencere gorunum" }));
  const viewCommands = [
    command("viewSave", () => setDialog("saveView"), { names: "gorunum view" }),
    command("viewsManage", () => setDialog("views"), { names: "gorunum view" }),
    ...saved0.map((v) => command([`view:${v.name}`, () => t("viewNamed", v.name)], () => applyView(v), { keys: v.key && `Alt+${v.key}`, names: "gorunum view" })),
  ];
  const orderCommands = [
    command("orderFront", () => arrange(true), { names: "draworder front" }),
    command("orderBack", () => arrange(false), { names: "draworder back" }),
    command("editAbove", () => pick("above"), { hint: t("editAboveHint"), names: "draworder above" }),
    command("orderHatches", () => arrangeAll("hatches", false), { names: "draworder" }),
    command("orderTexts", () => arrangeAll("texts", true), { names: "draworder" }),
  ];
  const mapCommands = (["", "street", "satellite"] as const).map((k) => command(k === "street" ? "mapStreet" : k ? "mapSatellite" : "mapNone", () => (k === "satellite" && !settings().satellite ? openSetting("satellite") : setSettings({ map: k })), { on: chosen.map === k, names: "harita map altlik" }));
  const zoomCommands = [
    command("zoomAll", zoomAll, { hint: t("zoomAllTitle"), names: "zoom extents" }),
    command("zoomWindow", () => canvas.current?.zoomWindow(), { hint: t("zoomWindowTitle"), names: "zp zoom window" }),
    command("zoomSelected", zoomSelected, { names: "zs zoom object secilen" }),
    command("zoomPrevious", () => canvas.current?.step(-1), { names: "zoom previous" }),
    command("zoomNext", () => canvas.current?.step(1), { names: "zoom next" }),
    command("zoomScale", () => scaleBox.current?.focus(), { names: "zoomscale" }),
    command("viewTurn", () => setDialog("turn"), { names: "plan rotateview" }),
    command("viewNorth", () => canvas.current?.turn(0), { names: "northup" }),
  ];
  const veilCommands = [
    command("veilOnly", () => veil(true), { names: "isolate yalit" }),
    command("veilHide", () => veil(false), { names: "hide gizle" }),
    command("veilEnd", () => void runEdit({ cmd: "unveil" }), { names: "unisolate goster", disabled: off || !edit.veiled }),
  ];
  const panelCommands = [
    ...(["explorer", "side", "layers", "command"] as const).map((p) => command([`panel:${p}`, () => t("panelToggle", panelTitle(p))], () => setLayout({ ...layout, hidden: layout.hidden.includes(p) ? layout.hidden.filter((q) => q !== p) : [...layout.hidden, p] }), { ...always, on: !layout.hidden.includes(p), names: "panel" })),
    ...PANEL_IDS.map((p) => command([`window:${p}`, () => t("panelWindow", panelTitle(p))], () => setLayout({ ...layout, hidden: layout.hidden.filter((q) => q !== p), windows: layout.windows.includes(p) ? layout.windows.filter((q) => q !== p) : [...layout.windows, p] }), { ...always, on: layout.windows.includes(p), names: "panel window ikinci ekran" })),
    command("layoutReset", () => setLayout(DEFAULT_LAYOUT), { ...always, names: "panel layout duzen" }),
    own("spaceSite", () => setLayout(DEFAULT_LAYOUT), "standart duzen workspace calisma alani", always),
    own("spaceDraw", () => setLayout({ ...DEFAULT_LAYOUT, hidden: [...new Set([...DEFAULT_LAYOUT.hidden, "side" as const])] }), "genis cizim alani workspace", always),
  ];
  const workspaceCommands = [
    ...WORKSPACES.map((w) => command(w.key, () => applyWorkspace({ ...w, name: "", layout: DEFAULT_LAYOUT }), { ...always, hint: t("workspace"), names: "calisma alani workspace" })),
    ...workspaces.map((w) => command([`workspace:${w.name}`, () => w.name], () => applyWorkspace(w), { ...always, hint: t("workspace"), names: "calisma alani workspace" })),
    command("workspaceSave", () => setDialog("saveWorkspace"), { ...always, names: "calisma alani workspace duzen" }),
    ...workspaces.map((w) => command([`workspaceDelete:${w.name}`, () => t("workspaceDelete", w.name)], () => {
      const next = workspaces.filter((o) => o !== w);
      store("calismaAlanlari", next);
      setWorkspaces(next);
    }, { ...always, names: "calisma alani workspace" })),
  ];
  const MODES = [["snap", "osnap yakala"], ["track", "otrack izleme autotrack"], ["groups", "pickstyle grup"], ["mesh", "grid izgara"], ["ortho", "ortho dik"], ["grid", "gridsnap izgara"], ["polar", "polar"], ["tip", "dynamic dyn"]] as const;
  const modeCommands = MODES.map(([k, names]) => command(`mode${k[0].toUpperCase()}${k.slice(1)}` as MessageKey, () => setMode({ [k]: !latest.current.modes[k] }), { silent: true, on: modes[k], names }));
  const angles: Angles = modules.angles ?? { unit: chosen.angle, geodetic: true };
  const fence = modules.fence ?? null;
  const setFence = (f: SavedFence | null) => changeModule("fence")(f ?? undefined);
  const queries = modules.queries ?? [];
  const fences = modules.fences ?? [];
  const found = (l: number[]) => (editPanel.current?.select(l), addLog(t("queryFound", formatCount(l.length)), "result"));
  const askFor = (text: string) => void editAsk(text, visible, editPanel.current?.selected() ?? [], fence?.fence ?? null).then((r) => ("ids" in r ? found(r.ids) : addLog(t(`query_${r.error.code}`), "error")), (e) => addLog(errorText(e), "error"));
  const similar = (by: readonly Like[] = settings().similarBy) => {
    const ids = editPanel.current?.selected() ?? [];
    if (!ids.length) return addLog(t("editSelectFirst"), "error");
    void editSimilar(ids, visible, by).then((l) => editPanel.current?.select(l), (e) => addLog(errorText(e), "error"));
  };
  const macroCommands = [
    command(ran.current.steps ? "macroStop" : "macroRecord", () => {
      const m = ran.current;
      if (m.steps) return setDialog("macro");
      m.steps = [];
      addLog(t("macroRecording"));
      setRecording(true);
    }, { silent: true, on: recording, names: "macro makro action recorder" }),
    ...macros.map((m) => command([`macro:${m.name}`, () => t("macroNamed", m.name)], () => void playMacro(m), { names: `makro ${m.name}` })),
    ...macros.map((m) => command([`macroDelete:${m.name}`, () => t("macroDelete", m.name)], () => keepMacros(macros.filter((o) => o !== m)), { ...always, silent: true, names: "makro macro" })),
  ];
  const keepMacros = (list: Macro[]) => {
    store("makrolar", list);
    setMacros(list);
  };
  /** Makroyu oynatır; bütün adımları geçmişte tek adımdır. */
  const playMacro = async (m: Macro) => {
    const now = ran.current;
    if (now.playing) return;
    now.playing = true;
    try {
      const from = (await change({ cmd: "state" })).revision;
      for (const s of m.steps) {
        if (s.kind === "command") {
          flushSync(() => registry.current.find((c) => c.id === s.id)?.run());
          await editPanel.current?.settle();
        } else await editPanel.current?.play(s);
      }
      await editPanel.current?.settle();
      await runEdit({ cmd: "merge", from, done: { cmd: "macro", count: 0, value: null, name: m.name } });
    } catch (e) {
      addLog(errorText(e), "error");
    } finally {
      now.playing = false;
      now.last = `macro:${m.name}`;
    }
  };
  /** Kapatılan katmanlardan arazinin ve modüllerin hesapladıkları. */
  const inUse = async (off: LayerRow[]): Promise<string[]> => {
    const used = new Set<string>();
    const seek = (v: unknown, key: string): void => {
      if (typeof v === "string") void (/layer|parcels/i.test(key) && used.add(v));
      else if (v && typeof v === "object") Object.entries(v).forEach(([k, x]) => seek(x, Array.isArray(v) ? key : k));
    };
    const { survey, cadastre, utility, junction, volume, pit, grading } = modules;
    seek({ survey, cadastre, utility, junction, volume, pit, grading }, "");
    const work = lastWork.current ? (JSON.parse(lastWork.current) as TerrainSettings) : null;
    if (work && brief.ground) {
      const surfaces = [work.ground, ...(work.reference.kind === "surface" ? [work.reference.source] : [])];
      // katmanı seçilmemiş yüzey, o türün bütün katmanlarından kurulur
      for (const { source: s, layer } of await terrainChoices()) {
        const from = work.surfaces?.flatMap((f) => f.inputs) ?? [];
        if ((s.kind === "points" || s.kind === "triangles") && [...surfaces, ...from].some((o) => o.kind === s.kind && (o.layer === null || o.layer === s.layer))) used.add(layer);
      }
    }
    return off.filter((l) => used.has(l.name)).map((l) => l.name);
  };
  const freeze = (names: string[]) => runEdit({ cmd: "layers", list: names.map((n) => [n, { frozen: true }]) });
  /** Geçerli pencerede görünenler; donuk katmanı göstermek onu çözer. Hesapta kullanılan kapatılıyorsa ne olacağı sorulur. */
  const setVisible = (next: boolean[]) => {
    const thaw = layers.filter((l, i) => next[i] && l.frozen);
    setPane({ visible: layers.map((l, i) => (l.frozen && !next[i] ? pane.visible[i] !== false : !!next[i])) });
    void (async () => {
      if (thaw.length) await runEdit({ cmd: "layers", list: thaw.map((l) => [l.name, { frozen: false }]) });
      const how = settings().hiddenLayer;
      const off = how === "keep" ? [] : layers.filter((l, i) => visible[i] && !next[i] && l.count);
      const used = off.length ? await inUse(off) : [];
      if (used.length) await (how === "drop" ? freeze(used) : setDoubted(used));
    })().catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"));
  };
  /** Verilen (yoksa seçili nesnelerin, o da yoksa geçerli) katmandan başkasını gizler ya da soldurur. */
  const isolate = async (fade: boolean, name?: string) => {
    const ids = editPanel.current?.selected() ?? [];
    const keep = new Set(name !== undefined || !ids.length ? [layers.findIndex((l) => l.name === (name ?? layer))] : await layersOf(ids));
    const before = pane.before ?? pane.visible;
    if (fade) setPane({ before, visible: [...before], faded: layers.map((_, i) => !keep.has(i)) });
    else setPane({ before, visible: layers.map((_, i) => keep.has(i)), faded: undefined });
    addLog(t("isolated", keep.size === 1 ? layers[[...keep][0]].name : formatCount(keep.size)));
  };
  const setups = modules.layerStates ?? [];
  const saveSetup = (name: string) => changeModule("layerStates")([...setups.filter((s) => s.name !== name), {
    name, layers: listed.map((l) => [l.name, pane.visible[layers.indexOf(l)] !== false, { color: l.color, lineweight: l.lineweight, linetype: l.linetype, locked: l.locked, frozen: l.frozen, plot: l.plot, transparency: l.transparency, description: l.description }]),
  }]);
  /** Katman durumu: görünürlük ve özellikler. Durumda olmayan katman değişmez, silinen geri gelmez. */
  const applySetup = async (name: string) => {
    const s = setups.find((o) => o.name === name);
    if (!s) return;
    const of = new Map(s.layers.map((l) => [l[0], l]));
    setPane({ visible: layers.map((l, i) => of.get(l.name)?.[1] ?? pane.visible[i]), faded: undefined, before: undefined });
    const list = listed.flatMap((l): [string, LayerStyle][] => (of.has(l.name) ? [[l.name, of.get(l.name)![2]]] : []));
    if (list.length) await runEdit({ cmd: "layers", list });
    addLog(t("layerStateDone", name));
  };
  /** Standarda uydurur; `only`: yalnız bu katmanlar. */
  const conform = async (only?: string[]): Promise<Message | null> => {
    const { standard } = modules;
    if (!standard) return null;
    const to = odd?.layers.find((o) => o.name === layer)?.to;
    const left = await layerJob<StandardReport>({ do: "conform", standard, only });
    if (to && (!only || only.includes(layer))) setLayer(to);
    await refresh();
    setOdd(left);
    const n = left.layers.length + left.own + left.kind;
    return only ? null : { kind: "done", title: t("standard"), text: n ? t("stdLeft", formatCount(n)) : t("stdFine") };
  };
  /** Eklentinin gördüğü ve değiştirebildiği; hepsi kullanıcının yaptığı işlerle aynı yoldan geçer. */
  const describe = async (ids: number[]) => {
    const l = await measureJob<{ type: string; layer: string; name: string | null; text: string | null; length: number | null; area: number | null; points: [number, number, number | null][]; data: [string, string][] }[]>({ do: "list", ids, limit: 10_000 });
    return l.map((o, i) => ({ id: l.length === Math.min(ids.length, 10_000) ? ids[i] : null, kind: o.type, layer: o.layer, name: o.name, text: o.text, length: o.length, area: o.area, points: o.points, data: Object.fromEntries(o.data) }));
  };
  const failed = (r: { error: { code: string } }) => new Error(t(`query_${r.error.code}` as MessageKey));
  const host: Host = {
    selection: () => describe(chosenIds()),
    query: async (text) => {
      const r = await editAsk(text, visible, chosenIds(), null);
      if (!("ids" in r)) throw failed(r);
      return describe(r.ids);
    },
    add: async (shapes, to) => {
      if (!Array.isArray(shapes) || !shapes.length) throw { text: t("extEmpty") };
      return (await runEdit({ cmd: "add", shapes, layer: to || layer })).added;
    },
    remove: async (ids) => void (await runEdit({ cmd: "delete", ids })),
    move: async (ids, d) => (await runEdit({ cmd: "move", ids, d, copy: false })).added,
    change: async (ids, props) => {
      const known = Object.fromEntries((["layer", "color", "height", "z", "text", "linetype", "linetypeScale", "lineweight", "transparency", "data"] as const).flatMap((k) => (props[k] === undefined ? [] : [[k, props[k]]])));
      return (await runEdit({ cmd: "props", ids, ...known })).added;
    },
    select: async (ids) => void editPanel.current?.select(ids),
  };
  const extensions = useExtensions(host, (text, error) => addLog(text, error ? "error" : "result"), () => t("extSlow"));
  /** Eklentinin yaptıkları geçmişte tek adımdır. */
  const asOne = async <T,>(name: string, f: () => Promise<T>): Promise<T> => {
    const of = latest.current.opened;
    const from = (await change({ cmd: "state" })).revision;
    try {
      return await f();
    } finally {
      if (of === latest.current.opened && (await change({ cmd: "state" })).revision !== from) await runEdit({ cmd: "merge", from, done: { cmd: "extension", count: 0, value: null, name } });
    }
  };
  const openExtension = (s: Spec) => {
    flushSync(() => setExtAt(s));
    void openJob("ext");
  };
  const extensionCommands = extensions.specs.map((s) => command([`ext:${s.ext}:${s.kind}:${s.id}`, () => s.title], () => (s.kind === "command" ? void asOne(s.title, () => extensions.run(s)).catch((e) => addLog(`${s.title}: ${e instanceof Error ? e.message : errorText(e)}`, "error")) : openExtension(s)), { hint: s.hint || s.ext, names: `eklenti extension ${s.ext}` }));
  /** Eklenti nesnesi: çizilen parçalar bir gruptur, değerleri ek veridedir. `old`: yerine geçtiği nesneler. */
  const build = async (s: Spec, values: Values, at: readonly [number, number], old?: number[]) => {
    const shapes = await extensions.run(s, values, at);
    if (!Array.isArray(shapes) || !shapes.length) throw { text: t("extEmpty") };
    const had = old && groups.find((g) => g.ids.some((i) => old.includes(i)))?.name;
    const taken = new Set(groups.map((g) => g.name));
    let name = had ?? "";
    for (let k = 1; !name; k++) if (!taken.has(`${s.title} ${k}`)) name = `${s.title} ${k}`;
    const ids = await asOne(s.title, async () => {
      if (old) await host.remove(old);
      const added = await host.add(shapes as Shape[], undefined);
      const box = await editExtent(added);
      const data: [string, string][] = [[EXT_DATA, `${s.ext}|${s.id}`], ...s.fields.map((f): [string, string] => [`${EXT_DATA}.${f.name}`, String(values[f.name])]), [EXT_PLACE, [...at, box?.[0] ?? at[0], box?.[1] ?? at[1]].join()]];
      const marked = await host.change(added, { data });
      await runEdit({ cmd: "group", name, ids: marked });
      return marked;
    });
    editPanel.current?.select(ids);
    return ids;
  };
  const updateExtension = async (s: Spec, values: Values) => {
    if (!extValues) return;
    const { ids } = extValues;
    const place = (await editInfo(ids)).data.find((d) => d[0] === EXT_PLACE)?.[1]?.split(",").map(Number);
    const box = await editExtent(ids);
    if (place?.length !== 4 || !place.every(Number.isFinite) || !box) throw { text: t("edit_invalid") };
    // taşınmışsa bulunduğu yerde yeniden kurulur
    await build(s, values, [place[0] + box[0] - place[2], place[1] + box[1] - place[3]], ids);
  };
  // seçilen eklenti nesnesinin değerleri panele gelir
  useEffect(() => {
    if (tool !== "ext" || extAt?.kind !== "object") return setExtValues(null);
    let on = true;
    void (async () => {
      const ids = chosenIds();
      const data = new Map(ids.length ? (await editInfo(ids)).data : []);
      if (!on) return;
      if (data.get(EXT_DATA) !== `${extAt.ext}|${extAt.id}`) return setExtValues(null);
      setExtValues({ ids, values: Object.fromEntries(extAt.fields.map((f) => { const v = data.get(`${EXT_DATA}.${f.name}`) ?? String(f.value); return [f.name, typeof f.value === "number" ? Number(v) : v]; })) });
    })().catch(() => {});
    return () => void (on = false);
  }, [tool, extAt, picks, edit.revision]);
  const placeExtension = async (s: Spec, values: Values, p: P2) => {
    const ids = await build(s, values, p);
    addLog(t("extDrew", s.title, formatCount(ids.length)), "result");
    return ids;
  };
  /** Dosya denetimi: çizim açılmaz, yalnız neyin okunabildiği söylenir. */
  const checkDrawing = async () => {
    const file = await pickCheck();
    if (!file) return;
    const name = fileName(file);
    setWorking(t("loading", name));
    try {
      const { objects, layers, blocks, damage: d } = await checkFile(file);
      const text = [t("checkRead", formatCount(objects), formatCount(layers), formatCount(blocks))];
      if (d?.objects) text.push(t("checkLost", formatCount(d.objects)));
      if (d?.suspect) text.push(t("checkSuspect", formatCount(d.suspect)));
      if (d?.scanned) text.push(t("checkScanned"));
      if (d?.missing) text.push(t("checkMissing", formatCount(d.missing)));
      if (d) text.push(t("checkOpen"));
      setMessage({ kind: "done", title: t(d ? "checkBad" : "checkFine", name), text: text.join(" ") });
    } catch (e) {
      setMessage({ kind: "error", title: t("checkBad", name), text: errorText(e) });
    } finally {
      setWorking("");
    }
  };
  const saveSettings = () => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([exportSettings()], { type: "application/json" }));
    a.download = "PegaXCad.pegaxayar.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
  const loadSettings = async (f: File | undefined) => {
    if (!f) return;
    if (!importSettings(await f.text())) return setMessage({ kind: "error", title: t("settingsImport").replace(/…$/, ""), text: t("settingsBad") });
    rereadSettings();
    rereadKeymap();
    rereadCustom();
    setModes(savedModes());
    showLayout(normal(stored<Layout | null>("duzen", null)));
    setWorkspaces(stored<Workspace[]>("calismaAlanlari", []));
    setMacros(stored<Macro[]>("makrolar", []));
    ran.current.uses = stored<Record<string, number>>("komutSayisi", {});
    const language = localStorage.getItem("dil");
    if (language && language in LOCALES) setLanguage(language as keyof typeof LOCALES);
    setMessage({ kind: "done", title: t("settingsImport").replace(/…$/, ""), text: t("settingsImported") });
  };
  const units: Units = modules.units ?? METRIC;
  const unitText = (u: unknown) => {
    const v = (u as Units | null) ?? METRIC;
    return `${UNIT_LIST.length[v.length]?.[0]}, ${UNIT_LIST.area[v.area]?.[0]}, ${UNIT_LIST.volume[v.volume]?.[0]} (${v.digits.join("/")})`;
  };
  const watched: Watched[] = [
    { key: "crs", title: t("crs"), value: epsg, text: (v) => systems.find((c) => c[0] === v)?.[1] ?? `EPSG:${String(v)}`, restore: (v) => changeCrs(v as number) },
    { key: "units", title: t("setGroup_units"), value: modules.units ?? null, text: unitText, restore: (v) => changeModule("units")((v as Units | null) ?? undefined) },
    { key: "angles", title: t("set_angle"), value: angles, text: (v) => { const a = v as Angles; return `${t(a.unit === "grad" ? "angleGrad" : "angleDegree")}, ${t(a.geodetic ? "angleGeodetic" : "angleMath")}`; }, restore: (v) => changeModule("angles")(v as Angles) },
    { key: "datum", title: t("watchDatum"), value: modules.shifts ?? null, text: (v) => (v as number[] | null)?.join(", ") || "–", restore: (v) => changeModule("shifts")((v as number[] | null) ?? undefined) },
    { key: "linetype", title: t("linetypeScale"), value: drawing ? edit.linetypeScale : undefined, text: (v) => formatNumber(v as number, 3), restore: (v) => void runEdit({ cmd: "linetypeScale", value: v as number }) },
    { key: "scale", title: t("drawingScale").replace(/…$/, ""), value: drawing && tables !== NO_TABLES ? (tables.scale ?? 1000) : undefined, text: (v) => `1:${formatCount(v as number)}`, restore: (v) => void note({ op: "scale", to: v as number }) },
  ];
  const watch = useWatch(`${opened}/${!!drawing}`, watched, chosen.watch && !!drawing);
  const setupCommands = [
    command("layerStateSave", () => setDialog("layerState"), { silent: true, names: "katman durumu layerstate las" }),
    ...setups.map((s) => command([`layerState:${s.name}`, () => t("layerStateNamed", s.name)], () => void applySetup(s.name).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error")), { names: "katman durumu layerstate las" })),
  ];
  const standardCommands = [
    command("standardShow", () => ((layerView.current = odd ? "s:odd" : ""), setTool("layers")), { silent: true, names: "standart standards checkstandards" }),
    command("standardFix", () => void conform().then((m) => m && setMessage(m), (x) => addLog(typeof x === "string" ? x : errorText(x), "error")), { disabled: off || !oddCount, names: "standart duzelt laytrans" }),
    command("standardSelect", () => odd && found(odd.ids), { silent: true, disabled: off || !odd?.ids.length, names: "standart" }),
  ];
  const isolateCommands = [
    command("layerIsolate", () => void isolate(false), { hint: t("layerIsolateHint"), names: "layiso yalit" }),
    command("layerIsolateFade", () => void isolate(true), { hint: t("layerIsolateHint"), names: "layiso yalit soldur fade" }),
    command("layerIsolateEnd", () => pane.before && setPane({ visible: layers.map((_, i) => pane.before![i] ?? true), faded: undefined, before: undefined }), { disabled: off || !pane.before, names: "layuniso" }),
  ];
  const pickedLayers = [
    own("layerOn", () => setVisible(layers.map(() => true)), "layon laythw katman ac"),
    own("layerFreezePick", () => {}, "layfrz dondur"), own("layerLockPick", () => {}, "laylck kilitle"), own("layerMatch", () => {}, "laymch laymrg katman esle"),
  ];
  const ofSelection = command("layerOfSelection", () => void (async () => {
    const ids = editPanel.current?.selected() ?? [];
    if (!ids.length) return addLog(t("editSelectFirst"), "error");
    const l = layers[(await layersOf(ids.slice(0, 1)))[0]];
    if (l) setLayer(l.name), addLog(`${t("editLayer")}: ${l.name}`, "result");
  })().catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error")), { silent: true, hint: t("layerOfSelectionHint"), names: "laymcur gecerli katman" });
  const layerCommands = (name: string) => [
    command("layerCurrent", () => setLayer(name), { silent: true, names: "clayer gecerli katman" }),
    command("layerRename", () => (setTarget(name), setDialog("renameLayer")), { silent: true, disabled: off || name === "0", names: "rename" }),
    command("layerMerge", () => (setTarget(name), setDialog("mergeLayer")), { silent: true, disabled: off || listed.length < 2, names: "laymrg" }),
  ];
  /** Menülerde durmayan işler: süren komutunkiler, tutamağınkiler, tek seferlik yakalama. */
  const inCommand = [
    command("commandFinish", () => e()?.finish(), { silent: true }),
    command("commandBack", () => e()?.back(), { silent: true }),
    command("commandCancel", () => e()?.cancel(), { silent: true }),
  ];
  const optionCommands = OPTIONS.map((k) => command([`option:${k}`, () => k === "addTo" ? t("optionPickAdd") : k === "remove" ? t("optionPickRemove") : t((["rotated", "radial", "diametral"] as string[]).includes(k) ? "optionDim" : "optionNamed", t(`option_${k}`))], () => e()?.optionOf(k), { silent: true }));
  const pickCommands = PICKS.map((k) => command([`pick:${k}`, () => `${t("pickMode")}: ${t(`pick_${k}`)}`], () => setMode({ pick: k }), { silent: true, on: modes.pick === k, names: "pickadd secim" }));
  const fenceCommands = [
    draw("fenceRect", "fence cit"), draw("fencePolygon", "fence cit wp cp"), draw("fenceCircle", "fence cit"), draw("fenceLine", "fence cit"), draw("fenceObject", "fence cit parsel sinir"),
    draw("fenceCopy", "clip kirp cit"), draw("fenceMove", "clip kirp cit"),
    command("fenceDelete", () => e()?.fenceAct("delete"), { hint: t("fenceDeleteHint"), names: "clip kirp cit" }),
    command("fenceExport", () => void (async () => {
      if (!fence) return addLog(t("fenceNone"), "error");
      const to = await pickSavePath(path, `-${fence?.name || t("fence").toLocaleLowerCase()}`);
      if (to) e()?.fenceAct("export", to);
    })(), { hint: t("fenceExportHint"), names: "wblock clip kirp cit" }),
    command("fenceSelect", () => e()?.fenceAct("select"), { silent: true, names: "cit secim" }),
    command("fenceSave", () => (fence ? setDialog("fenceSave") : addLog(t("fenceNone"), "error")), { silent: true, names: "cit kaydet" }),
    command("fenceClear", () => setFence(null), { silent: true, names: "cit kaldir" }),
    ...fences.map((f) => command([`fence:${f.name}`, () => t("fenceNamed", f.name)], () => setFence(f), { silent: true, names: `cit fence ${f.name}` })),
    ...fences.map((f) => command([`fenceForget:${f.name}`, () => t("fenceForget", f.name)], () => changeModule("fences")(fences.filter((o) => o !== f)), { silent: true, names: "cit fence" })),
  ];
  const groupCommands = [
    command("groupMake", () => (e()?.selected().length ? setDialog("group") : addLog(t("editSelectFirst"), "error")), { silent: true, names: "group grupla" }),
    command("groupBreak", () => {
      const had = new Set(e()?.selected() ?? []);
      const own = groups.filter((g) => g.ids.some((i) => had.has(i)));
      if (!own.length) return addLog(t("groupNone"), "error");
      void (async () => {
        for (const g of own) await runEdit({ cmd: "group", name: g.name, ids: [] });
      })().catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"));
    }, { names: "ungroup grup coz" }),
    ...groups.map((g) => command([`group:${g.name}`, () => t("groupNamed", g.name, formatCount(g.ids.length))], () => e()?.select(g.ids), { silent: true, names: `grup group ${g.name}` })),
  ];
  const queryCommands = queries.map((q) => command([`query:${q.name}`, () => t("queryNamed", q.name)], () => askFor(q.text), { silent: true, hint: q.text, names: `sorgu query ${q.name}` }));
  const setCommands = edit.sets.map((s) => command([`set:${s.name}`, () => t("setNamed", s.name, formatCount(s.count))], () => void editMembers(s.name).then(found, () => {}), { silent: true, names: `kume set ${s.name}` }));
  const axisCommands = (["align", "move", "clear"] as const).map((k) => command(`axis_${k}`, () => e()?.axis(k), { silent: true, names: "ucs accudraw eksen" }));
  const snapCommands = SNAPS.map(([k]) => command([`snap:${k}`, () => t("snapOnce", t(`snap_${k}`))], () => e()?.once(k), { silent: true, names: "osnap tek seferlik" }));
  const gripCommands = (["move", "add", "delete", "arc", "line"] as const).map((k) => command(`grip_${k}`, () => e()?.atGrip(gripped.current, k), { silent: true }));
  const narrowCommands = KINDS.map((k) => command([`narrow:${k}`, () => t("narrowTo", t(`kind_${k}` as MessageKey))], () => void editNarrow(e()?.selected() ?? [], k).then((l) => e()?.select(l), () => {}), { silent: true }));
  const quickCommands = (["area", "volume", "lengths", "split"] as const).map((k) => command([quickId(k), () => t(k === "area" ? "editLabelArea" : k === "volume" ? "quickVolumeFull" : k === "lengths" ? "editLabelLengths" : "quickSplit")], () => e()?.quick(k)));
  /** Yüzey sekmesinin işleri: arazi panelini açar, kendi sayfasını ya da aracını getirir. */
  const fileJobs: Record<string, () => void> = {
    digSave: () => void saveCalc("dig"), surfaceSave: () => void saveCalc("surface"), roadSave: () => void saveCalc("road"), roadImport: () => void importRoute(), roadMenu: openRoad,
    surfaceGo: () => {
      setSurfaceOn(true);
      setTerrain(true);
      void terrainPanel.current?.settings().then(() => terrainPanel.current?.goTo());
    },
  };
  /** Akışı ya da penceresi olmayan işlerin yapacağı; ötekiler `exec`'te kendi yoluna gider. */
  const plain = (id: string) => fileJobs[id] ?? (() => {});
  const surfaceCommands = [own("surfaceShow", () => setSurfaceOn(!surfaceOn), "show hide surface yuzey gizle goster", { on: surfaceOn }), ...SURFACE_ACTS.map(([id, names]) => own(id, plain(id), names))];
  /** Nokta işleri: toplu işlem panelini açar, işlem kartını ya da denetimi getirir. */
  const pointCommands = [...["points", "pointTable", "pointCheck", "pointOriginal"], ...POINT_STEPS.map((s) => s[0]), ...POINT_MORE].map((id) => own(id, plain(id)));
  const surveyCommands = [own("surveyKnown", plain("surveyKnown"), "bilinen nokta"), own("surveySolve", plain("surveySolve"), "dengeleme"), own("surveyRoute", plain("surveyRoute"), "poligon gecki")];
  const cadastreCommands = [own("parcelSettings", plain("parcelSettings")), own("parcelSplit", plain("parcelSplit"), "ifraz"), own("parcelMerge", plain("parcelMerge"), "tevhit"), own("parcelTaking", plain("parcelTaking"), "kamulastirma"), own("parcelArrange", plain("parcelArrange"), "18 madde imar dop"), own("parcelShares", plain("parcelShares"), "dagitim cetveli hisse")];
  const networkCommands = [
    ...([["utilityDraw", "pipe manhole boru baca hat"], ["utilityMove", "baca tasi"], ["utilityTurn", "akis cikis outlet"], ["utilityNode", "manhole kapak akar"], ["utilityPipe", "cap egim diameter"], ["utilitySewer", "kanalizasyon sewer"],
      ["utilityStorm", "yagmursuyu storm"], ["utilityWater", "icmesuyu water"], ["utilityFlows", "debi hiz hidrolik"], ["utilityDrawOut", "plan boy kesit ciz"], ["utilityReport", "metraj csv cizelge"], ["utilityProfile", "boy kesit"], ["utilityFreeze", "cap sabitle"], ["utilitySave", "landxml boru agi"]] as const).map(([id, names]) => own(id, plain(id), names)),
  ];
  const digCommands = [
    own("dig", () => {}, "excavation kazi", { disabled: off }),
    ...([...DIG_ACTS, ["digLevels", "kose kotlari tablo"], ["digShape", "sev tanimi palye"]] as const).map(([id, names]) => own(id, plain(id), names, { disabled: off })),
    own("digHaul", () => setTool("grading"), "tasima kamyon simulasyon haul truck", { disabled: off }),
    own("digOne", () => setTool("pit"), "tek alan hacim pit report", { disabled: off }),
    own("partAdd", () => void addPart(), "pegaxyol pegaxyuzey pegaxkazi"),
  ];
  const roadCommands = [...ROAD_ACTS.map(([id, names]) => own(id, plain(id), names)), own("roadRoutes", () => void importRoute(), "landxml")];
  const looked = settings();
  const tagCommands = [
    own("tags", () => {}, "etiket label tag", { on: tool === "tags" }),
    ...TAG_SETS.map((k) => command([`tagSet:${k.name}`, () => t("tagSetNamed", t(k.name))], () => setSettings({ tags: k.show }), { silent: true, on: tagSetOn(looked, k.show) })),
    ...looked.tagSets.map((k) => command([`tagSet:=${k.name}`, () => k.name], () => setSettings({ tags: k.show }), { silent: true, on: tagSetOn(looked, k.show) })),
    ...TAGS.map((k) => command(`tag_${k}`, () => setSettings({ tags: { ...settings().tags, [k]: !settings().tags[k] } }), { silent: true, names: "etiket tag", on: looked.tags[k] })),
    own("tagsDraw", () => {
      const ids = e()?.selected() ?? [];
      if (!ids.length) return addLog(t("tagWriteNone"), "error");
      const height = looked.tagSize * canvas.current!.pixel();
      void tagJob<{ ids: number[] }>({ do: "write", show: looked.tags, ids, height, layer }).then(async (r) => (await refresh(), addLog(t("tagWritten", formatCount(r.ids.length)), "result")), (x) => addLog(typeof x === "string" ? x : errorText(x), "error"));
    }),
    own("thickPicked", () => setSettings({ thick: !settings().thick }), "", { on: looked.thick, silent: true }),
    own("cursor", () => {}, "imlec cursor crosshair", { on: tool === "cursor" }),
    ...CURSOR_SETS.map((k) => command([`cursorSet:${k.name}`, () => t(k.name)], () => setSettings(k.set), { silent: true, on: cursorSetOn(looked, k.set) })),
    ...looked.cursorSets.map((k) => command([`cursorSet:=${k.name}`, () => k.name], () => setSettings(k.set), { silent: true, on: cursorSetOn(looked, k.set) })),
    own("cursorEndless", () => toggleEndless(settings()), "", { on: looked.cursor >= 100, silent: true }),
  ];
  const extra = [
    ...pickedLayers, ...surfaceCommands, ...pointCommands, ...tagCommands, ...roadCommands, ...networkCommands, ...digCommands,
    command("editTransform", plain("editTransform"), { hint: t("editTransformHint"), names: "helmert" }),
    command("editStakeout", plain("editStakeout"), { hint: t("editStakeoutHint"), names: "stakeout" }),
    command("sectionCut", () => {}, { hint: t("sectionCutHint"), names: "kesit hatti section line" }),
    command("pan", () => canvas.current?.pan(), { names: "kaydir" }),
    own("solidSetup", () => {}, "3b ayar gorunum isik", { disabled: off || !in3d }), own("solidWindow", () => solidView.current?.window(), "3b ayri pencere", { disabled: off || !in3d }),
    ...VIEW_NAMES.map((v) => command(`solidView_${v}`, () => solidView.current?.view(v), { silent: true, disabled: off || !in3d })),
    ...quickCommands, ...layerCommands(layer), ...inCommand, ...optionCommands, ...pickCommands, ...snapCommands, ...gripCommands, ...narrowCommands,
    command(["commandHistory", () => t("commandLog")], () => setTall((v) => !v), { ...always, anywhere: true, silent: true }),
  ];
  const menus: Menu[] = [
    { title: t("menuFile"), items: [
      command("new", () => void openFile({ blank: true }), { anywhere: true, silent: true, hint: t("newTitle"), names: "new", disabled: !!working }),
      command("open", () => void openFile(), { anywhere: true, silent: true, hint: t("openTitle"), names: "open", disabled: !!working }),
      null,
      command("projectSave", () => void saveProject(), { anywhere: true, silent: true, hint: t("projectSaveTitle"), names: "kaydet save" }),
      command("projectSaveAs", () => void saveProject(true), { anywhere: true, silent: true, hint: t("projectSaveAsTitle"), }),
      command("packages", () => setDialog("packages"), { hint: t("packagesHint"), names: "sablon template standart paket dwt" }),
      { title: t("menuExport"), sub: [command("save", () => void saveFile(), { anywhere: true, silent: true, hint: t("saveTitle"), names: "saveas dwg dxf ncz landxml disa aktar" }), command("taskExport", () => setDialog("export"), { hint: t("exportHint"), names: "koordinat ozet export disa aktar csv xlsx kml geojson shapefile" })] },
      null,
      ...outputCommands,
      null,
      ...refCommands,
      command("compare", () => void compareNow(), { hint: t("compareHint"), on: tool === "compare", names: "revizyon karsilastir compare drawingcompare fark" }), own("compareTable", () => {}, "fark listesi", { disabled: off || !diff }),
      null,
      command("fileCheck", () => void checkDrawing(), { hint: t("fileCheckHint"), names: "audit recover kurtar bozuk denetle", disabled: !!working }),
      command("backups", () => setDialog("backups"), { hint: t("backupsHint"), names: "yedek backup otomatik kayit", disabled: !!working }),
      null,
      command("tabNext", () => stepTab(1), { hint: t("tabNextTitle"), names: "sekme tab", disabled: !!working || !parked.length }),
      command("tabPrevious", () => stepTab(-1), { silent: true, names: "sekme tab", disabled: !!working || !parked.length }),
      command("tabClose", () => void closeTab(tab), { names: "kapat close" }),
    ] },
    { title: t("menuEdit"), items: [
      command("editUndo", () => flows.step(-1) || e()?.act("undo"), { names: "undo", silent: true, disabled: off || !(edit.canUndo || flows.canUndo) }),
      command("editRedo", () => flows.step(1) || e()?.act("redo"), { names: "redo", silent: true, disabled: off || !(edit.canRedo || flows.canRedo) }),
      null,
      command("historyOpen", () => setDialog("history"), { silent: true, names: "history gecmis undo" }),
      command("journal", () => setDialog("journal"), { silent: true, hint: t("journalHint"), names: "gunluk log kim ne zaman" }),
      null,
      command("clipCopy", () => editPanel.current?.clip(false), { names: "copyclip pano" }),
      command("clipCut", () => editPanel.current?.clip(true), { names: "cutclip" }),
      draw("paste", "pasteclip"),
      null,
      draw("select", "sec select"),
      command("selectBack", () => editPanel.current?.selectBack(), { silent: true, names: "onceki secim" }),
      command("selectQuery", () => (setAsked(""), setDialog("query")), { silent: true, names: "qselect sorgu filtre" }),
      command("selectSimilar", () => similar(), { silent: true, names: "selectsimilar" }),
      command("similarChoose", () => (editPanel.current?.selected().length ? setDialog("similar") : addLog(t("editSelectFirst"), "error")), { silent: true, names: "selectsimilar olcut" }),
      ...(queryCommands.length ? [{ title: t("querySaved"), sub: queryCommands }] : []),
      ...(setCommands.length ? [{ title: t("sets"), sub: setCommands }] : []),
      { title: t("groups"), sub: groupCommands },
      { title: t("fence"), sub: fenceCommands },
      act("selectAll", "all", "hepsi", { silent: true }),
      act("editDelete", "delete", "erase delete"),
      null,
      { title: t("macros"), sub: macroCommands },
      command("search", () => setPalette(true), { ...always, anywhere: true, silent: true, names: "find command palette" }),
    ] },
    { title: t("menuView"), items: [
      zoomCommands[0],
      { title: t("groupZoom"), sub: zoomCommands.slice(1) },
      { title: t("views"), sub: viewCommands },
      { title: t("groupPanes"), sub: [...paneCommands, ...showCommands] },
      { title: t("groupVeil"), sub: veilCommands },
      { title: t("groupOrder"), sub: orderCommands },
      { title: t("groupMap"), sub: mapCommands },
      null,
      command("layers", () => ((layerView.current = ""), go("layers")), { hint: t("layersHint"), on: tool === "layers", names: "layer katman tabaka" }),
      { title: t("layerTools"), sub: [ofSelection, ...isolateCommands, ...setupCommands, ...standardCommands] },
      command("solid", openSolid, { hint: t("solidTitle"), on: in3d, names: "3b 3d solid uc boyut" }),
      null,
      ...modeCommands,
      { title: t("axis"), sub: axisCommands },
      null,
      { title: t("panels"), sub: panelCommands },
      { title: t("workspaces"), sub: workspaceCommands.filter((c) => c !== null) },
      command("settings", () => openSetting(null), { ...always, names: "settings options tercih tema dil" }),
      command("customize", () => setDialog("customize"), { ...always, names: "cui arayuz ozellestir serit menu" }),
      command("settingsExport", saveSettings, { ...always, names: "ayar profil disa aktar" }),
      command("settingsImport", () => settingsFile.current?.click(), { ...always, hint: t("settingsImportHint"), names: "ayar profil al" }),
    ] },
    { title: t("menuDraw"), items: [
      draw("segment", "line cizgi"), draw("line", "pline polyline coklu"), draw("polygon", "alan kapali"), draw("rect", "rectangle"), draw("regular", "polygon cokgen"), draw("circle", "circle"), draw("arc", "arc"), draw("spline", "spline egri"), draw("ellipse", "ellipse elips"), draw("cloud", "revcloud revizyon bulut"),
      null, draw("point", "point nokta"), draw("hatch", "hatch dolgu solid desen"),
      null, draw("xline", "xline yardimci sonsuz construction"), draw("ray", "ray isin yardimci"),
    ] },
    { title: t("menuNote"), items: noteCommands },
    { title: t("groupBlocks"), items: blockCommands },
    { title: t("menuChange"), items: [
      draw("move", "move tasi"), draw("copy", "copy"), draw("rotate", "rotate"), draw("scale", "scale"), draw("mirror", "mirror"), draw("stretch", "stretch esnet"), draw("align", "align hizala helmert"), draw("array", "array dizi"),
      null, draw("match", "matchprop ozellik esle"), draw("offset", "offset otele"), draw("parallel", "parallel paralel tasi kopyala"), draw("extend", "extend"), draw("trim", "trim buda"), draw("corner", "elemana kadar uzat kisalt kose"), draw("fillet", "fillet"), draw("chamfer", "chamfer pah"), draw("split", "break bol"), draw("break", "break kir"), draw("addVertex", "kose"), draw("pline", "pedit polyline duzenle kalinlik"),
      null, act("editExplode", "explode", "explode"), act("editJoin", "join", "join"), act("arrayBreak", "seriesBreak", "array dizi coz"),
      null, act("editLock", "lock", "lock kilitle"), act("editUnlock", "unlock", "unlock kilit ac"), command("cleanDrawing", () => setDialog("clean"), { hint: t("cleanHint"), names: "overkill audit temizlik cift nesne" }),
    ] },
    { title: t("menuCalc"), items: [draw("measure", "dist olc"), draw("area", "area"), draw("azimuth", "semt ters hesap"), draw("angle", "aci dimangular"), draw("around", "hizli olc measuregeom"), draw("identify", "id koordinat"), command("calculator", () => setCalc((v) => !v), { hint: t("calculatorHint"), on: calc, names: "hesap makinesi cal quickcalc" }), command("editList", () => editPanel.current?.list(), { hint: t("editListHint"), names: "list liste bilgi" }), null, ...tasks, null, command("roadMenu", openRoad, { hint: t("roadViewTitle"), on: tool === "road", names: "yol guzergah kirmizi kot brukner corridor alignment" }), command("utilityView", () => setTool("sewer"), { hint: t("utilityViewTitle"), on: tool === "sewer", names: "altyapi atiksu yagmur kanal baca boru sewer" }), panel("pit", "hafriyat iksa sev foundation"), panel("grading", "terasman platform tesviye")] },
    { title: t("menuModules"), items: [
      command("terrain", () => {}, { hint: t("terrainTitle"), names: "yol yuzey tin kubaj" }),
      panel("survey", "gnss poligon dengeleme"), ...surveyCommands, own("cadastre", plain("cadastre"), "kadastro parsel ada"), ...cadastreCommands, panel("utility", "boru kanal"), panel("junction", "donel"), own("junctionSetup", plain("junctionSetup"), "donel ada"), own("junctionTable", plain("junctionTable")), own("junctionDraw", plain("junctionDraw")), panel("plot", "pdf cikti yazdir plot"), { title: t("sheetList"), sub: [...sheetCommands, ...setSheets] },
      command("template", () => ((fromPlot.current = false), setTool("template")), { hint: t("templateTitle"), on: tool === "template", names: "sablon en kesit bant antet template" }),
      null,
      command("extensions", () => setDialog("extensions"), { ...always, hint: t("extHint"), names: "eklenti plugin appload netload lisp" }),
      ...extensionCommands,
    ] },
    { title: t("menuHelp"), items: [
      command("helpShortcuts", () => setDialog("keys"), { silent: true, disabled: false, names: "yardim help" }),
      command("faultFile", () => void showFaultFile().catch((x) => addLog(errorText(x), "error")), { ...always, hint: t("faultFileHint"), names: "hata gunluk error log crash" }),
      command("helpAbout", () => void about(), { disabled: false, names: "lisans surum" }),
    ] },
  ];
  // sık kullanılan görevler Hesap menüsünden gelir
  const settingCommands = Object.values(SETTING_GROUPS).flat().map((k) => command([`setting:${k}`, () => settingTitle(k)], () => openSetting(k), { ...always, silent: true, hint: t(`set_${k}Hint` as MessageKey), names: t(`set_${k}Names` as MessageKey) }));
  const commands = [...commandsOf(menus), ...extra];
  // “Yükselt, alçalt” yüzeyde de kazıda da vardır: yazınca açık modülünki çalışır
  const here = { points: "point", dig: "dig", road: "road" }[tool as string] ?? (MODULE_TABS.has(ribbonTab) ? ribbonTab : "");
  for (const c of commands) {
    const of = /^(point|surface|road|dig)(?=[A-Z]|$)/.exec(c.id)?.[1];
    if (of) c.far = of === here ? 0 : 2;
  }
  registry.current = [...commands, ...settingCommands];
  const byId = (id: string) => registry.current.find((c) => c.id === id)!;
  /** Menüdeki kısa adıyla aynı iş. */
  const as = (id: string, key: MessageKey) => ({ ...byId(id), title: t(key) });
  const view = { title: t("menuView"), sub: [as("zoomWindow", "menuZoom"), as("pan", "menuPan"), as("zoomAll", "menuZoomAll")] };
  /** Son komutun yinelenmesi: sağ tık menülerinin ilk satırı. */
  const again = (): Item[] => {
    const c = registry.current.find((c) => c.id === ran.current.last);
    return c && !c.disabled ? [{ ...c, on: undefined, title: t("menuRepeat", c.title.replace(/…$/, "")) }, null] : [];
  };
  /** Komut, tıklanan yer ilk tıklaması olarak başlar. */
  const runAt = (id: string, p: P2) => {
    startAt.current = p;
    try {
      byId(id).run();
    } finally {
      startAt.current = null;
    }
  };
  const listMenu = (at: { x: number; y: number }, title: string, ids: readonly string[], items: Item[] = []) => setMenu({ ...at, title, items: [...again(), ...items, ...(items.length ? [null] : []), ...ids.flatMap((id) => (id ? known(id) : [null]))] });
  /** Sağ tık: süren komut, tutamak, seçim ya da boş alan menüsü. */
  const openMenu = async (at: { x: number; y: number }, shift: boolean, quick: boolean) => {
    const e = editPanel.current;
    if (!drawing) return;
    // boştayken sağ tık, altındaki modül nesnesini de seçer
    if (beside && e && !quick && !shift && !e.busy() && !e.gathering() && !e.selected().length && cursor.current.at) {
      const p = cursor.current.at;
      const r = settings().pickBox * canvas.current!.pixel();
      // yüzeyin köşesi, kurulduğu noktanın tam altındadır
      const under = await editPick(p.x, p.y, r, visible).catch(() => null);
      // seçili yolun görünen somesi, baca ve boru, altındaki çizgiden öncedir
      const corner = ["pi", "node", "pipe", "junction"].includes(overlayer.current?.pick([p.x, p.y], r, true)?.kind ?? "");
      if (under === null || corner || (await editInfo([under])).kinds.Point) (await thingAt([p.x, p.y], r, true))?.();
    }
    if (!beside || !e) return;
    const once = SNAPS.map(([k]) => as(`snap:${k}`, `snap_${k}`));
    if (shift && e.wantsPoint()) return setMenu({ ...at, title: t("menuOnce"), items: once });
    if (settings().quickRight ? quick : e.gathering()) return e.finish();
    if (e.busy()) {
      const options = (promptNow.current?.options ?? []).filter((o) => o.id !== "undo").map((o): Command => ({ ...(known(`option:${o.id}`)[0] ?? byId("commandFinish")), id: `option:${o.id}`, title: o.label, icon: undefined, run: () => e.optionOf(o.id) }));
      return setMenu({ ...at, title: t("menuCommand"), items: [byId("commandFinish"), byId("commandBack"), ...options, ...(e.wantsPoint() ? [{ title: t("menuOnce"), sub: once }] : []), byId("commandCancel")] });
    }
    gripped.current = e.grip();
    if (gripped.current >= 0) return setMenu({ ...at, title: t("menuGrip"), items: gripCommands.filter((_, i) => { const k = e.gripKind(gripped.current); return k === "vertex" || (k === "mid" ? i !== 2 : !i); }) });
    const ids = e.selected();
    /** Kullanıcının ekledikleri ve gizledikleri. */
    const mine = (kind: MenuKind, items: Item[]): Item[] => {
      const { add, hide } = custom().menus[kind];
      const added = add.flatMap(known);
      return [...items.filter((c) => !c || "sub" in c || !hide.includes(c.id)).filter((c, i, l) => c || (i > 0 && l[i - 1])), ...(added.length ? [null, ...added] : [])];
    };
    // etiketin üstünde etiketin menüsü
    const p = cursor.current.at;
    const tag = !ids.length && p && tags.find((g) => Math.hypot(g[2] - p.x, g[3] - p.y) <= 2 * settings().tagSize * canvas.current!.pixel());
    if (tag) return listMenu(at, t(`tag_${tag[1]}`), ["tags", "tagsDraw"], [{ ...byId("tags"), title: t("menuTagOff", t(`tag_${tag[1]}`)), run: () => setSettings({ tags: { ...settings().tags, [tag[1]]: false } }) }]);
    /** Modül sekmelerinin bütün komutları; tıklanan yer ilk tıklama olur. */
    const placed = (id: string, key?: MessageKey): Command[] => known(id).map((c) => ({ ...c, ...(key ? { title: t(key) } : {}), run: () => (p ? runAt(id, [p.x, p.y]) : c.run()) }));
    const modules: Item[] = [null, ...TABS.filter((k) => MODULE_TABS.has(k.id)).map((k) => ({ title: t(k.title), sub: tabCommands(k).flatMap(known) }))];
    if (!ids.length) {
      const own = thingNow.current;
      if (own) {
        const list = (m: readonly string[], first: readonly string[] = []): Item[] => m.flatMap((id): Item[] => (id ? (first.includes(id) ? placed(id) : known(id)) : [null]));
        const props: Command = { ...byId("panel:side"), title: t(own.kind === "surface" ? "menuSurfaceProps" : "properties"), on: undefined, run: () => setLayout({ ...layout, hidden: layout.hidden.filter((q) => q !== "side") }) };
        const items = own.kind === "surface"
          ? [as("surfacePoints", "c_surfacePoints"), ...placed("surfaceSetZ"), ...placed("surfacePointRemove"), null, ...placed("surfaceFlip"), ...placed("surfaceTriangleRemove"), null, as("surfaceContours", "menuInterval"), as("taskVolume", "menuVolume"), byId("sectionCut"), { title: t("menuMore"), sub: MENUS.surface.flatMap((id) => (id ? known(id) : [])) }]
          : own.kind === "dig" ? list(MENUS.digArea, ["digCorners", "digEdge", "digRamp"]) : own.kind === "node" || own.kind === "pipe" ? list(MENUS[own.kind]) : list(MENUS[own.kind]);
        return setMenu({ ...at, title: t(own.kind === "surface" ? "surfaceTab" : own.kind === "dig" ? "menuDigArea" : own.kind === "pi" ? "menuPi" : own.kind === "pvi" ? "menuPvi" : own.kind === "node" ? "utilNode" : own.kind === "pipe" ? "utilPipe" : own.kind === "junction" ? "junction" : "roadMenu"), items: [...again(), ...items, null, props] });
      }
    }
    if (!ids.length) return setMenu({ ...at, title: t("menuEmpty"), items: mine("empty", [
      ...ran.current.recent.flatMap((id) => registry.current.find((c) => c.id === id) ?? []), ...(ran.current.recent.length ? [null] : []),
      as("editPaste", "menuPaste"), byId("selectAll"), as("selectQuery", "menuQuery"), ...(queryCommands.length ? [{ title: t("querySaved"), sub: queryCommands }] : []), ...modules, null, view, byId("settings"),
    ]) });
    const { uses } = ran.current;
    const fit = ["editMove", "editCopy", "editRotate", "editOffset", "editMirror", "editScale", "editStretch", "editArray", "editHatch", "editExplode", "editJoin", "editList", "editLabelLengths", "editLabelArea"].map((id) => (id === "editCopy" ? as(id, "menuCopyTo") : byId(id === "editLabelArea" ? "quickArea" : id)));
    // eşitlikte yukarıdaki sıra kalır
    const often = [...fit].sort((a, b) => (uses[b.id] ?? 0) - (uses[a.id] ?? 0));
    setMenu({ ...at, title: t("menuSelection"), items: mine("selection", [
      ...often.slice(0, 6), { title: t("menuMore"), sub: often.slice(6) }, ...modules, null,
      as("clipCopy", "menuCopy"), byId("clipCut"), byId("editDelete"), null,
      byId("selectSimilar"), ...(queryCommands.length ? [{ title: t("querySaved"), sub: queryCommands }] : []), { title: t("menuNarrow"), sub: Object.keys(e.kinds()).map((k) => as(`narrow:${k}`, `kind_${k}` as MessageKey)) },
      as("veilOnly", "menuIsolate"), as("veilHide", "menuHide"), { title: t("groupOrder"), sub: orderCommands },
      { ...byId("panel:side"), title: t("properties"), on: undefined, run: () => layout.hidden.includes("side") && setLayout({ ...layout, hidden: layout.hidden.filter((q) => q !== "side") }) },
    ]) });
  };
  /** Planda tıklama: fareyi bekleyen kutunundur; beklemiyorsa nesne seçer. */
  const planClick = (p: { x: number; y: number }, keys: { shift: boolean; ctrl: boolean }, turn: number) => {
    const e = editPanel.current;
    if (!beside || !e) return;
    // açık kesit penceresi tıklanan yerin kesitini gösterir
    terrainPanel.current?.click(p);
    e.click(p, keys, turn);
  };
  /** Basılan tuşun komutu. */
  hotKey.current = (ev) => {
    const k = chord(ev);
    const field = ev.target instanceof HTMLElement && /^(INPUT|TEXTAREA|SELECT)$/.test(ev.target.tagName) && (ev.target as HTMLInputElement).type !== "checkbox" && !(ev.target === commandInput.current && !commandInput.current.value);
    // yazı alanının kendi tuşları
    if (!k || (field && (!/^(F\d+|Ctrl\+.+)$/.test(k) || /^Ctrl\+(Shift\+)?[ZYACXV]$/.test(k)))) return false;
    if (LATER_KEYS[k]) return addLog(t("commandLater", k, String(LATER_KEYS[k])), "error"), true;
    // paftada geri alma paftanındır
    if (tool === "sheet" && /^Ctrl\+(Shift\+Z|[ZY])$/.test(k)) return (k === "Ctrl+Z" ? sheetPanel.current?.undo() : sheetPanel.current?.redo()), true;
    const c = registry.current.find((c) => c.keys?.split(" ").includes(k));
    if (!c) return false;
    if (space && !c.anywhere) return false;
    // çizim işleri, sağdaki başka panel açıkken o panelin kendi tuşlarına karışmaz
    if (!beside && !(["refs", "points", "tags", "cursor", "dig"].includes(tool ?? "") && /^edit(Undo|Redo)$/.test(c.id)) && /^(edit|clip|select)/.test(c.id)) return false;
    c.run();
    return true;
  };
  const known = (id: string): Command[] => registry.current.filter((c) => c.id === id);
  /** `ribbonTabs.ts`'teki satırlar kayıttan çözülür; boş öbek ve art arda ayırıcı kalmaz. */
  const several = (ids: readonly string[]): Command[] => ids.flatMap((id) => (id.endsWith("*") ? registry.current.filter((c) => c.id.startsWith(id.slice(0, -1))) : known(id)));
  const entries = (list: readonly Entry[]): Item[] => {
    const all = list.flatMap((v): Item[] => {
      if (!v) return [null];
      if (typeof v === "string") return several([v]);
      const sub = several(v.sub);
      return sub.length ? [{ title: t(v.title), sub }] : [];
    });
    return all.filter((c, i) => c || (i > 0 && all[i - 1] && i < all.length - 1));
  };
  /** Süren çizim aracının komutu; düğmesi seçili durur. */
  const underway = flows.running ? flows.running : beside ? `edit${drawTool[0].toUpperCase()}${drawTool.slice(1)}` : "";
  const ribbonItem = (v: string | SpecItem): RibbonItem[] => {
    const i: SpecItem = typeof v === "string" ? { id: v } : v;
    const c = i.id ? known(i.id)[0] : undefined;
    // 3B bakışları görünüm açılınca kayda girer; boş menü açan düğme durmaz
    if ((i.id && !c) || (!i.id && !i.later && !entries(i.more ?? []).length)) return [];
    // listesi kendisiyle başlayan düğme yollar arasında seçim yapar: son kullanılan yol yüzünde durur
    const chooses = !!i.id && i.more?.[0] === i.id;
    const put = (id: string) => setWays((w) => {
      const next = { ...w, [i.id!]: id };
      store("sonYol", next);
      return next;
    });
    const track = (c: Command): Command => ({ ...c, run: () => (/Clear$/.test(c.id) || put(c.id), c.run()) });
    const more = entries(i.more ?? []).map((m): Item => (!chooses || !m ? m : "sub" in m ? { ...m, sub: m.sub.map(track) } : track(m)));
    const last = chooses && ways[i.id!] !== i.id ? commandsOf([{ title: "", items: entries(i.more!) }]).find((m) => m.id === ways[i.id!]) : undefined;
    const face = last ?? c;
    return [{ id: i.id ?? "", label: i.label && !last ? t(i.label) : face?.label ?? (face?.title ?? "").replace(/…$/, ""), icon: (last ? undefined : i.icon) ?? face?.icon, big: i.big, bare: i.bare, later: i.later, more, command: face && { ...face, on: face.on ?? (face.id === underway || undefined) } }];
  };
  const shape = (k: TabSpec): RibbonTab => ({ id: k.id, title: t(k.title), module: MODULE_TABS.has(k.id), groups: k.groups.map((g) => ({ title: t(g.title), items: g.items.flatMap(ribbonItem), rest: entries(g.rest ?? []), boxes: g.boxes, icons: g.icons })).filter((g) => g.items.length) });
  const ready: RibbonTab[] = TABS.map(shape);
  // kullanıcının düzenlediği şerit: komut kimlikleri kayıttan çözülür, hazır sekmedeki düğme menüsüyle birlikte gelir
  const drawn = (k: (typeof ownParts.tabs)[number]) => k.groups.map((g) => {
    const base = ready.find((o) => o.id === k.id)?.groups;
    return { title: g.title, rest: base?.find((o) => o.title === g.title)?.rest ?? [], items: g.items.flatMap((id) => base?.flatMap((o) => o.items).find((i) => i.id === id) ?? ribbonItem(id)) };
  });
  const tabs: RibbonTab[] = ordered([
    ...ready.map((k) => {
      const own = k.id !== "home" && ownParts.tabs.find((o) => o.id === k.id);
      return own ? { ...k, groups: drawn(own) } : k;
    }),
    ...ownParts.tabs.filter((k) => !ready.some((o) => o.id === k.id)).map((k) => ({ id: k.id, title: k.title, groups: drawn(k) })),
  ], ownParts.order).filter((k) => k.id === "home" || !ownParts.hidden.includes(k.id));
  const findObject = async (o: FoundObject) => {
    const id = o.point ? o.id : ((await editAround(o.x, o.y).catch(() => null)) ?? o.id);
    if (!beside) setTool("edit");
    editPanel.current?.choose("select");
    editPanel.current?.select([id]);
    await zoomTo([id]);
  };
  /** Komut satırına yazılan: süren çizime değer ya da bir işin adı. */
  const runCommand = (text: string) => {
    const e = editPanel.current;
    if (!text) return beside ? e?.enter("") : repeat();
    if (drawing && beside) {
      if (e?.option(text)) return;
      if (e?.wantsText()) return e.enter(text);
      const once = e?.wantsPoint() && SNAPS.find(([, words]) => (words as readonly string[]).includes(searchKey(text)));
      if (once) return e!.once(once[0]);
    }
    // Z, sonra E: bütün çizim
    if (/^e$/i.test(text) && canvas.current?.zooming()) return canvas.current.still(), byId("zoomAll").run();
    const c = named(registry.current, text);
    // adı rakamla başlayan işler de vardır: "3B görünüm"
    if ((/^[@<\d+\-.,(]/.test(text) && !(c && /\p{L}/u.test(text))) || (e?.wantsPoint() && (!c || /^(wgs|ileri|geri|forward|fwd|back)[\s\d]/i.test(text)) && parseAddress(text) && !LATER[text.toLowerCase()])) {
      addLog(`› ${text}`, undefined, { input: text });
      return drawing ? beside ? e?.enter(text) : undefined : addLog(t("commandClosed"), "error");
    }
    if (c && !c.disabled) {
      addLog(`› ${c.title}`, undefined, { command: c.id });
      ran.current.typed = true;
      c.run();
      ran.current.typed = false;
      return;
    }
    if (!drawing) return addLog(t("commandClosed"), "error");
    // "P12 P47": iki nokta arasında semt ve mesafe
    if (!c && /^\S+\s+\S*\d\S*$/.test(text)) {
      const plain = () => addLog(t("commandUnknown", text), "error");
      return void e?.inverse(text).then((ok) => ok || plain(), plain);
    }
    const later = LATER[text.toLowerCase()];
    if (e?.busy()) setFault((n) => n + 1);
    if (c) return addLog(t("commandDisabled", c.title), "error");
    if (later) return addLog(t("commandLater", text.toUpperCase(), String(later)), "error");
    const close = suggest(registry.current, text, ran.current.uses).list[0];
    addLog(`${t("commandUnknown", text)}${close ? ` ${t("commandMaybe", close.title)}` : ""}`, "error");
  };
  const repeat = () => {
    const { last, playing } = ran.current;
    if (!playing && last) registry.current.find((c) => c.id === last)?.run();
  };

  const segments = drawing ? (drawing.segments.length + (edit.additions?.segments.length ?? 0) - 4 * edit.hidden.segments.reduce((n, r) => n + r[1], 0)) / 4 : 0;
  const settled = useMemo(() => (work ? (JSON.parse(work) as TerrainSettings) : null), [work]);
  const layerNames = useMemo(() => layers.map((l) => (l.gone ? "" : l.name)), [layers]);
  const groupNames = useMemo(() => edit.sets.map((q) => q.name), [edit.sets]);
  const summary = thing ? (
    <ThingView thing={thing} work={settled} modules={modules} report={solution} found={outcome} layers={layerNames} groups={groupNames} onRun={(id) => byId(id).run()} onWindow={windowOf} onThing={setThing}
      apply={(title, f) => void flows.apply(title, f).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"))} />
  ) : (
    <>
      <Idle key={edit.revision} layers={listed} layer={layer} look={current} onLayer={setLayer} onLook={(v) => setCurrent({ ...current, ...v })} facts={[
        [t("propUnit"), unitName("length")], [t("propCrs"), systems.find((c) => c[0] === epsg)?.[1] ?? `EPSG:${epsg}`], [t("propScale"), `1:${formatCount(tables.scale ?? 1000)}`],
        [t("propFile"), fileName(path)], [t("layers"), formatCount(layers.length)], [t("propObjects"), formatCount(objects)], [t("propSegments"), formatCount(segments)], [t("propRenderer"), renderer],
      ]} />
      <p className="hint">{t("editSelectHint")}</p>
    </>
  );
  const close = () => (setBeneath(false), setTool(""));
  const exchanging = { path: project || path, epsg, visible, selection: chosenIds(), shifts: modules.shifts ?? [], onMessage: setMessage, onClose: () => setDialog("") };
  /** arazi çalışmasının sınırı ve karşılaştırması: kübajın başlangıç değerleri */
  const limits = useMemo(() => {
    const w = work ? (JSON.parse(work) as TerrainSettings) : null;
    return { boundary: w?.boundary ?? [], compared: !!w && w.reference.kind !== "none" };
  }, [work]);

  /** şimdi gösterecek bir şeyi olan paneller */
  const dockings = useMemo(() => [["", setDock], ["points", setPointDock], ["dig", setDigDock], ["utility", setProfileDock]] as const, []);
  const present = new Set<PanelId>(["command", ...(drawing ? (["explorer", "layers", "side"] as PanelId[]) : [])]);
  const layoutNow = useRef(layout);
  layoutNow.current = layout;
  const docking = { layout, present, onLayout: setLayout };
  const showPanel = (id: PanelId, on: boolean) => setLayout({ ...layoutNow.current, hidden: [...layoutNow.current.hidden.filter((q) => q !== id), ...(on ? [] : [id])] });
  /** Paletin iğnesi (kenarda ya da çizimin üstünde pencere) ve kapatması. */
  const pinButtons = (id: PanelId) => {
    const pinned = !layout.floats.includes(id);
    return (
      <>
        <button className="ib" aria-label={t(pinned ? "panelUnpin" : "panelPin")} title={t(pinned ? "panelUnpin" : "panelPin")} aria-pressed={pinned} onClick={() => setLayout(moved(layoutNow.current, id, pinned ? { float: null } : { side: "left" }))}><Icon name="pin" /></button>
        <button className="ib" aria-label={t("panelHide", panelTitle(id))} title={t("panelHide", panelTitle(id))} onClick={() => showPanel(id, false)}><Icon name="kapat" /></button>
      </>
    );
  };
  // ayarı palette duran araç, kapalı Özellikler'i çizimin üstüne getirir
  const forced = !!drawing && !sheetOpen && beside && layout.hidden.includes("side") && PANEL_TOOLS.has(drawTool);
  /** Ağaç satırının sağ tık menüsü; ilk satır son komutun yinelenmesidir. */
  const leafMenu = (kind: LeafKind, id: number, at: { x: number; y: number }) => {
    const ids: Record<LeafKind, string[]> = {
      surface: ["surfaceNew", "surfaceAdd", "surfaceRepair", "surfaceCheck", "surfaceStyle", "taskVolume", "surfaceSave", "surfaceDelete"], road: ["roadNew", "roadDraw", "roadSection", "roadSlopes", "roadCheck", "roadVolume", "roadSave", "roadDelete"], dig: ["dig", "digStages", "digCheck", "digTable", "digSave"],
      points: ["points", "pointTable", "pointCheck", "pointGroup", "taskImport", "taskExport"], group: ["pointGroup", "points"], section: ["sectionCut", "solid"], sheet: ["sheetRename", "sheetCopy", "sheetLeft", "sheetRight", "sheetRemove", "print"],
    };
    if (kind === "sheet" && id >= 0) openSheet(id);
    after(() => setMenu({ ...at, title: t("explorer"), items: [...again(), ...ids[kind].flatMap(known)] }));
  };
  const notice = message && (
    <div className={`message ${message.kind}`} role={message.kind === "error" ? "alert" : "status"}>
      <div><strong>{message.title}</strong><p>{message.text}</p></div>
      <button onClick={() => setMessage(null)}>{t("dismiss")}</button>
    </div>
  );
  // kısa adı: kutunun başlığı komutun adıdır
  const jobTitle = shownJob === "ext" ? (extAt?.title ?? "") : shownJob && shownJob !== "result" ? (registry.current.find((c) => c.id === shownJob)?.title ?? "").replace(/…$/, "") : (shownResult?.title ?? "");
  const shared = useMemo(() => ({ parts: new Set(JOBS[shownJob]?.parts.map((p) => `${JOBS[shownJob].tool}/${p}`) ?? []), confirm: confirmJob, show: showFrom, kept: keptJob }), [shownJob]);
  const calculation = { path: project || path, revision: `${solved}/${edit.revision}`, onClose: close, onDrawn: refresh, onMessage: setMessage, onTerrain: openTerrain };

  return (
    <>
      <JobProvider value={shared}>
      <Header search={byId("search")} fixed={QUICK.flatMap(known)} quick={ownParts.quick.flatMap(known)} title={working || title} />
      <Guard part="ribbon"><Ribbon tabs={tabs} tab={ribbonTab} onTab={setRibbonTab} file={[...menus[0].items, ...entries(FILE_MORE)]} disabled={off} layers={listed} layer={layer} onLayer={setLayer} onChangeLayer={(name, color) => editPanel.current?.addLayer(name, color)}
        look={selected.count ? look : current} onLook={(v) => (selected.count ? editPanel.current?.prop(v) : setCurrent({ ...current, ...v }))} linetypes={linetypes} /></Guard>
      <Tips find={(id) => registry.current.find((c) => c.id === id)} />
      <div className="files" role="toolbar" aria-label={t("fileTabs")}>
        {order.map((id) => {
          const p = parked.find((p) => p.id === id);
          const close = <button className="shut" aria-label={t("tabClose")} title={t("tabClose")} onClick={() => void closeTab(id)} />;
          if (p) return (
            <div key={id} className="parked">
              <button title={p.path || p.project} onClick={() => void goTab(id)}>{p.title}{p.dirty && <span role="img" aria-label={t("tabUnsaved")}>●</span>}</button>
              {close}
            </div>
          );
          return id === tab && (
            <div key={id} className="file" title={path}>
              {dirty && !working && <span className="dirty" role="img" aria-label={t("projectUnsaved")} title={t("projectUnsaved")}>• </span>}
              {(working || title) && <Icon name="pafta" />}
              <span className="name">{working || title}</span>
              {drawing && !working && close}
            </div>
          );
        })}
        {drawing && !working && <button className="filenew" aria-label={t("fileNew")} title={t("fileNew")} data-command="new" onClick={() => byId("new").run()}>+</button>}
      </div>
      <div className="work" ref={main}>
      <main data-steps={flows.at}>
        <Dock side="left" {...docking} />
        {drawing && <Panel id="explorer"><Explorer name={fileName(project || path).replace(/\.[^.]*$/, "")} points={points} pointTotal={points.reduce((n, p) => n + p[1], 0)} onPoints={() => byId("pointTable").run()} sets={edit.sets} onSet={(name) => (setTool("edit"), void editMembers(name).then(found, () => {}))} terrain={brief}
          focus={ribbonTab === "road" ? { kind: "road", id: brief.roadId } : ribbonTab === "surface" ? { kind: "surface", id: brief.surfaceId } : null} onSurface={(id, part) => {
            setSurfaceOn(true);
            pickGround({ kind: "surface", id });
            if (part === "edits") after(() => byId("surfaceEdits").run());
          }} onRoad={(id) => pickGround({ kind: "road", id })} digs={modules.dig ? modules.dig.stages.map((q, i) => `${i + 1}. ${q.name}`) : []} onDig={(stage) => (thingNow.current = { kind: "dig", stage, at: 0 }, setThing(thingNow.current))} onMenu={leafMenu} section={!!sectionLine} onSection={() => byId("sectionCut").run()}
          epsg={epsg} tasks={tasks} search={byId("search")} onTerrain={openTerrain} sheets={sheets.map((_, i) => nameOf(sheets, i))} onSheet={openSheet} onClose={() => showPanel("explorer", false)}
          modules={(["volume", "pit", "grading", "survey", "cadastre", "utility", "junction"] as const).filter((k) => modules[k]).map((k) => command([`open:${k}`, () => t(k)], () => setTool(k)))} place={{ lat, lon, geoid }} /></Panel>}
        {drawing && <Panel id="layers"><LayerPanel layers={layers} visible={visible} onVisible={setVisible} odd={odd} layer={layer} onLayer={setLayer} onLock={(name, locked) => void runEdit({ cmd: "layer", name, locked }).catch((e) => addLog(errorText(e), "error"))} onNewLayer={(name) => editPanel.current?.addLayer(name, 0xffffff)}
          onLayers={() => ((layerView.current = ""), setTool("layers"))}>{pinButtons("layers")}</LayerPanel></Panel>}
        <div className="center">
        {drawing && (measured || calc) && <div className="floats">
          {measured && <MeasureBox value={measured} onClose={() => setMeasured(null)} />}
          {calc && <Calculator picked={picked} onPick={(what) => {
            calcWant.current = what;
            if (!beside) setTool("edit");
            editPanel.current?.choose(what === "distance" ? "azimuth" : "identify");
          }} onSend={runCommand} onClose={() => (setCalc(false), void (calcWant.current = null))} />}
        </div>}
        <div className="stage" ref={setStage}>
          <Guard part="canvas" className="whole"><Canvas ref={canvas} kept={lastViews} drawing={drawing} start={views} opened={opened} additions={edit.additions} hidden={edit.hidden} selecting={beside} overlay={diffOn ? diff.drawing : (terrain || work) && surfaceOn ? overlay : null} overlayLayers={diffOn ? diffLayers : null} panes={panesShown} active={active} onActive={setActive} locked={locked} grid={modes.grid || modes.mesh} outdated={outdated} northTurn={northTurn} map={map} references={refs.shown} convert={convert} detail={detail} onView={onView} tags={tags} onCursor={showCursor} onRenderer={setRenderer}
            onDouble={(p) => editPanel.current?.double(p, (kind) => {
              const own = known(custom().double[kind] ?? "")[0];
              own?.run();
              return !!own;
            })} onClick={(p, keys, turn) => void planClick(p, keys, turn)} onWindow={(path, done, keys, turn) => editPanel.current?.window(path, done, keys, turn)} onMenu={openMenu} /></Guard>
          {surfaceOn && !!work && !!brief.volume && !sheetOpen && !in3d && <EarthKey />}
          {outdated && <p className="outdated" role="status"><Icon name="saat" />{t("terrainOutdated")}</p>}
          <div ref={setBar} className="quickplace" />
          {edit.opened && (
            <div className="quick blockbar" role="toolbar" aria-label={t("blockOpened", edit.opened)}>
              <strong>{t("blockOpened", edit.opened)}</strong>
              <button data-command="blockClose" onClick={() => byId("blockClose").run()}>{t("blockClose")}</button>
              <button data-command="blockDiscard" onClick={() => byId("blockDiscard").run()}>{t("dialogCancel")}</button>
            </div>
          )}
          {glimpse && <Glimpse drawing={glimpse} />}
          {!drawing && !working && (
            <StartScreen tab={tab} onOpen={() => void openFile()} onPath={(path) => void openFile({ path })} onNew={(pack) => void openFile({ blank: true, pack })} onRecover={(copy) => void openFile({ copy })} onMessage={setMessage}
              onSample={(name) => void sampleOpen(name).then((path) => openFile({ path }), (e) => setMessage({ kind: "error", title: t("startSamples"), text: errorText(e) }))} />
          )}
          {drawing && path && !drawing.view && !edit.additions?.view && <p className="notice">{t("emptyDrawing")}</p>}
          {!space && notice}
          {!space && watch.changes.length > 0 && (
            <div className="watch" role="status" aria-label={t("watchTitle")}>
              <strong>{t("watchTitle")}</strong>
              <button className="shut" aria-label={t("dismiss")} title={t("dismiss")} onClick={watch.dismiss}><Icon name="kapat" /></button>
              <ul>{watch.changes.map((c) => {
                const w = watched.find((o) => o.key === c.key)!;
                return <li key={c.key} data-key={c.key}><span>{w.title}: {w.text(c.from)} → <b>{w.text(c.to)}</b></span><button aria-label={t("watchBackOf", w.title)} onClick={() => watch.back(c)}>{t("watchBack")}</button></li>;
              })}</ul>
            </div>
          )}
        </div>
        <Panel id="command"><Guard part="command"><CommandLine log={log} input={commandInput} measure={measure} prompt={prompt} fault={fault} tall={tall} commands={registry.current} uses={() => ran.current.uses} onSubmit={runCommand} onOption={(l) => editPanel.current?.option(l)} onAgain={(a) => ("input" in a ? runCommand(a.input) : registry.current.find((c) => c.id === a.command)?.run())} /></Guard></Panel>
        </div>
        {forced && <div className="peek" data-panel="side"><Slot id="side" hidden={false} /></div>}
        {layout.windows.filter((p) => present.has(p)).map((p) => <DockWindow key={p} id={p} onClose={() => setLayout({ ...layoutNow.current, windows: layoutNow.current.windows.filter((q) => q !== p) })} />)}
        <Floats {...docking} area={() => stage} />
        {drawing && <Overlay key={`o${opened}`} ref={overlayer} canvas={canvas} work={settled} modules={modules} road={() => terrainPanel.current?.road() ?? null} curves={solution?.road?.curves ?? NO_CURVES} thing={thing} revision={`${solved}/${edit.revision}`} ground={!!brief.ground} busy={tool} found={outcome} onFound={setOutcome} />}
        <JobWindow busy={closing} id={shownJob} title={jobTitle} away={asking} idle={() => !editPanel.current?.busy() && !editPanel.current?.gathering() && !editPanel.current?.selected().length} docks={dockings} onOk={() => void closeJob(true)} onClose={() => void closeJob()} />
        <DockDrag layout={layout} onLayout={setLayout} area={() => main.current!.getBoundingClientRect()} />
        {/* kapanınca ayarlar korunur; yeni çizimde sıfırlanır */}
        {drawing && <JobPanel id="terrain"><TerrainPanel key={opened} ref={terrainPanel} open={terrain} onRun={(id) => byId(id).run()} onHeight={showHeight} onBrief={setBrief} onVertical={(at) => listMenu(at, t("menuPvi"), MENUS.pvi)} onSection={setSectionLine} onSpot={(p) => solidView.current?.spot(p)}
          revision={edit.revision} frozen={frozen} canvas={canvas} dock={dock} onOverlay={setOverlay} onUpdate={() => setSolved((n) => n + 1)} onOutdated={setOutdated} onMessage={setMessage} roadView={tool === "road"} onRoadView={(on) => setTool(on ? "road" : "")} onDrawn={refresh} file={project || path}
          onSheets={() => byId("roadSheets").run()} initial={initial} onWork={setWork} /></JobPanel>}
        {drawing && <Panel id="side"><div className="ph"><h2>{t("properties")}</h2>{pinButtons("side")}</div><div className="sheetside" ref={setSheetSide} hidden={!sheetOpen} /><Guard part="properties"><EditPanel key={-opened} ref={editPanel} open={beside} covered={sheetOpen} canvas={canvas} layers={listed} fields={modules.dataFields} onFields={changeModule("dataFields")} linetypeScale={edit.linetypeScale} visible={visible} modes={modes} onModes={setMode} angles={angles} epsg={epsg} fence={fence} onFence={setFence} areas={areas} groups={edit.groups} layer={layer} current={current} onLayer={setLayer} onTool={setDrawTool} onLog={addLog}
          bar={bar} measure={measure} commandInput={commandInput} surface={brief.ground} summary={summary} tables={tables} broken={edit.notes[1]} run={runEdit} revision={edit.revision} onPrompt={(p) => ((promptNow.current = p), setPrompt(p))} onFault={() => setFault((n) => n + 1)} onRepeat={() => repeat()} onStep={(s) => void (ran.current.steps && !ran.current.playing && ran.current.steps.push(s))}
          onOnly={(names) => setPane(names ? { faded: layers.map((l) => !names.includes(l.name)) } : { faded: undefined })}
          onBoundary={(p) => {
            terrainPanel.current?.boundary(p);
          }}
          onSplitArea={(name, at) => {
            changeModule("cadastre")({ ...CADASTRE_DEFAULTS, ...modules.cadastre, parcels: name });
            startAt.current = at;
            byId("parcelSplit").run();
          }}
          onEmpty={thingAt} onHandle={handleAt} onProperties={() => layout.hidden.includes("side") && setLayout({ ...layout, hidden: layout.hidden.filter((q) => q !== "side") })} onNothing={() => ((thingNow.current = null), setThing(null))} onSelected={(kind, count, info) => {
            if (count || !flows.running) setThing(null);
            setLook(info && { color: info.color, linetype: info.linetype, lineweight: info.lineweight });
            setSelected((s) => (s.kind === kind && s.count === count ? s : { kind, count }));
            setPicks((n) => n + 1);
          }}
          onMeasured={(m) => {
            const want = calcWant.current;
            if (!want || !m) return setMeasured(m);
            const v = want === "distance" ? m.flat : m.at?.[want === "x" ? 0 : 1];
            if (v === undefined) return;
            calcWant.current = null;
            setPicked((p) => ({ value: String(Number(v.toFixed(6))), count: (p?.count ?? 0) + 1 }));
            editPanel.current?.choose("select");
          }}
          onStakeout={() => setDialog("stakeout")} /></Guard></Panel>}
        {drawing && <JobPanel id="tool"><PlotPanel key={`p${opened}`} canvas={canvas} path={project || path} system={systems.find((c) => c[0] === epsg)?.[1] ?? ""} visible={visible} layers={layers} settings={modules.plot}
          onChange={changeModule("plot")} revision={edit.revision} results={overlay} onMessage={setMessage} map={map} convert={convert} utility={modules.utility} onTemplate={openTemplate} /></JobPanel>}
        {drawing && <JobPanel id="tool"><RefsPanel key={`r${opened}`} ref={refsPanel} canvas={canvas} epsg={epsg} systems={systems} list={modules.references ?? NO_REFS} onChange={changeModule("references")}
          rows={refs.rows} changed={refs.changed} onReload={refs.reload} onMessage={setMessage} onBound={async (hidden) => {
            const s = await change({ cmd: "state" });
            await showEdit(s, opened);
            if (hidden.length) setPanes((all) => all.map((p) => ({ ...p, visible: s.layers.map((l, i) => (p.visible[i] ?? l.visible) && !hidden.includes(l.name)) })));
          }} /></JobPanel>}
        {drawing && sheets[sheetAt] && <JobPanel id="tool"><SheetPanel key={`h${opened}`} ref={sheetPanel} open={sheetOpen} side={sheetSide} onRun={(id) => byId(id).run()} onStep={(by) => byId(by < 0 ? "editUndo" : "editRedo").run()} stage={stage} canvas={canvas} list={sheets} index={sheetAt} onIndex={setSheetAt} onList={changeModule("sheets")} setups={modules.setups ?? NO_SETUPS} onSetups={changeModule("setups")}
          settings={modules.plot ?? PLOT_DEFAULTS} onSettings={changeModule("plot")} words={words} epsg={epsg} shifts={shifts} layers={layers} extent={extent} revision={`${solved}/${edit.revision}/${JSON.stringify(modules.references ?? 0)}/${refs.rows.map((r) => r.state).join()}`} onMessage={setMessage} /></JobPanel>}
        {drawing && tool === "template" && <TemplateView key={`t${opened}`} revision={`${solved}/${edit.revision}`} system={systems.find((c) => c[0] === epsg)?.[1] ?? ""} plot={modules.plot} utility={modules.utility}
          onPlot={changeModule("plot")} onClose={() => (setTool(""), fromPlot.current && byId("roadSheets").run())} onMessage={setMessage} />}
        {drawing && tool === "survey" && <JobPanel id="tool"><SurveyPanel key={`s${opened}`} canvas={canvas} path={project || path} epsg={epsg} visible={visible} settings={modules.survey} onChange={changeModule("survey")} onDrawn={refresh} onMessage={setMessage} /></JobPanel>}
        {drawing && tool === "cadastre" && <JobPanel id="tool"><CadastrePanel key={`c${opened}`} layers={listed} settings={modules.cadastre} onChange={changeModule("cadastre")} /></JobPanel>}
        {drawing && tool === "utility" && <JobPanel id="tool"><UtilityPanel key={`u${opened}`} dock={profileDock} layers={listed} revision={edit.revision} results={overlay} thing={thing?.kind === "node" || thing?.kind === "pipe" ? thing : null} settings={modules.utility} onChange={changeModule("utility")} /></JobPanel>}
        {drawing && tool === "sewer" && <UtilityView key={`n${opened}`} {...calculation} layers={listed} settings={modules.utility} onChange={changeModule("utility")} plot={modules.plot} system={systems.find((c) => c[0] === epsg)?.[1] ?? ""} onPanel={() => byId("utility").run()} />}
        {drawing && tool === "tags" && <JobPanel id="tool"><TagsPanel weights={!!byId("show_weights").on} onWeights={() => byId("show_weights").run()} picked={selected.count} onWrite={() => byId("tagsDraw").run()} /></JobPanel>}
        {drawing && tool === "cursor" && <JobPanel id="tool"><CursorPanel /></JobPanel>}
        {drawing && tool === "points" && <JobPanel id="tool"><PointsPanel key={`n${opened}`} canvas={canvas} dock={pointDock} picked={() => e()?.selected() ?? []} picks={picks} onPick={(ids) => ((kept.current = ids), editPanel.current?.select(ids))} visible={visible}
          surfaces={brief.surfaces} revision={edit.revision} path={project || path} onDrawn={refresh} onMessage={setMessage} /></JobPanel>}
        {drawing && tool === "dig" && <JobPanel id="tool"><DigPanel key={`z${opened}`} dock={digDock} canvas={canvas} settings={modules.dig} onChange={changeModule("dig")} revision={`${solved}/${edit.revision}`} ground={!!brief.ground} surfaces={brief.surfaces}
          thing={thing?.kind === "dig" ? thing : null} plot={modules.plot} system={systems.find((c) => c[0] === epsg)?.[1] ?? ""} path={project || path} onDrawn={refresh} onMessage={setMessage} /></JobPanel>}
        {drawing && tool === "junction" && <JobPanel id="tool"><JunctionPanel key={`j${opened}`} layers={listed} settings={modules.junction} onChange={changeModule("junction")} /></JobPanel>}
        {drawing && tool === "result" && shownResult && <JobPanel id="tool"><ResultPanel result={shownResult} path={project || path} onGo={(p) => canvas.current?.reveal(p)}
          apply={(title, f) => void flows.apply(title, f).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"))} /></JobPanel>}
        {drawing && in3d && <JobPanel id="tool"><SolidView key={`b${opened}`} ref={solidView} stage={stage} revision={`${solved}/${edit.revision}`} visible={visible} work={work} utility={modules.utility}
          layers={listed.map((l) => l.name)} buildings={modules.buildings} onBuildings={changeModule("buildings")} section={sectionLine} onSection={(path) => terrainPanel.current?.section(path)}
          onPoint={showPoint} onTerrain={openTerrain} onMessage={setMessage} /></JobPanel>}
        {drawing && tool === "volume" && <VolumeView key={`v${opened}`} {...calculation} settings={modules.volume} onChange={changeModule("volume")} boundary={limits.boundary} compared={limits.compared} />}
        {drawing && tool === "pit" && <PitView key={`k${opened}`} {...calculation} settings={modules.pit} onChange={changeModule("pit")} plot={modules.plot} system={systems.find((c) => c[0] === epsg)?.[1] ?? ""} />}
        {drawing && tool === "grading" && <GradingView key={`g${opened}`} {...calculation} settings={modules.grading} onChange={changeModule("grading")} />}
        {drawing && tool === "layers" && <LayersView key={`l${opened}`} all={layers} file={fileName(path || project)} seen={visible} onVisible={setVisible} modules={modules} onModule={(k, v) => {
            changeModule(k)(v);
            // paketin eksik stilleri çizime gelir
            const styles = k === "standard" ? (v as Modules["standard"]) : undefined;
            if (styles?.styles) void layerJob<number>({ do: "styles", standard: styles }).then((n) => (n ? refresh().then(() => addLog(t("stylesBrought", formatCount(n)), "result")) : undefined)).catch((e) => addLog(errorText(e), "error"));
          }} odd={odd} start={layerView.current}
          onState={(what, name) => (what === "save" ? saveSetup(name) : void applySetup(name).catch((x) => setMessage({ kind: "error", title: t("layerStates"), text: errorText(x) })))} onStandard={conform} onSelect={(ids) => (setTool("edit"), found(ids))}
          current={layer} onCurrent={setLayer} selected={editPanel.current?.selected() ?? []} run={runEdit} revision={edit.revision} onClose={close} onMessage={setMessage} onMenu={(x, y, name) => setMenu({ x, y, title: name, items: [
            ...layerCommands(name).map((c, i) => ({ ...c, title: t((["layerCurrentShort", "layerRenameShort", "editJoin"] as const)[i]) })).toSpliced(1, 0, { ...as("layerIsolate", "menuIsolate"), run: () => void isolate(false, name) }), null,
            { ...as("layerIsolateFade", "menuFade"), run: () => void isolate(true, name) }, as("layerIsolateEnd", "menuIsolateEnd"),
          ] })} />}
        {drawing && tool === "compare" && <JobPanel id="tool"><ComparePanel key={`d${opened}`} path={project || path} file={diff?.file ?? ""} result={diff?.result ?? null} shown={diffShown} onShown={setDiffShown} onRow={showDiff} /></JobPanel>}
        {drawing && tool === "ext" && extAt && <JobPanel id="tool"><ExtensionPanel onPick={(ids) => editPanel.current?.select(ids)} key={`${extAt.ext}:${extAt.kind}:${extAt.id}`} spec={extAt} start={extValues?.values ?? startValues(extAt)} editing={!!extValues}
          onRun={(button, values) => asOne(extAt.title, () => extensions.run(extAt, button, values))} onPlace={(v, p) => placeExtension(extAt, v, p)} onUpdate={(v) => updateExtension(extAt, v)} /></JobPanel>}
        {drawing && tool === "blocks" && <JobPanel id="tool"><BlockPanel key={`q${opened}`} revision={edit.revision} run={note} selection={chosenIds} layer={layer} rules={modules.codeRules} onRules={changeModule("codeRules")}
          onPick={(p) => void closeJob(true).then(() => bring("insert", { block: p.name, from: p.from ? JSON.stringify(p.from) : "", values: p.tags.length ? JSON.stringify(Object.fromEntries(p.tags.map((g) => [g, ""]))) : "" }))} onDrop={(on) => void jobQueue.current.then(() => after(() => editPanel.current?.drop(on)))}
          onTable={(name) => (setListing(name), setDialog("attributes"))} onSaid={(s) => addLog(s, "result")} /></JobPanel>}
        {drawing && tool === "import" && <ImportView target={fileName(path || project)} epsg={epsg} systems={systems} shifts={modules.shifts ?? []} settings={modules.survey} onChange={changeModule("survey")} onClose={close} onMessage={setMessage} onInstrument={plain("editStakeout")}
          onDrawn={async (at) => {
            await refresh();
            if (at.length) canvas.current?.frame(at);
            else canvas.current?.zoomAll();
          }} />}
        {drawing && tool === "coords" && <CoordView key={`o${opened}`} path={project || path} epsg={epsg} systems={systems} shifts={modules.shifts ?? []} onShifts={changeModule("shifts")} onClose={close} onMessage={setMessage}
          points={async () => {
            let ids = chosenIds();
            if (!ids.length) {
              const r = await editAsk(locale === "tr" ? "tür = nokta" : "type = point", visible, [], null);
              ids = "ids" in r ? r.ids : [];
            }
            const l = await measureJob<{ name: string | null; points: [number, number, number | null][] }[]>({ do: "list", ids, limit: 5000 });
            return l.filter((o) => o.points.length === 1).map((o, i): NamedPoint => [o.name || String(i + 1), ...o.points[0]]);
          }}
          onMoved={async (to) => {
            changeCrs(to);
            await refresh();
            canvas.current?.zoomAll();
          }} />}
        {space && <div className="spacenotice">{notice}</div>}
      </main>
      <Dock side="bottom" {...docking} />
      </div>
      <StatusBar sheets={drawing ? (
            <div className="sheets" role="group" aria-label={t("sheets")}>
              <button aria-pressed={!sheetOpen && !in3d} onClick={() => (sheetOpen || in3d) && close()}>{t("model")}</button>
              {sheets.map((s, i) => (
                <button key={i} aria-pressed={sheetOpen && i === sheetAt} onClick={() => openSheet(i)} onDoubleClick={() => setDialog("sheetName")} onContextMenu={(e) => {
                  e.preventDefault();
                  openSheet(i);
                  const { clientX: x, clientY: y } = e;
                  after(() => setMenu({ x, y, title: t("sheetPanel"), items: ["sheetRename", "sheetCopy", "sheetLeft", "sheetRight", "sheetRemove", "print"].map((id) => registry.current.find((c) => c.id === id)!) }));
                }}>{nameOf(sheets, i)}{scaleOf(s) ? ` · 1:${scaleOf(s)}` : ""}</button>
              ))}
              <button aria-label={t("sheetNew")} title={t("sheetNew")} data-command="sheetNew" onClick={() => byId("sheetNew").run()}>+</button>
              <button aria-pressed={in3d} title={t("solidTitle")} onClick={() => !in3d && openSolid()}>{t("solidTab")}</button>
            </div>
      ) : null} weights={byId("show_weights")} picked={beside ? selected.count : 0} batch={batch.state} onStop={() => byId("printStop").run()} changedRefs={refs.changed.length} onRefs={() => refs.reload(refs.changed)} angles={angles} fence={fence?.mode ?? null} onFence={(mode) => fence && setFence({ ...fence, mode })} renderer={renderer} modes={modes} onModes={setMode} scaleBox={scaleBox} onScale={(n) => canvas.current?.zoomScale(n)} layer={layer} odd={odd && oddCount} onOdd={() => byId("standardShow").run()} onLayer={() => !off && byId("layers").run()} command={(k) => byId(`mode${k[0].toUpperCase()}${k.slice(1)}`)} onSetting={openSetting}
        place={<span className="coord">
          {t("east")} <output ref={east}>–</output> {t("north")} <output ref={north}>–</output> Z <output ref={height}>–</output>
        </span>}>
        <CrsPicker list={systems} epsg={epsg} onChange={changeCrs} />
        <span className="outside" ref={outside} title={t("outsideTitle")} hidden>{t("outside")}</span>
      </StatusBar>
      <Guard part="dialog" onFall={() => (setDialog(""), setPalette(false), setMenu(null))}>
      <Palette open={palette} onOpen={setPalette} commands={commands} settings={settingCommands} layers={drawing ? listed : []} onLayer={setLayer} onObject={(o) => void findObject(o)} />
      {menu && <ContextMenu at={menu} onClose={() => setMenu(null)} />}
      {(dialog === "print" || dialog === "printAll") && drawing && <PrintDialog path={project || path} sheets={sheets} index={sheetOpen ? sheetAt : null} all={dialog === "printAll"} settings={modules.plot ?? PLOT_DEFAULTS} words={words} epsg={epsg} shifts={shifts} setups={modules.setups ?? NO_SETUPS} extent={extent} fence={fence} canvas={canvas} onStarted={batch.watch} onClose={() => setDialog("")} />}
      {dialog === "sheetName" && sheets[sheetAt] && <NameDialog title={t("sheetRename").replace(/…$/, "")} start={nameOf(sheets, sheetAt)} onClose={() => setDialog("")} onSave={(name) => changeModule("sheets")(sheets.map((s, i) => (i === sheetAt ? { ...s, name } : s)))} />}
      {dialog === "paper" && <NameDialog title={t("paperOn").replace(/…$/, "")} label={t("paperMm")} start="2.5" onClose={() => setDialog("")} onSave={(text) => {
        const mm = parseNumber(text);
        if (mm && mm > 0) void note({ op: "paper", ids: chosenIds(), mm, on: true });
        else addLog(t("error_invalid"), "error");
      }} />}
      {dialog === "drawingScale" && <NameDialog title={t("drawingScale").replace(/…$/, "")} label={t("drawingScaleLabel")} start={String(tables.scale ?? 1000)} onClose={() => setDialog("")} onSave={(text) => {
        const to = parseNumber(text.replace(/^\s*1\s*[/:]/, ""));
        if (to && to >= 1) void note({ op: "scale", to });
        else addLog(t("error_invalid"), "error");
      }} />}
      {dialog === "keys" && <ShortcutsDialog commands={registry.current} onClose={() => setDialog("")} />}
      {dialog === "history" && <HistoryDialog revision={edit.revision} onClose={() => setDialog("")} onGoto={async (revision) => {
        editPanel.current?.cancel();
        await editPanel.current?.settle();
        await runEdit({ cmd: "goto", revision });
        editPanel.current?.select([]);
      }} />}
      {dialog === "query" && <QueryDialog start={asked} fields={modules.dataFields} layers={listed} visible={visible} selection={editPanel.current?.selected() ?? []} fence={fence?.fence ?? null} saved={queries} onSaved={(l: SavedQuery[]) => changeModule("queries")(l)} onSelect={found} onClose={() => setDialog("")} />}
      {dialog === "styles" && <StylesDialog tables={tables} tab="texts" layers={listed} run={note} onClose={() => setDialog("")} onStandard={modules.standard?.styles ? async () => {
        await layerJob<number>({ do: "styles", standard: modules.standard!, replace: true });
        await refresh();
        return noteAsk<Tables>({ op: "tables" });
      } : null} />}
      {dialog === "find" && <FindDialog visible={visible} selection={chosenIds()} revision={edit.revision} run={note} onShow={(ids) => (editPanel.current?.select(ids), void zoomTo(ids))} onClose={() => setDialog("")} />}
      {dialog === "spell" && <SpellDialog visible={visible} selection={chosenIds()} revision={edit.revision} run={note} onShow={(ids) => (editPanel.current?.select(ids), void zoomTo(ids))} onClose={() => setDialog("")} />}
      {dialog === "labels" && <LabelDialog tables={tables} selection={chosenIds()} layers={listed} onLabel={labelWith} onDeclutter={declutter} run={note} onClose={() => setDialog("")} />}
      {dialog === "table" && <TableDialog info={tableInfo} selection={chosenIds()} onClose={() => setDialog("")} onPlace={(v) => (setDialog(""), bring("table", { table: JSON.stringify(v) }))} />}
      {dialog === "attributes" && <AttributesDialog name={listing} revision={edit.revision} run={note} onShow={(ids) => (editPanel.current?.select(ids), void zoomTo(ids))} onClose={() => setDialog("")} onTable={(uses) => (setDialog(""), bring("table", { table: JSON.stringify({ cells: [[""]], data: { of: "attributes" }, uses }) }))}
        onSave={(text, name) => void pickOutput(project || path, name, ["csv", "txt"]).then((p) => (p ? writeText(p, text).then(() => addLog(t("saved", fileName(p)), "result")) : undefined)).catch((e) => addLog(errorText(e), "error"))} />}
      {dialog === "export" && <ExportDialog {...exchanging} systems={systems} groups={groups} sets={edit.sets} fence={fence} />}
      {dialog === "stakeout" && <StakeoutDialog {...exchanging} systems={systems} />}
      {dialog === "pointGroup" && <PointGroupDialog saved={queries} visible={visible} onSaved={changeModule("queries")} onClose={() => setDialog("")} />}
      {dialog === "similar" && <SimilarDialog onClose={() => setDialog("")} onSelect={similar} />}
      {dialog === "group" && <NameDialog title={t("groupMake").replace(/…$/, "")} onClose={() => setDialog("")} onSave={(name) => void runEdit({ cmd: "group", name, ids: editPanel.current?.selected() ?? [] }).catch((e) => addLog(errorText(e), "error"))} />}
      {dialog === "fenceSave" && fence && <NameDialog title={t("fenceSave").replace(/…$/, "")} start={fence.name} onClose={() => setDialog("")} onSave={(name) => {
        const named = { ...fence, name };
        changeModule("fences")([...fences.filter((f) => f.name !== name), named]);
        setFence(named);
      }} />}
      {dialog === "clean" && <CleanDialog ids={editPanel.current?.selected() ?? []} visible={visible} onClose={() => setDialog("")} onClean={(tol, what) => {
        const ids = editPanel.current?.selected() ?? [];
        editPanel.current?.select([]);
        void runEdit({ cmd: "clean", ids, visible, tol, what }).catch((e) => addLog(errorText(e), "error"));
      }} />}
      {dialog === "macro" && <NameDialog title={t("macroSave")} onClose={() => {
        ran.current.steps = null;
        setRecording(false);
        setDialog("");
      }} onSave={(name) => keepMacros([...macros.filter((m) => m.name !== name), { name, steps: ran.current.steps ?? [] }])} />}
      {dialog === "renameLayer" && <NameDialog title={t("layerRename")} start={target} onClose={() => setDialog("")} onSave={(to) => void runEdit({ cmd: "renameLayer", name: target, to }).then(() => layer === target && setLayer(to), (e) => setMessage({ kind: "error", title: t("layerRename"), text: errorText(e) }))} />}
      {dialog === "layerState" && <NameDialog title={t("layerStateSave").replace(/…$/, "")} onClose={() => setDialog("")} onSave={saveSetup} />}
      {doubted.length > 0 && <HiddenDialog names={doubted} onDone={(drop, always) => {
        if (always) setSettings({ hiddenLayer: drop ? "drop" : "keep" });
        setDoubted([]);
        if (drop) void freeze(doubted).catch((x) => addLog(typeof x === "string" ? x : errorText(x), "error"));
      }} />}
      {dialog === "mergeLayer" && <MergeDialog names={[target]} layers={listed} onClose={() => setDialog("")} onMerge={(to) => void runEdit({ cmd: "mergeLayer", name: target, to }).then(() => layer === target && setLayer(to), (e) => setMessage({ kind: "error", title: t("layerMerge"), text: errorText(e) }))} />}
      {dialog === "packages" && <PackageDialog modules={modules} crs={epsg} onApply={applyPackage} onClose={() => setDialog("")} />}
      {dialog === "journal" && <JournalDialog list={journal.current} onSave={(csv) => saveText(`-${t("journalFile")}`, csv)} onClose={() => setDialog("")} />}
      {dialog === "backups" && <BackupsDialog tab={tab} onOpen={(b) => void openFile({ backup: b })} onNow={drawing ? () => backup(true) : null} onClose={() => setDialog("")} />}
      {dialog === "customize" && <CustomDialog commands={registry.current} tabs={ready} onKeys={() => setDialog("keys")} onClose={() => setDialog("")} />}
      {dialog === "extensions" && <ExtensionsDialog extensions={extensions} onClose={() => setDialog("")} />}
      <input ref={settingsFile} type="file" accept=".json" hidden aria-label={t("settingsImport")} onChange={(e) => (void loadSettings(e.target.files?.[0]), (e.target.value = ""))} />
      {dialog === "ruler" && <Calibration onClose={() => setDialog("")} />}
      {dialog === "settings" && <SettingsView angles={angles} onAngles={changeModule("angles")} units={units} onUnits={changeModule("units")} user={user} at={setting} north={north0} onClose={() => setDialog("")} />}
      {dialog === "views" && <ViewsDialog views={saved0} onChange={changeModule("views")} onApply={applyView} onClose={() => setDialog("")} />}
      {dialog === "saveView" && <NameDialog title={t("viewSave")} keyed={VIEW_KEYS} onSave={saveView} onClose={() => setDialog("")} />}
      {dialog === "saveWorkspace" && <NameDialog title={t("workspaceSave")} onClose={() => setDialog("")} onSave={(name) => {
        const next = [...workspaces.filter((w) => w.name !== name), arrangement(name)];
        store("calismaAlanlari", next);
        setWorkspaces(next);
      }} />}
      {dialog === "turn" && <NameDialog title={t("viewTurn")} label={t("viewTurnAngle")} start={formatNumber((canvas.current!.view().turn * 200) / Math.PI, 4)} onClose={() => setDialog("")} onSave={(text) => {
        const g = parseNumber(text.replace(/\s/g, ""));
        if (g !== null && Number.isFinite(g)) canvas.current?.turn((g * Math.PI) / 200);
      }} />}
      </Guard>
    </JobProvider>
    </>
  );
}
