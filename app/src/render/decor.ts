import { projector, reach, type View } from "../drawing/view";
import { monoFont, theme, uiFont } from "../ui/theme";
import type { Paint } from "./plan";
import { resize } from "./renderer";

/** Koordinat karelerinin ekrandaki en küçük aralığı, CSS pikseli. */
const CROSS_GAP = 110;
/** Izgara çizgilerinin en küçük aralığı: 1 m bundan sıksa 10 m, o da sıksa 100 m… */
const GRID_GAP = 8;
const ARM = 5;

/** `min`'den küçük olmayan 1, 2, 5 × 10ⁿ. */
export function niceStep(min: number): number {
  const p = 10 ** Math.floor(Math.log10(min));
  return [1, 2, 5, 10].map((k) => k * p).find((s) => s >= min * (1 - 1e-9))!;
}
/** Izgara kipinin aralığı, m: 1, 10, 100… */
export const gridStep = (pixel: number) => 10 ** Math.max(0, Math.ceil(Math.log10(GRID_GAP * pixel) - 1e-9));

const digits = (step: number) => Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
/** Koordinat yazısı: basamaklar boşlukla ayrılır. */
const coordinate = (v: number, step: number) => {
  const [whole, rest] = v.toFixed(digits(step)).split(".");
  return whole.replace(/\B(?=(\d{3})+(?!\d))/g, " ") + (rest ? `.${rest}` : "");
};
// sıra numarasıyla gezilir: büyük koordinatta toplama hatası birikmez
const each = (a: number, b: number, step: number, f: (v: number) => void) => {
  for (let i = Math.ceil(a / step); i * step <= b; i++) f(i * step);
};

/** Izgara çizgileri; çizimin altındadır. `ctx` CSS pikselindedir, görünüm 0,0'da. */
export function drawGrid(ctx: CanvasRenderingContext2D, v: View) {
  const at = projector(v);
  const [hw, hh] = reach(v);
  const [x0, x1, y0, y1] = [v.x - hw, v.x + hw, v.y - hh, v.y + hh];
  const step = gridStep(1 / v.scale);
  const sharp = v.turn ? (p: number) => p : (p: number) => Math.round(p) + 0.5;
  ctx.strokeStyle = theme("grid");
  ctx.lineWidth = 1;
  ctx.beginPath();
  const line = (a: readonly [number, number], b: readonly [number, number]) => {
    ctx.moveTo(sharp(a[0]), sharp(a[1]));
    ctx.lineTo(sharp(b[0]), sharp(b[1]));
  };
  each(x0, x1, step, (x) => line(at(x, y0), at(x, y1)));
  each(y0, y1, step, (y) => line(at(x0, y), at(x1, y)));
  ctx.stroke();
}

/** Pencerelerdeki sabit işaretler: koordinat kareleri, kuzey oku, ölçek çubuğu. `north`: harfi ve grid kuzeyinden dönüklüğü (radyan). */
export function drawDecor(canvas: HTMLCanvasElement, p: Paint, north: { letter: string; turn: number }) {
  const ctx = canvas.getContext("2d")!;
  resize(canvas, p);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, p.width, p.height);
  const said = p.panes.map(({ view: v }) => {
    ctx.save();
    ctx.beginPath();
    ctx.rect(v.left, v.top, v.width, v.height);
    ctx.clip();
    ctx.translate(v.left, v.top);
    const r = drawPane(ctx, { ...v, left: 0, top: 0 }, north);
    ctx.restore();
    return { ...r, view: [v.x, v.y, v.scale, v.turn, v.left, v.top, v.width, v.height] };
  });
  // sınama ve ekran okuyucu için: kuzeyin ekrandaki doğrultusu (derece, yukarıdan saat yönünde), çubuğun boyu (m, piksel), görünüm
  canvas.dataset.marks = JSON.stringify(said);
}

function drawPane(ctx: CanvasRenderingContext2D, v: View, north: { letter: string; turn: number }) {
  const at = projector(v);
  const [hw, hh] = reach(v);
  const [x0, x1, y0, y1] = [v.x - hw, v.x + hw, v.y - hh, v.y + hh];
  const [c, s] = [Math.cos(v.turn), Math.sin(v.turn)];

  const step = niceStep(CROSS_GAP / v.scale);
  ctx.strokeStyle = theme("cross");
  ctx.lineWidth = 1;
  ctx.beginPath();
  // doğu değerleri her düşeyin en üst karesinde, kuzey değerleri her yatayın en sağ karesinde
  const [tops, rights] = [new Map<number, readonly [number, number]>(), new Map<number, readonly [number, number]>()];
  each(x0, x1, step, (x) =>
    each(y0, y1, step, (y) => {
      const q = at(x, y);
      if (q[0] < -ARM || q[1] < -ARM || q[0] > v.width + ARM || q[1] > v.height + ARM) return;
      const [a, b] = v.turn ? q : [Math.round(q[0]) + 0.5, Math.round(q[1]) + 0.5];
      ctx.moveTo(a - ARM * c, b - ARM * s);
      ctx.lineTo(a + ARM * c, b + ARM * s);
      ctx.moveTo(a - ARM * s, b + ARM * c);
      ctx.lineTo(a + ARM * s, b - ARM * c);
      if (q[1] > 16 && q[1] < (tops.get(x)?.[1] ?? Infinity)) tops.set(x, q);
      if (v.width - q[0] > 90 && q[0] > (rights.get(y)?.[0] ?? -Infinity)) rights.set(y, q);
    }),
  );
  ctx.stroke();
  ctx.fillStyle = theme("cross-text");
  ctx.font = monoFont(10);
  // ikisi aynı karede çakışmaz
  const used = new Set([...tops.values()].map(String));
  // kuzey okunun altına yazı girmez
  const [nx, ny] = [v.width - 36, 46];
  for (const [x, q] of tops) if (q[0] < nx - 95 || q[1] > ny + 30) ctx.fillText(coordinate(x, step), q[0] + 4, q[1] - 6);
  for (const [y, q] of rights) if (!used.has(String(q))) ctx.fillText(coordinate(y, step), q[0] + 4, q[1] - 6);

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

  // kuzey oku, sağ üst: ekranda yukarıdan saat yönünde `turn` − kuzeyin farkı
  const up = v.turn - north.turn;
  ctx.save();
  ctx.translate(nx, ny);
  ctx.beginPath();
  ctx.arc(0, 0, 19, 0, 2 * Math.PI);
  ctx.fillStyle = theme("head");
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = theme("hover-line");
  ctx.stroke();
  ctx.rotate(up);
  ctx.beginPath();
  for (const [x, y] of [[0, -10], [6, 9], [0, 5], [-6, 9]]) ctx.lineTo(x, y);
  ctx.fillStyle = theme("text");
  ctx.fill();
  ctx.font = uiFont(12, 600);
  ctx.translate(0, -29);
  ctx.rotate(-up);
  ctx.fillText(north.letter, 0, 4);
  ctx.restore();
  ctx.textAlign = "start";
  return { north: (up * 180) / Math.PI, bar, px: w };
}
