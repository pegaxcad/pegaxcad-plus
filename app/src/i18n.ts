/** Arayüz metinleri. Yeni dil: `Messages` türünde bir sözlük ekleyip `dictionaries`'e yazın; eksik anahtar derlenmez. */
const tr = {
  open: "Aç",
  openTitle: "Çizim aç: DXF, DWG, NCZ (Ctrl+O)",
  save: "Farklı kaydet",
  saveTitle: "Farklı kaydet: DWG 2000 ya da Netcad NCZ (Ctrl+Shift+S)",
  saving: "{0} kaydediliyor…",
  saved: "{0} kaydedildi",
  savedObjects: "{0} nesne yazıldı.",
  savedDropped: "{0} nesne yazılamadı: kâğıt alanı ve seçilen biçime aktarılamayan türler (3B katı, çoklu kılavuz, resim…). Asıl dosyayı saklayın.",
  savedOutlined: "{0} taramanın deseni NCZ için çok sık; yalnız sınırları yazıldı.",
  dwg2000: "AutoCAD 2000 DWG",
  ncz: "Netcad NCZ",
  zoomAll: "Tümünü göster",
  zoomAllTitle: "Tümünü göster (Home ya da orta tuşa çift tık)",
  loading: "{0} okunuyor…",
  layers: "Katmanlar",
  allOn: "Tümünü aç",
  allOff: "Tümünü kapat",
  layerToggle: "{0} katmanını aç/kapat",
  objects: "{0} nesne",
  segments: "{0} çizgi parçası",
  east: "E",
  north: "N",
  drawingFiles: "Çizimler (DXF, DWG, NCZ)",
  emptyTitle: "Açık çizim yok",
  emptyHint: "Başlamak için bir DXF, DWG ya da NCZ dosyası açın.",
  emptyDrawing: "Dosyada çizilecek nesne bulunamadı.",
  dismiss: "Kapat",
  errorTitle: "{0} açılamadı",
  error_io: "Dosya okunamadı: {0}",
  error_binary_dxf: "İkili (binary) DXF desteklenmiyor. Dosyayı ASCII DXF olarak kaydedip yeniden açın.",
  error_not_drawing: "Bu dosya bir DXF, DWG ya da NCZ çizimi değil.",
  error_dwg_version: "DWG {0} sürümü okunamıyor; R13–2018 açılabilir. Dosyayı AutoCAD 2000 DWG ya da ASCII DXF olarak kaydedip yeniden açın.",
  error_dwg_corrupt: "DWG dosyası bozuk: {0}",
  errorSaveTitle: "{0} kaydedilemedi",
  error_save_io: "Dosya yazılamadı: {0}",
  error_too_large: "Çizim, dosya biçiminin 2 GB sınırını aşıyor.",
  error_ncz_truncated: "NCZ dosyası bozuk ya da eksik.",
  error_too_many_layers: "Çizimde {0} katman kullanılıyor; NCZ en çok 255 katman tutar. DWG olarak kaydedin.",
  error_unknown: "Beklenmeyen hata: {0}",
  error_renderer: "Ekran kartı çizimi başlatılamadı: WebGPU ve WebGL2 kullanılamıyor.",
};

export type Messages = typeof tr;
export type MessageKey = keyof Messages;

const en: Messages = {
  open: "Open",
  openTitle: "Open a drawing: DXF, DWG, NCZ (Ctrl+O)",
  save: "Save as",
  saveTitle: "Save as DWG 2000 or Netcad NCZ (Ctrl+Shift+S)",
  saving: "Saving {0}…",
  saved: "{0} saved",
  savedObjects: "{0} objects written.",
  savedDropped: "{0} objects could not be written: paper space and types that cannot be exported to the chosen format (3D solids, multileaders, images…). Keep the original file.",
  savedOutlined: "{0} hatches are too dense for NCZ; only their boundaries were written.",
  dwg2000: "AutoCAD 2000 DWG",
  ncz: "Netcad NCZ",
  zoomAll: "Zoom extents",
  zoomAllTitle: "Zoom extents (Home or double-click the middle button)",
  loading: "Reading {0}…",
  layers: "Layers",
  allOn: "All on",
  allOff: "All off",
  layerToggle: "Toggle layer {0}",
  objects: "{0} objects",
  segments: "{0} line segments",
  east: "E",
  north: "N",
  drawingFiles: "Drawings (DXF, DWG, NCZ)",
  emptyTitle: "No drawing open",
  emptyHint: "Open a DXF, DWG or NCZ file to start.",
  emptyDrawing: "The file has nothing to draw.",
  dismiss: "Dismiss",
  errorTitle: "Could not open {0}",
  error_io: "The file could not be read: {0}",
  error_binary_dxf: "Binary DXF is not supported. Save the file as ASCII DXF and open it again.",
  error_not_drawing: "This file is not a DXF, DWG or NCZ drawing.",
  error_dwg_version: "DWG {0} cannot be read; R13–2018 can. Save the file as AutoCAD 2000 DWG or ASCII DXF and open it again.",
  error_dwg_corrupt: "The DWG file is damaged: {0}",
  errorSaveTitle: "Could not save {0}",
  error_save_io: "The file could not be written: {0}",
  error_too_large: "The drawing exceeds the 2 GB limit of the file format.",
  error_ncz_truncated: "The NCZ file is damaged or incomplete.",
  error_too_many_layers: "The drawing uses {0} layers; NCZ holds at most 255. Save it as DWG instead.",
  error_unknown: "Unexpected error: {0}",
  error_renderer: "Could not start GPU drawing: neither WebGPU nor WebGL2 is available.",
};

const dictionaries = { tr, en };
type Locale = keyof typeof dictionaries;

const saved = localStorage.getItem("dil");
export const locale: Locale = saved && saved in dictionaries ? (saved as Locale) : "tr";
document.documentElement.lang = locale;

export function t(key: MessageKey, ...args: unknown[]): string {
  return dictionaries[locale][key].replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)]));
}

const integer = new Intl.NumberFormat(locale);
export const formatCount = (n: number) => integer.format(n);

/** Harita koordinatı: milimetre, basamak ayırıcısız (kopyalanıp başka programa yapıştırılabilir). */
export const formatCoord = (v: number) => v.toFixed(3);
