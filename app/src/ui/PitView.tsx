/** Temel kazısı ekranı: çalışma boşluğu, şev, berm; plan, iki kesit, zemin sınıflarına göre hacim. */
import { useMemo } from "react";
import { formatExact, formatNumber, formatSheet, t } from "../i18n";
import { fileName, pickOutput, pickPdfPath, showOutput, sitePit, siteSections, writeText, type Area, type P2, type PitResult, type PitSettings, type PlotSettings, type Soil } from "./api";
import { CutChart, areas } from "./CutChart";
import { Check, csv, Num, Text } from "./form";
import { PlanView, type PlanNote, type PlanShape } from "./PlanView";
import { PLOT_DEFAULTS, plotWords, today } from "./PlotPanel";
import { areaText, boxOf, Facts, middle, Notice, Ratio, saveReport, Sec, shapeAt, ShapePick, sidesOf, Slide, Total, Trouble, useActs, useLatest, useShapes, Workspace, type SpaceProps } from "./Workspace";
import { rgbInt } from "./VolumeView";
import { withUnit } from "./units";

const NONE: Area = { name: "", ring: [] };
const soils = (): Soil[] => [{ name: t("pitTopsoil"), to: 0.3, swell: 1.25 }, { name: t("pitEarth"), to: 2.5, swell: 1.25 }, { name: t("pitRock"), to: null, swell: 1.5 }];
/** `pegax_project::PitSettings::default`; sınıf adları dilden */
export const pitDefaults = (): PitSettings => ({
  foundation: NONE, parcel: NONE, level: null, lean: 0.1, gap: 1, slope: 1, berm: true, bermHeight: 2.5, bermWidth: 1.5, upper: 1.5, borehole: "", soils: soils(), sections: [null, null], interval: 5,
});
const SLOPES = [0.5, 1, 1.5, 2];
const n1 = (v: number) => formatNumber(v, 1);
const n2 = (v: number) => formatNumber(v, 2);
/** Kenarın dışa bakan yönü (doğudan saat yönünün tersine derece) → adı. */
const SIDES = ["north", "northEast", "east", "southEast", "south", "southWest", "west", "northWest"] as const;
const sideOf = (deg: number) => t(`side_${SIDES[((Math.round((90 - deg) / 45) % 8) + 8) % 8]}`);

interface Props extends SpaceProps {
  settings: PitSettings | undefined;
  onChange(s: PitSettings): void;
  /** paftanın ayarları (antet) ve koordinat sistemi */
  plot: PlotSettings | undefined;
  system: string;
}

export function PitView({ path, revision, settings, onChange, plot, system, onClose, onDrawn, onMessage, onTerrain }: Props) {
  const { shapes, more } = useShapes(revision);
  const s: PitSettings = { ...pitDefaults(), ...settings };
  const set = (c: Partial<PitSettings>) => onChange({ ...s, ...c });
  const [busy, act] = useActs(t("pit"), onMessage);
  const ready = s.foundation.ring.length > 2;
  const { result: r, fault, code } = useLatest(ready ? JSON.stringify([revision, s]) : null, () => sitePit(s));
  const name = s.foundation.name;
  const sides = sidesOf(s.foundation.ring);
  const size = ready ? (sides ? `${n2(sides[0])} × ${n2(sides[1])} m` : t("pitCorners", s.foundation.ring.length)) : "";
  const parcelSides = sidesOf(s.parcel.ring);
  const f = boxOf([s.foundation.ring], 0);
  // kesit hatları planın içinde kalır
  const cut = (k: 0 | 1, v: number) => {
    if (!r) return;
    const at = Math.min(r.view[3 - k], Math.max(r.view[1 - k], v));
    set({ sections: k ? [s.sections[0], at] : [at, s.sections[1]] });
  };
  const soil = (i: number, c: Partial<Soil>) => set({ soils: s.soils.map((v, k) => (k === i ? { ...v, ...c } : v)) });
  const depths = s.soils.map((v, i) => {
    const from = i ? (s.soils[i - 1].to ?? 0) : 0;
    return `${v.name} (${v.to === null ? t("pitBelow", formatExact(from)) : `${formatExact(from)}–${formatExact(v.to)} m`})`;
  });
  const moved = r ? r.soils.reduce((a, v, i) => a + v * (s.soils[i]?.swell ?? 1), 0) : 0;
  // zemin seviyesi en alttakinin üstünde kaldıkça sürgü bütün sığ kazıları kapsar
  const top = r ? r.bottom + s.lean + r.depth[1] : 0;

  const plan = useMemo((): { shapes: PlanShape[]; notes: PlanNote[] } => {
    if (!r) return { shapes: shapes.map((v) => ({ points: v.ring, closed: true, color: "parcel", width: 1.2, fill: "select", fade: 0.03 })), notes: shapes.filter((v) => v.name).map((v) => ({ at: middle(v.ring), text: v.name })) };
    const major = (z: number) => Math.abs(z / (5 * r.contours.interval) - Math.round(z / (5 * r.contours.interval))) < 1e-6;
    const labelled = new Set<number>();
    const crossed = r.over.flatMap((o) => {
      const p = s.parcel.ring;
      return [[p[o.edge], p[(o.edge + 1) % p.length]]];
    });
    return {
      shapes: [
        ...r.contours.lines.map((l) => ({ points: l.points, color: major(l.z) ? "contour" : "contour-minor", width: major(l.z) ? 1.2 : 0.8 })),
        ...(s.parcel.ring.length ? [{ points: s.parcel.ring, closed: true, color: "parcel", width: 1.4, dash: [10, 4] }] : []),
        ...r.mouth.map((points) => ({ points, color: "accent", width: 1.6, fill: "accent", fade: 0.07 })),
        ...r.hatch.map((points) => ({ points, color: "slope-hatch", width: 0.9 })),
        ...r.berms.map((points) => ({ points, color: "cut-text", width: 1 })),
        { points: r.base, closed: true, color: "select", width: 1.3, fill: "select", fade: 0.06 },
        { points: s.foundation.ring, closed: true, color: "text-menu", width: 1.2, dash: [4, 3] },
        ...crossed.map((points) => ({ points, color: "outside", width: 4 })),
      ],
      notes: [
        ...r.contours.lines.filter((l) => major(l.z) && l.points.length > 4 && !labelled.has(l.z) && labelled.add(l.z)).map((l) => ({ at: l.points[Math.floor(l.points.length / 8)], text: formatExact(l.z), color: "contour-text", mono: true, size: 10 })),
        { at: middle(s.foundation.ring), text: `${name || t("pitFoundation")} ${sides ? `${n2(sides[0])} × ${n2(sides[1])}` : ""}`.trim(), dy: -14 },
        ...(s.parcel.ring.length ? [{ at: [boxOf([s.parcel.ring], 0)![0], boxOf([s.parcel.ring], 0)![3]] as P2, text: `${t("pitParcel")} ${s.parcel.name}${parcelSides ? ` ${n2(parcelSides[0])} × ${n2(parcelSides[1])} m` : ""}`, color: "parcel", size: 10, dy: -9, start: true }] : []),
      ],
    };
  }, [r, shapes]);

  const facts = (r: PitResult): [string, string][] => [
    [t("pitBaseArea"), areaText(r.baseArea)], [t("pitTopArea"), areaText(r.topArea)], [t("pitDepth"), `${n2(r.depth[0])} – ${n2(r.depth[1])} m`],
    ...(s.berm ? [[t("pitBermLength"), `${n1(r.bermLength)} m`] as [string, string]] : []),
  ];
  const overText = (o: PitResult["over"][number]) => [t("pitOver", sideOf(o.facing), n2(o.distance)), t("pitOverHint", n1(o.length))];
  const inputs = (r: PitResult): [string, string][] => [
    [t("pitFoundation"), `${name} ${size}`.trim()], [t("pitLevel"), `${n2(r.level)} m`], [t("pitLean"), `${n2(s.lean)} m`], [t("pitGap"), `${n2(s.gap)} m`], [t("pitBottom"), `${n2(r.bottom)} m`],
    [t("pitSlope1"), `${formatExact(s.slope)} : 1`], ...(s.berm ? [[t("pitBerm"), t("pitBermText", n2(s.bermHeight), n2(s.bermWidth))], [t("pitSlope2"), `${formatExact(s.upper)} : 1`]] as [string, string][] : []),
  ];
  const report = (r: PitResult) => saveReport(path, "kazi", `${t("pitPlan")} · ${name || size}`, [
    { kind: "heading", text: t("pitParameters") }, { kind: "rows", rows: inputs(r) },
    { kind: "heading", text: t("spaceResults") }, { kind: "rows", rows: [[t("pitTotal"), withUnit("volume", r.volume, 1)], ...facts(r)] },
    { kind: "heading", text: classes }, { kind: "table", head: [t("pitClass"), t("pitInPlace"), t("pitSwell"), t("pitLoose")], rows: r.soils.map((v, i) => [depths[i], n1(v), formatExact(s.soils[i].swell), n1(v * s.soils[i].swell)]) },
    { kind: "rows", rows: [[t("pitMoved"), withUnit("volume", moved, 1)]] },
    { kind: "heading", text: t("spaceChecks") }, { kind: "text", text: r.over.length ? r.over.map((o) => overText(o).join(". ")).join("\n") : t(s.parcel.ring.length ? "pitInside" : "pitNoParcel") },
    ...r.sections.flatMap((c, k) => [
      { kind: "heading" as const, text: `${t(k ? "pitSectionB" : "pitSectionA")} · ${k ? "E" : "N"} = ${n2(r.at[k])}` },
      { kind: "figure" as const, height: 60, stretch: 1, shapes: [...areas(c.rows, 1).map((points) => ({ points, fill: rgbInt("cut-text") })), { points: c.rows.map((v): P2 => [v[0], v[1]]), color: 0, width: 0.35 }, { points: c.rows.map((v): P2 => [v[0], v[2]]), color: rgbInt("slope-hatch"), width: 0.35 }] },
    ]),
    { kind: "text", text: t("pitMethod", n2(r.cell)) },
  ]);
  const sheet = async (r: PitResult) => {
    const file = await pickOutput(path, "kazi", ["csv"]);
    if (!file) return null;
    const v = (x: number, d = 2) => formatSheet(x, d);
    await writeText(file, csv([
      ...inputs(r), [], [t("pitTotal"), v(r.volume)], [t("pitBaseArea"), v(r.baseArea)], [t("pitTopArea"), v(r.topArea)], [],
      [t("pitClass"), t("pitInPlace"), t("pitSwell"), t("pitLoose")], ...r.soils.map((q, i) => [depths[i], v(q), v(s.soils[i].swell), v(q * s.soils[i].swell)]), [t("pitMoved"), "", "", v(moved)],
    ]));
    return { kind: "done" as const, title: t("saved", fileName(file)), text: t("surveyReportText") };
  };
  const sections = async () => {
    const file = await pickPdfPath(path, "kazi-kesitleri");
    if (!file) return null;
    const sheet = { ...PLOT_DEFAULTS, ...plot };
    const done = await siteSections(s, { ...sheet, title: sheet.title || t("pitPlan"), date: sheet.date || today() }, plotWords(system), file);
    if (localStorage.getItem("ciktiyiAc") !== "0") await showOutput(file).catch(() => {});
    return { kind: "done" as const, title: t("saved", fileName(file)), text: t("pitSetDone", done.sections, done.pages) + (done.large ? ` ${t("pitSetLarge", done.large)}` : "") };
  };
  const draw = async (r: PitResult) => {
    await sitePit(s, { layer: t("pitLayer"), lines: [`${t("spaceCut")} ${withUnit("volume", r.volume, 1)}`, `${t("pitBottom")} ${n2(r.bottom)}`] });
    await onDrawn();
    return { kind: "done" as const, title: t("spaceDrawn"), text: t("spaceDrawnText", t("pitLayer")) };
  };
  const classes = s.borehole ? t("pitClassesOf", s.borehole) : t("pitClasses");
  const off = !r || busy;

  return (
    <Workspace name={`PegaXCad+ · ${t("pitPlan")}`} crumbs={[fileName(path).replace(/\.[^.]*$/, ""), name || t("pit")]} badge={t("spaceLive")} onClose={onClose} leftLabel={t("pitParameters")}
      actions={<>
        <button disabled={off} onClick={() => act(sections)}>{t("pitSet")}</button>
        <button disabled={off} onClick={() => act(() => report(r!))}>{t("spaceReportShort")}</button>
        <button disabled={off} onClick={() => act(() => sheet(r!))}>{t("spaceSheet")}</button>
        <button className="primary" disabled={off} onClick={() => act(() => draw(r!))}>{t("spaceDraw")}</button>
      </>}
      left={<>
        <div className="ctl source"><b>{t("pitSource")}</b>
          <ShapePick label={t("pitFoundation")} shapes={shapes} value={s.foundation} onChange={(foundation) => set({ foundation, level: null, sections: [null, null] })} />
          <p>{ready ? `${name || t("pitFoundation")} ${size}` : t("pitPickFoundation")}{more && ` ${t("spaceMore")}`}</p>
          <ShapePick label={t("pitParcel")} shapes={shapes} value={s.parcel} none={t("pitNoParcelPick")} onChange={(parcel) => set({ parcel })} />
        </div>
        <Sec>{t("pitBase")}</Sec>
        <div className="ctl"><Slide label={t("pitLevel")} unit="m" digits={2} value={r?.level ?? s.level ?? 0} min={Math.floor(top - 12)} max={Math.ceil(top)} low={-1e4} high={1e4} step={0.05} onChange={(level) => set({ level })} /></div>
        <div className="ctl"><Slide label={t("pitLean")} unit="m" digits={2} value={s.lean} min={0} max={0.2} high={5} step={0.05} onChange={(lean) => set({ lean })} /></div>
        <div className="ctl"><Slide label={t("pitGap")} unit="m" digits={2} value={s.gap} min={0} max={2} high={50} step={0.1} onChange={(gap) => set({ gap })} /></div>
        <Facts rows={[[t("pitBottom"), r ? `${n2(r.bottom)} m` : "–", "amber"]]} />
        <Sec>{t("pitProfile")}</Sec>
        <div className="ctl">
          <Profile s={s} />
          <Ratio label={t("pitSlope1")} value={s.slope} list={SLOPES} onChange={(slope) => set({ slope })} />
          <Check label={t("pitBermUse")} value={s.berm} onChange={(berm) => set({ berm })} />
          {s.berm && <>
            <Slide label={t("pitBermHeight")} unit="m" digits={2} value={s.bermHeight} min={1} max={5} low={0.1} high={50} step={0.5} onChange={(bermHeight) => set({ bermHeight })} />
            <Slide label={t("pitBermWidth")} unit="m" digits={2} value={s.bermWidth} min={0.5} max={3} low={0} high={50} step={0.5} onChange={(bermWidth) => set({ bermWidth })} />
            <Ratio label={t("pitSlope2")} value={s.upper} list={SLOPES} onChange={(upper) => set({ upper })} />
          </>}
        </div>
        <Sec>{t("pitSections")}</Sec>
        <div className="ctl">
          {r && f && <>
            <Slide label={t("pitAtA")} unit="m" digits={2} value={r.at[0]} min={r.view[1]} max={r.view[3]} step={0.5} onChange={(v) => cut(0, v)} />
            <Slide label={t("pitAtB")} unit="m" digits={2} value={r.at[1]} min={r.view[0]} max={r.view[2]} step={0.5} onChange={(v) => cut(1, v)} />
          </>}
          <Num label={t("pitInterval")} value={s.interval} min={0.1} max={1000} onChange={(interval) => interval && set({ interval })} />
        </div>
        <p className="hint">{t("pitDragHint")}</p>
        <Sec>{t("pitClasses")}</Sec>
        <div className="ctl">
          <Text label={t("pitBorehole")} value={s.borehole} placeholder="SK-1" onChange={(borehole) => set({ borehole })} />
          {s.soils.map((v, i) => (
            <div key={i} className="soil">
              <Text label={t("pitClass")} value={v.name} onChange={(name) => soil(i, { name })} />
              {i < s.soils.length - 1 ? <Num label={t("pitTo")} value={v.to} min={(s.soils[i - 1]?.to ?? 0) + 0.01} max={(s.soils[i + 1]?.to ?? 1000) - 0.01} onChange={(to) => to && soil(i, { to })} /> : <span />}
              <Num label={t("pitSwell")} value={v.swell} min={1} max={3} onChange={(swell) => swell && soil(i, { swell })} />
            </div>
          ))}
        </div>
      </>}
      right={r ? <>
        <Sec>{t("spaceResultsLive")}</Sec>
        <Total kind="cut" label={t("pitTotal")} value={withUnit("volume", r.volume, 1)} />
        <Facts rows={facts(r)} />
        <section>
          <Sec>{classes}</Sec>
          <Facts rows={r.soils.map((v, i) => [depths[i], withUnit("volume", v, 1)])} />
          <div className="soils" role="img" aria-label={r.soils.map((v, i) => `${s.soils[i].name} %${formatNumber((100 * v) / Math.max(r.volume, 1e-9), 0)}`).join(", ")}>
            {r.soils.map((v, i) => <i key={i} className={`soil${i % 3}`} style={{ flex: Math.max(v, 0) }} title={`${s.soils[i].name}: ${withUnit("volume", v, 1)}`} />)}
          </div>
          <Facts rows={[[t("pitMoved"), withUnit("volume", moved, 1)]]} />
          <p className="hint">{t("pitSwells", s.soils.map((v) => `${v.name} ${formatNumber(v.swell, 2)}`).join(", "))}</p>
        </section>
        <section>
          <Sec>{t("spaceChecks")}</Sec>
          {!s.parcel.ring.length && <Notice kind="care" title={t("pitNoParcel")} />}
          {s.parcel.ring.length > 0 && !r.over.length && <Notice kind="good" title={t("pitInside")} />}
          {r.over.map((o) => <Notice key={o.edge} kind="alert" title={overText(o)[0]}>{overText(o)[1]}</Notice>)}
          {r.clipped && <Notice kind="care" title={t("pitClipped")} />}
        </section>
        <p className="hint rule">{t("pitMethod", n2(r.cell))}</p>
      </> : <p className="hint">{t(ready ? "spaceSolving" : "pitPickFoundation")}</p>}>
      <PlanView label={t("pitPlanLabel")} view={r ? r.view : boxOf(shapes.map((v) => v.ring))} shapes={plan.shapes} notes={plan.notes}
        grips={r ? [{ id: "a", kind: "row", at: r.at[0], letter: "A", color: "text" }, { id: "b", kind: "column", at: r.at[1], letter: "B", color: "select-light" }] : []}
        onDrag={(id, [x, y]) => (id === "a" ? cut(0, y) : cut(1, x))}
        onPick={(p) => {
          const v = shapeAt(shapes, p);
          if (v && !ready) {
            // temeli saran en küçük kapalı çizgi parseldir
            const parcel = shapeAt(shapes.filter((q) => q.area > v.area * 1.001), middle(v.ring));
            set({ foundation: { name: v.name, ring: v.ring }, parcel: parcel && !s.parcel.ring.length ? { name: parcel.name, ring: parcel.ring } : s.parcel, level: null, sections: [null, null] });
          }
        }}>
        <Trouble fault={fault} code={code} onTerrain={onTerrain} />
      </PlanView>
      {r && r.sections.map((c, k) => (
        <CutChart key={k} label={t(k ? "pitSectionB" : "pitSectionA")} rows={c.rows} height={136} equal designColor="pit" marks={crossings(s.parcel.ring, c.ends)}
          head={() => <><b className={k ? "light" : undefined}>{t(k ? "pitSectionB" : "pitSectionA")}</b><span className="mono">{k ? "E" : "N"} = {n2(r.at[k])} m</span><span className="end">{t(k ? "pitSouthNorth" : "pitEqual")}</span></>} />
      ))}
    </Workspace>
  );
}

/** Kesit hattının kapalı çizgiyi kestiği uzaklıklar. */
export function crossings(ring: readonly P2[], [a, b]: [P2, P2]): number[] {
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const [ux, uy] = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
  const at = ([x, y]: P2) => [(x - a[0]) * ux + (y - a[1]) * uy, (y - a[1]) * ux - (x - a[0]) * uy];
  return ring.flatMap((p, i) => {
    const [q, r] = [at(p), at(ring[(i + 1) % ring.length])];
    return q[1] > 0 !== r[1] > 0 ? [q[0] + ((r[0] - q[0]) * q[1]) / (q[1] - r[1])] : [];
  });
}

/** Şev profilinin ilk 5 m yüksekliği. */
function Profile({ s }: { s: PitSettings }) {
  const H = Math.max(5, s.berm ? s.bermHeight * 1.5 : 0);
  const p: P2[] = [[0, 0]];
  if (s.berm) p.push([s.slope * s.bermHeight, s.bermHeight], [s.slope * s.bermHeight + s.bermWidth, s.bermHeight], [s.slope * s.bermHeight + s.bermWidth + s.upper * (H - s.bermHeight), H]);
  else p.push([s.slope * H, H]);
  const k = Math.min(14, 196 / p.at(-1)![0], 74 / H);
  const at = ([x, y]: P2) => `${(18 + x * k).toFixed(1)} ${(96 - y * k).toFixed(1)}`;
  const [bx, by] = s.berm ? [18 + (p[1][0] + s.bermWidth / 2) * k, 96 - s.bermHeight * k] : [0, 0];
  return (
    <svg className="profile" viewBox="0 0 240 108" role="img" aria-label={t("pitProfile")}>
      <path className="floor" d="M10 96H230" />
      <text x="12" y="106">{t("pitFloor")}</text>
      <path className="edge" d={`M${p.map(at).join("L")}`} />
      {s.berm && <text className="berm" x={bx} y={by - 6} textAnchor="middle">berm {n2(s.bermWidth)} m</text>}
      <text x="230" y="14" textAnchor="end">{t("pitFirst", formatExact(H))}</text>
    </svg>
  );
}
