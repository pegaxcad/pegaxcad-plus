/** Hesap ekranlarının kesiti: zemin, tasarım, aradaki kazı ve dolgu. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { formatPlain } from "../i18n";
import { niceStep } from "../render/decor";
import type { Gapped, Row } from "./api";

/** Boşluklu iki çizgi, ortak uzaklıklarda. */
export function merge(ground: Gapped, design: Gapped): Row[] {
  const at = (l: Gapped, x: number, after: boolean) => {
    for (let i = 1; i < l.length; i++) {
      const [a, b] = [l[i - 1], l[i]];
      if (after ? x >= a[0] && x < b[0] : x > a[0] && x <= b[0]) return a[1] === null || b[1] === null ? NaN : a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]);
    }
    return NaN;
  };
  const xs = [...new Set([...ground, ...design].map((p) => p[0]))].sort((a, b) => a - b);
  return xs.flatMap((x) => [false, true].map((after): Row => [x, at(ground, x, after), at(design, x, after)])).filter((r, i, all) => !i || r.some((v, k) => !Object.is(v, all[i - 1][k])));
}
/** Kazı (1) ya da dolgu (−1) alanlarının köşeleri; işaret değiştiği yerde bölünür. */
export function areas(rows: readonly Row[], sign: number): [number, number][][] {
  const out: [number, number][][] = [];
  for (let i = 1; i < rows.length; i++) {
    let [a, b] = [rows[i - 1], rows[i]];
    const [p, q] = [(a[1] - a[2]) * sign, (b[1] - b[2]) * sign];
    if (Number.isNaN(p + q) || (p <= 0 && q <= 0) || a[0] === b[0]) continue;
    const f = p / (p - q);
    const cross: Row = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[1] + (b[1] - a[1]) * f];
    if (p < 0) a = cross;
    if (q < 0) b = cross;
    out.push([[a[0], a[1]], [b[0], b[1]], [b[0], b[2]], [a[0], a[2]]]);
  }
  return out;
}

/** Raporda kesitin düşey abartması: boyunun dörtte biri kadar yüksek, yuvarlak değer. */
export function stretchOf(rows: readonly Row[]): number {
  const z = rows.flatMap((r) => [r[1], r[2]]).filter((v) => !Number.isNaN(v));
  const k = (0.25 * (rows.at(-1)![0] - rows[0][0])) / Math.max(Math.max(...z) - Math.min(...z), 0.01);
  return [50, 20, 10, 5, 2].find((v) => v <= k) ?? 1;
}

export function CutChart({ label, head, rows, height, equal, ends, marks = [], designColor = "design", groundDash, walls, note, labels }: {
  label: string;
  head: (stretch: number) => ReactNode;
  rows: readonly Row[];
  height: number;
  /** yatay ve düşey ölçek eşit */
  equal?: boolean;
  /** altta yazılan uçlar ve boy */
  ends?: [string, string, string];
  /** düşey kesikli çizgiler (parsel sınırı), uzaklık olarak */
  marks?: number[];
  designColor?: "design" | "pit" | "level";
  groundDash?: boolean;
  walls?: [number, number, number][];
  note?: string;
  labels?: { at: [number, number]; text: string }[];
}) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(800);
  useEffect(() => {
    const watch = new ResizeObserver(([e]) => setWidth(e.contentRect.width));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  const known = rows.flatMap((r) => [r[1], r[2]]).filter((v) => !Number.isNaN(v));
  const [low, high] = [Math.min(...known), Math.max(...known)];
  const [d0, d1] = [rows[0]?.[0] ?? 0, rows.at(-1)?.[0] ?? 1];
  const [left, right, top, bottom] = [48, 24, 12, ends ? 26 : 12];
  const kx = (width - left - right) / Math.max(d1 - d0, 1e-6);
  const span = Math.max(high - low, 0.5);
  const tall = height - top - bottom;
  // eşit ölçek sığmıyorsa yatay da küçülür
  const k = equal ? Math.min(kx, tall / (span * 1.15)) : kx;
  const ky = equal ? k : tall / (span * 1.3);
  const mid = (low + high) / 2;
  const x0 = left + (width - left - right - k * (d1 - d0)) / 2;
  const x = (d: number) => (x0 + (d - d0) * k).toFixed(1);
  const y = (z: number) => (top + tall / 2 - (z - mid) * ky).toFixed(1);
  const path = (i: 1 | 2) => rows.map((r, n) => (Number.isNaN(r[i]) ? "" : `${n && !Number.isNaN(rows[n - 1][i]) ? "L" : "M"}${x(r[0])} ${y(r[i])}`)).join("");
  const fill = (sign: number) => areas(rows, sign).map((a) => `M${a.map((p) => `${x(p[0])} ${y(p[1])}`).join("L")}Z`).join("");
  const step = niceStep(24 / ky);
  const [first, last] = [Math.ceil((mid - tall / 2 / ky) / step), Math.floor((mid + tall / 2 / ky) / step)];
  const levels = Number.isFinite(mid) ? Array.from({ length: Math.min(50, Math.max(0, last - first + 1)) }, (_, i) => (first + i) * step) : [];
  return (
    <section className="cutchart" aria-label={label}>
      <div className="charthead">{head(ky / k)}</div>
      <div ref={box}>
        <svg width={width} height={height} role="img" aria-label={label}>
          {levels.map((z) => (
            <g key={z}>
              <path className="gridline" d={`M${left - 8} ${y(z)}H${width - right}`} />
              <text x={left - 12} y={y(z)} dy="3.5" textAnchor="end">{formatPlain(z, step < 1 ? (step < 0.1 ? 2 : step === 0.25 ? 2 : 1) : 0)}</text>
            </g>
          ))}
          {marks.filter((d) => d >= d0 && d <= d1).map((d) => <path key={d} className="limit" d={`M${x(d)} 6V${height - bottom}`} />)}
          <path className="cutfill" d={fill(1)} />
          <path className="fillfill" d={fill(-1)} />
          <path className={groundDash ? "groundline dashed" : "groundline"} d={path(1)} />
          <path className={`designline ${designColor}`} d={path(2)} />
          {walls?.map(([d, a, b], i) => <path key={i} className="wallline" d={`M${x(d)} ${y(a)}V${y(b)}`} />)}
          {labels?.map((l, i) => <text key={i} className="mark" x={x(l.at[0])} y={y(l.at[1])} dy="-5" textAnchor="end">{l.text}</text>)}
          {ends && <><text x={x(d0)} y={height - 6}>{ends[0]}</text><text x={(Number(x(d0)) + Number(x(d1))) / 2} y={height - 6} textAnchor="middle">{ends[1]}</text><text x={x(d1)} y={height - 6} textAnchor="end">{ends[2]}</text></>}
          {note && <text x={width - right} y={18} textAnchor="end">{note}</text>}
        </svg>
      </div>
    </section>
  );
}
