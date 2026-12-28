/** Adlı yüzeylerin işleri: veri, otomatik düzeltme, denetim, görünüm, sadeleştirme. Hesabı `pegax_project::surface`'tedir. */
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { formatCount, formatNumber, formatPlain, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, pickOutput, PLAIN_STYLE, surfaceJob, type Compared, type Edit, type EditTool, type Input, type NamedSurface, type P2, type P3, type Proposal, type Repair, type Source, type SurfaceProblem, type SurfaceStyle, type TerrainReport,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, hex, Num, Text } from "./form";
import { Icon } from "./icons";
import { withUnit } from "./units";

/** Paneldeki iş sayfası; boş: yüzeyin kendisi. */
export type SurfacePage = "" | "data" | "repair" | "check" | "suspect" | "style" | "simplify" | "raise" | "grade" | "compare" | "edits" | "water";

const plain = (name: string, id: number, inputs: Input[]): NamedSurface => ({ id, name, inputs, breaklines: true, maxEdge: 0, fit: false });
/** Kullanılmayan en küçük kimlik. */
export const nextId = (list: readonly { id: number }[]) => {
  let id = 1;
  while (list.some((s) => s.id === id)) id++;
  return id;
};
/** Katmandan kurulan zeminden adlı yüzey. */
export const surfaceFrom = (list: readonly NamedSurface[], ground: Source, name: string, was?: Partial<NamedSurface>): NamedSurface => ({
  ...plain(name, nextId(list), ground.kind === "points" || ground.kind === "triangles" ? [{ kind: ground.kind, layer: ground.layer }] : []), ...was,
});

export const TOOL_NAMES: Record<EditTool, MessageKey> = {
  setZ: "terrainSetZ", flip: "terrainFlip", removeVertex: "terrainRemoveVertex", removeTriangle: "terrainRemoveTriangle", addPoint: "c_surfacePointAdd", movePoint: "c_surfacePointMove", addTriangle: "c_surfaceTriangleAdd", raise: "c_surfaceRaise", trim: "surfTrim",
};
const KINDS: Record<SurfaceProblem["kind"], [MessageKey, string]> = { doubt: ["surfDoubt", "#e06fd6"], spike: ["terrainSpikes", "#ff8a3d"], long: ["terrainLongEdge", "#ff5c5c"], thin: ["terrainThin", "#ff8a3d"], flat: ["terrainFlat", "#f5c542"], steep: ["terrainSteep", "#ff5c5c"] };

/** Kesitin iki hali; sivri noktanın öncesi ve sonrası. */
function Mini({ before, after }: { before: P2[]; after: P2[] }) {
  const all = [...before, ...after];
  const [x0, x1, z0, z1] = [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0])), Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))];
  const at = (l: P2[]) => l.map((p) => `${(((p[0] - x0) / (x1 - x0 || 1)) * 296 + 2).toFixed(1)},${(72 - ((p[1] - z0) / (z1 - z0 || 1)) * 64).toFixed(1)}`).join(" ");
  return (
    <svg className="sparkcut" viewBox="0 0 300 80" role="img" aria-label={t("surfSpikeSection")}>
      <polyline points={at(before)} fill="none" stroke="#ff5c5c" strokeWidth="1.5" strokeDasharray="4 3" />
      <polyline points={at(after)} fill="none" stroke="#5fbf6a" strokeWidth="2" />
    </svg>
  );
}

interface Props {
  page: SurfacePage;
  onPage(p: SurfacePage): void;
  ground: Source;
  surfaces: NamedSurface[];
  layers: readonly string[];
  /** çizimdeki nokta grupları ve kümeler */
  groups: readonly string[];
  /** seçilen nesneler */
  picked(): readonly number[];
  edits: Edit[];
  style: SurfaceStyle;
  /** hesap bittikçe değişir: açık sayfanın sonucu yenilenir */
  stamp: unknown;
  report: TerrainReport | null;
  canvas: { readonly current: CanvasHandle | null };
  file: string;
  onSurface(change: Partial<NamedSurface>): void;
  onGround(id: number): void;
  onStyle(s: SurfaceStyle): void;
  onEdits(add: Omit<Edit, "source">[]): void;
  onDropEdit(i: number): void;
  /** kayıttaki komut */
  onRun(id: string): void;
  onDrawn(): Promise<void>;
  onMessage(text: string, bad?: boolean): void;
  /** kapalı çizginin seçimden alınması */
  onRing(): Promise<P2[] | null>;
  /** zeminin verilen yerlerdeki kotu */
  heights(p: P2[]): Promise<(number | null)[]>;
  /** suyun bıraktığı iz */
  water: { path: P3[]; length: number; drop: number } | null;
}

const REPAIR: Repair = { long: 0, trim: true, spikes: true, flat: true, ridge: true, thin: true, angle: 3 };

export function SurfacePanel(p: Props) {
  const { page, surfaces, ground } = p;
  const id = ground.kind === "named" ? ground.id : null;
  const own = id === null ? null : (surfaces.find((s) => s.id === id) ?? null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const run = async <T,>(f: () => Promise<T>): Promise<T | null> => {
    setError("");
    setBusy(true);
    try {
      return await f();
    } catch (e) {
      setError(errorText(e));
      return null;
    } finally {
      setBusy(false);
    }
  };
  const mark = (s: Sketch) => p.canvas.current?.sketch(s, 2);
  useEffect(() => (setError(""), () => mark({ shapes: [], marks: [] })), [page]);
  const back = <button className="back" onClick={() => p.onPage("")}><Icon name="chevron-right" size={12} />{t("surfBack")}</button>;
  const head = (title: MessageKey) => <div className="pagehead">{back}<h2>{t(title)}</h2></div>;
  const shared = { ...p, run, busy, own, id, head, mark };
  return (
    <section className="surfacepage" aria-label={page ? t(PAGES[page]) : undefined} data-page={page || undefined}>
      {page === "data" && <Data {...shared} />}
      {page === "repair" && <RepairPage {...shared} />}
      {(page === "check" || page === "suspect") && <CheckPage key={page} {...shared} />}
      {page === "style" && <StylePage {...shared} />}
      {page === "simplify" && <SimplifyPage {...shared} />}
      {page === "raise" && <RaisePage {...shared} />}
      {page === "grade" && <GradePage {...shared} />}
      {page === "compare" && <ComparePage {...shared} />}
      {page === "edits" && <EditsPage {...shared} />}
      {page === "water" && <WaterPage {...shared} />}
      {error && <p className="warn" role="alert">{error}</p>}
    </section>
  );
}
const PAGES: Record<Exclude<SurfacePage, "">, MessageKey> = { data: "surfData", repair: "c_surfaceRepair", check: "c_surfaceCheck", suspect: "c_surfaceSuspect", style: "c_surfaceStyle", simplify: "c_surfaceSimplify", raise: "c_surfaceRaise", grade: "c_surfaceGrade", compare: "c_surfaceCompare", edits: "c_surfaceEdits", water: "c_surfaceWater" };
type Shared = Props & { run<T>(f: () => Promise<T>): Promise<T | null>; busy: boolean; own: NamedSurface | null; id: number | null; head(title: MessageKey): ReactNode; mark(s: Sketch): void };
const m3 = (v: number) => withUnit("volume", v, 1);
const signed = (v: number, digits = 3) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${formatNumber(Math.abs(v), digits)}`;

/** Yüzeyin adı, verisi, kırık hatları, sınırı ve delikleri. */
function Data({ own, surfaces, layers, groups, onSurface, onRun, head, report }: Shared) {
  if (!own) return <>{head("surfData")}<p className="hint">{t("surfNeedNamed")}</p></>;
  const others = surfaces.filter((s) => s.id !== own.id);
  const set = (i: number, v: Input) => onSurface({ inputs: own.inputs.with(i, v) });
  const kinds: [Input["kind"], string][] = [["points", t("surfPoints")], ["contours", t("surfContours")], ["triangles", t("surfTriangles")], ...(own.inputs.some((v) => v.kind === "objects") ? [["objects", t("surfPicked")] as [Input["kind"], string]] : []), ...(groups.length ? [["group", t("surfGroup")] as [Input["kind"], string]] : []), ...(others.length ? [["surface", t("surfSurface")] as [Input["kind"], string]] : [])];
  const first = (k: Input["kind"]): Input => (k === "group" ? { kind: k, name: groups[0] ?? "" } : k === "surface" ? { kind: k, id: others[0]?.id ?? 0 } : k === "objects" ? (own.inputs.find((v) => v.kind === k) ?? { kind: "points", layer: null }) : { kind: k, layer: null });
  const line = report?.surfaces.find((s) => s.id === own.id);
  const zone = (key: "holes" | "hide", label: MessageKey) => (own[key]?.length ?? 0) > 0 && (
    <div className="boundary"><span>{t(label, formatCount(own[key]!.length))}</span><button onClick={() => onSurface({ [key]: [] })}>{t("terrainBoundaryClear")}</button></div>
  );
  return (
    <>
      {head("surfData")}
      <Text label={t("surfName")} value={own.name} onChange={(name) => onSurface({ name })} />
      <h3>{t("surfInputs")}</h3>
      {own.inputs.map((v, i) => (
        <div key={i} className="inputrow" role="group" aria-label={t("surfInput", String(i + 1))}>
          <select aria-label={t("surfKind")} value={v.kind} onChange={(e) => set(i, first(e.target.value as Input["kind"]))}>{kinds.map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select>
          {v.kind === "group" ? <select aria-label={t("surfGroup")} value={v.name} onChange={(e) => set(i, { kind: "group", name: e.target.value })}>{groups.map((g) => <option key={g}>{g}</option>)}</select>
          : v.kind === "surface" ? <select aria-label={t("surfSurface")} value={v.id} onChange={(e) => set(i, { kind: "surface", id: Number(e.target.value) })}>{others.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}</select>
          : v.kind === "objects" ? <button data-command="surfacePoints" onClick={() => onRun("surfacePoints")}>{t("c_surfacePoints")}</button>
          : <select aria-label={t("layersName")} value={v.layer ?? ""} onChange={(e) => set(i, { ...v, layer: e.target.value === "" ? null : Number(e.target.value) })}><option value="">{t("terrainAll")}</option>{layers.map((l, k) => l && <option key={k} value={k}>{l}</option>)}</select>}
          <button className="ib" aria-label={t("surfInputRemove")} title={t("surfInputRemove")} onClick={() => onSurface({ inputs: own.inputs.filter((_, k) => k !== i) })}><Icon name="kapat" /></button>
        </div>
      ))}
      <div className="tools"><button onClick={() => onSurface({ inputs: [...own.inputs, first("points")] })}>{t("surfInputAdd")}</button></div>
      <p className="hint">{t("surfInputHint")}</p>
      <Check label={t("surfBreaklines")} value={own.breaklines} onChange={(breaklines) => onSurface({ breaklines })} />
      <Check label={t("surfFit")} title={t("surfFitHint")} value={own.fit} onChange={(fit) => onSurface({ fit })} />
      <Num label={t("terrainMaxEdge")} title={t("terrainMaxEdgeTitle")} value={own.maxEdge || null} min={0} hint="–" onChange={(v) => onSurface({ maxEdge: v ?? 0 })} />
      {(own.breaks?.length ?? 0) > 0 && <div className="boundary"><span>{t("surfBreaks", formatCount(own.breaks!.length))}</span><button onClick={() => onSurface({ breaks: [] })}>{t("terrainBoundaryClear")}</button></div>}
      {(own.outer?.length ?? 0) > 0 && <div className="boundary"><span>{t("surfOuter", formatCount(own.outer!.length))}</span><button onClick={() => onSurface({ outer: [] })}>{t("terrainBoundaryClear")}</button></div>}
      {zone("holes", "surfHoles")}
      {zone("hide", "surfHides")}
      {line?.cycle && <p className="warn">{t("surfCycle")}</p>}
      {line && !line.info && <p className="warn">{t("terrainFailed")}</p>}
    </>
  );
}

/** Otomatik düzeltme: önce dener, sayıları ve hacmi gösterir, sonra uygular. */
function RepairPage({ id, run, busy, head, onEdits, onPage, onMessage, mark, canvas, stamp, ...p }: Shared) {
  const [repair, setRepair] = useState(REPAIR);
  const [got, setGot] = useState<Proposal | null>(null);
  const [list, setList] = useState<SurfaceProblem[]>([]);
  const [profile, setProfile] = useState<[P2[], P2[]] | null>(null);
  useEffect(() => {
    let live = true;
    void run(async () => {
      const [a, b] = await Promise.all([surfaceJob<Proposal>({ do: "propose", id, repair }), surfaceJob<SurfaceProblem[]>({ do: "problems", id, angle: repair.angle })]);
      if (live) setGot(a), setList(b);
    });
    return () => void (live = false);
  }, [id, JSON.stringify(repair), stamp]);
  const spike = list.find((q) => q.kind === "spike");
  // sivri noktadan geçen kesit: noktalar arası düz, düzelince komşuların kotu
  useEffect(() => {
    if (!spike || !got) return setProfile(null);
    let live = true;
    const reach = 25;
    const at = Array.from({ length: 21 }, (_, i): P2 => [spike.x + ((i - 10) / 10) * reach, spike.y]);
    void p.heights(at).then((z) => {
      if (!live) return;
      const known = at.flatMap((q, i): P2[] => (z[i] === null ? [] : [[q[0], z[i]!]]));
      if (known.length < 3) return setProfile(null);
      const calm = known.filter((q) => Math.abs(q[0] - spike.x) > reach * 0.35);
      setProfile([known, calm.length > 1 ? calm : known]);
    });
    return () => void (live = false);
  }, [spike?.x, spike?.y, got]);
  const n = (k: SurfaceProblem["kind"]) => list.filter((q) => q.kind === k).length;
  useEffect(() => {
    if (!got) return;
    const at = got.edits.filter((e) => e.tool !== "trim");
    mark({ shapes: got.gone.map((points) => ({ points, color: KINDS.long[1], closed: true, dashed: true, fill: "rgba(240, 90, 80, 0.18)" })), marks: at.slice(0, 2000).map((e) => ({ at: [e.x, e.y] as const, color: e.tool === "removeVertex" ? KINDS.spike[1] : e.tool === "addPoint" ? "#5fbf6a" : KINDS.flat[1], sparse: true })) });
  }, [got]);
  const show = (k: SurfaceProblem["kind"]) => {
    const q = list.find((q) => q.kind === k);
    if (q) canvas.current?.reveal([q.x, q.y], true);
  };
  const flips = got?.edits.filter((e) => e.tool === "flip").length ?? 0;
  const rows: { key: string; kind: SurfaceProblem["kind"]; title: MessageKey; count: number; on?: boolean; note: string; set?(v: boolean): void }[] = [
    { key: "trim", kind: "long", title: "surfLong", count: got ? n("long") : 0, on: repair.trim, note: t("surfLongNote", got ? formatNumber(got.long, 1) : "–"), set: (trim) => setRepair({ ...repair, trim }) },
    { key: "spikes", kind: "spike", title: "terrainSpikes", count: n("spike"), on: repair.spikes, note: t("surfSpikeNote"), set: (spikes) => setRepair({ ...repair, spikes }) },
    { key: "flat", kind: "flat", title: "terrainFlat", count: n("flat"), on: repair.flat, note: t("surfFlatNote", formatCount(flips), formatCount(got?.after.flat ?? 0)), set: (flat) => setRepair({ ...repair, flat }) },
    { key: "thin", kind: "thin", title: "terrainThin", count: n("thin"), on: repair.thin, note: t("surfThinNote"), set: (thin) => setRepair({ ...repair, thin }) },
    { key: "doubt", kind: "doubt", title: "surfDoubt", count: n("doubt"), note: t("surfDoubtNote") },
  ];
  const line = (label: string, a: string, b: string) => <tr><th>{label}</th><td>{a}</td><td>{b}</td></tr>;
  return (
    <>
      {head("c_surfaceRepair")}
      <ul className="fixes">
        {rows.map((r) => (
          <li key={r.key} data-fix={r.key}>
            <input type="checkbox" aria-label={t(r.title)} checked={r.on ?? false} disabled={!r.set} onChange={(e) => r.set?.(e.target.checked)} />
            <i style={{ background: KINDS[r.kind][1] }} />
            <strong>{t(r.title)}</strong><output>{formatCount(r.count)}</output>
            <button className="ib" disabled={!r.count} aria-label={t("surfShow", t(r.title))} title={t("surfShow", t(r.title))} onClick={() => show(r.kind)}><Icon name="v3/gorus" /></button>
            <small>{r.note}</small>
          </li>
        ))}
      </ul>
      {p.report && p.report.surface && p.report.surface.duplicates > 0 && <p className="hint">{t("surfTwins", formatCount(p.report.surface.duplicates))}</p>}
      <div className="pair">
        <Num label={t("surfLongLimit")} title={t("surfLongLimitHint")} value={repair.long || null} min={0} hint={got ? formatNumber(got.long, 1) : ""} onChange={(v) => setRepair({ ...repair, long: v ?? 0 })} />
        <Num label={t("surfAngle")} value={repair.angle} min={0.1} max={30} onChange={(v) => setRepair({ ...repair, angle: v ?? 5 })} />
      </div>
      <Check label={t("surfRidge")} title={t("surfRidgeHint")} value={repair.flat && repair.ridge} onChange={(ridge) => setRepair({ ...repair, ridge, flat: repair.flat || ridge })} />
      {profile && <><h3>{t("surfSpikeSection")}</h3><Mini before={profile[0]} after={profile[1]} /></>}
      {got && (
        <>
          <h3>{t("surfAfter")}</h3>
          <table className="compare" aria-label={t("surfAfter")}><thead><tr><th /><td>{t("surfNow")}</td><td>{t("surfNew")}</td></tr></thead><tbody>
            {line(t("terrainTriangleCount"), formatCount(got.before.triangles), formatCount(got.after.triangles))}
            {line(t("terrainArea"), withUnit("area", got.before.area, 0), withUnit("area", got.after.area, 0))}
            {line(t("surfVolumeShift"), "", `${m3(-got.cut)} · +${m3(got.fill)}`)}
          </tbody></table>
        </>
      )}
      <div className="applyrow">
        <button className="primary" disabled={busy || !got?.edits.length} onClick={() => got && (onEdits(got.edits), onMessage(t("surfRepaired", formatCount(got.edits.length))), onPage("edits"))}>{t("terrainApply")}</button>
        <button onClick={() => onPage("")}>{t("roadRoutesClose")}</button>
      </div>
      <p className="hint">{t("surfRepairNote")}</p>
    </>
  );
}

/** Sorunların listesi: gezilir, kot değiştirilir ya da nokta yüzeyin dışında tutulur. */
function CheckPage({ id, page, run, head, mark, canvas, stamp, onEdits }: Shared) {
  const [list, setList] = useState<SurfaceProblem[] | null>(null);
  const [kind, setKind] = useState<SurfaceProblem["kind"] | "">(page === "suspect" ? "doubt" : "");
  const [at, setAt] = useState(-1);
  useEffect(() => {
    let live = true;
    void run(async () => {
      const l = await surfaceJob<SurfaceProblem[]>({ do: "problems", id, angle: REPAIR.angle });
      if (live) setList(l), setAt(-1);
    });
    return () => void (live = false);
  }, [id, stamp]);
  const shown = useMemo(() => (list ?? []).filter((q) => !kind || q.kind === kind), [list, kind]);
  useEffect(() => mark({ shapes: [], marks: shown.slice(0, 2000).map((q, i) => ({ at: [q.x, q.y] as const, color: i === at ? "#ffffff" : KINDS[q.kind][1], hot: i === at, sparse: true })) }), [shown, at]);
  const go = (i: number) => {
    const k = (i + shown.length) % shown.length;
    setAt(k);
    canvas.current?.reveal([shown[k].x, shown[k].y], true);
  };
  const q = shown[at];
  const edit = (tool: EditTool, z: number | null = null) => onEdits([{ tool, x: q.x, y: q.y, z }]);
  return (
    <>
      {head(page === "suspect" ? "c_surfaceSuspect" : "c_surfaceCheck")}
      <ul className="fixes counts">
        {(Object.keys(KINDS) as SurfaceProblem["kind"][]).map((k) => (
          <li key={k}><i style={{ background: KINDS[k][1] }} /><button aria-pressed={kind === k} onClick={() => (setKind(kind === k ? "" : k), setAt(-1))}>{t(KINDS[k][0])}</button><output>{formatCount(list?.filter((q) => q.kind === k).length ?? 0)}</output></li>
        ))}
      </ul>
      {list && !list.length && <p className="ok">{t("surfClean")}</p>}
      {shown.length > 0 && (
        <div className="tools">
          <button onClick={() => go(at - 1)}>{t("surfPrev")}</button>
          <button className="primary" onClick={() => go(at + 1)}>{t("surfNext")}</button>
          <span>{at < 0 ? "–" : formatCount(at + 1)} / {formatCount(shown.length)}</span>
        </div>
      )}
      {q && (
        <div className="problem" role="status">
          <strong>{t(KINDS[q.kind][0])}</strong> <span className="mono">{formatPlain(q.z, 3)} m</span>
          {q.expected !== undefined && <p>{t("surfExpected", formatNumber(q.expected, 2), formatNumber(q.times ?? 0, 0))}</p>}
          {q.place && <p className="hint">{t(`surfPlace_${q.place}`)}</p>}
          <div className="tools">
            {(q.kind === "doubt" || q.kind === "spike") && <button onClick={() => edit("removeVertex")}>{t("surfKeepOut")}</button>}
            {q.expected !== undefined && <button onClick={() => edit("setZ", Math.round(q.expected! * 1000) / 1000)}>{t("surfUseExpected")}</button>}
            {(q.kind === "long" || q.kind === "thin" || q.kind === "flat" || q.kind === "steep") && <button onClick={() => edit("removeTriangle")}>{t("terrainRemoveTriangle")}</button>}
          </div>
        </div>
      )}
    </>
  );
}

const SHADES: [SurfaceStyle["shade"], MessageKey][] = [["none", "terrainShadeNone"], ["level", "terrainShadeLevel"], ["slope", "terrainShadeSlope"], ["aspect", "terrainShadeAspect"]];
/** Eğri aralığı, rengi, kalınlığı, etiketi; üçgenler ve boyama. */
function StylePage({ style, onStyle, head, report }: Shared) {
  const set = (c: Partial<SurfaceStyle>) => onStyle({ ...style, ...c });
  const names = [t("surfMinor"), t("surfMajorLine"), t("surfHalfLine")];
  const base = ["#8a7f5c", "#c9a04a", "#6d6a58"];
  return (
    <>
      {head("c_surfaceStyle")}
      <div className="pair">
        <Num label={t("terrainInterval")} value={style.interval} min={0.01} hint={report?.surface ? formatNumber(report.interval, 2) : ""} onChange={(interval) => set({ interval })} />
        <Num label={t("surfMajor")} value={style.major} min={1} max={100} onChange={(v) => v && set({ major: Math.round(v) })} />
      </div>
      <Check label={t("c_surfaceHalf")} title={t("h_surfaceHalf")} value={style.half} onChange={(half) => set({ half })} />
      {style.half && <Num label={t("surfHalfGap")} value={style.halfGap} min={0.1} onChange={(v) => v && set({ halfGap: v })} />}
      <Choice label={t("c_surfaceSmooth")} value={String(style.smooth)} options={[["0", t("surfSmooth0")], ["1", t("surfSmooth1")], ["2", t("surfSmooth2")], ["3", t("surfSmooth3")]]} onChange={(v) => set({ smooth: Number(v) })} />
      <Check label={t("c_surfaceLabels")} value={style.labels} onChange={(labels) => set({ labels })} />
      {style.labels && (
        <div className="pair">
          <Num label={t("surfLabelGap")} value={style.labelGap || null} min={0} hint={t("surfOnce")} onChange={(v) => set({ labelGap: v ?? 0 })} />
          <Num label={t("surfLabelHeight")} value={style.labelHeight || null} min={0} hint={t("surfAuto")} onChange={(v) => set({ labelHeight: v ?? 0 })} />
        </div>
      )}
      <h3>{t("surfLines")}</h3>
      {names.map((n, i) => (
        <div key={n} className="linestyle" role="group" aria-label={n}>
          <span>{n}</span>
          <input type="color" aria-label={t("surfColor", n)} value={style.colors[i] === null ? base[i] : hex(style.colors[i]!)} onChange={(e) => set({ colors: style.colors.with(i, parseInt(e.target.value.slice(1), 16)) as SurfaceStyle["colors"] })} />
          <select aria-label={t("surfWeight", n)} value={style.weights[i]} onChange={(e) => set({ weights: style.weights.with(i, Number(e.target.value)) as SurfaceStyle["weights"] })}>{[0, 13, 18, 25, 35, 50, 70].map((w) => <option key={w} value={w}>{w ? `${formatNumber(w / 100, 2)} mm` : t("surfThinLine")}</option>)}</select>
        </div>
      ))}
      <h3>{t("terrainSurface")}</h3>
      <Check label={t("terrainShowTriangles")} value={style.triangles} onChange={(triangles) => set({ triangles })} />
      <Check label={t("surfVertexLevels")} value={style.vertexLevels} onChange={(vertexLevels) => set({ vertexLevels })} />
      <Choice label={t("terrainShade")} value={style.shade} options={SHADES.map(([v, k]) => [v, t(k)])} onChange={(shade) => set({ shade })} />
      <div className="tools"><button onClick={() => onStyle(PLAIN_STYLE)}>{t("surfStyleReset")}</button></div>
    </>
  );
}

function SimplifyPage({ id, run, busy, head, file, onDrawn, onMessage }: Shared) {
  const [most, setMost] = useState(0.05);
  const [got, setGot] = useState<{ before: number; after: number; deviation: number } | null>(null);
  const go = (where: "try" | "draw" | "file") => run(async () => {
    const job = { do: "simplify", id, most, layer: "YUZEY_SADE" } as const;
    if (where === "file") {
      const path = await pickOutput(file, "sade", ["xml", "dwg", "ncz"]);
      if (!path) return;
      setGot(await surfaceJob({ ...job, path }));
      return onMessage(t("surfSaved", fileName(path)));
    }
    setGot(await surfaceJob(where === "try" ? { ...job, dry: true } : job));
    if (where === "draw") await onDrawn();
  });
  return (
    <>
      {head("c_surfaceSimplify")}
      <Num label={t("surfMost")} value={most} min={0.001} max={100} onChange={(v) => v && (setMost(v), setGot(null))} />
      <p className="hint">{t("surfSimplifyHint")}</p>
      {got && <table className="compare"><tbody><tr><th>{t("terrainTriangleCount")}</th><td>{formatCount(got.before)}</td><td>{formatCount(got.after)}</td></tr><tr><th>{t("surfDeviation")}</th><td /><td>{formatNumber(got.deviation, 3)} m</td></tr></tbody></table>}
      <div className="applyrow">
        <button disabled={busy} onClick={() => void go("try")}>{t("surfTry")}</button>
        <button className="primary" disabled={busy} onClick={() => void go("draw")}>{t("c_surfaceDraw")}</button>
        <button disabled={busy} onClick={() => void go("file")}>{t("surfToFile")}</button>
      </div>
    </>
  );
}

function RaisePage({ head, onEdits, onRing, report, onPage }: Shared) {
  const [dz, setDz] = useState<number | null>(null);
  const [inside, setInside] = useState(false);
  const apply = async () => {
    const ring = inside ? await onRing() : [];
    if (ring && dz) onEdits([{ tool: "raise", x: ring[0]?.[0] ?? 0, y: ring[0]?.[1] ?? 0, z: dz, ...(ring.length ? { to: ring } : {}) }]), onPage("edits");
  };
  return (
    <>
      {head("c_surfaceRaise")}
      <Num label={t("surfBy")} value={dz} hint="" onChange={setDz} />
      <Check label={t("surfInside")} title={t("surfInsideHint")} value={inside} onChange={setInside} />
      <p className="hint">{t(inside ? "surfInsideHint" : "surfRaiseHint")}</p>
      <div className="applyrow"><button className="primary" disabled={!dz || !report?.surface} onClick={() => void apply()}>{t("terrainApply")}</button></div>
    </>
  );
}

function GradePage({ head, run, busy, picked, onDrawn, onMessage }: Shared) {
  const [from, setFrom] = useState<number | null>(null);
  const [to, setTo] = useState<number | null>(null);
  return (
    <>
      {head("c_surfaceGrade")}
      <p className="hint">{t("surfGradeHint")}</p>
      <div className="pair"><Num label={t("surfFrom")} value={from} hint={t("surfOwn")} onChange={setFrom} /><Num label={t("surfTo")} value={to} hint={t("surfOwn")} onChange={setTo} /></div>
      <div className="applyrow"><button className="primary" disabled={busy} onClick={() => void run(async () => {
        const { ids } = await surfaceJob<{ ids: number[] }>({ do: "grade", ids: picked(), from, to });
        await onDrawn();
        onMessage(t("surfGraded", formatCount(ids.length)));
      })}>{t("terrainApply")}</button></div>
    </>
  );
}

/** Kontrol noktalarının yüzeyden farkı. */
function ComparePage({ id, head, run, busy, picked, canvas, mark }: Shared) {
  const [got, setGot] = useState<Compared | null>(null);
  return (
    <>
      {head("c_surfaceCompare")}
      <p className="hint">{t("surfCompareHint")}</p>
      <div className="applyrow"><button className="primary" disabled={busy} onClick={() => void run(async () => {
        const r = await surfaceJob<Compared>({ do: "compare", id, points: picked() });
        setGot(r);
        mark({ shapes: [], marks: r.rows.slice(0, 500).map((q) => ({ at: [q[2], q[3]] as const, color: "#4fb8c9", label: signed(q[5], 2), sparse: true })) });
      })}>{t("surfCompareRun")}</button></div>
      {got && (
        <>
          <dl><dt>{t("surfCount")}</dt><dd>{formatCount(got.count)}</dd><dt>{t("surfOutside")}</dt><dd>{formatCount(got.outside)}</dd><dt>{t("surfMean")}</dt><dd>{signed(got.mean)} m</dd><dt>{t("surfRms")}</dt><dd>{formatNumber(got.rms, 3)} m</dd><dt>{t("surfMax")}</dt><dd>{formatNumber(Math.abs(got.max), 3)} m</dd></dl>
          <div className="grid"><table aria-label={t("c_surfaceCompare")}><thead><tr><th>{t("wordPoint")}</th><th>{t("roadZ")}</th><th>{t("roadNet")}</th></tr></thead><tbody>{got.rows.slice(0, 500).map((q) => <tr key={q[0]} className="pick" onClick={() => canvas.current?.reveal([q[2], q[3]], true)}><td>{q[1] || "–"}</td><td>{formatPlain(q[4], 3)}</td><td>{signed(q[5])}</td></tr>)}</tbody></table></div>
        </>
      )}
    </>
  );
}

/** Yapılan düzeltmeler: her biri tek tek geri alınır. */
function EditsPage({ edits, ground, head, onDropEdit, canvas, report }: Shared) {
  const key = JSON.stringify(ground);
  const mine = edits.map((e, i) => ({ e, i })).filter(({ e }) => JSON.stringify(e.source) === key);
  const [most, setMost] = useState(200);
  return (
    <>
      {head("c_surfaceEdits")}
      {!mine.length && <p className="hint">{t("surfNoEdits")}</p>}
      <ul className="editlist" aria-label={t("c_surfaceEdits")}>
        {mine.slice(0, most).map(({ e, i }) => (
          <li key={i} className={report?.skippedEdits.includes(i) ? "skipped" : undefined}>
            <button onClick={() => e.tool !== "trim" && canvas.current?.reveal([e.x, e.y], true)}><strong>{t(TOOL_NAMES[e.tool])}</strong>{e.auto && <em>{t("surfAutoTag")}</em>} <small className="mono">{e.tool === "trim" ? `> ${formatNumber(e.z ?? 0, 1)} m` : `${formatPlain(e.x, 2)}, ${formatPlain(e.y, 2)}${e.z === null ? "" : ` · ${formatPlain(e.z, 3)}`}`}</small></button>
            <button className="ib" aria-label={t("surfUndoEdit")} title={t("surfUndoEdit")} onClick={() => onDropEdit(i)}><Icon name="geri-al" /></button>
          </li>
        ))}
      </ul>
      {mine.length > most && <div className="tools"><button onClick={() => setMost(most + 500)}>{t("surfMore", formatCount(mine.length - most))}</button></div>}
    </>
  );
}

function WaterPage({ id, head, water, run, busy, onDrawn }: Shared) {
  return (
    <>
      {head("c_surfaceWater")}
      <p className="hint">{t("surfWaterHint")}</p>
      {water && (
        <>
          <dl><dt>{t("roadLength")}</dt><dd>{withUnit("length", water.length, 1)}</dd><dt>{t("surfDrop")}</dt><dd>{formatNumber(water.drop, 2)} m</dd></dl>
          <div className="applyrow"><button className="primary" disabled={busy} onClick={() => void run(async () => (await surfaceJob({ do: "water", id, x: water.path[0][0], y: water.path[0][1], layer: "SU_AKIS" }), await onDrawn()))}>{t("c_surfaceDraw")}</button></div>
        </>
      )}
    </>
  );
}
