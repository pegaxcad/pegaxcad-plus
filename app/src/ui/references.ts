/** Projedeki referansların açık hali: çekirdeğe verilir, çizimi ve görüntüleri alınır, diskteki değişiklik gözlenir. */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Drawing } from "../drawing/wire";
import { NO_REFERENCES, type References } from "../render/underlay";
import { referencesView, refsJob, type Attached, type P2, type RefRow } from "./api";

/** Diske bakma aralığı, ms. */
const WATCH = 3000;
const NONE: readonly Attached[] = [];
const EMPTY = { of: -1, rows: [] as RefRow[], drawing: null as Drawing | null, images: new Map<number, HTMLImageElement>() };

const load = async (id: number) => {
  const image = new Image();
  image.src = `data:image/jpeg;base64,${await refsJob<string>({ do: "picture", id })}`;
  await image.decode();
  return image;
};

export function useReferences({ list = NONE, crs, shifts, base, opened, on, onError }: {
  list: readonly Attached[] | undefined; crs: number; shifts: readonly number[]; /** proje dosyası */ base: string; /** açık çizimin numarası */ opened: number; on: boolean; onError(e: unknown): void;
}) {
  const [held, setHeld] = useState(EMPTY);
  const [changed, setChanged] = useState<number[]>([]);
  const [round, setRound] = useState(0);
  const again = useRef(new Set<number>());
  /** istekler sırayla: çekirdek listeyi bir kerede kurar */
  const line = useRef<Promise<unknown>>(Promise.resolve());
  const last = useRef({ of: -1, shape: "", pictures: new Map<string, HTMLImageElement>() });
  const any = list.length > 0;
  const key = JSON.stringify([list, crs, shifts, base, opened, on]);
  useEffect(() => {
    if (!on || (!any && last.current.of !== opened)) return setHeld(EMPTY), void setChanged([]);
    let live = true;
    line.current = line.current.then(async () => {
      if (!live) return;
      const reload = [...again.current];
      again.current.clear();
      const rows = await refsJob<RefRow[]>({ do: "set", list, crs, shifts, base: base || null, reload });
      const was = last.current;
      if (was.of !== opened) was.pictures.clear();
      const shape = JSON.stringify([list.map((r) => [r.id, r.path, r.crs, r.page, r.place, r.clip, r.inverse]), crs, shifts, rows.map((r) => [r.file, r.state === "failed", r.count])]);
      const fresh = was.of !== opened || was.shape !== shape || reload.length > 0;
      if (reload.length) for (const k of was.pictures.keys()) if (reload.includes(Number(k.split("|")[0]))) was.pictures.delete(k);
      const drawing = fresh ? (rows.some((r) => r.layers) ? await referencesView() : null) : undefined;
      const images = new Map<number, HTMLImageElement>();
      for (const r of rows) {
        if (!r.size) continue;
        const k = `${r.id}|${r.file}|${list.find((a) => a.id === r.id)?.page}`;
        const image = was.pictures.get(k) ?? (await load(r.id));
        was.pictures.set(k, image);
        images.set(r.id, image);
      }
      if (!live) return void reload.forEach((id) => again.current.add(id));
      last.current = { of: opened, shape, pictures: was.pictures };
      setHeld((h) => ({ of: opened, rows, drawing: drawing === undefined ? h.drawing : drawing, images }));
      setChanged(rows.filter((r) => r.state === "changed").map((r) => r.id));
    }).catch(onError);
    return () => void (live = false);
  }, [key, round]);

  useEffect(() => {
    if (!on || !any) return;
    const timer = setInterval(() => {
      if (document.hidden) return;
      line.current = line.current.then(() => refsJob<number[]>({ do: "check" }).then((ids) => setChanged((was) => (was.join() === ids.join() ? was : ids)), () => {}));
    }, WATCH);
    return () => clearInterval(timer);
  }, [on, any]);

  const reload = useCallback((ids: readonly number[]) => {
    ids.forEach((id) => again.current.add(id));
    setRound((n) => n + 1);
  }, []);

  const now = held.of === opened ? held : EMPTY;
  const shown = useMemo((): References => {
    if (!now.rows.length) return NO_REFERENCES;
    const by = new Map(list.map((r) => [String(r.id), r]));
    const visible = (now.drawing?.layers ?? []).map((l) => {
      const cut = l.name.indexOf("|");
      const r = by.get(l.name.slice(0, cut));
      return !!r?.visible && l.visible && !r.hidden?.includes(l.name.slice(cut + 1));
    });
    const seen = now.rows.filter((r) => by.get(String(r.id))?.visible);
    const pictures = seen.flatMap((r) => {
      const [of, image] = [by.get(String(r.id))!, now.images.get(r.id)];
      return image && r.corners ? [{ image, corners: r.corners, clip: of.clip ?? [], inverse: of.inverse, alpha: of.alpha }] : [];
    });
    const points: P2[] = seen.flatMap((r) => (r.box ? [[r.box[0], r.box[1]], [r.box[2], r.box[3]]] as P2[] : r.corners ? [...r.corners, [r.corners[1][0] + r.corners[2][0] - r.corners[0][0], r.corners[1][1] + r.corners[2][1] - r.corners[0][1]] as P2] : []));
    const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
    return { drawing: now.drawing, visible, pictures, box: points.length ? { x0: Math.min(...xs), y0: Math.min(...ys), x1: Math.max(...xs), y1: Math.max(...ys) } : null };
  }, [now, list]);
  return { rows: now.rows, changed, shown, reload };
}
