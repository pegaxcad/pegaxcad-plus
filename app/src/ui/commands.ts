import { searchKey } from "../i18n";

/** Menüden, şeritten, aramadan ve komut satırından çalışan iş. */
export interface Command {
  title: string;
  /** komut satırında ve aramada başka adları */
  names?: string;
  hint?: string;
  /** kısayolu */
  keys?: string;
  /** açık/kapalı durumu olan iş */
  on?: boolean;
  disabled?: boolean;
  run(): void;
}
export interface Menu {
  title: string;
  /** null: ayırıcı */
  items: (Command | null)[];
}

const words = (c: Command) => [c.title, ...(c.names?.split(" ") ?? [])].map((s) => searchKey(s.replace(/…$/, "")));

/** Bütün sözcükleri geçen işler; adı yazılanla başlayanlar önce. */
export function search(all: readonly Command[], query: string): Command[] {
  const q = searchKey(query).split(/\s+/).filter(Boolean);
  if (!q.length) return [...all];
  const found = all.flatMap((c) => {
    const w = words(c);
    const text = [...w, searchKey(c.hint ?? "")].join(" ");
    if (!q.every((s) => text.includes(s))) return [];
    const at = w.findIndex((s) => s.startsWith(q[0]));
    return [{ c, rank: w.includes(q.join(" ")) ? 0 : at === 0 ? 1 : at > 0 ? 2 : 3 }];
  });
  return found.sort((a, b) => a.rank - b.rank).map((f) => f.c);
}

/** Komut satırına yazılan ad: tam eşleşen, yoksa adı öyle başlayan tek iş. */
export function named(all: readonly Command[], text: string): Command | null {
  const q = searchKey(text.trim());
  const exact = all.find((c) => words(c).includes(q));
  if (exact || q.length < 3) return exact ?? null;
  const start = all.filter((c) => words(c).some((w) => w.startsWith(q)));
  return start.length === 1 ? start[0] : null;
}
