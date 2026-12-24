import type { View } from "../drawing/view";
import { monoFont, theme, uiFont } from "../ui/theme";
import { resize } from "./renderer";

/** Koordinat karelerinin ekrandaki en küçük aralığı, CSS pikseli. */
const CROSS_GAP = 110;
/** Izgara noktalarının en küçük aralığı. */
const GRID_GAP = 14;
const ARM = 5;

/** `min`'den küçük olmayan 1, 2, 5 × 10ⁿ. */
export function niceStep(min: number): number {
  const p = 10 ** Math.floor(Math.log10(min));
  return [1, 2, 5, 10].map((k) => k * p).find((s) => s >= min * (1 - 1e-9))!;
}
/** Izgara kipinin aralığı, m: ekrana göre. */
export const gridStep = (pixel: number) => niceStep(GRID_GAP * pixel);

const digits = (step: number) => Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
/** Koordinat yazısı: basamaklar boşlukla ayrılır. */
const coordinate = (v: number, step: number) => {
  const [whole, rest] = v.toFixed(digits(step)).split(".");
  return whole.replace(/\B(?=(\d{3})+(?!\d))/g, " ") + (rest ? `.${rest}` : "");
};

/** Çizimin üstündeki sabit işaretler: koordinat kareleri, ızgara, kuzey oku, ölçek çubuğu. */
export function drawDecor(canvas: HTMLCanvasElement, v: View, grid: boolean, north: string) {
  const ctx = canvas.getContext("2d")!;
  resize(canvas, v);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, v.width, v.height);
  const sx = (x: number) => v.width / 2 + (x - v.x) * v.scale;
  const sy = (y: number) => v.height / 2 - (y - v.y) * v.scale;
  const [x0, x1] = [v.x - v.width / 2 / v.scale, v.x + v.width / 2 / v.scale];
  const [y0, y1] = [v.y - v.height / 2 / v.scale, v.y + v.height / 2 / v.scale];
  // sıra numarasıyla gezilir: büyük koordinatta toplama hatası birikmez
  const each = (a: number, b: number, step: number, f: (v: number) => void) => {
    for (let i = Math.ceil(a / step); i * step <= b; i++) f(i * step);
  };

  if (grid) {
    const step = gridStep(1 / v.scale);
    ctx.fillStyle = theme("cross");
    each(x0, x1, step, (x) => each(y0, y1, step, (y) => ctx.fillRect(Math.round(sx(x)) - 0.5, Math.round(sy(y)) - 0.5, 1, 1)));
  }

  const step = niceStep(CROSS_GAP / v.scale);
  ctx.strokeStyle = theme("cross");
  ctx.lineWidth = 1;
  ctx.beginPath();
  each(x0, x1, step, (x) =>
    each(y0, y1, step, (y) => {
      const [a, b] = [Math.round(sx(x)) + 0.5, Math.round(sy(y)) + 0.5];
      ctx.moveTo(a - ARM, b);
      ctx.lineTo(a + ARM, b);
      ctx.moveTo(a, b - ARM);
      ctx.lineTo(a, b + ARM);
    }),
  );
  ctx.stroke();
  // doğu değerleri en üst sırada, kuzey değerleri en sağ sütunda; ikisi köşede çakışmaz
  ctx.fillStyle = theme("faint");
  ctx.font = monoFont(10);
  let top = NaN;
  each(y0, y1, step, (y) => sy(y) > 16 && (top = y));
  let right = NaN;
  each(x0, x1, step, (x) => v.width - sx(x) > 90 && (right = x));
  each(x0, x1, step, (x) => ctx.fillText(coordinate(x, step), sx(x) + 4, sy(top) - 6));
  each(y0, y1, step, (y) => y !== top && ctx.fillText(coordinate(y, step), sx(right) + 4, sy(y) - 6));

  // ölçek çubuğu, sağ alt
  const bar = niceStep(70 / v.scale);
  const w = bar * v.scale;
  const [bx, by] = [v.width - w - 150, v.height - 40];
  ctx.strokeStyle = ctx.fillStyle = theme("text-menu");
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(bx, by);
  ctx.lineTo(bx, by + 6);
  ctx.lineTo(bx + w, by + 6);
  ctx.lineTo(bx + w, by);
  ctx.moveTo(bx + w / 2, by + 2);
  ctx.lineTo(bx + w / 2, by + 6);
  ctx.stroke();
  ctx.font = monoFont(11);
  ctx.fillText("0", bx - 3, by + 21);
  const label = bar >= 1000 ? `${bar / 1000} km` : bar >= 0.01 ? `${bar} m` : `${bar * 1000} mm`;
  ctx.textAlign = "center";
  ctx.fillText(label, bx + w, by + 21);

  // kuzey oku, sağ üst
  const [nx, ny] = [v.width - 40, 52];
  ctx.beginPath();
  for (const [x, y] of [[0, -22], [10, 12], [0, 5], [-10, 12]]) ctx.lineTo(nx + x, ny + y);
  ctx.fill();
  ctx.font = uiFont(12, 600);
  ctx.fillText(north, nx, ny + 29);
  ctx.textAlign = "start";
}
