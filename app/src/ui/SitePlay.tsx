/** Arazi düzenlemenin üç boyutlu simülasyonu: hesabın kademe kotlarıyla kazı iner, dolgu yükselir. */
import { useEffect, useMemo, useRef, useState } from "react";
import { Part, type Mesh, type Scene } from "../drawing/scene";
import { formatNumber, t } from "../i18n";
import { orbitLook, SolidRenderer, type Orbit, type Show } from "../render/solid";
import type { GradingResult, P2, Platform } from "./api";
import { values } from "./PlanView";
import { theme } from "./theme";
import { withUnit } from "./units";

/** Düşey abartma. */
const LIFT = 2;
const SHOW: Show = { paint: "plain", scale: LIFT, contour: 0, lines: true, reference: false, pipes: true, through: false, light: true, edges: false, objects: false, buildings: false, step: 1, clip: false, coarse: false };
/** Bütün işin oynatma süresi, ms. */
const LENGTH = 6000;
const argb = (name: string) => (0xff000000 | parseInt(theme(name).slice(1), 16)) >>> 0;
const inside = (r: readonly P2[], x: number, y: number) => r.reduce((on, a, i) => {
  const b = r[(i + 1) % r.length];
  return a[1] > y !== b[1] > y && x < a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0]) ? !on : on;
}, false);

/** İşin `f` (0–1) anındaki kademe kotları: kazının indiği, dolgunun yükseldiği. */
export function levelsAt(r: GradingResult, f: number): [number | null, number | null] {
  const i = Math.min(99, Math.floor(f * 100));
  const [a, b] = [r.stages[i], r.stages[i + 1]];
  return [0, 1].map((k) => (a[k] === null || b[k] === null ? null : a[k]! + (b[k]! - a[k]!) * (f * 100 - i))) as [number | null, number | null];
}

/** Değişmeyen veriler: köşe ortalaması için ızgara, platformdaki hücreler. */
function prepare(r: GradingResult, pads: readonly Platform[]) {
  const [ground, design] = [values(r.ground), values(r.design)];
  const { nx, ny, cell, origin } = r.ground;
  const on = new Uint8Array(nx * ny);
  for (let k = 0; k < on.length; k++) on[k] = Number(pads.some((p) => inside(p.ring, origin[0] + (k % nx + 0.5) * cell, origin[1] + (Math.floor(k / nx) + 0.5) * cell)));
  let low = Infinity;
  let high = -Infinity;
  for (const v of [ground, design]) for (const z of v) if (!Number.isNaN(z)) (low = Math.min(low, z), high = Math.max(high, z));
  return { ground, design, on, nx, ny, cell, origin, low, high };
}
type Site = ReturnType<typeof prepare>;

function build(s: Site, r: GradingResult, pads: readonly Platform[], f: number): Scene {
  const { nx, ny, cell, ground, design, on, low } = s;
  const [cutTo, fillTo] = levelsAt(r, f);
  const now = new Float32Array(nx * ny);
  /** 0 zemin, 1 platform, 2 biten kazı, 3 biten dolgu, 4 süren kazı, 5 süren dolgu */
  const kind = new Uint8Array(nx * ny);
  for (let k = 0; k < now.length; k++) {
    const [g, z] = [ground[k], design[k]];
    const c = z < g ? Math.max(z, Math.min(g, cutTo ?? g)) : z > g ? Math.min(z, Math.max(g, fillTo ?? g)) : g;
    now[k] = c;
    kind[k] = Math.abs(z - g) < 0.01 ? on[k] : Math.abs(c - z) < 0.01 ? (on[k] ? 1 : z < g ? 2 : 3) : Math.abs(c - g) < 0.01 ? 0 : z < g ? 4 : 5;
  }
  // köşe kotu: çevresindeki hücrelerin ortalaması
  const w = nx + 1;
  const points = new Float32Array(3 * w * (ny + 1));
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) {
    let [sum, n] = [0, 0];
    for (const [a, b] of [[i - 1, j - 1], [i, j - 1], [i - 1, j], [i, j]]) {
      const z = a >= 0 && b >= 0 && a < nx && b < ny ? now[b * nx + a] : NaN;
      if (!Number.isNaN(z)) (sum += z, n++);
    }
    points.set([i * cell, j * cell, n ? sum / n - low : NaN], 3 * (j * w + i));
  }
  const faces: number[][] = [[], [], [], [], [], []];
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    const k = j * nx + i;
    if (Number.isNaN(now[k])) continue;
    const a = j * w + i;
    faces[kind[k]].push(a, a + 1, a + w + 1, a, a + w + 1, a + w);
  }
  const meshes: Mesh[] = ["solid-ground", "solid-road", "solid-cut", "solid-fill", "accent", "fill"].map((c, i) => ({ part: Part.platform, color: argb(c), points, index: Uint32Array.from(faces[i]) }));
  const zAt = (x: number, y: number) => {
    const [i, j] = [Math.floor((x - s.origin[0]) / cell), Math.floor((y - s.origin[1]) / cell)];
    const k = Math.min(ny - 1, Math.max(0, j)) * nx + Math.min(nx - 1, Math.max(0, i));
    return Number.isNaN(ground[k]) ? 0 : Math.max(ground[k], design[k]) - low;
  };
  const local = ([x, y]: P2) => [x - s.origin[0], y - s.origin[1]] as const;
  // platformların kenarı, biten yüzeyde
  for (const p of pads) {
    const e: number[] = p.ring.flatMap((q, i) => {
      const n = p.ring[(i + 1) % p.ring.length];
      const parts = Math.max(1, Math.ceil(Math.hypot(n[0] - q[0], n[1] - q[1]) / (2 * cell)));
      return Array.from({ length: parts }, (_, k): P2 => [q[0] + ((n[0] - q[0]) * k) / parts, q[1] + ((n[1] - q[1]) * k) / parts]).flatMap((v) => {
        const [i, j] = [Math.floor((v[0] - s.origin[0]) / cell), Math.floor((v[1] - s.origin[1]) / cell)];
        return [...local(v), (now[j * nx + i] || low) - low + 0.15];
      });
    });
    const n = e.length / 3;
    meshes.push({ part: Part.lines, color: argb("text"), points: Float32Array.from(e), index: Uint32Array.from(Array.from({ length: n }, (_, i) => [i, (i + 1) % n]).flat()) });
  }
  // taşıma: kemerli şerit, eni hacimle
  const most = Math.max(...r.moves.map((m) => m.volume), 1);
  const wide = 0.006 * Math.hypot(nx, ny) * cell;
  for (const m of r.moves.filter((m) => m.from !== m.to)) {
    const [a, b] = m.line;
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (l < cell) continue;
    const [ux, uy] = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    const half = wide * (0.35 + (0.9 * m.volume) / most);
    const [za, zb] = [zAt(...a) + 1.5, zAt(...b) + 1.5];
    const head = Math.min(l / 3, 6 * wide);
    const [p, index]: [number[], number[]] = [[], []];
    const at = (d: number, side: number) => {
      const f = d / l;
      p.push(a[0] - s.origin[0] + ux * d - uy * side, a[1] - s.origin[1] + uy * d + ux * side, za + (zb - za) * f + (l / 6 / LIFT) * 4 * f * (1 - f));
    };
    const N = 20;
    for (let i = 0; i <= N; i++) {
      at(((l - head) * i) / N, half);
      at(((l - head) * i) / N, -half);
      if (i) index.push(2 * i - 2, 2 * i - 1, 2 * i, 2 * i, 2 * i - 1, 2 * i + 1);
    }
    at(l - head, 2.6 * half);
    at(l - head, -2.6 * half);
    at(l, 0);
    index.push(2 * N + 2, 2 * N + 3, 2 * N + 4);
    meshes.push({ part: Part.platform, color: argb(m.from === null || m.to === null ? "outside" : "text"), points: Float32Array.from(p), index: Uint32Array.from(index) });
  }
  return { origin: [s.origin[0], s.origin[1], low], road: [0, 0], partial: false, buildings: [0, 0], most: 0, meshes, min: [0, 0, 0], max: [nx * cell, ny * cell, s.high - low] };
}

/** `time`: işin geçen bölümü, 0–1. */
export function SitePlay({ result: r, pads, time, turn, onTime, onTurn }: { result: GradingResult; pads: readonly Platform[]; time: number; turn: number; onTime(t: number): void; onTurn(deg: number): void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [playing, setPlaying] = useState(false);
  const [lost, setLost] = useState(false);
  const site = useMemo(() => prepare(r, pads), [r]);
  const c = useRef({ renderer: null as SolidRenderer | null, orbit: null as Orbit | null, frame: 0, hold: null as P2 | null, reach: 1, turn }).current;
  c.turn = turn;
  const paint = () => {
    c.frame ||= requestAnimationFrame(() => {
      c.frame = 0;
      const el = canvas.current;
      if (!el || !c.renderer || !c.orbit) return;
      c.orbit.turn = c.turn;
      c.renderer.draw(orbitLook(c.orbit, LIFT, c.reach), SHOW, el.clientWidth, el.clientHeight, devicePixelRatio);
      el.dataset.ready = "hazır";
    });
  };
  useEffect(() => {
    const el = canvas.current!;
    c.renderer = SolidRenderer.create(el);
    setLost(!c.renderer);
    const watch = new ResizeObserver(paint);
    watch.observe(el);
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      if (c.orbit) c.orbit.far = Math.min(4 * c.reach, Math.max(0.05 * c.reach, c.orbit.far * Math.exp(e.deltaY / 800)));
      paint();
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => {
      watch.disconnect();
      el.removeEventListener("wheel", wheel);
      cancelAnimationFrame(c.frame);
      c.frame = 0;
      c.renderer?.destroy();
      c.renderer = null;
    };
  }, []);
  useEffect(() => {
    const scene = build(site, r, pads, time);
    const { max } = scene;
    c.reach = Math.hypot(max[0], max[1], max[2] * LIFT);
    c.orbit ??= { to: [max[0] / 2, max[1] / 2, max[2] / 2], far: 1.02 * c.reach, turn, tilt: 35 };
    c.renderer?.load(scene);
    paint();
  }, [site, time]);
  useEffect(paint, [turn]);
  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    const [begun, from] = [performance.now(), time >= 1 ? 0 : time];
    const step = (now: number) => {
      const v = Math.min(1, from + (now - begun) / LENGTH);
      onTime(v);
      if (v < 1) frame = requestAnimationFrame(step);
      else setPlaying(false);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [playing]);

  const { days } = r.work;
  const day = days * time;
  return (
    <>
      <div className="plan">
        <canvas ref={canvas} role="img" aria-label={t("gradeSimLabel")}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            c.hold = [e.clientX, e.clientY];
          }}
          onPointerMove={(e) => {
            if (!c.hold || !c.orbit) return;
            const [dx, dy] = [e.clientX - c.hold[0], e.clientY - c.hold[1]];
            c.hold = [e.clientX, e.clientY];
            c.orbit.tilt = Math.min(89, Math.max(5, c.orbit.tilt + dy * 0.3));
            onTurn(((((c.turn + dx * 0.4 + 180) % 360) + 360) % 360) - 180);
            paint();
          }}
          onPointerUp={() => (c.hold = null)} onPointerCancel={() => (c.hold = null)} />
        {lost && <p className="notice">{t("error_renderer")}</p>}
      </div>
      <div className="player">
        <button className="primary" onClick={() => (matchMedia("(prefers-reduced-motion: reduce)").matches ? onTime(1) : setPlaying(!playing))}>{t(playing ? "gradeStop" : "gradePlay")}</button>
        <label htmlFor="isZamani">{t("gradeTime")}</label>
        <input id="isZamani" type="range" min={0} max={1} step={0.01} value={time} onChange={(e) => {
          setPlaying(false);
          onTime(Number(e.target.value));
        }} />
        <span className="mono">{t("gradeDay", formatNumber(day, 1), formatNumber(days, 1), formatNumber(100 * time, 0))}</span>
      </div>
      <Mass r={r} time={time} />
    </>
  );
}

/** Birikimli hacim: ekip kazıyı ve sermeyi aynı günlük hızla sürdürür. */
function Mass({ r, time }: { r: GradingResult; time: number }) {
  const { days } = r.work;
  const most = Math.max(r.cut, r.fill, 1e-9);
  const [x, y] = [(f: number) => (40 + 560 * f).toFixed(1), (v: number) => (150 - (120 * v) / most).toFixed(1)];
  const line = (v: number) => `M${x(0)} ${y(0)}L${x(v / most)} ${y(v)}L${x(1)} ${y(v)}`;
  const step = [1, 2, 5, 10, 20, 50, 100, 200, 500].find((s) => days / s <= 12) ?? 1000;
  return (
    <svg className="mass" viewBox="0 0 640 180" role="img" aria-label={t("gradeMass")}>
      <path className="axis" d="M40 150H600M40 30V150" />
      <path className="cutline" d={line(r.cut)} />
      <path className="fillline" d={line(r.fill)} />
      <path className="now" d={`M${x(time)} 26V150`} />
      {days > 0 && Array.from({ length: Math.floor(days / step + 1e-9) + 1 }, (_, i) => <text key={i} className="mono" x={x((i * step) / days)} y="166" textAnchor="middle">{i * step}</text>)}
      <text x="600" y="178" textAnchor="end">{t("gradeDays")}</text>
      <path className="cutline" d="M48 18h14" /><text x="66" y="22" className="name">{t("gradeMassCut", withUnit("volume", r.cut, 0))}</text>
      <path className="fillline" d="M190 18h14" /><text x="208" y="22" className="name">{t("gradeMassFill", withUnit("volume", r.fill, 0))}</text>
    </svg>
  );
}
