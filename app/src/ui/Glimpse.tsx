/** Büyük çizim açılırken görünen seyrek görüntü: model alanından dağınık seçilmiş nesneler. Etkileşimi yoktur. */
import { useLayoutEffect, useRef } from "react";
import { fit, VIEW } from "../drawing/view";
import type { Drawing } from "../drawing/wire";
import { t } from "../i18n";

const inkOf = (argb: number) => `#${(argb & 0xffffff).toString(16).padStart(6, "0")}`;

export function Glimpse({ drawing: d }: { drawing: Drawing }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useLayoutEffect(() => {
    const e = ref.current!;
    const { clientWidth: width, clientHeight: height } = e;
    const k = devicePixelRatio;
    [e.width, e.height] = [width * k, height * k];
    const g = e.getContext("2d");
    if (!g || !d.view || !width) return;
    const v = fit({ ...VIEW, left: 0, top: 0, width, height }, d.view);
    const [sx, x0, y0] = [k * v.scale, k * (width / 2 - (v.x - d.origin.x) * v.scale), k * (height / 2 + (v.y - d.origin.y) * v.scale)];
    g.lineWidth = k;
    const { segments: s, points: p } = d;
    for (const b of d.buckets) {
      if (!d.layers[b.layer]?.visible) continue;
      g.strokeStyle = inkOf(b.color);
      g.beginPath();
      for (let i = 4 * b.first; i < 4 * (b.first + b.count); i += 4) {
        g.moveTo(x0 + s[i] * sx, y0 - s[i + 1] * sx);
        g.lineTo(x0 + s[i + 2] * sx, y0 - s[i + 3] * sx);
      }
      g.stroke();
    }
    for (let i = 0; 2 * i < p.length; i++) {
      const l = d.layers[d.pointLayers[i]];
      if (!l?.visible) continue;
      g.fillStyle = inkOf(l.color);
      g.fillRect(x0 + p[2 * i] * sx, y0 - p[2 * i + 1] * sx, k, k);
    }
  }, [d]);
  return <div className="glimpse" role="status"><canvas ref={ref} /><span>{t("glimpse")}</span></div>;
}
