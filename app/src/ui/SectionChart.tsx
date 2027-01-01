import { useEffect, useImperativeHandle, useMemo, useRef, useState, type ReactNode, type Ref } from "react";
import { formatNumber, formatSheet, t } from "../i18n";
import type { Section } from "./api";
import type { Stations } from "./stations";

const LEFT = 58;
const RIGHT = 10;
const TOP = 8;
const BOTTOM = 20;

/** 1, 2, 5 × 10ⁿ adımlı eksen değerleri. */
function ticks(lo: number, hi: number, count: number): { step: number; values: number[] } {
  const raw = (hi - lo) / Math.max(1, count);
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 5, 10].map((k) => k * p).find((s) => s >= raw) ?? raw;
  return { step, values: multiples(lo, hi, step) };
}
function multiples(lo: number, hi: number, step: number): number[] {
  const values: number[] = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) values.push(k * step + 0); // + 0: "−0" yazılmasın
  return values;
}
const digits = (step: number) => Math.max(0, -Math.floor(Math.log10(step) + 1e-9));

/** `x`'teki değer (doğrusal); çizginin dışında ya da boşluğunda NaN. */
export function valueAt(d: Float64Array, v: Float64Array, x: number): number {
  let [lo, hi] = [0, d.length - 1];
  if (!v.length || !(x >= d[0] && x <= d[hi])) return NaN;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (d[mid] <= x) lo = mid;
    else hi = mid;
  }
  if (x === d[lo]) return v[lo];
  if (x === d[hi]) return v[hi];
  return v[lo] + ((v[hi] - v[lo]) * (x - d[lo])) / (d[hi] - d[lo]);
}

/** İki çizginin arası: [kazı, dolgu]; kesiştikleri yerde bölünür. */
function between(d: Float64Array, z: Float64Array, rd: Float64Array, r: Float64Array, x: (v: number) => number, y: (v: number) => number): [string, string] {
  if (!r.length) return ["", ""];
  const at = [...new Set([...d, ...rd])].sort((a, b) => a - b);
  const out: [string, string] = ["", ""];
  let before: [number, number, number] | null = null;
  const put = (a: [number, number, number], b: [number, number, number]) => {
    const k = a[1] + b[1] >= a[2] + b[2] ? 0 : 1;
    out[k] += `M${x(a[0]).toFixed(1)} ${y(a[1]).toFixed(1)}L${x(b[0]).toFixed(1)} ${y(b[1]).toFixed(1)}L${x(b[0]).toFixed(1)} ${y(b[2]).toFixed(1)}L${x(a[0]).toFixed(1)} ${y(a[2]).toFixed(1)}Z`;
  };
  for (const s of at) {
    const now: [number, number, number] = [s, valueAt(d, z, s), valueAt(rd, r, s)];
    if (now[1] !== now[1] || now[2] !== now[2]) { before = null; continue; }
    if (before) {
      const [p, q] = [before[1] - before[2], now[1] - now[2]];
      if (p * q < 0) {
        const f = p / (p - q);
        const m = before[1] + (now[1] - before[1]) * f;
        const mid: [number, number, number] = [before[0] + (s - before[0]) * f, m, m];
        put(before, mid);
        put(mid, now);
      } else put(before, now);
    }
    before = now;
  }
  return out;
}

export interface ChartHandle {
  /** Planda gezen imlecin hat üzerindeki yeri; aynı karede görünsün diye React'ten geçmez. */
  mark(d: number | null): void;
}
interface Props {
  ref?: Ref<ChartHandle>;
  title: string;
  section: Section;
  /** çizgilerin adları; verilmezse zemin ve karşılaştırma */
  labels?: string[];
  /** üçüncü çizgi, kesikli */
  third?: { label: string; d: Float64Array; z: Float64Array };
  /** Kot dışında bir büyüklük: birimi yazılır, düşey ölçek yazılmaz. */
  unit?: string;
  /** başlıktaki ek düğme */
  extra?: ReactNode;
  /** Yatay eksenin yazılışı: istasyon eşitliği olan yolda değerler atlar. */
  stations?: Stations;
  /** seçili en kesit yeri */
  station?: number | null;
  onPick?(d: number): void;
  /** Sürüklenen noktalar (kırmızı çizginin some noktaları). */
  points?: { d: number; z: number }[];
  onPoint?(i: number, d: number, z: number): void;
  /** Düşey kurbun başı ve sonu: `i`. noktanın kurbunu uzatır, kısaltır. */
  ends?: { i: number; d: number; z: number }[];
  onEnd?(i: number, d: number): void;
  /** tutulan ya da imlecin altındaki noktanın değerleri */
  tell?(i: number): string;
  /** noktaya sağ tık */
  onPointMenu?(i: number, at: { x: number; y: number }): void;
  /** iki çizginin arası kazı ve dolgu rengiyle dolar */
  filled?: boolean;
  /** iki eksen aynı ölçekte: eğimler ve şevler gerçek açısında görünür */
  equal?: boolean;
  /** düşey işaret çizgileri: eksen, sınır */
  marks?: { d: number; label: string; kind: "axis" | "limit" }[];
  /** kesitin içindeki yazılar */
  notes?: { d: number; z: number; text: string; no?: number; end?: boolean }[];
  /** ikinci çizginin kural dışı yerleri */
  wrong?: readonly (readonly [number, number])[];
  /** İmlecin hat üzerindeki uzaklığı; planda gösterilir. */
  onHover(d: number | null): void;
}

export function SectionChart({ ref, title, section, labels, third, unit, extra, stations, station, onPick, points, onPoint, ends, onEnd, tell, onPointMenu, filled, equal, marks, notes, wrong, onHover }: Props) {
  const svg = useRef<SVGSVGElement>(null);
  const [[width, HEIGHT], setSize] = useState([600, 170]);
  const [hover, setHover] = useState<number | null>(null);
  /** sürüklenen nokta; ölçek sürükleme boyunca sabit kalır */
  const [drag, setDrag] = useState<{ i: number; end?: boolean; range: [number, number] } | null>(null);
  const [over, setOver] = useState<number | null>(null);
  const told = drag?.i ?? over;
  const { d, z, reference, breaks } = section;
  const rd = section.referenceD ?? d;
  const [first, second] = labels ?? [t("terrainGround"), t("terrainDesign")];

  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const o = new ResizeObserver(([e]) => setSize([Math.max(120, e.contentRect.width), Math.max(80, e.contentRect.height || 170)]));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  const shown = (v: number) => stations?.shown(v) ?? v;
  const frame = useMemo(() => {
    let [lo, hi] = [Infinity, -Infinity];
    for (const p of points ?? []) if (p.d >= d[0] && p.d <= d[d.length - 1]) [lo, hi] = [Math.min(lo, p.z), Math.max(hi, p.z)];
    for (const v of [z, reference, ...(third ? [third.z] : [])]) for (const h of v) if (h === h) [lo, hi] = [Math.min(lo, h), Math.max(hi, h)];
    const seen = lo <= hi;
    // düz hatta da okunur bir aralık kalır
    const pad = Math.max((hi - lo) * 0.06, 0.05);
    const range: [number, number] = drag?.range ?? (seen ? [lo - pad, hi + pad] : [0, 1]);
    const [z0, z1] = range;
    // zemini hiç kesmeyen kesitte yalnız tasarım çizgisi vardır
    const span = d.length ? d : rd.length ? rd : [0];
    const [d0, d1] = [span[0], Math.max(span[span.length - 1], span[0] + 1e-6)];
    let kx = (width - LEFT - RIGHT) / (d1 - d0);
    let kz = (HEIGHT - TOP - BOTTOM) / (z1 - z0);
    if (equal) kx = kz = Math.min(kx, kz);
    const left = LEFT + (width - LEFT - RIGHT - (d1 - d0) * kx) / 2;
    const top = TOP + (HEIGHT - TOP - BOTTOM - (z1 - z0) * kz) / 2;
    const x = (v: number) => left + (v - d0) * kx;
    const y = (v: number) => top + (z1 - v) * kz;
    const line = (d: Float64Array, v: Float64Array) => {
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
    // her bölümde yazılan istasyonun yuvarlak katları; üst üste binecek yazı atlanır
    const { step } = ticks(d0, d1, width / 90);
    const regions = stations?.regions ?? [{ from: d0, to: d1, shift: 0, dir: 1 }];
    const marks = regions.flatMap(({ from, to, shift, dir }) => {
      const ends = [Math.max(from, d0), Math.min(to, d1)].map((s) => dir * s + shift).sort((a, b) => a - b);
      const list = multiples(ends[0], ends[1], step).map((v) => ({ at: dir * (v - shift), v }));
      return dir > 0 ? list : list.reverse();
    });
    const xs: { at: number; v: number }[] = [];
    for (const m of marks) if (!xs.length || x(m.at) - x(xs[xs.length - 1].at) > 60) xs.push(m);
    return { seen, range, x, y, kx, kz, left, d0, d1, z1, ground: line(d, z), design: line(rd, reference), third: third ? line(third.d, third.z) : "", areas: filled ? between(d, z, rd, reference, x, y) : ["", ""], wrong: (wrong ?? []).map(([a, b]) => { const at = [a, ...rd.filter((v) => v > a && v < b), b]; return line(Float64Array.from(at), Float64Array.from(at, (v) => valueAt(rd, reference, v))); }), xs, step, ys: ticks(z0, z1, 4) };
  }, [section, third, width, HEIGHT, points, drag, stations, filled, wrong, equal]);

  const link = useRef<SVGLineElement>(null);
  const linked = useRef<number | null>(null);
  const mark = (d: number | null) => {
    linked.current = d;
    const line = link.current;
    if (!line) return;
    const on = d !== null && d >= frame.d0 && d <= frame.d1;
    line.style.display = on ? "" : "none";
    if (!on) return;
    line.dataset.at = String(d);
    for (const k of ["x1", "x2"]) line.setAttribute(k, String(frame.x(d)));
  };
  useImperativeHandle(ref, () => ({ mark }));
  useEffect(() => mark(linked.current), [frame]);
  const at = (e: React.PointerEvent) => {
    const px = e.clientX - svg.current!.getBoundingClientRect().left;
    return Math.min(frame.d1, Math.max(frame.d0, frame.d0 + (px - frame.left) / frame.kx));
  };
  const move = (v: number | null) => {
    setHover(v);
    onHover(v);
  };
  const value = (d: Float64Array, v: Float64Array) => {
    const h = hover === null ? NaN : valueAt(d, v, hover);
    return h === h ? ` ${unit ? `${formatNumber(h, 0)} ${unit}` : formatNumber(h, 3)}` : "";
  };
  const copy = () => {
    const cell = (v: number) => (v === v ? formatSheet(v, 3) : "");
    const head = [t("terrainDistance"), first, ...(reference.length ? [second] : []), ...(third ? [third.label] : [])];
    const split = section.referenceD || (third && third.d !== d);
    const at = split ? [...new Set([...d, ...rd, ...(third?.d.filter((_, i) => third.z[i] === third.z[i]) ?? [])])].sort((a, b) => a - b) : Array.from(d);
    const rows = at.map((v, k) => [v, ...(split ? [valueAt(d, z, v), ...(reference.length ? [valueAt(rd, reference, v)] : [])] : [z[k], ...(reference.length ? [reference[k]] : [])]), ...(third ? [split ? valueAt(third.d, third.z, v) : third.z[k]] : [])].map((v, i) => cell(i ? v : shown(v))));
    void navigator.clipboard.writeText([head, ...rows].map((r) => r.join("\t")).join("\n"));
  };

  return (
    <section className="section" aria-label={title}>
      <header>
        <strong>{title}</strong>
        {frame.seen && !unit && <span>{t("terrainExaggeration", formatNumber(frame.kz / frame.kx, frame.kz / frame.kx < 10 ? 1 : 0))}</span>}
        <span className="end">{extra}</span>
        <button onClick={copy} title={t("terrainCopyTitle")}>{t("terrainCopy")}</button>
      </header>
      <header>
        <span className="key" style={{ "--key": "var(--ground)" } as React.CSSProperties}>{first}{value(d, z)}</span>
        {second && reference.length > 0 && <span className="key" style={{ "--key": "var(--design)" } as React.CSSProperties}>{second}{value(rd, reference)}</span>}
        {third && <span className="key dashed" style={{ "--key": "var(--third)" } as React.CSSProperties}>{third.label}{value(third.d, third.z)}</span>}
        {hover !== null && <span>{formatNumber(shown(hover), 2)} m</span>}
      </header>
      <svg
        ref={svg}
        role="img"
        aria-label={title}
        style={{ cursor: onPick ? "pointer" : "crosshair" }}
        onPointerMove={(e) => {
          const s = at(e);
          move(s);
          if (drag?.end) onEnd?.(drag.i, s);
          else if (drag) onPoint?.(drag.i, s, frame.z1 - (e.clientY - svg.current!.getBoundingClientRect().top - TOP) / frame.kz);
        }}
        onPointerUp={(e) => {
          if (drag) setDrag(null);
          else if (e.button === 0) onPick?.(at(e));
        }}
        onPointerCancel={() => setDrag(null)}
        onPointerLeave={() => move(null)}
      >
        {frame.ys.values.map((v) => (
          <g key={v}>
            <line className="grid" x1={LEFT} x2={width - RIGHT} y1={frame.y(v)} y2={frame.y(v)} />
            <text x={LEFT - 6} y={frame.y(v) + 4} textAnchor="end">{frame.seen ? formatNumber(v, digits(frame.ys.step)) : ""}</text>
          </g>
        ))}
        {frame.xs.map(({ at, v }) => (
          <text key={at} x={frame.x(at)} y={HEIGHT - 5} textAnchor={frame.x(at) > width - 30 ? "end" : "middle"}>{formatNumber(v, digits(frame.step))}</text>
        ))}
        {stations?.regions.slice(1).map(({ from }) => <line key={from} className="jump" x1={frame.x(from)} x2={frame.x(from)} y1={TOP} y2={HEIGHT - BOTTOM} />)}
        {Array.from(breaks.subarray(1, -1), (v, k) => <line key={k} className="break" x1={frame.x(v)} x2={frame.x(v)} y1={TOP} y2={HEIGHT - BOTTOM} />)}
        {station != null && Number.isFinite(station) && <line className="station" x1={frame.x(station)} x2={frame.x(station)} y1={TOP} y2={HEIGHT - BOTTOM} />}
        {frame.areas[0] && <path className="area cut" d={frame.areas[0]} />}
        {frame.areas[1] && <path className="area fill" d={frame.areas[1]} />}
        <path d={frame.design} stroke="var(--design)" />
        {frame.wrong.map((p, i) => <path key={i} className="wrong" d={p} />)}
        <path d={frame.ground} stroke="var(--ground)" />
        {frame.third && <path className="third" d={frame.third} stroke="var(--third)" />}
        {marks?.map((m) => m.d >= frame.d0 && m.d <= frame.d1 && (
          <g key={m.kind + m.d} className={`mark ${m.kind}`}><line x1={frame.x(m.d)} x2={frame.x(m.d)} y1={TOP} y2={HEIGHT - BOTTOM} /><text x={frame.x(m.d) + 6} y={TOP + 12}>{m.label}</text></g>
        ))}
        {notes?.map((n, i) => (
          <g key={i} className="note" data-no={n.no} transform={`translate(${frame.x(n.d)} ${frame.y(n.z)})`}>
            {n.no !== undefined && <><circle r={9} /><text className="no" y={3.5} textAnchor="middle">{n.no}</text></>}
            <text x={n.no === undefined ? 0 : n.end ? -14 : 14} y={4} textAnchor={n.no === undefined ? "middle" : n.end ? "end" : "start"}>{n.text}</text>
          </g>
        ))}
        <line ref={link} className="hair link" style={{ display: "none" }} y1={TOP} y2={HEIGHT - BOTTOM} />
        {hover !== null && <line className="hair" x1={frame.x(hover)} x2={frame.x(hover)} y1={TOP} y2={HEIGHT - BOTTOM} />}
        {ends?.map((p, k) => p.d >= frame.d0 && p.d <= frame.d1 && (
          <rect key={`e${k}`} className="point end" data-end={p.i} x={frame.x(p.d) - 4} y={frame.y(p.z) - 4} width={8} height={8} onPointerEnter={() => setOver(p.i)} onPointerLeave={() => setOver(null)}
            onPointerDown={(e) => {
              if (e.button !== 0) return;
              svg.current!.setPointerCapture(e.pointerId);
              setDrag({ i: p.i, end: true, range: frame.range });
            }} />
        ))}
        {told !== null && points?.[told] && tell && <text className="told" role="status" x={Math.min(width - RIGHT - 190, Math.max(LEFT + 190, frame.x(points[told].d)))} y={TOP + 12} textAnchor="middle">{tell(told)}</text>}
        {points?.map((p, i) => p.d >= frame.d0 - 0.01 && p.d <= frame.d1 + 0.01 && (
          <circle key={i} className="point" cx={frame.x(p.d)} cy={frame.y(p.z)} r={5} onPointerEnter={() => setOver(i)} onPointerLeave={() => setOver(null)} onContextMenu={(e) => onPointMenu && (e.preventDefault(), onPointMenu(i, { x: e.clientX, y: e.clientY }))}
            onPointerDown={(e) => {
              if (e.button !== 0) return;
              svg.current!.setPointerCapture(e.pointerId);
              setDrag({ i, range: frame.range });
            }} />
        ))}
        {!frame.seen && <text x={width / 2} y={HEIGHT / 2} textAnchor="middle">{t("terrainOutside")}</text>}
      </svg>
    </section>
  );
}
