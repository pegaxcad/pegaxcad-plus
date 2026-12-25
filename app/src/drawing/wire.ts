/** `pegax_model::wire` ikili biçiminin okuyucusu. Bölümler kopyalanmadan TypedArray olarak görülür. */

const enum Section {
  Meta, Layers, Buckets, Segments, Chunks, ChunkBoxes, Fills, Triangles, Points, PointLayers, PointLevels,
  TextGeometry, TextAttributes, Paragraphs, Runs, Curves, CurveRuns, StringOffsets, StringBytes, Count,
}

export interface Box { x0: number; y0: number; x1: number; y1: number }

export interface Layer { name: string; color: number; visible: boolean; locked?: boolean; count: number }

/** Aynı katman, renk ve düzeydeki ardışık çizgi parçaları. `lineweight`: 1/100 mm. */
export interface Bucket { layer: number; color: number; lineweight: number; level: number; first: number; count: number; firstChunk: number; chunkCount: number }

export interface Fill { layer: number; color: number; level: number; first: number; count: number }

export interface Drawing {
  /** Yerel koordinatın dünya başlangıcı. */
  origin: { x: number; y: number };
  /** Tümünü göster kutusu (dünya); çizim boşsa null. */
  view: Box | null;
  layers: Layer[];
  buckets: Bucket[];
  /** x1,y1,x2,y2 (yerel) */
  segments: Float32Array<ArrayBuffer>;
  /** ilk parça, sayı */
  chunks: Uint32Array;
  /** öbek başına x0,y0,x1,y1 */
  chunkBoxes: Float32Array;
  fills: Fill[];
  triangles: Float32Array<ArrayBuffer>;
  /** katmana göre sıralı değil; katman `pointLayers`'ta */
  points: Float32Array<ArrayBuffer>;
  pointLayers: Int32Array;
  /** çizim sırası düzeyi; boşsa hepsi 0 */
  pointLevels: Int32Array;
  /** merkez x,y (yerel), u x,y, v x,y, t0, t1, en büyük yarıçap; büyükten küçüğe */
  curves: Float64Array;
  /** eğri, kova, ilk parça, sayı; eğriye göre sıralı */
  curveRuns: Int32Array;
  texts: Texts;
}

export const TEXT_GEOMETRY = 10;
export const TEXT_ATTRIBUTES = 13;
export const PARAGRAPH = 5;
export const CURVE = 9;

export interface Texts {
  count: number;
  /** x, y, yükseklik, açı°, genişlik çarpanı, eğim°, sarma, satır aralığı, sığdırma genişliği, sütun arası */
  geometry: Float32Array;
  /** katman, renk, yatay, düşey, bayrak, yazı no, ilk paragraf, paragraf sayısı, düzey, ilk biçim, biçim sayısı, yazı tipi (−1 yok), sütun sayısı */
  attributes: Int32Array;
  paragraphs: Float64Array;
  /** yazıdaki yeri, biçim (1 kalın, 2 italik, 4 altı, 8 üstü çizili), renk (0 yazınınki) */
  runs: Int32Array;
  string(i: number): string;
}

export function decode(buf: ArrayBuffer): Drawing {
  const head = new DataView(buf);
  if (head.getUint32(0, false) !== 0x50584731 || head.getUint32(4, true) !== Section.Count) throw new Error("PXG1");
  const at = (s: Section) => [head.getUint32(8 + s * 8, true), head.getUint32(12 + s * 8, true)] as const;
  const f32 = (s: Section) => new Float32Array(buf, at(s)[0], at(s)[1] / 4);
  const f64 = (s: Section) => new Float64Array(buf, at(s)[0], at(s)[1] / 8);
  const i32 = (s: Section) => new Int32Array(buf, at(s)[0], at(s)[1] / 4);
  const u32 = (s: Section) => new Uint32Array(buf, at(s)[0], at(s)[1] / 4);

  const offsets = u32(Section.StringOffsets);
  const bytes = new Uint8Array(buf, ...at(Section.StringBytes));
  const utf8 = new TextDecoder();
  const string = (i: number) => utf8.decode(bytes.subarray(offsets[i], offsets[i + 1]));

  const rows = <T>(a: Int32Array, n: number, f: (r: Int32Array) => T) =>
    Array.from({ length: a.length / n }, (_, i) => f(a.subarray(i * n, i * n + n)));
  const m = f64(Section.Meta);
  return {
    origin: { x: m[0], y: m[1] },
    view: m[6] <= m[8] ? { x0: m[6], y0: m[7], x1: m[8], y1: m[9] } : null,
    layers: rows(i32(Section.Layers), 4, (r) => ({ color: r[0], visible: (r[1] & 1) !== 0, locked: (r[1] & 2) !== 0, count: r[2], name: string(r[3]) })),
    buckets: rows(i32(Section.Buckets), 8, (r) => ({
      layer: r[0], color: r[1], lineweight: r[2], first: r[3], count: r[4], firstChunk: r[5], chunkCount: r[6], level: r[7],
    })),
    segments: f32(Section.Segments),
    chunks: u32(Section.Chunks),
    chunkBoxes: f32(Section.ChunkBoxes),
    fills: rows(i32(Section.Fills), 5, (r) => ({ layer: r[0], color: r[1], first: r[2], count: r[3], level: r[4] })),
    triangles: f32(Section.Triangles),
    points: f32(Section.Points),
    pointLayers: i32(Section.PointLayers),
    pointLevels: i32(Section.PointLevels),
    curves: f64(Section.Curves),
    curveRuns: i32(Section.CurveRuns),
    texts: {
      count: i32(Section.TextAttributes).length / TEXT_ATTRIBUTES,
      geometry: f32(Section.TextGeometry),
      attributes: i32(Section.TextAttributes),
      paragraphs: f64(Section.Paragraphs),
      runs: i32(Section.Runs),
      string,
    },
  };
}
