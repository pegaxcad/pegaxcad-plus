/**
 * Simgeler dosyadan gelir: tasarımın verdikleri `tasarim/v2/simgeler`, aynı kuralla sonradan çizilenler `app/src/simgeler`.
 * Büyük düğme 32, geri kalan her yer 16 piksel; renkleri dosyadadır (beyaz var olan, camgöbeği sonuç, turuncu zemin, kırmızı silinen, gri yardımcı).
 */
const FILES = {
  ...import.meta.glob<string>("../../../tasarim/v2/simgeler/*/*.svg", { query: "?raw", import: "default", eager: true }),
  ...import.meta.glob<string>("../simgeler/*/*.svg", { query: "?raw", import: "default", eager: true }),
};
/** Çok renkli simgelerin adı ve boyu; `genel` tek renklidir, yazının rengini alır. */
const SMALL = new Map<string, string>();
const LARGE = new Map<string, string>();
for (const [path, svg] of Object.entries(FILES)) {
  const [folder, file] = path.split("/").slice(-2);
  const name = file.replace(/\.svg$/, "");
  if (folder === "buyuk-32") LARGE.set(name, svg);
  else if (folder === "kucuk-16" || !SMALL.has(name)) SMALL.set(name, svg);
}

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
  layers: "katmanlar", layerOfSelection: "gecerli-yap", layerCurrent: "gecerli-yap", layerRename: "adlandir", layerMerge: "birlestir", layerIsolate: "yalit", layerIsolateFade: "yalit", layerIsolateEnd: "eye", layerStateSave: "katmanlar", "layerState:": "katmanlar", standardShow: "yazim", standardFix: "ozellik-esle", standardSelect: "sec",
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
  editTransform: "donusum", editStakeout: "aplikasyon", survey: "olcme", cadastre: "kadastro", terrain: "arazi", sectionCut: "kesit", pit: "kazi", grading: "platform", roadMenu: "yol", junction: "kavsak", utilityView: "altyapi", utility: "boru-hesabi",
  // pafta
  plot: "plan-ciktisi", sheetNew: "pafta-ekle", sheetRename: "adlandir", sheetCopy: "pafta-kopyala", sheetLeft: "pafta-sola", sheetRight: "pafta-saga", sheetRemove: "pafta-sil", sheetTiles: "sayfalara-bol", sheetAlong: "yol-boyunca", sheetContents: "icindekiler", template: "kesit-sablonu",
  "open:volume": "kubaj", "open:pit": "kazi", "open:grading": "platform", "open:survey": "olcme", "open:cadastre": "kadastro", "open:utility": "altyapi", "open:junction": "kavsak",
};
export const iconOf = (id: string): IconName | undefined => OF[id] ?? OF[/^[^:_]*[:_]/.exec(id)?.[0] ?? ""];

/** Menü açan düğmenin oku (tasarımdaki çizim). */
export const Down = () => <svg className="cr" width="8" height="5" viewBox="0 0 8 5" fill="none" stroke="currentColor" strokeWidth="1.2" aria-hidden="true"><path d="M1 1L4 4L7 1" /></svg>;
