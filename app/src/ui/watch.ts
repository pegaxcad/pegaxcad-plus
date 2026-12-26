/** Kritik ayar izleyicisi: değişince ne olduğunu söyler, tek tıkla eskisine döndürür. */
import { useEffect, useRef, useState } from "react";

export interface Watched {
  key: string;
  /** ayarın adı */
  title: string;
  /** değerin ekrandaki yazısı */
  text(v: unknown): string;
  /** `undefined`: daha okunmadı */
  value: unknown;
  /** eski değeri yerine koyar */
  restore(v: unknown): void;
}
export interface Changed { key: string; from: unknown; to: unknown }

/**
 * `scope` değişince (başka sekme, yeni dosya) yalnız yeni değerler öğrenilir. Aynı ayar arka arkaya değişirse ilk değere dönülür; ilk
 * değerine gelen ayarın bildirimi kalkar.
 */
export function useWatch(scope: string, list: readonly Watched[], on: boolean) {
  const [changes, setChanges] = useState<Changed[]>([]);
  const last = useRef({ scope: "", values: new Map<string, unknown>() });
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  const key = JSON.stringify(list.map((w) => [w.key, w.value ?? null]));
  useEffect(() => {
    const was = last.current;
    last.current = { scope, values: new Map(list.map((w) => [w.key, w.value])) };
    if (was.scope !== scope || !on) return setChanges([]);
    setChanges((before) => {
      let next = before;
      for (const w of list) {
        const old = was.values.get(w.key);
        // henüz okunmamış değer değişmiş sayılmaz
        if (old === undefined || w.value === undefined) continue;
        if (same(old, w.value)) continue;
        const first = next.find((c) => c.key === w.key);
        const from = first ? first.from : old;
        next = next.filter((c) => c.key !== w.key);
        if (!same(from, w.value)) next = [...next, { key: w.key, from, to: w.value }];
      }
      return next;
    });
  }, [scope, key, on]);
  return {
    changes,
    back: (c: Changed) => list.find((w) => w.key === c.key)?.restore(c.from),
    dismiss: () => setChanges([]),
  };
}
