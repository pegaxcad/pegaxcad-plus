import { toWorld, projector, type View } from "../drawing/view";

/** Web Mercator karosu; kenarı 256 piksel. */
const SIZE = 256;
const MAX_ZOOM = 19;
/** Pencerede en çok karo. */
const MOST = 120;
/** Karonun kenarı bu kadar parçaya bölünüp yerine oturtulur: izdüşüm farkı parça içinde pikselin altında kalır. */
const CELLS = 2;

export interface TileSource { url: string; /** kaynağın istediği anma */ credit: string }

const tileX = (lon: number, z: number) => ((lon + 180) / 360) * 2 ** z;
const tileY = (lat: number, z: number) => {
  const r = (lat * Math.PI) / 180;
  return ((1 - Math.asinh(Math.tan(r)) / Math.PI) / 2) * 2 ** z;
};
const lonOf = (x: number, z: number) => (x / 2 ** z) * 360 - 180;
const latOf = (y: number, z: number) => (Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / 2 ** z))) * 180) / Math.PI;

/** Enlem, boylam → çizim koordinatı ve tersi, topluca (`pegax_crs::points`). */
export type Convert = (inverse: boolean, points: number[]) => Promise<number[]>;

interface Tile { image: HTMLImageElement; ready: boolean; /** köşelerin çizim koordinatı: (CELLS+1)² nokta, satır satır */ at: number[] | null }

/** Arka plan haritası: karolar çizimin koordinat sistemine nokta nokta çevrilen köşelerine oturtulur. */
export class MapPainter {
  private readonly tiles = new Map<string, Tile>();
  private readonly wanted = new Map<number, { key: string; list: string[] }>();
  private epoch = 0;

  constructor(private readonly source: TileSource, private readonly convert: Convert, private readonly changed: () => void) {}

  get credit() {
    return this.source.credit;
  }
  destroy() {
    this.epoch++;
    this.tiles.clear();
  }

  /** Pencerenin haritası; `ctx` CSS pikselindedir, görünüm 0,0'da. */
  draw(ctx: CanvasRenderingContext2D, v: View, pane: number) {
    void this.want(v, pane);
    const list = this.wanted.get(pane)?.list ?? [];
    const at = projector(v);
    for (const key of list) {
      const t = this.tiles.get(key);
      if (!t?.ready || !t.at) continue;
      const n = CELLS + 1;
      const p = (i: number, j: number) => at(t.at![2 * (j * n + i)], t.at![2 * (j * n + i) + 1]);
      const s = t.image.naturalWidth / CELLS;
      for (let j = 0; j < CELLS; j++)
        for (let i = 0; i < CELLS; i++) {
          const [a, b, c] = [p(i, j), p(i + 1, j), p(i, j + 1)];
          ctx.save();
          ctx.transform((b[0] - a[0]) / s, (b[1] - a[1]) / s, (c[0] - a[0]) / s, (c[1] - a[1]) / s, a[0], a[1]);
          // komşu parçalar arasında ince çizgi kalmasın
          const e = 0.5;
          const [x, y] = [i * s, j * s];
          ctx.drawImage(t.image, x, y, s, s, 0, 0, s + e, s + e);
          ctx.restore();
        }
    }
  }
  /** Görünümün bütün karoları geldi mi? */
  complete(pane: number) {
    const w = this.wanted.get(pane);
    return !!w && w.list.length > 0 && w.list.every((k) => this.tiles.get(k)?.ready && this.tiles.get(k)?.at);
  }

  /** Görünümün haritası resim olarak (pafta için); karolar gelmezse `null`. */
  static async snapshot(source: TileSource, convert: Convert, v: View, wait = 20000): Promise<string | null> {
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [Math.round(v.width), Math.round(v.height)];
    const ctx = canvas.getContext("2d")!;
    const until = performance.now() + wait;
    let wake = () => {};
    const painter = new MapPainter(source, convert, () => wake());
    try {
      painter.draw(ctx, v, 0);
      while (!painter.complete(0)) {
        const left = until - performance.now();
        if (left <= 0) return null;
        await new Promise<void>((done) => ((wake = done), setTimeout(done, Math.min(left, 200))));
      }
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      painter.draw(ctx, v, 0);
      return canvas.toDataURL("image/jpeg", 0.85).split(",")[1];
    } finally {
      painter.destroy();
    }
  }

  private async want(v: View, pane: number) {
    const key = [v.x, v.y, v.scale, v.turn, v.width, v.height].join();
    const old = this.wanted.get(pane);
    if (old?.key === key) return;
    const list = old?.list ?? [];
    this.wanted.set(pane, { key, list });
    const epoch = this.epoch;
    const corners = [[0, 0], [1, 0], [1, 1], [0, 1], [0.5, 0], [0.5, 1], [0, 0.5], [1, 0.5]].flatMap(([i, j]) => {
      const p = toWorld(v, v.left + i * v.width, v.top + j * v.height);
      return [p.x, p.y];
    });
    const g = await this.convert(true, corners).catch(() => []);
    if (epoch !== this.epoch || this.wanted.get(pane)?.key !== key) return;
    const [lat, lon] = [0, 1].map((k) => g.filter((_, i) => i % 2 === k));
    if (!g.length || g.some((x) => !Number.isFinite(x)) || lat.some((x) => Math.abs(x) > 85) || lon.some((x) => Math.abs(x) > 180)) return void this.wanted.set(pane, { key, list: [] });
    // karo pikseli ekran pikselinden büyük olmayacak yakınlık
    const mid = ((lat[0] + lat[2]) / 2) * (Math.PI / 180);
    const metre = (2 * Math.PI * 6378137 * Math.cos(mid)) / SIZE;
    let z = Math.min(MAX_ZOOM, Math.max(0, Math.ceil(Math.log2(metre * v.scale * devicePixelRatio) - 0.3)));
    let [x0, x1, y0, y1] = [0, 0, 0, 0];
    for (; ; z--) {
      [x0, x1] = [Math.floor(tileX(Math.min(...lon), z)), Math.floor(tileX(Math.max(...lon), z))];
      [y0, y1] = [Math.floor(tileY(Math.max(...lat), z)), Math.floor(tileY(Math.min(...lat), z))];
      if ((x1 - x0 + 1) * (y1 - y0 + 1) <= MOST || z === 0) break;
    }
    const keys: string[] = [];
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) keys.push(`${z}/${x}/${y}`);
    const fresh = keys.filter((k) => !this.tiles.has(k));
    for (const k of fresh) {
      const [z, x, y] = k.split("/");
      const image = new Image();
      image.crossOrigin = "anonymous";
      const tile: Tile = { image, ready: false, at: null };
      image.onload = () => {
        tile.ready = true;
        if (epoch === this.epoch) this.changed();
      };
      image.src = this.source.url.replace("{z}", z).replace("{x}", x).replace("{y}", y);
      this.tiles.set(k, tile);
    }
    // yeni karolar yerini bulana dek eskiler kalır
    this.wanted.set(pane, { key, list: [...list.filter((k) => !keys.includes(k)).slice(-MOST), ...keys] });
    if (fresh.length) {
      const nodes = fresh.flatMap((k) => {
        const [z, x, y] = k.split("/").map(Number);
        return Array.from({ length: (CELLS + 1) ** 2 }, (_, i) => [latOf(y + Math.floor(i / (CELLS + 1)) / CELLS, z), lonOf(x + (i % (CELLS + 1)) / CELLS, z)]).flat();
      });
      const at = await this.convert(false, nodes).catch(() => []);
      const per = 2 * (CELLS + 1) ** 2;
      fresh.forEach((k, i) => {
        const p = at.slice(i * per, (i + 1) * per);
        const t = this.tiles.get(k);
        if (t && p.length === per && p.every(Number.isFinite)) t.at = p;
      });
    }
    if (epoch !== this.epoch || this.wanted.get(pane)?.key !== key) return;
    this.wanted.set(pane, { key, list: keys });
    for (const k of this.tiles.keys()) if (this.tiles.size > 4 * MOST && ![...this.wanted.values()].some((w) => w.list.includes(k))) this.tiles.delete(k);
    this.changed();
  }
}

