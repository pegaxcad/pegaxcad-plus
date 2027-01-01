/** Kazı panelinin köşe kotu tablosu ve şev tanımı; ikisi de seçilen alanı ya da hattı değiştirir, hesap Rust'tadır (`pegax_calc::dig`). */
import { useEffect, useState } from "react";
import { formatExact, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { digJob, type DigArea, type P2, type SlopeRow, type SlopeShape } from "./api";
import { Cell, Choice, Num } from "./form";

const n2 = (v: number) => formatNumber(v, 2);
const n3 = (v: number) => Math.round(v * 1000) / 1000;
export const isRun = (a: DigArea) => a.kind === "trench" || a.kind === "line";
/** Alanın köşeleri ya da hattın noktaları. */
export const cornersOf = (a: DigArea): P2[] => (isRun(a) ? a.path.map((p): P2 => [p[0], p[1]]) : a.ring);
/** `pegax_calc::dig::filled`: boş köşe, kotu verilmiş iki komşusu arasında uzunlukla doğrusaldır. */
export function filled(points: readonly P2[], closed: boolean, levels: readonly (number | null)[]): (number | null)[] {
  const n = points.length;
  const given = points.flatMap((_, i) => ((levels[i] ?? null) === null ? [] : [i]));
  if (!given.length) return points.map(() => null);
  const out = points.map((_, i) => levels[i] ?? null);
  const gap = (i: number) => Math.hypot(points[(i + 1) % n][0] - points[i % n][0], points[(i + 1) % n][1] - points[i % n][1]);
  const between = (a: number, b: number) => {
    let whole = 0;
    for (let i = a; i < b; i++) whole += gap(i);
    const [from, to] = [out[a % n]!, out[b % n]!];
    let s = 0;
    for (let i = a + 1; i < b; i++) {
      s += gap(i - 1);
      out[i % n] = from + (to - from) * (whole ? s / whole : 0);
    }
  };
  for (let i = 1; i < given.length; i++) between(given[i - 1], given[i]);
  const [first, last] = [given[0], given.at(-1)!];
  if (closed) between(last, first + n);
  else out.forEach((_, i) => void (i < first ? (out[i] = out[first]) : i > last && (out[i] = out[last])));
  return out;
}
/** Köşelerin hesapta geçen kotu. */
export function levelsOf(a: DigArea): (number | null)[] {
  const p = cornersOf(a);
  const own = filled(p, !isRun(a), a.levels);
  return own.some((z) => z !== null) ? own : p.map((_, i) => (a.kind === "trench" && a.path[i][2] !== null ? a.path[i][2] : a.level));
}
/** Bütün proje kotlarını değiştirir. */
export const relevel = (a: DigArea, f: (z: number) => number): Partial<DigArea> => {
  const g = (z: number | null) => (z === null ? null : n3(f(z)));
  return { level: g(a.level), levels: a.levels.map(g), path: a.path.map(([x, y, z]): [number, number, number | null] => [x, y, g(z)]) };
};

type Way = "one" | "ground" | "grade" | "add";
export function Corners({ area, surface, revision, corner, onCorner, onChange }: { area: DigArea; surface: number | null; revision: string; corner: number; onCorner(i: number): void; onChange(c: Partial<DigArea>): void }) {
  const points = cornersOf(area);
  const [ground, setGround] = useState<(number | null)[]>([]);
  const [way, setWay] = useState<Way>("one");
  const [value, setValue] = useState<Record<Way, number>>({ one: 100, ground: -2, grade: 2, add: 1 });
  const key = JSON.stringify([points, surface, revision]);
  useEffect(() => {
    let live = true;
    digJob<(number | null)[]>({ do: "heights", points, surface }).then((z) => live && setGround(z), () => live && setGround([]));
    return () => void (live = false);
  }, [key]);
  const shown = levelsOf(area);
  const put = (levels: (number | null)[]) => onChange({ levels });
  const apply = () => {
    const v = value[way];
    if (way === "one") return onChange({ level: v, levels: points.map(() => v) });
    if (way === "add") return onChange(relevel(area, (z) => z + v));
    if (way === "ground") return put(points.map((_, i) => ((ground[i] ?? null) === null ? null : n3(ground[i]! + v))));
    const start = shown[0] ?? ground[0] ?? null;
    if (start === null) return;
    let s = 0;
    put(points.map((p, i) => {
      if (i) s += Math.hypot(p[0] - points[i - 1][0], p[1] - points[i - 1][1]);
      return n3(start + (s * v) / 100);
    }));
  };
  const known = ground.some((z) => z !== null);
  return (
    <section aria-label={t("digCorners")} className="digcorners">
      <h3>{t("digCorners")}</h3>
      <div className="grid">
        <table className="digareas">
          <thead><tr><th>{t("digCornerNo")}</th><th>Y / X</th><th>{t("terrainGround")}</th><th>{t("digCornerLevel")}</th></tr></thead>
          <tbody>{points.map((p, i) => (
            <tr key={i} className={i === corner ? "pick sel" : "pick"} aria-selected={i === corner} onClick={() => onCorner(i)}>
              <td>{i + 1}</td><td className="yx">{n2(p[0])}<br />{n2(p[1])}</td><td className="dim">{(ground[i] ?? null) === null ? "–" : n2(ground[i]!)}</td>
              <td><Cell none={shown[i] === null ? t("digCornerGive") : `(${n2(shown[i]!)})`} label={t("digCornerN", String(i + 1))} value={(area.levels[i] ?? null) === null ? null : formatNumber(area.levels[i]!, 3)} ok={(v) => !v.trim() || parseNumber(v) !== null}
                onChange={(v) => put(points.map((_, k) => (k === i ? parseNumber(v) : (area.levels[k] ?? null))))} /></td>
            </tr>
          ))}</tbody>
        </table>
      </div>
      <p className="hint">{t("digCornerHint")}</p>
      <div className="pair">
        <Choice label={t("digWay")} value={way} options={(["one", "ground", "grade", "add"] as const).map((w) => [w, t(`digWay_${w}`)] as const)} onChange={(v) => setWay(v as Way)} />
        <Num label={t(way === "grade" ? "digGrade" : "digBy")} value={value[way]} min={-1000} max={9000} onChange={(v) => v !== null && setValue({ ...value, [way]: v })} />
      </div>
      <div className="tools"><button disabled={(way === "ground" && !known) || (way === "grade" && shown[0] === null && !known)} onClick={apply}>{t("digWayApply")}</button><button disabled={area.levels.every((z) => z === null) && area.level === null} onClick={() => onChange({ levels: [], level: null })}>{t("digWayClear")}</button></div>
    </section>
  );
}

const PLAIN: SlopeShape = { slope: 1, benchHeight: 0, benchWidth: 0, benchGrade: 0, rows: [] };
/** Alanın geçerli şevi: tam tanımı, yoksa sade ölçüleri. */
export const shapeOf = (a: DigArea, cut: boolean): SlopeShape => (cut ? (a.cutShape ?? { ...PLAIN, slope: a.slope, benchHeight: a.benchHeight, benchWidth: a.benchWidth }) : (a.fillShape ?? { ...PLAIN, slope: a.fillSlope }));
/** Tek oran ve sade palye eski alanlara da yazılır: kenar düzenleme onlara bakar. */
export function withShape(cut: boolean, v: SlopeShape): Partial<DigArea> {
  const benched = v.benchHeight > 0 && v.benchWidth > 0;
  if (cut) return { slope: v.slope, benchHeight: v.benchHeight, benchWidth: v.benchWidth, cutShape: v.rows.length || (benched && v.benchGrade) ? v : null, rules: [] };
  return { fillSlope: v.slope, fillShape: v.rows.length || benched ? v : null, rules: [] };
}
/** Şevin kesiti: tabandan `height` yüksekliğe kadar uzaklık ve yükseklik. */
export function profileOf(v: SlopeShape, height: number): P2[] {
  const out: P2[] = [[0, 0]];
  const step = (d: number, h: number) => out.push([out.at(-1)![0] + d, out.at(-1)![1] + h]);
  const last = v.rows.findLastIndex((r) => !r.width);
  for (let i = 0; out.at(-1)![1] < height - 1e-9 && out.length < 400; i++) {
    const left = height - out.at(-1)![1];
    const r = v.rows[i];
    if (v.rows.length) {
      if (i >= last) step(left * v.rows[last].slope, left);
      else if (r.width) step(r.width, (-r.width * r.grade) / 100);
      else step(Math.min(left, r.height) * r.slope, Math.min(left, r.height));
    } else if (v.benchHeight > 0 && v.benchWidth > 0) {
      const h = Math.min(left, v.benchHeight);
      step(h * v.slope, h);
      if (h < left) step(v.benchWidth, (-v.benchWidth * v.benchGrade) / 100);
    } else step(left * v.slope, left);
  }
  return out;
}
/** Hazır oranlar, yatay : düşey. */
const PRESETS = { cut: [[0, ""], [1 / 3, "3:1"], [0.5, "2:1"], [2 / 3, "3:2"], [1, "1:1"], [1.5, "1:1.5"], [2, "1:2"]], fill: [[1, "1:1"], [1.25, "1:1.25"], [1.5, "1:1.5"], [2, "1:2"], [2.5, "1:2.5"], [3, "1:3"]] } as const;

export function SlopeEditor({ title, cut, shape, height, onChange }: { title: string; cut: boolean; shape: SlopeShape; height: number; onChange(s: SlopeShape): void }) {
  const kind = shape.rows.length ? "rows" : shape.benchHeight > 0 && shape.benchWidth > 0 ? "bench" : "plain";
  const set = (c: Partial<SlopeShape>) => onChange({ ...shape, ...c });
  const turn = (k: typeof kind) => k === kind ? undefined
    : k === "plain" ? set({ rows: [], benchHeight: 0, benchWidth: 0, benchGrade: 0 })
    : k === "bench" ? set({ rows: [], benchHeight: shape.benchHeight || 5, benchWidth: shape.benchWidth || 3 })
    : set({ rows: [{ slope: shape.slope, height: shape.benchHeight || 5, width: 0, grade: 0 }, { slope: 0, height: 0, width: shape.benchWidth || 3, grade: shape.benchGrade }, { slope: shape.slope, height: 0, width: 0, grade: 0 }] });
  const row = (i: number, c: Partial<SlopeRow>) => set({ rows: shape.rows.map((r, k) => (k === i ? { ...r, ...c } : r)) });
  const last = shape.rows.findLastIndex((r) => !r.width);
  const tall = Math.max(height, 0) || Math.max(5, shape.rows.reduce((s, r) => s + r.height, 0) + 3, shape.benchHeight * 2.4);
  const line = profileOf(shape, tall);
  const wide = Math.max(line.at(-1)![0], 0.5);
  const [W, H] = [240, 96];
  const k = Math.min((W - 60) / wide, (H - 22) / tall);
  const at = (p: P2) => `${(30 + p[0] * k).toFixed(1)} ${(cut ? H - 10 - p[1] * k : 10 + p[1] * k).toFixed(1)}`;
  const read = (v: string) => Math.max(0, parseNumber(v) ?? 0);
  const good = (v: string) => (parseNumber(v) ?? -1) >= 0;
  const cell = (i: number, name: MessageKey, value: number, put: (v: string) => void, ok = good) => <Cell label={`${title} ${i + 1} ${t(name)}`} value={formatExact(value)} ok={ok} onChange={put} />;
  return (
    <section className="slopeedit" aria-label={title}>
      <h3>{title}</h3>
      <div className="seg" role="radiogroup" aria-label={t("digSlopeKind")}>{(["plain", "bench", "rows"] as const).map((v) => <button key={v} role="radio" aria-checked={v === kind} onClick={() => turn(v)}>{t(`digSlope_${v}`)}</button>)}</div>
      {kind !== "rows" && <>
        <div className="presets" role="group" aria-label={t("digPresets")}>{PRESETS[cut ? "cut" : "fill"].map(([v, name]) => <button key={v} aria-pressed={Math.abs(shape.slope - v) < 1e-3} onClick={() => set({ slope: Math.round(v * 1e4) / 1e4 })}>{name || t("digUpright")}</button>)}</div>
        <Num label={t("digRatio")} title={t("digRatioTitle")} value={shape.slope} min={0} max={20} onChange={(v) => v !== null && set({ slope: v })} />
      </>}
      {kind === "bench" && <>
        <div className="pair"><Num label={t("ruleBench")} value={shape.benchHeight} min={0.01} max={100} onChange={(v) => v !== null && set({ benchHeight: v })} /><Num label={t("ruleBenchWidth")} value={shape.benchWidth} min={0.01} max={100} onChange={(v) => v !== null && set({ benchWidth: v })} /></div>
        <Num label={t("digBenchGrade")} title={t("digBenchGradeTitle")} value={shape.benchGrade} min={-50} max={50} onChange={(v) => v !== null && set({ benchGrade: v })} />
      </>}
      {kind === "rows" && <>
        <table className="digareas">
          <thead><tr><th>{t("ruleKind")}</th><th>{t("digRowSize")}</th><th>{t("digRowSlope")}</th><th /></tr></thead>
          <tbody>{shape.rows.map((r, i) => (
            <tr key={i} className={i > last ? "muted" : undefined}>
              <td>{t(r.width ? "digRowBench" : "digRowSlopeName")}</td>
              <td>{r.width ? cell(i, "digRowWidth", r.width, (v) => row(i, { width: Math.max(0.01, read(v)) })) : i === last ? t("digRowRest") : cell(i, "digRowHeight", r.height, (v) => row(i, { height: read(v) }))}</td>
              <td>{r.width ? cell(i, "digRowGrade", r.grade, (v) => row(i, { grade: parseNumber(v)! }), (v) => parseNumber(v) !== null) : cell(i, "digRowSlope", r.slope, (v) => row(i, { slope: read(v) }))}</td>
              <td><button className="link" aria-label={t("digRowDrop", String(i + 1))} disabled={!r.width && shape.rows.filter((q) => !q.width).length < 2} onClick={() => set({ rows: shape.rows.filter((_, n) => n !== i) })}>×</button></td>
            </tr>
          ))}</tbody>
        </table>
        <div className="tools"><button onClick={() => set({ rows: [...shape.rows.slice(0, last).concat({ ...shape.rows[last], height: shape.rows[last].height || 5 }), ...shape.rows.slice(last + 1), { ...shape.rows[last], height: 0 }] })}>{t("digRowAddSlope")}</button>
          <button onClick={() => set({ rows: [...shape.rows.slice(0, last), { slope: 0, height: 0, width: 3, grade: 0 }, ...shape.rows.slice(last)] })}>{t("digRowAddBench")}</button></div>
        <p className="hint">{t("digRowHint")}</p>
      </>}
      <svg className={cut ? "slopepic cut" : "slopepic fill"} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("digSlopeView", title)}>
        <path className="ground" d={cut ? `M${30 + wide * k} ${(H - 10 - line.at(-1)![1] * k).toFixed(1)}h30` : `M0 ${(10 + line.at(-1)![1] * k).toFixed(1)}H${W}`} />
        <path className="design" d={`M0 ${cut ? H - 10 : 10}L${line.map(at).join("L")}`} />
        <text x={W - 4} y={cut ? H - 4 : 10} textAnchor="end">{`${n2(tall)} m`}</text>
      </svg>
    </section>
  );
}
