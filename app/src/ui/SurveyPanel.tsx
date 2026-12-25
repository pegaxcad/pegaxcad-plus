import { useEffect, useState, type RefObject } from "react";
import { formatCount, formatNumber, formatPlain, formatSheet, sheet, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, pickOutput, pickSurvey, survey, writeText, type Column, type Message, type P2, type PointFormat, type SurveyDrawn, type SurveyFit, type SurveyPreview, type SurveySettings, type SurveySolution, type Traverse,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, csv, Num, Table, Text, PanelHead } from "./form";

/** `pegax_survey::Settings::default` */
export const SURVEY_DEFAULTS: SurveySettings = {
  book: "", angle: "gon", direction: 10, distance: 5, distancePpm: 5, centering: 2, refraction: 0.13, scale: 0, route: "", back: "", ahead: "", geoid: true, average: true, pairs: "", affine: false, layer: "",
};
const TABS = ["points", "book", "route", "fit"] as const;
export type SurveyTab = (typeof TABS)[number];
type Tab = SurveyTab;
const SEPARATORS = ["tab", "semicolon", "comma", "space"] as const;
const COLUMNS: readonly Column[] = ["skip", "name", "east", "north", "z", "code", "lat", "lon", "height"];
const COLOR = "#4fb3d9";
const WARN = "#f2a33a";
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const key = (s: string) => t(`survey${s}` as MessageKey);
/** Hata elipsi; `k` kez büyütülmüş. */
function ellipse(at: P2, [a, b, turn]: readonly [number, number, number], unit: number, k: number): P2[] {
  const w = turn * unit;
  return Array.from({ length: 37 }, (_, i) => {
    const [u, v] = [k * a * Math.cos((i * Math.PI) / 18), k * b * Math.sin((i * Math.PI) / 18)];
    return [at[0] + u * Math.sin(w) + v * Math.cos(w), at[1] + u * Math.cos(w) - v * Math.sin(w)];
  });
}

interface Props {
  open: boolean;
  onClose(): void;
  /** değişince istenen sekme açılır */
  goto: { tab: Tab };
  canvas: RefObject<CanvasHandle | null>;
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  epsg: number;
  visible: readonly boolean[];
  settings: SurveySettings | undefined;
  onChange(s: SurveySettings): void;
  /** çizim değişti: ekran yenilenir */
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

export function SurveyPanel({ open, onClose, goto, canvas, path, epsg, visible, settings: given, onChange, onDrawn, onMessage }: Props) {
  const s = { ...SURVEY_DEFAULTS, ...given };
  const [tab, setTab] = useState<Tab>("points");
  useEffect(() => setTab(goto.tab), [goto]);
  const [file, setFile] = useState("");
  const [found, setFound] = useState<SurveyPreview | null>(null);
  const [format, setFormat] = useState<PointFormat | null>(null);
  const [decimals, setDecimals] = useState(3);
  const [solution, setSolution] = useState<SurveySolution | null>(null);
  const [traverse, setTraverse] = useState<Traverse | null>(null);
  const [fit, setFit] = useState<SurveyFit | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  /** görünüm değiştirildikçe artar: elipsler yeniden ölçeklenir */
  const [view, setView] = useState(0);
  const set = (c: Partial<SurveySettings>) => onChange({ ...s, ...c });
  const layer = s.layer.trim() || t("surveyLayerName");
  const unit = s.angle === "gon" ? Math.PI / 200 : Math.PI / 180;
  const small = s.angle === "gon" ? "cc" : "″";
  const problem = (e: unknown, title = t("survey")) => onMessage({ kind: "error", title, text: errorText(e) });

  /** Süren iş varken düğmeler kapalıdır. */
  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      problem(e);
    } finally {
      setBusy(false);
    }
  };

  // hesap, girdi değiştikçe yenilenir
  const input = JSON.stringify(tab === "book" ? [s.book, s.angle, s.direction, s.distance, s.distancePpm, s.centering, s.refraction, s.scale] : tab === "route" ? [s.book, s.angle, s.refraction, s.scale, s.route, s.back, s.ahead] : [s.pairs, s.affine]);
  useEffect(() => {
    if (!open || tab === "points") return setFault("");
    let live = true;
    const empty = tab === "fit" ? !s.pairs.trim() : !s.book.trim() || (tab === "route" && !s.route.trim());
    const timer = setTimeout(async () => {
      try {
        const r = empty ? null : tab === "book" ? await survey<SurveySolution>({ do: "solve", settings: s }) : tab === "route" ? await survey<Traverse>({ do: "traverse", settings: s }) : await survey<SurveyFit>({ do: "fit", settings: s });
        if (!live) return;
        if (tab === "book") setSolution(r as SurveySolution | null);
        else if (tab === "route") setTraverse(r as Traverse | null);
        else setFit(r as SurveyFit | null);
        setFault("");
      } catch (e) {
        if (!live) return;
        (tab === "book" ? setSolution : tab === "route" ? setTraverse : setFit)(null);
        setFault(errorText(e));
      }
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, tab, input]);

  // çizimdeki önizleme
  useEffect(() => {
    const sketch: Sketch = { shapes: [], marks: [] };
    if (open && tab === "book" && solution) {
      const at = new Map(solution.points.map((p) => [p.name, p.at]));
      const rays = new Map(solution.residuals.map((r) => [[r.from, r.to].sort().join("\n"), r]));
      solution.residuals.filter((r) => r.out).forEach((r) => rays.set([r.from, r.to].sort().join("\n"), r));
      for (const r of rays.values()) {
        const ends = [at.get(r.from), at.get(r.to)];
        if (ends[0] && ends[1]) sketch.shapes.push({ points: ends as P2[], color: r.out ? WARN : COLOR, dashed: r.kind === "height", width: r.out ? 2 : 1 });
      }
      // elipsler görülecek kadar büyütülür: en büyüğü 24 piksel
      const largest = Math.max(1e-9, ...solution.points.map((p) => p.ellipse?.[0] ?? 0));
      const k = (24 * (canvas.current?.pixel() ?? 1)) / largest;
      for (const p of solution.points.slice(0, 3000)) {
        if (p.ellipse) sketch.shapes.push({ points: ellipse(p.at, p.ellipse, unit, k), closed: true, color: WARN });
        sketch.marks.push({ at: p.at, color: COLOR, square: p.kind === "known", label: p.name });
      }
    }
    if (open && tab === "route" && traverse) {
      sketch.shapes.push({ points: traverse.legs.map((l) => l.at), color: COLOR, width: 2 });
      sketch.marks.push(...traverse.legs.map((l) => ({ at: l.at, color: COLOR, label: l.name })));
    }
    if (open || solution || traverse) canvas.current?.sketch(sketch, 2);
  }, [open, tab, solution, traverse, view]);

  const read = async (target: string, f: PointFormat | null) => {
    const r = await survey<SurveyPreview>({ do: "read", path: target, format: f });
    setFile(target);
    setFound(r);
    setFormat(f ?? r.format);
    return r;
  };
  const reform = (c: Partial<PointFormat>) => {
    const f = { ...format!, ...c };
    setFormat(f);
    // ayraç değişince sütunlar yeniden tahmin edilmez; kullanıcı seçer
    void read(file, f).catch((e) => problem(e));
  };
  const drawn = async (r: SurveyDrawn, note = "") => {
    await onDrawn();
    const text = [t("surveyAdded", formatCount(r.added), layer)];
    if (r.replaced) text.push(t("surveyReplaced", formatCount(r.replaced)));
    if (r.missing) text.push(t("surveyNoGeoid", formatCount(r.missing)));
    onMessage({ kind: "done", title: t("survey"), text: note || text.join(" ") });
  };
  const draw = (route: boolean) => act(async () => {
    await drawn(await survey<SurveyDrawn>({ do: "draw", settings: s, layer, route }));
    canvas.current?.frame((route ? traverse!.legs : solution!.points).map((p) => p.at));
    setView((n) => n + 1);
  });
  /** Alet dosyası deftere eklenir. */
  const append = (r: SurveyPreview) => {
    const [text, angle] = r.book!;
    onChange({ ...s, book: s.book.trim() ? `${s.book.trimEnd()}\n${text}` : text, angle: s.book.trim() ? s.angle : angle });
    if (s.book.trim() && angle !== s.angle) throw new Error(t("surveyUnits"));
    setTab("book");
  };
  const report = (suffix: string, rows: (string | number | null)[][]) =>
    act(async () => {
      const target = await pickOutput(path, suffix, ["csv", "txt"]);
      if (!target) return;
      await writeText(target, csv(rows));
      onMessage({ kind: "done", title: t("saved", fileName(target)), text: t("surveyReportText") });
    });

  const layerField = <Text label={t("surveyLayer")} value={s.layer} placeholder={t("surveyLayerName")} onChange={(layer) => set({ layer })} />;
  const angle = (v: number | null, write = formatPlain) => (v === null ? null : write(v, s.angle === "gon" ? 4 : 5));
  const mm = (v: number | null) => (v === null ? null : formatNumber(v * 1000, 1));

  return (
    <aside className="terrain survey" hidden={!open} aria-label={t("survey")}>
      <PanelHead title={t("survey")} onClose={onClose} />
      <div className="tabs" role="group" aria-label={t("survey")}>
        {TABS.map((v) => <button key={v} aria-pressed={tab === v} onClick={() => setTab(v)}>{key(capital(v))}</button>)}
      </div>

      {tab === "points" && (
        <>
          <div className="tools">
            <button disabled={busy} onClick={() => act(async () => {
              const target = await pickSurvey();
              if (target) await read(target, null);
            })}>{t("surveyOpen")}</button>
            <button disabled={busy} onClick={() => act(async () => {
              const target = await pickOutput(path, t("surveySuffixPoints"), ["txt", "csv"]);
              if (!target) return;
              const given = format ?? { separator: target.toLowerCase().endsWith(".csv") ? "semicolon" : "space", columns: ["name", "east", "north", "z", "code"], skip: 0, decimals };
              const n = await survey<number>({ do: "export", path: target, format: { ...given, decimals }, crs: epsg, visible });
              onMessage({ kind: "done", title: t("saved", fileName(target)), text: t("surveyWritten", formatCount(n)) });
            })}>{t("surveyExport")}</button>
          </div>
          {!found && <p className="hint">{t("surveyPointsHint")}</p>}
          {found && format && (
            <>
              <h2>{fileName(file)}</h2>
              {found.book && (
                <>
                  <p>{t("surveyInstrument")}</p>
                  <div className="tools"><button onClick={() => act(async () => append(found))}>{t("surveyToBook")}</button></div>
                </>
              )}
              {!found.book && (
                <>
                  <div className="pair">
                    <Choice label={t("surveySeparator")} value={format.separator} options={SEPARATORS.map((v) => [v, key(`Separator${capital(v)}`)] as const)} onChange={(separator) => reform({ separator })} />
                    <Num label={t("surveySkip")} value={format.skip} min={0} max={1e6} onChange={(v) => v !== null && Number.isInteger(v) && reform({ skip: v })} />
                  </div>
                  <div className="grid">
                    <table>
                      <thead>
                        <tr>
                          {Array.from({ length: Math.min(30, Math.max(format.columns.length, ...found.rows.map((r) => r.length))) }, (_, i) => (
                            <th key={i}>
                              <select aria-label={t("surveyColumn", i + 1)} value={format.columns[i] ?? "skip"} onChange={(e) => {
                                const columns = Array.from({ length: Math.max(format.columns.length, i + 1) }, (_, k) => format.columns[k] ?? "skip");
                                reform({ columns: columns.map((c, k): Column => (k === i ? (e.target.value as Column) : c === e.target.value ? "skip" : c)) });
                              }}>
                                {COLUMNS.map((c) => <option key={c} value={c}>{key(`Column${capital(c)}`)}</option>)}
                              </select>
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>{found.rows.map((r, i) => <tr key={i}>{r.map((c, k) => <td key={k}>{c}</td>)}</tr>)}</tbody>
                    </table>
                  </div>
                </>
              )}
              <p role="status">{t("surveyFound", formatCount(found.count))}{found.bad.length > 0 && !found.book && <span className="warn"> {t("surveyBad", formatCount(found.bad.length), found.bad.slice(0, 8).join(", ") + (found.bad.length > 8 ? "…" : ""))}</span>}</p>
              {found.repeats.length > 0 && (
                <p className="hint">{t("surveyRepeats", formatCount(found.repeats.length), found.repeats[0].name, formatNumber(found.repeats[0].spread * 100, 1), formatNumber(found.repeats[0].dz * 100, 1))}</p>
              )}
              <Check label={t("surveyAverage")} value={s.average} onChange={(average) => set({ average })} />
              {format.columns.includes("height") && <Check label={t("surveyGeoid")} title={t("surveyGeoidTitle")} value={s.geoid} onChange={(geoid) => set({ geoid })} />}
              {layerField}
              <div className="tools">
                <button className="wide" disabled={busy || !found.count} onClick={() => act(async () => {
                  await drawn(await survey<SurveyDrawn>({ do: "import", path: file, format: found.book ? null : format, crs: epsg, geoid: s.geoid, average: s.average, layer }));
                  canvas.current?.zoomAll();
                })}>{t("surveyDraw")}</button>
              </div>
            </>
          )}
          <Num label={t("surveyDecimals")} value={decimals} min={0} max={8} onChange={(v) => v !== null && Number.isInteger(v) && setDecimals(v)} />
          <p className="hint">{t("surveyExportHint")}</p>
        </>
      )}

      {(tab === "book" || tab === "route") && (
        <>
          <div className="tools">
            <button disabled={busy} onClick={() => act(async () => {
              const target = await pickSurvey();
              if (!target) return;
              const r = await read(target, null);
              if (!r.book) throw new Error(t("surveyNotInstrument"));
              append(r);
            })}>{t("surveyInstrumentOpen")}</button>
            <button disabled={busy || !s.book.trim()} title={t("surveyKnownTitle")} onClick={() => act(async () => {
              const r = await survey<{ text: string; count: number }>({ do: "known", settings: s, visible });
              if (r.count) set({ book: r.text + s.book });
              onMessage({ kind: "done", title: t("survey"), text: t("surveyKnownFound", formatCount(r.count)) });
            })}>{t("surveyKnown")}</button>
          </div>
          <Choice label={t("surveyAngle")} value={s.angle} options={[["gon", t("surveyAngleGon")], ["degree", t("surveyAngleDegree")]]} onChange={(angle) => set({ angle })} />
          <label className="field">{t("surveyBookText")}
            <textarea rows={tab === "book" ? 12 : 5} spellCheck={false} wrap="off" value={s.book} placeholder={t("surveyBookExample")} onChange={(e) => set({ book: e.target.value })} />
          </label>
          <details>
            <summary>{t("surveyBookHelp")}</summary>
            <p className="hint pre">{t("surveyBookHelpText")}</p>
          </details>
          <details>
            <summary>{t("surveySettings")}</summary>
            <div className="pair">
              <Num label={t("surveyDirection")} title={t("surveyDirectionTitle")} value={s.direction} min={0.01} max={1e5} onChange={(v) => v && set({ direction: v })} />
              <Num label={t("surveyCentering")} value={s.centering} min={0} max={1e4} onChange={(v) => v !== null && set({ centering: v })} />
              <Num label={t("surveyDistance")} value={s.distance} min={0.01} max={1e4} onChange={(v) => v && set({ distance: v })} />
              <Num label={t("surveyDistancePpm")} value={s.distancePpm} min={0} max={1e4} onChange={(v) => v !== null && set({ distancePpm: v })} />
              <Num label={t("surveyRefraction")} value={s.refraction} min={-2} max={2} onChange={(v) => v !== null && set({ refraction: v })} />
              <Num label={t("surveyScale")} title={t("surveyScaleTitle")} value={s.scale} min={-5000} max={5000} onChange={(v) => v !== null && set({ scale: v })} />
            </div>
            <div className="tools"><button className="wide" disabled={busy} title={t("surveyScaleTitle")} onClick={() => act(async () => set({ scale: await survey<number>({ do: "scale", settings: s, crs: epsg }) }))}>{t("surveyScaleFind")}</button></div>
          </details>
        </>
      )}
      {tab === "route" && (
        <>
          <Text label={t("surveyRouteBack")} value={s.back} onChange={(back) => set({ back })} />
          <Text label={t("surveyRoutePoints")} value={s.route} placeholder="P1 P2 P3" onChange={(route) => set({ route })} />
          <Text label={t("surveyRouteAhead")} value={s.ahead} onChange={(ahead) => set({ ahead })} />
        </>
      )}
      {tab === "fit" && (
        <>
          <p className="hint">{t("surveyFitHint")}</p>
          <label className="field">{t("surveyPairs")}
            <textarea rows={6} spellCheck={false} wrap="off" value={s.pairs} placeholder={"1 500100.000 4204200.000 500062.150 4204015.480"} onChange={(e) => set({ pairs: e.target.value })} />
          </label>
          <Choice label={t("surveyFitKind")} value={s.affine ? "1" : "0"} options={[["0", t("surveyHelmert")], ["1", t("surveyAffine")]]} onChange={(v) => set({ affine: v === "1" })} />
        </>
      )}
      {fault && <p className="warn" role="status">{fault}</p>}

      {tab === "book" && solution && <Solved s={solution} unit={small} angle={angle} mm={mm} />}
      {tab === "book" && solution && (
        <>
          {layerField}
          <div className="tools">
            <button disabled={busy || !solution.points.length} onClick={() => draw(false)}>{t("surveyDraw")}</button>
            <button disabled={busy} onClick={() => report(t("surveySuffixBook"), bookRows(solution, small))}>{t("surveyReport")}</button>
          </div>
        </>
      )}

      {tab === "route" && traverse && (
        <>
          <h2>{t("surveyClosing")}</h2>
          <Table head={["", t("surveyValue"), t("surveyLimit")]} warn={(i) => !closings(traverse, small)[i].ok} rows={closings(traverse, small).map((c) => [c.name, c.value, c.limit])} />
          <p role="status" className={closings(traverse, small).some((c) => !c.ok) ? "warn" : "hint"}>{closings(traverse, small).length ? t(closings(traverse, small).every((c) => c.ok) ? "surveyInside" : "surveyOver") : t("surveyOpenRoute")} {t("surveyRouteLength", formatNumber(traverse.length, 3))}</p>
          <Table head={[t("surveyPoint"), t("surveyBreak"), t("surveyAzimuth"), t("surveySide"), "Y", "X", "Z"]}
            rows={traverse.legs.map((l) => [l.name, angle(l.angle), angle(l.azimuth), l.length && formatPlain(l.length, 3), formatPlain(l.at[0], 3), formatPlain(l.at[1], 3), l.z === null ? "" : formatPlain(l.z, 3)])} />
          {layerField}
          <div className="tools">
            <button disabled={busy} onClick={() => draw(true)}>{t("surveyDraw")}</button>
            <button disabled={busy} onClick={() => report(t("surveySuffixRoute"), [
              ...closings(traverse, small).map((c) => [c.name, sheet(c.value), sheet(c.limit)]), [],
              [t("surveyPoint"), t("surveyBreak"), t("surveyAzimuth"), t("surveySide"), t("surveySideDifference"), "Y", "X", "Z"],
              ...traverse.legs.map((l) => [l.name, angle(l.angle, formatSheet), angle(l.azimuth, formatSheet), l.length && formatSheet(l.length, 4), l.difference === null ? null : formatSheet(l.difference, 4), formatSheet(l.at[0], 4), formatSheet(l.at[1], 4), l.z === null ? null : formatSheet(l.z, 4)]),
            ])}>{t("surveyReport")}</button>
          </div>
        </>
      )}

      {tab === "fit" && fit && (
        <>
          {fit.bad.length > 0 && <p className="warn">{t("surveyBadRows", fit.bad.join(", "))}</p>}
          {!fit.fit ? <p className="warn" role="status">{t("error_survey_pairs")}</p> : (
            <>
              <dl>
                <dt>{t("surveyFitScale")}</dt><dd>{fit.fit.scale.slice(0, s.affine ? 2 : 1).map((v) => formatNumber(v, 8)).join(" / ")}</dd>
                <dt>{t("surveyFitTurn")}</dt><dd>{formatNumber((fit.fit.turn * 200) / Math.PI, 5)}</dd>
                <dt>{t("surveyFitQuality")}</dt><dd>{fit.fit.s0 === null ? "–" : mm(fit.fit.s0)}</dd>
              </dl>
              <Table head={[t("surveyPoint"), "vY (mm)", "vX (mm)"]} rows={fit.fit.residuals.map((r, i) => [fit.names[i], mm(r[0]), mm(r[1])])} warn={(i) => i === fit.fit!.suspect} />
              {fit.fit.suspect !== null && <p className="warn" role="alert">{t("surveySuspect", fit.names[fit.fit.suspect])} <button onClick={() => {
                // satır silinmez, açıklamaya çevrilir
                const name = fit.names[fit.fit!.suspect!];
                set({ pairs: s.pairs.split("\n").map((l) => (l.trim().split(/[\s;]+/)[0] === name ? `# ${l.trim()}` : l)).join("\n") });
              }}>{t("surveyExclude")}</button></p>}
              <div className="tools">
                <button className="wide" disabled={busy} title={t("surveyApplyTitle")} onClick={() => act(async () => {
                  const r = await survey<SurveyDrawn>({ do: "apply", settings: s, visible });
                  await drawn(r, t("surveyApplied", formatCount(r.added)) + (r.missing ? ` ${t("surveyNotApplied", formatCount(r.missing))}` : ""));
                  canvas.current?.zoomAll();
                })}>{t("surveyApply")}</button>
              </div>
            </>
          )}
        </>
      )}
    </aside>
  );
}

/** Poligonun hataları ve sınırları. */
function closings(r: Traverse, small: string) {
  const m = (v: number) => `${formatNumber(v * 100, 1)} cm`;
  const list = [
    r.angle && { name: t("surveyCloseAngle"), value: `${formatNumber(r.angle.value, 1)} ${small}`, limit: `${formatNumber(r.angle.limit, 1)} ${small}`, ok: r.angle.ok },
    r.across && { name: t("surveyCloseAcross"), value: m(r.across.value), limit: m(r.across.limit), ok: r.across.ok },
    r.along && { name: t("surveyCloseAlong"), value: m(r.along.value), limit: m(r.along.limit), ok: r.along.ok },
    r.height && { name: t("surveyCloseHeight"), value: m(r.height.value), limit: m(r.height.limit), ok: r.height.ok },
  ];
  return list.filter((c) => !!c);
}
const kindOf = (k: string) => key(`Kind${capital(k)}`);

function Solved({ s, unit, angle, mm }: { s: SurveySolution; unit: string; angle(v: number | null): string | null; mm(v: number | null): string | null }) {
  // önce uyuşumsuzlar, sonra sınırına en yakın ölçüler
  const worst = [...s.residuals].sort((a, b) => Number(b.out) - Number(a.out) || (b.tau ?? 0) - (a.tau ?? 0)).slice(0, 12);
  const out = s.residuals.filter((r) => r.out).length;
  const quality = (q: SurveySolution["plan"]) => (q ? `${formatNumber(q.s0, 2)} (${q.dof})` : "–");
  const size = Math.max(0, ...s.points.map((p) => (p.s ? Math.hypot(...p.s) : 0)));
  const checks = s.checks.filter((c) => c.collimation !== null || c.index !== null || c.worst);
  return (
    <>
      {s.bad.length > 0 && <p className="warn">{t("surveyBadRows", s.bad.slice(0, 12).join(", "))}</p>}
      {s.missing.length > 0 && <p className="warn">{t("surveyMissing", s.missing.slice(0, 12).join(", ") + (s.missing.length > 12 ? "…" : ""))}</p>}
      <h2>{t("surveyResult")}</h2>
      <dl>
        <dt title={t("surveyS0Title")}>{t("surveyS0Plan")}</dt><dd>{quality(s.plan)}</dd>
        <dt title={t("surveyS0Title")}>{t("surveyS0Height")}</dt><dd>{quality(s.height)}</dd>
        <dt>{t("surveyWorstPoint")}</dt><dd className={size > 0.08 ? "warn" : undefined}>{size ? `${formatNumber(size * 100, 1)} cm` : "–"}</dd>
      </dl>
      <p role="status" className={out ? "warn" : "hint"}>{out ? t("surveyOut", formatCount(out)) : s.plan?.limit || s.height?.limit ? t("surveyClean") : t("surveyNoTest")}</p>
      <Table head={[t("surveyPoint"), "Y", "X", "Z", "sY", "sX", "sZ (mm)"]} rows={s.points.slice(0, 200).map((p) => [p.name, formatPlain(p.at[0], 3), formatPlain(p.at[1], 3), p.z === null ? "" : formatPlain(p.z, 3), mm(p.s?.[0] ?? null), mm(p.s?.[1] ?? null), mm(p.sz)])} />
      {s.points.length > 200 && <p className="hint">{t("surveyMore", formatCount(s.points.length - 200))}</p>}
      {worst.length > 0 && (
        <details open={!!out}>
          <summary>{t("surveyResiduals")}</summary>
          <Table head={[t("surveyMeasure"), t("surveyValue"), "v", "τ"]} warn={(i) => worst[i].out}
            rows={worst.map((r) => [`${kindOf(r.kind)} ${r.from}–${r.to}`, r.kind === "direction" ? angle(r.value) : formatPlain(r.value, 3), `${formatNumber(r.v, 1)} ${r.kind === "direction" ? unit : "mm"}`, r.tau === null ? "–" : formatNumber(r.tau, 2)])} />
        </details>
      )}
      {checks.length > 0 && (
        <details>
          <summary>{t("surveyChecks")}</summary>
          <Table head={[t("surveyStation"), t("surveyCollimation", unit), t("surveyIndex", unit), t("surveySpread", unit)]}
            rows={checks.map((c) => [c.station, c.collimation === null ? "–" : formatNumber(c.collimation, 1), c.index === null ? "–" : formatNumber(c.index, 1), c.worst ? `${formatNumber(c.spread, 1)} (${c.worst})` : "–"])} />
        </details>
      )}
    </>
  );
}
function bookRows(s: SurveySolution, unit: string): (string | number | null)[][] {
  const n = (v: number | null | undefined, d: number) => (v === null || v === undefined ? null : formatSheet(v, d));
  const quality = (name: string, q: SurveySolution["plan"]) => (q ? [[name, n(q.s0, 4), t("surveyDof"), q.dof, "τ", n(q.limit, 3)]] : []);
  return [
    ...quality(t("surveyS0Plan"), s.plan), ...quality(t("surveyS0Height"), s.height), [],
    [t("surveyPoint"), t("surveyKind"), "Y", "X", "Z", t("surveyColumnCode"), "sY (mm)", "sX (mm)", "sZ (mm)", "a (mm)", "b (mm)", t("surveyAzimuth")],
    ...s.points.map((p) => [p.name, kindOf(p.kind), n(p.at[0], 4), n(p.at[1], 4), n(p.z, 4), p.code, n(p.s && p.s[0] * 1000, 2), n(p.s && p.s[1] * 1000, 2), n(p.sz && p.sz * 1000, 2), n(p.ellipse && p.ellipse[0] * 1000, 2), n(p.ellipse && p.ellipse[1] * 1000, 2), n(p.ellipse && p.ellipse[2], 4)]), [],
    [t("surveyMeasure"), t("surveyFrom"), t("surveyTo"), t("surveyValue"), "v", "", t("surveyRedundancy"), "τ", ""],
    ...s.residuals.map((r) => [kindOf(r.kind), r.from, r.to, n(r.value, 5), n(r.v, 2), r.kind === "direction" ? unit : "mm", n(r.r, 3), n(r.tau, 2), r.out ? t("surveyOutMark") : ""]),
  ];
}
