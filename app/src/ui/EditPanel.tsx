import { useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref, type RefObject } from "react";
import { formatCount, formatExact, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import {
  editAll, editInfo, editOutline, editPick, editSnap, editWindow, errorText, type Change, type EditState, type Info, type P2, type Shape, type Snap,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { arc3, area, azimuth, circle, distance, flatten, nextName, ortho, parseAngle, parseInput, tangentBulge, type Vertex } from "./draft";

type Point = { x: number; y: number };
export interface EditHandle {
  cursor(p: Point | null): void;
  click(p: Point, shift: boolean): void;
  window(a: Point, b: Point, done: boolean, shift: boolean): void;
  finish(): void;
}
interface Props {
  ref: Ref<EditHandle>;
  open: boolean;
  canvas: RefObject<CanvasHandle | null>;
  layers: { name: string; color: number }[];
  visible: readonly boolean[];
  canUndo: boolean;
  canRedo: boolean;
  /** Değişikliği uygular, ekranı yeniler; olmazsa hata atar. */
  run(c: Change): Promise<EditState>;
}

const TOOLS = {
  draw: ["line", "rect", "circle", "arc", "point", "text"],
  change: ["move", "copy", "rotate", "scale", "mirror", "offset", "trim", "extend", "fillet", "split", "addVertex"],
  look: ["measure"],
} as const;
type Tool = "select" | (typeof TOOLS)[keyof typeof TOOLS][number];
/** önce nesne seçimi isteyenler */
const ON_SELECTION: readonly Tool[] = ["move", "copy", "rotate", "scale", "mirror"];
/** tıklanan nesnede çalışanlar */
const ON_OBJECT: readonly Tool[] = ["offset", "trim", "extend", "fillet", "split", "addVertex"];
const key = (t: string) => `edit${t[0].toUpperCase()}${t.slice(1)}` as MessageKey;

/** Yakalama ve seçme uzaklığı, CSS pikseli. */
const REACH = 10;
const [SELECTED, DRAFT, SNAP, HOVER] = ["#5cb8ff", "#ff7ad9", "#ffe14d", "#ffffff"];
/** ACI: katmanınki, kırmızı … beyaz */
const COLORS = [256, 1, 2, 3, 4, 5, 6, 7];

const css = (argb: number) => `#${(argb & 0xffffff).toString(16).padStart(6, "0")}`;

export function EditPanel({ ref, open, canvas, layers, visible, canUndo, canRedo, run }: Props) {
  const [tool, setTool] = useState<Tool>("select");
  const [ids, setIds] = useState<number[]>([]);
  const [info, setInfo] = useState<Info | null>(null);
  const [note, setNote] = useState("");
  const [hint, setHint] = useState("");
  const [layer, setLayer] = useState("0");
  const [newLayer, setNewLayer] = useState("");
  const [typed, setTyped] = useState("");
  const [snapping, setSnapping] = useState(true);
  const [square, setSquare] = useState(false);
  const [useZ, setUseZ] = useState(false);
  const [keep, setKeep] = useState(true);
  const [form, setForm] = useState({ z: "0", name: "1", code: "", text: "", height: "2", angle: "0", distance: "5", radius: "5", digits: "2" });
  /** seçilen nesnenin düzenlenen alanları; null: dokunulmadı */
  const [props, setProps] = useState<{ text?: string; height?: string; z?: string }>({});
  const input = useRef<HTMLInputElement>(null);
  const work = useRef({
    open, tool, ids, visible, snapping, square, useZ, keep, form, layer,
    live: true,
    at: null as P2 | null,
    snap: null as Snap | null,
    /** imlecin altındaki nesne */
    hover: [] as P2[][], hoverId: null as number | null,
    points: [] as Vertex[],
    curved: false,
    /** taşınan köşe */
    grip: -1,
    /** `ON_SELECTION`: seçim bitti */
    ready: false,
    /** yuvarlatma ve ötelemede ilk nesne */
    first: null as { id: number; at: P2; shape: P2[][] } | null,
    outline: [] as P2[][],
    single: null as Info["single"],
    box: null as { a: P2; b: P2 } | null,
    seeking: false,
    chain: Promise.resolve() as Promise<unknown>,
  });
  const c = work.current;
  Object.assign(c, { open, tool, ids, visible, snapping, square, useZ, keep, form, layer });

  const last = (): P2 | null => {
    const p = c.points.at(-1);
    if (p) return [p[0], p[1]];
    const v = c.grip >= 0 ? c.single?.vertices[c.grip] : null;
    return v ? [v[0], v[1]] : null;
  };
  /** İmlecin araçtaki yeri: yakalanan nokta, dik kip ya da kendisi. */
  const aim = (): P2 | null => {
    if (c.snap) return [c.snap.x, c.snap.y];
    const from = last();
    return c.at && (c.square && from ? ortho(from, c.at) : c.at);
  };
  const picks = () => ON_OBJECT.includes(c.tool) && !(c.tool === "offset" && c.first);
  const selecting = () => c.tool === "select" ? c.grip < 0 : ON_SELECTION.includes(c.tool) && !c.ready;

  /** Seçimin aracın şimdiki yerindeki hali. */
  const moved = (p: P2): P2[][] | null => {
    const [a, b] = c.points;
    if (!a || !c.outline.length) return null;
    let f: ((q: P2) => P2) | null = null;
    if (c.tool === "move" || c.tool === "copy") f = ([x, y]) => [x + p[0] - a[0], y + p[1] - a[1]];
    else if (c.tool === "mirror") {
      const l = distance(a, p);
      if (!l) return null;
      const [ux, uy] = [(p[0] - a[0]) / l, (p[1] - a[1]) / l];
      f = ([x, y]) => {
        const k = 2 * ((x - a[0]) * ux + (y - a[1]) * uy);
        return [a[0] * 2 + k * ux - x, a[1] * 2 + k * uy - y];
      };
    } else if (b && c.tool === "rotate") {
      const r = Math.atan2(p[1] - a[1], p[0] - a[0]) - Math.atan2(b[1] - a[1], b[0] - a[0]);
      const [cos, sin] = [Math.cos(r), Math.sin(r)];
      f = ([x, y]) => [a[0] + (x - a[0]) * cos - (y - a[1]) * sin, a[1] + (x - a[0]) * sin + (y - a[1]) * cos];
    } else if (b && c.tool === "scale") {
      const k = distance(a, p) / distance(a, b);
      f = ([x, y]) => [a[0] + (x - a[0]) * k, a[1] + (y - a[1]) * k];
    }
    return f && c.outline.map((l) => l.map(f!));
  };

  const paint = useCallback(() => {
    const s: Sketch = { shapes: [], marks: [] };
    const line = (points: P2[], color: string, more = {}) => points.length > 1 && s.shapes.push({ points, color, ...more });
    let measure = "";
    if (c.open) {
      const p = aim();
      for (const l of c.hover) line(l, HOVER, { width: 1 });
      for (const l of c.first?.shape ?? []) line(l, SELECTED);
      for (const l of c.outline) line(l, SELECTED, { width: 2 });
      if (c.tool === "select" && c.single) c.single.vertices.slice(0, 500).forEach((v, i) => s.marks.push({ at: [v[0], v[1]], color: i === c.grip ? DRAFT : SELECTED, square: true }));
      const v = c.points;
      if (p) {
        const q: Vertex = [p[0], p[1], 0, 0];
        for (const l of moved(p) ?? []) line(l, DRAFT, { width: 1 });
        if (c.grip >= 0) {
          const from = last();
          if (from) line([from, p], DRAFT, { dashed: true });
        } else if (c.tool === "line" || c.tool === "measure") {
          const bent = v.map((x, i): Vertex => (i === v.length - 1 && c.curved ? [x[0], x[1], x[2], tangentBulge(v, p)] : x));
          if (v.length) line(flatten([...bent, q]), DRAFT, c.tool === "measure" && v.length > 1 ? { fill: "#ff7ad922" } : {});
        } else if (c.tool === "rect" && v[0]) line([[v[0][0], v[0][1]], [p[0], v[0][1]], p, [v[0][0], p[1]]], DRAFT, { closed: true });
        else if (c.tool === "circle" && v[0]) line(circle([v[0][0], v[0][1]], distance(v[0], p)), DRAFT);
        else if (c.tool === "arc" && v.length) line(v.length > 1 ? arc3([v[0][0], v[0][1]], [v[1][0], v[1][1]], p) : [[v[0][0], v[0][1]], p], DRAFT);
        else if (v.length) line([[v.at(-1)![0], v.at(-1)![1]], p], DRAFT, { dashed: true });
        const from = last();
        if (from && c.tool !== "text") measure = `${formatNumber(distance(from, p), 3)} m · ${formatNumber(azimuth(from, p), 4)} g`;
        if (c.tool === "measure" && v.length > 1) {
          const all = flatten([...v, q]);
          let total = 0;
          for (let i = 1; i < all.length; i++) total += distance(all[i - 1], all[i]);
          measure += ` · ${t("editTotal")} ${formatNumber(total, 3)} m · ${t("editArea")} ${formatNumber(Math.abs(area(all)), 2)} m²`;
        }
      }
      for (const x of v) s.marks.push({ at: [x[0], x[1]], color: DRAFT });
      if (c.box) {
        const { a, b } = c.box;
        const crossing = b[0] < a[0];
        line([a, [b[0], a[1]], b, [a[0], b[1]]], crossing ? "#5fbf6a" : SELECTED, { closed: true, width: 1, dashed: crossing, fill: crossing ? "#5fbf6a22" : "#5cb8ff22" });
      }
      if (c.snap) s.marks.push({ at: [c.snap.x, c.snap.y], color: SNAP, label: t(`snap_${c.snap.kind}`) });
    }
    setHint(measure);
    canvas.current?.sketch(s, 1);
  }, []);
  useEffect(paint);
  useEffect(() => {
    c.live = true;
    return () => {
      c.live = false;
      canvas.current?.sketch({ shapes: [], marks: [] }, 1);
    };
  }, []);

  /** İmlecin altında ne var: araç nokta istiyorsa yakalama, nesne istiyorsa nesne. Aynı anda tek istek. */
  const seek = useCallback(async () => {
    if (c.seeking) return;
    c.seeking = true;
    try {
      for (;;) {
        const { at, tool } = c;
        const max = REACH * canvas.current!.pixel();
        const object = c.open && at && (selecting() || picks());
        const id = object ? await editPick(at[0], at[1], max, c.visible).catch(() => null) : null;
        const points = c.open && at && c.snapping && !object;
        const snap = points ? await editSnap(at[0], at[1], max, last(), c.visible).catch(() => null) : null;
        if (id !== c.hoverId) c.hover = id === null || c.ids.includes(id) ? [] : await editOutline([id]).catch(() => []);
        c.hoverId = id;
        if (!c.live) return;
        if (c.at !== at || c.tool !== tool) continue;
        c.snap = snap;
        paint();
        return;
      }
    } finally {
      c.seeking = false;
    }
  }, []);

  /** Araç durumunu sıfırlar; seçim kalır. */
  const reset = () => Object.assign(c, { points: [], first: null, grip: -1, ready: c.ids.length > 0, snap: null, hover: [], hoverId: null, box: null });
  const choose = (next: Tool) => {
    (document.activeElement as HTMLElement | null)?.blur();
    c.tool = next;
    reset();
    setTool(next);
    setNote("");
  };
  const select = async (next: number[]) => {
    c.ids = next;
    setIds(next);
    setProps({});
    const [outline, info] = next.length ? await Promise.all([editOutline(next), editInfo(next)]).catch(() => [[], null] as const) : [[], null];
    if (!c.live || c.ids !== next) return;
    c.outline = outline as P2[][];
    c.single = info?.single ?? null;
    if (c.grip >= (c.single?.vertices.length ?? 0)) c.grip = -1;
    setInfo(info);
    paint();
  };
  /** İstekler sırayla gider; hata panelde yazılır. */
  const act = async (request: Change, after: "select" | "clear" | "keep" = "clear"): Promise<EditState | null> => {
    const job = c.chain.then(() => run(request));
    c.chain = job.catch(() => {});
    try {
      const s = await job;
      setNote(s.skipped ? t("editSkipped", formatCount(s.skipped)) : "");
      if (after !== "keep") await select(after === "select" ? s.added : []);
      return s;
    } catch (e) {
      setNote(errorText(e));
      return null;
    }
  };
  const add = (shape: Shape, after: "clear" | "keep" = "keep") => act({ cmd: "add", shapes: [shape], layer: c.layer }, after);
  const z = () => parseNumber(c.form.z) || 0;

  /** Yazılan nokta; ekranın dışındaysa görünüm ona gider. */
  const place = (p: P2, height: number | null) => {
    canvas.current?.reveal(p);
    c.snap = null;
    void step(p, height);
  };
  /** Araca bir nokta verir. */
  const step = async (p: P2, height: number | null) => {
    const v = c.points;
    const h = height ?? (c.useZ && c.snap ? c.snap.z : z());
    const q: Vertex = [p[0], p[1], h, 0];
    if (c.grip >= 0) {
      const index = c.grip;
      c.grip = -1;
      const old = c.single!.vertices[index];
      return void (await act({ cmd: "vertex", id: c.ids[0], index, to: [p[0], p[1], height ?? (c.useZ && c.snap ? c.snap.z : old[2])] }, "select"));
    }
    const at = (i: number): P2 => [v[i][0], v[i][1]];
    switch (c.tool) {
      case "line":
      case "measure": {
        const b = v.at(-1);
        if (b && b[0] === q[0] && b[1] === q[1]) return;
        if (b && c.curved) b[3] = tangentBulge(v, p);
        // ilk noktaya dönülürse kapanır
        if (c.tool === "line" && v.length > 2 && v[0][0] === q[0] && v[0][1] === q[1]) return close();
        v.push(q);
        break;
      }
      case "rect": {
        if (!v.length) v.push(q);
        else {
          const [x, y] = at(0);
          const k = v[0][2];
          c.points = [];
          await add({ kind: "path", closed: true, points: [[x, y, k, 0], [p[0], y, k, 0], [p[0], p[1], k, 0], [x, p[1], k, 0]] });
        }
        break;
      }
      case "circle": {
        if (!v.length) v.push(q);
        else {
          const o = at(0);
          const k = v[0][2];
          c.points = [];
          await add({ kind: "circle", c: o, r: distance(o, p), z: k });
        }
        break;
      }
      case "arc": {
        if (v.length < 2) v.push(q);
        else {
          const [a, b, k] = [at(0), at(1), v[0][2]];
          c.points = [];
          await add({ kind: "arc", a, b, c: p, z: k });
        }
        break;
      }
      case "point": {
        const { name, code } = c.form;
        if (await add({ kind: "point", p: [p[0], p[1], h], name, code })) setForm((f) => ({ ...f, name: nextName(name) }));
        break;
      }
      case "text": {
        const height = parseNumber(c.form.height);
        const rot = parseAngle(c.form.angle || "0");
        if (!c.form.text.trim() || !height || !(height > 0) || Number.isNaN(rot)) return setNote(t("editTextFirst"));
        await add({ kind: "text", p: [p[0], p[1], h], height, rot, text: c.form.text });
        break;
      }
      case "move":
      case "copy": {
        if (!v.length) v.push(q);
        else {
          const d: P2 = [p[0] - v[0][0], p[1] - v[0][1]];
          if (c.tool === "copy") await act({ cmd: "move", ids: c.ids, d, copy: true }, "keep");
          else {
            c.points = [];
            await act({ cmd: "move", ids: c.ids, d, copy: false }, "select");
          }
        }
        break;
      }
      case "mirror": {
        if (!v.length) v.push(q);
        else {
          const a = at(0);
          c.points = [];
          await act({ cmd: "mirror", ids: c.ids, a, b: p, copy: c.keep }, "select");
        }
        break;
      }
      case "rotate":
      case "scale": {
        if (v.length < 2) {
          if (!v.length || distance(v[0], q)) v.push(q);
        } else {
          const [a, b] = [at(0), at(1)];
          const turn = Math.atan2(p[1] - a[1], p[0] - a[0]) - Math.atan2(b[1] - a[1], b[0] - a[0]);
          await apply(a, c.tool === "rotate" ? (turn * 180) / Math.PI : distance(a, p) / distance(a, b));
        }
        break;
      }
      case "offset": {
        const [first, d] = [c.first, parseNumber(c.form.distance)];
        if (!first || !d || !(d > 0)) return setNote(t("editDistanceFirst"));
        c.first = null;
        await act({ cmd: "offset", id: first.id, distance: d, side: p }, "keep");
        break;
      }
    }
    paint();
  };
  /** Döndürme açısı ya da ölçek yazıldı veya gösterildi. */
  const apply = (at: P2, v: number) => {
    c.points = [];
    return act(c.tool === "rotate" ? { cmd: "rotate", ids: c.ids, c: at, deg: v, copy: false } : { cmd: "scale", ids: c.ids, c: at, k: v, copy: false }, "select");
  };
  const close = () => {
    const points = c.points;
    if (points.length < 3 || c.tool !== "line") return;
    if (c.curved) points[points.length - 1][3] = tangentBulge(points, [points[0][0], points[0][1]]);
    c.points = [];
    void add({ kind: "path", points, closed: true });
  };
  /** Sağ tık, Enter: süren çizimi bitirir, yoksa seçime döner. */
  const finish = () => {
    if (!c.open) return;
    const points = c.points;
    if (selecting() && c.tool !== "select" && c.ids.length) {
      c.ready = true;
      return paint();
    }
    if (c.tool === "line" && points.length) {
      c.points = [];
      if (points.length > 1) void add({ kind: "path", points });
      return paint();
    }
    if (points.length || c.first || c.grip >= 0) {
      reset();
      return paint();
    }
    choose("select");
  };

  const object = async (p: P2) => {
    const max = REACH * canvas.current!.pixel();
    const id = await editPick(p[0], p[1], max, c.visible).catch(() => null);
    if (id === null) return setNote(t("editNothing"));
    setNote("");
    const target = { id, x: p[0], y: p[1] };
    switch (c.tool) {
      case "trim":
      case "extend":
        return void (await act({ cmd: c.tool, ...target, visible: c.visible }));
      case "split":
      case "addVertex": {
        const s = c.snapping ? await editSnap(p[0], p[1], max, null, c.visible).catch(() => null) : null;
        const at = s ? { id, x: s.x, y: s.y } : target;
        return void (await act({ cmd: c.tool === "split" ? "split" : "insertVertex", ...at }, "select"));
      }
      case "offset":
        c.first = { id, at: p, shape: await editOutline([id]) };
        return paint();
      case "fillet": {
        const r = parseNumber(c.form.radius) ?? 0;
        if (Number.isNaN(r)) return setNote(t("edit_invalid"));
        if (!c.first) {
          c.first = { id, at: p, shape: await editOutline([id]) };
          return paint();
        }
        const { id: a, at: pa } = c.first;
        c.first = null;
        await act({ cmd: "fillet", a, pa, b: id, pb: p, r });
      }
    }
  };
  const pick = async (p: P2, shift: boolean) => {
    const max = REACH * canvas.current!.pixel();
    if (c.tool === "select" && c.single && !shift) {
      const far = c.single.vertices.map((v) => distance(v, p));
      const k = far.indexOf(Math.min(...far));
      if (far[k] <= max * 0.8) {
        c.grip = k;
        return paint();
      }
    }
    const id = await editPick(p[0], p[1], max, c.visible).catch(() => null);
    c.hover = [];
    c.hoverId = null;
    if (id === null) return shift || c.tool !== "select" ? undefined : select([]);
    const add = shift || c.tool !== "select";
    return select(add ? (c.ids.includes(id) ? c.ids.filter((i) => i !== id) : [...c.ids, id]) : [id]);
  };
  /** Tıklamalar sırayla işlenir: yakalama sonucu beklenir. */
  const click = async (p: Point, shift: boolean) => {
    if (!c.open) return;
    const at: P2 = [p.x, p.y];
    c.at = at;
    if (selecting()) return pick(at, shift);
    if (picks()) return object(at);
    c.snap = c.snapping ? await editSnap(p.x, p.y, REACH * canvas.current!.pixel(), last(), c.visible).catch(() => null) : null;
    const q = c.snap ? ([c.snap.x, c.snap.y] as P2) : c.square && last() ? ortho(last()!, at) : at;
    return step(q, null);
  };
  const clicks = useRef(Promise.resolve() as Promise<unknown>);

  const enter = () => {
    const from = last();
    const s = typed.trim();
    if (!s) return finish();
    const p = parseInput(s, from, c.points.length > 0 && (c.tool === "circle" || c.tool === "scale"));
    const angle = c.tool === "rotate" ? parseAngle(s) : NaN;
    setNote("");
    if (c.points.length && !Number.isNaN(angle)) void apply(last()!, angle);
    else if (p && "point" in p) place([p.point[0], p.point[1]], p.point[2]);
    else if (p && from && c.points.length) {
      const a = aim();
      if (c.tool === "scale") void apply([c.points[0][0], c.points[0][1]], p.number);
      else if (c.tool === "circle") place([from[0] + p.number, from[1]], null);
      // imlecin gösterdiği yönde uzunluk
      else if (a && distance(from, a)) place([from[0] + ((a[0] - from[0]) * p.number) / distance(from, a), from[1] + ((a[1] - from[1]) * p.number) / distance(from, a)], null);
      else return setNote(t("editBadInput"));
    } else return setNote(t("editBadInput"));
    setTyped("");
  };
  const remove = () => {
    if (c.grip >= 0) {
      const index = c.grip;
      c.grip = -1;
      void act({ cmd: "vertex", id: c.ids[0], index, to: null }, "select");
    } else if (c.ids.length) void act({ cmd: "delete", ids: c.ids });
  };
  const undo = (cmd: "undo" | "redo") => {
    reset();
    void act({ cmd });
  };

  useImperativeHandle(ref, () => ({
    cursor(p) {
      c.at = p && [p.x, p.y];
      if (!c.open) return;
      if (!p) c.snap = null;
      paint();
      void seek();
    },
    click: (p, shift) => void (clicks.current = clicks.current.then(() => click(p, shift)).catch((e) => setNote(errorText(e)))),
    window(a, b, done, shift) {
      if (!c.open || !selecting()) return;
      c.box = done ? null : { a: [a.x, a.y], b: [b.x, b.y] };
      paint();
      if (!done) return;
      // soldan sağa: içindekiler; sağdan sola: değenler de
      clicks.current = clicks.current.then(async () => {
        const found = await editWindow([a.x, a.y], [b.x, b.y], b.x < a.x, c.visible);
        await select(shift || c.tool !== "select" ? [...new Set([...c.ids, ...found])] : found);
      });
    },
    finish: () => void (clicks.current = clicks.current.then(finish)),
  }));

  const actions = useRef({ finish, undo, choose, remove, close, select });
  actions.current = { finish, undo, choose, remove, close, select };
  useEffect(() => {
    if (!open) return;
    const down = (e: KeyboardEvent) => {
      const a = actions.current;
      const field = e.target instanceof HTMLElement && (/^(TEXTAREA|SELECT)$/.test(e.target.tagName) || (e.target instanceof HTMLInputElement && e.target.type !== "checkbox"));
      if (e.key === "F3" || e.key === "F8") {
        e.preventDefault();
        (e.key === "F3" ? setSnapping : setSquare)((v) => !v);
      } else if (e.key === "Escape") {
        if (field) (e.target as HTMLElement).blur();
        if (c.points.length || c.first || c.grip >= 0) {
          reset();
          paint();
        } else if (c.tool !== "select") a.choose("select");
        else void a.select([]);
      } else if (field) return;
      else if (e.ctrlKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        a.undo(e.shiftKey ? "redo" : "undo");
      } else if (e.ctrlKey && e.key.toLowerCase() === "y") {
        e.preventDefault();
        a.undo("redo");
      } else if (e.ctrlKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        void editAll(c.visible).then(a.select, () => {});
      } else if (e.ctrlKey || e.altKey || e.metaKey) return;
      else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) a.finish();
      else if (e.key === "Delete") a.remove();
      else if (e.key === "Backspace" && c.points.length) {
        c.points.pop();
        paint();
      } else if (c.tool === "line" && c.points.length && e.key.toLowerCase() === "c") a.close();
      else if (c.tool === "line" && c.points.length && e.key.toLowerCase() === "a") {
        c.curved = !c.curved;
        paint();
      } else if (/^[\d@+\-.]$/.test(e.key)) input.current?.focus(); // yazılan karakter alana düşer
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, [open]);

  const field = (k: keyof typeof form, label: string, ok: (s: string) => boolean = (s) => Number.isFinite(parseNumber(s) ?? 0)) => (
    <label className="field">
      {label}
      <input value={form[k]} aria-invalid={!ok(form[k])} onChange={(e) => setForm({ ...form, [k]: e.target.value })} />
    </label>
  );
  const check = (label: string, on: boolean, set: (v: boolean) => void, title?: string) => (
    <label className="check" title={title}>
      <input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />
      {label}
    </label>
  );
  const positive = (s: string) => (parseNumber(s) ?? 0) > 0;
  const buttons = (list: readonly Tool[]) => (
    <div className="tools">
      {list.map((k) => (
        <button key={k} aria-pressed={tool === k} onClick={() => choose(tool === k ? "select" : k)} title={t(`${key(k)}Hint` as MessageKey)}>{t(key(k))}</button>
      ))}
    </div>
  );
  const setProp = (change: Omit<Extract<Change, { cmd: "props" }>, "cmd" | "ids">) => void act({ cmd: "props", ids, ...change }, "select");
  const s = info?.single;
  const apply1 = () => {
    const [height, z] = [props.height, props.z].map((v) => (v === undefined ? undefined : parseNumber(v) ?? undefined));
    if ([height, z].some(Number.isNaN)) return setNote(t("edit_invalid"));
    setProp({ height, z, text: props.text });
  };
  const color = layers.find((l) => l.name === layer)?.color ?? 0xffffff;
  const label = (areas: boolean) => {
    const [height, digits] = [parseNumber(form.height), parseNumber(form.digits)];
    if (!height || !(height > 0) || digits === null || !(digits >= 0 && digits <= 6)) return setNote(t("edit_invalid"));
    void act({ cmd: "label", ids, area: areas, height, digits: Math.round(digits), layer }, "keep");
  };

  return (
    <aside className="terrain edit" aria-label={t("edit")} hidden={!open}>
      <h2>{t("edit")}</h2>
      <div className="pair">
        <button onClick={() => undo("undo")} disabled={!canUndo} title="Ctrl+Z">{t("editUndo")}</button>
        <button onClick={() => undo("redo")} disabled={!canRedo} title="Ctrl+Y">{t("editRedo")}</button>
      </div>
      <p className="hint" role="note">{t(tool !== "select" && selecting() ? "editSelectFirst" : (`${key(tool)}Hint` as MessageKey))}</p>
      <form onSubmit={(e) => (e.preventDefault(), enter())}>
        <label className="field" title={t("editInputTitle")}>
          {t("editInput")}
          <input ref={input} value={typed} placeholder={t("editInputHint")} onChange={(e) => setTyped(e.target.value)} />
        </label>
      </form>
      <p className="measure" aria-label={t("editMeasured")}>{hint || "\u00a0"}</p>
      {note && <p className="warn" role="status">{note}</p>}
      {check(t("editSnap"), snapping, setSnapping, "F3")}
      {check(t("editOrtho"), square, setSquare, "F8")}
      {check(t("editSnapZ"), useZ, setUseZ, t("editSnapZTitle"))}
      <h2>{t("editDraw")}</h2>
      {buttons(TOOLS.draw)}
      <label className="field">
        {t("editLayer")}
        <select value={layer} onChange={(e) => setLayer(e.target.value)}>
          {layers.map((l) => <option key={l.name}>{l.name}</option>)}
        </select>
      </label>
      <form className="pair" onSubmit={async (e) => {
        e.preventDefault();
        const name = newLayer.trim();
        if (name && (await act({ cmd: "layer", name, color: 0xffffff }, "keep"))) {
          setLayer(layers.find((l) => l.name.toUpperCase() === name.toUpperCase())?.name ?? name);
          setNewLayer("");
        }
      }}>
        <input value={newLayer} placeholder={t("editNewLayer")} aria-label={t("editNewLayer")} onChange={(e) => setNewLayer(e.target.value)} />
        <input type="color" className="swatch" aria-label={t("editLayerColor", layer)} title={t("editLayerColor", layer)} value={css(color)}
          onChange={(e) => void act({ cmd: "layer", name: layer, color: parseInt(e.target.value.slice(1), 16) }, "keep")} />
      </form>
      <div className="pair">
        {field("z", t("editZ"))}
        {tool === "point" && field("name", t("editName"), () => true)}
        {tool === "point" && field("code", t("editCode"), () => true)}
        {tool === "text" && field("height", t("editHeight"), positive)}
        {tool === "text" && field("angle", t("editAngle"), (s) => !Number.isNaN(parseAngle(s || "0")))}
      </div>
      {tool === "text" && field("text", t("editText"), () => true)}
      <h2>{t("editChange")}</h2>
      {buttons(TOOLS.change)}
      {tool === "offset" && field("distance", t("editDistance"), positive)}
      {tool === "fillet" && field("radius", t("editRadius"), (s) => (parseNumber(s) ?? 0) >= 0)}
      {tool === "mirror" && check(t("editKeep"), keep, setKeep)}
      <div className="tools">
        <button disabled={!ids.length} onClick={remove} title="Delete">{t("editDelete")}</button>
        <button disabled={!ids.length} onClick={() => void act({ cmd: "explode", ids }, "select")}>{t("editExplode")}</button>
        <button disabled={ids.length < 2} onClick={() => void act({ cmd: "join", ids }, "select")}>{t("editJoin")}</button>
        <button aria-pressed={tool === "measure"} onClick={() => choose(tool === "measure" ? "select" : "measure")}>{t("editMeasure")}</button>
      </div>
      {info && info.count > 0 && (
        <>
          <h2>{t("editSelection")} <small>{formatCount(info.count)}</small></h2>
          <dl>
            {Object.entries(info.kinds).map(([k, n]) => [<dt key={k}>{t(`kind_${k}` as MessageKey)}</dt>, <dd key={`${k}=`}>{formatCount(n)}</dd>])}
            {info.length !== null && <><dt>{t("editLength")}</dt><dd>{formatNumber(info.length, 3)} m</dd></>}
            {info.area !== null && <><dt>{t("editArea")}</dt><dd>{formatNumber(info.area, 2)} m²</dd></>}
            {s?.radius != null && <><dt>{t("editRadiusOf")}</dt><dd>{formatNumber(s.radius, 3)} m</dd></>}
            {s?.name && <><dt>{t("editName")}</dt><dd>{s.name}</dd></>}
            {s?.code && <><dt>{t("editCode")}</dt><dd>{s.code}</dd></>}
          </dl>
          <div className="pair">
            <label className="field">
              {t("editLayerOf")}
              <select value={info.layer ?? ""} onChange={(e) => setProp({ layer: e.target.value })}>
                {info.layer === null && <option value="">{t("editMixed")}</option>}
                {layers.map((l) => <option key={l.name}>{l.name}</option>)}
              </select>
            </label>
            <label className="field">
              {t("editColor")}
              <select value={info.color ?? ""} onChange={(e) => setProp({ color: Number(e.target.value) })}>
                {info.color === null && <option value="">{t("editMixed")}</option>}
                {info.color !== null && !COLORS.includes(info.color) && <option value={info.color}>{info.color}</option>}
                {COLORS.map((k) => <option key={k} value={k}>{t(`color_${k}` as MessageKey)}</option>)}
              </select>
            </label>
          </div>
          <form onSubmit={(e) => (e.preventDefault(), apply1())}>
            {s?.text != null && (
              <label className="field">{t("editText")}<input value={props.text ?? s.text} onChange={(e) => setProps({ ...props, text: e.target.value })} /></label>
            )}
            <div className="pair">
              {s?.height != null && (
                <label className="field">{t("editHeight")}<input value={props.height ?? formatExact(s.height)} onChange={(e) => setProps({ ...props, height: e.target.value })} /></label>
              )}
              <label className="field">
                {t("editSetZ")}
                <input value={props.z ?? (s?.vertices.length === 1 ? formatExact(s.vertices[0][2]) : "")} onChange={(e) => setProps({ ...props, z: e.target.value })} />
              </label>
            </div>
            <div className="tools">
              <button type="submit" disabled={!Object.keys(props).length}>{t("editApply")}</button>
            </div>
          </form>
          {info.length !== null && (
            <details>
              <summary>{t("editLabels")}</summary>
              <div className="pair">
                {field("height", t("editHeight"), positive)}
                {field("digits", t("editDigits"))}
              </div>
              <div className="tools">
                <button onClick={() => label(false)}>{t("editLabelLengths")}</button>
                <button disabled={info.area === null} onClick={() => label(true)}>{t("editLabelArea")}</button>
              </div>
            </details>
          )}
        </>
      )}
    </aside>
  );
}
