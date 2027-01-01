/** Yol ekranı: plan, boy profil, dever ve Brückner diyagramları birlikte. Yol, arazi panelindeki yoldur; aynı formu değiştirir. */
import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { formatCount, formatExact, formatNumber, formatPlain, formatSheet, parseNumber, t, type MessageKey } from "../i18n";
import { niceStep } from "../render/decor";
import { fileName, pickOutput, roadBalance, roadContours, roadDraw, roadStakes, writeText, type P2, type Road, type RoadReport } from "./api";
import { PlanView, type Grip, type PlanDot, type PlanNote, type PlanShape } from "./PlanView";
import { addPvi, kmAt, movePvi, problemText, pvisOf, ruleText, stationsOf, type RoadForm } from "./RoadPanel";
import { Facts, Notice, Sec, Slide, Total, Trouble, useActs, useLatest, Workspace, type SpaceProps } from "./Workspace";
import { signedUnit, withUnit } from "./units";

interface Props extends Omit<SpaceProps, "revision" | "onTerrain"> {
  form: RoadForm;
  report: RoadReport | null;
  road: Road | null;
  /** zemin kuruldu */
  ground: boolean;
  /** zemini belirleyen ayarlar: değişince eşyükseltiler yenilenir */
  surface: string;
  working: boolean;
  set(change: Partial<RoadForm>): void;
  /** ekranı kapatıp komutu çalıştırır: eksen çizme, tip kesit, zemin */
  onRun(id: string): void;
  /** en kesit paftaları */
  onSheets(): void;
}

const n0 = (v: number) => formatNumber(v, 0);
const n2 = (v: number) => formatNumber(v, 2);
const pct = (g: number) => `${g < 0 ? "−" : "+"}%${n2(Math.abs(g) * 100)}`;
const grads = (rad: number) => (rad * 200) / Math.PI;
/** Grafiklerin sol ve sağ boşluğu, yatayda ortak. */
const [LEFT, RIGHT] = [60, 16];

/** Diyagramların ortak yatay ekseni: aynı istasyon hepsinde alt altadır. */
export function Diagram({ title, note, height, from, to, step, children, pad: [left, right] = [LEFT, RIGHT] }: { pad?: readonly [number, number]; title: string; note: string | ((kx: number) => string); height: number; from: number; to: number; /** düşey çizgi aralığı; 0: yok */ step: number; children: (x: (s: number) => number, width: number) => ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(860);
  useEffect(() => {
    const watch = new ResizeObserver(([e]) => setWidth(Math.max(200, e.contentRect.width)));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  const x = (s: number) => left + ((s - from) * (width - left - right)) / Math.max(to - from, 1e-6);
  const marks = !step ? [] : Array.from({ length: Math.min(200, Math.floor((to - from) / step) + 1) }, (_, i) => from + i * step);
  return (
    <section className="diagram" aria-label={title}>
      <div className="charthead"><b>{title}</b><span className="soft">{typeof note === "string" ? note : note(x(from + 1) - x(from))}</span></div>
      <div ref={box}>
        <svg width={width} height={height} role="img" aria-label={title}>
          <path className="gridline" d={marks.map((s) => `M${x(s).toFixed(1)} 0V${height}`).join("")} />
          {children(x, width)}
        </svg>
      </div>
    </section>
  );
}
export const path = (points: Iterable<readonly [number, number]>, x: (v: number) => number, y: (v: number) => number) => {
  let [out, pen] = ["", "M"];
  for (const [a, b] of points) {
    if (Number.isNaN(a + b)) pen = "M";
    else (out += `${pen}${x(a).toFixed(1)} ${y(b).toFixed(1)}`), (pen = "L");
  }
  return out;
};
const zip = (a: ArrayLike<number>, b: ArrayLike<number>) => Array.from(a, (v, i) => [v, b[i]] as const);

export function RoadView({ path: file, form, report, road, ground, surface, working, set, onRun, onSheets, onClose, onDrawn, onMessage }: Props) {
  const [busy, act] = useActs(t("road"), onMessage);
  const [pi, setPi] = useState(1);
  const [pvi, setPvi] = useState(1);
  const [drag, setDrag] = useState<{ low: number; high: number } | null>(null);
  const stations = useMemo(() => stationsOf(form, report), [form.base, form.equations, report?.length]);
  const shown = (s: number) => kmAt(stations, s);
  const round = (s: number) => {
    const m = Math.round(stations.shown(s));
    return `${m < 0 ? "−" : ""}${Math.floor(Math.abs(m) / 1000)}+${String(Math.abs(m) % 1000).padStart(3, "0")}`;
  };
  const [from, to] = [form.base, form.base + (report?.length ?? 0)];
  const step = niceStep((to - from) / 15 || 100);

  const at = Math.min(Math.max(pi, 1), form.pis.length - 2);
  const own = form.pis[at];
  const curve = report?.curves.find((c) => c.at === at);
  const rate = curve && report!.rates[report!.curves.indexOf(curve)];
  const pvis = pvisOf(form, report);
  const line = pvis.map((p) => ({ s: parseNumber(p.s) ?? NaN, z: parseNumber(p.z) ?? NaN }));
  const mid = Math.min(Math.max(pvi, 1), pvis.length - 2);
  const point = pvis.length > 2 ? pvis[mid] : undefined;
  // rapor istasyona göre sıralıdır, yazılan liste olmayabilir
  const rank = point ? (report?.pvis.findIndex((p) => Math.abs(p.s - line[mid].s) < 0.011) ?? -1) : -1;
  const real = rank > 0 ? report?.pvis[rank] : undefined;
  const g = report?.pvis.slice(1).map((p, i) => (p.z - report.pvis[i].z) / (p.s - report.pvis[i].s)) ?? [];
  const [g1, g2] = [g[rank - 1] ?? 0, g[rank] ?? 0];
  const kOf = (i: number) => (report!.pvis[i].l > 0 && Math.abs(g[i] - g[i - 1]) > 1e-9 ? formatNumber(report!.pvis[i].l / (Math.abs(g[i] - g[i - 1]) * 100), 1) : "∞");
  const used = report?.used;
  const setCurve = (c: Partial<RoadForm["pis"][number]>) => set({ pis: form.pis.map((p, i) => (i === at ? { ...p, ...c } : p)) });
  const setPoint = (i: number, c: Parameters<typeof movePvi>[3]) => set({ pvis: movePvi(form, report, i, c) });

  // eşyükseltiler yolun kapladığı yer değişince yenilenir
  const area = useMemo(() => {
    const p = [...(road?.axis ?? []), ...form.pis.map((p): P2 => [p.x, p.y])];
    const f = (k: 0 | 1, by: typeof Math.min) => Math.round(p.reduce((v, q) => by(v, q[k]), p[0]?.[k] ?? 0) / 20);
    return [f(0, Math.min), f(1, Math.min), f(0, Math.max), f(1, Math.max)].join();
  }, [road]);
  const held = useRef(area);
  if (!drag && !working) held.current = area;
  const { result: map } = useLatest(road ? `${held.current}/${surface}` : null, roadContours);

  const [low, high] = useMemo(() => {
    let [a, b] = [Infinity, -Infinity];
    for (const l of [road?.profile.z ?? [], road?.profile.reference ?? [], report?.pvis.map((p) => p.z) ?? []]) for (const v of l) if (v === v) [a, b] = [Math.min(a, v), Math.max(b, v)];
    return a <= b ? [a, b] : [0, 1];
  }, [road, report]);

  const plan = useMemo((): { shapes: PlanShape[]; notes: PlanNote[]; dots: PlanDot[] } => {
    const tangents = { points: form.pis.map((p) => [p.x, p.y]), color: "faint", width: 0.9, dash: [6, 4] };
    if (!road || !report) return { shapes: [tangents], notes: [], dots: [] };
    const minor = map?.contours.interval ?? 1;
    const major = (z: number) => Math.round(z / minor) % 5 === 0;
    const quads = road.slopes.slice(1).flatMap((b, i) => {
      const a = road.slopes[i];
      return a.flatMap((p, k): PlanShape[] => {
        const q = b[k];
        if (!p.kind || !q.kind) return [];
        return [{ points: [p.edge, p.toe, q.toe, q.edge], closed: true, fill: q.kind > 0 ? "map-cut" : "map-fill", fade: q.kind > 0 ? 0.28 : 0.35 }];
      });
    });
    // eksen: doğru, klotoid, daire
    const of = (s: number) => {
      const c = report.curves.find((c) => s > c.ts && s < c.st);
      return !c ? 0 : (s > c.sc && s < c.m1) || (s > c.m2 && s < c.cs) ? 2 : 1;
    };
    const parts: { kind: number; points: P2[] }[] = [];
    for (let i = 1; i < road.axis.length; i++) {
      const kind = of((road.stations[i - 1] + road.stations[i]) / 2);
      if (parts.at(-1)?.kind !== kind) parts.push({ kind, points: [road.axis[i - 1]] });
      parts.at(-1)!.points.push(road.axis[i]);
    }
    const place = (s: number): { p: P2; u: P2 } => {
      const k = Math.min(road.axis.length - 1, Math.max(1, Array.prototype.findIndex.call(road.stations, (v: number) => v >= s) >>> 0));
      const [a, b] = [road.axis[k - 1], road.axis[k]];
      const l = road.stations[k] - road.stations[k - 1] || 1;
      const f = (s - road.stations[k - 1]) / l;
      return { p: [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f], u: [(b[0] - a[0]) / l, (b[1] - a[1]) / l] };
    };
    const ticks: number[] = [];
    for (let s = from; s <= to + 1e-6; s += step) ticks.push(s);
    const named = report.curves.flatMap((c) => (c.ls ? [["TS", c.ts, "accent"], ["SC", c.sc, "select"]] : [["PC", c.ts, "select"]]).concat(c.ls2 ? [["CS", c.cs, "select"], ["ST", c.st, "accent"]] : [["PT", c.st, "select"]]) as [string, number, string][]);
    return {
      shapes: [
        ...(map?.contours.lines ?? []).map((l) => ({ points: l.points, color: major(l.z) ? "road-contour" : "road-contour-minor", width: major(l.z) ? 1.1 : 0.7 })),
        ...quads,
        ...road.toes.map((points) => ({ points, color: "road-toe", width: 0.8 })),
        ...road.edges.map((points) => ({ points, color: "road-edge", width: 0.9 })),
        tangents,
        ...parts.map((p) => ({ points: p.points, color: ["text", "accent", "select"][p.kind], width: p.kind ? 2.4 : 1.8 })),
      ],
      notes: [
        ...ticks.filter((_, i) => i % 5 === 0).map((s) => ({ at: place(s).p, text: round(s), mono: true, color: "text", size: 9, dy: 18 })),
        ...named.map(([text, s]) => ({ at: place(s).p, text, size: 9, dy: -11 })),
        ...form.pis.slice(1, -1).map((p, i) => ({ at: [p.x, p.y] as P2, text: form.pis.length > 3 ? `S${i + 2}` : "PI", color: "accent", size: 10, dy: -16 })),
      ],
      dots: [
        ...ticks.slice(1).map((s) => ({ at: place(s).p, along: place(s).u, r: 4, color: "text" })),
        ...named.map(([, s, color]) => ({ at: place(s).p, r: 3.5, color, fill: "canvas" })),
        ...form.pis.map((p, i) => (i && i < form.pis.length - 1 ? { at: [p.x, p.y] as P2, r: i === at ? 9 : 7, color: "accent", fill: "accent", fade: i === at ? 0.35 : 0.12, width: 2 } : { at: [p.x, p.y] as P2, r: 4, color: "text", fill: "canvas" })),
      ],
    };
  }, [road, report, form.pis, map, at, stations]);
  const grips: Grip[] = form.pis.map((p, i) => ({ id: String(i), kind: "spot", at: [p.x, p.y] }));

  const checks: { kind: "good" | "care" | "alert" | "note"; text: string }[] = !report ? [] : [
    ...report.problems.map((p) => ({ kind: "alert" as const, text: problemText(p) })),
    ...(["error", "warning", "info"] as const).flatMap((s) => {
      // aynı kural birçok yerde çiğnenebilir: ilki ve sayısı yazılır
      const list = report.issues.filter((i) => i.severity === s);
      return [...new Set(list.map((i) => i.rule))].map((rule) => {
        const all = list.filter((i) => i.rule === rule);
        return { kind: ({ error: "alert", warning: "care", info: "note" } as const)[s], text: `${ruleText(all[0])}${all.length > 1 ? ` · ${t("roadTimes", formatCount(all.length))}` : ""}` };
      });
    }),
    ...(report.open ? [{ kind: "care" as const, text: t("roadOpen", formatCount(report.open)) }] : []),
    ...(report.missing ? [{ kind: "care" as const, text: t("roadMissing", formatCount(report.missing)) }] : []),
    ...report.passed.map((p) => {
      const [a, b] = p.values;
      return { kind: "good" as const, text: p.rule === "radiusSmall" ? t("roadOk_radiusSmall", n0(Math.ceil(b - 1e-9)), n0(used!.speed)) : t(`roadOk_${p.rule}` as MessageKey, formatNumber(a, p.rule === "spiralParameter" ? 0 : 1), n0(b)) };
    }),
  ];

  const balance = async () => {
    const { pvis } = await roadBalance(rank > 0 ? rank : null);
    set({ pvis: pvis.map((p) => ({ s: formatPlain(p.s, 2), z: formatPlain(p.z, 2), l: formatExact(p.l) })) });
    return null;
  };
  const stakes = async () => {
    const out = await pickOutput(file, t("roadStakesFile"), ["csv", "txt"]);
    if (!out) return null;
    const list = await roadStakes(used!.interval);
    const csv = /\.csv$/i.test(out);
    const f = (v: number, d: number) => (csv ? formatSheet(v, d) : formatPlain(v, d));
    const head = [t("roadStation"), t("roadStakeName"), "Y", "X", "Z", t("roadStakeAzimuth"), ...["roadStakeLeft", "roadStakeRight"].flatMap((k) => ["Y", "X", "Z"].map((c) => `${t(k as MessageKey)} ${c}`))];
    const rows = list.map((s) => [shown(s.s), s.name, f(s.p[0], 3), f(s.p[1], 3), f(s.z, 3), f(s.azimuth, 4), ...s.edges.flat().map((v) => f(v, 3))]);
    await writeText(out, [head, ...rows].map((r) => r.join(csv ? ";" : "\t")).join("\r\n") + "\r\n");
    return { kind: "done" as const, title: t("saved", fileName(out)), text: t("roadStakesDone", formatCount(list.length)) };
  };
  const draw = async () => {
    await roadDraw();
    await onDrawn();
    return { kind: "done" as const, title: t("spaceDrawn"), text: t("spaceDrawnText", "YOL") };
  };
  const off = !road || working || busy;
  const net = report ? report.cut - report.fill : 0;

  const profile = (x: (s: number) => number, width: number) => {
    const [a, b] = drag ? [drag.low, drag.high] : [low, high];
    const kx = x(from + 1) - x(from);
    // yuvarlak abartma; sığanların en büyüğü
    const ky = kx * stretch(kx, b - a);
    const y = (z: number) => 101 - (z - (a + b) / 2) * ky;
    const step = Math.max(1, niceStep(24 / ky));
    const first = Math.ceil(((a + b) / 2 - 62 / ky) / step);
    const levels = Array.from({ length: Math.max(0, Math.min(12, Math.floor(((a + b) / 2 + 88 / ky) / step) - first + 1)) }, (_, i) => (first + i) * step);
    const move = (e: React.PointerEvent<SVGCircleElement>, i: number) => {
      const top = e.currentTarget.ownerSVGElement!.getBoundingClientRect().top;
      setPoint(i, { z: formatPlain(Math.round(((a + b) / 2 - (e.clientY - top - 101) / ky) * 100) / 100, 2) });
    };
    return <>
      {levels.map((z) => <g key={z}><path className="level" d={`M${LEFT} ${y(z)}H${width - RIGHT}`} /><text x="14" y={y(z)} dy="3">{formatPlain(z, 0)}</text></g>)}
      <path className="zemin" d={path(zip(road!.profile.d, road!.profile.z), x, y)} />
      <path className="tangent" d={path(line.map((p) => [p.s, p.z] as const), x, y)} />
      <path className="red" d={path(zip(road!.profile.d, road!.profile.reference), x, y)} />
      {report!.pvis.slice(1, -1).map((p, i) => p.l > 0 && <path key={i} className="sag" d={path(zip(road!.profile.d, road!.profile.reference).filter((q) => q[0] >= p.s - p.l / 2 && q[0] <= p.s + p.l / 2), x, y)} />)}
      {g.map((v, i) => {
        const [p, q] = [line[i], line[i + 1]];
        return p && q && x(q.s) - x(p.s) > 50 && <text key={i} className="grade" x={(x(p.s) + x(q.s)) / 2} y={y((p.z + q.z) / 2) - 6} textAnchor="middle">{pct(v)}</text>;
      })}
      {line.map((p, i) => Number.isFinite(p.s + p.z) && (
        <circle key={i} className={i && i < line.length - 1 ? "pvi" : "pvi end"} cx={x(p.s)} cy={y(p.z)} r={i && i < line.length - 1 ? 8 : 5} role="slider" aria-label={`${i + 1}. ${t("roadZ")}`} aria-valuenow={p.z}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            setDrag({ low, high });
            if (i && i < line.length - 1) setPvi(i);
          }}
          onPointerMove={(e) => e.buttons & 1 && drag && move(e, i)} onPointerUp={() => setDrag(null)} onPointerCancel={() => setDrag(null)} />
      ))}
      {report!.pvis.slice(1, -1).map((p, i) => <text key={i} className="grade" x={x(p.s)} y={y(p.z) + (g[i + 1] < g[i] ? -14 : 20)} textAnchor="middle">{`PVI · L ${n0(p.l)} m · K ${kOf(i + 1)}`}</text>)}
      <text className="key" x={width - 160} y="194">— {t("roadKeyGround")}</text><text className="key redkey" x={width - 100} y="194">— {t("roadKeyRed")}</text>
    </>;
  };
  const stretch = (kx: number, range: number) => [100, 50, 25, 20, 10, 5, 2].find((k) => kx * k * range * 1.05 <= 158) ?? 1;
  const main = report?.curves.flatMap((c) => (c.ls ? [["TS", c.ts], ["SC", c.sc]] : [["PC", c.ts]]).concat(c.ls2 ? [["CS", c.cs], ["ST", c.st]] : [["PT", c.st]]) as [string, number][]) ?? [];
  const bank = (x: (s: number) => number, width: number) => {
    const c = used!.crossfall;
    const most = Math.max(c, ...road!.bank.map((b) => 100 * Math.max(Math.abs(b[1]), Math.abs(b[2]))), 4);
    const y = (v: number) => 55 - (v * 36) / most;
    let last = -Infinity;
    return <>
      <path className="keyline" d={main.map(([, s]) => `M${x(s).toFixed(1)} 4V98`).join("")} />
      <path className="axis" d={`M${LEFT} 55H${width - RIGHT}`} /><path className="keyline faint" d={`M${LEFT} ${y(c)}H${width - RIGHT}M${LEFT} ${y(-c)}H${width - RIGHT}`} />
      <text x="14" y={Math.min(y(c) + 3, 47)}>+{formatNumber(c, 1)}</text><text x="14" y="58">0</text><text x="14" y={Math.max(y(-c) + 3, 69)}>−{formatNumber(c, 1)}</text>
      <path className="leftlane" d={path(road!.bank.map((b) => [b[0], b[1] * 100] as const), x, y)} /><path className="rightlane" d={path(road!.bank.map((b) => [b[0], b[2] * 100] as const), x, y)} />
      {main.map(([n, s], i) => x(s) - last > 16 && ((last = x(s)), <text key={i} className="name" x={x(s)} y="108" textAnchor="middle">{n}</text>))}
      {report!.curves.map((c, i) => report!.rates[i][0] > 0 && x(c.cs) - x(c.sc) > 40 && <text key={i} className="value" x={(x(c.sc) + x(c.cs)) / 2} y={Math.max(10, y(report!.rates[i][0]) - 4)} textAnchor="middle">e = %{formatNumber(report!.rates[i][0], 1)}</text>)}
      <text className="key leftkey" x={width - 160} y="12">— {t("roadLeftLane")}</text><text className="key rightkey" x={width - 90} y="12">— {t("roadRightLane")}</text>
    </>;
  };
  const mass = (x: (s: number) => number, width: number) => {
    const m = road!.rows.map((r) => [r[0], r[7]] as const);
    const [least, best] = m.reduce(([a, b], r) => [Math.min(a, r[1]), Math.max(b, r[1])], [0, 0]);
    const y = (v: number) => 75 - (v * 58) / Math.max(best, -least, 1);
    const every = Math.max(1, Math.ceil(70 / Math.max(1, x(from + step) - x(from))));
    return <>
      <path className="axis" d={`M${LEFT} 75H${width - RIGHT}`} /><path className="massline" d={path(m, x, y)} /><text x="14" y="78">0</text>
      {Array.from({ length: Math.floor((to - from) / step) + 1 }, (_, i) => i).filter((i) => i % Math.max(every, 5) === 0).map((i) => <text key={i} x={x(from + i * step)} y="146">{round(from + i * step)}</text>)}
      <text className="value" x={width - 200} y="20">{t("roadMost", withUnit("volume", best, 0))}</text><text className="value" x={width - 200} y="34">{t("roadLeast", withUnit("volume", least, 0))}</text>
    </>;
  };

  const speeds = [20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
  const speed = parseNumber(form.numbers.speed);
  const lanes = used && `2 × ${n2(used.lanes)} m ${t("roadLaneWord")} + 2 × ${n2(used.shoulder)} m ${t("roadShoulderWord")}`;
  const slope = (v: number) => `${formatNumber(v, v % 1 ? 1 : 0)} : 1`;
  return (
    <Workspace className="road" name={`PegaXCad+ · ${t("road")}`} crumbs={[fileName(file).replace(/\.[^.]*$/, ""), t("roadView")]} badge={t("roadBadge")} leftLabel={t("roadParameters")} onClose={onClose}
      actions={<>
        <button disabled={off} onClick={onSheets}>{t("roadSheets")}</button>
        <button disabled={off} onClick={() => act(stakes)}>{t("roadStakes")}</button>
        <button className="primary" disabled={off} onClick={() => act(draw)}>{t("spaceDraw")}</button>
      </>}
      left={<>
        <Sec>{t("roadCriteria")}</Sec>
        <div className="ctl">
          <label className="line">{t("roadSpeedShort")}
            <select value={speed ?? ""} onChange={(e) => set({ numbers: { ...form.numbers, speed: e.target.value } })}>
              <option value="">{used && speed === null ? t("roadSuggested", n0(used.speed)) : t("roadSuggestedPlain")}</option>
              {[...new Set([...speeds, ...(speed === null ? [] : [speed])])].map((v) => <option key={v} value={v}>{v} {t("roadKmh")}</option>)}
            </select>
          </label>
          {used && <p className="hint">e<sub>{t("roadMaxWord")}</sub> %{formatNumber(used.emax, 0)} · {t("roadCriteriaNote", formatNumber(used.maxGrade, used.maxGrade % 1 ? 1 : 0))}</p>}
        </div>
        <Sec>{t("roadHorizontal")}</Sec>
        <div className="ctl">
          {form.pis.length > 3 && <label className="line">{t("roadPiPick")}<select value={at} onChange={(e) => setPi(Number(e.target.value))}>{form.pis.slice(1, -1).map((_, i) => <option key={i} value={i + 1}>S{i + 2}</option>)}</select></label>}
          {own && form.pis.length > 2 && <>
            <Slide label={t("roadCurveR")} unit="m" digits={0} min={150} max={800} low={10} high={100_000} step={10} value={parseNumber(own.r) ?? curve?.r ?? 0} onChange={(v) => setCurve({ r: formatPlain(v, 2) })} />
            <Slide label={t("roadCurveLs")} unit="m" digits={0} min={0} max={200} high={5000} step={5} value={parseNumber(own.ls) ?? curve?.ls ?? 0} onChange={(v) => setCurve({ ls: formatPlain(v, 2) })} />
          </>}
          <p className="hint">{t(form.pis.length > 2 ? "roadPiDrag" : form.pis.length ? "roadNoPi" : "roadNoAxis")}</p>
          <button className="link" onClick={() => onRun("roadDraw")}>{t(form.pis.length ? "roadRedraw" : "roadDraw")}</button>
        </div>
        {road && report && <>
          <Sec>{t("roadVertical")}</Sec>
          <div className="ctl">
            {pvis.length > 3 && <label className="line">{t("roadPviPick")}<select value={mid} onChange={(e) => setPvi(Number(e.target.value))}>{pvis.slice(1, -1).map((p, i) => <option key={i} value={i + 1}>{shown(parseNumber(p.s) ?? 0)}</option>)}</select></label>}
            {point && <>
              <Slide label={t("roadPviZ")} unit="m" digits={2} min={Math.floor((low - 3) / 5) * 5} max={Math.ceil((high + 3) / 5) * 5} low={-1000} high={9000} step={0.1} value={parseNumber(point.z) ?? 0} onChange={(z) => setPoint(mid, { z: formatPlain(z, 2) })} />
              <Slide label={t("roadPviL")} unit="m" digits={0} min={40} max={500} low={0} high={10_000} step={10} value={parseNumber(point.l) ?? real?.l ?? 0} onChange={(l) => setPoint(mid, { l: formatPlain(l, 2) })} />
            </>}
            <button onClick={() => {
              const next = addPvi(form, report, road);
              if (next) (set({ pvis: next.pvis }), setPvi(next.at));
            }}>{t("roadAddPvi")}</button>
            <button className="link" disabled={off} onClick={() => act(balance)}>{t("roadBalance")}</button>
          </div>
          <Sec>{t("roadTemplate")}</Sec>
          <div className="ctl typical">
            <p>{lanes}<br />{t("roadTypicalSlope", formatNumber(used!.crossfall, 1))}<br />{t("roadTypicalSides", slope(used!.cutSlope), slope(used!.fillSlope))}</p>
          </div>
        </>}
        <button className="more" onClick={() => onRun("roadSection")}>{t("c_roadSection")}…</button>
      </>}
      right={report ? <>
        <section><Sec>{t("spaceChecksLive")}</Sec>{checks.map((c, i) => <Notice key={i} kind={c.kind} title={c.text} />)}</section>
        {curve && <section><Sec>{t("roadHorizontal")}</Sec>
          <Facts rows={[
            [t("roadDelta"), `${formatNumber((curve.delta * 180) / Math.PI, 4)}° · ${formatNumber(grads(curve.delta), 4)}g`],
            [t("roadTangentT"), curve.t === curve.t2 ? `${n2(curve.t)} m` : `${n2(curve.t)} · ${n2(curve.t2)} m`],
            [t("roadArcLc"), `${n2(curve.m1 - curve.sc + curve.cs - curve.m2)} m`],
            [t("roadSpiralA"), curve.ls ? formatNumber(Math.sqrt(curve.r * curve.ls), 1) : "—"],
            [t("roadRate"), rate![0] === rate![1] ? `%${n2(rate![0])}` : `%${n2(rate![0])} · %${n2(rate![1])}`],
            [t("roadLength"), `${n2(report.length)} m`],
            ["TS · SC", `${shown(curve.ts)} · ${shown(curve.sc)}`], ["CS · ST", `${shown(curve.cs)} · ${shown(curve.st)}`],
          ]} /></section>}
        {road && <section><Sec>{t("roadVertical")}</Sec>
          <Facts rows={real ? [
            [t("roadGrades"), `${pct(g1)} → ${pct(g2)}`], ["PVI", `${shown(real.s)} · ${n2(real.z)} m`], [t(g2 < g1 ? "roadCrest" : "roadSag"), `L ${n0(real.l)} m · K ${kOf(rank)}`],
          ] : [[t("roadGrades"), pct(g[0] ?? 0)], !curve && [t("roadLength"), `${n2(report.length)} m`]]} /></section>}
        {road && <section><Sec>{t("roadEarth")}</Sec>
          <div className="totals small"><Total kind="cut" label={t("spaceCut")} value={withUnit("volume", report.cut, 0)} /><Total kind="fill" label={t("spaceFill")} value={withUnit("volume", report.fill, 0)} /></div>
          <Facts rows={[
            [t("roadNet"), `${signedUnit("volume", net, 0)} · ${t(net >= 0 ? "roadNetSpare" : "roadNetShort")}`],
            used!.compaction !== 1 && [t("roadBalanceK", n2(used!.compaction)), signedUnit("volume", report.balance, 0)], report.strip > 0 && [t("roadStrip"), withUnit("volume", report.strip, 0)],
          ]} /></section>}
        <p className="hint">{t("roadMethod", n0(used!.interval), t(form.curveCorrection ? "roadMethodCurved" : "roadMethodPlain"))}</p>
      </> : <p className="hint">{t(form.pis.length ? "spaceSolving" : "roadNoAxis")}</p>}>
      <PlanView label={t("roadPlanLabel")} view={map?.view ?? null} shapes={plan.shapes} notes={plan.notes} dots={plan.dots} grips={grips}
        onDrag={(id, [x, y]) => {
          const i = Number(id);
          if (!drag) setDrag({ low, high });
          if (i && i < form.pis.length - 1) setPi(i);
          set({ pis: form.pis.map((p, k) => (k === i ? { ...p, x: Math.round(x * 100) / 100, y: Math.round(y * 100) / 100 } : p)) });
        }}
        onDrop={() => setDrag(null)}
        onPick={(p) => {
          const i = form.pis.slice(1, -1).reduce((b, q, k) => (Math.hypot(q.x - p[0], q.y - p[1]) < Math.hypot(form.pis[b].x - p[0], form.pis[b].y - p[1]) ? k + 1 : b), 1);
          if (form.pis.length > 2) setPi(i);
        }}>
        {road && <div className="mapkey row roadkey">
          <span><i className="newline" style={{ borderTop: "2px solid var(--text)" }} />{t("roadLineKey")}</span><span><i className="newline" style={{ borderTop: "2.4px solid var(--accent)" } as CSSProperties} />{t("roadSpiralKey")}</span>
          <span><i className="newline" style={{ borderTop: "2.4px solid var(--select)" }} />{t("roadArcKey")}</span><span><i className="cutbox" /><i className="fillbox" />{t("roadCutFillKey")}</span>
        </div>}
        <Trouble fault={ground ? "" : t("error_site_no_ground")} code="site_no_ground" onTerrain={() => onRun("terrain")} />
      </PlanView>
      {road && report && <>
        <Diagram title={t("roadProfileChart")} note={(kx) => t("roadProfileNote", stretch(kx, drag ? drag.high - drag.low : high - low))} height={200} from={from} to={to} step={step}>{profile}</Diagram>
        <Diagram title={t("roadBankChart")} note={t("roadBankNote")} height={112} from={from} to={to} step={step}>{bank}</Diagram>
        <Diagram title={t("roadMassChart")} note={t("roadMassNote", formatNumber(used!.compaction, used!.compaction % 1 ? 2 : 1))} height={150} from={from} to={to} step={step}>{mass}</Diagram>
      </>}
    </Workspace>
  );
}
