/** Modül komutunu koşan yer: Esc'de çizim ve proje başlangıçtaki haline döner, bitince bütünü tek adımda geri alınır. */
import { useRef, useState, type RefObject } from "react";
import { change, type Change, type EditState, type Modules, type P2, type TerrainSettings } from "../api";
import type { CanvasHandle } from "../Canvas";
import type { EditHandle } from "../EditPanel";
import { Cancelled } from "../flow";
import type { Result } from "../ResultPanel";
import type { TerrainHandle } from "../TerrainPanel";
import type { Site, SiteFlow, Thing } from "./site";
import { t } from "../../i18n";

interface State { revision: number; /** null: araziye dokunulmadı */ work: TerrainSettings | null; modules: Partial<Modules> }
interface Step { before: State; after: State }
interface Trail { steps: Step[]; at: number }
interface Options {
  tab: number;
  revision: number;
  now: RefObject<{ modules: Modules; opened: number; layer: string }>;
  editPanel: RefObject<EditHandle | null>;
  terrainPanel: RefObject<TerrainHandle | null>;
  canvas: RefObject<CanvasHandle | null>;
  run(c: Change): Promise<EditState>;
  refresh(): Promise<void>;
  setModules(f: (m: Modules) => Modules): void;
  thing: RefObject<Thing | null>;
  onThing(t: Thing | null): void;
  onSurface(): void;
  onWindow(id: string): void;
  onResult(r: Result): void;
  visible(): readonly boolean[];
  layers(): readonly string[];
  /** çizim ekranı açık değilse açar */
  onStart(): void;
}
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const LAST = "sonDegerler";

export function useFlows(o: Options) {
  const live = useRef(o);
  live.current = o;
  const trails = useRef(new Map<number, Trail>());
  const [, turn] = useState(0);
  const end = useRef<Promise<unknown>>(Promise.resolve());
  const running = useRef("");
  /** biten komutun Özellikler'de göstereceği */
  const shown = useRef<Thing | null | undefined>(undefined);
  /** biten komutun seçili bırakacağı nesneler */
  const picked = useRef<number[]>([]);
  const last = useRef<Record<string, number | string> | null>(null);
  const trail = () => {
    const { tab } = live.current;
    if (!trails.current.has(tab)) trails.current.set(tab, { steps: [], at: 0 });
    return trails.current.get(tab)!;
  };
  const revisionNow = async () => (await change({ cmd: "state" })).revision;

  /** Komutun dokunduklarını izleyen bağ. */
  const siteFor = (at: P2 | null = null) => {
    const from = { revision: null as number | null, work: null as TerrainSettings | null, modules: {} as Partial<Modules> };
    let mods = live.current.now.current.modules;
    const mark = async () => void (from.revision ??= await revisionNow());
    const terrain = async () => {
      const s = await live.current.terrainPanel.current?.settings();
      if (!s) throw t("flBadSettings");
      from.work ??= s;
      return s;
    };
    last.current ??= JSON.parse(localStorage.getItem(LAST) ?? "{}") as Record<string, number | string>;
    const site: Site = {
      terrain,
      async put(s, again) {
        await mark();
        await terrain();
        return live.current.terrainPanel.current!.put(s, again);
      },
      road: () => live.current.terrainPanel.current?.road() ?? null,
      modules: () => mods,
      set(k, v) {
        if (!(k in from.modules)) from.modules[k] = mods[k];
        mods = { ...mods, [k]: v };
        live.current.setModules((m) => ({ ...m, [k]: v }));
      },
      async edit(c) {
        await mark();
        return live.current.run(c);
      },
      async task(f) {
        await mark();
        const v = await f();
        await live.current.refresh();
        return v;
      },
      visible: () => live.current.visible(),
      layer: () => live.current.now.current.layer,
      layers: () => live.current.layers(),
      pixel: () => live.current.canvas.current?.pixel() ?? 1,
      select: (ids) => void (picked.current = [...ids]),
      show: (x) => {
        if (running.current) shown.current = x;
        live.current.onThing(x);
      },
      thing: () => live.current.thing.current,
      showSurface: () => live.current.onSurface(),
      window: (id) => live.current.onWindow(id),
      result: (r) => live.current.onResult(r),
      last: last.current,
      at,
    };
    /** Biten komut: çizim adımları birleşir, projedeki değişiklik adım olur. */
    const keep = async (title: string) => {
      localStorage.setItem(LAST, JSON.stringify(last.current));
      const work = from.work && (await live.current.terrainPanel.current!.settings());
      const moved = !!work && !same(work, from.work);
      const keys = (Object.keys(from.modules) as (keyof Modules)[]).filter((k) => !same(from.modules[k], mods[k]));
      let revision = await revisionNow();
      if (from.revision !== null && revision !== from.revision) revision = (await live.current.run({ cmd: "merge", from: from.revision, done: { cmd: "module", count: 0, value: null, name: title } })).revision;
      if (!moved && !keys.length) return;
      const some = (m: Partial<Modules>) => Object.fromEntries(keys.map((k) => [k, m[k]])) as Partial<Modules>;
      const q = trail();
      q.steps = [...q.steps.slice(0, q.at), { before: { revision: from.revision ?? revision, work: moved ? from.work : null, modules: some(from.modules) }, after: { revision, work: moved ? work : null, modules: some(mods) } }];
      q.at = q.steps.length;
      turn((n) => n + 1);
    };
    /** Bırakılan komut: her şey başlangıçtaki haline. */
    const drop = async () => {
      await restore({ revision: from.revision ?? (await revisionNow()), work: from.work, modules: from.modules });
    };
    return { site, keep, drop };
  };
  const restore = async (to: State) => {
    const drawn = (await revisionNow()) !== to.revision;
    if (drawn) await live.current.run({ cmd: "goto", revision: to.revision });
    if (Object.keys(to.modules).length) live.current.setModules((m) => ({ ...m, ...to.modules }));
    if (to.work) await live.current.terrainPanel.current?.put(to.work, drawn);
  };

  /** Komutu koşar; bittiyse doğru, bırakıldıysa yanlış. */
  const start = async (id: string, title: string, f: SiteFlow, at: P2 | null = null): Promise<boolean> => {
    const { editPanel } = live.current;
    if (running.current) {
      editPanel.current?.choose("select");
      await end.current;
    }
    live.current.onStart();
    running.current = id;
    shown.current = undefined;
    picked.current = [];
    turn((n) => n + 1);
    const { opened } = live.current.now.current;
    const { site, keep, drop } = siteFor(at);
    const job = (async () => {
      const ok = await editPanel.current!.flow(title, id, (io) => f(io, site));
      // bu arada başka sekmeye geçildiyse o sekmenin çizimine dokunulmaz
      if (opened === live.current.now.current.opened) await (ok ? keep(title) : drop());
      return ok;
    })();
    end.current = job.catch(() => {});
    try {
      return await job;
    } finally {
      running.current = "";
      turn((n) => n + 1);
      if (picked.current.length) live.current.editPanel.current?.select(picked.current);
      else if (shown.current !== undefined) live.current.onThing(shown.current);
      shown.current = undefined;
    }
  };
  /** Özellikler'den ya da tutamaktan yapılan değişiklik: aynı yoldan, istemsiz. */
  const apply = async (title: string, f: (site: Site) => Promise<unknown>): Promise<void> => {
    await end.current;
    const { site, keep, drop } = siteFor();
    const job = (async () => {
      try {
        await f(site);
      } catch (e) {
        await drop();
        if (e instanceof Cancelled) return;
        throw e;
      }
      await keep(title);
    })();
    end.current = job.catch(() => {});
    return job;
  };
  /** Geri al (−1) ve yinele (+1): sırada projedeki bir adım varsa o, yoksa çizimin adımı. */
  const step = (by: -1 | 1): boolean => {
    if (running.current) {
      const { editPanel } = live.current;
      if (editPanel.current?.asks()) return false;
      // komutun hesabı sürüyor: basılan tuş yitmez, komut bitince onu geri alır; yeni bir şey sorarsa son girdiyi
      void (async () => {
        while (running.current && !editPanel.current?.asks()) await new Promise((r) => setTimeout(r, 30));
        if (running.current) return by < 0 && editPanel.current?.back();
        if (!step(by)) editPanel.current?.act(by < 0 ? "undo" : "redo");
      })();
      return true;
    }
    const q = trail();
    if (!q.steps.length) return false;
    end.current = end.current.then(async () => {
      const revision = await revisionNow();
      const own = by < 0 ? q.steps[q.at - 1] : q.steps[q.at];
      const [here, to] = by < 0 ? [own?.after, own?.before] : [own?.before, own?.after];
      if (!own || here!.revision !== revision) {
        live.current.editPanel.current?.act(by < 0 ? "undo" : "redo");
        return live.current.editPanel.current?.settle();
      }
      if (by < 0) {
        // komuttan sonra pencereden yapılan değişiklik ayrı bir adımdır: önce o geri alınır
        const work = own.after.work && ((await live.current.terrainPanel.current?.settings()) ?? null);
        const mods = live.current.now.current.modules;
        const keys = Object.keys(own.after.modules) as (keyof Modules)[];
        const now: State = { revision, work, modules: Object.fromEntries(keys.map((k) => [k, mods[k]])) as Partial<Modules> };
        if (!same(now, own.after)) {
          q.steps = [...q.steps.slice(0, q.at), { before: own.after, after: now }];
          await restore(own.after);
          return turn((n) => n + 1);
        }
      }
      await restore(to!);
      q.at += by;
      turn((n) => n + 1);
    }).catch(() => {});
    return true;
  };
  const q = trails.current.get(o.tab);
  return {
    start, apply, step, running: running.current,
    at: q?.at ?? 0,
    canUndo: !!q && q.steps[q.at - 1]?.after.revision === o.revision,
    canRedo: !!q && q.steps[q.at]?.before.revision === o.revision,
  };
}
