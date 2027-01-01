import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import type { Layer } from "../drawing/wire";
import { formatCount, formatNumber, t, type MessageKey } from "../i18n";
import {
  errorText, utility, type GravitySettings, type P2, type Section, type UtilityNet, type UtilityNodeEdit, type UtilityPipe, type UtilityProfile, type UtilityResult,
  type UtilitySettings, type WaterSettings,
} from "./api";
import { Check, Choice, Field, Num, Text } from "./form";
import { useParts } from "./jobs";
import { SectionChart } from "./SectionChart";

/** `pegax_project::UtilitySettings::default`; dış çap ve düşü dışında: onların Rust varsayılanı bu alanlar yokken kaydedilmiş projeyi olduğu gibi okur */
const GRAVITY: GravitySettings = {
  layer: "", names: "", spacing: 0, sizes: "300 400 500 600 700 800 900 1000 1200 1400 1600 1800 2000", fill: 50, speed: [0.5, 3.5], cover: 2.7, depth: 6, n: 0.013, slopes: null, population: 0, perHead: 100, industry: 0, area: 0,
  rain: "", entry: 5, runoff: 0.6, basins: "", along: 0,
  side: 0.3, bed: 0.1, width: 0.8, sand: 0.3, rock: 2.5, shore: 1.5, paving: 0.5, outer: 1.13, drop: 0.02, crossings: [], clear: 0.3, agreed: null, nodes: [], pipes: [],
};
export const UTILITY_DEFAULTS: UtilitySettings = {
  sewer: GRAVITY,
  storm: { ...GRAVITY, fill: 80, cover: 1.2, speed: [0.5, 5] },
  water: { layer: "", names: "", sizes: "100 125 150 200 250 300 350 400 500 600 800 1000", darcy: false, rough: 130, population: 0, perHead: 125, peak: 2.25, pressure: [20, 60], speed: 2, cover: 1, side: 0.3, bed: 0.1, nodes: [], pipes: [] },
};
export const utilitySettings = (given: UtilitySettings | undefined): UtilitySettings => ({
  sewer: { ...UTILITY_DEFAULTS.sewer, ...given?.sewer }, storm: { ...UTILITY_DEFAULTS.storm, ...given?.storm }, water: { ...UTILITY_DEFAULTS.water, ...given?.water },
});
const NETS = ["sewer", "storm", "water"] as const;
/** elle verilen değerin yeri, m (`utility.rs` › `SAME`) */
const SAME = 0.05;
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const gap = (a: P2, b: P2) => Math.hypot(a[0] - b[0], a[1] - b[1]);

export const find = <T extends { at: P2 }>(list: readonly T[], at: P2) => list.find((e) => gap(e.at, at) <= SAME);
/** Bacaya elle verilen değer; hepsi boşalınca kayıt kalkar. */
export function withNode(list: readonly UtilityNodeEdit[], at: P2, c: Partial<UtilityNodeEdit>): UtilityNodeEdit[] {
  const old = find(list, at);
  const e: UtilityNodeEdit = { ...(old ?? { ground: null, load: null, outlet: false, head: null, invert: null }), ...c, at };
  const kept = e.ground !== null || e.load !== null || e.outlet || e.head !== null || (e.invert ?? null) !== null;
  return [...list.filter((o) => o !== old), ...(kept ? [e] : [])];
}

/** Çıkışa en uzak uç baca: ana hattın başı. */
export function headOf(r: UtilityResult): P2 | null {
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

interface Props {
  /** boy kesitin yeri */
  dock: HTMLElement | null;
  layers: readonly Layer[];
  /** çizim ya da arazi değişince boy kesit yenilenir */
  revision: number;
  results: unknown;
  /** planda seçilen baca ya da boru */
  thing: { net: UtilityNet; at: P2 } | null;
  settings: UtilitySettings | undefined;
  onChange(s: UtilitySettings): void;
}

/** Ayarlar kutusu ve boy kesit penceresi. Öteki işler akıştır (`flows/network.ts`), baca ve borunun değerleri Özellikler'dedir. */
export function UtilityPanel({ dock, layers, revision, results, thing, settings: given, onChange }: Props) {
  const s = utilitySettings(given);
  const on = useParts("utility");
  const [net, setNet] = useState<UtilityNet>(thing?.net ?? NETS.find((n) => s[n].layer) ?? "sewer");
  useEffect(() => void (thing && setNet(thing.net)), [thing?.net]);
  const [profile, setProfile] = useState<UtilityProfile | null>(null);
  const [fault, setFault] = useState("");
  const g = net === "water" ? null : s[net];
  const w = s.water;
  const own = s[net];
  const set = (c: Partial<GravitySettings> | Partial<WaterSettings>) => onChange({ ...s, [net]: { ...own, ...c } });
  // boy kesit, seçilen bacadan (seçim yoksa en uzak uçtan) çıkışa
  const input = JSON.stringify([net, revision, own, thing?.net === net ? thing.at : null]);
  useEffect(() => {
    if (!on("profile") || net === "water" || !own.layer) return setProfile(null);
    let live = true;
    void (async () => {
      try {
        const r = await utility<UtilityResult>({ do: "solve", net, settings: s, draw: null });
        const near = thing?.net === net ? (find(r.nodes, thing.at)?.at ?? (() => { const p = find(r.pipes, thing.at); return p && r.nodes[p.from ?? p.ends[0]].at; })()) : undefined;
        const from = r.solved ? (near ?? headOf(r)) : null;
        const p = from && (await utility<UtilityProfile>({ do: "profile", net, settings: s, from, draw: null }));
        if (live) setProfile(p), setFault(r.fault ? errorText(r.fault) : from ? "" : t("utilMissing", formatCount(r.missing)));
      } catch (e) {
        if (live) setProfile(null), setFault(errorText(e));
      }
    })();
    return () => void (live = false);
  }, [on("profile"), input, results]);

  // ayarlar değiştikçe şebekenin bugünkü hali
  const [now, setNow] = useState<UtilityResult | null>(null);
  useEffect(() => {
    if (!on("settings") || !own.layer) return setNow(null);
    let live = true;
    utility<UtilityResult>({ do: "solve", net, settings: s, draw: null }).then((r) => live && setNow(r), () => live && setNow(null));
    return () => void (live = false);
  }, [on("settings"), input, results]);

  const names = layers.map((l) => l.name);
  /** Kayıtlı katman çizimde yoksa da görünür. */
  const layer = (label: MessageKey, value: string, empty: MessageKey, change: (v: string) => void) => (
    <Choice label={t(label)} value={value} options={[["", t(empty)], ...[...new Set(value ? [...names, value] : names)].map((n) => [n, n] as const)]} onChange={change} />
  );
  const number = (label: MessageKey, value: number, min: number, max: number, change: (v: number) => void, list?: readonly number[]) => (
    <Num label={t(label)} value={value} min={min} max={max} list={list} onChange={(v) => v !== null && change(v)} />
  );
  const section = useMemo(() => profile && chart(profile), [profile]);

  const trench = (
    <div className="pair">
      {number("utilSide", own.side, 0, 10, (side) => set({ side }))}
      {number("utilBed", own.bed, 0, 10, (bed) => set({ bed }))}
    </div>
  );

  return (
    <section className="jobform survey" aria-label={t("utility")}>
      <div className="tabs" role="group" aria-label={t("utility")}>
        {NETS.filter((v) => on("settings") || v !== "water").map((v) => (
          <button key={v} aria-pressed={net === v} onClick={() => setNet(v)}>{t(`util${capital(v)}` as MessageKey)}</button>
        ))}
      </div>
      {on("settings") && <>
      <div className="pair">
        {layer("utilLines", own.layer, "cadChoose", (layer) => set({ layer }))}
        {layer(g ? "utilNames" : "utilJunctions", own.names, "utilNumbered", (names) => set({ names }))}
      </div>
      {!own.layer && <p className="hint">{t("utilHint")}</p>}
      {now && <p className="hint" role="status">{now.fault ? errorText(now.fault) : !now.solved ? t("utilMissing", formatCount(now.missing)) : t(net === "water" ? "utilTotalWater" : "utilTotal", formatCount(now.pipes.length), formatNumber(now.bill!.lengths.reduce((n, l) => n + l[1], 0), 2), formatNumber(now.out!, 2))}</p>}

      {net === "sewer" && g && (
        <div className="pair">
          {number("utilPopulation", g.population, 0, 1e8, (population) => set({ population }))}
          {number("utilPerHead", g.perHead, 0, 1000, (perHead) => set({ perHead }))}
          {number("utilIndustry", g.industry, 0, 1e6, (industry) => set({ industry }))}
          {number("utilArea", g.area, 0, 1e6, (area) => set({ area }))}
        </div>
      )}
      {net === "storm" && g && (
        <>
          <Field label={t("utilRain")} title={t("utilRainHelp")}>
            <textarea rows={4} spellCheck={false} wrap="off" value={g.rain} placeholder={t("utilRainExample")} onChange={(e) => set({ rain: e.target.value })} />
          </Field>
          <p className="hint">{t("utilRainHelp")}</p>
          <div className="pair">
            {layer("utilBasins", g.basins, "utilNoBasins", (basins) => set({ basins }))}
            {!g.basins && number("utilBasinArea", g.area, 0, 1e6, (area) => set({ area }))}
            {number("utilRunoff", g.runoff, 0, 1, (runoff) => set({ runoff }), [0.3, 0.5, 0.6, 0.8, 0.9])}
            {number("utilEntry", g.entry, 0.1, 1440, (entry) => set({ entry }), [5, 10, 15])}
          </div>
        </>
      )}
      {g && (
        <details>
          <summary>{t("utilRules")}</summary>
          <Text label={t("utilSizes")} value={g.sizes} onChange={(sizes) => set({ sizes })} />
          <div className="pair">
            {number("utilFill", g.fill, 5, 93, (fill) => set({ fill }))}
            {number("utilManning", g.n, 0.005, 0.1, (n) => set({ n }), [0.009, 0.011, 0.012, 0.013])}
            {number("utilSlow", g.speed[0], 0, 49, (v) => set({ speed: [v, g.speed[1]] }))}
            {number("utilFast", g.speed[1], 0.1, 50, (v) => set({ speed: [g.speed[0], v] }))}
            {number("utilCover", g.cover, 0, 50, (cover) => set({ cover }))}
            {number("utilDeepest", g.depth, 0.1, 100, (depth) => set({ depth }))}
            {number("utilSpacing", g.spacing, 0, 1e4, (spacing) => set({ spacing }), [0, 50, 60, 70, 100])}
          </div>
          <Check label={t("utilSlopeTable")} title={t("utilSlopeHelp")} value={!g.slopes} onChange={(on) => set({ slopes: on ? null : [3, 60] })} />
          {g.slopes && (
            <div className="pair">
              {number("utilLeast", g.slopes[0], 0.01, 1000, (v) => set({ slopes: [v, g.slopes![1]] }))}
              {number("utilMost", g.slopes[1], 0.01, 1000, (v) => set({ slopes: [g.slopes![0], v] }))}
            </div>
          )}
          {trench}
          <div className="pair">
            {number("utilWidth", g.width, 0, 10, (width) => set({ width }))}
            {number("utilSand", g.sand, 0, 10, (sand) => set({ sand }))}
            {number("utilRock", g.rock, 0, 100, (rock) => set({ rock }))}
            {number("utilShore", g.shore, 0, 10, (shore) => set({ shore }))}
            {number("utilPaving", g.paving, 0, 10, (paving) => set({ paving }))}
            {number("utilOuter", g.outer, 1, 2, (outer) => set({ outer }), [1, 1.13, 1.2])}
            {number("utilDrop", g.drop, 0, 2, (drop) => set({ drop }), [0, 0.02, 0.05])}
            {number("utilAlong", g.along, 0, 1e6, (along) => set({ along }))}
          </div>
        </details>
      )}
      {net === "water" && (
        <>
          <div className="pair">
            {number("utilPopulation", w.population, 0, 1e8, (population) => set({ population }))}
            {number("utilPerHead", w.perHead, 0, 1000, (perHead) => set({ perHead }))}
            {number("utilPeak", w.peak, 0.1, 20, (peak) => set({ peak }), [1.5, 2.25, 3])}
          </div>
          <details>
            <summary>{t("utilRules")}</summary>
            <Text label={t("utilSizes")} value={w.sizes} onChange={(sizes) => set({ sizes })} />
            <Choice label={t("utilLaw")} value={w.darcy ? "dw" : "hw"} options={[["hw", "Hazen–Williams"], ["dw", "Darcy–Weisbach"]]} onChange={(v) => set({ darcy: v === "dw", rough: v === "dw" ? 0.1 : 130 })} />
            <div className="pair">
              {w.darcy ? number("utilRough", w.rough, 1e-5, 50, (rough) => set({ rough }), [0.0015, 0.1, 0.25, 1.5]) : number("utilC", w.rough, 20, 200, (rough) => set({ rough }), [100, 120, 130, 140, 150])}
              {number("utilFast", w.speed, 0.1, 20, (speed) => set({ speed }))}
              {number("utilLow", w.pressure[0], 0, 1000, (v) => set({ pressure: [v, w.pressure[1]] }))}
              {number("utilHigh", w.pressure[1], 0, 1000, (v) => set({ pressure: [w.pressure[0], v] }))}
              {number("utilCover", w.cover, 0, 50, (cover) => set({ cover }))}
            </div>
            {trench}
          </details>
        </>
      )}
      </>}
      {fault && on("profile") && <p className="warn" role="status">{fault}</p>}
      {on("profile") && profile && <p className="hint">{profile.nodes[0]?.name} – {profile.nodes[profile.nodes.length - 1]?.name}</p>}
      {on("profile") && dock && section && profile && createPortal(
        <SectionChart title={`${t("utilProfile")}: ${profile.nodes[0]?.name ?? ""} – ${profile.nodes[profile.nodes.length - 1]?.name ?? ""}`} section={section.section} labels={[t("utilSurface"), t("utilInvert")]}
          third={{ label: t("utilCrown"), ...section.crown }} onHover={() => {}} />, dock)}
    </section>
  );
}

function chart(p: UtilityProfile): { section: Section; crown: { d: Float64Array; z: Float64Array } } {
  const at = Float64Array.from(p.pipes.flatMap((q) => q.s));
  const lines = (up: 0 | 1) => Float64Array.from(p.pipes.flatMap((q) => [q.up + up * q.d, q.down + up * q.d]));
  return {
    section: { d: Float64Array.from(p.ground, (v) => v[0]), z: Float64Array.from(p.ground, (v) => v[1]), referenceD: at, reference: lines(0), breaks: Float64Array.from(p.nodes, (n) => n.s) } as Section,
    crown: { d: at, z: lines(1) },
  };
}
