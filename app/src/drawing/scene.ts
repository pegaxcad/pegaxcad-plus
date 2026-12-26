/** Üç boyutlu görünümün ikili verisi (`pegax_terrain::scene::Scene::encode`; ikisi birlikte değişir). */
export const Part = { ground: 0, reference: 1, platform: 2, cut: 3, fill: 4, drive: 5, sewer: 6, storm: 7, water: 8, manhole: 9, lines: 10, marks: 11, difference: 12, faces: 13, edges: 14, building: 15 } as const;

export interface Mesh {
  part: number;
  /** 0xAARRGGBB; çizgilerde (`lines`, `marks`, `edges`), yüzeyde yazılmışsa türünün rengi yerine */
  color: number;
  /** yerel x, y, z */
  points: Float32Array<ArrayBuffer>;
  index: Uint32Array<ArrayBuffer>;
  /** noktaların değerleri: `difference`'ta zemin − karşılaştırma */
  values?: Float32Array<ArrayBuffer>;
}
export interface Scene {
  origin: [number, number, number];
  /** yolun başındaki istasyon ve boyu; yol yoksa boy 0 */
  road: [number, number];
  /** çizimin bir bölümü büyüklüğü yüzünden serilmedi */
  partial: boolean;
  /** yükseltilen ve altında zemin olmadığı için atlanan yapı */
  buildings: [number, number];
  /** farkın en büyük mutlak değeri; fark istenmediyse 0 */
  most: number;
  meshes: Mesh[];
  /** zemin ile yolun sınırı: en küçük ve en büyük köşe, yerel */
  min: [number, number, number];
  max: [number, number, number];
}

/** Yüzey kurulmadıysa null. */
export function decodeScene(b: ArrayBuffer): Scene | null {
  if (!b.byteLength) return null;
  const head = new Float64Array(b, 0, 5);
  const [count, partial, raised, skipped] = new Uint32Array(b, 40, 4);
  const meshes: Mesh[] = [];
  const [min, max] = [[Infinity, Infinity, Infinity], [-Infinity, -Infinity, -Infinity]];
  let most = 0;
  for (let at = 56, i = 0; i < count; i++) {
    const [part, color, n, k, w] = new Uint32Array(b, at, 5);
    at += 20;
    const points = new Float32Array(b, at, 3 * n);
    const index = new Uint32Array(b, at + 12 * n, k);
    const values = w ? new Float32Array(b, at + 12 * n + 4 * k, w) : undefined;
    at += 12 * n + 4 * (k + w);
    for (const v of values ?? []) most = Math.max(most, Math.abs(v));
    meshes.push({ part, color, points, index, values });
    if (part > Part.fill || part === Part.reference) continue;
    for (let j = 0; j < points.length; j++) {
      const c = j % 3;
      if (points[j] < min[c]) min[c] = points[j];
      if (points[j] > max[c]) max[c] = points[j];
    }
  }
  return { origin: [head[0], head[1], head[2]], road: [head[3], head[4]], partial: !!partial, buildings: [raised, skipped], most, meshes, min: min as Scene["min"], max: max as Scene["max"] };
}
