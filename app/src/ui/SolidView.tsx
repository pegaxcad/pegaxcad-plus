import { useCallback, useEffect, useImperativeHandle, useMemo, useRef, useState, type Ref } from "react";
import { createPortal } from "react-dom";
import type { Scene } from "../drawing/scene";
import { Part } from "../drawing/scene";
import { formatNumber, t } from "../i18n";
import { niceStep } from "../render/decor";
import { RAMP, SolidRenderer, type Look, type Paint, type Show, type V3 } from "../render/solid";
import { errorText, solidScene, type Message, type TerrainSettings, type UtilitySettings } from "./api";
import { Check, Choice, PanelHead } from "./form";
import { kmAt } from "./RoadPanel";
import { Stations } from "./stations";

export interface SolidHandle { fit(): void }
interface Props {
  ref: Ref<SolidHandle>;
  onClose(): void;
  /** görünümün yeri (planın üstü) */
  stage: HTMLElement | null;
  /** sonuçların numarası: arazi, yol ya da çizim değişince artar */
  revision: string;
  visible: boolean[];
  /** arazi ayarlarının JSON'u (istasyon eşitlikleri için) */
  work: string | null;
  utility: UtilitySettings | undefined;
  /** gösterilen yüzey noktası */
  onPoint(p: V3 | null): void;
  onTerrain(): void;
  onMessage(m: Message): void;
}

interface Settings { paint: Paint; scale: string; contours: boolean; lines: boolean; reference: boolean; pipes: boolean; through: boolean; speed: string }
const START: Settings = { paint: "height", scale: "1", contours: true, lines: true, reference: false, pipes: true, through: false, speed: "50" };
const KEY = "gorunum3b";
const saved = (): Settings => {
  try {
    return { ...START, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Settings>) };
  } catch {
    return START;
  }
};
const SCALES = ["1", "2", "3", "5", "10"] as const;
const SPEEDS = ["30", "50", "80", "110"] as const;
/** Eğim sınıfları (`pegax_tin::analysis::SLOPE_CLASSES`). */
const SLOPES = ["%0–5", "%5–15", "%15–30", "%30+"];

const RAD = Math.PI / 180;
/** Yörünge bakışı: bakılan yer (yerel, gerçek kot), uzaklık, kuzeyden saat yönünde bakış yönü ve yataydan aşağı açı. */
interface Orbit { to: V3; far: number; turn: number; tilt: number }
const FOV = 45 * RAD;
/** Sürücünün göz yüksekliği (`pegax_calc::sight::EYE`) ve baktığı uzaklık, m. */
const [EYE, AHEAD] = [1.08, 25];
/** Yükseklik boyunca yaklaşık eşyükselti sayısı. */
const LEVELS = 25;

function start(s: Scene, scale: number): Orbit {
  const mid = (i: number) => (s.min[i] + s.max[i]) / 2;
  const size = Math.hypot(s.max[0] - s.min[0], s.max[1] - s.min[1], (s.max[2] - s.min[2]) * scale);
  return { to: [mid(0), mid(1), mid(2)], far: (0.5 * Math.max(size, 1)) / Math.tan(FOV / 2), turn: 30, tilt: 35 };
}

/** Üç boyutlu görünüm: planın üstünü örten tuval ve sağdaki ayarları. */
export function SolidView({ ref, onClose, stage, revision, visible, work, utility, onPoint, onTerrain, onMessage }: Props) {
  const [s, setSettings] = useState(saved);
  const set = (c: Partial<Settings>) =>
    setSettings((v) => {
      const next = { ...v, ...c };
      localStorage.setItem(KEY, JSON.stringify(next));
      return next;
    });
  const [scene, setScene] = useState<Scene | null | undefined>(undefined);
  const [working, setWorking] = useState(false);
  /** yol boyunca sürüş: yolun başından uzaklık; yörüngede null */
  const [drive, setDrive] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const has = (...parts: number[]) => !!scene?.meshes.some((m) => parts.includes(m.part));

  const height = scene ? scene.max[2] - scene.min[2] : 0;
  const interval = height > 0 ? niceStep(height / LEVELS) : 0;
  const show = useMemo((): Show => ({
    paint: s.paint, scale: drive === null ? Number(s.scale) : 1, contour: s.contours ? interval : 0,
    lines: s.lines, reference: s.reference, pipes: s.pipes, through: s.through,
  }), [s, interval, drive === null]);

  const c = useRef({ renderer: null as SolidRenderer | null, orbit: null as Orbit | null, scene: null as Scene | null, show, drive, frame: 0, at: null as { x: number; y: number } | null, live: true }).current;
  Object.assign(c, { show, drive });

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
    const k = c.show.scale;
    const to: V3 = [o.to[0], o.to[1], o.to[2] * k];
    const [turn, tilt] = [o.turn * RAD, o.tilt * RAD];
    const flat = Math.cos(tilt) * o.far;
    const eye: V3 = [to[0] - Math.sin(turn) * flat, to[1] - Math.cos(turn) * flat, to[2] + Math.sin(tilt) * o.far];
    return { eye, to, fov: FOV, near: Math.max(o.far / 200, 0.1), far: o.far + reach * k };
  };
  /** Bir sonraki karede çizer; imlecin altındaki noktayı da yeniler. */
  const paint = useCallback(() => {
    if (c.frame) return;
    c.frame = requestAnimationFrame(() => {
      c.frame = 0;
      const [el, l] = [canvas.current, look()];
      if (!el || !c.renderer) return;
      const [w, h] = [el.clientWidth, el.clientHeight];
      if (!l || !w || !h) return c.renderer.draw({ eye: [0, 0, 1], to: [0, 1, 0], fov: 1, near: 1, far: 2 }, c.show, w, h, devicePixelRatio);
      const p = c.at && c.renderer.pick(l, c.show, w, h, c.at.x, c.at.y);
      const o = c.scene!.origin;
      onPoint(p && [p[0] + o[0], p[1] + o[1], p[2] + o[2]]);
      c.renderer.draw(l, c.show, w, h, devicePixelRatio);
    });
  }, []);
  const fit = () => {
    if (c.scene) c.orbit = start(c.scene, Number(s.scale));
    setPlaying(false);
    setDrive(null);
    paint();
  };
  useImperativeHandle(ref, () => ({ fit }));

  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    c.live = true;
    c.renderer = SolidRenderer.create(el);
    if (!c.renderer) onMessage({ kind: "error", title: t("solid"), text: t("solidNoGl") });
    const lost = (e: Event) => {
      e.preventDefault();
      c.renderer = null;
      onMessage({ kind: "error", title: t("solid"), text: t("solidLost") });
      onClose();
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
  }, [stage]);

  // veri değişince yeniden alınır; bakış korunur
  const wanted = JSON.stringify([revision, s.lines ? visible : null, s.pipes ? utility : null]);
  useEffect(() => {
    if (!stage) return;
    let live = true;
    const timer = setTimeout(async () => {
      setWorking(true);
      try {
        const next = await solidScene(s.lines ? visible : null, (s.pipes && utility) || null);
        if (!live) return;
        c.scene = next;
        c.renderer?.load(next);
        if (next && !c.orbit) c.orbit = start(next, Number(s.scale));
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
  }, [stage, wanted]);
  useEffect(paint);

  useEffect(() => {
    if (!playing || !scene) return;
    let [last, frame] = [performance.now(), 0];
    const step = (now: number) => {
      const next = Math.min(scene.road[1], (c.drive ?? 0) + ((now - last) / 1000) * (Number(s.speed) / 3.6));
      last = now;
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
    paint();
  };
  const turn = (dx: number, dy: number) => {
    const o = c.orbit;
    if (!o) return;
    o.turn = (((o.turn + dx) % 360) + 360) % 360;
    o.tilt = Math.min(89.9, Math.max(-20, o.tilt + dy));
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
    paint();
  };

  const drag = useRef<{ x: number; y: number; pan: boolean } | null>(null);
  const down = (e: React.PointerEvent) => {
    canvas.current!.focus();
    canvas.current!.setPointerCapture(e.pointerId);
    drag.current = { ...place(e), pan: e.button !== 0 || e.shiftKey };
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
  const swatch = (name: string, text: string) => <li key={name + text}><i style={{ background: `var(--${name})` }} />{text}</li>;

  return (
    <>
      {stage && createPortal(
        <div className="solid">
          <canvas ref={canvas} tabIndex={0} aria-label={t("solidCanvas")} data-ready={scene ? (working ? "hesap" : "hazır") : undefined}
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
          {scene && s.paint !== "plain" && (
            <ul className="legend" aria-label={t(s.paint === "height" ? "solidHeight" : "solidSlope")}>
              {s.paint === "height" ? RAMP.height.map((n, i) => swatch(n, `${at(i / 3)} m`)).reverse() : RAMP.slope.map((n, i) => swatch(n, SLOPES[i]))}
              {s.contours && interval > 0 && <li>{t("solidInterval", formatNumber(interval, interval < 1 ? 2 : 0))}</li>}
            </ul>
          )}
          {drive !== null && <output className="drive">{km(drive)}</output>}
        </div>, stage)}
      <aside className="terrain solidpanel" aria-label={t("solid")}>
        <PanelHead title={t("solid")} onClose={onClose} />
        <section>
          <Choice label={t("solidPaint")} value={s.paint} onChange={(paint) => set({ paint })} options={[["height", t("solidHeight")], ["slope", t("solidSlope")], ["plain", t("solidPlain")]]} />
          <Choice label={t("solidScale")} value={s.scale} onChange={(scale) => set({ scale })} options={SCALES.map((v) => [v, `×${v}`] as const)} />
          <Check label={t("solidContours")} value={s.contours} onChange={(contours) => set({ contours })} />
          <Check label={t("solidLines")} value={s.lines} onChange={(lines) => set({ lines })} />
          <Check label={t("solidReference")} value={s.reference} disabled={!has(Part.reference)} onChange={(reference) => set({ reference })} />
          <Check label={t("solidPipes")} value={s.pipes} onChange={(pipes) => set({ pipes })} />
          <Check label={t("solidThrough")} title={t("solidThroughTitle")} value={s.through} onChange={(through) => set({ through })} />
          <div className="row"><button onClick={fit}>{t("zoomAll")}</button></div>
          {scene?.partial && <p className="hint">{t("solidPartial")}</p>}
        </section>
        <h2>{t("solidDrive")}</h2>
        {scene?.road[1] ? (
          <section>
            <label className="field">{drive === null ? t("solidDrivePlace") : km(drive)}
              <input type="range" aria-label={t("solidDrivePlace")} min={0} max={scene.road[1]} step={1} value={drive ?? 0} onChange={(e) => (setPlaying(false), setDrive(Number(e.target.value)))} />
            </label>
            <Choice label={t("solidSpeed")} value={s.speed} onChange={(speed) => set({ speed })} options={SPEEDS.map((v) => [v, v] as const)} />
            <div className="row">
              <button className={playing ? "" : "primary"} onClick={keys[" "]}>{t(playing ? "solidPause" : "solidPlay")}</button>
              <button disabled={drive === null} onClick={() => (setPlaying(false), setDrive(null))}>{t("solidLeave")}</button>
            </div>
          </section>
        ) : <p className="hint">{t("solidNoRoad")}</p>}
        <h2>{t("solidLegend")}</h2>
        <ul className="legend">
          {([[Part.platform, "solid-road", "solidRoad"], [Part.cut, "solid-cut", "solidCut"], [Part.fill, "solid-fill", "solidFill"], [Part.reference, "solid-reference", "solidReference"], [Part.sewer, "solid-sewer", "solidSewer"],
            [Part.storm, "solid-storm", "solidStorm"], [Part.water, "solid-water", "solidWater"], [Part.manhole, "solid-manhole", "solidManhole"]] as const).filter(([p]) => has(p)).map(([, name, text]) => swatch(name, t(text)))}
        </ul>
        <p className="hint">{t("solidHint")}</p>
      </aside>
    </>
  );
}

