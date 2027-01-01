import { useEffect, useState, type RefObject } from "react";
import { formatCount, formatNumber, t, type MessageKey } from "../i18n";
import {
  errorText, fileName, pickOutput, pickSurvey, survey, type Message, type P2, type SurveyDrawn, type SurveyFit, type SurveyPreview, type SurveySettings,
} from "./api";
import type { CanvasHandle } from "./Canvas";
import { Choice, Num, Table, Text } from "./form";
import { useConfirm, useParts, useShow } from "./jobs";

/** `pegax_survey::Settings::default` */
export const SURVEY_DEFAULTS: SurveySettings = {
  book: "", angle: "gon", direction: 10, distance: 5, distancePpm: 5, centering: 2, refraction: 0.13, scale: 0, route: "", back: "", ahead: "", geoid: true, average: true, pairs: "", affine: false, layer: "",
};
const SEPARATORS = ["tab", "semicolon", "comma", "space"] as const;
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const key = (s: string) => t(`survey${s}` as MessageKey);
interface Props {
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
/** Gösterilen noktaların rengi. */
const COLOR = "#4fb3d9";

export function SurveyPanel({ canvas, path, epsg, visible, settings: given, onChange, onDrawn, onMessage }: Props) {
  const s = { ...SURVEY_DEFAULTS, ...given };
  const on = useParts("survey");
  const show = useShow();
  const [separator, setSeparator] = useState<(typeof SEPARATORS)[number]>("space");
  const [decimals, setDecimals] = useState(3);
  const [fit, setFit] = useState<SurveyFit | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const set = (c: Partial<SurveySettings>) => onChange({ ...s, ...c });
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

  useEffect(() => {
    if (!on("fit")) return setFault("");
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const r = s.pairs.trim() ? await survey<SurveyFit>({ do: "fit", settings: s }) : null;
        if (live) setFit(r), setFault("");
      } catch (e) {
        if (live) setFit(null), setFault(errorText(e));
      }
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [on("fit"), s.pairs, s.affine]);

  /** Alet dosyası deftere eklenir. */
  const append = (r: SurveyPreview) => {
    const [text, angle] = r.book!;
    onChange({ ...s, book: s.book.trim() ? `${s.book.trimEnd()}\n${text}` : text, angle: s.book.trim() ? s.angle : angle });
    if (s.book.trim() && angle !== s.angle) throw { text: t("surveyUnits") };
  };
  /** Nokta çiftleri çizimden: önce ölçülen, sonra gerçek yeri. */
  const fromDrawing = () => show(async (io) => {
    const rows: string[] = [];
    const pairs: [P2, P2][] = [];
    io.draw(() => ({ shapes: pairs.map((points) => ({ points, color: COLOR, width: 2 })), marks: pairs.flat().map((at) => ({ at, color: COLOR })) }));
    const first = s.pairs.split("\n").filter((l) => l.trim() && !l.trim().startsWith("#")).length;
    for (;;) {
      const a = await io.point(t("flFitFrom"));
      if (!a || !("p" in a)) break;
      const b = await io.point(t("flFitTo"), { from: a.p });
      if (!b || !("p" in b)) break;
      pairs.push([a.p, b.p]);
      rows.push([`${first + pairs.length}`, ...a.p, ...b.p].map((v) => (typeof v === "number" ? v.toFixed(4) : v)).join(" "));
      io.repaint();
    }
    if (rows.length) set({ pairs: [s.pairs.trimEnd(), ...rows].filter(Boolean).join("\n") });
  });
  useConfirm(on("fit"), async () => {
    if (!s.pairs.trim()) return true;
    // önizleme bitmeden de basılabilir
    if (!(fit ?? (await survey<SurveyFit>({ do: "fit", settings: s }).catch(() => null)))?.fit) return false;
    const r = await survey<SurveyDrawn>({ do: "apply", settings: s, visible }).catch((e) => problem(e));
    if (!r) return false;
    await onDrawn();
    onMessage({ kind: "done", title: t("editTransform").replace(/…$/, ""), text: t("surveyApplied", formatCount(r.added)) + (r.missing ? ` ${t("surveyNotApplied", formatCount(r.missing))}` : "") });
    canvas.current?.zoomAll();
  });
  useConfirm(on("stake"), async () => {
    try {
      const target = await pickOutput(path, t("surveySuffixPoints"), separator === "semicolon" || separator === "comma" ? ["csv", "txt"] : ["txt", "csv"]);
      if (!target) return false;
      const n = await survey<number>({ do: "export", path: target, format: { separator, columns: ["name", "east", "north", "z", "code"], skip: 0, decimals }, crs: epsg, visible });
      onMessage({ kind: "done", title: t("saved", fileName(target)), text: t("surveyWritten", formatCount(n)) });
    } catch (e) {
      problem(e);
      return false;
    }
  });

  const mm = (v: number | null) => (v === null ? null : formatNumber(v * 1000, 1));

  return (
    <div className="jobform survey" aria-label={t("survey")}>
      {on("book") && (
        <>
          <div className="tools">
            <button disabled={busy} onClick={() => act(async () => {
              const target = await pickSurvey();
              if (!target) return;
              const r = await survey<SurveyPreview>({ do: "read", path: target, format: null });
              if (!r.book) throw { text: t("surveyNotInstrument") };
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
            <textarea rows={12} spellCheck={false} wrap="off" value={s.book} placeholder={t("surveyBookExample")} onChange={(e) => set({ book: e.target.value })} />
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
          <Text label={t("surveyLayer")} value={s.layer} placeholder={t("surveyLayerName")} onChange={(layer) => set({ layer })} />
        </>
      )}
      {on("fit") && (
        <>
          <p className="hint">{t("surveyFitHint")}</p>
          <label className="field">{t("surveyPairs")}
            <textarea rows={6} spellCheck={false} wrap="off" value={s.pairs} placeholder={"1 500100.000 4204200.000 500062.150 4204015.480"} onChange={(e) => set({ pairs: e.target.value })} />
          </label>
          <Choice label={t("surveyFitKind")} value={s.affine ? "1" : "0"} options={[["0", t("surveyHelmert")], ["1", t("surveyAffine")]]} onChange={(v) => set({ affine: v === "1" })} />
          <div className="tools"><button onClick={() => void fromDrawing()}>{t("jobShow")}</button></div>
        </>
      )}
      {fault && <p className="warn" role="status">{fault}</p>}
      {on("fit") && fit && (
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
            </>
          )}
        </>
      )}
      {on("stake") && (
        <>
          <Choice label={t("surveySeparator")} value={separator} options={SEPARATORS.map((v) => [v, key(`Separator${capital(v)}`)] as const)} onChange={(v) => setSeparator(v as typeof separator)} />
          <Num label={t("surveyDecimals")} value={decimals} min={0} max={8} onChange={(v) => v !== null && Number.isInteger(v) && setDecimals(v)} />
          <p className="hint">{t("surveyExportHint")}</p>
        </>
      )}
    </div>
  );
}
