import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";
import { fit, pan, toWorld, zoomAt, type View } from "../drawing/view";
import type { Drawing } from "../drawing/wire";
import { t } from "../i18n";
import { createRenderer, type Renderer } from "../render/renderer";
import { TextPainter } from "../render/texts";

export interface CanvasHandle { zoomAll(): void }

interface Props {
  drawing: Drawing | null;
  visible: readonly boolean[];
  ref: Ref<CanvasHandle>;
  /** İmlecin dünya koordinatı. React'i her fare olayında çizdirmemek için doğrudan çağrılır. */
  onCursor(p: { x: number; y: number } | null): void;
  onRenderer(kind: string): void;
}

export function Canvas({ drawing, visible, ref, onCursor, onRenderer }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const textCanvas = useRef<HTMLCanvasElement>(null);
  const [failed, setFailed] = useState(false);
  // çizim durumu React dışında: kaydırma/yakınlaştırma yeniden render etmez
  const s = useRef({ view: { x: 0, y: 0, scale: 1, width: 1, height: 1 } as View, frame: 0, renderer: null as Renderer | null, texts: null as TextPainter | null, drawing, visible });
  s.current.visible = visible;

  const redraw = () => {
    const c = s.current;
    c.frame ||= requestAnimationFrame(() => {
      c.frame = 0;
      c.renderer?.draw(c.view, c.visible);
      c.texts?.draw(c.view, c.visible);
    });
  };
  const zoomAll = () => {
    const c = s.current;
    // ölçü doğrudan alınır: katman paneli yeni açıldıysa ResizeObserver henüz haber vermemiştir
    const { width, height } = host.current!.getBoundingClientRect();
    if (c.drawing?.view) c.view = fit({ ...c.view, width: Math.max(1, width), height: Math.max(1, height) }, c.drawing.view);
    redraw();
  };
  useImperativeHandle(ref, () => ({ zoomAll }));

  useEffect(() => {
    const c = s.current;
    let live = true;
    c.texts = new TextPainter(textCanvas.current!);
    const start = async (lost?: Renderer["kind"]) => {
      c.renderer?.destroy();
      c.renderer = null;
      const r = await createRenderer(host.current!, (kind) => live && void start(kind), lost);
      if (!live) return r?.destroy();
      c.renderer = r;
      setFailed(!r);
      onRenderer(r?.kind ?? "");
      r?.load(c.drawing);
      redraw();
    };
    void start();
    const size = new ResizeObserver(([e]) => {
      c.view = { ...c.view, width: Math.max(1, e.contentRect.width), height: Math.max(1, e.contentRect.height) };
      redraw();
    });
    size.observe(host.current!);
    return () => {
      live = false;
      size.disconnect();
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
        if (e.button === 1) {
          if (e.timeStamp - lastMiddle.current < 400) zoomAll();
          lastMiddle.current = e.timeStamp;
        }
      }}
      onPointerMove={(e) => {
        const c = s.current;
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          c.view = pan(c.view, e.movementX, e.movementY);
          redraw();
        }
        const r = e.currentTarget.getBoundingClientRect();
        onCursor(c.drawing ? toWorld(c.view, e.clientX - r.left, e.clientY - r.top) : null);
      }}
      onPointerLeave={() => onCursor(null)}
    >
      <canvas ref={textCanvas} className="texts" />
      {failed && <p className="notice">{t("error_renderer")}</p>}
    </div>
  );
}
