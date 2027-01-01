/** Toplu nokta işlemi (iletişim kutusu: işlemler sırayla dizilir, sonucu planda görünür, Tamam tek adımda yazar) ve nokta tablosu (sonuç penceresi). Tek tek işler akışlardadır (`flows/points.ts`). */
import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { createPortal } from "react-dom";
import { formatCoord, formatCount, formatNumber, locale, parseNumber, t, type MessageKey } from "../i18n";
import { errorText, pointJob, type Message, type P2 } from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Choice, Num, Text } from "./form";
import { Icon } from "./icons";
import { useConfirm, useParts } from "./jobs";
import { Output } from "./ResultPanel";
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
/** Komut, işlem ve simge. */
export const POINT_STEPS: readonly (readonly [command: string, op: Op])[] = [
  ["pointSwap", "swap"], ["pointShift", "shift"], ["pointRound", "round"], ["pointRaise", "raise"], ["pointDrape", "drape"], ["pointSame", "level"], ["pointLevelText", "levelText"],
  ["pointTimes", "times"], ["pointNoLevelSet", "clear"], ["pointNumber", "number"], ["pointAffix", "affix"], ["pointReplace", "replace"], ["pointNameText", "nameText"], ["pointCode", "code"],
];
/** Nokta üreten ve hatalı noktaları seçen komutlar. */
export const POINT_MORE = ["pointCorners", "pointAlong", "pointGrid", "pointTwins", "pointSameName", "pointNoLevel", "pointOdd"] as const;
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
const ROW = 26;
/** Planda adı yazılan en çok nokta. */
const NAMED = 2000;

interface Card { key: number; on: boolean; step: Step }

interface Props {
  canvas: RefObject<CanvasHandle | null>;
  /** tablonun yeri: planın altı */
  dock: HTMLElement | null;
  /** seçili nesneler; komut başlarken okunur */
  picked(): number[];
  /** seçilen noktalar çizimde de seçilir */
  onPick(ids: number[]): void;
  /** plandaki seçim değiştikçe artar */
  picks: number;
  visible: readonly boolean[];
  surfaces: readonly { id: number; name: string }[];
  revision: number;
  path: string;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

export function PointsPanel({ canvas, dock, picked, onPick, picks, visible, surfaces, revision, path, onDrawn, onMessage }: Props) {
  const on = useParts("points");
  const open = on("steps", "table");
  const [cards, setCards] = useState<Card[]>([]);
  const [rows, setRows] = useState<Row[]>([]);
  /** null: bütün noktalar */
  const [ids, setIds] = useState<number[] | null>(null);
  const [tried, setTried] = useState<Tried | null>(null);
  const [fault, setFault] = useState("");
  const [adding, setAdding] = useState(false);
  const [surface, setSurface] = useState<number | null>(null);
  const [sort, setSort] = useState<[col: number, down: boolean]>([-1, false]);
  const nextKey = useRef(1);
  /** Uygulanan son adımın eski ve yeni kimlikleri: geri alınınca seçim eskisine döner. */
  const heirs = useRef<{ before: number[]; after: number[] }[]>([]);
  const steps = useMemo(() => cards.filter((c) => c.on).map((c) => c.step), [cards]);

  const act = async (f: () => Promise<void>) => {
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("c_points"), text: errorText(e) });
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

  useConfirm(on("steps"), async () => {
    if (!tried?.changed || tried.clashCount) return !steps.length;
    try {
      const r = await pointJob<{ ids: number[] }>({ do: "apply", ids: target, steps, surface });
      await onDrawn();
      if (ids) onPick(r.ids);
      onMessage({ kind: "done", title: t("c_points"), text: t("ptApplied", formatCount(tried.changed), formatCount(steps.length)) });
      return true;
    } catch (e) {
      setFault(errorText(e));
      return false;
    }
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
  return (
    <>
      {on("steps") && (
        <section className="jobform points" aria-label={t("c_points")}>
          <div className="total"><span>{ids ? t("ptPicked") : t("ptAll")}</span><output>{formatCount(target.length)}</output></div>
          {ids && <button className="link" onClick={() => choose(null)}>{t("ptUseAll")}</button>}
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
          {tried && <p className="hint" role="status">{t("ptApply", formatCount(tried.changed))}</p>}
          {!!tried?.clashCount && <p className="warn" role="alert">{t("ptClashList", tried.clashes.slice(0, 12).join(", "))}</p>}
          {fault && <p className="warn" role="status">{fault}</p>}
          <p className="hint">{t("ptNote")}</p>
        </section>
      )}
      {on("table") && (
        <section className="jobform" aria-label={t("c_pointTable")}>
          {fault && <p className="warn" role="status">{fault}</p>}
          <Output title={t("c_pointTable")} path={path} head={[...COLS.map((c) => t(HEADS[c])), t("editLayer")]} digits={[null, 3, 3, 3, null, null]} rows={(ids ? rows.filter((r) => ids.includes(r[0])) : rows).map((r) => r.slice(1, 7) as (string | number | null)[])} />
        </section>
      )}
      {on("table") && dock && createPortal(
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
