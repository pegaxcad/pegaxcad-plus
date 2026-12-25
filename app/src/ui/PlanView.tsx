/** Hesap ekranlarının planı: kendi tuvali, tekerlekle yakınlaşır, boş yerinden tutulunca kayar, tutamakları sürüklenir. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { formatPlain, t } from "../i18n";
import { niceStep } from "../render/decor";
import type { P2, SiteRaster } from "./api";
import { monoFont, theme, uiFont } from "./theme";

export interface PlanShape {
  points: readonly (readonly number[])[];
  /** tema rengi (`tema.css`) */
  color?: string;
  fill?: string;
  /** dolgunun ve çizginin saydamlığı */
  fade?: number;
  alpha?: number;
  width?: number;
  dash?: readonly number[];
  closed?: boolean;
  /** ucunda ok */
  arrow?: boolean;
}
export interface PlanNote { at: P2; text: string; color?: string; mono?: boolean; size?: number; dy?: number; /** yerinden başlar */ start?: boolean }
/** Ekranda sabit boyda im: daire ya da `along` verilirse ona dik çentik. */
export interface PlanDot { at: P2; r: number; color: string; fill?: string; fade?: number; width?: number; along?: P2 }
/** Sürüklenen: `row` yatay, `column` düşey kesit hattı (`at`: konumu), `area` çokgen, `spot` nokta, `level` kot (düşey sürüklenir). */
export type Grip =
  | { id: string; kind: "row" | "column"; at: number; letter: string; color: string }
  | { id: string; kind: "area"; ring: P2[] }
  | { id: string; kind: "spot" | "level"; at: P2 };
/** Kot tutamağının, yerinin altına uzaklığı ve yarıçapı, piksel. */
const [BELOW, KNOB] = [27, 8];
export type Heat = { raster: SiteRaster; color(v: number, k: number): readonly [number, number, number, number] | null };

/** Izgaranın değerleri. */
export function values(r: SiteRaster): Float32Array {
  const s = atob(r.data);
  const b = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) b[i] = s.charCodeAt(i);
  return new Float32Array(b.buffer);
}

export function PlanView({ label, view, heat, shapes, notes, dots = [], grips = [], onDrag, onDrop, onPick, children }: {
  label: string;
  view: readonly number[] | null;
  heat?: Heat | null;
  shapes: PlanShape[];
  notes: PlanNote[];
  dots?: PlanDot[];
  grips?: Grip[];
  /** `by`: sürüklemenin başından beri kayma, m; `level`'da yukarı piksel */
  onDrag?(id: string, at: P2, by: P2): void;
  onDrop?(): void;
  /** boş yere tıklandı */
  onPick?(p: P2): void;
  children?: ReactNode;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  /** ölçek (px/m) ve ekranın ortası; null: sığdır */
  const [place, setPlace] = useState<{ k: number; at: P2 } | null>(null);
  const [size, setSize] = useState<P2>([0, 0]);
  const [hold, setHold] = useState<string | null>(null);
  const held = useRef<{ grip: Grip | null; from: P2; start: P2; moved: boolean; place: { k: number; at: P2 } } | null>(null);
  const image = useRef<{ of: Heat; canvas: HTMLCanvasElement } | null>(null);

  const fit = (): { k: number; at: P2 } => {
    if (!view || !size[0]) return { k: 1, at: [0, 0] };
    const k = Math.min(size[0] / Math.max(view[2] - view[0], 1e-6), size[1] / Math.max(view[3] - view[1], 1e-6));
    return { k, at: [(view[0] + view[2]) / 2, (view[1] + view[3]) / 2] };
  };
  const now = place ?? fit();
  const sx = (x: number) => size[0] / 2 + (x - now.at[0]) * now.k;
  const sy = (y: number) => size[1] / 2 - (y - now.at[1]) * now.k;
  const world = (px: number, py: number): P2 => [now.at[0] + (px - size[0] / 2) / now.k, now.at[1] - (py - size[1] / 2) / now.k];

  useEffect(() => {
    const el = canvas.current!;
    const watch = new ResizeObserver(() => setSize([el.clientWidth, el.clientHeight]));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    const el = canvas.current!;
    const g = el.getContext("2d")!;
    const r = devicePixelRatio;
    if (el.width !== Math.round(size[0] * r)) el.width = Math.round(size[0] * r);
    if (el.height !== Math.round(size[1] * r)) el.height = Math.round(size[1] * r);
    g.setTransform(r, 0, 0, r, 0, 0);
    g.clearRect(0, 0, ...size);
    if (heat) {
      const { nx, ny, origin, cell } = heat.raster;
      if (image.current?.of !== heat) {
        const c = document.createElement("canvas");
        Object.assign(c, { width: nx, height: ny });
        const p = c.getContext("2d")!;
        const d = p.createImageData(nx, ny);
        values(heat.raster).forEach((v, k) => {
          const q = Number.isNaN(v) ? null : heat.color(v, k);
          if (q) d.data.set(q, 4 * ((ny - 1 - Math.floor(k / nx)) * nx + (k % nx)));
        });
        p.putImageData(d, 0, 0);
        image.current = { of: heat, canvas: c };
      }
      g.drawImage(image.current.canvas, sx(origin[0]), sy(origin[1] + ny * cell), nx * cell * now.k, ny * cell * now.k);
    }
    const trace = (points: PlanShape["points"], closed?: boolean) => {
      g.beginPath();
      points.forEach((p, i) => (i ? g.lineTo(sx(p[0]), sy(p[1])) : g.moveTo(sx(p[0]), sy(p[1]))));
      if (closed) g.closePath();
    };
    for (const s of shapes) {
      trace(s.points, s.closed);
      if (s.fill) {
        g.globalAlpha = s.fade ?? 1;
        g.fillStyle = theme(s.fill);
        g.fill();
      }
      if (s.color) {
        g.globalAlpha = s.alpha ?? 1;
        g.strokeStyle = g.fillStyle = theme(s.color);
        g.lineWidth = s.width ?? 1.2;
        g.setLineDash([...(s.dash ?? [])]);
        g.stroke();
        g.setLineDash([]);
        if (s.arrow && s.points.length > 1) {
          const [a, b] = s.points.slice(-2).map((p) => [sx(p[0]), sy(p[1])]);
          const [w, h] = [Math.atan2(b[1] - a[1], b[0] - a[0]), 6 + 2 * (s.width ?? 1)];
          g.beginPath();
          g.moveTo(b[0] + Math.cos(w) * h * 0.5, b[1] + Math.sin(w) * h * 0.5);
          for (const d of [2.7, -2.7]) g.lineTo(b[0] + Math.cos(w + d) * h, b[1] + Math.sin(w + d) * h);
          g.fill();
        }
      }
      g.globalAlpha = 1;
    }
    for (const d of dots) {
      const [x, y] = [sx(d.at[0]), sy(d.at[1])];
      g.strokeStyle = theme(d.color);
      g.lineWidth = d.width ?? (d.along ? 1 : 1.4);
      g.beginPath();
      if (d.along) (g.moveTo(x - d.along[1] * d.r, y - d.along[0] * d.r), g.lineTo(x + d.along[1] * d.r, y + d.along[0] * d.r));
      else g.arc(x, y, d.r, 0, 7);
      if (d.fill) {
        g.globalAlpha = d.fade ?? 1;
        g.fillStyle = theme(d.fill);
        g.fill();
        g.globalAlpha = 1;
      }
      g.stroke();
    }
    for (const c of grips) {
      if (c.kind !== "row" && c.kind !== "column") continue;
      const p = c.kind === "row" ? sy(c.at) : sx(c.at);
      g.strokeStyle = g.fillStyle = theme(c.color);
      g.lineWidth = 1;
      g.setLineDash([8, 4]);
      g.beginPath();
      if (c.kind === "row") (g.moveTo(0, p), g.lineTo(size[0], p));
      else (g.moveTo(p, 0), g.lineTo(p, size[1]));
      g.stroke();
      g.setLineDash([]);
      const at: P2 = c.kind === "row" ? [18, p] : [p, size[1] - 18];
      g.beginPath();
      g.arc(...at, 11, 0, 7);
      g.fill();
      g.fillStyle = theme("canvas");
      g.font = uiFont(12, 700);
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.fillText(c.letter, ...at);
    }
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.lineJoin = "round";
    for (const n of notes) {
      const at: P2 = [sx(n.at[0]), sy(n.at[1]) + (n.dy ?? 0)];
      g.textAlign = n.start ? "start" : "center";
      g.font = (n.mono ? monoFont : uiFont)(n.size ?? 11, n.mono ? 400 : 600);
      g.strokeStyle = theme("canvas");
      g.lineWidth = 3;
      g.strokeText(n.text, ...at);
      g.fillStyle = theme(n.color ?? "text-menu");
      g.fillText(n.text, ...at);
    }
    for (const c of grips) {
      if (c.kind !== "level") continue;
      const [x, y] = [sx(c.at[0]), sy(c.at[1]) + BELOW];
      g.fillStyle = theme("canvas");
      g.strokeStyle = theme("cut-text");
      g.lineWidth = 1.2;
      g.beginPath();
      g.arc(x, y, KNOB, 0, 7);
      g.fill();
      g.moveTo(x, y - 5); g.lineTo(x, y + 5);
      for (const d of [-1, 1]) (g.moveTo(x - 2.5, y + 2.5 * d), g.lineTo(x, y + 5 * d), g.lineTo(x + 2.5, y + 2.5 * d));
      g.stroke();
    }
    g.textAlign = "center";
    // ölçek
    if (now.k > 0 && view) {
      const step = niceStep(60 / now.k);
      const [w, x, y] = [step * now.k, size[0] - 30 - step * now.k, size[1] - 26];
      g.strokeStyle = g.fillStyle = theme("text-menu");
      g.lineWidth = 1.3;
      g.beginPath();
      g.moveTo(x, y - 5); g.lineTo(x, y); g.lineTo(x + w, y); g.lineTo(x + w, y - 5); g.moveTo(x + w / 2, y - 3); g.lineTo(x + w / 2, y);
      g.stroke();
      g.font = monoFont(10);
      g.fillText("0", x, y + 10);
      g.fillText(`${formatPlain(step, step < 1 ? 1 : 0)} m`, x + w, y + 10);
    }
  });

  /** İmlecin altındaki tutamak; sonra çizilen önce. */
  const grab = (px: number, py: number): Grip | null => {
    const [x, y] = world(px, py);
    const level = grips.find((c) => c.kind === "level" && Math.hypot(sx(c.at[0]) - px, sy(c.at[1]) + BELOW - py) < KNOB + 3);
    if (level) return level;
    const near = grips.find((c) => (c.kind === "row" ? Math.abs(sy(c.at) - py) < 9 : c.kind === "column" ? Math.abs(sx(c.at) - px) < 9 : c.kind === "spot" && Math.hypot(sx(c.at[0]) - px, sy(c.at[1]) - py) < 14));
    const inside = (r: P2[]) => r.reduce((on, a, i) => {
      const b = r[(i + 1) % r.length];
      return a[1] > y !== b[1] > y && x < a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0]) ? !on : on;
    }, false);
    // alanın içinden geçen kesit hattı yalnız ucundaki harften tutulur
    const area = grips.findLast((c) => c.kind === "area" && inside(c.ring)) ?? null;
    const letter = near && (near.kind === "spot" || (near.kind === "row" ? px < 32 : py > size[1] - 32));
    return letter || !area ? (near ?? null) : area;
  };
  const cursor = (c: Grip | null) => (c ? { row: "ns-resize", column: "ew-resize", area: "move", spot: "move", level: "ns-resize" }[c.kind] : onPick ? "crosshair" : "default");

  return (
    <div className="plan">
      <canvas ref={canvas} role="img" aria-label={label} style={{ cursor: hold ?? undefined }}
        onPointerDown={(e) => {
          if (e.button > 1) return;
          const b = e.currentTarget.getBoundingClientRect();
          const p: P2 = [e.clientX - b.left, e.clientY - b.top];
          e.currentTarget.setPointerCapture(e.pointerId);
          held.current = { grip: e.button === 0 ? grab(...p) : null, from: world(...p), start: p, moved: false, place: now };
        }}
        onPointerMove={(e) => {
          const b = e.currentTarget.getBoundingClientRect();
          const p: P2 = [e.clientX - b.left, e.clientY - b.top];
          const h = held.current;
          if (!h) return setHold(cursor(grab(...p)));
          if (!h.moved && Math.hypot(p[0] - h.start[0], p[1] - h.start[1]) < 3) return;
          h.moved = true;
          const w = world(...p);
          if (h.grip) onDrag?.(h.grip.id, w, h.grip.kind === "level" ? [0, h.start[1] - p[1]] : [w[0] - h.from[0], w[1] - h.from[1]]);
          else setPlace({ k: h.place.k, at: [h.place.at[0] - (p[0] - h.start[0]) / h.place.k, h.place.at[1] + (p[1] - h.start[1]) / h.place.k] });
        }}
        onPointerUp={(e) => {
          const h = held.current;
          held.current = null;
          if (h?.moved && h.grip) onDrop?.();
          else if (h && !h.moved && e.button === 0) onPick?.(h.from);
        }}
        onPointerCancel={() => (held.current = null)}
        onDoubleClick={() => setPlace(null)}
        onWheel={(e) => {
          const b = e.currentTarget.getBoundingClientRect();
          const p: P2 = [e.clientX - b.left, e.clientY - b.top];
          const w = world(...p);
          const k = Math.min(1e4, Math.max(1e-4, now.k * Math.exp(-e.deltaY / 500)));
          setPlace({ k, at: [w[0] - (p[0] - size[0] / 2) / k, w[1] + (p[1] - size[1] / 2) / k] });
        }} />
      {place && <button className="refit" onClick={() => setPlace(null)}>{t("zoomAll")}</button>}
      {children}
    </div>
  );
}
