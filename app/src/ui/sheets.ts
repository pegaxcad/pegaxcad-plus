/** Paftaların arayüzdeki hesabı: kâğıt, çerçevenin içi, pencerenin yeri. */
import { t } from "../i18n";
import type { P2, Paper, PlotSettings, Sheet, SheetPort, SheetSetup } from "./api";

export const PAPERS: readonly Paper[] = ["A0", "A1", "A2", "A3", "A4"];
/** Kısa ve uzun kenar, mm. */
const SIZES: Record<Paper, P2> = { A0: [841, 1189], A1: [594, 841], A2: [420, 594], A3: [297, 420], A4: [210, 297] };
export const SCALES = [100, 200, 250, 500, 1000, 2000, 5000, 10000, 25000, 50000];
/** `pegax_plot::layout::Setup::default` */
export const SETUP: SheetSetup = { name: "", paper: "A3", landscape: true, tone: "color", lineWidth: 0.13, pens: [], frame: true };
export const PORT: SheetPort = { name: "", frame: [], view: { kind: "plan" }, center: [0, 0], scale: 1000, rot: 0, locked: false, hidden: [], grid: true, border: true, pointLabels: false, terrain: true };

export const sizeOf = (s: Pick<SheetSetup, "paper" | "landscape">): P2 => (s.landscape ? [SIZES[s.paper][1], SIZES[s.paper][0]] : SIZES[s.paper]);
/** `pegax_plot::sheet::room`: çerçevenin içi, antetin üstü; antetsiz paftada kâğıdın kenar payı. */
export const roomOf = (s: SheetSetup): [number, number, number, number] => {
  const [w, h] = sizeOf(s);
  return s.frame ? [20, 32, w - 8, h - 8] : [8, 8, w - 8, h - 8];
};
export const rectOf = ([x0, y0, x1, y1]: readonly number[]): P2[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
export const boxOf = (frame: readonly P2[]): [number, number, number, number] => [Math.min(...frame.map((p) => p[0])), Math.min(...frame.map((p) => p[1])), Math.max(...frame.map((p) => p[0])), Math.max(...frame.map((p) => p[1]))];
export const isRect = (f: readonly P2[]) => f.length === 4 && f[0][1] === f[1][1] && f[1][0] === f[2][0] && f[2][1] === f[3][1] && f[3][0] === f[0][0];
/** Kâğıttaki ilerlemenin dünyadaki karşılığı. */
export const turned = (p: SheetPort, dx: number, dy: number): P2 => {
  const [c, s, k] = [Math.cos((p.rot * Math.PI) / 180), Math.sin((p.rot * Math.PI) / 180), p.scale / 1000];
  return [(dx * c - dy * s) * k, (dx * s + dy * c) * k];
};
/** Çerçevesi değişen pencere; gösterdiği yer kâğıtta kıpırdamaz. */
export const reshape = (p: SheetPort, frame: P2[]): SheetPort => {
  const [a, b] = [boxOf(p.frame), boxOf(frame)];
  const d = turned(p, (b[0] + b[2] - a[0] - a[2]) / 2, (b[1] + b[3] - a[1] - a[3]) / 2);
  return { ...p, frame, center: [p.center[0] + d[0], p.center[1] + d[1]] };
};
/** Kutunun (dünya, m) çerçeveye sığdığı en büyük yuvarlak ölçek. */
export const fitScale = (box: readonly number[], frame: readonly P2[]) => {
  const f = boxOf(frame);
  const need = Math.max((box[2] - box[0]) / (f[2] - f[0]), (box[3] - box[1]) / (f[3] - f[1])) * 1000;
  return SCALES.find((s) => s >= need * (1 - 1e-9)) ?? Math.ceil(need / 1e4) * 1e4;
};
/** Antete yazılan ölçek (`Layout::scale`). */
export const scaleOf = (s: Sheet) => {
  const area = (p: SheetPort) => {
    const b = boxOf(p.frame);
    return (b[2] - b[0]) * (b[3] - b[1]);
  };
  return s.ports.filter((p) => p.view.kind === "plan").reduce<SheetPort | null>((a, b) => (a && area(a) >= area(b) ? a : b), null)?.scale ?? null;
};
export const numberOf = (list: readonly Sheet[], i: number) => list[i].number?.trim() || String(i + 1);
export const nameOf = (list: readonly Sheet[], i: number) => list[i].name.trim() || t("sheetNo", numberOf(list, i));
/** "1-3, 7" → sıra numaraları; anlaşılmayan yazıda null. */
export function parseRange(text: string, count: number): number[] | null {
  const out = new Set<number>();
  for (const part of text.split(/[,;]/).map((s) => s.trim()).filter(Boolean)) {
    const m = /^(\d+)(?:\s*[-–]\s*(\d+))?$/.exec(part);
    const [a, b] = m ? [Number(m[1]), Number(m[2] ?? m[1])] : [0, 0];
    if (a < 1 || b < a || b > count) return null;
    for (let i = a; i <= b; i++) out.add(i - 1);
  }
  return [...out].sort((a, b) => a - b);
}
/** Antet; eski projede alanı olmayan ayar varsayılanındadır. */
export const TITLES = ["project", "title", "owner", "drawn", "checked", "approved"] as const satisfies readonly (keyof PlotSettings)[];
