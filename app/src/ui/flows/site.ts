/** Modül komutlarının programla bağı: arazi ayarları, proje modülleri, çizim. Komut bunlardan başkasına dokunmaz. */
import type { ResultOf } from "../ResultPanel";
import type { Change, EditState, Modules, P2, Road, TerrainReport, TerrainSettings } from "../api";
import type { Sketch } from "../Canvas";
import { Cancelled, type Io } from "../flow";

/** Özellikler'de gösterilen modül nesnesi. */
export type Thing =
  | { kind: "surface" | "road"; id: number }
  /** yatay ve düşey some */
  | { kind: "pi" | "pvi"; id: number; at: number }
  | { kind: "dig"; stage: number; at: number }
  | { kind: "node" | "pipe"; net: "sewer" | "storm" | "water"; at: P2 }
  | { kind: "junction"; at: P2 };

export interface Site {
  /** Arazi ayarları; yazılı bir değer geçersizse akış durur. */
  terrain(): Promise<TerrainSettings>;
  /** Ayarları koyar, hesabı bekler. `again`: ayar değişmese de (çizim değişti) hesaplanır. */
  put(s: TerrainSettings, again?: boolean): Promise<TerrainReport | null>;
  /** çalışılan yolun son hesabı */
  road(): Road | null;
  /** son hesap ve onun ayarları; hesap yoksa null */
  report(): TerrainReport | null;
  now(): TerrainSettings | null;
  modules(): Modules;
  set<K extends keyof Modules>(k: K, v: Modules[K]): void;
  /** Çizim düzenlemesi. */
  edit(c: Change): Promise<EditState>;
  /** Çizime yazan modül işi; bitince ekran yenilenir. */
  task<T>(f: () => Promise<T>): Promise<T>;
  visible(): readonly boolean[];
  layer(): string;
  layers(): readonly string[];
  /** bir ekran pikselinin boyu, m */
  pixel(): number;
  select(ids: readonly number[]): void;
  show(t: Thing | null): void;
  thing(): Thing | null;
  /** Yüzey planda görünsün. */
  showSurface(): void;
  /** Komutun penceresi (tablo, denetim, çıktı). */
  window(id: string): void;
  /** Sonuç penceresi; işlev verilirse hesap yenilendikçe yeniden kurulur. */
  result(r: ResultOf): void;
  /** Yer görünmüyorsa görünüme gelir. */
  reveal(p: P2): void;
  /** Tıklanan yerdeki modül nesnesi. */
  pick(p: P2): Thing | null;
  /** Sağ tıklanan yer: komutun ilk tıklaması; bir kez kullanılır. */
  at: P2 | null;
  /** Son girilen değerler: bir sonraki komutun varsayılanı. */
  last: Record<string, number | string>;
}
export type SiteFlow = (io: Io, site: Site) => Promise<unknown>;

/** İmleç gezerken Rust'a sorulan önizleme: aynı anda tek istek, sonuç son yerin. */
export function follow<T>(io: Io, ask: (p: P2) => Promise<T | null>, draw: (v: T, p: P2) => Sketch, still: () => Sketch | null = () => null): void {
  let [busy, seen, have] = [false, null as P2 | null, null as { v: T; p: P2 } | null];
  const run = async () => {
    if (busy) return;
    busy = true;
    try {
      while (seen && seen !== have?.p) {
        const p: P2 = seen;
        const v = await ask(p).catch(() => null);
        if (v === null) {
          have = null;
          if (seen === p) break;
        } else have = { v, p };
        io.repaint();
      }
    } finally {
      busy = false;
    }
  };
  io.draw((p) => {
    const base = still() ?? { shapes: [], marks: [] };
    if (!p) return base;
    if (!seen || seen[0] !== p[0] || seen[1] !== p[1]) {
      seen = p;
      void run();
    }
    const s = have && draw(have.v, p);
    return s ? { shapes: [...base.shapes, ...s.shapes], marks: [...base.marks, ...s.marks] } : base;
  });
}
/** Art arda çağrılan işin yalnız sonuncusu: önizleme isteği. */
export function latest<A, T>(f: (a: A) => Promise<T>, done: (v: T) => void): (a: A) => void {
  let [busy, next] = [false, null as { a: A } | null];
  return (a) => {
    next = { a };
    if (busy) return;
    busy = true;
    void (async () => {
      while (next) {
        const { a } = next;
        next = null;
        const v = await f(a).catch((e) => (e instanceof Cancelled ? undefined : undefined));
        if (v !== undefined && !next) done(v);
      }
      busy = false;
    })();
  };
}
/** Bitene kadar yinelenen adımlar: `U` son adımı geri alır. */
export class Rounds<T> {
  private past: T[] = [];
  get some() {
    return this.past.length > 0;
  }
  push(v: T) {
    this.past.push(v);
  }
  pop() {
    return this.past.pop();
  }
}
