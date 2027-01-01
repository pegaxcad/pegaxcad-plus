import { useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState, type Ref } from "react";
import { createPortal } from "react-dom";
import type { Scene } from "../drawing/scene";
import { Part } from "../drawing/scene";
import { formatCount, formatNumber, formatPlain, t, type MessageKey } from "../i18n";
import { niceStep } from "../render/decor";
import { axes, HEAVY, orbitLook, project, RAMP, ray, SAME, SolidRenderer, type Look, type Orbit, type Paint, type Show, type V3 } from "../render/solid";
import { errorText, solidScene, type Buildings, type Message, type TerrainSettings, type UtilitySettings } from "./api";
import { childWindow } from "./docks";
import { Check, Choice, Num } from "./form";
import { useParts, useRestore } from "./jobs";
import { kmAt } from "./RoadPanel";
import { Stations } from "./stations";
import { along, type SectionLine } from "./TerrainPanel";

/** Hazır bakışlar: bakışın yönü (kuzeyden saat yönünde) ve yataydan aşağı açısı; adları bakılan yandır. */
const ISO = 35.264;
export const VIEWS = {
  top: [0, 89.9], north: [180, 0], east: [270, 0], south: [0, 0], west: [90, 0],
  northEast: [225, ISO], southEast: [315, ISO], southWest: [45, ISO], northWest: [135, ISO],
} as const;
export type ViewName = keyof typeof VIEWS;
export const VIEW_NAMES = Object.keys(VIEWS) as ViewName[];

export interface SolidHandle {
  fit(): void;
  view(v: ViewName): void;
  /** kesit penceresinde gezen imlecin yeri */
  spot(p: V3 | null): void;
  /** Ayrı pencereye alır ya da geri getirir. */
  window(): void;
}
interface Props {
  ref: Ref<SolidHandle>;
  /** görünümün yeri (planın üstü) */
  stage: HTMLElement | null;
  /** sonuçların numarası: arazi, yol ya da çizim değişince artar */
  revision: string;
  visible: readonly boolean[];
  /** arazi ayarlarının JSON'u (istasyon eşitlikleri için) */
  work: string | null;
  utility: UtilitySettings | undefined;
  /** çizimin katmanları */
  layers: readonly string[];
  buildings: Buildings | undefined;
  onBuildings(b: Buildings): void;
  /** arazi panelinin kesit hattı */
  section: SectionLine | null;
  onSection(path: [number, number][]): void;
  /** gösterilen yüzey noktası */
  onPoint(p: V3 | null): void;
  onTerrain(): void;
  onMessage(m: Message): void;
}

interface Settings { paint: Paint; scale: number; contours: boolean; lines: boolean; reference: boolean; pipes: boolean; through: boolean; speed: string; light: boolean; edges: boolean; objects: boolean; buildings: boolean; step: number | null; plane: boolean; clip: boolean }
const START: Settings = { light: true, edges: false, objects: true, buildings: false, step: null, plane: false, clip: false, paint: "height", scale: 1, contours: true, lines: true, reference: false, pipes: true, through: false, speed: "50" };
const KEY = "gorunum3b";
const saved = (): Settings => {
  try {
    const s = { ...START, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Settings>) };
    return { ...s, scale: Math.min(10, Math.max(1, Number(s.scale) || 1)) };
  } catch {
    return START;
  }
};
const BUILDINGS: Buildings = { layer: "", height: 6, floor: 3 };
/** Dönerken kare bundan uzun sürerse zemin seyreltilir, ms; durunca bütünü çizilir. */
const SLOW = 24;
const REST = 180;
const SPEEDS = ["30", "50", "80", "110"] as const;
/** Eğim sınıfları (`pegax_tin::analysis::SLOPE_CLASSES`). */
const SLOPES = ["%0–5", "%5–15", "%15–30", "%30+"];

const RAD = Math.PI / 180;
const FOV = 45 * RAD;
/** Sürücünün göz yüksekliği (`pegax_calc::sight::EYE`) ve baktığı uzaklık, m. */
const [EYE, AHEAD] = [1.08, 25];
/** Yükseklik boyunca yaklaşık eşyükselti sayısı. */
const LEVELS = 25;

/** Kesit düzleminin yüzeyin altına ve üstüne taşması. */
const lift = (s: Scene) => 0.08 * Math.max(s.max[2] - s.min[2], 0.05 * Math.hypot(s.max[0] - s.min[0], s.max[1] - s.min[1]));
/** Tutamağın plandaki yeri: −1 hattın ortası, ötekiler köşesi. */
const gripAt = (line: readonly (readonly [number, number])[], i: number) => {
  if (i >= 0) return line[i];
  let l = 0;
  for (let k = 1; k < line.length; k++) l += Math.hypot(line[k][0] - line[k - 1][0], line[k][1] - line[k - 1][1]);
  return along(line, l / 2)?.at;
};

function start(s: Scene, scale: number): Orbit {
  const mid = (i: number) => (s.min[i] + s.max[i]) / 2;
  const size = Math.hypot(s.max[0] - s.min[0], s.max[1] - s.min[1], (s.max[2] - s.min[2]) * scale);
  return { to: [mid(0), mid(1), mid(2)], far: (0.5 * Math.max(size, 1)) / Math.tan(FOV / 2), turn: 30, tilt: 35 };
}

/** Bakış küpünün yüzleri: dışa bakan yön ve yüzün yukarısı. */
const FACES: readonly [ViewName, V3, V3][] = [["top", [0, 0, 1], [0, 1, 0]], ["north", [0, 1, 0], [0, 0, 1]], ["east", [1, 0, 0], [0, 0, 1]], ["south", [0, -1, 0], [0, 0, 1]], ["west", [-1, 0, 0], [0, 0, 1]]];
/** Küpün yarı boyu, piksel. */
const HALF = 30;
const faceStyle = (n: V3, up: V3) => {
  const a: V3 = [up[1] * n[2] - up[2] * n[1], up[2] * n[0] - up[0] * n[2], up[0] * n[1] - up[1] * n[0]];
  return { transform: `matrix3d(${[...a, 0, ...up.map((v) => -v), 0, ...n, 0, ...n.map((v) => v * HALF), 1].join()})` };
};
/** Yüzün üst köşeleri hangi izometrik bakışa götürür: sol üst, sağ üst, sağ alt, sol alt (son ikisi yalnız üst yüzde). */
const CORNERS: Partial<Record<ViewName, readonly ViewName[]>> = {
  top: ["northWest", "northEast", "southEast", "southWest"], north: ["northEast", "northWest"], east: ["southEast", "northEast"], south: ["southWest", "southEast"], west: ["northWest", "southWest"],
};
function Cube({ ref, onView }: { ref: Ref<HTMLDivElement>; onView(v: ViewName): void }) {
  const corners = (view: ViewName) => (CORNERS[view] ?? []).map((c, i) => (
    <button key={c} className="corner" data-at={i} title={t(`solidView_${c}` as MessageKey)} onClick={() => onView(c)}
      {...(view === "top" ? { "aria-label": t(`solidView_${c}` as MessageKey) } : { "aria-hidden": true, tabIndex: -1 })} />
  ));
  return (
    <div className="viewcube" role="group" aria-label={t("solidViews")}>
      <div ref={ref}>
        {FACES.map(([v, n, up]) => (
          <div key={v} className="face" style={faceStyle(n, up)}>
            <button aria-label={t(`solidView_${v}` as MessageKey)} title={t(`solidView_${v}` as MessageKey)} onClick={() => onView(v)}>{t(`solidFace_${v}` as MessageKey)}</button>
            {corners(v)}
          </div>
        ))}
      </div>
    </div>
  );
}

/** Üç boyutlu görünüm: planın üstünü örten tuval ve sağdaki ayarları. */
export function SolidView({ ref, stage, revision, visible, work, utility, layers, buildings, onBuildings, section, onSection, onPoint, onTerrain, onMessage }: Props) {
  const [s, setSettings] = useState(saved);
  const set = (c: Partial<Settings>) =>
    setSettings((v) => {
      const next = { ...v, ...c };
      localStorage.setItem(KEY, JSON.stringify(next));
      return next;
    });
  const on = useParts("solid");
  useRestore(on("setup"), s, set);
  const [scene, setScene] = useState<Scene | null | undefined>(undefined);
  const [working, setWorking] = useState(false);
  /** yol boyunca sürüş: yolun başından uzaklık; yörüngede null */
  const [drive, setDrive] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  /** ayrı penceredeki yeri; yoksa planın üstü */
  const [away, setAway] = useState<HTMLElement | null>(null);
  const place3d = away ?? stage;
  /** ekran kartının bağlamı kaç kez yeniden kuruldu */
  const [lives, setLives] = useState(0);
  const canvas = useRef<HTMLCanvasElement>(null);
  const cube = useRef<HTMLDivElement>(null);
  const grips = useRef<HTMLDivElement>(null);
  const has = (...parts: number[]) => !!scene?.meshes.some((m) => parts.includes(m.part));

  const height = scene ? scene.max[2] - scene.min[2] : 0;
  const interval = height > 0 ? niceStep(height / LEVELS) : 0;
  const compared = useMemo(() => !!work && ((JSON.parse(work) as TerrainSettings).reference?.kind ?? "none") !== "none", [work]);
  const differ = s.paint === "difference" && compared;
  const step = s.step ?? (scene?.most ? niceStep(scene.most / 3) : 1);
  const show = useMemo((): Show => ({
    paint: s.paint === "difference" && !scene?.most ? "plain" : s.paint, scale: drive === null ? s.scale : 1, contour: s.contours ? interval : 0,
    lines: s.lines, reference: s.reference, pipes: s.pipes, through: s.through, light: s.light, edges: s.edges, objects: s.objects, buildings: s.buildings,
    step, clip: s.plane && s.clip, coarse: false,
  }), [s, scene, step, interval, drive === null]);

  const c = useRef({ renderer: null as SolidRenderer | null, orbit: null as Orbit | null, scene: null as Scene | null, show, drive, frame: 0, at: null as { x: number; y: number } | null, live: true,
    /** kesit düzlemi: sürüklenirken arazi panelinden önce değişir */
    line: null as [number, number][] | null, spot: null as V3 | null,
    /** görünüm oynarken: son çizim, süren kareler, seyreltme gerekti mi, durunca çizecek sayaç */
    last: 0, slow: 0, coarse: false, moving: 0 as ReturnType<typeof setTimeout> | 0 }).current;
  Object.assign(c, { show, drive });
  /** Görünüm oynuyor: kareler yetişmiyorsa zemin seyreltilir, durunca bütünü çizilir. */
  const moves = () => {
    clearTimeout(c.moving);
    c.moving = setTimeout(() => {
      Object.assign(c, { moving: 0, last: 0 });
      if (c.coarse) paint();
    }, REST);
  };

  const look = (): Look | null => {
    const { orbit: o, scene: sc } = c;
    if (!o || !sc) return null;
    const path = c.drive !== null && sc.meshes.find((m) => m.part === Part.drive)?.points;
    const reach = 2 * Math.hypot(sc.max[0] - sc.min[0], sc.max[1] - sc.min[1], sc.max[2] - sc.min[2]);
    if (path) {
      const n = path.length / 3 - 1;
      const at = (d: number): V3 => {
        const f = Math.min(1, Math.max(0, d / sc.road[1])) * n;
        const i = Math.min(Math.floor(f), n - 1);
        return [0, 1, 2].map((k) => path[3 * i + k] + (path[3 * i + 3 + k] - path[3 * i + k]) * (f - i)) as V3;
      };
      const d = Math.min(c.drive!, sc.road[1] - 0.01);
      const [p, q] = [at(d), at(d + AHEAD)];
      // yolun sonuna yaklaşınca bakış son doğrultuda kalır
      const [a, b] = d + 1 < sc.road[1] ? [p, q] : [at(sc.road[1] - 1), at(sc.road[1])];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const eye: V3 = [p[0], p[1], p[2] + EYE];
      return { eye, to: [eye[0] + (b[0] - a[0]) / l, eye[1] + (b[1] - a[1]) / l, eye[2] + (b[2] - a[2]) / l], fov: 60 * RAD, near: 0.3, far: reach + 100 };
    }
    return orbitLook(o, c.show.scale, reach);
  };
  /** Bir sonraki karede çizer; imlecin altındaki noktayı da yeniler. */
  const paint = useCallback(() => {
    if (c.frame) return;
    c.frame = requestAnimationFrame((now) => {
      c.frame = 0;
      const [el, l] = [canvas.current, look()];
      if (!el || !c.renderer) return;
      const ratio = el.ownerDocument.defaultView?.devicePixelRatio ?? 1;
      if (c.moving && c.last) c.slow = now - c.last > SLOW ? c.slow + 1 : Math.max(0, c.slow - 1);
      c.last = c.moving ? now : 0;
      if (c.slow > 3) c.coarse = true;
      const shown = { ...c.show, coarse: c.coarse && !!c.moving };
      el.dataset.coarse = String(shown.coarse && !!c.scene?.meshes.some((m) => m.part === Part.ground && m.index.length > 3 * HEAVY));
      const [w, h] = [el.clientWidth, el.clientHeight];
      if (!l || !w || !h) return c.renderer.draw({ eye: [0, 0, 1], to: [0, 1, 0], fov: 1, near: 1, far: 2 }, c.show, w, h, ratio);
      const p = c.at && c.renderer.pick(l, c.show, w, h, c.at.x, c.at.y);
      const o = c.scene!.origin;
      onPoint(p && [p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
      c.renderer.draw(l, shown, w, h, ratio);
      const { forward: f, right: r, up: u } = axes(l);
      if (cube.current) cube.current.style.transform = `matrix3d(${[0, 1, 2].flatMap((i) => [r[i], -u[i], -f[i], 0]).join()},0,0,0,1)`;
      // tutamaklar düzlemin üst kenarındadır
      const top = c.scene!.max[2] + lift(c.scene!);
      [...(grips.current?.children ?? [])].forEach((g, i) => {
        const q = c.line && gripAt(c.line, i - 1);
        const at = q && project(l, c.show.scale, w, h, [q[0] - o[0], q[1] - o[1], top]);
        (g as HTMLElement).style.visibility = at ? "visible" : "hidden";
        if (at) (g as HTMLElement).style.transform = `translate(${at.x}px, ${at.y}px) translate(-50%, -50%)`;
      });
    });
  }, []);
  const fit = () => {
    if (c.scene) c.orbit = start(c.scene, s.scale);
    setPlaying(false);
    setDrive(null);
    paint();
  };
  const view = (v: ViewName) => {
    fit();
    if (c.orbit) [c.orbit.turn, c.orbit.tilt] = VIEWS[v];
  };
  /** Kesit düzlemini yeniden kurar. */
  const plane = () => {
    const [sc, line] = [c.scene, c.line];
    if (sc && c.renderer) {
      const o = sc.origin;
      const chart = section?.along && section.path === line ? section.along : null;
      const strip = (z: Float64Array) => Float32Array.from([...z].flatMap((v, i) => {
        // son örnek, yuvarlamayla hattın ucunu geçebilir
        const p = along(line!, chart!.d[i])?.at ?? line!.at(-1)!;
        return [p[0] - o[0], p[1] - o[1], v - o[2]];
      }));
      c.renderer.section(line && s.plane && drive === null ? {
        path: line.map(([x, y]) => [x - o[0], y - o[1]]),
        ground: chart ? strip(chart.z) : new Float32Array(), reference: chart?.reference.length ? strip(chart.reference) : new Float32Array(),
        low: sc.min[2] - lift(sc), high: sc.max[2] + lift(sc), mark: c.spot && [c.spot[0] - o[0], c.spot[1] - o[1], c.spot[2] - o[2]],
      } : null);
    }
    paint();
  };
  useEffect(() => {
    if (!hold.current) c.line = section ? (section.path as [number, number][]) : null;
    plane();
  }, [section, scene, s.plane, drive === null, place3d]);
  // düzlem istendi, hat yok: yüzeyin ortasından batı–doğu
  useEffect(() => {
    if (!s.plane || section || !scene) return;
    const { origin: o, min, max } = scene;
    const y = o[1] + (min[1] + max[1]) / 2;
    onSection([[o[0] + min[0], y], [o[0] + max[0], y]]);
  }, [s.plane, scene, !section]);
  useImperativeHandle(ref, () => ({ fit, view, window: () => windowed(), spot: (p) => ((c.spot = p), plane()) }));

  // ayrı pencere: açıkken görünüm ondadır, kapanınca planın üstüne döner
  const shut = useRef<(() => void) | null>(null);
  const windowed = () => {
    if (away) return shut.current?.(), (shut.current = null), setAway(null);
    const node = document.createElement("div");
    node.className = "solidwindow";
    shut.current = childWindow("pegax-solid", t("solid"), "width=1000,height=700", node, () => ((shut.current = null), setAway(null)));
    if (shut.current) setAway(node);
    else onMessage({ kind: "error", title: t("solid"), text: t("solidWindowBlocked") });
  };
  useEffect(() => () => shut.current?.(), []);

  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    c.live = true;
    c.renderer = SolidRenderer.create(el);
    if (!c.renderer) onMessage({ kind: "error", title: t("solid"), text: t("solidNoGl") });
    const lost = (e: Event) => {
      e.preventDefault();
      c.renderer = null;
      // ekran kartı uykudan dönünce ya da sıfırlanınca tuval yeniden kurulur
      setLives((n) => n + 1);
    };
    el.addEventListener("webglcontextlost", lost);
    const size = new ResizeObserver(paint);
    size.observe(el);
    // edilgen olmayan dinleyici: sayfa kaymasın
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      zoom(Math.exp(Math.max(-200, Math.min(200, e.deltaMode ? 30 * e.deltaY : e.deltaY)) * 0.0015), place(e));
    };
    el.addEventListener("wheel", wheel, { passive: false });
    el.focus();
    return () => {
      c.live = false;
      cancelAnimationFrame(c.frame);
      c.frame = 0;
      size.disconnect();
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("webglcontextlost", lost);
      c.renderer?.destroy();
      c.renderer = null;
      onPoint(null);
    };
  }, [place3d, lives]);

  // veri değişince yeniden alınır; bakış korunur
  const raised = s.buildings && buildings?.layer ? buildings : null;
  const wanted = JSON.stringify([revision, s.lines || s.objects ? visible : null, s.objects, s.pipes ? utility : null, raised, differ]);
  useEffect(() => {
    if (!place3d) return;
    let live = true;
    const timer = setTimeout(async () => {
      setWorking(true);
      try {
        const next = await solidScene({ visible: s.lines || s.objects ? visible : null, objects: s.objects, utility: (s.pipes && utility) || null, buildings: raised, difference: differ });
        if (!live) return;
        c.scene = next;
        Object.assign(c, { slow: 0, coarse: false });
        c.renderer?.load(next);
        if (next && !c.orbit) c.orbit = start(next, s.scale);
        setScene(next);
        if (!next?.road[1]) setDrive(null);
        else setDrive((d) => (d === null ? d : Math.min(d, next.road[1])));
      } catch (e) {
        if (live) onMessage({ kind: "error", title: t("solid"), text: errorText(e) });
      } finally {
        if (live) setWorking(false);
      }
    }, 100);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [place3d, wanted, lives]);
  useEffect(paint);

  useEffect(() => {
    if (!playing || !scene) return;
    let [last, frame] = [performance.now(), 0];
    const step = (now: number) => {
      const next = Math.min(scene.road[1], (c.drive ?? 0) + ((now - last) / 1000) * (Number(s.speed) / 3.6));
      last = now;
      moves();
      setDrive(next);
      if (next < scene.road[1]) frame = requestAnimationFrame(step);
      else setPlaying(false);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [playing, scene, s.speed]);

  const place = (e: { clientX: number; clientY: number }) => {
    const r = canvas.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const seen = (at: { x: number; y: number }) => {
    const [el, l] = [canvas.current!, look()];
    return (l && c.renderer?.pick(l, c.show, el.clientWidth, el.clientHeight, at.x, at.y)) ?? null;
  };
  /** İmlecin altındaki nokta yerinde kalır. */
  const zoom = (f: number, at?: { x: number; y: number }) => {
    const o = c.orbit;
    if (!o || c.drive !== null || !c.scene) return;
    const size = Math.hypot(c.scene.max[0] - c.scene.min[0], c.scene.max[1] - c.scene.min[1]) + 1;
    const far = Math.min(10 * size, Math.max(1, o.far * f));
    const p = at && seen(at);
    const k = far / o.far;
    if (p) o.to = [0, 1, 2].map((i) => p[i] + (o.to[i] - p[i]) * k) as V3;
    o.far = far;
    moves();
    paint();
  };
  /** Tutulan tutamak: 0 bütün düzlem, ötekiler hattın köşesi; tutulduğu yer ve hattın eski hali. */
  const hold = useRef<{ i: number; from: [number, number]; line: [number, number][] } | null>(null);
  /** İmlecin, düzlemin üst kenarı kotundaki yeri. */
  const above = (e: { clientX: number; clientY: number }): [number, number] | null => {
    const [el, l, sc] = [canvas.current!, look(), c.scene];
    if (!l || !sc) return null;
    const p = place(e);
    const d = ray(l, el.clientWidth / el.clientHeight, (2 * p.x) / el.clientWidth - 1, 1 - (2 * p.y) / el.clientHeight);
    const k = ((sc.max[2] + lift(sc)) * c.show.scale - l.eye[2]) / d[2];
    return k > 0 && k < 4 * l.far ? [l.eye[0] + d[0] * k + sc.origin[0], l.eye[1] + d[1] * k + sc.origin[1]] : null;
  };
  const slide = (i: number, line: [number, number][], dx: number, dy: number) => {
    // iki noktalı düzlem bütün taşınırken yalnız kendine dik gider
    if (!i && line.length === 2) {
      const [ux, uy] = [line[1][0] - line[0][0], line[1][1] - line[0][1]];
      const k = (dy * ux - dx * uy) / (ux * ux + uy * uy || 1);
      [dx, dy] = [-uy * k, ux * k];
    }
    c.line = line.map(([x, y], k) => (!i || k === i - 1 ? [x + dx, y + dy] : [x, y]));
    plane();
    onSection(c.line);
  };
  const turn = (dx: number, dy: number) => {
    const o = c.orbit;
    if (!o) return;
    o.turn = (((o.turn + dx) % 360) + 360) % 360;
    o.tilt = Math.min(89.9, Math.max(-20, o.tilt + dy));
    moves();
    paint();
  };
  /** Bakılan yer yatayda, imleçle birlikte kayar. */
  const pan = (dx: number, dy: number) => {
    const [o, l] = [c.orbit, look()];
    if (!o || !l) return;
    const pixel = (2 * o.far * Math.tan(FOV / 2)) / canvas.current!.clientHeight;
    const [sn, cs] = [Math.sin(o.turn * RAD), Math.cos(o.turn * RAD)];
    const [r, f] = [-dx * pixel, (dy * pixel) / Math.max(0.2, Math.abs(Math.sin(o.tilt * RAD)))];
    o.to = [o.to[0] + r * cs + f * sn, o.to[1] - r * sn + f * cs, o.to[2]];
    moves();
    paint();
  };

  const drag = useRef<{ x: number; y: number; pan: boolean } | null>(null);
  const down = (e: React.PointerEvent) => {
    canvas.current!.focus();
    canvas.current!.setPointerCapture(e.pointerId);
    // orta tuşun kendi kaydırma işareti çıkmasın
    if (e.button === 1) e.preventDefault();
    drag.current = { ...place(e), pan: e.button === 1 ? !e.shiftKey : e.button !== 0 || e.shiftKey };
  };
  const move = (e: React.PointerEvent) => {
    const at = place(e);
    const d = drag.current;
    c.at = d ? null : at;
    if (!d) return paint();
    if (c.drive === null) (d.pan ? pan : (x: number, y: number) => turn(0.3 * x, 0.3 * y))(at.x - d.x, at.y - d.y);
    Object.assign(d, at);
  };
  const keys: Record<string, () => void> = {
    ArrowLeft: () => turn(-5, 0), ArrowRight: () => turn(5, 0), ArrowUp: () => turn(0, 5), ArrowDown: () => turn(0, -5), "+": () => zoom(0.8), "-": () => zoom(1.25),
    " ": () => scene?.road[1] && (setDrive((d) => (d === null || d >= scene.road[1] ? 0 : d)), setPlaying(!playing)),
  };

  const stations = useMemo(() => {
    const road = work ? (JSON.parse(work) as TerrainSettings).road : null;
    return new Stations(scene?.road[0] ?? 0, scene?.road[1] ?? Infinity, road?.equations ?? []);
  }, [work, scene]);
  const km = (d: number) => kmAt(stations, stations.start + d);
  const at = (f: number) => (scene ? `${formatNumber(scene.origin[2] + scene.min[2] + height * f, 1)}` : "");
  const v2 = (v: number) => formatNumber(v, step < 1 ? 2 : 1);
  const bands = [t("solidCutOver", v2(2 * step)), t("solidCutBand", v2(step), v2(2 * step)), t("solidCutBand", v2(SAME * step), v2(step)), t("solidSame", v2(SAME * step)),
    t("solidFillBand", v2(SAME * step), v2(step)), t("solidFillBand", v2(step), v2(2 * step)), t("solidFillOver", v2(2 * step))];
  const swatch = (name: string, text: string) => <li key={name + text}><i style={{ background: `var(--${name})` }} />{text}</li>;

  return (
    <>
      {place3d && createPortal(
        <div className="solid">
          <canvas key={lives} ref={canvas} tabIndex={0} aria-label={t("solidCanvas")} data-triangles={scene ? scene.meshes.filter((m) => m.part === Part.ground).reduce((n, m) => n + m.index.length / 3, 0) : undefined} data-ready={scene ? (working ? "hesap" : "hazır") : undefined}
            onPointerDown={down} onPointerMove={move} onPointerUp={() => (drag.current = null)} onPointerCancel={() => (drag.current = null)}
            onPointerLeave={() => ((c.at = null), paint())} onContextMenu={(e) => e.preventDefault()}
            onDoubleClick={(e) => {
              const p = seen(place(e));
              if (p && c.orbit && drive === null) (c.orbit.to = p), paint();
            }}
            onKeyDown={(e) => {
              if (!keys[e.key]) return;
              e.preventDefault();
              keys[e.key]();
            }} />
          {scene === null && !working && (
            <div className="notice">{t("solidNoSurface")} <button onClick={onTerrain}>{t("solidOpenTerrain")}</button></div>
          )}
          {scene && drive === null && <Cube ref={cube} onView={view} />}
          {scene && <output className="scale">{t("solidScaleNote", formatPlain(show.scale, 1))}</output>}
          {scene && s.plane && drive === null && section && (
            <div ref={grips} className="grips">
              {[0, ...section.path.map((_, i) => i + 1)].map((i) => (
                <button key={i} aria-label={i ? t("solidPlaneEnd", i) : t("solidPlaneMove")} title={i ? t("solidPlaneEnd", i) : t("solidPlaneMove")}
                  onPointerDown={(e) => {
                    const from = above(e);
                    if (!from || !c.line) return;
                    e.currentTarget.setPointerCapture(e.pointerId);
                    hold.current = { i, from, line: c.line };
                  }}
                  onPointerMove={(e) => {
                    const [h, p] = [hold.current, hold.current && above(e)];
                    if (h && p) slide(h.i, h.line, p[0] - h.from[0], p[1] - h.from[1]);
                  }}
                  onPointerUp={() => (hold.current = null)} onPointerCancel={() => (hold.current = null)}
                  onKeyDown={(e) => {
                    const by = e.shiftKey ? 10 : 1;
                    const d = ({ ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, by], ArrowDown: [0, -by] } as Record<string, [number, number]>)[e.key];
                    if (!d || !c.line) return;
                    e.preventDefault();
                    slide(i, c.line, ...d);
                  }} />
              ))}
            </div>
          )}
          {scene && show.paint !== "plain" && (
            <ul className="legend" aria-label={t(s.paint === "height" ? "solidHeight" : s.paint === "slope" ? "solidSlope" : "solidDifference")}>
              {s.paint === "difference" ? RAMP.difference.map((n, i) => swatch(n, bands[i])) : s.paint === "height" ? RAMP.height.map((n, i) => swatch(n, `${at(i / 3)} m`)).reverse() : RAMP.slope.map((n, i) => swatch(n, SLOPES[i]))}
              {s.contours && interval > 0 && <li>{t("solidInterval", formatNumber(interval, interval < 1 ? 2 : 0))}</li>}
            </ul>
          )}
          {drive !== null && <output className="drive">{km(drive)}</output>}
          {!!scene && <ul className="legend parts" aria-label={t("solidLegend")}>{([[Part.platform, "solid-road", "solidRoad"], [Part.cut, "solid-cut", "solidCut"], [Part.fill, "solid-fill", "solidFill"], [Part.reference, "solid-reference", "solidReference"], [Part.sewer, "solid-sewer", "solidSewer"],
            [Part.storm, "solid-storm", "solidStorm"], [Part.water, "solid-water", "solidWater"], [Part.manhole, "solid-manhole", "solidManhole"], [Part.building, "solid-building", "solidBuildings"]] as const).filter(([p]) => has(p)).map(([, name, text]) => swatch(name, t(text)))}</ul>}
          {!!scene?.road[1] && (
            <div className="drivebar" role="group" aria-label={t("solidDrive")}>
              <button className={playing ? "" : "primary"} onClick={keys[" "]}>{t(playing ? "solidPause" : "solidPlay")}</button>
              <input type="range" aria-label={t("solidDrivePlace")} min={0} max={scene.road[1]} step={1} value={drive ?? 0} onChange={(e) => (setPlaying(false), setDrive(Number(e.target.value)))} />
              <select aria-label={t("solidSpeed")} value={s.speed} onChange={(e) => set({ speed: e.target.value as Settings["speed"] })}>{SPEEDS.map((v) => <option key={v}>{v}</option>)}</select>
              <button disabled={drive === null} onClick={() => (setPlaying(false), setDrive(null))}>{t("solidLeave")}</button>
            </div>
          )}
        </div>, place3d)}
      {on("setup") && <section className="jobform solidpanel" aria-label={t("solid")}>
        <section>
          <Choice label={t("solidPaint")} value={s.paint} onChange={(paint) => set({ paint })} options={[["height", t("solidHeight")], ["slope", t("solidSlope")], ["difference", t("solidDifference")], ["plain", t("solidPlain")]]} />
          {s.paint === "difference" && (compared ? <Num label={t("solidStep")} value={s.step} min={0.001} hint={formatPlain(step, 3)} onChange={(step) => set({ step })} /> : <p className="warn">{t("solidNoCompare")}</p>)}
          <label className="field">{t("solidScale")} ×{formatPlain(s.scale, 1)}
            <input type="range" aria-label={t("solidScale")} min={1} max={10} step={0.5} value={s.scale} onChange={(e) => set({ scale: Number(e.target.value) })} />
          </label>
          <Check label={t("solidLight")} value={s.light} onChange={(light) => set({ light })} />
          <Check label={t("solidEdges")} value={s.edges} onChange={(edges) => set({ edges })} />
          <Check label={t("solidContours")} value={s.contours} onChange={(contours) => set({ contours })} />
          <Check label={t("solidLines")} value={s.lines} onChange={(lines) => set({ lines })} />
          <Check label={t("solidObjects")} title={t("solidObjectsTitle")} value={s.objects} onChange={(objects) => set({ objects })} />
          <Check label={t("solidBuildings")} value={s.buildings} onChange={(buildings) => set({ buildings })} />
          {s.buildings && (
            <>
              <Choice label={t("solidBuildingLayer")} value={buildings?.layer ?? ""} onChange={(layer) => onBuildings({ ...BUILDINGS, ...buildings, layer })} options={[["", "–"], ...layers.map((n) => [n, n] as const)]} />
              <Num label={t("solidBuildingHeight")} value={(buildings ?? BUILDINGS).height} min={0} onChange={(v) => v !== null && onBuildings({ ...BUILDINGS, ...buildings, height: v })} />
              <Num label={t("solidFloor")} value={(buildings ?? BUILDINGS).floor} min={0.1} onChange={(v) => v !== null && onBuildings({ ...BUILDINGS, ...buildings, floor: v })} />
              <p className="hint">{t("solidBuildingHint")}</p>
              {!!scene?.buildings[1] && <p className="warn">{t("solidBuildingSkipped", formatCount(scene.buildings[1]))}</p>}
            </>
          )}
          <Check label={t("solidPlane")} title={t("solidPlaneTitle")} value={s.plane} onChange={(plane) => set({ plane })} />
          {s.plane && <Check label={t("solidClip")} title={t("solidClipTitle")} value={s.clip} disabled={section?.path.length !== 2} onChange={(clip) => set({ clip })} />}
          <Check label={t("solidReference")} value={s.reference} disabled={!has(Part.reference)} onChange={(reference) => set({ reference })} />
          <Check label={t("solidPipes")} value={s.pipes} onChange={(pipes) => set({ pipes })} />
          <Check label={t("solidThrough")} title={t("solidThroughTitle")} value={s.through} onChange={(through) => set({ through })} />
          
          {scene?.partial && <p className="hint">{t("solidPartial")}</p>}
        </section>
        {!scene?.road[1] && <p className="hint">{t("solidNoRoad")}</p>}
        <p className="hint">{t("solidHint")}</p>
      </section>}
    </>
  );
}

