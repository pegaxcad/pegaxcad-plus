/** Pafta: kâğıt ekranda yazılacak PDF sayfasının kendisidir; pencereleri ve yazıları üstünde düzenlenir. */
import { useEffect, useImperativeHandle, useMemo, useRef, useState, type PointerEvent, type Ref, type RefObject } from "react";
import { createPortal } from "react-dom";
import type { Box } from "../drawing/wire";
import { formatNumber, t, type MessageKey } from "../i18n";
import { confirmRemove, errorText, pickProject, sheetsJob, type LayerRow, type Message, type P2, type PlotSettings, type Sheet, type SheetPort, type SheetSet, type SheetSetup, type SheetText } from "./api";
import type { CanvasHandle } from "./Canvas";
import { Dialog } from "./Dialog";
import { Check, Choice, Num, PanelHead, Text } from "./form";
import { Icon } from "./icons";
import { today } from "./PlotPanel";
import { Checks } from "./rows";
import { SetupFields } from "./SheetSetup";
import { boxOf, fitScale, isRect, nameOf, numberOf, PORT, rectOf, reshape, SCALES, SETUP, sizeOf, TITLES, turned } from "./sheets";

/** Görüntünün sıklıkları: yakınlaştıkça bir üsttekine geçilir. */
const DPIS = [50, 75, 100, 150, 200, 300];
/** En çok piksel; A0 kâğıtta sıklık düşer. */
const MOST = 30e6;
const MM = 25.4;
/** Kâğıdın çevresinde kalan boşluk, piksel. */
const MARGIN = 24;
/** Bundan küçük çizilen pencere sayılmaz, mm. */
const LEAST = 5;
/** Tutamağın ekrandaki yarı boyu ve yakalama uzaklığı, piksel. */
const [GRIP, NEAR] = [4, 8];
const UNDO = 100;

type Pick = { kind: "port" | "text"; i: number } | null;
type Mode = "" | "port" | "ring" | "text";
type Drag =
  | { kind: "pan"; x: number; y: number; from: P2 }
  | { kind: "move" | "corner" | "view" | "text"; at: P2; was: Sheet; corner: number }
  | { kind: "draw"; at: P2; to: P2 };

export interface SheetHandle { tiles(): void; along(): void; undo(): void; redo(): void }
interface Props {
  ref: Ref<SheetHandle>;
  open: boolean;
  onClose(): void;
  stage: HTMLElement | null;
  canvas: RefObject<CanvasHandle | null>;
  list: readonly Sheet[];
  index: number;
  onIndex(i: number): void;
  onList(l: Sheet[]): void;
  setups: readonly SheetSetup[];
  onSetups(l: SheetSetup[]): void;
  /** antet ve sözcükler */
  settings: PlotSettings;
  onSettings(s: PlotSettings): void;
  words: Record<string, string>;
  epsg: number;
  shifts: readonly number[];
  layers: readonly LayerRow[];
  /** çizimin kutusu */
  extent: Box | null;
  /** değişince görüntü yenilenir */
  revision: string;
  onPrint(): void;
  onMessage(m: Message | null): void;
}

export function SheetPanel({ ref, open, onClose, stage, canvas, list, index, onIndex, onList, setups, onSetups, settings, onSettings, words, epsg, shifts, layers, extent, revision, onPrint, onMessage }: Props) {
  const saved = list[index] as Sheet | undefined;
  /** sürüklenirken geçici hali */
  const [draft, setDraft] = useState<Sheet | null>(null);
  const s = draft ?? saved;
  const [pick, setPick] = useState<Pick>(null);
  /** içine girilen pencere: sürükleyince görünümü kayar */
  const [inside, setInside] = useState(false);
  const [mode, setMode] = useState<Mode>("");
  const [ring, setRing] = useState<P2[]>([]);
  const [drawn, setDrawn] = useState<{ a: P2; b: P2 } | null>(null);
  const [image, setImage] = useState<{ src: string; key: string } | null>(null);
  const [fault, setFault] = useState("");
  const [view, setView] = useState({ k: 1, x: MARGIN, y: MARGIN });
  const [dialog, setDialog] = useState<"" | "tiles" | "along">("");
  const box = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const past = useRef({ back: [] as (readonly Sheet[])[], ahead: [] as (readonly Sheet[])[] });

  const [w, h] = s ? sizeOf(s.setup) : [1, 1];
  const commit = (l: readonly Sheet[]) => {
    past.current.back = [...past.current.back.slice(1 - UNDO), list];
    past.current.ahead = [];
    onList([...l]);
  };
  const step = (from: "back" | "ahead", to: "back" | "ahead") => {
    const l = past.current[from].pop();
    if (!l) return;
    past.current[to].push(list);
    onList([...l]);
    onIndex(Math.min(index, l.length - 1));
    setPick(null);
  };
  const set = (c: Partial<Sheet>) => saved && commit(list.map((o, i) => (i === index ? { ...saved, ...c } : o)));
  const setPort = (i: number, c: Partial<SheetPort>) => saved && set({ ports: saved.ports.map((p, j) => (j === i ? { ...p, ...c } : p)) });
  const setText = (i: number, c: Partial<SheetText>) => saved && set({ texts: (saved.texts ?? []).map((p, j) => (j === i ? { ...p, ...c } : p)) });
  /** Bağlı sayfa ayarı: aynı adlı ayarı kullanan bütün paftalar birlikte değişir. */
  const setSetup = (c: Partial<SheetSetup>) => {
    if (!saved) return;
    const next = { ...saved.setup, ...c };
    if (!next.name) return set({ setup: next });
    commit(list.map((o) => (o.setup.name === next.name ? { ...o, setup: next } : o)));
    onSetups(setups.map((o) => (o.name === next.name ? next : o)));
  };
  const remove = () => {
    if (!saved || !pick) return;
    set(pick.kind === "port" ? { ports: saved.ports.filter((_, i) => i !== pick.i) } : { texts: (saved.texts ?? []).filter((_, i) => i !== pick.i) });
    setPick(null);
    setInside(false);
  };
  useImperativeHandle(ref, () => ({ tiles: () => setDialog("tiles"), along: () => setDialog("along"), undo: () => step("back", "ahead"), redo: () => step("ahead", "back") }));

  const whole = () => {
    const r = box.current?.getBoundingClientRect();
    if (!r) return;
    const k = Math.max(0.05, Math.min((r.width - 2 * MARGIN) / w, (r.height - 2 * MARGIN) / h));
    setView({ k, x: (r.width - k * w) / 2, y: (r.height - k * h) / 2 });
  };
  useEffect(whole, [open, stage, index, w, h]);
  useEffect(() => {
    setPick(null);
    setInside(false);
    setMode("");
    setRing([]);
    setDraft(null);
  }, [index, open]);

  const want = view.k * MM * devicePixelRatio;
  const room = Math.sqrt((MOST * MM * MM) / (w * h));
  const dpi = Math.floor(Math.min(room, DPIS.find((d) => d >= want) ?? DPIS.at(-1)!));
  const paper: SheetSet | null = s ? { list: list.map((o, i) => (i === index ? s : o)), settings: { ...settings, date: settings.date || today() }, words, crs: epsg, shifts } : null;
  const key = JSON.stringify([paper, index, dpi, revision]);
  const asked = useRef("");
  useEffect(() => {
    if (!open || !paper) return;
    // sürerken çekirdeğe tek istek gider; bitince en son hali sorulur
    const waiting = asked.current !== "";
    asked.current = key;
    if (waiting) return;
    const next = async () => {
      const mine = asked.current;
      const [set, index, dpi] = latest.current;
      try {
        const r = await sheetsJob<{ image: string }>({ do: "show", set: set!, index, dpi });
        setImage({ src: `data:image/png;base64,${r.image}`, key: mine });
        setFault("");
      } catch (e) {
        setImage(null);
        setFault(errorText(e));
      }
      if (asked.current !== mine) return next();
      asked.current = "";
    };
    void next();
  }, [open, key]);
  const latest = useRef<[SheetSet | null, number, number]>([paper, index, dpi]);
  latest.current = [paper, index, dpi];

  const place = (e: { clientX: number; clientY: number }): P2 => {
    const r = box.current!.getBoundingClientRect();
    return [(e.clientX - r.left - view.x) / view.k, h - (e.clientY - r.top - view.y) / view.k];
  };
  const within = (p: P2, f: readonly P2[]) => f.reduce((on, a, i) => {
    const b = f[(i + f.length - 1) % f.length];
    return a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0] ? !on : on;
  }, false);
  /** Yazının kâğıttaki kutusu; genişliği yaklaşıktır, yalnız seçmek içindir. */
  const wordBox = (x: SheetText) => {
    const lines = x.text.split("\n");
    const [a, b] = [Math.max(3, ...lines.map((l) => l.length * x.h * 0.8)), x.h * (1.6 * (lines.length - 1) + 1.3)];
    const [c, q] = [Math.cos((x.rot * Math.PI) / 180), Math.sin((x.rot * Math.PI) / 180)];
    const top = x.h * 1.15;
    return ([[0, top - b], [a, top - b], [a, top], [0, top]] as P2[]).map(([u, v]): P2 => [x.p[0] + u * c - v * q, x.p[1] + u * q + v * c]);
  };
  const frameOf = (a: P2, b: P2) => rectOf([Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])].map((v) => Math.round(v * 10) / 10));
  const addPort = (frame: P2[]) => {
    const f = boxOf(frame);
    setMode("");
    setRing([]);
    if (!saved || f[2] - f[0] < LEAST || f[3] - f[1] < LEAST) return;
    const v = canvas.current?.view();
    const b = extent ?? { x0: -50, y0: -50, x1: 50, y1: 50 };
    const port: SheetPort = { ...PORT, frame, center: v ? [v.x, v.y] : [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2], rot: v ? (v.turn * 180) / Math.PI : 0, scale: v ? fitScale([0, 0, v.width / v.scale, v.height / v.scale], frame) : fitScale([b.x0, b.y0, b.x1, b.y1], frame) };
    set({ ports: [...saved.ports, port] });
    setPick({ kind: "port", i: saved.ports.length });
  };

  const down = (e: PointerEvent) => {
    if (!s || !saved) return;
    (e.currentTarget as HTMLElement).focus();
    const at = place(e);
    if (e.button === 1 || e.button === 2) {
      if (mode === "ring" && e.button === 2) return ring.length > 2 ? addPort(ring) : (setMode(""), setRing([]));
      e.preventDefault();
      drag.current = { kind: "pan", x: e.clientX, y: e.clientY, from: [view.x, view.y] };
      return e.currentTarget.setPointerCapture(e.pointerId);
    }
    if (e.button) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    if (mode === "ring") return setRing([...ring, [Math.round(at[0] * 10) / 10, Math.round(at[1] * 10) / 10]]);
    if (mode === "text") {
      set({ texts: [...(saved.texts ?? []), { p: [Math.round(at[0] * 10) / 10, Math.round(at[1] * 10) / 10], text: t("sheetTextNew"), h: 3.5, rot: 0 }] });
      setPick({ kind: "text", i: saved.texts?.length ?? 0 });
      return setMode("");
    }
    if (mode === "port") return void (drag.current = { kind: "draw", at, to: at });
    const chosen = pick?.kind === "port" ? saved.ports[pick.i] : null;
    const corner = chosen && !inside ? chosen.frame.findIndex((q) => Math.hypot(q[0] - at[0], q[1] - at[1]) * view.k < NEAR) : -1;
    if (corner >= 0) return void (drag.current = { kind: "corner", at, was: saved, corner });
    if (inside && chosen && within(at, chosen.frame)) return void (drag.current = chosen.locked ? null : { kind: "view", at, was: saved, corner: 0 });
    setInside(false);
    const text = (saved.texts ?? []).findLastIndex((x) => within(at, wordBox(x)));
    if (text >= 0) return setPick({ kind: "text", i: text }), void (drag.current = { kind: "text", at, was: saved, corner: text });
    const port = saved.ports.findLastIndex((p) => within(at, p.frame));
    setPick(port < 0 ? null : { kind: "port", i: port });
    if (port >= 0) return void (drag.current = { kind: "move", at, was: saved, corner: port });
    drag.current = { kind: "pan", x: e.clientX, y: e.clientY, from: [view.x, view.y] };
  };
  const move = (e: PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    if (d.kind === "pan") return setView((v) => ({ ...v, x: d.from[0] + e.clientX - d.x, y: d.from[1] + e.clientY - d.y }));
    const at = place(e);
    if (d.kind === "draw") return (d.to = at), setDrawn({ a: d.at, b: at });
    const [dx, dy] = [at[0] - d.at[0], at[1] - d.at[1]];
    if (!draft && Math.hypot(dx, dy) * view.k < 3) return;
    const round = (v: number) => Math.round(v * 10) / 10;
    if (d.kind === "text") return setDraft({ ...d.was, texts: d.was.texts!.map((x, i) => (i === d.corner ? { ...x, p: [round(x.p[0] + dx), round(x.p[1] + dy)] } : x)) });
    const i = d.kind === "move" ? d.corner : pick!.i;
    setDraft({ ...d.was, ports: d.was.ports.map((p, j) => {
      if (j !== i) return p;
      if (d.kind === "move") return { ...p, frame: p.frame.map((q): P2 => [round(q[0] + dx), round(q[1] + dy)]) };
      if (d.kind === "view") {
        const m = turned(p, dx, dy);
        return { ...p, center: [p.center[0] - m[0], p.center[1] - m[1]] };
      }
      const to: P2 = [round(p.frame[d.corner][0] + dx), round(p.frame[d.corner][1] + dy)];
      if (!isRect(p.frame)) return reshape(p, p.frame.map((q, k) => (k === d.corner ? to : q)));
      const f = frameOf(p.frame[(d.corner + 2) % 4], to);
      return f[1][0] - f[0][0] < LEAST || f[2][1] - f[1][1] < LEAST ? p : reshape(p, f);
    }) });
  };
  const up = () => {
    const d = drag.current;
    drag.current = null;
    setDrawn(null);
    if (d?.kind === "draw") addPort(frameOf(d.at, d.to));
    if (draft) {
      commit(list.map((o, i) => (i === index ? draft : o)));
      setDraft(null);
    }
  };
  const wheel = useRef((_: WheelEvent) => {});
  wheel.current = (e) => {
    e.preventDefault();
    const at = place(e);
    const f = Math.exp(-Math.sign(e.deltaY) * Math.min(Math.abs(e.deltaY), 100) * 0.002);
    const port = inside && pick?.kind === "port" ? saved?.ports[pick.i] : null;
    if (port && within(at, port.frame)) {
      if (port.locked) return;
      const b = boxOf(port.frame);
      const [dx, dy] = [at[0] - (b[0] + b[2]) / 2, at[1] - (b[1] + b[3]) / 2];
      const next = { ...port, scale: Math.max(1, Math.round(port.scale / f)) };
      const [m, n] = [turned(port, dx, dy), turned(next, dx, dy)];
      return void setPort(pick!.i, { scale: next.scale, center: [port.center[0] + m[0] - n[0], port.center[1] + m[1] - n[1]] });
    }
    const r = box.current!.getBoundingClientRect();
    const [x, y] = [e.clientX - r.left, e.clientY - r.top];
    setView((v) => {
      const k = Math.min(60, Math.max(0.05, v.k * f));
      return { k, x: x - ((x - v.x) * k) / v.k, y: y - ((y - v.y) * k) / v.k };
    });
  };
  useEffect(() => {
    const el = box.current;
    if (!open || !el) return;
    const on = (e: WheelEvent) => wheel.current(e);
    el.addEventListener("wheel", on, { passive: false });
    return () => el.removeEventListener("wheel", on);
  }, [open, stage, !!saved]);
  const keys = (e: React.KeyboardEvent) => {
    const k = e.key.toLowerCase();
    if (e.key === "Escape") {
      if (mode) setMode(""), setRing([]);
      else if (inside) setInside(false);
      else if (pick) setPick(null);
    } else if (e.key === "Enter" && mode === "ring" && ring.length > 2) addPort(ring);
    else if (e.key === "Delete" || e.key === "Backspace") remove();
    else if (e.key === "Home") whole();
    else if ((e.ctrlKey || e.metaKey) && k === "z") step(e.shiftKey ? "ahead" : "back", e.shiftKey ? "back" : "ahead");
    else if ((e.ctrlKey || e.metaKey) && k === "y") step("ahead", "back");
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const names = useMemo(() => layers.filter((l) => !l.gone && !l.frozen).map((l) => l.name), [layers]);
  if (!saved || !s) return null;
  const port = pick?.kind === "port" ? s.ports[pick.i] : undefined;
  const text = pick?.kind === "text" ? s.texts?.[pick.i] : undefined;
  const path = (f: readonly P2[]) => f.map((p) => `${p[0]},${h - p[1]}`).join(" ");
  const shared = s.setup.name ? list.filter((o) => o.setup.name === s.setup.name).length : 0;
  const shift = (by: number) => {
    const l = [...list];
    [l[index], l[index + by]] = [l[index + by], l[index]];
    commit(l);
    onIndex(index + by);
  };
  const f = port && boxOf(port.frame);
  return (
    <>
      {open && stage && createPortal(
        <div className="paperview" ref={box} tabIndex={0} role="application" aria-label={t("sheetPaper", nameOf(list, index))} data-mode={mode || (inside ? "inside" : "")} data-ready={image?.key === key || undefined}
          onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => ((drag.current = null), setDraft(null), setDrawn(null))} onContextMenu={(e) => e.preventDefault()} onKeyDown={keys}
          onDoubleClick={(e) => {
            if (mode) return;
            const i = saved.ports.findLastIndex((p) => within(place(e), p.frame));
            setInside(i >= 0 && saved.ports[i].view.kind === "plan");
            if (i >= 0) setPick({ kind: "port", i });
          }}>
          <div className="paper" style={{ left: view.x, top: view.y, width: view.k * w, height: view.k * h }}>
            {image && <img src={image.src} alt="" draggable={false} />}
            <svg viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
              {s.ports.map((p, i) => <polygon key={i} points={path(p.frame)} data-port={i} data-picked={pick?.kind === "port" && pick.i === i ? (inside ? "inside" : "on") : undefined} vectorEffect="non-scaling-stroke" />)}
              {text && <polygon points={path(wordBox(text))} data-picked="on" vectorEffect="non-scaling-stroke" />}
              {port && !inside && port.frame.map((q, k) => <rect key={k} x={q[0] - GRIP / view.k} y={h - q[1] - GRIP / view.k} width={(2 * GRIP) / view.k} height={(2 * GRIP) / view.k} />)}
              {drawn && <polygon points={path(frameOf(drawn.a, drawn.b))} data-picked="on" vectorEffect="non-scaling-stroke" />}
              {ring.length > 0 && <polyline points={path(ring)} data-picked="on" vectorEffect="non-scaling-stroke" />}
            </svg>
          </div>
          {fault && <p className="notice" role="status">{fault}</p>}
          {mode && <p className="notice" role="status">{t(`sheetMode_${mode}` as MessageKey)}</p>}
        </div>, stage)}
      <aside className="terrain sheetpanel" hidden={!open} aria-label={t("sheetPanel")}>
        <PanelHead title={t("sheetPanel")} onClose={onClose} />
        <div className="tools">
          <button aria-pressed={mode === "port"} onClick={() => setMode(mode === "port" ? "" : "port")}>{t("sheetPort")}</button>
          <button aria-pressed={mode === "ring"} onClick={() => (setRing([]), setMode(mode === "ring" ? "" : "ring"))}>{t("sheetPortRing")}</button>
          <button aria-pressed={mode === "text"} onClick={() => setMode(mode === "text" ? "" : "text")}>{t("sheetText")}</button>
          <button className="primary" onClick={onPrint}>{t("print")}</button>
        </div>
        {port && f && (
          <>
            <h2>{t("sheetPortTitle")}</h2>
            <Text label={t("dialogName")} value={port.name} placeholder={t("sheetPortName")} onChange={(name) => setPort(pick!.i, { name })} />
            {port.view.kind === "plan" ? (
              <>
                <Check label={t("sheetLock")} title={t("sheetLockTitle")} value={port.locked} onChange={(locked) => setPort(pick!.i, { locked })} />
                <fieldset disabled={port.locked}>
                  <div className="pair">
                    <Num label={t("sheetScale")} value={port.scale} min={1} max={1e6} list={SCALES} onChange={(v) => v && setPort(pick!.i, { scale: v })} />
                    <Num label={t("sheetTurn")} value={Number(((port.rot * 10) / 9).toFixed(4))} min={-400} max={400} onChange={(v) => v !== null && setPort(pick!.i, { rot: (v * 9) / 10 })} />
                  </div>
                  <div className="pair">
                    <Num label={t("sheetEast")} value={Number(port.center[0].toFixed(3))} onChange={(v) => v !== null && setPort(pick!.i, { center: [v, port.center[1]] })} />
                    <Num label={t("sheetNorth")} value={Number(port.center[1].toFixed(3))} onChange={(v) => v !== null && setPort(pick!.i, { center: [port.center[0], v] })} />
                  </div>
                  <div className="tools">
                    <button onClick={() => {
                      const v = canvas.current!.view();
                      setPort(pick!.i, { center: [v.x, v.y], rot: (v.turn * 180) / Math.PI });
                    }}>{t("sheetFromModel")}</button>
                    <button disabled={!extent} onClick={() => {
                      const b = extent!;
                      setPort(pick!.i, { center: [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2], rot: 0, scale: fitScale([b.x0, b.y0, b.x1, b.y1], port.frame) });
                    }}>{t("plotFit")}</button>
                  </div>
                </fieldset>
                <Check label={t("plotGrid")} value={port.grid} onChange={(grid) => setPort(pick!.i, { grid })} />
                <Check label={t("sheetBorder")} value={port.border} onChange={(border) => setPort(pick!.i, { border })} />
                <Check label={t("plotPointLabels")} value={port.pointLabels} onChange={(pointLabels) => setPort(pick!.i, { pointLabels })} />
                <Check label={t("plotTerrain")} title={t("plotTerrainTitle")} value={port.terrain} onChange={(terrain) => setPort(pick!.i, { terrain })} />
                <Checks label={t("sheetLayers")} names={names} on={(n) => !port.hidden.includes(n)} onChange={(n, on) => setPort(pick!.i, { hidden: on ? port.hidden.filter((o) => o !== n) : [...port.hidden, n] })} />
              </>
            ) : <Num label={t("plotProfileScale")} value={port.scale} min={1} max={1e6} list={SCALES} onChange={(v) => v && setPort(pick!.i, { scale: v })} />}
            <p className="hint">{t("sheetPortSize", formatNumber(f[2] - f[0], 1), formatNumber(f[3] - f[1], 1))} {port.view.kind === "plan" && t("sheetPortHint")}</p>
            <div className="tools"><button onClick={remove}>{t("sheetPortRemove")}</button></div>
          </>
        )}
        {text && (
          <>
            <h2>{t("sheetText")}</h2>
            <label className="field">{t("sheetText")}<textarea rows={3} value={text.text} onChange={(e) => setText(pick!.i, { text: e.target.value })} /></label>
            <div className="pair">
              <Num label={t("sheetTextHeight")} value={text.h} min={0.5} max={100} onChange={(v) => v && setText(pick!.i, { h: v })} />
              <Num label={t("sheetTurn")} value={Number(((text.rot * 10) / 9).toFixed(4))} onChange={(v) => v !== null && setText(pick!.i, { rot: (v * 9) / 10 })} />
            </div>
            <p className="hint">{t("sheetFields")}</p>
            <div className="tools"><button onClick={remove}>{t("editDelete")}</button></div>
          </>
        )}
        {!port && !text && (
          <>
            <Text label={t("dialogName")} value={s.name} placeholder={nameOf(list, index)} onChange={(name) => set({ name })} />
            <Text label={t("sheetNumber")} value={s.number ?? ""} placeholder={String(index + 1)} onChange={(number) => set({ number })} />
            <Check label={t("sheetContentsOn")} title={t("sheetContentsTitle")} value={s.contents} onChange={(contents) => set({ contents })} />
            <h2>{t("sheetSetup")}</h2>
            <Choice label={t("sheetSetupSaved")} value={s.setup.name} options={[["", t("sheetSetupOwn")], ...setups.map((o) => [o.name, o.name] as [string, string])]} onChange={(name) => set({ setup: name ? setups.find((o) => o.name === name)! : { ...s.setup, name: "" } })} />
            {shared > 1 && <p className="hint">{t("sheetSetupShared", String(shared))}</p>}
            <SetupFields value={s.setup} onChange={setSetup} />
            <SetupTools setups={setups} current={s.setup} onSave={(name) => {
              const setup = { ...s.setup, name };
              onSetups([...setups.filter((o) => o.name !== name), setup]);
              commit(list.map((o, i) => (i === index || o.setup.name === name ? { ...o, setup } : o)));
            }} onTake={async () => {
              try {
                const path = await pickProject(t("sheetSetupTake").replace(/…$/, ""));
                if (typeof path !== "string") return;
                const r = await sheetsJob<{ sheets: Sheet[]; setups: SheetSetup[] }>({ do: "take", path });
                const fresh = r.setups.filter((o) => !setups.some((x) => x.name === o.name));
                onSetups([...setups, ...fresh]);
                onMessage({ kind: "done", title: t("sheetSetup"), text: t("sheetSetupTaken", String(fresh.length), String(r.setups.length - fresh.length)) });
              } catch (e) {
                onMessage({ kind: "error", title: t("sheetSetup"), text: errorText(e) });
              }
            }} />
            <h2>{t("plotTitles")}</h2>
            {TITLES.map((k) => <Text key={k} label={words[k]} value={settings[k]} onChange={(v) => onSettings({ ...settings, [k]: v })} />)}
            <Text label={words.date} value={settings.date} placeholder={today()} onChange={(date) => onSettings({ ...settings, date })} />
            <p className="hint">{t("sheetFields")}</p>
            <h2>{t("sheetList")}</h2>
            <ol className="sheetlist" aria-label={t("sheetList")}>
              {list.map((_, i) => <li key={i} aria-current={i === index || undefined}><button onClick={() => onIndex(i)}><b>{numberOf(list, i)}</b> {nameOf(list, i)}</button></li>)}
            </ol>
            <div className="tools">
              <button disabled={!index} onClick={() => shift(-1)}>{t("sheetUp")}</button>
              <button disabled={index === list.length - 1} onClick={() => shift(1)}>{t("sheetDown")}</button>
              <button onClick={() => setDialog("tiles")}>{t("sheetTiles")}</button>
              <button onClick={() => setDialog("along")}>{t("sheetAlong")}</button>
            </div>
          </>
        )}
      </aside>
      {dialog && <SetDialog kind={dialog} setup={s.setup} extent={extent} canvas={canvas} epsg={epsg} shifts={shifts} words={words} onClose={() => setDialog("")} onMade={(made) => {
        commit([...list, ...made]);
        onIndex(list.length);
      }} />}
    </>
  );
}

function SetupTools({ setups, current, onSave, onTake }: { setups: readonly SheetSetup[]; current: SheetSetup; onSave(name: string): void; onTake(): Promise<void> }) {
  const [name, setName] = useState<string | null>(null);
  const keep = async () => {
    const n = name!.trim();
    if (!n || (setups.some((o) => o.name === n) && n !== current.name && !(await confirmRemove(t("sheetSetupReplace", n))))) return;
    onSave(n);
    setName(null);
  };
  return name === null ? (
    <div className="tools"><button onClick={() => setName(current.name)}>{t("sheetSetupSave")}</button><button onClick={() => void onTake()}>{t("sheetSetupTake")}</button></div>
  ) : (
    <form className="tools" onSubmit={(e) => (e.preventDefault(), void keep())}>
      <input autoFocus aria-label={t("sheetSetupName")} placeholder={t("sheetSetupName")} value={name} onChange={(e) => setName(e.target.value)} />
      <button className="primary">{t("dialogSave")}</button>
      <button type="button" aria-label={t("dialogCancel")} onClick={() => setName(null)}><Icon name="close" size={12} width={2} /></button>
    </form>
  );
}

/** Ulusal bölümleme ya da yol boyunca pafta seti kurar. */
function SetDialog({ kind, setup, extent, canvas, epsg, shifts, words, onMade, onClose }: { kind: "tiles" | "along"; setup: SheetSetup; extent: Box | null; canvas: RefObject<CanvasHandle | null>; epsg: number; shifts: readonly number[]; words: Record<string, string>; onMade(l: Sheet[]): void; onClose(): void }) {
  const [scale, setScale] = useState(1000);
  const [area, setArea] = useState<"all" | "view">("all");
  const [s, setS] = useState<SheetSetup>({ ...SETUP, ...setup });
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const make = async () => {
    setBusy(true);
    setFault("");
    try {
      const b = area === "view" || !extent ? canvas.current!.seen() : [extent.x0, extent.y0, extent.x1, extent.y1];
      const made = await sheetsJob<Sheet[]>(kind === "tiles" ? { do: "tiles", area: b, scale, setup: s, crs: epsg, shifts } : { do: "along", scale, setup: s, name: t("sheetAlongName"), words });
      onMade(made);
      onClose();
    } catch (e) {
      setFault(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  const list = kind === "tiles" ? [500, 1000, 2000, 5000, 10000, 25000, 50000, 100000] : SCALES;
  return (
    <Dialog title={t(kind === "tiles" ? "sheetTiles" : "sheetAlong").replace(/…$/, "")} onClose={onClose}>
      <div className="exportdialog">
        <p className="hint">{t(kind === "tiles" ? "sheetTilesHint" : "sheetAlongHint")}</p>
        {kind === "tiles" ? <Choice label={t("sheetScale")} value={String(scale)} options={list.map((v) => [String(v), `1:${v}`] as const)} onChange={(v) => setScale(Number(v))} />
          : <Num label={t("sheetScale")} value={scale} min={1} max={1e6} list={list} onChange={(v) => v && setScale(v)} />}
        {kind === "tiles" && <Choice label={t("printArea")} value={area} options={[["all", t("printArea_all")] as const, ["view", t("printArea_view")] as const]} onChange={(v: "view" | "all") => setArea(v)} />}
        <SetupFields value={s} onChange={(c) => setS({ ...s, ...c, name: "" })} />
        {fault && <p className="warn" role="status">{fault}</p>}
        <div className="acts"><button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={busy} onClick={() => void make()}>{t("sheetMake")}</button></div>
      </div>
    </Dialog>
  );
}
