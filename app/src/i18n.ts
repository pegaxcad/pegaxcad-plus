/** Arayüz metinleri. Yeni dil: `Messages` türünde bir sözlük ekleyip `dictionaries`'e yazın; eksik anahtar derlenmez. */
const tr = {
  open: "Aç",
  openTitle: "DXF dosyası aç (Ctrl+O)",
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
  dxfFiles: "DXF çizimi",
  emptyTitle: "Açık çizim yok",
  emptyHint: "Başlamak için bir DXF dosyası açın.",
  emptyDrawing: "Dosyada çizilecek nesne bulunamadı.",
  dismiss: "Kapat",
  errorTitle: "{0} açılamadı",
  error_io: "Dosya okunamadı: {0}",
  error_binary_dxf: "İkili (binary) DXF desteklenmiyor. Dosyayı ASCII DXF olarak kaydedip yeniden açın.",
  error_not_dxf: "Bu dosya bir DXF çizimi değil.",
  error_unknown: "Beklenmeyen hata: {0}",
  error_renderer: "Ekran kartı çizimi başlatılamadı: WebGPU ve WebGL2 kullanılamıyor.",
};

export type Messages = typeof tr;
export type MessageKey = keyof Messages;

const en: Messages = {
  open: "Open",
  openTitle: "Open a DXF file (Ctrl+O)",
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
  dxfFiles: "DXF drawing",
  emptyTitle: "No drawing open",
  emptyHint: "Open a DXF file to start.",
  emptyDrawing: "The file has nothing to draw.",
  dismiss: "Dismiss",
  errorTitle: "Could not open {0}",
  error_io: "The file could not be read: {0}",
  error_binary_dxf: "Binary DXF is not supported. Save the file as ASCII DXF and open it again.",
  error_not_dxf: "This file is not a DXF drawing.",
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
