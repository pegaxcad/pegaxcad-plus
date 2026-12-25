/** İşlem günlüğü: çizimin geçmişindeki adımlar, geri almalar, kayıtlar. Projede saklanır; kendisi kaydedilecek bir değişiklik değildir. */
import { useEffect, useRef } from "react";
import { editHistory, type Act, type History } from "./api";

/** Projede kalan en çok satır; eskiler düşer. */
const MOST = 5000;
export const grown = (l: readonly Act[], ...more: Act[]) => [...l, ...more].slice(-MOST);

/** İki bakış arasındaki işler. Geçmiş yalnız sonundan değişir: ortak baş kısım kalır. */
export function between(was: History, now: History, at: number, who: string): Act[] {
  let same = 0;
  while (same < was.at && same < now.at && was.steps[same].id === now.steps[same].id) same++;
  const out: Act[] = [];
  if (was.at > same) out.push({ at, who, cmd: "undo", count: was.at - same });
  const known = new Set(was.steps.map((s) => s.id));
  let redone = 0;
  for (const s of now.steps.slice(same, now.at)) {
    if (known.has(s.id)) redone++;
    else out.push({ at, who, cmd: s.cmd, ...(s.count && { count: s.count }), ...(s.name && { name: s.name }) });
  }
  if (redone) out.push({ at, who, cmd: "redo", count: redone });
  return out;
}

/** Çizim değiştikçe günlüğe ekler. `opened`: açık çizimin numarası. */
export function useJournal(opened: number, revision: number, on: boolean, who: string, add: (acts: Act[]) => void) {
  const last = useRef({ opened: -1, history: null as History | null });
  const line = useRef<Promise<unknown>>(Promise.resolve());
  const latest = useRef({ opened, who, add });
  latest.current = { opened, who, add };
  useEffect(() => {
    if (!on) return;
    line.current = line.current.then(async () => {
      const h = await editHistory();
      if (latest.current.opened !== opened) return;
      const was = last.current;
      last.current = { opened, history: h };
      if (was.opened !== opened || !was.history) return;
      const acts = between(was.history, h, Date.now(), latest.current.who);
      if (acts.length) latest.current.add(acts);
    }).catch(() => {});
  }, [opened, revision, on]);
  /** bekleyen adımlar yazılınca biter */
  return useRef(() => line.current).current;
}
