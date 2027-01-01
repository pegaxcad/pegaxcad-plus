import { searchKey } from "../i18n";
import type { IconName } from "./icons";

/** Menüden, şeritten, sağ tıktan, aramadan, kısayoldan ve komut satırından çalışan iş. Hepsi aynı kayıttır. */
export interface Command {
  /** değişmez kimlik: kısayol, makro ve kullanım sayısı bununla saklanır */
  id: string;
  title: string;
  /** öteki dildeki adı; komut satırı ikisini de tanır */
  other: string;
  /** şeritteki kısa yazısı: modülü açıkken adı gibi yazılır */
  label?: string;
  /** aramada başka adları */
  names?: string;
  /** kısa adları, boşlukla ayrılmış: "co cp" */
  short?: string;
  hint?: string;
  /** kısayolu; birden çoksa boşlukla ayrılmış */
  keys?: string;
  /** açık/kapalı durumu olan iş */
  on?: boolean;
  disabled?: boolean;
  /** tam ekran hesap ekranlarında da kısayoluyla çalışır */
  anywhere?: boolean;
  /** aynı adlı işlerin sırası: 0 açık modülün işi, 1 genel iş, 2 başka modülün işi */
  far?: number;
  /** boş Enter'la yinelenmez: geri alma, seçme, görünüm */
  silent?: boolean;
  /** şeritteki çizimi */
  icon?: IconName;
  run(): void;
}
/** Menünün içinde açılan öbek. */
export interface Submenu { title: string; sub: Command[] }
export type Item = Command | Submenu | null;
export interface Menu {
  title: string;
  /** null: ayırıcı */
  items: Item[];
}
export const commandsOf = (menus: readonly Menu[]) => menus.flatMap((m) => m.items.flatMap((c) => (!c ? [] : "sub" in c ? c.sub : [c])));

const bare = (s: string) => searchKey(s.replace(/…$/, ""));
const aliases = (c: Command) => c.short?.toLowerCase().split(" ").filter(Boolean) ?? [];
/** Aranan adlar: başlık önce. */
const words = (c: Command) => [bare(c.title), bare(c.other), ...aliases(c), ...(c.names?.split(" ").map(bare) ?? [])];

/** İki sözcük arasındaki en az harf değişikliği (yer değiştiren komşu harfler bir sayılır); `most`'u aşarsa sonsuz. */
export function misspelled(a: string, b: string, most: number): number {
  if (Math.abs(a.length - b.length) > most) return Infinity;
  let [before, row] = [[] as number[], Array.from({ length: b.length + 1 }, (_, j) => j)];
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      const same = a[i - 1] === b[j - 1];
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (same ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) next[j] = Math.min(next[j], before[j - 2] + 1);
    }
    [before, row] = [row, next];
  }
  return row[b.length] <= most ? row[b.length] : Infinity;
}

/** Eşleşmenin sırası: 0 tam ad, 1 başlığın başı, 2 öteki adların başı, 3 içinde geçen, 4+ yazım yanlışı; eşleşmezse sonsuz. */
function rank(c: Command, q: string): number {
  const w = words(c);
  if (w.includes(q)) return 0;
  const at = w.findIndex((s) => s.startsWith(q));
  if (at === 0) return 1;
  if (at > 0) return 2;
  const text = `${w.join(" ")} ${searchKey(c.hint ?? "")}`;
  if (q.split(/\s+/).every((s) => text.includes(s))) return 3;
  if (q.length < 3) return Infinity;
  const most = q.length < 5 ? 1 : 2;
  return 4 + Math.min(...w.map((s) => misspelled(q, s, most)));
}

/** Bütün sözcükleri geçen işler; adı yazılanla başlayanlar önce. */
export function search<T extends Command>(all: readonly T[], query: string): T[] {
  const q = searchKey(query).trim();
  if (!q) return [...all];
  return all.map((c) => ({ c, rank: rank(c, q) })).filter((f) => f.rank < Infinity).sort((a, b) => a.rank - b.rank).map((f) => f.c);
}
/** Tamamlama listesi: önce eşleşme, eşitlikte en çok kullanılan. `sure`: Enter ilk öneriyi çalıştırabilir. */
export function suggest(all: readonly Command[], text: string, uses: Readonly<Record<string, number>>, most = 8): { list: Command[]; sure: boolean } {
  const q = searchKey(text).trim();
  if (!q) return { list: [], sure: false };
  const found = all.map((c) => ({ c, rank: rank(c, q) })).filter((f) => f.rank < Infinity && !f.c.disabled);
  // tam adla bulunan, menü sırasına göre ilki (`named` ile aynı) başta kalır
  const first = named(all, text);
  found.sort((a, b) => Number(b.c === first) - Number(a.c === first) || a.rank - b.rank || (a.c.far ?? 1) - (b.c.far ?? 1) || (uses[b.c.id] ?? 0) - (uses[a.c.id] ?? 0));
  return { list: found.slice(0, most).map((f) => f.c), sure: !!found.length && found[0].rank <= 2 };
}

/** Yazılan tam ad. Sıra: kısa ad, şimdiki dildeki başlık, öteki dildeki başlık, başka adlar. */
export function named(all: readonly Command[], text: string): Command | null {
  const q = bare(text.trim());
  if (!q) return null;
  const near = all.toSorted((a, b) => (a.far ?? 1) - (b.far ?? 1));
  return near.find((c) => aliases(c).includes(q)) ?? near.find((c) => bare(c.title) === q || (c.far === 0 && !!c.label && bare(c.label) === q)) ?? near.find((c) => bare(c.other) === q) ?? near.find((c) => words(c).includes(q)) ?? null;
}
