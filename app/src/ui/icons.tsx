/**
 * Simgeler dosyadan gelir: tasarımın verdikleri `tasarim/v2/simgeler`, aynı kuralla sonradan çizilenler `app/src/simgeler`.
 * Büyük düğme 32, geri kalan her yer 16 piksel; renkleri dosyadadır (beyaz var olan, camgöbeği sonuç, turuncu zemin, kırmızı silinen, gri yardımcı).
 */
const FILES = {
  ...import.meta.glob<string>("../../../tasarim/v2/simgeler/*/*.svg", { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob<string>("../simgeler/*/*.svg", { query: "?raw", import: "default", eager: true }),
};
/** 0.3'ün simgeleri; adları `v3/` ile başlar ki öncekilerin yerine geçmesin. */
const NEW = import.meta.glob<string>("../../../tasarim/v3/simgeler/*/*.svg", { query: "?raw", import: "default", eager: true });
/** Çok renkli simgelerin adı ve boyu; `genel` tek renklidir, yazının rengini alır. */
const SMALL = new Map<string, string>();
const LARGE = new Map<string, string>();
for (const [path, svg] of Object.entries(FILES)) {
  const [folder, file] = path.split("/").slice(-2);
  const name = file.replace(/\.svg$/, "");
  if (folder === "buyuk-32") LARGE.set(name, svg);
  else if (folder === "kucuk-16" || !SMALL.has(name)) SMALL.set(name, svg);
}

for (const [path, svg] of Object.entries(NEW)) {
  const [folder, file] = path.split("/").slice(-2);
  (folder === "buyuk-32" ? LARGE : SMALL).set(`v3/${file.replace(/\.svg$/, "")}`, svg);
}

// tek noktanın küçüğü önceki sürümden, büyüğü 0.3'ün “Nokta koy” simgesidir
LARGE.set("nokta", LARGE.get("v3/nkoy")!);
for (const [name, from] of [["daire", "daire"], ["yay", "yay"], ["mesafe", "olc"], ["ozellik-esle", "esle"]]) LARGE.set(name, LARGE.get(`v3/${from}`)!);

export type IconName = string;
export const hasLarge = (name: IconName) => LARGE.has(name);

/** `size` 32 ise büyük çizimi vardır; yoksa küçüğü 16 pikselde durur. */
export function Icon({ name, size = 16 }: { name: IconName; size?: number }) {
  const svg = (size === 32 ? LARGE.get(name) : undefined) ?? SMALL.get(name) ?? LARGE.get(name);
  return <span className="ico" data-icon={name} data-missing={svg ? undefined : true} aria-hidden="true" style={{ width: size, height: size }} dangerouslySetInnerHTML={{ __html: svg ?? "" }} />;
}

/** Komutun simgesi. Aynı işin düğmesi her yerde aynı simgeyi taşır; `:` ile bitenler bir öbektir. */
const OF: Record<string, IconName> = {
  // dosya
  new: "plus", open: "ac", projectSave: "kaydet", projectSaveAs: "kaydet", save: "disa-aktar", packages: "kutuphane", print: "yazdir", printAll: "toplu-yazdir", printStop: "durdur",
  refs: "referans", refAttach: "referans-ekle", refReloadAll: "referans-yenile", compare: "karsilastir", fileCheck: "temizle", backups: "gecmis", tabNext: "sonraki", tabPrevious: "onceki", tabClose: "kapat",
  // düzen
  editUndo: "geri-al", editRedo: "yinele", historyOpen: "gecmis", journal: "gunluk", clipCopy: "kopyala", clipCut: "kes", editPaste: "yapistir", editSelect: "sec", selectBack: "onceki", selectAll: "tumu",
  selectQuery: "sorgu", selectSimilar: "benzerini-sec", similarChoose: "benzerini-sec", editDelete: "sil", groupMake: "grupla", groupBreak: "dizi-coz", search: "search",
  editFenceRect: "cit", editFencePolygon: "cokgen", editFenceCircle: "daire", editFenceLine: "cizgi", editFenceObject: "cit", editFenceCopy: "kopyala", editFenceMove: "tasi", fenceDelete: "sil", fenceExport: "disa-aktar", fenceSelect: "sec", fenceSave: "kaydet", fenceClear: "kapat",
  macroRecord: "makro", macroStop: "durdur", "macro:": "baslat", "macroDelete:": "sil", "query:": "sorgu", "set:": "grupla", "group:": "grupla", "fence:": "cit", "fenceForget:": "sil",
  // görünüm
  zoomAll: "tumu", zoomWindow: "pencere-yakinlas", zoomSelected: "secileni-goster", zoomPrevious: "onceki", zoomNext: "sonraki", zoomScale: "olcekle", pan: "kaydir", viewTurn: "dondur", viewNorth: "kuzey",
  viewSave: "gorunum-kaydet", viewsManage: "gorunumler", "view:": "gorunumler", panes_1: "pencere-1", panes_2: "pencere-2", panes_3: "pencere-3", panes_4: "pencere-4",
  show_weights: "durum-kalinlik", show_fills: "dolgular", show_texts: "yazi", show_numbers: "nokta-adi", show_heights: "nokta-kotu", veilOnly: "yalit", veilHide: "eye-off", veilEnd: "eye",
  orderFront: "one-getir", orderBack: "arkaya-gonder", editAbove: "nesne-ustune", orderHatches: "tarama-arkaya", orderTexts: "yazi-one", mapNone: "altlik-yok", mapStreet: "altlik-sokak", mapSatellite: "altlik-uydu",
  axis_align: "eksen-hizala", axis_move: "eksen-tasi", axis_clear: "eksen-sifirla", "panel:": "paneller", "window:": "paneller", layoutReset: "paneller", workMap: "calisma-alani", workVolume: "calisma-alani", workRoad: "calisma-alani", workUtility: "calisma-alani", workspaceSave: "kaydet", "workspace:": "calisma-alani", "workspaceDelete:": "sil",
  settings: "ayarlar", customize: "ozellestir", settingsExport: "disa-aktar", settingsImport: "ice-aktar", extensions: "eklentiler", "ext:": "eklentiler", helpShortcuts: "listele", helpAbout: "proje", commandHistory: "gecmis",
  modeSnap: "durum-yakalama", modeTrack: "durum-izleme", modeGroups: "durum-grup", modeMesh: "durum-izgara", modeOrtho: "durum-orto", modeGrid: "durum-izgara", modePolar: "durum-kutupsal", modeTip: "durum-dinamik-giris",
  solid: "uc-boyut", "solidView_": "bakis",
  // katman
  layers: "katmanlar", layerOfSelection: "gecerli-yap", layerCurrent: "gecerli-yap", layerRename: "adlandir", layerMerge: "birlestir", layerIsolate: "yalit", layerIsolateFade: "yalit", layerIsolateEnd: "eye", layerOn: "v3/lamba", layerFreezePick: "v3/dondurk", layerLockPick: "v3/kilit", layerMatch: "v3/esle", layerStateSave: "katmanlar", "layerState:": "katmanlar", standardShow: "yazim", standardFix: "ozellik-esle", standardSelect: "sec",
  // çizim
  editSegment: "cizgi", editLine: "polyline", editPolygon: "poligon", editRect: "dikdortgen", editRegular: "cokgen", editCircle: "daire", editArc: "yay", editSpline: "spline", editEllipse: "elips", editCloud: "bulut", editPoint: "nokta", editHatch: "tarama", editXline: "yardimci-dogru", editRay: "isin",
  // yazı, ölçü, blok
  editText: "yazi", editMtext: "paragraf", editTable: "tablo", textFind: "bul", textSpell: "yazim", styles: "stiller", editDim: "akilli-olcu", "dim:": "mesafe", dimEdges: "kenar-olculeri", editLeader: "isaret", editLeg: "kol-ekle", editSymbol: "kot",
  labelAreas: "parsel-alani", labelLevels: "nokta-kotu", labelAll: "etiket", declutter: "etiket", paperOn: "olcek-yaz", paperOff: "olcek-yaz", drawingScale: "olcekle", notesBroken: "kaldir-bag", noteReconnect: "bagla",
  blocks: "kutuphane", editInsert: "blok-ekle", editDefine: "blok-olustur", editAttribute: "oznitelik", blockOpen: "blok-olustur", blockClose: "kaydet", blockDiscard: "kapat", editPin: "bagla", noteUnpin: "kaldir-bag", attributeTable: "tablo",
  // değiştir
  editMove: "tasi", editCopy: "kopyala", editRotate: "dondur", editScale: "olcekle", editMirror: "aynala", editStretch: "esnet", editAlign: "hizala", editArray: "dizi", editMatch: "ozellik-esle", editOffset: "otele", editParallel: "paralel", editExtend: "uzat", editTrim: "kirp", editCorner: "kose", editFillet: "yuvarla", editChamfer: "pah",
  editSplit: "bol", editBreak: "kir", editAddVertex: "kose-ekle", editPline: "coklu-duzenle", editExplode: "patlat", editJoin: "birlestir", arrayBreak: "dizi-coz", editLock: "kilitle", editUnlock: "kilit-ac", cleanDrawing: "temizle",
  quickArea: "parsel-alani", quickVolume: "kazi-dolgu", editLabelLengths: "kenar-olculeri", quickSplit: "bol", grip_move: "tasi", grip_add: "kose-ekle", grip_delete: "sil", grip_arc: "yay", grip_line: "cizgi",
  // ölçme ve harita
  editMeasure: "mesafe", editArea: "alan", editAzimuth: "semt", editAngle: "aci", editAround: "hizli-olc", editIdentify: "koordinat-oku", calculator: "hesap-makinesi", editList: "listele", taskImport: "ice-aktar", taskExport: "disa-aktar", taskArea: "parsel-alani", taskVolume: "kubaj", stakeList: "aplikasyon", coords: "koordinat", pointGroup: "nokta-grubu",
  editTransform: "donusum", editStakeout: "aplikasyon", survey: "olcme", surveyKnown: "v3/nokta", surveySolve: "boru-hesabi", surveyRoute: "polyline", parcelSettings: "kadastro", parcelSplit: "bol", parcelMerge: "birlestir", parcelTaking: "alan", parcelArrange: "kadastro", parcelShares: "tablo", codesPlace: "blok-ekle", compareTable: "tablo", solidSetup: "v3/kotrenk", solidWindow: "pafta-kopyala", cadastre: "kadastro", terrain: "arazi", sectionCut: "kesit", pit: "kazi", grading: "platform", roadMenu: "yol", junction: "kavsak", utilityView: "altyapi", utility: "boru-hesabi",
  // pafta
  plot: "plan-ciktisi", sheetNew: "pafta-ekle", sheetPort: "dikdortgen", sheetPortRing: "poligon", sheetText: "yazi", sheetSetup: "plan-ciktisi", sheetTitles: "tablo", sheetRename: "adlandir", sheetCopy: "pafta-kopyala", sheetLeft: "pafta-sola", sheetRight: "pafta-saga", sheetRemove: "pafta-sil", sheetTiles: "sayfalara-bol", sheetAlong: "yol-boyunca", sheetContents: "icindekiler", template: "kesit-sablonu",
  spaceSite: "v3/arazi", spaceDraw: "v3/cizgi", "panel:explorer": "v3/alan", "panel:side": "v3/ozn", "panel:layers": "v3/katman",
  // nokta
  points: "v3/nokta", pointTable: "v3/ntablo", pointSwap: "v3/yxdeg", pointShift: "v3/otel", pointRound: "v3/yuvarla", pointRaise: "v3/kotart", pointDrape: "v3/kotyuz", pointSame: "v3/kotkm", pointLevelText: "v3/kkyazi", pointTimes: "v3/kotekle", pointNoLevelSet: "v3/sil",
  pointNumber: "v3/numara", pointAffix: "v3/onek", pointReplace: "v3/sorgu", pointCode: "v3/kod", pointNameText: "v3/kkyazi", pointCorners: "v3/cizgi", pointAlong: "v3/mesafe", pointGrid: "v3/grid", pointCheck: "v3/denet", pointTwins: "v3/cift", pointSameName: "v3/onek", pointNoLevel: "v3/kotekle", pointOdd: "v3/ucg", pointOriginal: "geri-al",
  // etiket ve imleç
  tags: "v3/etik", tagsDraw: "v3/dikd", thickPicked: "v3/sec9", "tagSet:": "v3/etiket", tag_name: "v3/nokta", tag_level: "v3/kot", "tag_": "v3/etiket", cursor: "v3/imlec", cursorEndless: "v3/sonsuz", "cursorSet:": "v3/imlec",
  // yüzey
  surfaceNew: "v3/ucgen", surfaceAdd: "v3/veri", surfaceBreak: "v3/kirik", surfaceBreakClear: "v3/sil", surfaceOuter: "v3/sinir", surfaceEdge: "v3/sinir", surfaceOuterClear: "v3/sil", surfaceHole: "v3/delik", surfaceHide: "v3/delik", surfaceHoleClear: "v3/sil", surfaceDelete: "v3/sil", surfaceFit: "v3/eetik",
  surfaceFlip: "v3/kenar", surfaceTriangleAdd: "v3/uek", surfaceTriangleRemove: "v3/usil", surfaceSimplify: "v3/sade", surfaceSetZ: "v3/kotd", surfacePointAdd: "v3/nek", surfacePointRemove: "v3/nsil", surfacePointMove: "v3/ntasi", surfaceRaise: "v3/yuks", surfaceGrade: "v3/kirik", surfaceMerge: "v3/birles",
  surfaceRepair: "v3/oto", surfaceCheck: "v3/denet", surfaceSuspect: "v3/nokta", surfaceCompare: "v3/ist", surfaceEdits: "gecmis", surfaceContours: "v3/egri", surfaceLabels: "v3/eetik", surfaceSmooth: "v3/yumus", surfaceHalf: "v3/kirik", surfaceStyle: "v3/kotrenk", surfaceDraw: "v3/dikd",
  surfaceSlope: "v3/egim", surfaceLevels: "v3/kotrenk", surfaceLegend: "v3/kotrenk", surfaceAspect: "v3/bakis", surfaceWater: "v3/su", surfaceStats: "v3/ist", surfaceShow: "v3/yuzey", surfaceGo: "v3/yuzey", surfaceSave: "v3/cikis",
  // yol
  roadNew: "v3/yol", roadRoutes: "ice-aktar", junctionSetup: "kavsak", junctionTable: "tablo", junctionDraw: "v3/dikd", roadDraw: "v3/guzer", roadIp: "v3/some", roadFromLines: "v3/nesne", roadZero: "v3/sifir", roadFit: "v3/asb", roadImport: "ice-aktar", roadDelete: "v3/sil", roadCurve: "v3/kurpy", roadSpiral: "v3/kloto", roadCurve2: "v3/bilesik", roadThrough: "v3/nokta", roadSuper: "v3/dever", roadWidening: "v3/serit",
  roadGrade: "v3/kirmizi", roadVertical: "v3/duseyk", roadProfile: "v3/zemp", roadFixLevel: "v3/kotkm", roadBalance: "v3/denge", roadSection: "v3/tip", roadParts: "v3/plat", roadSlopes: "v3/sevt", roadLanes: "v3/serit", roadDitch: "v3/hendek", roadTypes: "v3/aralik",
  roadLink: "v3/bagla", roadSplit: "v3/bol", roadJoin: "v3/birles", roadStations: "v3/kmesit", roadCheck: "v3/denet", roadSight: "v3/gorus", roadOptions: "v3/secenek", roadAsBuilt: "v3/asb", roadVolume: "v3/kubaj", roadDepots: "v3/hafr", roadMass: "v3/kutle", roadPavement: "v3/ustyapi", roadSheets: "v3/paftal", roadCross: "v3/enkesit", roadExpropriate: "v3/sinir", roadSave: "kaydet",
  // kazı
  dig: "v3/kazi", digPick: "v3/kazal", digCorners: "v3/kkyazi", digTrench: "v3/hendekb", digRaise: "v3/yuks", digBalance: "v3/denge", digRoad: "v3/yol", digSlope: "v3/sevt", digRules: "v3/hendek", digEdge: "v3/kenars", digBench: "v3/palye", digShored: "v3/iksa", digRamp: "v3/rampa",
  digStages: "v3/asama", digLevels: "v3/kkyazi", digShape: "v3/sevt", digBackfill: "v3/geridol", digCommon: "v3/ortak", digInterim: "v3/araal", digCheck: "v3/denet", digTable: "v3/kubaj", digSection: "v3/kesit", digSoils: "v3/hafr", digHaul: "v3/kamy", digSheets: "v3/paftal", digPlan: "v3/kazal", digStakes: "v3/apl", digMesh: "v3/ucg", digSave: "kaydet",
  surfacePoints: "v3/veri", digParcel: "v3/sinir", digMove: "v3/ntasi", digStep: "v3/palye", digOne: "v3/kubaj", partAdd: "ice-aktar",
  // altyapı
  utilityDraw: "altyapi", utilityProfile: "v3/zemp", utilityFreeze: "kilitle", utilitySave: "v3/cikis", utilityMove: "v3/ntasi", utilityTurn: "v3/su", utilityNode: "v3/nokta", utilityPipe: "v3/ozn", utilitySewer: "altyapi", utilityStorm: "altyapi", utilityWater: "altyapi", utilityFlows: "boru-hesabi", utilityDrawOut: "v3/dikd", utilityReport: "v3/ntablo",
  "open:volume": "kubaj", "open:pit": "kazi", "open:grading": "platform", "open:survey": "olcme", "open:cadastre": "kadastro", "open:utility": "altyapi", "open:junction": "kavsak",
};
export const iconOf = (id: string): IconName | undefined => OF[id] ?? OF[/^[^:_]*[:_]/.exec(id)?.[0] ?? ""];

/** Menü açan düğmenin oku (tasarımdaki çizim). */
export const Down = () => <svg className="cr" width="8" height="5" viewBox="0 0 8 5" fill="none" stroke="currentColor" strokeWidth="1.2" aria-hidden="true"><path d="M1 1L4 4L7 1" /></svg>;
