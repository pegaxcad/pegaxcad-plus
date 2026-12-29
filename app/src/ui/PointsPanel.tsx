/** Toplu nokta işlemi ve nokta tablosu: işlemler sırayla dizilir, sonucu planda ve tabloda görünür, tek adımda yazılır. */
import { useEffect, useImperativeHandle, useMemo, useRef, useState, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatCoord, formatCount, formatNumber, locale, parseNumber, t, type MessageKey } from "../i18n";
import { errorText, pointJob, surfaceJob, type EditState, type Message, type P2, type SurfaceProblem } from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Choice, Num, PanelHead, Text } from "./form";
import { Icon } from "./icons";
import { useRows } from "./rows";

type Order = "list" | "north" | "west" | "nearest";
export type Step =
  | { op: "swap" | "drape" | "clear" } | { op: "shift"; dy: number; dx: number } | { op: "round"; digits: number } | { op: "raise"; dz: number } | { op: "level"; z: number }
  | { op: "levelText" | "nameText"; max: number } | { op: "times"; k: number } | { op: "number"; prefix: string; start: number; step: number; width: number; order: Order }
  | { op: "affix"; prefix: string; suffix: string } | { op: "replace"; find: string; to: string } | { op: "code"; code: string };
type Op = Step["op"];
type Cells = [name: string, y: number, x: number, z: number | null, code: string];
type Row = [id: number, name: string, y: number, x: number, z: number | null, code: string, layer: string, original: boolean];
interface Tried { count: number; changed: number; rows: [number, Cells, Cells][]; steps: { changed: number; skipped: number; unsure: number }[]; clashes: string[]; clashCount: number }
type Make = "corners" | "along" | "grid";
type Fault = "place" | "name" | "level" | "odd";

/** Komut, işlem ve simge. */
export const POINT_STEPS: readonly (readonly [command: string, op: Op])[] = [
  ["pointSwap", "swap"], ["pointShift", "shift"], ["pointRound", "round"], ["pointRaise", "raise"], ["pointDrape", "drape"], ["pointSame", "level"], ["pointLevelText", "levelText"],
  ["pointTimes", "times"], ["pointNoLevelSet", "clear"], ["pointNumber", "number"], ["pointAffix", "affix"], ["pointReplace", "replace"], ["pointNameText", "nameText"], ["pointCode", "code"],
];
export const POINT_MAKES: Record<string, Make> = { pointCorners: "corners", pointAlong: "along", pointGrid: "grid" };
export const POINT_FAULTS: Record<string, Fault> = { pointTwins: "place", pointSameName: "name", pointNoLevel: "level", pointOdd: "odd" };
const commandOf = (op: Op) => POINT_STEPS.find((s) => s[1] === op)![0];
/** Kalıcı değişiklik yapmayan başlangıç değerleri. */
const FRESH: Record<Op, Step> = {
  swap: { op: "swap" }, drape: { op: "drape" }, clear: { op: "clear" }, shift: { op: "shift", dy: 0, dx: 0 }, round: { op: "round", digits: 3 }, raise: { op: "raise", dz: 0 }, level: { op: "level", z: 0 },
  levelText: { op: "levelText", max: 5 }, nameText: { op: "nameText", max: 5 }, times: { op: "times", k: 0.001 }, number: { op: "number", prefix: "", start: 1, step: 1, width: 0, order: "list" },
  affix: { op: "affix", prefix: "", suffix: "" }, replace: { op: "replace", find: "", to: "" }, code: { op: "code", code: "" },
};
const NEW = "#4cc9f0";
const PICK = "#f2a33a";
const OLD = "#6b737e";
/** tıklamada seçme uzaklığı, piksel */
const REACH = 12;
const ROW = 26;
/** Planda adı yazılan en çok nokta. */
const NAMED = 2000;

interface Card { key: number; on: boolean; step: Step }

export interface PointsHandle {
  /** Komutun işi: işlem kartı ekler, denetimi koşar ya da üretme sayfasını açar. */
  act(id: string): void;
  click(p: { x: number; y: number }, add: boolean): void;
  /** Yerin yanında nokta var mı; varsa ve seçili değilse seçilir. */
  what(p: { x: number; y: number }): boolean;
}
interface Props {
  ref: Ref<PointsHandle>;
  open: boolean;
  onClose(): void;
  canvas: RefObject<CanvasHandle | null>;
  /** tablonun yeri: planın altı */
  dock: HTMLElement | null;
  /** seçili nesneler; komut başlarken okunur */
  picked(): number[];
  /** seçili nokta sayısı; sekmenin adında görünür */
  /** seçilen noktalar çizimde de seçilir */
  onPick(ids: number[]): void;
  /** plandaki seçim değiştikçe artar */
  picks: number;
  visible: readonly boolean[];
  surfaces: readonly { id: number; name: string }[];
  layer: string;
  layers: readonly string[];
  revision: number;
  run(edit: { cmd: "delete"; ids: number[] }): Promise<EditState | null | undefined | void>;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

export function PointsPanel({ ref, open, onClose, canvas, dock, picked, onPick, picks, visible, surfaces, layer, layers, revision, run, onDrawn, onMessage }: Props) {
  const [cards, setCards] = useState<Card[]>([]);
  const [rows, setRows] = useState<Row[]>([]);
  /** null: bütün noktalar */
  const [ids, setIds] = useState<number[] | null>(null);
  const [tried, setTried] = useState<Tried | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const [adding, setAdding] = useState(false);
  const [surface, setSurface] = useState<number | null>(null);
  const [making, setMaking] = useState<Make | null>(null);
  const [form, setForm] = useState({ step: 10, prefix: "N", start: 1, code: "", layer: "" });
  const [counts, setCounts] = useState<Record<Fault, number[]> | null>(null);
  const [sort, setSort] = useState<[col: number, down: boolean]>([-1, false]);
  const nextKey = useRef(1);
  /** Uygulanan son adımın eski ve yeni kimlikleri: geri alınınca seçim eskisine döner. */
  const heirs = useRef<{ before: number[]; after: number[] }[]>([]);
  const chosenLines = useRef<number[]>([]);
  const steps = useMemo(() => cards.filter((c) => c.on).map((c) => c.step), [cards]);

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("c_points"), text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  // noktalar: çizim değişince yeniden okunur; kimliği değişenin yerine geçeni bulunur
  useEffect(() => {
    if (!open) return;
    let live = true;
    pointJob<Row[]>({ do: "list", visible }).then((l) => {
      if (!live) return;
      setRows(l);
      setIds((now) => {
        if (!now) return null;
        const have = new Set(l.map((r) => r[0]));
        let kept = now.filter((i) => have.has(i));
        for (const h of [...heirs.current].reverse()) if (!kept.length) kept = [h.before, h.after].find((a) => a.length && a.every((i) => have.has(i))) ?? [];
        return kept.length ? kept : null;
      });
      setCounts(null);
      setFault("");
    }, (e) => live && setFault(errorText(e)));
    return () => void (live = false);
  }, [open, revision, visible]);

  // plandaki seçim tabloya da geçer
  const sent = useRef<number[][]>([]);
  useEffect(() => {
    if (!open || !rows.length) return;
    const now = picked();
    // tablodan art arda yapılan seçimlerin geç gelen yankısı yeni seçimin üstüne yazılmaz
    const k = sent.current.findLastIndex((l) => l.length === now.length && same([...l].sort((a, b) => a - b), [...now].sort((a, b) => a - b)));
    sent.current = k < 0 ? [] : sent.current.slice(k + 1);
    if (sent.current.length) return;
    const have = now.length ? new Set(rows.map((r) => r[0])) : null;
    const next = have ? now.filter((i) => have.has(i)) : [];
    if (now.length && !next.length) return;
    setIds((l) => (same(l ?? [], next) ? l : next.length ? next : null));
  }, [open, picks]);

  const target = useMemo(() => ids ?? rows.map((r) => r[0]), [ids, rows]);
  const input = JSON.stringify([steps, surface]);
  useEffect(() => {
    if (!open || !steps.length || !target.length) return setTried(null);
    let live = true;
    const timer = setTimeout(() => pointJob<Tried>({ do: "preview", ids: target, steps, surface }).then((r) => live && (setTried(r), setFault("")), (e) => live && (setTried(null), setFault(errorText(e)))), 120);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, input, target]);

  const add = (op: Op) => setCards((l) => [...l, { key: nextKey.current++, on: true, step: { ...FRESH[op] } }]);
  const put = (key: number, step: Partial<Step>) => setCards((l) => l.map((c) => (c.key === key ? { ...c, step: { ...c.step, ...step } as Step } : c)));
  const move = (k: number, by: number) => setCards((l) => {
    const next = [...l];
    [next[k], next[k + by]] = [next[k + by], next[k]];
    return next;
  });
  const choose = (list: number[] | null) => {
    setIds(list);
    sent.current.push(list ?? []);
    onPick(list ?? []);
  };

  /** Hatalı noktalar; yüzeye uymayanlar en şüpheliden başlar. */
  const find = async (what: Fault): Promise<number[]> => {
    if (what !== "odd") return (await pointJob<{ ids: number[] }>({ do: "find", what, visible })).ids;
    const l = (await surfaceJob<SurfaceProblem[]>({ do: "problems", id: surface, angle: 5 })).filter((p) => p.kind === "spike" || p.kind === "doubt").sort((a, b) => (b.times ?? 0) - (a.times ?? 0));
    const key = (x: number, y: number) => `${x.toFixed(3)};${y.toFixed(3)}`;
    const at = new Map<string, number>();
    for (const r of await pointJob<Row[]>({ do: "list", visible })) at.set(key(r[2], r[3]), at.get(key(r[2], r[3])) ?? r[0]);
    return [...new Set(l.flatMap((p) => at.get(key(p.x, p.y)) ?? []))];
  };
  const check = (what: Fault) => act(async () => {
    const list = await find(what);
    if (list.length) choose(list);
    onMessage({ kind: "done", title: t(`c_${Object.entries(POINT_FAULTS).find((f) => f[1] === what)![0]}` as MessageKey), text: list.length ? t("ptFound", formatCount(list.length)) : t("ptNone") });
  });
  const checkAll = () => act(async () => {
    const odd = await find("odd").catch(() => []);
    setCounts({ place: await find("place"), name: await find("name"), level: await find("level"), odd });
  });

  useImperativeHandle(ref, () => ({
    act: (id) => {
      const now = picked();
      chosenLines.current = now;
      const op = POINT_STEPS.find((s) => s[0] === id)?.[1];
      if (now.length && (!open || op)) {
        // seçili nesnelerden nokta olanlar
        void pointJob<Row[]>({ do: "list", ids: now }).then((l) => l.length && setIds(l.map((r) => r[0])), () => {});
      }
      setMaking(POINT_MAKES[id] ?? null);
      if (op) add(op);
      else if (id === "pointCheck") void checkAll();
      else if (POINT_FAULTS[id]) void check(POINT_FAULTS[id]);
      else if (id === "pointOriginal") void act(async () => {
        const list = now.length ? now : target;
        const r = await pointJob<{ ids: number[]; count: number }>({ do: "original", ids: list });
        heirs.current.push({ before: list, after: r.ids });
        await onDrawn();
        onMessage({ kind: "done", title: t("c_pointOriginal"), text: t("ptRestored", formatCount(r.ids.length)) });
      });
    },
    what: ({ x, y }) => {
      const near = REACH * (canvas.current?.pixel() ?? 0);
      const list = rows.filter((r) => Math.hypot(r[2] - x, r[3] - y) <= near);
      if (list.length && !list.some((r) => ids?.includes(r[0]))) choose([list[0][0]]);
      return list.length > 0;
    },
    click: ({ x, y }, more) => {
      const most = REACH * (canvas.current?.pixel() ?? 0);
      let best: Row | null = null;
      let near = most;
      for (const r of rows) {
        const d = Math.hypot(r[2] - x, r[3] - y);
        if (d <= near) [best, near] = [r, d];
      }
      if (!best) return more ? undefined : choose(null);
      const id = best[0];
      choose(more && ids ? (ids.includes(id) ? ids.filter((i) => i !== id) : [...ids, id]) : [id]);
    },
  }));

  // planda işlemlerden sonraki yer, ad ve kot
  useEffect(() => {
    const sketch: Sketch = { shapes: [], marks: [] };
    if (open && tried) {
      const some = tried.rows.length <= NAMED;
      for (const [, was, now] of tried.rows) {
        const [a, b]: P2[] = [[was[1], was[2]], [now[1], now[2]]];
        if ((a[0] !== b[0] || a[1] !== b[1]) && some) sketch.shapes.push({ points: [a, b], color: OLD, width: 1, dashed: true });
        sketch.marks.push({ at: b, color: NEW, square: true });
        if (some) {
          sketch.marks.push({ at: b, color: now[0] !== was[0] ? NEW : "#e8eaed", label: now[0], plain: true, down: -14, sparse: true });
          if (now[3] !== null) sketch.marks.push({ at: b, color: now[3] !== was[3] ? "#f0b27a" : OLD, label: formatNumber(now[3], 3), plain: true, down: 14, mono: true, sparse: true });
        }
      }
    } else if (open && ids && ids.length < 20000) {
      const on = new Set(ids);
      for (const r of rows) if (on.has(r[0])) sketch.marks.push({ at: [r[2], r[3]], color: PICK, square: true });
    }
    canvas.current?.sketch(sketch, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [open, tried, ids, rows]);

  const apply = () => act(async () => {
    const r = await pointJob<{ ids: number[]; steps: unknown }>({ do: "apply", ids: target, steps, surface });
    heirs.current.push({ before: target, after: r.ids });
    if (ids) setIds(r.ids);
    setCards([]);
    setTried(null);
    await onDrawn();
    onMessage({ kind: "done", title: t("c_points"), text: t("ptApplied", formatCount(tried?.changed ?? 0), formatCount(steps.length)) });
  });
  const make = () => act(async () => {
    const lines = chosenLines.current.length ? chosenLines.current : picked();
    const how = making === "grid" ? { how: "grid", step: form.step, ring: [] } : making === "along" ? { how: "along", ids: lines, step: form.step } : { how: "corners", ids: lines };
    const r = await pointJob<{ ids: number[] }>({ do: "make", make: how, layer: form.layer || layer, prefix: form.prefix, start: form.start, code: form.code, surface });
    await onDrawn();
    setIds(r.ids);
    setMaking(null);
    onMessage({ kind: "done", title: t(MAKE_NAMES[making!]), text: t("ptMade", formatCount(r.ids.length)) });
  });

  const number = (c: Card, label: MessageKey, key: string, value: number, min?: number, max?: number) => <Num label={t(label)} value={value} min={min} max={max} onChange={(v) => v !== null && put(c.key, { [key]: v } as Partial<Step>)} />;
  const text = (c: Card, label: MessageKey, key: string, value: string) => <Text label={t(label)} value={value} onChange={(v) => put(c.key, { [key]: v } as Partial<Step>)} />;
  const surfaceChoice = <Choice label={t("ptSurface")} value={String(surface ?? "")} options={[["", t("ptSurfaceNow")], ...surfaces.map((s) => [String(s.id), s.name] as const)]} onChange={(v) => setSurface(v ? Number(v) : null)} />;
  const body = (c: Card) => {
    const s = c.step;
    switch (s.op) {
      case "swap": return <p className="hint">{t("ptSwapNote")}</p>;
      case "shift": return <div className="pair">{number(c, "ptShiftY", "dy", s.dy)}{number(c, "ptShiftX", "dx", s.dx)}</div>;
      case "round": return <Choice label={t("ptDigits")} value={String(s.digits)} options={[["3", "mm"], ["2", "cm"], ["1", "dm"]]} onChange={(v) => put(c.key, { digits: Number(v) })} />;
      case "raise": return number(c, "ptDelta", "dz", s.dz);
      case "level": return number(c, "ptLevel", "z", s.z);
      case "drape": return surfaceChoice;
      case "levelText": case "nameText": return number(c, "ptMax", "max", s.max, 0);
      case "times": return number(c, "ptTimes", "k", s.k);
      case "clear": return <p className="hint">{t("h_pointNoLevelSet")}</p>;
      case "number": return (
        <div className="pair">
          {text(c, "ptPrefix", "prefix", s.prefix)}{number(c, "ptStart", "start", s.start, 0)}{number(c, "ptStep", "step", s.step, 1)}{number(c, "ptWidth", "width", s.width, 0, 12)}
          <Choice label={t("ptOrder")} value={s.order} options={(["list", "north", "west", "nearest"] as const).map((o) => [o, t(`ptOrder_${o}`)] as const)} onChange={(order) => put(c.key, { order })} />
        </div>
      );
      case "affix": return <div className="pair">{text(c, "ptPrefix", "prefix", s.prefix)}{text(c, "ptSuffix", "suffix", s.suffix)}</div>;
      case "replace": return <div className="pair">{text(c, "ptFind", "find", s.find)}{text(c, "ptTo", "to", s.to)}</div>;
      case "code": return text(c, "ptCode", "code", s.code);
    }
  };
  const verdict = (n: number, all?: number[]) => (n ? <button className="count" onClick={() => all && choose(all)}>{formatCount(n)}</button> : t("ptNo"));

  return (
    <>
      <aside className="terrain points" hidden={!open} aria-label={t("c_points")}>
        <PanelHead title={t("c_points")} onClose={onClose} />
        <div className="panelpage">
          <div className="total"><span>{ids ? t("ptPicked") : t("ptAll")}</span><output>{formatCount(target.length)}</output></div>
          {ids && <button className="link" onClick={() => choose(null)}>{t("ptUseAll")}</button>}
          {making ? (
            <section className="make" aria-label={t(MAKE_NAMES[making])}>
              <h3>{t(MAKE_NAMES[making])}</h3>
              {making !== "corners" && <Num label={t(making === "grid" ? "ptGridStep" : "ptAlongStep")} value={form.step} min={0.001} onChange={(v) => v !== null && setForm({ ...form, step: v })} />}
              {surfaceChoice}
              <div className="pair">
                <Text label={t("ptPrefix")} value={form.prefix} onChange={(prefix) => setForm({ ...form, prefix })} />
                <Num label={t("ptStart")} value={form.start} min={0} onChange={(v) => v !== null && setForm({ ...form, start: v })} />
                <Text label={t("ptCode")} value={form.code} onChange={(code) => setForm({ ...form, code })} />
                <Choice label={t("editLayer")} value={form.layer || layer} options={layers.map((n) => [n, n] as const)} onChange={(l) => setForm({ ...form, layer: l })} />
              </div>
              <div className="applyrow"><button className="primary" disabled={busy} onClick={() => void make()}>{t("ptMake")}</button><button onClick={() => setMaking(null)}>{t("dialogCancel")}</button></div>
            </section>
          ) : (
            <>
              <ol className="cards">
                {cards.map((c, k) => {
                  const id = commandOf(c.step.op);
                  const active = cards.slice(0, k).filter((c) => c.on).length;
                  const n = c.on ? tried?.steps[active] : undefined;
                  return (
                    <li key={c.key} data-op={c.step.op} className={c.on ? undefined : "off"}>
                      <header>
                        <strong>{k + 1}. {t(`c_${id}` as MessageKey)}</strong>
                        <button className="ib" disabled={!k} aria-label={t("ptUp")} title={t("ptUp")} onClick={() => move(k, -1)}>↑</button>
                        <button className="ib" disabled={k === cards.length - 1} aria-label={t("ptDown")} title={t("ptDown")} onClick={() => move(k, 1)}>↓</button>
                        <button className="ib" aria-pressed={c.on} aria-label={t("ptOn")} title={t("ptOn")} onClick={() => setCards((l) => l.map((o) => (o === c ? { ...c, on: !c.on } : o)))}><Icon name={c.on ? "eye" : "eye-off"} /></button>
                        <button className="ib" aria-label={t("ptRemove")} title={t("ptRemove")} onClick={() => setCards((l) => l.filter((o) => o !== c))}><Icon name="kapat" /></button>
                      </header>
                      {body(c)}
                      {n && (n.skipped > 0 || n.unsure > 0) && <small className="warn">{[n.skipped > 0 && t("ptSkipped", formatCount(n.skipped)), n.unsure > 0 && t("ptUnsure", formatCount(n.unsure))].filter(Boolean).join(" · ")}</small>}
                    </li>
                  );
                })}
              </ol>
              <button className="wide" aria-expanded={adding} onClick={() => setAdding(!adding)}>+ {t("ptAdd")}</button>
              {adding && <div className="ops" role="group" aria-label={t("ptAdd")}>{POINT_STEPS.map(([id, op]) => <button key={id} onClick={() => (add(op), setAdding(false))}>{t(`c_${id}` as MessageKey)}</button>)}</div>}
              <h3>{t("ptCheck")}</h3>
              <dl className="checks2">
                <dt>{t("ptClash")}</dt><dd className={tried?.clashCount ? "bad" : undefined}>{tried ? (tried.clashCount ? formatCount(tried.clashCount) : t("ptNo")) : "–"}</dd>
                {(["place", "name", "level", "odd"] as const).map((k) => <div key={k}><dt>{t(`ptFault_${k}`)}</dt><dd>{counts ? verdict(counts[k].length, counts[k]) : "–"}</dd></div>)}
              </dl>
              {!!tried?.clashCount && <p className="warn" role="alert">{t("ptClashList", tried.clashes.slice(0, 12).join(", "))}</p>}
              <div className="tools">
                <button disabled={busy} onClick={() => void checkAll()}>{t("c_pointCheck")}</button>
                {ids && <button disabled={busy} onClick={() => void act(async () => (await run({ cmd: "delete", ids }), setIds(null)))}>{t("ptDelete")}</button>}
              </div>
              {fault && <p className="warn" role="status">{fault}</p>}
              <div className="applyrow">
                <button className="primary" disabled={busy || !tried?.changed || !!tried.clashCount} onClick={() => void apply()}>{t("ptApply", formatCount(tried?.changed ?? 0))}</button>
                <button onClick={() => (setCards([]), onClose())}>{t("dialogCancel")}</button>
              </div>
              <p className="hint">{t("ptNote")}</p>
            </>
          )}
        </div>
      </aside>
      {open && dock && createPortal(
        <PointTable rows={rows} ids={ids} tried={tried} sort={sort} onSort={setSort} onPick={choose} onShow={(r) => canvas.current?.reveal([r[2], r[3]])}
          onCell={(id, cell, value) => act(async () => {
            const r = await pointJob<{ ids: number[] }>({ do: "set", id, cell, value });
            heirs.current.push({ before: [id], after: r.ids });
            if (ids) setIds(ids.map((i) => (i === id ? r.ids[0] : i)));
            await onDrawn();
          })} />, dock)}
    </>
  );
}
const MAKE_NAMES: Record<Make, MessageKey> = { corners: "c_pointCorners", along: "c_pointAlong", grid: "c_pointGrid" };

const COLS = ["name", "y", "x", "z", "code"] as const;
type Cell = (typeof COLS)[number];
const HEADS: Record<Cell, MessageKey> = { name: "ptName", y: "ptY", x: "ptX", z: "ptZ", code: "ptCode" };

/** Nokta tablosu: yalnız görünen satırlar çizilir. Gri şimdiki, mavi yeni değerdir. */
function PointTable({ rows, ids, tried, sort: [col, down], onSort, onPick, onShow, onCell }: {
  rows: Row[]; ids: number[] | null; tried: Tried | null; sort: [number, boolean]; onSort(s: [number, boolean]): void; onPick(ids: number[] | null): void; onShow(r: Row): void; onCell(id: number, cell: Cell, value: string): Promise<void>;
}) {
  const [open, setOpen] = useState<[id: number, cell: number, text: string] | null>(null);
  const last = useRef(-1);
  const on = useMemo(() => new Set(ids ?? []), [ids]);
  const news = useMemo(() => new Map(tried?.rows.map((r) => [r[0], r[2]])), [tried]);
  const list = useMemo(() => {
    // önizleme varken yalnız işlem gören noktalar
    const l = tried && ids ? rows.filter((r) => on.has(r[0])) : [...rows];
    if (col < 0) return l;
    const by = down ? -1 : 1;
    const k = (col + 1) as 1 | 2 | 3 | 4 | 5;
    return l.sort((a, b) => {
      const [p, q] = [a[k], b[k]];
      if (p === null || q === null) return p === q ? 0 : p === null ? 1 : -1; // kotsuz hep sonda
      return by * (typeof p === "string" ? p.localeCompare(q as string, locale, { numeric: true }) : p - (q as number));
    });
  }, [rows, col, down, tried, on]);
  const r = useRows(list.length, ROW);
  // çizimde seçilen, tabloda da görünür
  useEffect(() => {
    if (ids?.length === 1) r.reveal(list.findIndex((o) => o[0] === ids[0]));
  }, [ids]);
  const show = (v: string | number | null, k: number) => (v === null ? "–" : k === 1 || k === 2 ? formatCoord(v as number) : k === 3 ? formatNumber(v as number, 3) : String(v));
  const pick = (row: Row, i: number, e: React.MouseEvent) => {
    const id = row[0];
    if (e.shiftKey && last.current >= 0) {
      const [a, b] = [Math.min(last.current, i), Math.max(last.current, i)];
      return onPick(list.slice(a, b + 1).map((o) => o[0]));
    }
    last.current = i;
    if (e.ctrlKey || e.metaKey) return onPick(on.has(id) ? [...on].filter((o) => o !== id) : [...on, id]);
    onPick([id]);
    onShow(row);
  };
  return (
    <section className="pointtable" aria-label={t("c_pointTable")}>
      <div className="panehead"><b>{t("c_pointTable")}</b><span>{tried ? t("ptLegend") : t("ptTableHint")}</span><output>{formatCount(list.length)}</output></div>
      <div className="box" ref={r.ref}>
        <table>
          <thead><tr>{COLS.map((c, k) => <th key={c} aria-sort={col === k ? (down ? "descending" : "ascending") : "none"}><button onClick={() => onSort(col === k ? (down ? [-1, false] : [k, true]) : [k, false])}>{t(HEADS[c])}{col === k ? (down ? " ↓" : " ↑") : ""}</button></th>)}</tr></thead>
          <tbody>
            <tr style={{ height: r.before }} />
            {list.slice(r.first, r.last).map((row, i) => {
              const now = news.get(row[0]);
              return (
                <tr key={row[0]} data-id={row[0]} aria-selected={on.has(row[0])} style={{ height: ROW }} onClick={(e) => pick(row, r.first + i, e)}>
                  {COLS.map((c, k) => {
                    const v = row[(k + 1) as 1];
                    if (open?.[0] === row[0] && open[1] === k) return (
                      <td key={c}><input autoFocus aria-label={t(HEADS[c])} value={open[2]} onClick={(e) => e.stopPropagation()} onChange={(e) => setOpen([row[0], k, e.target.value])} onBlur={() => setOpen(null)} onKeyDown={(e) => {
                        e.stopPropagation();
                        if (e.key === "Escape") setOpen(null);
                        if (e.key !== "Enter") return;
                        const value = k > 0 && k < 4 ? (open[2].trim() ? String(parseNumber(open[2])) : "") : open[2];
                        if (value === "NaN" || value === "null") return;
                        setOpen(null);
                        void onCell(row[0], c, value);
                      }} /></td>
                    );
                    const next = now?.[k];
                    const change = now && next !== v;
                    return <td key={c} title={row[7] && k < 4 ? t("ptOriginal") : undefined} onDoubleClick={() => setOpen([row[0], k, v === null ? "" : k > 0 && k < 4 ? String(v) : String(v)])}><span className={change ? "was" : undefined}>{show(v as string, k)}</span>{change && <b>{show(next as string, k)}</b>}</td>;
                  })}
                </tr>
              );
            })}
            <tr style={{ height: r.after }} />
          </tbody>
        </table>
      </div>
    </section>
  );
}
