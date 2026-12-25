import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";
import { fit, pan, toWorld, zoomAt, type View } from "../drawing/view";
import type { Drawing } from "../drawing/wire";
import { t } from "../i18n";
import { NOTHING, type Hidden } from "../render/plan";
import { createRenderer, resize, type Renderer } from "../render/renderer";
import { TextPainter } from "../render/texts";
import { drawDecor } from "../render/decor";
import { monoFont, theme, uiFont } from "./theme";

/** Araçların geçici çizimi (dünya koordinatı): seçilecek eleman, kesit hattı. */
export interface Sketch {
  shapes: { points: readonly (readonly [number, number])[]; color: string; closed?: boolean; width?: number; dashed?: boolean; /** ARGB değil CSS */ fill?: string }[];
  /** `square`: tutamak */
  marks: { at: readonly [number, number]; color: string; square?: boolean; label?: string; /** işaretsiz, ortalanmış yazı */ plain?: boolean; /** yazının ekrandaki yeri: x ekseninden dönüklük (rad) ve aşağı kayma (piksel) */ turn?: number; down?: number; /** soldan başlar */ start?: boolean; mono?: boolean }[];
}

export interface CanvasHandle {
  zoomAll(): void;
  /** `layer`: 0 arazi, 1 çizim araçları, 2 öteki paneller. */
  sketch(s: Sketch, layer?: 0 | 1 | 2): void;
  /** Bir CSS pikselinin dünyadaki boyu, m. */
  pixel(): number;
  /** Nokta görünmüyorsa görünümü ona taşır. */
  reveal(p: readonly [number, number]): void;
  view(): View;
  /** Noktaların hepsi görünecek kadar uzaklaşır ya da yaklaşır. */
  frame(points: readonly (readonly [number, number])[]): void;
}

/** Bu kadar pikselden az oynayan basış tıklamadır, kaydırma değil. */
const CLICK_SLOP = 4;

interface Props {
  drawing: Drawing | null;
  /** `opened` değişince gösterilecek yer; yoksa bütün çizim */
  start: View | null;
  /** değişince bütün çizim gösterilir; `drawing` yalnız yenilenince görünüm oynamaz */
  opened: number;
  /** düzenlemede eklenenler ve çizimin gizlenen parçaları */
  additions: Drawing | null;
  hidden: Hidden;
  /** sol sürükleme kaydırmaz, pencere çizer */
  selecting: boolean;
  /** çizimin üstündeki hesap sonucu; değişmesi görünümü oynatmaz */
  overlay: Drawing | null;
  visible: readonly boolean[];
  /** ızgara noktaları */
  grid: boolean;
  ref: Ref<CanvasHandle>;
  /** İmlecin dünya koordinatı. React'i her fare olayında çizdirmemek için doğrudan çağrılır. */
  onCursor(p: { x: number; y: number } | null): void;
  onRenderer(kind: string): void;
  /** Sol tık (sürüklemeden). */
  onClick(p: { x: number; y: number }, shift: boolean): void;
  /** Sürüklenen seçim penceresi; `b` yoksa bırakıldı. */
  onWindow(a: { x: number; y: number }, b: { x: number; y: number }, done: boolean, shift: boolean): void;
  /** Sağ tık. */
  onFinish(): void;
}

export function Canvas({ drawing, start, opened, additions, hidden, selecting, overlay, visible, grid, ref, onCursor, onRenderer, onClick, onWindow, onFinish }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const textCanvas = useRef<HTMLCanvasElement>(null);
  const overlayTexts = useRef<HTMLCanvasElement>(null);
  const sketchCanvas = useRef<HTMLCanvasElement>(null);
  const decor = useRef<HTMLCanvasElement>(null);
  const press = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const [failed, setFailed] = useState(false);
  // çizim durumu React dışında: kaydırma/yakınlaştırma yeniden render etmez
  const s = useRef({ view: { x: 0, y: 0, scale: 1, width: 1, height: 1 } as View, frame: 0, renderer: null as Renderer | null, texts: null as TextPainter | null, overlayTexts: null as TextPainter | null, drawing, additions, hidden, overlay, visible, grid, selecting, sketches: [{ shapes: [], marks: [] }, { shapes: [], marks: [] }, { shapes: [], marks: [] }] as [Sketch, Sketch, Sketch] });
  s.current.selecting = selecting;
  s.current.visible = visible;
  s.current.grid = grid;

  const redraw = () => {
    const c = s.current;
    c.frame ||= requestAnimationFrame(() => {
      c.frame = 0;
      c.renderer?.draw(c.view, c.visible);
      if (c.drawing) drawDecor(decor.current!, c.view, c.grid, t("northLetter"));
      c.texts?.draw(c.view, c.visible);
      c.overlayTexts?.draw(c.view, null);
      drawSketch(sketchCanvas.current!, c.view, c.sketches);
    });
  };
  const zoomAll = () => {
    const c = s.current;
    // ölçü doğrudan alınır: katman paneli yeni açıldıysa ResizeObserver henüz haber vermemiştir
    const { width, height } = host.current!.getBoundingClientRect();
    const boxes = [c.drawing?.view, c.additions?.view].filter((b) => !!b);
    if (!boxes.length) c.view = { ...c.view, x: 0, y: 0, scale: Math.max(1, width) / 200, width: Math.max(1, width), height: Math.max(1, height) };
    else {
      const box = boxes.reduce((a, b) => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) }));
      // tek nokta: çevresiyle
      const pad = Math.max(box.x1 - box.x0, box.y1 - box.y0) < 1e-3 ? 10 : 0;
      c.view = fit({ ...c.view, width: Math.max(1, width), height: Math.max(1, height) }, { x0: box.x0 - pad, y0: box.y0 - pad, x1: box.x1 + pad, y1: box.y1 + pad });
    }
    redraw();
  };
  useImperativeHandle(ref, () => ({
    zoomAll,
    sketch(sketch, layer = 0) {
      s.current.sketches[layer] = sketch;
      redraw();
    },
    pixel: () => 1 / s.current.view.scale,
    view: () => s.current.view,
    frame(points) {
      if (!points.length) return;
      const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
      const [x0, y0, x1, y1] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
      const pad = Math.max(x1 - x0, y1 - y0) < 1e-3 ? 10 : 0;
      s.current.view = fit(s.current.view, { x0: x0 - pad, y0: y0 - pad, x1: x1 + pad, y1: y1 + pad });
      redraw();
    },
    reveal([x, y]) {
      const v = s.current.view;
      if (Math.abs(x - v.x) * v.scale * 2 < v.width && Math.abs(y - v.y) * v.scale * 2 < v.height) return;
      s.current.view = { ...v, x, y };
      redraw();
    },
  }));

  useEffect(() => {
    const c = s.current;
    let live = true;
    c.texts = new TextPainter(textCanvas.current!);
    c.overlayTexts = new TextPainter(overlayTexts.current!);
    const el = host.current!;
    let attempt = 0;
    const start = async () => {
      const mine = ++attempt; // kurulum sürerken yeniden kopabilir: yalnız son deneme geçerli
      c.renderer?.destroy();
      c.renderer = null;
      let r: Renderer | null = null;
      // grafik süreci yeniden başlarken bağlam birkaç yüz ms verilmeyebilir
      for (let k = 0; k < 6 && !r && live && mine === attempt; k++) {
        if (k) await new Promise((done) => setTimeout(done, 250 * k));
        r = await createRenderer(el, () => live && mine === attempt && void start());
      }
      if (!live || mine !== attempt) return r?.destroy();
      c.renderer = r;
      setFailed(!r);
      onRenderer(r?.kind ?? "");
      r?.load(c.drawing);
      r?.additions(c.additions);
      if (c.hidden !== NOTHING) r?.hide(c.hidden);
      r?.overlay(c.overlay);
      redraw();
    };
    void start();
    // ekran kartı süreci çökerse yazı tuvali de silinir (donuk beyaz); tarayıcı geri verene kadar gizlenir
    const texts = [decor.current!, textCanvas.current!, overlayTexts.current!, sketchCanvas.current!];
    const textLost = (e: Event) => void ((e.target as HTMLElement).style.visibility = "hidden");
    const textRestored = (e: Event) => {
      (e.target as HTMLElement).style.visibility = "";
      redraw();
    };
    for (const x of texts) {
      x.addEventListener("contextlost", textLost);
      x.addEventListener("contextrestored", textRestored);
    }
    const size = new ResizeObserver(([e]) => {
      const [width, height] = [Math.max(1, e.contentRect.width), Math.max(1, e.contentRect.height)];
      // sol üst köşe yerinde kalır: panel ya da kesit açılınca çizim kaymaz
      const [x, y] = [c.view.x + (width - c.view.width) / 2 / c.view.scale, c.view.y - (height - c.view.height) / 2 / c.view.scale];
      c.view = { x, y, scale: c.view.scale, width, height };
      redraw();
    });
    size.observe(host.current!);
    return () => {
      live = false;
      size.disconnect();
      for (const x of texts) {
        x.removeEventListener("contextlost", textLost);
        x.removeEventListener("contextrestored", textRestored);
      }
      cancelAnimationFrame(c.frame);
      c.frame = 0;
      c.renderer?.destroy();
      c.renderer = null;
    };
    // yalnız kurulumda
  }, []);

  useEffect(() => {
    s.current.drawing = drawing;
    s.current.renderer?.load(drawing);
    s.current.texts?.load(drawing);
    redraw();
  }, [drawing]);

  useEffect(() => {
    const c = s.current;
    const [first, box] = [!c.drawing?.view && !c.additions?.view, additions?.view];
    c.additions = additions;
    // boş çizimin ilk nesnesi (açılan proje, yazılan koordinat) ekranın dışında kalmasın
    if (first && box) {
      const { x, y, scale, width, height } = c.view;
      if (Math.max(x - box.x0, box.x1 - x) * scale * 2 > width || Math.max(y - box.y0, box.y1 - y) * scale * 2 > height) zoomAll();
    }
    s.current.renderer?.additions(additions);
    s.current.texts?.load(additions, 1);
    redraw();
  }, [additions]);

  // çizim yüklendikten sonra
  useEffect(() => {
    s.current.hidden = hidden;
    s.current.renderer?.hide(hidden);
    s.current.texts?.hide(hidden.texts);
    redraw();
  }, [drawing, hidden]);

  useEffect(() => {
    if (!start) return zoomAll();
    const { width, height } = s.current.view;
    s.current.view = { ...start, width, height };
    redraw();
  }, [opened]);

  useEffect(() => {
    s.current.overlay = overlay;
    s.current.renderer?.overlay(overlay);
    s.current.overlayTexts?.load(overlay);
    redraw();
  }, [overlay]);

  useEffect(redraw, [visible, grid]);

  // React'in wheel dinleyicisi pasif; sayfa kaymasını önlemek için doğrudan bağlanır
  useEffect(() => {
    const el = host.current!;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const lines = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 33 : 1;
      const r = el.getBoundingClientRect();
      s.current.view = zoomAt(s.current.view, e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * lines * 0.002));
      redraw();
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, []);

  const lastMiddle = useRef(0);
  return (
    <div
      ref={host}
      className="canvas"
      onPointerDown={(e) => {
        if (e.button > 1) return;
        e.preventDefault(); // orta tuşun otomatik kaydırması
        e.currentTarget.setPointerCapture(e.pointerId);
        press.current = e.button === 0 ? { x: e.clientX, y: e.clientY, moved: false } : null;
        if (e.button === 1) {
          if (e.timeStamp - lastMiddle.current < 400) zoomAll();
          lastMiddle.current = e.timeStamp;
        }
      }}
      onPointerMove={(e) => {
        const c = s.current;
        const p = press.current;
        if (p && Math.hypot(e.clientX - p.x, e.clientY - p.y) > CLICK_SLOP) p.moved = true;
        const r = e.currentTarget.getBoundingClientRect();
        // tıklamanın el titremesi çizimi kaydırmaz
        if (p?.moved && c.selecting) onWindow(toWorld(c.view, p.x - r.left, p.y - r.top), toWorld(c.view, e.clientX - r.left, e.clientY - r.top), false, e.shiftKey);
        else if (e.currentTarget.hasPointerCapture(e.pointerId) && (!p || p.moved)) {
          c.view = pan(c.view, e.movementX, e.movementY);
          redraw();
        }
        onCursor(c.drawing ? toWorld(c.view, e.clientX - r.left, e.clientY - r.top) : null);
      }}
      onPointerUp={(e) => {
        const p = press.current;
        press.current = null;
        const c = s.current;
        if (!p || e.button !== 0 || !c.drawing) return;
        const r = e.currentTarget.getBoundingClientRect();
        const at = toWorld(c.view, e.clientX - r.left, e.clientY - r.top);
        if (!p.moved) onClick(at, e.shiftKey);
        else if (c.selecting) onWindow(toWorld(c.view, p.x - r.left, p.y - r.top), at, true, e.shiftKey);
      }}
      onPointerCancel={() => void (press.current = null)}
      onContextMenu={(e) => {
        e.preventDefault();
        onFinish();
      }}
      onPointerLeave={() => onCursor(null)}
    >
      <canvas ref={decor} className="texts decor" />
      <canvas ref={textCanvas} className="texts" />
      <canvas ref={overlayTexts} className="texts" />
      <canvas ref={sketchCanvas} className="texts" />
      {failed && <p className="notice">{t("error_renderer")}</p>}
    </div>
  );
}

function drawSketch(canvas: HTMLCanvasElement, v: View, sketches: readonly Sketch[]) {
  // kimi (yazılım) ekran kartında Chromium, yalnız temizlenen tuvalin eski karesini göstermeyi sürdürür: boşsa ekrandan kalkar
  const empty = sketches.every((s) => !s.shapes.length && !s.marks.length);
  canvas.style.display = empty ? "none" : "";
  const ctx = canvas.getContext("2d")!;
  resize(canvas, v);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, v.width, v.height);
  const at = ([x, y]: readonly [number, number]) => [v.width / 2 + (x - v.x) * v.scale, v.height / 2 - (y - v.y) * v.scale] as const;
  for (const s of sketches) {
    for (const { points, color, closed, width = 2, dashed, fill } of s.shapes) {
      ctx.lineWidth = width;
      ctx.strokeStyle = color;
      ctx.setLineDash(dashed ? [6, 4] : []);
      ctx.beginPath();
      points.forEach((p) => ctx.lineTo(...at(p)));
      if (closed) ctx.closePath();
      if (fill) {
        ctx.fillStyle = fill;
        ctx.fill();
      }
      ctx.stroke();
    }
    ctx.setLineDash([]);
    ctx.lineWidth = 2;
    ctx.font = uiFont(12);
    for (const m of s.marks) {
      ctx.strokeStyle = m.color;
      const [x, y] = at(m.at);
      if (m.plain) {
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(-(m.turn ?? 0));
        ctx.textAlign = m.start ? "start" : "center";
        if (m.mono) ctx.font = monoFont(11);
        ctx.lineJoin = "round";
        ctx.lineWidth = 3;
        ctx.strokeStyle = theme("canvas");
        ctx.strokeText(m.label ?? "", 0, m.down ?? 4);
        ctx.fillStyle = m.color;
        ctx.fillText(m.label ?? "", 0, m.down ?? 4);
        ctx.restore();
        continue;
      }
      ctx.beginPath();
      if (m.square) {
        ctx.fillStyle = theme("canvas");
        ctx.rect(x - 4, y - 4, 8, 8);
        ctx.fill();
      }
      else ctx.arc(x, y, 6, 0, 2 * Math.PI);
      ctx.stroke();
      if (m.label) {
        ctx.fillStyle = m.color;
        ctx.fillText(m.label, x + 12, y - 10);
      }
    }
  }
}
