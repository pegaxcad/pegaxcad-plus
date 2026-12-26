/** Altyapı ekranı: cazibeli şebekenin planı, boy kesiti ve hat tablosu birlikte. Paneldeki ayarların aynısını değiştirir. */
import { useMemo, useRef, useState } from "react";
import type { Layer } from "../drawing/wire";
import { formatCount, formatExact, formatNumber, formatPlain, formatSheet, t, type MessageKey } from "../i18n";
import { niceStep } from "../render/decor";
import {
  fileName, pickOutput, pickPdfPath, utility, writeReport, writeText, type Crossing, type GravitySettings, type P2, type PlotSettings, type UtilityBill, type UtilityPipe, type UtilityProfile, type UtilityResult, type UtilitySettings,
} from "./api";
import { Choice, csv, Num } from "./form";
import { PlanView, type Grip, type PlanDot, type PlanNote, type PlanShape } from "./PlanView";
import { PLOT_DEFAULTS, plotWords } from "./PlotPanel";
import { Diagram, path as trace } from "./RoadView";
import { find, utilitySettings, withNode } from "./UtilityPanel";
import { Facts, Notice, Sec, signed, Slide, Trouble, useActs, useLatest, Workspace, type SpaceProps } from "./Workspace";
import { withUnit } from "./units";

interface Props extends SpaceProps {
  layers: readonly Layer[];
  settings: UtilitySettings | undefined;
  onChange(s: UtilitySettings): void;
  plot: PlotSettings | undefined;
  /** koordinat sisteminin adı */
  system: string;
  onPanel(): void;
}
type Net = "sewer" | "storm";
type Grade = "good" | "care" | "alert";
type Found = { r: UtilityResult; profile: UtilityProfile | null; start: P2 | null };
type Around = { view: [number, number, number, number]; contours: { interval: number; lines: { z: number; points: P2[] }[] } | null; crossings: { of: number; points: P2[] }[] };

const n1 = (v: number) => formatNumber(v, 1);
const n2 = (v: number) => formatNumber(v, 2);
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
/** Uyarı olan bayraklar; ötekiler hatadır. */
const MILD = ["slow", "shallow", "deep", "slope"];
const gradeOf = (p: UtilityPipe): Grade => (!p.flags?.length ? "good" : p.flags.every((f) => MILD.includes(f)) ? "care" : "alert");
/** Tabloda ve denetimde gösterilen satır. */
const [SHOWN, SAID] = [200, 30];
const [HEIGHT, TOP, BOTTOM] = [205, 26, 168];
/** Çizelgedeki en küçük ve en büyük eğim (Ø300), ‰ */
const TABLE: P2 = [1000 / 300, 1000 / 15];
/** Mukayesenin kalemleri ve birimleri. */
const ITEMS = [["manholes", "uvManholeCount", ""], ["deep", "uvManholeDepth", "m"], ["cut", "uvCut", "m³"], ["soil", "uvSoil", "m³"], ["rock", "uvRock", "m³"], ["sand", "uvSand", "m³"], ["fill", "uvFill", "m³"], ["shore", "uvShore", "m²"], ["paving", "uvPaving", "m²"]] as const;

const quantities = (b: UtilityBill): Record<string, number> => ({ ...Object.fromEntries(b.lengths.map(([d, l]) => [`d${d}`, l])), ...Object.fromEntries(ITEMS.map(([k]) => [k, b[k] ?? 0])) });

/** Çıkışa en uzak uç baca: ana hattın başı. */
function headOf(r: UtilityResult): P2 | null {
  const next = new Map<number, UtilityPipe>();
  const fed = new Set<number>();
  for (const p of r.pipes) (next.has(p.from!) || next.set(p.from!, p), fed.add(p.to!));
  const long = new Map<number, number>();
  const length = (n: number) => {
    const way: number[] = [];
    let at: number | undefined = n;
    while (at !== undefined && !long.has(at)) (way.push(at), (at = next.get(at)?.to));
    let l = at === undefined ? 0 : long.get(at)!;
    for (const k of way.reverse()) long.set(k, (l = next.has(k) ? l + next.get(k)!.length : 0));
    return long.get(n)!;
  };
  const best = r.nodes.reduce((b, _, i) => (!fed.has(i) && next.has(i) && (b < 0 || length(i) > length(b)) ? i : b), -1);
  return r.nodes[best]?.at ?? null;
}

export function UtilityView({ path: file, revision, layers, settings, onChange, plot, system, onPanel, onClose, onDrawn, onMessage, onTerrain }: Props) {
  const s = utilitySettings(settings);
  const [net, setNet] = useState<Net>(!s.sewer.layer && s.storm.layer ? "storm" : "sewer");
  const [busy, act] = useActs(t("utility"), onMessage);
  /** boy kesitin başladığı baca */
  const [start, setStart] = useState<P2 | null>(null);
  /** sürüklenen bacanın eski ve yeni yeri */
  const [shift, setShift] = useState<[P2, P2] | null>(null);
  /** kesitte sürüklenirken düşey ölçek durur */
  const [hold, setHold] = useState<{ low: number; high: number } | null>(null);
  const g = s[net];
  const set = (c: Partial<GravitySettings>) => onChange({ ...s, [net]: { ...g, ...c } });

  const { result: found, fault, code } = useLatest<Found>(g.layer ? JSON.stringify([net, revision, g, start, shift]) : null, async () => {
    const r = await utility<UtilityResult>({ do: "solve", net, settings: s, draw: null, shift });
    const from = r.solved ? (start ?? headOf(r)) : null;
    return { r, start: from, profile: from && (await utility<UtilityProfile>({ do: "profile", net, settings: s, from, draw: null, shift })) };
  });
  const { result: map } = useLatest<Around>(g.layer ? JSON.stringify([net, revision, g.layer, g.crossings]) : null, () => utility({ do: "around", net, settings: s }));
  const r = found?.r;
  const done = r?.solved ? r : null;
  const profile = done && found!.profile;
  const bill = done?.bill;
  const title = t(`util${capital(net)}` as MessageKey);

  const first = found?.start ?? null;
  const load = (first && find(g.nodes, first)?.load) ?? 0;
  const sizes = g.sizes.trim().split(/[\s,;]+/).map(Number);
  const bore = sizes.length === 1 && sizes[0] > 0 ? sizes[0] : 0;
  const slopes = g.slopes ?? TABLE;
  const hand = g.nodes.some((n) => (n.invert ?? null) !== null) || g.pipes.some((p) => p.slope !== null);
  const pipeName = (p: UtilityPipe) => `${r!.nodes[p.from!].name}–${r!.nodes[p.to!].name}`;

  // plan
  const plan = useMemo((): { shapes: PlanShape[]; notes: PlanNote[]; dots: PlanDot[]; grips: Grip[] } => {
    const shapes: PlanShape[] = [];
    const notes: PlanNote[] = [];
    const minor = map?.contours?.interval ?? 1;
    const major = (z: number) => Math.round(z / minor) % 5 === 0;
    for (const l of map?.contours?.lines ?? []) shapes.push({ points: l.points, color: major(l.z) ? "contour" : "contour-minor", width: major(l.z) ? 1.1 : 0.7 });
    if (!r) return { shapes, notes, dots: [], grips: [] };
    for (const p of r.pipes) shapes.push({ points: p.line, color: "street", width: 22 });
    const named = new Set<number>();
    for (const l of map?.crossings ?? []) {
      shapes.push({ points: l.points, color: "existing", width: 2, dash: [10, 4] });
      const c = g.crossings[l.of];
      if (!c || named.has(l.of)) continue;
      named.add(l.of);
      const end = l.points.reduce((b, p) => (p[1] > b[1] ? p : b));
      notes.push({ at: end, dy: -8, text: t("uvExisting", c.layer, formatPlain(c.d, 0)), color: "existing-text", size: 10 });
    }
    const color = { good: "accent", care: "pipe-care", alert: "red-line" };
    const unit = map ? (map.view[2] - map.view[0]) / 506 : 1;
    for (const p of r.pipes) {
      const grade = gradeOf(p);
      shapes.push({ points: p.line, color: color[grade], width: { good: 3, care: 3.5, alert: 4 }[grade] });
      if (p.from === undefined) continue;
      const k = Math.floor((p.line.length - 1) / 2);
      const [a, b] = p.from === p.ends[0] ? [p.line[k], p.line[k + 1]] : [p.line[k + 1], p.line[k]];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const e = Math.min(unit, p.length / 14);
      const u: P2 = [((b[0] - a[0]) / l) * e, ((b[1] - a[1]) / l) * e];
      const at = (f: number, w: number): P2 => [p.at[0] + u[0] * f - u[1] * w, p.at[1] + u[1] * f + u[0] * w];
      shapes.push({ points: [at(4, 0), at(-3, 3), at(-3, -3)], closed: true, fill: "canvas" });
    }
    const many = r.nodes.length > SHOWN;
    return {
      shapes,
      notes: [...notes, ...(many ? [] : r.nodes.map((n) => ({ at: n.at, text: n.name, color: "text", size: 10, dy: -15 })))],
      dots: r.nodes.map((n) => ({ at: n.at, r: many ? 3 : 7, color: n.ground === null ? "red-line" : "text", fill: "canvas", width: 2 })),
      grips: r.nodes.flatMap((n, i) => (n.loose ? [{ id: String(i), kind: "spot" as const, at: n.at }] : [])),
    };
  }, [r, map, g.crossings]);
  const dragged = useRef<{ id: string; from: P2; to: P2 } | null>(null);
  const drop = () => {
    const d = dragged.current;
    dragged.current = null;
    if (!d) return;
    act(async () => {
      try {
        const kept = await utility<Pick<GravitySettings, "nodes" | "pipes">>({ do: "move", net, settings: s, from: d.from, to: d.to });
        set(kept);
        if (start && Math.hypot(start[0] - d.from[0], start[1] - d.from[1]) < 0.05) setStart(d.to);
        await onDrawn();
      } finally {
        setShift(null);
      }
      return null;
    });
  };

  // denetimler
  const checks = useMemo(() => {
    if (!done) return [];
    const out: { kind: Grade; text: string }[] = [];
    for (const p of done.pipes) {
      const name = pipeName(p);
      for (const f of p.flags ?? []) {
        const kind = MILD.includes(f) ? "care" : "alert";
        if (f === "deep") continue;
        if (f === "clash") {
          for (const c of p.crossings!.filter((c) => c.gap < g.clear - 0.005)) out.push({ kind, text: t("uvClash", name, g.crossings[c.of].layer, n2(c.gap), n2(g.clear)) });
        } else {
          out.push({ kind, text: ({
            over: () => (p.fill! >= 100 ? t("uvFull", name) : t("uvOver", name, n2(p.fill! / 100), n2(g.fill / 100))), slow: () => t("uvSlow", name, n2(p.v!), n2(g.speed[0])), fast: () => t("uvFast", name, n2(p.v!), n1(g.speed[1])),
            shallow: () => t("uvShallow", name), slope: () => t("uvSlope", name, n2(p.slope!)), cover: () => t("uvCover", name, n2(p.cover!), n2(g.cover)), step: () => t("uvStep", done.nodes[p.from!].name),
          } as Record<string, () => string>)[f]?.() ?? f });
        }
      }
    }
    const deepest = Math.max(...done.nodes.map((n) => n.depth!));
    if (deepest > g.depth) out.push({ kind: "care", text: t("uvDeep", n2(deepest), n1(g.depth)) });
    return out.sort((a, b) => Number(a.kind === "care") - Number(b.kind === "care"));
  }, [done, g]);

  // boy kesit
  const zs = profile ? [...profile.ground.map((q) => q[1]), ...profile.nodes.map((n) => n.invert)] : [0, 1];
  const [low, high] = hold ? [hold.low, hold.high] : [Math.min(...zs), Math.max(...zs)];
  const ky = (BOTTOM - TOP) / Math.max(high - low, 1);
  const y = (z: number) => BOTTOM - (z - low) * ky;
  const chart = (x: (v: number) => number, width: number) => {
    const step = niceStep(50 / ky);
    const levels = Array.from({ length: 12 }, (_, i) => (Math.ceil((low - 1) / step) + i) * step).filter((z) => y(z) > 8 && y(z) < 185);
    let last = -Infinity;
    const drag = (e: React.PointerEvent<SVGCircleElement>, i: number) => {
      const top = e.currentTarget.ownerSVGElement!.getBoundingClientRect().top;
      const z = Math.round((low + (BOTTOM - (e.clientY - top)) / ky) * 100) / 100;
      set({ nodes: withNode(g.nodes, profile!.nodes[i].at, { invert: z }) });
    };
    return <>
      {levels.map((z) => <g key={z}><path className="level" d={`M50 ${y(z)}H${width - 10}`} /><text x="8" y={y(z)} dy="3">{formatPlain(z, step < 1 ? 1 : 0)}</text></g>)}
      <path className="ground" d={trace(profile!.ground, x, y)} />
      {profile!.nodes.map((n, i) => <rect key={i} className="shaft" x={x(n.s) - 3} y={y(n.ground)} width="6" height={Math.max(0, y(n.invert) - y(n.ground))} />)}
      <path className="bore" d={profile!.pipes.map((p) => `${trace([[p.s[0], p.up], [p.s[1], p.down], [p.s[1], p.down + p.d], [p.s[0], p.up + p.d]], x, y)}Z`).join("")} />
      <path className="water" d={profile!.pipes.map((p) => trace([[p.s[0], p.up + p.water], [p.s[1], p.down + p.water]], x, y)).join("")} />
      {profile!.nodes.map((n, i) => x(n.s) - last > 58 && ((last = x(n.s)), <text key={i} className="shaftname" x={x(n.s)} y={y(n.ground) - 6} textAnchor="middle">{n.name} · {n2(n.ground - n.invert)} m</text>))}
      {profile!.crossings.map((c, i) => <g key={i}><circle className="existing" cx={x(c.s)} cy={y((c.top + c.bottom) / 2)} r="4" /><text className="existingname" x={x(c.s) + 8} y={y(c.bottom) + 34}>{t("uvGap", g.crossings[c.of]?.layer ?? "", n2(c.gap))}</text></g>)}
      {profile!.pipes.map((p, i) => (
        <circle key={i} className={profile!.nodes[i].given === null ? "invert" : "invert given"} cx={x(p.s[0])} cy={y(p.up)} r="6" role="slider" aria-label={`${profile!.nodes[i].name}: ${t("utilInvert")}`} aria-valuenow={p.up}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            setHold({ low, high });
          }}
          onPointerMove={(e) => e.buttons & 1 && hold && drag(e, i)} onPointerUp={() => setHold(null)} onPointerCancel={() => setHold(null)} />
      ))}
      <text className="key" x={width - 240} y="200">— {t("uvKeyGround")}</text><text className="key pipekey" x={width - 190} y="200">▬ {t("uvKeyPipe")}</text><text className="key waterkey" x={width - 145} y="200">— {t("uvKeyWater")}</text>
    </>;
  };

  // çıktılar
  const sheet = async () => {
    const out = await pickPdfPath(file, t("uvSheetFile"));
    if (!out || !first) return null;
    const words = { ...plotWords(system), profile: `${t("utilProfile")} · ${title}`, pipe: t("utilPipe"), invert: t("utilInvert"), depth: t("utilDepth"), distance: t("utilDistance") };
    const now = { ...PLOT_DEFAULTS, ...plot };
    const { count } = await utility<{ count: number }>({ do: "sheet", net, settings: s, from: first, plot: { ...now, date: now.date || new Date().toLocaleDateString() }, words, path: out });
    return { kind: "done" as const, title: t("saved", fileName(out)), text: t("uvSheetDone", formatCount(count)) };
  };
  const today = bill ? quantities(bill) : {};
  const itemName = (k: string) => (/^d\d/.test(k) ? `${t("utilPipe")} Ø${k.slice(1)}` : t(ITEMS.find((i) => i[0] === k)![1], n2(g.rock), formatPlain(g.bed * 100, 0), formatPlain(g.sand * 100, 0)));
  const unitOf = (k: string) => (/^d\d/.test(k) ? "m" : ITEMS.find((i) => i[0] === k)![2]);
  const compared = g.agreed && bill ? [...new Set([...Object.keys(g.agreed).filter((k) => /^d\d/.test(k)), ...Object.keys(today)])].map((k) => ({ k, was: g.agreed![k] ?? 0, now: today[k] ?? 0 })) : null;
  const agree = async () => (set({ agreed: today }), { kind: "done" as const, title: t("uvCompare"), text: t("uvAgreed") });
  const compare = async () => {
    if (!compared) return agree();
    const out = await pickOutput(file, t("uvCompareFile"), ["pdf", "csv"]);
    if (!out) return null;
    const head = [t("uvItem"), t("uvUnit"), t("uvEstimate"), t("uvToday"), t("uvMore"), t("uvLess")];
    const rows = (f: (v: number) => string) => compared.map(({ k, was, now }) => [itemName(k), unitOf(k), f(was), f(now), f(Math.max(0, now - was)), f(Math.max(0, was - now))]);
    if (/\.csv$/i.test(out)) await writeText(out, csv([head, ...rows((v) => formatSheet(v, 2))]));
    else await writeReport(out, { title: t("uvCompareTitle", title), subtitle: [fileName(file), new Date().toLocaleDateString()].join(" · "), footer: t("reportFooter"), blocks: [{ kind: "table", head, rows: rows(n2).map(([name, ...r]) => [name.replace(/ \(.*/, ""), ...r]) }] });
    return { kind: "done" as const, title: t("saved", fileName(out)), text: t("reportDone") };
  };
  const draw = async () => {
    const layer = t(`utilLayer${capital(net)}` as MessageKey);
    await utility({ do: "solve", net, settings: s, draw: layer });
    await onDrawn();
    return { kind: "done" as const, title: t("spaceDrawn"), text: t("spaceDrawnText", layer) };
  };
  const off = !done || busy || !!shift;

  const names = layers.map((l) => l.name);
  const options = (value: string, empty: string) => [["", empty], ...[...new Set(value ? [...names, value] : names)].map((n) => [n, n] as const)] as [string, string][];
  const setCrossing = (i: number, c: Partial<Crossing>) => set({ crossings: g.crossings.map((o, k) => (k === i ? { ...o, ...c } : o)) });
  const source = (
    <div className="ctl sources">
      <Choice label={t("uvNet")} value={net} options={[["sewer", t("utilSewer")], ["storm", t("utilStorm")]]} onChange={(v) => (setNet(v as Net), setStart(null))} />
      <Choice label={t("utilLines")} value={g.layer} options={options(g.layer, t("cadChoose"))} onChange={(layer) => (set({ layer }), setStart(null))} />
      <Choice label={t("utilNames")} value={g.names} options={options(g.names, t("utilNumbered"))} onChange={(names) => set({ names })} />
      {g.crossings.map((c, i) => (
        <fieldset key={i}>
          <Choice label={t("uvCrossing")} value={c.layer} options={options(c.layer, t("cadChoose"))} onChange={(layer) => setCrossing(i, { layer })} />
          <div className="pair">
            <Num label={t("uvCrossingD")} value={c.d} min={0} max={10_000} onChange={(d) => d !== null && setCrossing(i, { d })} />
            <Num label={t("uvCrossingCover")} value={c.cover} min={0} max={50} onChange={(cover) => cover !== null && setCrossing(i, { cover })} />
          </div>
          <button className="link" onClick={() => set({ crossings: g.crossings.filter((_, k) => k !== i) })}>{t("uvCrossingDrop")}</button>
        </fieldset>
      ))}
      {g.crossings.length > 0 && <Num label={t("uvClear")} value={g.clear} min={0} max={10} onChange={(clear) => clear !== null && set({ clear })} />}
      <button onClick={() => set({ crossings: [...g.crossings, { layer: "", d: 150, cover: 1.2 }] })}>{t("uvCrossingAdd")}</button>
    </div>
  );
  const trouble = !g.layer ? "" : fault || (r && !r.solved ? t("utilMissing", formatCount(r.missing)) : "");
  return (
    <Workspace className="utility" name={`PegaXCad+ · ${t("utility")}`} crumbs={[fileName(file).replace(/\.[^.]*$/, ""), t("uvCrumb", title)]} badge={t("uvBadge")} leftLabel={t("uvCriteria")} onClose={onClose}
      actions={<>
        <button disabled={off} onClick={() => act(sheet)}>{t("uvSheet")}</button>
        <button disabled={off} title={t("uvCompareHelp")} onClick={() => act(compare)}>{t("uvCompareButton")}</button>
        <button className="primary" disabled={off} onClick={() => act(draw)}>{t("spaceDraw")}</button>
      </>}
      left={<>
        {!g.layer && <><Sec>{t("uvSource")}</Sec>{source}<p className="hint">{t("utilHint")}</p></>}
        <Sec>{t("utilPipe")}</Sec>
        <div className="ctl">
          <label className="line">{t("uvBore")}
            <select value={bore || ""} onChange={(e) => set({ sizes: e.target.value || utilitySettings(undefined)[net].sizes })}>
              <option value="">{t("uvBoreAuto")}</option>{[...new Set([200, 250, 300, 400, 500, ...(bore ? [bore] : [])])].sort((a, b) => a - b).map((d) => <option key={d} value={d}>Ø{d}</option>)}
            </select>
          </label>
          <label className="line">Manning n
            <select value={g.n} onChange={(e) => set({ n: Number(e.target.value) })}>
              <option value={0.01}>0.010 · {t("uvPlastic")}</option><option value={0.013}>0.013 · {t("uvConcrete")}</option>{![0.01, 0.013].includes(g.n) && <option value={g.n}>{formatExact(g.n)}</option>}
            </select>
          </label>
          <p className="hint">{bore ? t("uvOuter", formatNumber(bore * g.outer, 0), formatExact(g.outer)) : t("uvOuterAuto", formatExact(g.outer))}</p>
        </div>
        <Sec>{t("uvFlow")}</Sec>
        <div className="ctl">
          <Slide label={t("uvHead")} unit="l/s" digits={load % 1 ? 2 : 0} min={0} max={30} high={1e6} step={1} value={load} onChange={(v) => first && set({ nodes: withNode(g.nodes, first, { load: v || null }) })} />
          <Slide label={t("uvAlong")} unit="l/s" digits={g.along % 1 ? 1 : 0} min={0} max={15} high={1e6} step={0.5} value={g.along} onChange={(along) => set({ along })} />
          {done && done.source!.some((v) => v > 0) && <p className="hint">{t(net === "sewer" ? "uvSewage" : "uvRain", n2(done.out!))}</p>}
        </div>
        <Sec>{t("uvCriteria")}</Sec>
        <div className="ctl">
          <Slide label={t("uvMinCover")} unit="m" digits={2} min={0.8} max={2.5} low={0} high={50} step={0.05} value={g.cover} onChange={(cover) => set({ cover })} />
          <Slide label={t("uvMinSlope")} unit="" sign="%" digits={2} min={0.2} max={2} low={0.001} high={100} step={0.05} value={slopes[0] / 10} onChange={(v) => set({ slopes: [v * 10, Math.max(slopes[1], v * 10)] })} />
          {!g.slopes && <p className="hint">{t("uvSlopeTable")}</p>}
          <Slide label={t("uvMinSpeed")} unit="m/s" digits={2} min={0.3} max={1} low={0} high={g.speed[1]} step={0.05} value={g.speed[0]} onChange={(v) => set({ speed: [v, g.speed[1]] })} />
          <Slide label={t("uvMaxSpeed")} unit="m/s" digits={1} min={2} max={5} low={g.speed[0]} high={50} step={0.1} value={g.speed[1]} onChange={(v) => set({ speed: [g.speed[0], v] })} />
          <Slide label={t("uvMaxFill")} unit="" digits={2} min={0.4} max={0.8} low={0.05} high={0.93} step={0.05} value={g.fill / 100} onChange={(v) => set({ fill: Math.round(v * 1e4) / 100 })} />
          <Slide label={t("uvShoreLimit")} unit="m" digits={2} min={1} max={2} low={0} high={10} step={0.05} value={g.shore} onChange={(shore) => set({ shore })} />
          <p className="hint">{t("uvCriteriaNote")}</p>
        </div>
        <button className="auto" disabled={!hand} onClick={() => set({ nodes: g.nodes.flatMap((n) => withNode([n], n.at, { invert: null })), pipes: g.pipes.map((p) => ({ ...p, slope: null })).filter((p) => p.d !== null || p.pump) })}>{t("uvAuto")}</button>
        {g.layer && <details><summary>{t("uvSource")}</summary>{source}</details>}
        <button className="more" onClick={onPanel}>{t("uvPanel")}</button>
      </>}
      right={bill ? <>
        <section><Sec>{t("spaceChecksLive")}</Sec>
          {!checks.length && <Notice kind="good" title={t("uvAllGood")} />}
          {checks.slice(0, SAID).map((c, i) => <Notice key={i} kind={c.kind} title={c.text} />)}
          {checks.length > SAID && <p className="hint">{t("surveyMore", formatCount(checks.length - SAID))}</p>}
        </section>
        <section><Sec>{t("uvBill")}</Sec>
          <Facts rows={[
            [t("utilPipe"), `${n2(bill.lengths.reduce((n, l) => n + l[1], 0))} m`], ...(bill.lengths.length > 1 ? bill.lengths.map(([d, l]): [string, string] => [`– Ø${d}`, `${n2(l)} m`]) : []),
            [t("utilNode"), t("uvManholes", formatCount(bill.manholes!), n2(bill.deep!))], [t("uvCut"), withUnit("volume", bill.cut, 1)],
            g.rock > 0 && [`– ${t("uvSoil", n2(g.rock))}`, withUnit("volume", bill.soil, 1)], g.rock > 0 && [`– ${t("uvRock", n2(g.rock))}`, withUnit("volume", bill.rock, 1)],
            [itemName("sand"), withUnit("volume", bill.sand, 1)], [t("uvFill"), withUnit("volume", bill.fill, 1)], [t("uvShore"), withUnit("area", bill.shore, 1)], [t("uvPaving"), withUnit("area", bill.paving, 1)],
          ]} />
          {hand && <Notice kind="note" title={t("uvHand")} />}
          <p className="hint">{t("uvMethod", n2(g.width), n2(2 * g.side), formatPlain(g.drop * 100, 0))}</p>
        </section>
        {compared && <section><Sec>{t("uvCompare")}</Sec>
          <Facts rows={compared.filter((c) => Math.abs(c.now - c.was) >= 0.005).map((c) => [itemName(c.k), `${signed(c.now - c.was, 2)} ${unitOf(c.k)}`])} />
          {compared.every((c) => Math.abs(c.now - c.was) < 0.005) && <p className="hint">{t("uvSame")}</p>}
          <button className="link" onClick={() => act(agree)}>{t("uvAgree")}</button>
        </section>}
      </> : <p className="hint">{!g.layer ? t("utilHint") : trouble || t("spaceSolving")}</p>}>
      <PlanView label={t("uvPlanLabel")} view={map?.view ?? null} shapes={plan.shapes} notes={plan.notes} dots={plan.dots} grips={busy ? [] : plan.grips}
        onDrag={(id, at) => {
          const n = r?.nodes[Number(id)];
          if (!n) return;
          const from = dragged.current?.id === id ? dragged.current.from : n.at;
          const to: P2 = [Math.round(at[0] * 100) / 100, Math.round(at[1] * 100) / 100];
          dragged.current = { id, from, to };
          setShift([from, to]);
        }}
        onDrop={drop}
        onPick={(p) => {
          const near = r?.nodes.reduce<P2 | null>((b, n) => (!b || Math.hypot(n.at[0] - p[0], n.at[1] - p[1]) < Math.hypot(b[0] - p[0], b[1] - p[1]) ? n.at : b), null);
          if (near && done?.pipes.some((q) => done.nodes[q.from!].at === near)) setStart(near);
        }}>
        <div className="mapkey row pipekeys"><span><i className="newline ok" />{t("uvOk")}</span><span><i className="newline care" />{t("uvCare")}</span><span><i className="newline bad" />{t("uvBad")}</span><span className="soft">{t("uvDragHint")}</span></div>
        <Trouble fault={trouble} code={r && !r.solved ? "site_no_ground" : code} onTerrain={onTerrain} />
      </PlanView>
      {profile && done && <>
        <Diagram title={t("utilProfile")} note={(kx) => t("uvProfileNote", n1(ky / kx))} height={HEIGHT} from={0} to={profile.length} step={0} pad={[50, 58]}>{chart}</Diagram>
        <div className="pipes">
          <table className="grid">
            <thead><tr>{[t("uvLine"), "L (m)", "S (‰)", "Q (l/s)", "V (m/s)", "h/D", t("uvLeastCover"), t("uvState")].map((h) => <th key={h} scope="col">{h}</th>)}</tr></thead>
            <tbody>{done.pipes.slice(0, SHOWN).map((p, i) => (
              <tr key={i}><td>{pipeName(p)}</td><td>{n1(p.length)}</td><td>{n2(p.slope!)}</td><td>{n1(p.q!)}</td><td>{n2(p.v!)}</td><td>{n2(p.fill! / 100)}</td><td>{n2(p.cover!)}</td>
                <td className={gradeOf(p)}>{p.flags!.length ? p.flags!.map((f) => t(`utilFlag${capital(f)}` as MessageKey)).join(", ") : t("uvOk")}</td></tr>
            ))}</tbody>
          </table>
          {done.pipes.length > SHOWN && <p className="hint">{t("surveyMore", formatCount(done.pipes.length - SHOWN))}</p>}
        </div>
      </>}
    </Workspace>
  );
}
