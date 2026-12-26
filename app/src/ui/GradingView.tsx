/** Arazi düzenleme ekranı: platform kotları, şevler, istinat, taşıma planı, alternatifler ve üç boyutlu simülasyon. */
import { useMemo, useRef, useState } from "react";
import { formatExact, formatNumber, t } from "../i18n";
import { fileName, siteBalance, siteGrading, type Area, type GradingResult, type GradingSettings, type P2, type Platform } from "./api";
import { CutChart, areas, stretchOf } from "./CutChart";
import { Num } from "./form";
import { crossings } from "./PitView";
import { PlanView, values, type Grip, type Heat, type PlanNote, type PlanShape } from "./PlanView";
import { levelsAt, SitePlay } from "./SitePlay";
import { rgbOf } from "./theme";
import { rgbInt } from "./VolumeView";
import { boxOf, Facts, middle, Notice, Ratio, saveReport, Sec, shapeAt, ShapePick, sidesOf, signed, Slide, Total, Trouble, useActs, useLatest, useShapes, Workspace, type SpaceProps } from "./Workspace";
import { inUnit, signedUnit, unitName, withUnit } from "./units";

const NONE: Area = { name: "", ring: [] };
/** `pegax_project::GradingSettings::default` */
export const GRADING_DEFAULTS: GradingSettings = {
  pads: [], parcel: NONE, cut: 1, fill: 1.5, drain: 1, gate: null, section: null, excavators: 1, rate: 80, hours: 8, capacity: 15, swell: 1.25, fixed: 6, speed: 15, alternatives: [],
};
const FALLS = [180, 0, 90, 270] as const;
/** Bunun altında platformda su göllenir, %. */
const DRAIN = 0.5;
/** Haritada en koyu renge ulaşan kot farkı, m. */
const DEEP = 2.5;
const n0 = (v: number) => formatNumber(v, 0);
const n1 = (v: number) => formatNumber(v, 1);
const n2 = (v: number) => formatNumber(v, 2);

interface Props extends SpaceProps {
  settings: GradingSettings | undefined;
  onChange(s: GradingSettings): void;
}

export function GradingView({ path, revision, settings, onChange, onClose, onDrawn, onMessage, onTerrain }: Props) {
  const { shapes, more } = useShapes(revision);
  const s: GradingSettings = { ...GRADING_DEFAULTS, ...settings };
  const set = (c: Partial<GradingSettings>) => onChange({ ...s, ...c });
  const [tab, setTab] = useState<"plan" | "play">("plan");
  const [time, setTime] = useState(0);
  const [turn, setTurn] = useState(-25);
  const [fast, setFast] = useState(false);
  const [size, setSize] = useState<P2>([40, 25]);
  const held = useRef<P2[] | null>(null);
  /** kotu sürüklenen platformun ilk kotu */
  const lifted = useRef<number | null>(null);
  const [busy, act] = useActs(t("grading"), onMessage);
  const { alternatives, ...own } = s;
  const { result, fault, code } = useLatest(s.pads.length ? JSON.stringify([revision, fast, own]) : null, () => siteGrading(s, fast));
  // platform eklenip çıkarılınca eski sonuç yenisi gelene kadar sayılmaz
  const r = result?.pads.length === s.pads.length ? result : null;
  const pad = (i: number, c: Partial<Platform>) => set({ pads: s.pads.map((p, k) => (k === i ? { ...p, ...c } : p)) });
  const level = (i: number) => s.pads[i].z ?? r?.levels[i] ?? 0;
  const fixed = () => s.pads.map((p, i) => ({ ...p, z: Math.round(level(i) * 100) / 100 }));
  const nameOf = (i: number | null) => (i === null ? "" : (s.pads[i].name.split(" · ")[0] ?? ""));
  const add = (a: Area) => a.ring.length && set({ pads: [...s.pads, { name: a.name || `P${s.pads.length + 1}`, ring: a.ring, z: null, fall: 180 }] });
  const free = shapes.filter((v) => !s.pads.some((p) => JSON.stringify(p.ring) === JSON.stringify(v.ring)) && JSON.stringify(v.ring) !== JSON.stringify(s.parcel.ring));

  const grid = useMemo(() => r && { ground: values(r.ground), design: values(r.design) }, [r]);
  const [low, high] = useMemo(() => {
    const z = [...(grid?.ground ?? [])].filter((v) => !Number.isNaN(v));
    if (!z.length) return [0, 20];
    const [a, b] = z.reduce(([a, b], v) => [Math.min(a, v), Math.max(b, v)], [Infinity, -Infinity]);
    return [Math.floor((a - 2) / 2) * 2, Math.ceil((b + 2) / 2) * 2];
  }, [grid]);
  const heat = useMemo((): Heat | null => {
    if (!r || !grid) return null;
    const [cut, fill, out] = ["map-cut", "map-fill", "bad"].map((c) => rgbOf(c).map((v) => v * 255));
    const { nx, cell, origin } = r.ground;
    const beyond = (k: number) => s.parcel.ring.length > 0 && !shapeAt([s.parcel], [origin[0] + ((k % nx) + 0.5) * cell, origin[1] + (Math.floor(k / nx) + 0.5) * cell]);
    return {
      raster: r.ground,
      color: (g, k) => {
        const d = grid.design[k] - g;
        if (!(Math.abs(d) > 0.005)) return null;
        const c = beyond(k) ? out : d < 0 ? cut : fill;
        return [c[0], c[1], c[2], c === out ? 200 : 40 + 190 * Math.min(1, Math.abs(d) / DEEP)];
      },
    };
  }, [grid]);
  const plan = useMemo((): { shapes: PlanShape[]; notes: PlanNote[] } => {
    if (!r) return { shapes: shapes.map((v) => ({ points: v.ring, closed: true, color: "parcel", width: 1.2, fill: "select", fade: 0.03 })), notes: shapes.filter((v) => v.name).map((v) => ({ at: middle(v.ring), text: v.name })) };
    const most = Math.max(...r.moves.map((m) => m.volume), 1);
    const border = boxOf([s.parcel.ring], 0);
    const sides = sidesOf(s.parcel.ring);
    return {
      shapes: [
        ...r.old.lines.map((l) => ({ points: l.points, color: "contour-text", width: 0.8, dash: [3, 3] })),
        ...r.new.lines.map((l) => ({ points: l.points, color: "design-line", width: 0.7, alpha: 0.75 })),
        ...(border ? [{ points: s.parcel.ring, closed: true, color: "parcel", width: 1.4, dash: [10, 4] }] : []),
        ...r.wall.lines.map((points) => ({ points, color: "map-wall", width: 4 })),
        ...s.pads.map((p) => ({ points: p.ring, closed: true, color: "text", width: 1.6, fill: "solid-road", fade: 0.35 })),
        ...r.moves.filter((m) => m.from !== m.to).map((m) => ({ points: m.line, color: m.from === null || m.to === null ? "outside" : "text", alpha: 0.6, width: 1.5 + (6 * m.volume) / most, arrow: true })),
        ...s.pads.map((p) => {
          const b = boxOf([p.ring], 0)!;
          const [x, y] = middle(p.ring);
          const l = 0.22 * Math.min(b[2] - b[0], b[3] - b[1]);
          const [ux, uy] = [Math.sin((p.fall * Math.PI) / 180) * l, Math.cos((p.fall * Math.PI) / 180) * l];
          const at = y - 0.28 * (b[3] - b[1]);
          return { points: [[x - ux, at - uy], [x + ux, at + uy]], color: "fine-text", width: 1.6, arrow: true };
        }),
      ],
      notes: [
        ...(border ? [{ at: [border[0], border[3]] as P2, text: `${t("pitParcel")} ${s.parcel.name}${sides ? ` ${n0(sides[0])} × ${n0(sides[1])} m` : ""}`, color: "parcel", size: 10, dy: -9, start: true }] : []),
        ...s.pads.flatMap((p, i): PlanNote[] => [{ at: middle(p.ring), text: p.name, color: "text", dy: -4 }, { at: middle(p.ring), text: signed(level(i), 2), color: "cut-text", mono: true, size: 10, dy: 11 }]),
        { at: r.gate, text: "▬", color: "outside", size: 16 }, { at: r.gate, text: t("gradeGate"), color: "alert-text", size: 10, dy: 16 },
      ],
    };
  }, [r, shapes, s.pads]);
  const grips: Grip[] = r ? [...s.pads.map((p, i): Grip => ({ id: String(i), kind: "area", ring: p.ring })), ...s.pads.map((p, i): Grip => ({ id: `z${i}`, kind: "level", at: middle(p.ring) })), { id: "a", kind: "row", at: r.at, letter: "A", color: "text" }, { id: "g", kind: "spot", at: r.gate }] : [];
  const drag = (id: string, at: P2, by: P2) => {
    if (id === "a") return set({ section: Math.min(r!.view[3], Math.max(r!.view[1], at[1])) });
    setFast(true);
    if (id === "g") return set({ gate: at });
    if (id[0] === "z") {
      const i = Number(id.slice(1));
      lifted.current ??= level(i);
      // bir piksel 2 cm; kot 5 cm'ye yuvarlanır
      return pad(i, { z: Math.round((lifted.current + by[1] * 0.02) * 20) / 20 });
    }
    const i = Number(id);
    held.current ??= s.pads[i].ring;
    const [dx, dy] = by.map(Math.round);
    pad(i, { ring: held.current.map(([x, y]): P2 => [x + dx, y + dy]), z: Math.round(level(i) * 100) / 100 });
  };
  const drop = () => {
    held.current = lifted.current = null;
    setFast(false);
  };

  const walls = useMemo(() => {
    if (!r) return [];
    const rows = r.section.rows;
    // duvarın kesitteki yeri: hattı kesen parça, yakınındaki tasarım kotlarının uçları
    return r.wall.lines.flatMap((l) => l.slice(1).flatMap((p, i) => crossings([l[i], p], r.section.ends).slice(0, 1))).flatMap((d): [number, number, number][] => {
      const z = rows.filter((v) => Math.abs(v[0] - d) <= 1.5 * r.cell).map((v) => v[2]).filter((v) => !Number.isNaN(v));
      return z.length ? [[d, Math.min(...z), Math.max(...z)]] : [];
    });
  }, [r]);
  const net = r ? r.cut - r.fill : 0;
  const checks: { kind: "good" | "care" | "alert"; text: string }[] = !r ? [] : [
    ...r.overlap.map(([a, b]) => ({ kind: "alert" as const, text: t("gradeOverlap", s.pads[a]?.name, s.pads[b]?.name) })),
    ...(r.outside.area > 0 ? [{ kind: "alert" as const, text: t("gradeOutside", n0(r.outside.area), n2(r.outside.height)) }] : []),
    ...(r.clipped ? [{ kind: "care" as const, text: t("gradeClipped") }] : []),
    ...(!s.parcel.ring.length ? [{ kind: "care" as const, text: t("pitNoParcel") }] : []),
    ...(r.wall.height > 0.005 ? [{ kind: "care" as const, text: t("gradeWall", n0(r.wall.length), n2(r.wall.height)) }] : []),
    ...(s.drain < DRAIN ? [{ kind: "care" as const, text: t("gradeFlat", formatNumber(s.drain, 1), DRAIN) }] : []),
    ...(r.wall.height > 0.005 ? [] : [{ kind: "good" as const, text: t("gradeNoWall") }]),
    ...(r.outside.area > 0 || !s.parcel.ring.length ? [] : [{ kind: "good" as const, text: t("gradeInside") }]),
    ...(s.drain < DRAIN ? [] : [{ kind: "good" as const, text: t("gradeDrained", formatNumber(s.drain, 1)) }]),
  ];
  const moves = (r: GradingResult) => r.moves.map((m) => [m.from === null ? t("gradeBorrow") : nameOf(m.from), m.to === null ? t("gradeSpoil") : nameOf(m.to), inUnit("volume", m.volume, 0), m.from === m.to ? t("gradeOwn") : `${n0(m.length)} m`]);
  const totals = () => t(net >= 0 ? "gradeSpare" : "gradeShort", signedUnit("volume", net, 1));

  const balance = async () => {
    const { by } = await siteBalance(s);
    set({ pads: fixed().map((p) => ({ ...p, z: Math.round((p.z + by) * 100) / 100 })) });
    return null;
  };
  const keep = () => {
    const used = new Set(s.alternatives.map((a) => a.name));
    const name = Array.from({ length: 26 }, (_, i) => t("gradeAlternative", String.fromCharCode(65 + i))).find((n) => !used.has(n)) ?? t("gradeAlternative", s.alternatives.length + 1);
    set({ pads: fixed(), alternatives: [...s.alternatives, { name, pads: fixed() }] });
  };
  const draw = async (r: GradingResult) => {
    await siteGrading(s, false, { layer: t("gradeLayer"), lines: [`${t("spaceCut")} ${withUnit("volume", r.cut, 1)}`, `${t("spaceFill")} ${withUnit("volume", r.fill, 1)}`] });
    await onDrawn();
    return { kind: "done" as const, title: t("spaceDrawn"), text: t("spaceDrawnText", t("gradeLayer")) };
  };
  const report = (r: GradingResult) => saveReport(path, "arazi", t("grading"), [
    { kind: "heading", text: t("gradeEarth") },
    { kind: "rows", rows: [[t("spaceCut"), `${withUnit("volume", r.cut, 1)} · ${withUnit("area", r.cutArea, 0)}`], [t("spaceFill"), `${withUnit("volume", r.fill, 1)} · ${withUnit("area", r.fillArea, 0)}`], [t("volNet"), totals()], [t("gradeCutSlope"), `${formatExact(s.cut)} : 1`], [t("gradeFillSlope"), `${formatExact(s.fill)} : 1`], [t("gradeDrain"), `%${formatNumber(s.drain, 1)}`]] },
    { kind: "heading", text: t("gradePads") },
    { kind: "table", head: [t("gradePad"), t("gradeZ"), unitName("area"), `${t("spaceCut")} ${unitName("volume")}`, `${t("spaceFill")} ${unitName("volume")}`], rows: s.pads.map((p, i) => [p.name, n2(level(i)), inUnit("area", r.areas[i], 0), inUnit("volume", r.pads[i][0], 0), inUnit("volume", r.pads[i][1], 0)]) },
    { kind: "heading", text: t("gradeHaul") }, { kind: "table", head: [t("gradeFrom"), t("gradeTo"), unitName("volume"), t("gradeDistance")], rows: moves(r) },
    { kind: "rows", rows: [[t("gradeAverage"), `${n0(r.work.average)} m`], [t("gradeTrips"), r.work.trips.map(n0).join(" / ")], [t("gradeDuration"), `${n1(r.work.days)} ${t("gradeDays")}`], [t("gradeTrucks"), n0(r.work.trucks)]] },
    { kind: "heading", text: t("spaceChecks") }, { kind: "text", text: checks.map((c) => c.text).join("\n") },
    { kind: "heading", text: `${t("pitSectionA")} · N = ${n2(r.at)}` },
    { kind: "figure", height: 60, stretch: stretchOf(r.section.rows), shapes: [
      ...areas(r.section.rows, 1).map((points) => ({ points, fill: rgbInt("accent") })), ...areas(r.section.rows, -1).map((points) => ({ points, fill: rgbInt("fill-bright") })),
      { points: r.section.rows.map((v): [number, number] => [v[0], v[1]]), color: 0x808080, width: 0.25, dashed: true }, { points: r.section.rows.map((v): [number, number] => [v[0], v[2]]), color: 0, width: 0.4 },
    ] },
    { kind: "text", text: method(r) },
  ]);
  const method = (r: GradingResult) => t("gradeMethod", n2(r.cell), formatNumber(s.swell, 2), formatExact(s.fixed), formatExact(s.speed));
  const [cutNow, fillNow] = r ? [r.cut, r.fill].map((v) => Math.min(v, time * Math.max(r.cut, r.fill))) : [0, 0];
  const steps = r ? levelsAt(r, time) : [null, null];
  const step = (v: number, all: number, z: number | null) => (v > 0 && v < all && z !== null ? `${n2(z)} m` : "–");
  const off = !r || busy || fast;

  return (
    <Workspace name={`PegaXCad+ · ${t("grading")}`} crumbs={[fileName(path).replace(/\.[^.]*$/, ""), s.parcel.name ? `${t("gradeTerrace")} ${s.parcel.name}` : t("gradeTerrace")]} badge={t("gradeBadge")} onClose={onClose} leftLabel={t("gradePads")}
      tabs={(
        <div className="tabs" role="tablist">
          {(["plan", "play"] as const).map((k) => <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k)}>{t(k === "plan" ? "gradePlan" : "gradePlay3")}</button>)}
        </div>
      )}
      actions={<>
        <button disabled={off} onClick={() => act(() => report(r!))}>{t("spaceReportShort")}</button>
        <button disabled={off} onClick={keep}>{t("gradeKeep")}</button>
        <button className="primary" disabled={off} onClick={() => act(() => draw(r!))}>{t("spaceDraw")}</button>
      </>}
      left={<>
        <Sec>{t("gradeLevels")}</Sec>
        <div className="ctl">
          {s.pads.map((p, i) => (
            <div key={i} className="pad">
              <div className="padname">
                <input aria-label={t("gradePadName", i + 1)} value={p.name} onChange={(e) => pad(i, { name: e.target.value })} />
                <button aria-label={t("gradeRemove", p.name)} title={t("gradeRemove", p.name)} onClick={() => set({ pads: s.pads.filter((_, k) => k !== i) })}>×</button>
              </div>
              <Slide label={t("gradeZ")} unit="m" digits={2} value={level(i)} min={low} max={high} low={-1e4} high={1e4} step={0.05} onChange={(z) => pad(i, { z })} />
              <label className="line">{t("gradeFall")}
                <select value={p.fall} onChange={(e) => pad(i, { fall: Number(e.target.value) })}>
                  {[...new Set([...FALLS, p.fall])].map((f) => <option key={f} value={f}>{(FALLS as readonly number[]).includes(f) ? t(`fall_${f as (typeof FALLS)[number]}`) : `${formatExact(f)}°`}</option>)}
                </select>
              </label>
            </div>
          ))}
          <p className="hint">{t(s.pads.length ? "gradeDragHint" : "gradeEmpty")}</p>
          <ShapePick label={t("gradeAdd")} shapes={free} value={NONE} none={t("gradeAdd")} onChange={add} />
          <div className="size">
            <Num label={t("gradeWidth")} value={size[0]} min={1} max={2000} onChange={(v) => v && setSize([v, size[1]])} />
            <Num label={t("gradeHeight")} value={size[1]} min={1} max={2000} onChange={(v) => v && setSize([size[0], v])} />
            <button onClick={() => {
              const b = r?.view ?? boxOf([s.parcel.ring]) ?? boxOf(shapes.map((v) => v.ring));
              const [x, y] = b ? [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2].map(Math.round) : [0, 0];
              const [w, h] = size.map((v) => v / 2);
              add({ name: "", ring: [[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]] });
            }}>{t("gradeRect")}</button>
          </div>
          {s.pads.length > 0 && <button className="link" disabled={off} onClick={() => act(balance)}>{t("gradeBalance")}</button>}
        </div>
        <Sec>{t("gradeParcel")}</Sec>
        <div className="ctl"><ShapePick label={t("gradeParcel")} shapes={shapes} value={s.parcel} none={t("pitNoParcelPick")} onChange={(parcel) => set({ parcel, gate: null })} />{more && <p className="hint">{t("spaceMore")}</p>}</div>
        <Sec>{t("gradeSlopes")}</Sec>
        <div className="ctl">
          <Slide label={t("gradeDrain")} unit="%" digits={1} value={s.drain} min={0} max={3} high={20} step={0.1} onChange={(drain) => set({ drain })} />
          <Ratio label={t("gradeCutSlope")} value={s.cut} list={[0.5, 1, 1.5]} onChange={(cut) => set({ cut })} />
          <Ratio label={t("gradeFillSlope")} value={s.fill} list={[1.5, 2, 3]} onChange={(fill) => set({ fill })} />
        </div>
        {tab === "plan" ? r && <>
          <Sec>{t("pitSections")}</Sec>
          <div className="ctl"><Slide label={t("pitAtA")} unit="m" digits={2} value={r.at} min={r.view[1]} max={r.view[3]} step={0.5} onChange={(section) => set({ section })} /></div>
        </> : <>
          <Sec>{t("gradeResources")}</Sec>
          <div className="ctl">
            <Slide label={t("gradeExcavators")} unit={t("gradePieces")} digits={0} value={s.excavators} min={1} max={6} high={100} step={1} onChange={(v) => set({ excavators: Math.round(v) })} />
            <Slide label={t("gradeRate")} unit={t("gradePerHour")} digits={0} value={s.rate} min={40} max={200} low={1} high={5000} step={10} onChange={(rate) => set({ rate })} />
            <Slide label={t("gradeHours")} unit={t("gradePerDay")} digits={0} value={s.hours} min={6} max={12} low={1} high={24} step={1} onChange={(hours) => set({ hours })} />
            <Facts rows={[[t("gradeDaily"), r ? `${withUnit("volume", r.work.daily, 0)}/${t("gradeDays")}` : "–"]]} />
            <Slide label={t("gradeCapacity")} unit="m³" digits={0} value={s.capacity} min={8} max={25} low={1} high={500} step={1} onChange={(capacity) => set({ capacity })} />
            <Facts rows={[[t("gradeTrucks"), r ? `${n0(r.work.trucks)} ${t("gradePieces")}` : "–"], [t("gradeCycle"), r ? `${n1(r.work.cycle)} ${t("gradeMinutes")}` : "–"]]} />
            <div className="soil"><Num label={t("pitSwell")} value={s.swell} min={1} max={3} onChange={(swell) => swell && set({ swell })} /><Num label={t("gradeFixed")} value={s.fixed} min={0} max={120} onChange={(v) => v !== null && set({ fixed: v })} /><Num label={t("gradeSpeed")} value={s.speed} min={1} max={100} onChange={(speed) => speed && set({ speed })} /></div>
          </div>
          <Sec>{t("menuView")}</Sec>
          <div className="ctl"><Slide label={t("gradeTurn")} unit="°" digits={0} value={Math.round(turn)} min={-180} max={180} step={5} onChange={setTurn} /></div>
        </>}
      </>}
      right={r ? <>
        <section><Sec>{t("spaceChecksLive")}</Sec>{checks.map((c, i) => <Notice key={i} kind={c.kind} title={c.text} />)}</section>
        <Sec>{t("gradeEarth")}</Sec>
        <div className="totals small"><Total kind="cut" label={t("spaceCut")} value={withUnit("volume", r.cut, 1)} note={withUnit("area", r.cutArea, 0)} /><Total kind="fill" label={t("spaceFill")} value={withUnit("volume", r.fill, 1)} note={withUnit("area", r.fillArea, 0)} /></div>
        <Facts rows={[
          [t("volNet"), totals()],
          tab === "play" && [t("gradeNow"), `${n0(cutNow)} / ${withUnit("volume", fillNow, 0)}`], tab === "play" && [t("gradeCutTo"), step(cutNow, r.cut, steps[0])], tab === "play" && [t("gradeFillTo"), step(fillNow, r.fill, steps[1])],
        ]} />
        <Sec>{t("gradePads")}</Sec>
        <table className="grid"><thead><tr><th>{t("gradePad")}</th><th>{t("gradeZ")}</th><th>{t("spaceCut")} {unitName("volume")}</th><th>{t("spaceFill")} {unitName("volume")}</th></tr></thead>
          <tbody>{s.pads.map((p, i) => <tr key={i}><td>{p.name}</td><td>{n2(level(i))}</td><td>{inUnit("volume", r.pads[i][0], 0)}</td><td>{inUnit("volume", r.pads[i][1], 0)}</td></tr>)}</tbody></table>
        <Sec>{t("gradeHaul")}</Sec>
        <table className="grid two"><thead><tr><th>{t("gradeFrom")}</th><th>{t("gradeTo")}</th><th>{unitName("volume")}</th><th>{t("gradeDistance")}</th></tr></thead>
          <tbody>{moves(r).map((m, i) => <tr key={i}>{m.map((v, k) => <td key={k}>{v}</td>)}</tr>)}</tbody></table>
        <Facts rows={[[t("gradeAverage"), `${n0(r.work.average)} m`], [t("gradeTrips"), r.work.trips.map(n0).join(" / ")]]} />
        {alternatives.length > 0 && <Sec>{t("gradeAlternatives")}</Sec>}
        {alternatives.map((a, i) => <Alternative key={`${a.name}/${i}`} revision={revision} settings={{ ...s, pads: a.pads }} name={a.name} onLoad={() => set({ pads: a.pads })} onRemove={() => set({ alternatives: alternatives.filter((_, k) => k !== i) })} />)}
        <p className="hint rule">{method(r)}</p>
      </> : <p className="hint">{t(s.pads.length ? "spaceSolving" : "gradeEmpty")}</p>}>
      {tab === "play" && r ? <SitePlay result={r} pads={s.pads} time={time} turn={turn} onTime={setTime} onTurn={setTurn} /> : <>
        <PlanView label={t("gradePlanLabel")} view={r ? r.view : boxOf(shapes.map((v) => v.ring))} heat={heat} shapes={plan.shapes} notes={plan.notes} grips={grips} onDrag={drag} onDrop={drop}
          onPick={(p) => {
            const v = !s.pads.length && shapeAt(shapes, p);
            if (!v) return;
            const parcel = shapeAt(shapes.filter((q) => q.area > v.area * 1.001), middle(v.ring));
            set({ pads: [{ name: v.name || "P1", ring: v.ring, z: null, fall: 180 }], parcel: parcel && !s.parcel.ring.length ? { name: parcel.name, ring: parcel.ring } : s.parcel });
          }}>
          {r && (
            <div className="mapkey row">
              <span><i className="cutbox" />{t("spaceCut")}</span><span><i className="fillbox" />{t("spaceFill")}</span><span><i className="wallbox" />{t("gradeWallKey")}</span>
              <span><i className="dashed old" />{t("gradeOldKey")}</span><span><i className="newline" />{t("gradeNewKey", formatExact(r.new.interval))}</span>
            </div>
          )}
          <Trouble fault={fault} code={code} onTerrain={onTerrain} />
        </PlanView>
        {r && <CutChart label={t("pitSectionA")} rows={r.section.rows} height={176} groundDash walls={walls} marks={crossings(s.parcel.ring, r.section.ends)}
          head={(k) => <><b>{t("pitSectionA")}</b><span className="mono">N = {n2(r.at)} m · {t("volStretch", formatNumber(k, 1))}</span></>} />}
      </>}
    </Workspace>
  );
}

/** Saklanan alternatif: sonuçları şimdiki şev ve ekip ayarlarıyla yeniden hesaplanır. */
function Alternative({ revision, settings, name, onLoad, onRemove }: { revision: string; settings: GradingSettings; name: string; onLoad(): void; onRemove(): void }) {
  const { alternatives: _, section: __, ...own } = settings;
  const { result: r, fault } = useLatest(JSON.stringify([revision, own]), () => siteGrading(settings, true));
  return (
    <div className="alternative">
      <div><b>{name}</b><button onClick={onLoad}>{t("gradeLoad")}</button><button aria-label={t("gradeRemove", name)} title={t("gradeRemove", name)} onClick={onRemove}>×</button></div>
      <p className="mono soft">{settings.pads.map((p) => (p.z === null ? "–" : n2(p.z))).join(" / ")}</p>
      {r ? <>
        <p className="mono">{t("gradeAltVolumes", inUnit("volume", r.cut, 0), inUnit("volume", r.fill, 0), signedUnit("volume", r.cut - r.fill, 0))}</p>
        <p className="mono menu">{t("gradeAltWork", r.wall.height > 0.005 ? `${n2(r.wall.height)} m` : t("gradeNone"), n1(r.work.days))}</p>
      </> : <p>{fault || t("spaceSolving")}</p>}
    </div>
  );
}
