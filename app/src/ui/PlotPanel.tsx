import { useEffect, useImperativeHandle, useRef, useState, type Ref, type RefObject } from "react";
import { formatCount, formatNumber, locale, t, type MessageKey } from "../i18n";
import { errorText, fileName, pickOutput, pickPdfPath, plot, showOutput, type LayerRow, type Message, type Paper, type PlotJob, type PlotOutput, type PlotSettings, type Template, type UtilitySettings } from "./api";
import type { CanvasHandle } from "./Canvas";
import { Check, Choice, Num, Text, PanelHead, useHold, type OnHold } from "./form";
import { Checks } from "./rows";
import { ready, useLibrary } from "./TemplateView";
import { VIEW } from "../drawing/view";
import { MapPainter, type Convert, type TileSource } from "../render/tiles";
import { settings } from "./settings";

/** `pegax_plot::Settings::default` */
export const PLOT_DEFAULTS: PlotSettings = {
  paper: "A3", landscape: true, scale: 1000, split: "one", center: null, grid: true, pointLabels: false, black: false, terrain: true, key: true, lineWidth: 0.13,
  profileScale: 1000, profileHeight: 100, crossScale: 200, project: "", title: "", owner: "", drawn: "", checked: "", approved: "", date: "",
};
const PAPERS: readonly Paper[] = ["A0", "A1", "A2", "A3", "A4"];
const SCALES = [100, 200, 250, 500, 1000, 2000, 5000, 10000, 25000];
const VIEWS = ["plan", "profile", "cross"] as const;
const SPLITS = ["one", "grid", "strip"] as const;
/** antet */
const TITLES = ["project", "title", "owner", "drawn", "checked", "approved"] as const;
/** `pegax_plot::Words`; anahtarı `plotWord…` */
const WORDS = [
  "project", "title", "owner", "drawn", "checked", "approved", "date", "scale", "system", "sheet", "key", "north", "profile", "cross", "horizontal", "vertical",
  "station", "ground", "design", "formation", "difference", "grade", "curves", "offset", "cut", "fill", "strip",
] as const;
const COLOR = "#ff7a59";

const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const word = (k: string) => t(`plotWord${capital(k)}` as MessageKey);
export const today = () => new Date().toLocaleDateString(locale, { day: "2-digit", month: "2-digit", year: "numeric" });

/** Paftaya basılan sözcükler (`pegax_plot::Words`). */
export const plotWords = (system: string): Record<string, string> => ({ ...Object.fromEntries(WORDS.map((k) => [k, word(k)])), decimal: formatNumber(0.5, 1)[1], systemName: system });

export interface PlotHandle {
  /** Tek paftanın ortası. */
  click(p: { x: number; y: number }): void;
  show(view: PlotJob["view"]): void;
}
interface Props {
  ref: Ref<PlotHandle>;
  open: boolean;
  onClose(): void;
  onHold: OnHold;
  canvas: RefObject<CanvasHandle | null>;
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  /** koordinat sisteminin adı */
  system: string;
  visible: readonly boolean[];
  layers: readonly LayerRow[];
  settings: PlotSettings | undefined;
  onChange(s: PlotSettings): void;
  /** değişince önizleme yenilenir: düzenleme numarası ve arazi sonucu */
  revision: number;
  results: unknown;
  onMessage(m: Message | null): void;
  /** arka plan haritası ve çizim koordinatına çevrilmesi */
  map: TileSource | null;
  convert: Convert;
  /** kanal kesitleri için altyapı ayarları */
  utility: UtilitySettings | undefined;
  /** şablon düzenleyicisi */
  onTemplate(): void;
}

export function PlotPanel({ ref, open, onClose, onHold, canvas, path, system, visible, layers, settings: given, onChange, revision, results, onMessage, map, convert, utility, onTemplate }: Props) {
  const [library] = useLibrary(open);
  const s = given ?? PLOT_DEFAULTS;
  const [view, setView] = useState<PlotJob["view"]>("plan");
  const [found, setFound] = useState<PlotOutput | null>(null);
  const [fault, setFault] = useState("");
  /** sığdırınca görünüm paftaya açılır */
  const reframe = useRef(false);
  const [writing, setWriting] = useState(false);
  const [show, setShow] = useState(localStorage.getItem("ciktiyiAc") !== "0");
  const set = (c: Partial<PlotSettings>) => onChange({ ...s, ...c });

  const words = plotWords(system);
  const job: PlotJob = { view, settings: { ...s, date: s.date || today() }, words, visible: s.hidden ? layers.map((l) => !s.hidden!.includes(l.name)) : visible, ...(s.template?.kind === "sewer" && utility && { utility }) };
  const key = JSON.stringify(job);

  // önizleme: paftaların yeri ve sayısı
  useEffect(() => {
    if (!open) return;
    let live = true;
    const timer = setTimeout(() => {
      plot(job).then(
        (r) => live && (setFound(r), setFault("")),
        (e) => live && (setFound(null), setFault(errorText(e))),
      );
    }, 120);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, key, revision, results]);
  useEffect(() => {
    const sheets = (open && found?.sheets) || [];
    const middle = (c: PlotOutput["sheets"][number]["corners"]) => [(c[0][0] + c[2][0]) / 2, (c[0][1] + c[2][1]) / 2] as const;
    canvas.current?.sketch({
      shapes: sheets.map((x) => ({ points: x.corners, closed: true, color: COLOR })),
      marks: sheets.length > 1 ? sheets.map((x) => ({ at: middle(x.corners), color: COLOR, label: x.name, plain: true })) : [],
    }, 2);
    if (reframe.current && sheets.length) {
      reframe.current = false;
      canvas.current?.frame(sheets.flatMap((x) => x.corners));
    }
  }, [open, found]);

  /** paftanın ortası planda gösterilecek */
  const [aiming, setAiming] = useState(false);
  useHold(open && aiming, () => setAiming(false), onHold);
  useImperativeHandle(ref, () => ({
    click: (p) => (setAiming(false), view === "plan" && s.split === "one" && set({ center: [p.x, p.y] })),
    show: setView,
  }));

  /** Haritanın paftadaki sıklığı: 150 nokta/inç. */
  const backdrops = async () => {
    const source = settings().mapPlot && view === "plan" && map;
    if (!source) return [];
    const { sheets } = await plot(job);
    const out: { image: string; credit: string }[] = [];
    for (const { corners: [a, b, c] } of sheets) {
      const [w, h] = [Math.hypot(b[0] - a[0], b[1] - a[1]), Math.hypot(c[0] - b[0], c[1] - b[1])];
      const scale = (150 / 25.4) * (1000 / s.scale);
      const image = await MapPainter.snapshot(source, convert, { ...VIEW, x: (a[0] + c[0]) / 2, y: (a[1] + c[1]) / 2, turn: Math.atan2(b[1] - a[1], b[0] - a[0]), scale, width: w * scale, height: h * scale });
      if (!image) throw { code: "map", detail: "" };
      out.push({ image, credit: source.credit });
    }
    return out;
  };

  /** Kesitler şablonlu ise DWG olarak da yazılır. */
  const write = async (dwg = false) => {
    let name = "";
    try {
      const suffix = t(`plotSuffix${capital(view)}` as MessageKey);
      const target = await (dwg ? pickOutput(path, suffix, ["dwg"]) : pickPdfPath(path, suffix));
      if (!target) return;
      name = fileName(target);
      setWriting(true);
      onMessage(null);
      const maps = dwg ? [] : await backdrops();
      const r = await plot({ ...job, maps }, target);
      const text = [t("plotWritten", formatCount(r.pages))];
      if (r.large) text.push(t("plotLarge", formatCount(r.large)));
      onMessage({ kind: "done", title: t("saved", name), text: text.join(" ") });
      if (show && !dwg) await showOutput(target);
    } catch (e) {
      onMessage({ kind: "error", title: t("errorSaveTitle", name), text: errorText(e) });
    } finally {
      setWriting(false);
    }
  };

  const scale = (k: "scale" | "profileScale" | "profileHeight" | "crossScale") => (
    <Num label={t(`plot${capital(k)}` as MessageKey)} value={s[k]} min={1} max={1e6} list={SCALES} onChange={(v) => v && set({ [k]: v })} />
  );
  // projedeki şablon kitaplıktakinden ayrı kalabilir: listede kendisi de durur
  const same = (x: Template) => JSON.stringify(x) === JSON.stringify(s.template);
  const known = [...ready(), ...library.map((l) => l.template)];
  const templates = s.template && !known.some(same) ? [s.template, ...known.filter((x) => x.name !== s.template!.name)] : known;
  const template = s.template ? String(templates.findIndex(same)) : "";
  return (
    <aside className="terrain plot" hidden={!open} aria-label={t("plot")}>
      <PanelHead title={t("plot")} onClose={onClose} />
      <div className="tabs" role="group" aria-label={t("plotView")}>
        {VIEWS.map((v) => <button key={v} aria-pressed={view === v} onClick={() => setView(v)}>{t(`plot${capital(v)}` as MessageKey)}</button>)}
      </div>
      {!(view === "cross" && s.template) && <div className="pair">
        <Choice label={t("plotPaper")} value={s.paper} options={PAPERS.map((p) => [p, p] as const)} onChange={(paper) => set({ paper })} />
        <Choice label={t("plotDirection")} value={s.landscape ? "1" : "0"} options={[["1", t("plotLandscape")], ["0", t("plotPortrait")]]} onChange={(v) => set({ landscape: v === "1" })} />
      </div>}
      {view === "plan" && (
        <>
          <div className="pair">
            {scale("scale")}
            <Num label={t("plotLineWidth")} title={t("plotLineWidthTitle")} value={s.lineWidth} min={0} max={5} onChange={(v) => v !== null && set({ lineWidth: v })} />
          </div>
          <Choice label={t("plotSplit")} value={s.split} options={SPLITS.map((v) => [v, t(`plotSplit${capital(v)}` as MessageKey)] as const)} onChange={(split) => set({ split })} />
          {s.split === "one" && <p className="hint">{t("plotCenterHint")}</p>}
          <div className="tools">
            <button disabled={!found?.fit} onClick={() => {
              reframe.current = true;
              if (s.scale === found!.fit && !s.center) setFound({ ...found! });
              set({ scale: found!.fit!, center: null });
            }}>{t("plotFit")}</button>
            {s.split === "one" && <button aria-pressed={aiming} onClick={() => setAiming(!aiming)}>{t("plotAim")}</button>}
            {s.split === "one" && <button disabled={!s.center} onClick={() => set({ center: null })}>{t("plotCenter")}</button>}
          </div>
          <Check label={t("plotGrid")} value={s.grid} onChange={(grid) => set({ grid })} />
          <Check label={t("plotPointLabels")} value={s.pointLabels} onChange={(pointLabels) => set({ pointLabels })} />
          <Check label={t("plotTerrain")} title={t("plotTerrainTitle")} value={s.terrain} onChange={(terrain) => set({ terrain })} />
          <Check label={t("plotOwnLayers")} title={t("plotOwnLayersTitle")} value={!!s.hidden} onChange={(v) => set({ hidden: v ? layers.filter((l, i) => !l.gone && !visible[i]).map((l) => l.name) : null })} />
          {s.hidden && <Checks label={t("plotOwnLayers")} names={layers.filter((l) => !l.gone && !l.frozen).map((l) => l.name)} on={(n) => !s.hidden!.includes(n)} onChange={(n, on) => set({ hidden: on ? s.hidden!.filter((h) => h !== n) : [...s.hidden!, n] })} />}
          <Check label={t("plotBlack")} value={s.black} onChange={(black) => set({ black })} />
          {s.split !== "one" && <Check label={t("plotKey")} value={s.key} onChange={(key) => set({ key })} />}
        </>
      )}
      {view === "profile" && <div className="pair">{scale("profileScale")}{scale("profileHeight")}</div>}
      {view === "cross" && (
        <>
          <Choice label={t("plotTemplate")} value={template} options={[["", t("plotTemplateNone")], ...templates.map((x, i) => [String(i), x.name] as [string, string])]}
            onChange={(v) => set({ template: v === "" ? null : templates[Number(v)] })} />
          {!s.template && scale("crossScale")}
          {s.template && <p className="hint">{t("plotTemplateHint", s.template.paper, String(s.template.scale))}</p>}
          <div className="tools"><button onClick={onTemplate}>{t("plotTemplateEdit")}</button></div>
        </>
      )}
      {view !== "plan" && <p className="hint">{t("plotSectionHint")}</p>}
      {fault ? <p className="warn" role="status">{fault}</p> : found && <p role="status">{t("plotPages", formatCount(found.pages))}{found.large > 0 && ` ${t("plotLarge", formatCount(found.large))}`}</p>}
      <h2>{t("plotTitles")}</h2>
      {TITLES.map((k) => <Text key={k} label={word(k)} value={s[k]} onChange={(v) => set({ [k]: v })} />)}
      <Text label={word("date")} value={s.date} placeholder={today()} onChange={(date) => set({ date })} />
      <div className="tools">
        <button className="primary" disabled={writing || !found} onClick={() => void write()}>{t("plotWrite")}</button>
        {view === "cross" && s.template && <button disabled={writing || !found} title={t("plotWriteDwgTitle")} onClick={() => void write(true)}>{t("plotWriteDwg")}</button>}
      </div>
      <Check label={t("plotShow")} title={t("plotShowTitle")} value={show} onChange={(v) => (setShow(v), localStorage.setItem("ciktiyiAc", v ? "1" : "0"))} />
    </aside>
  );
}
