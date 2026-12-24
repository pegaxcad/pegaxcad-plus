import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";
import { fit, pan, toWorld, zoomAt, type View } from "../drawing/view";
import type { Drawing } from "../drawing/wire";
import { t } from "../i18n";
import { createRenderer, resize, type Renderer } from "../render/renderer";
import { TextPainter } from "../render/texts";

/** Araçların geçici çizimi (dünya koordinatı): seçilecek eleman, kesit hattı. */
export interface Sketch {
  shapes: { points: readonly (readonly [number, number])[]; color: string; closed?: boolean; width?: number }[];
  marks: { at: readonly [number, number]; color: string }[];
}

export interface CanvasHandle {
  zoomAll(): void;
  sketch(s: Sketch): void;
  /** Bir CSS pikselinin dünyadaki boyu, m. */
  pixel(): number;
}

/** Bu kadar pikselden az oynayan basış tıklamadır, kaydırma değil. */
const CLICK_SLOP = 4;

interface Props {
  drawing: Drawing | null;
  /** çizimin üstündeki hesap sonucu; değişmesi görünümü oynatmaz */
  overlay: Drawing | null;
  visible: readonly boolean[];
  ref: Ref<CanvasHandle>;
  /** İmlecin dünya koordinatı. React'i her fare olayında çizdirmemek için doğrudan çağrılır. */
  onCursor(p: { x: number; y: number } | null): void;
  onRenderer(kind: string): void;
  /** Sol tık (sürüklemeden). */
  onClick(p: { x: number; y: number }): void;
  /** Sağ tık. */
  onFinish(): void;
}

export function Canvas({ drawing, overlay, visible, ref, onCursor, onRenderer, onClick, onFinish }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const textCanvas = useRef<HTMLCanvasElement>(null);
  const overlayTexts = useRef<HTMLCanvasElement>(null);
  const sketchCanvas = useRef<HTMLCanvasElement>(null);
  const press = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const [failed, setFailed] = useState(false);
  // çizim durumu React dışında: kaydırma/yakınlaştırma yeniden render etmez
  const s = useRef({ view: { x: 0, y: 0, scale: 1, width: 1, height: 1 } as View, frame: 0, renderer: null as Renderer | null, texts: null as TextPainter | null, overlayTexts: null as TextPainter | null, drawing, overlay, visible, sketch: { shapes: [], marks: [] } as Sketch });
  s.current.visible = visible;

  const redraw = () => {
    const c = s.current;
    c.frame ||= requestAnimationFrame(() => {
      c.frame = 0;
      c.renderer?.draw(c.view, c.visible);
      c.texts?.draw(c.view, c.visible);
      c.overlayTexts?.draw(c.view, null);
      drawSketch(sketchCanvas.current!, c.view, c.sketch);
    });
  };
  const zoomAll = () => {
    const c = s.current;
    // ölçü doğrudan alınır: katman paneli yeni açıldıysa ResizeObserver henüz haber vermemiştir
    const { width, height } = host.current!.getBoundingClientRect();
    if (c.drawing?.view) c.view = fit({ ...c.view, width: Math.max(1, width), height: Math.max(1, height) }, c.drawing.view);
    redraw();
  };
  useImperativeHandle(ref, () => ({
    zoomAll,
    sketch(sketch) {
      s.current.sketch = sketch;
      redraw();
    },
    pixel: () => 1 / s.current.view.scale,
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
      r?.overlay(c.overlay);
      redraw();
    };
    void start();
    // ekran kartı süreci çökerse yazı tuvali de silinir (donuk beyaz); tarayıcı geri verene kadar gizlenir
    const texts = [textCanvas.current!, overlayTexts.current!, sketchCanvas.current!];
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
    zoomAll();
  }, [drawing]);

  useEffect(() => {
    s.current.overlay = overlay;
    s.current.renderer?.overlay(overlay);
    s.current.overlayTexts?.load(overlay);
    redraw();
  }, [overlay]);

  useEffect(redraw, [visible]);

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
        // tıklamanın el titremesi çizimi kaydırmaz
        if (e.currentTarget.hasPointerCapture(e.pointerId) && (!p || p.moved)) {
          c.view = pan(c.view, e.movementX, e.movementY);
          redraw();
        }
        const r = e.currentTarget.getBoundingClientRect();
        onCursor(c.drawing ? toWorld(c.view, e.clientX - r.left, e.clientY - r.top) : null);
      }}
      onPointerUp={(e) => {
        const p = press.current;
        press.current = null;
        if (!p || p.moved || e.button !== 0 || !s.current.drawing) return;
        const r = e.currentTarget.getBoundingClientRect();
        onClick(toWorld(s.current.view, e.clientX - r.left, e.clientY - r.top));
      }}
      onPointerCancel={() => void (press.current = null)}
      onContextMenu={(e) => {
        e.preventDefault();
        onFinish();
      }}
      onPointerLeave={() => onCursor(null)}
    >
      <canvas ref={textCanvas} className="texts" />
      <canvas ref={overlayTexts} className="texts" />
      <canvas ref={sketchCanvas} className="texts" />
      {failed && <p className="notice">{t("error_renderer")}</p>}
    </div>
  );
}

function drawSketch(canvas: HTMLCanvasElement, v: View, s: Sketch) {
  const ctx = canvas.getContext("2d")!;
  resize(canvas, v);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, v.width, v.height);
  const at = ([x, y]: readonly [number, number]) => [v.width / 2 + (x - v.x) * v.scale, v.height / 2 - (y - v.y) * v.scale] as const;
  for (const { points, color, closed, width = 2 } of s.shapes) {
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.beginPath();
    points.forEach((p) => ctx.lineTo(...at(p)));
    if (closed) ctx.closePath();
    ctx.stroke();
  }
  ctx.lineWidth = 2;
  for (const m of s.marks) {
    ctx.strokeStyle = m.color;
    ctx.beginPath();
    ctx.arc(...at(m.at), 6, 0, 2 * Math.PI);
    ctx.stroke();
  }
}
