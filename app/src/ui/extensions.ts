/** Eklentiler: JavaScript dosyaları, her biri kendi iş parçacığında. Komut, panel ve nesne türü ekler; ekrana, diske ve ağa erişemez. */
import { useEffect, useRef, useState } from "react";
import type { Shape } from "./api";
import sandbox from "./sandbox.js?raw";

/** Yanıt vermeyen eklenti bu kadar bekletilir, ms. */
const LIMIT = 10_000;
const KEY = "eklentiler";

export interface Extension { name: string; version: string; description: string; code: string; on: boolean }
export interface Field { name: string; title: string; value: string | number }
export interface Spec { ext: string; kind: "command" | "panel" | "object"; id: string; title: string; hint: string; fields: Field[]; buttons: { name: string; title: string }[] }
/** Eklentinin çizimden isteyebildikleri. */
export interface Host {
  selection(): Promise<unknown>;
  query(text: string): Promise<unknown>;
  add(shapes: Shape[], layer: string | undefined): Promise<number[]>;
  remove(ids: number[]): Promise<void>;
  move(ids: number[], d: [number, number]): Promise<number[]>;
  change(ids: number[], props: Record<string, unknown>): Promise<number[]>;
  select(ids: number[]): Promise<void>;
}

/** Dosyanın başındaki `@name`, `@version`, `@description` satırları; adı olmayan dosya eklenti değildir. */
export function readExtension(code: string): Extension | null {
  const at = (k: string) => new RegExp(`^//\\s*@${k}\\s+(.+)$`, "m").exec(code)?.[1].trim() ?? "";
  const name = at("name");
  return name && name.length <= 80 && !/[|\p{Cc}]/u.test(name) ? { name, version: at("version") || "1", description: at("description"), code, on: true } : null;
}
const stored = (): Extension[] => {
  try {
    const l = JSON.parse(localStorage.getItem(KEY) ?? "[]") as Extension[];
    return Array.isArray(l) ? l.filter((e) => typeof e?.name === "string" && typeof e.code === "string") : [];
  } catch {
    return [];
  }
};

const word = (v: unknown, most = 200) => (typeof v === "string" ? v.slice(0, most) : "");
/** Eklentinin tanımı güvenilmez: yalnız bilinen alanları ve türleri alınır. */
function specOf(ext: string, kind: unknown, v: unknown): Spec | null {
  const s = v as Record<string, unknown> | null;
  if ((kind !== "command" && kind !== "panel" && kind !== "object") || !s || !word(s.id) || !word(s.title)) return null;
  const list = (l: unknown) => (Array.isArray(l) ? (l.slice(0, 40) as Record<string, unknown>[]) : []);
  return {
    ext, kind, id: word(s.id), title: word(s.title), hint: word(s.hint, 400),
    fields: list(s.fields).flatMap((f) => (word(f?.name) ? [{ name: word(f.name), title: word(f.title) || word(f.name), value: typeof f.value === "number" ? f.value : word(f.value) }] : [])),
    buttons: list(s.buttons).flatMap((b) => (word(b?.name) ? [{ name: word(b.name), title: word(b.title) || word(b.name) }] : [])),
  };
}

interface Live { worker: Worker; runs: Map<number, { ok(v: unknown): void; no(e: Error): void; timer: number }> }

/** Açık eklentileri çalıştırır. `slow`: süresi dolan eklentinin iletisi. */
export function useExtensions(host: Host, log: (text: string, error: boolean) => void, slow: (name: string) => string) {
  const [list, setList] = useState(stored);
  const [specs, setSpecs] = useState<Spec[]>([]);
  const live = useRef(new Map<string, Live>());
  const latest = useRef({ host, log, slow });
  latest.current = { host, log, slow };
  const count = useRef(0);

  const stop = (name: string, why?: string) => {
    const l = live.current.get(name);
    if (!l) return;
    live.current.delete(name);
    l.worker.terminate();
    for (const r of l.runs.values()) (clearTimeout(r.timer), r.no(new Error(why ?? name)));
    setSpecs((s) => s.filter((o) => o.ext !== name));
  };
  const put = (next: Extension[]) => {
    localStorage.setItem(KEY, JSON.stringify(next));
    setList(next);
  };
  /** Çalışmayanı kapatır; kullanıcı yeniden açabilir. */
  const fail = (name: string, why: string) => {
    if (!live.current.has(name)) return;
    stop(name, why);
    latest.current.log(`${name}: ${why}`, true);
    setList((l) => {
      const next = l.map((e) => (e.name === name ? { ...e, on: false } : e));
      localStorage.setItem(KEY, JSON.stringify(next));
      return next;
    });
  };
  const start = (e: Extension) => {
    const url = URL.createObjectURL(new Blob([sandbox, "\n", e.code, "\n"], { type: "text/javascript" }));
    const worker = new Worker(url, { name: e.name });
    const l: Live = { worker, runs: new Map() };
    live.current.set(e.name, l);
    worker.onmessage = ({ data: m }: MessageEvent<Record<string, unknown>>) => {
      if (live.current.get(e.name) !== l || !m || typeof m !== "object") return;
      if (m.define) {
        const s = specOf(e.name, m.define, m.spec);
        if (s) setSpecs((all) => [...all.filter((o) => !(o.ext === s.ext && o.kind === s.kind && o.id === s.id)), s].slice(0, 500));
      } else if (typeof m.log === "string") latest.current.log(`${e.name}: ${m.log.slice(0, 2000)}`, false);
      else if (typeof m.done === "number") {
        const r = l.runs.get(m.done);
        if (!r) return;
        l.runs.delete(m.done);
        clearTimeout(r.timer);
        if (m.error === undefined) r.ok(m.value);
        else r.no(new Error(String(m.error).slice(0, 500)));
      } else if (typeof m.ask === "number") {
        const { host: h } = latest.current;
        const [ask, a] = [m.ask, m.arg as never];
        const numbers = (v: unknown) => (Array.isArray(v) ? v.filter((n): n is number => Number.isInteger(n) && n >= 0) : []);
        const work = async (): Promise<unknown> => {
          const o = (a ?? {}) as Record<string, unknown>;
          switch (m.what) {
            case "selection": return h.selection();
            case "query": return h.query(String(a));
            case "add": return h.add(o.shapes as Shape[], typeof o.layer === "string" ? o.layer : undefined);
            case "remove": return h.remove(numbers(a));
            case "move": return h.move(numbers(o.ids), o.d as [number, number]);
            case "change": return h.change(numbers(o.ids), (o.props ?? {}) as Record<string, unknown>);
            case "select": return h.select(numbers(a));
            default: throw new Error(String(m.what));
          }
        };
        void work().then((value) => worker.postMessage({ reply: ask, value: value ?? null }), (x: unknown) => worker.postMessage({ reply: ask, error: x instanceof Error ? x.message : JSON.stringify(x) }));
      }
    };
    worker.onerror = (x) => fail(e.name, x.message || latest.current.slow(e.name));
  };
  useEffect(() => {
    const on = new Map(list.filter((e) => e.on).map((e) => [e.name, e]));
    for (const name of [...live.current.keys()]) if (!on.has(name)) stop(name);
    for (const e of on.values()) if (!live.current.has(e.name)) start(e);
  }, [list]);
  useEffect(() => () => [...live.current.keys()].forEach((n) => stop(n)), []);

  /** Eklentinin işini çalıştırır; süresi dolarsa eklenti durdurulur ve kapatılır. */
  const run = (s: Spec, ...args: unknown[]) => new Promise<unknown>((ok, no) => {
    const l = live.current.get(s.ext);
    if (!l) return no(new Error(s.ext));
    const id = ++count.current;
    l.runs.set(id, { ok, no, timer: window.setTimeout(() => fail(s.ext, latest.current.slow(s.ext)), LIMIT) });
    l.worker.postMessage({ run: id, of: `${s.kind}:${s.id}`, args });
  });
  return {
    list, specs, run,
    /** Aynı adlısının yerine geçer. */
    install(e: Extension) {
      stop(e.name);
      put([...list.filter((o) => o.name !== e.name), e]);
    },
    remove: (name: string) => put(list.filter((e) => e.name !== name)),
    turn: (name: string, on: boolean) => put(list.map((e) => (e.name === name ? { ...e, on } : e))),
    reread: () => setList(stored()),
  };
}
