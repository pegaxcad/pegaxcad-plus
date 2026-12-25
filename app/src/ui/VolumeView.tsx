/** Kübaj ekranı: iki yüzey arasında, bir sınırın içinde kesin prizma hacmi ve en kesit kontrolü. */
import { useMemo, useState } from "react";
import { formatNumber, formatSheet, t } from "../i18n";
import { fileName, pickOutput, siteVolume, writeText, type P2, type VolumeResult, type VolumeSettings } from "./api";
import { CutChart, areas, merge, stretchOf } from "./CutChart";
import { csv, Num } from "./form";
import { PlanView, type Heat, type PlanNote, type PlanShape } from "./PlanView";
import { rgbOf } from "./theme";
import { areaText, boxOf, count, Facts, lerp, middle, saveReport, Sec, shapeAt, ShapePick, signed, Slide, Total, Trouble, useActs, useLatest, useShapes, Workspace, type SpaceProps } from "./Workspace";
import { inUnit, signedUnit, unitName, withUnit } from "./units";

/** `pegax_project::VolumeSettings::default` */
export const VOLUME_DEFAULTS: VolumeSettings = { reference: false, level: null, area: { name: "", ring: [] }, step: 10, section: null };
/** İki yöntemin farkı bundan küçükse sonuç uygundur, %. */
const AGREE = 2;
/** Haritanın en koyu rengi, m; büyük farkta yuvarlak değere çıkar. */
const DEEP = 2;
const volume = (v: number) => inUnit("volume", v, 1);
const n1 = (v: number) => formatNumber(v, 1);
const n2 = (v: number) => formatNumber(v, 2);

interface Props extends SpaceProps {
  settings: VolumeSettings | undefined;
  onChange(s: VolumeSettings): void;
  /** arazi çalışmasının sınırı ve karşılaştırması: başlangıç değerleri */
  boundary: P2[];
  compared: boolean;
}

export function VolumeView({ path, revision, settings, onChange, boundary, compared, onClose, onDrawn, onMessage, onTerrain }: Props) {
  const { shapes, more } = useShapes(revision);
  const s: VolumeSettings = { ...VOLUME_DEFAULTS, reference: compared, area: { name: "", ring: boundary }, ...settings };
  const set = (c: Partial<VolumeSettings>) => onChange({ ...s, ...c });
  const [again, setAgain] = useState(0);
  const [busy, act] = useActs(t("volume"), onMessage);
  const ready = s.area.ring.length > 2;
  const { result: r, fault, code, busy: solving } = useLatest(ready ? JSON.stringify([revision, again, s]) : null, () => siteVolume(s));

  const name = s.area.name || (ready ? t("spaceOwn") : "");
  const deep = useMemo(() => (r ? depth(r) : DEEP), [r]);
  const heat = useMemo((): Heat | null => {
    if (!r) return null;
    const [low, zero, high] = ["map-fill", "map-zero", "map-cut"].map((c) => rgbOf(c).map((v) => v * 255));
    return {
      raster: r.diff,
      color: (v) => {
        const [a, b, c] = lerp(zero, v < 0 ? low : high, Math.min(1, Math.abs(v) / deep));
        return [a, b, c, 255];
      },
    };
  }, [r, deep]);
  const plan = useMemo((): { shapes: PlanShape[]; notes: PlanNote[] } => {
    if (!r) {
      return {
        shapes: shapes.map((v) => ({ points: v.ring, closed: true, color: "parcel", width: 1.2, fill: "select", fade: 0.03 })),
        notes: shapes.filter((v) => v.name).map((v) => ({ at: middle(v.ring), text: v.name })),
      };
    }
    return {
      shapes: [
        ...r.mesh.map((e) => ({ points: [[e[0], e[1]], [e[2], e[3]]], color: "text", alpha: 0.09, width: 0.6 })),
        ...r.zero.map((points) => ({ points, color: "text", width: 2 })),
        { points: r.ring, closed: true, color: "select", width: 1.8 },
      ],
      notes: [],
    };
  }, [r, shapes]);
  const rows = useMemo(() => (r ? merge(r.section.ground, r.section.design) : []), [r]);
  const [x0, x1] = r ? [r.section.ends[0][0] + rows[0][0], r.section.ends[0][0] + rows.at(-1)![0]] : [0, 0];
  const diff = (a: number, b: number) => (a > 0 ? (100 * (b - a)) / a : b > 0 ? 100 : 0);
  const off: P2 = r ? [diff(r.cut, r.check.cut), diff(r.fill, r.check.fill)] : [0, 0];
  const agree = off.every((v) => Math.abs(v) <= AGREE);
  const net = r ? r.cut - r.fill : 0;
  const box = boxOf([s.area.ring], 0);

  const checks = (r: VolumeResult, f: (v: number) => string) => [
    [t("volPrism"), f(r.cut), f(r.fill)], [t("volSections", formatNumber(s.step, s.step % 1 ? 1 : 0)), f(r.check.cut), f(r.check.fill)],
    [t("volDiff"), ...off.map((v) => `${signed(v, 2)} %`)],
  ];
  const facts = (r: VolumeResult): [string, string][] => [
    [t("volCutArea"), areaText(r.cutArea)], [t("volFillArea"), areaText(r.fillArea)], [t("volTotal"), areaText(r.covered)], [t("volBalanced"), `≈ ${n2(r.balanced)} m`],
  ];
  const report = (r: VolumeResult) => saveReport(path, "kubaj", t("volReport", name), [
    { kind: "heading", text: t("volInputs") },
    { kind: "rows", rows: [[t("volGround"), t("volGroundNote", count(r.points), formatNumber(r.angle, 1))], [t("volDesign"), r.surface ? t("volSurface") : t("volPlatform", signed(r.level, 2))], [t("volBoundary"), `${name} · ${areaText(r.area)}`], [t("volMethod"), t("volMethodName")]] },
    { kind: "heading", text: t("spaceResults") },
    { kind: "rows", rows: [[t("spaceCut"), withUnit("volume", r.cut, 1)], [t("spaceFill"), withUnit("volume", r.fill, 1)], [t("volNet"), signedUnit("volume", net, 1)], ...facts(r)] },
    { kind: "heading", text: t("volCheck") },
    { kind: "table", head: [t("volMethod"), `${t("spaceCut")} ${unitName("volume")}`, `${t("spaceFill")} ${unitName("volume")}`], rows: checks(r, volume) },
    { kind: "text", text: t("volNatural") },
    { kind: "heading", text: t("volSection") + ` · N = ${formatNumber(r.section.at, 3)}` },
    { kind: "rows", rows: [[t("volSectionCut"), areaText(r.section.cut)], [t("volSectionFill"), areaText(r.section.fill)]] },
    { kind: "figure", height: 55, stretch: stretchOf(rows), shapes: [
      ...areas(rows, 1).map((points) => ({ points, fill: rgbInt("accent") })), ...areas(rows, -1).map((points) => ({ points, fill: rgbInt("fill-bright") })),
      { points: r.section.ground, color: 0, width: 0.35 }, { points: r.section.design, color: rgbInt("fill"), width: 0.35 },
    ] },
  ]);
  const sheet = async (r: VolumeResult) => {
    const file = await pickOutput(path, "kubaj", ["csv"]);
    if (!file) return null;
    const f = (v: number, d = 2) => formatSheet(v, d);
    await writeText(file, csv([
      [t("volBoundary"), name], [t("volDesign"), r.surface ? t("volSurface") : f(r.level)], [],
      ["", `${t("spaceCut")} (m³)`, `${t("spaceFill")} (m³)`], [t("volPrism"), f(r.cut), f(r.fill)], [t("volSections", f(s.step, 1)), f(r.check.cut), f(r.check.fill)], [t("volNet"), f(net)], [],
      ["", "m²"], [t("volCutArea"), f(r.cutArea)], [t("volFillArea"), f(r.fillArea)], [t("volTotal"), f(r.covered)], [`${t("volBalanced")} (m)`, f(r.balanced)], [],
      [t("volSection"), f(r.section.at, 3)], [t("volDistance"), t("volGround"), t("volDesign")], ...rows.map((v) => [f(v[0], 3), Number.isNaN(v[1]) ? "" : f(v[1], 3), Number.isNaN(v[2]) ? "" : f(v[2], 3)]),
    ]));
    return { kind: "done" as const, title: t("saved", fileName(file)), text: t("surveyReportText") };
  };
  const draw = async (r: VolumeResult) => {
    await siteVolume(s, { layer: t("volLayer"), lines: [name, `${t("spaceCut")} ${withUnit("volume", r.cut, 1)}`, `${t("spaceFill")} ${withUnit("volume", r.fill, 1)}`] });
    await onDrawn();
    return { kind: "done" as const, title: t("spaceDrawn"), text: t("spaceDrawnText", t("volLayer")) };
  };
  const off0 = !r || busy;

  return (
    <Workspace name={t("volume")} crumbs={[fileName(path), t("menuCalc"), <b key="n">{name || t("volNew")}</b>]} onClose={onClose} leftLabel={t("volInputs")} wide
      actions={<>
        <button disabled={off0} onClick={() => act(() => report(r!))}>{t("spaceReport")}</button>
        <button disabled={off0} onClick={() => act(() => sheet(r!))}>{t("spaceSheet")}</button>
        <button disabled={off0} onClick={() => act(() => draw(r!))}>{t("spaceDraw")}</button>
      </>}
      left={<>
        <Sec>{t("volInputs")}</Sec>
        <div className="ctl"><b><i className="num">1</i>{t("volGround")}</b>
          {r ? <p>{t("volPoints", count(r.points))}<br />{t("volAngle")} <span className="mono">{formatNumber(r.angle, 1)}°</span></p> : <p>{t("volGroundHint")}</p>}
          <button onClick={onTerrain}>{t("spaceTerrain")}</button>
        </div>
        <div className="ctl"><b><i className="num">2</i>{t("volDesign")}</b>
          <select aria-label={t("volDesign")} value={s.reference ? "surface" : "level"} onChange={(e) => set({ reference: e.target.value === "surface" })}>
            <option value="level">{t("volFlat")}</option><option value="surface">{t("volCompared")}</option>
          </select>
          {s.reference ? <p>{r && (r.surface ? t("volSurface") : t("volPlatform", signed(r.level, 2)))}</p> : <>
            <Slide label={t("volLevel")} unit="m" digits={2} value={s.level ?? r?.level ?? 0} min={Math.floor((r?.balanced ?? 0) - 5)} max={Math.ceil((r?.balanced ?? 0) + 5)} low={-1e4} high={1e4} step={0.05} onChange={(level) => set({ level })} />
            <button disabled={!r || Math.abs(r.level - r.balanced) < 0.005} onClick={() => set({ level: Math.round(r!.balanced * 100) / 100 })}>{t("volToBalanced")}</button>
          </>}
          <p>{t("volNoSlopes")}</p>
        </div>
        <div className="ctl"><b><i className="num">3</i>{t("volBoundary")}</b>
          <ShapePick label={t("volBoundary")} shapes={shapes} value={s.area} onChange={(area) => set({ area, section: null })} />
          <p>{r ? <>{t("spaceArea")} <span className="mono">{areaText(r.area)}</span></> : t("spacePick")}{more && ` ${t("spaceMore")}`}</p>
        </div>
        <div className="ctl"><b><i className="num">4</i>{t("volMethod")}</b>
          <span>{t("volMethodName")}</span>
          <Num label={t("volStep")} value={s.step} min={0.1} max={1000} onChange={(step) => step && set({ step })} />
          {r && <p>{t("volCount", count(r.check.count))}</p>}
        </div>
        <button className="primary" disabled={!ready || solving} onClick={() => setAgain((n) => n + 1)}>{t("volAgain")}</button>
        <p className="hint">{t("volNatural")}</p>
      </>}
      right={r ? <>
        <Sec>{t("volResults")}</Sec>
        <div className="totals"><Total kind="cut" label={t("spaceCut")} value={volume(r.cut)} unit={unitName("volume")} /><Total kind="fill" label={t("spaceFill")} value={volume(r.fill)} unit={unitName("volume")} /></div>
        <div className="ctl net"><span>{t("volNet")} <b>{signedUnit("volume", net, 1)}</b> {t(net >= 0 ? "volSpare" : "volShort")}</span></div>
        <Facts rows={facts(r).map(([a, b], i) => [a, b, i === 3 ? "picked" : undefined])} />
        <section>
          <Sec>{t("volCheck")}</Sec>
          <table className="grid"><thead><tr><th>{t("volMethod")}</th><th>{t("spaceCut")} {unitName("volume")}</th><th>{t("spaceFill")} {unitName("volume")}</th></tr></thead>
            <tbody>{checks(r, volume).map((c, i) => <tr key={i}>{c.map((v, k) => <td key={k} className={i === 2 && k ? (Math.abs(off[k - 1]) <= AGREE ? "good" : "bad") : undefined}>{v}</td>)}</tr>)}</tbody></table>
          <p className="hint">{t(agree ? "volAgree" : "volDisagree", AGREE)}</p>
        </section>
        {r.covered < r.area * 0.9999 && <div className="notes care">{t("volUncovered", areaText(r.area - r.covered, 1))}</div>}
        <p className="hint rule">{r.surface ? t("volBalancedOnly") : t("volBalancedNote", signed(r.balanced - r.level, 2))}</p>
      </> : <p className="hint">{t(ready ? "spaceSolving" : "spacePick")}</p>}>
      <PlanView label={t("volPlan")} view={r ? boxOf([r.ring]) : boxOf(shapes.map((v) => v.ring))} heat={heat} shapes={plan.shapes} notes={plan.notes}
        grips={r ? [{ id: "a", kind: "row", at: r.section.at, letter: "A", color: "text" }] : []}
        onDrag={(_, [, y]) => box && set({ section: Math.min(box[3], Math.max(box[1], y)) })}
        onPick={(p) => {
          const v = shapeAt(shapes, p);
          if (v && !r) set({ area: { name: v.name, ring: v.ring }, section: null });
        }}>
        {r && (
          <div className="mapkey">
            <b>{t(r.surface ? "volKeySurface" : "volKey")}</b>
            <div className="ramp" />
            <p className="ends mono"><span>−{n1(deep)} m</span><span>0</span><span>+{n1(deep)} m</span></p>
            <p className="ends"><span>{t("spaceFill")}</span><span>{t("spaceCut")}</span></p>
            <p><i className="zero" />{t("volZero")}</p>
            <p><i className="dashed" />{t("volSection")}</p>
          </div>
        )}
        <Trouble fault={fault} code={code} onTerrain={onTerrain} />
      </PlanView>
      {r && (
        <CutChart label={t("volSection")} rows={rows} height={190} designColor="level" ends={[`E ${formatNumber(x0, 2)}`, `${formatNumber(x1 - x0, 2)} m`, `E ${formatNumber(x1, 2)}`]}
          note={r.surface ? undefined : t("volLine", signed(r.level, 2))}
          head={(k) => <><b>{t("volSection")}</b><span className="mono">N = {formatNumber(r.section.at, 3)}</span><span>{t("volSectionCut")} <b className="mono cuttext">{areaText(r.section.cut)}</b></span><span>{t("volSectionFill")} <b className="mono filltext">{areaText(r.section.fill)}</b></span><span className="end">{t("volStretch", formatNumber(k, k < 10 ? 1 : 0))}</span></>} />
      )}
    </Workspace>
  );
}

/** Haritanın uç değeri: farkların çoğunu (%98) kapsayan yuvarlak değer. */
function depth(r: VolumeResult): number {
  const v = merge(r.section.ground, r.section.design).map((q) => Math.abs(q[1] - q[2])).filter((q) => !Number.isNaN(q)).sort((a, b) => a - b);
  const top = v[Math.floor(v.length * 0.98)] ?? 0;
  return [2, 5, 10, 20, 50, 100].find((d) => d >= top) ?? 200;
}
export const rgbInt = (name: string) => rgbOf(name).reduce((n, v) => n * 256 + Math.round(v * 255), 0);
