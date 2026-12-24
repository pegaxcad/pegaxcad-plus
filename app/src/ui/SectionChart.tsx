import { useEffect, useMemo, useRef, useState } from "react";
import { formatNumber, formatPlain, t } from "../i18n";
import type { Section } from "./api";

const HEIGHT = 170;
const LEFT = 58;
const RIGHT = 10;
const TOP = 8;
const BOTTOM = 20;

/** 1, 2, 5 × 10ⁿ adımlı eksen değerleri. */
function ticks(lo: number, hi: number, count: number): { step: number; values: number[] } {
  const raw = (hi - lo) / Math.max(1, count);
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((k) => k * p).find((s) => s >= raw) ?? raw;
  const values: number[] = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) values.push(k * step + 0); // + 0: "−0" yazılmasın
  return { step, values };
}
const digits = (step: number) => Math.max(0, -Math.floor(Math.log10(step) + 1e-9));

interface Props {
  title: string;
  section: Section;
  /** seçili en kesit yeri */
  station?: number | null;
  onPick?(d: number): void;
  /** İmlecin hat üzerindeki uzaklığı; planda gösterilir. */
  onHover(d: number | null): void;
}

export function SectionChart({ title, section, station, onPick, onHover }: Props) {
  const svg = useRef<SVGSVGElement>(null);
  const [width, setWidth] = useState(600);
  const [hover, setHover] = useState<number | null>(null);
  const { d, z, reference, breaks } = section;

  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const o = new ResizeObserver(([e]) => setWidth(Math.max(120, e.contentRect.width)));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  const frame = useMemo(() => {
    let [lo, hi] = [Infinity, -Infinity];
    for (const v of [z, reference]) for (const h of v) if (h === h) [lo, hi] = [Math.min(lo, h), Math.max(hi, h)];
    const seen = lo <= hi;
    // düz hatta da okunur bir aralık kalır
    const pad = Math.max((hi - lo) * 0.06, 0.05);
    const [z0, z1] = seen ? [lo - pad, hi + pad] : [0, 1];
    const [d0, d1] = [d[0], d[d.length - 1]];
    const kx = (width - LEFT - RIGHT) / (d1 - d0);
    const kz = (HEIGHT - TOP - BOTTOM) / (z1 - z0);
    const x = (v: number) => LEFT + (v - d0) * kx;
    const y = (v: number) => TOP + (z1 - v) * kz;
    const line = (v: Float64Array) => {
      let out = "";
      let pen = "M";
      for (let i = 0; i < v.length; i++) {
        if (v[i] !== v[i]) pen = "M";
        else {
          out += `${pen}${x(d[i]).toFixed(1)} ${y(v[i]).toFixed(1)}`;
          pen = "L";
        }
      }
      return out;
    };
    return { seen, x, y, kx, kz, d0, d1, ground: line(z), design: line(reference), xs: ticks(d0, d1, width / 90), ys: ticks(z0, z1, 4) };
  }, [section, width]);

  const at = (e: React.PointerEvent) => {
    const px = e.clientX - svg.current!.getBoundingClientRect().left;
    return Math.min(frame.d1, Math.max(frame.d0, frame.d0 + (px - LEFT) / frame.kx));
  };
  /** Uzaklığa en yakın örnek. */
  const nearest = (v: number) => {
    let [lo, hi] = [0, d.length - 1];
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (d[mid] <= v) lo = mid;
      else hi = mid;
    }
    return v - d[lo] < d[hi] - v ? lo : hi;
  };
  const move = (v: number | null) => {
    setHover(v);
    onHover(v);
  };
  const i = hover === null ? -1 : nearest(hover);
  const value = (v: Float64Array) => (i >= 0 && v[i] === v[i] ? ` ${formatNumber(v[i], 3)}` : "");
  const copy = () => {
    const cell = (v: number) => (v === v ? formatPlain(v, 3) : "");
    const head = [t("terrainDistance"), t("terrainGround"), ...(reference.length ? [t("terrainDesign")] : [])];
    const rows = Array.from(d, (v, k) => [v, z[k], ...(reference.length ? [reference[k]] : [])].map(cell));
    void navigator.clipboard.writeText([head, ...rows].map((r) => r.join("\t")).join("\n"));
  };

  return (
    <section className="section" aria-label={title}>
      <header>
        <strong>{title}</strong>
        {frame.seen && <span>{t("terrainExaggeration", formatNumber(frame.kz / frame.kx, frame.kz / frame.kx < 10 ? 1 : 0))}</span>}
        <button onClick={copy} title={t("terrainCopyTitle")}>{t("terrainCopy")}</button>
      </header>
      <header>
        <span className="key" style={{ "--key": "var(--ground)" } as React.CSSProperties}>{t("terrainGround")}{value(z)}</span>
        {reference.length > 0 && <span className="key" style={{ "--key": "var(--design)" } as React.CSSProperties}>{t("terrainDesign")}{value(reference)}</span>}
        {i >= 0 && <span>{formatNumber(d[i], 2)} m</span>}
      </header>
      <svg
        ref={svg}
        role="img"
        aria-label={title}
        style={{ cursor: onPick ? "pointer" : "crosshair" }}
        onPointerMove={(e) => move(at(e))}
        onPointerLeave={() => move(null)}
        onClick={(e) => onPick?.(at(e as unknown as React.PointerEvent))}
      >
        {frame.ys.values.map((v) => (
          <g key={v}>
            <line className="grid" x1={LEFT} x2={width - RIGHT} y1={frame.y(v)} y2={frame.y(v)} />
            <text x={LEFT - 6} y={frame.y(v) + 4} textAnchor="end">{frame.seen ? formatNumber(v, digits(frame.ys.step)) : ""}</text>
          </g>
        ))}
        {frame.xs.values.map((v) => (
          <text key={v} x={frame.x(v)} y={HEIGHT - 5} textAnchor={frame.x(v) > width - 30 ? "end" : "middle"}>{formatNumber(v, digits(frame.xs.step))}</text>
        ))}
        {Array.from(breaks.subarray(1, -1), (v, k) => <line key={k} className="break" x1={frame.x(v)} x2={frame.x(v)} y1={TOP} y2={HEIGHT - BOTTOM} />)}
        {station != null && <line className="station" x1={frame.x(station)} x2={frame.x(station)} y1={TOP} y2={HEIGHT - BOTTOM} />}
        <path d={frame.design} stroke="var(--design)" />
        <path d={frame.ground} stroke="var(--ground)" />
        {i >= 0 && <line className="hair" x1={frame.x(d[i])} x2={frame.x(d[i])} y1={TOP} y2={HEIGHT - BOTTOM} />}
        {!frame.seen && <text x={width / 2} y={HEIGHT / 2} textAnchor="middle">{t("terrainOutside")}</text>}
      </svg>
    </section>
  );
}
