/** En kesit şablonu düzenleyicisi. Kâğıttaki her şeyi Rust çizer (`pegax_plot::template`); burası gösterir ve şablonu değiştirir. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { formatCount, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import {
  confirmRemove, fileName, pickFrom, pickTemplate, pickTemplatePath, templateFolder, templateJob,
  type Message, type Paper, type PlotSettings, type Template, type TemplateBand, type TemplateGroup, type TemplateMark, type TemplatePreview, type UtilitySettings,
} from "./api";
import { Check, Choice, Num, Text } from "./form";
import { PLOT_DEFAULTS, plotWords, today } from "./PlotPanel";
import { Sec, useActs, useLatest, Workspace } from "./Workspace";

const PAPERS: readonly Paper[] = ["A0", "A1", "A2", "A3", "A4"];
const SCALES = [50, 100, 200, 250, 500];
const ZOOMS = [50, 75, 100, 150, 200, 300];
const band = (title: string, value: string): TemplateBand => ({
  title, value, format: "0.00", feet: false, text: 2, vertical: true, height: 11, layer: "KESIT_BANT", breaks: true, toes: true, ground: false, every: null,
});
/** `pegax_plot::Template::default` ve hazır iki şablon */
const base = (): Template => ({
  name: "", kind: "road", version: 0, paper: "A3", landscape: true, scale: 100, title: "km {KM}", note: t("tplScaleNote"), boxes: [], ground: true, design: true, hatch: true, slopes: true,
  bands: [], block: null, feet: false, decimal: ".",
});
/** Hazır şablonlar, o anki dilde. */
export const ready = (): readonly Template[] => [
  {
    ...base(), name: t("tplReadyRoad"), boxes: [`${t("tplFill")}  A = {DOLGU_ALANI} m²`, `${t("tplCut")}   A = {KAZI_ALANI} m²`],
    bands: [band(t("tplOffset"), "{EKSEN_MESAFESI}"), band(t("tplGround"), "{ZEMIN_KOTU}"), band(t("tplDesign"), "{PROJE_KOTU}")],
  },
  {
    ...base(), name: t("tplReadySewer"), kind: "sewer", scale: 50, title: "{HAT} · {KM}", slopes: false,
    boxes: ["Ø{CAP:0}", `${t("tplInvert")} {AKAR_KOTU}`, `${t("tplDepth")} {HENDEK_DERINLIGI} m`, `${t("tplCut")} A = {KAZI_ALANI} m²`],
    bands: [band(t("tplOffset"), "{EKSEN_MESAFESI}"), band(t("tplGround"), "{ZEMIN_KOTU}"), band(t("tplBottom"), "{PROJE_KOTU}")],
  },
];
/** `pegax_plot::template::VARIABLES` */
const SECTION = ["KM", "KAZI_ALANI", "DOLGU_ALANI", "SIYIRMA_ALANI", "EKSEN_KOTU", "KD", "ZEMIN_KOTU", "PROJE_KOTU", "EKSEN_MESAFESI", "KOT_FARKI", "OLCEK"];
const SEWER = ["HAT", "CAP", "AKAR_KOTU", "HENDEK_DERINLIGI", "HENDEK_GENISLIGI", "KUM_ALANI"];
const TITLES = ["PROJE_ADI", "PAFTA_ADI", "KESIT_ARALIGI", "PAFTA_NO", "OLCEK", "TARIH", "CIZEN", "KONTROL", "ONAY", "IDARE"];

export interface Library { group: TemplateGroup; template: Template }
/** Kitaplıktaki şablonlar; okunamazsa boş. */
export function useLibrary(open: boolean): [Library[], () => Promise<void>] {
  const [list, setList] = useState<Library[]>([]);
  const load = async () => setList(await templateJob<Library[]>({ do: "list", folder: await templateFolder() }));
  useEffect(() => {
    if (open) load().catch(() => setList([]));
  }, [open]);
  return [list, load];
}

type Node = "sheet" | "block" | "head" | "boxes" | "draw" | "slopes" | "bands" | number;
interface Props {
  revision: string;
  system: string;
  /** projedeki pafta ayarları; şablonu da burada durur */
  plot: PlotSettings | undefined;
  utility: UtilitySettings | undefined;
  onPlot(s: PlotSettings): void;
  onClose(): void;
  onMessage(m: Message | null): void;
}

export function TemplateView({ revision, system, plot, utility, onPlot, onClose, onMessage }: Props) {
  const settings = plot ?? PLOT_DEFAULTS;
  const [library, reload] = useLibrary(true);
  const [draft, setDraft] = useState<Template>(settings.template ?? ready()[0]);
  /** kitaplıktaki yeri; hazır ya da yalnız projede olan şablonun yoktur */
  const [from, setFrom] = useState<{ group: TemplateGroup; name: string } | null>(null);
  const [group, setGroup] = useState<TemplateGroup>("client");
  const [saved, setSaved] = useState(draft);
  const [node, setNode] = useState<Node>(1);
  const [at, setAt] = useState(0);
  const [zoom, setZoom] = useState(100);
  const [busy, act] = useActs(t("template"), onMessage);
  const dirty = JSON.stringify(draft) !== JSON.stringify(saved);

  // projedeki şablon kitaplıkta aynı adla duruyorsa oradaki kaydıdır
  const linked = useRef(false);
  useEffect(() => {
    if (linked.current || !library.length) return;
    linked.current = true;
    const own = settings.template && library.find((l) => l.template.name === settings.template!.name);
    if (own && !from) (setFrom({ group: own.group, name: own.template.name }), setGroup(own.group));
  }, [library]);

  const change = (c: Partial<Template>) => {
    // hazır şablon değişmez, kopyası düzenlenir
    const builtin = !from && ready().some((r) => r.name === draft.name);
    setDraft({ ...draft, ...(builtin && { name: t("tplCopy", draft.name) }), ...c });
  };
  const choose = async (x: Template, place: Library | null) => {
    if (dirty && !(await confirmRemove(t("tplLeave", draft.name)))) return;
    setDraft(x);
    setSaved(x);
    setFrom(place && { group: place.group, name: x.name });
    setGroup(place?.group ?? "client");
    setNode((n) => (typeof n === "number" && n >= x.bands.length ? "sheet" : n));
    setAt(0);
  };
  const setBand = (i: number, c: Partial<TemplateBand>) => change({ bands: draft.bands.map((b, k) => (k === i ? { ...b, ...c } : b)) });
  const shift = (i: number, by: number) => {
    const bands = [...draft.bands];
    bands.splice(i + by, 0, ...bands.splice(i, 1));
    change({ bands });
    setNode(i + by);
  };

  const shown: PlotSettings = { ...settings, template: null, date: settings.date || today() };
  const request = { do: "preview" as const, template: draft, settings: shown, words: plotWords(system), at, utility: utility ?? null };
  const { result: view, fault } = useLatest<TemplatePreview>(`${JSON.stringify(request)}${revision}`, () => templateJob<TemplatePreview>(request));

  const save = async (): Promise<Message | null> => {
    const kept = await templateJob<Template>({ do: "store", folder: await templateFolder(), group, template: draft, was: from && [from.group, from.name] });
    setDraft(kept);
    setSaved(kept);
    setFrom({ group, name: kept.name });
    onPlot({ ...settings, template: kept });
    await reload();
    return { kind: "done", title: t("saved", kept.name), text: t("tplSaved") };
  };
  const remove = async (): Promise<Message | null> => {
    if (!from || !(await confirmRemove(t("tplRemoveAsk", from.name)))) return null;
    await templateJob({ do: "remove", folder: await templateFolder(), ...from });
    setFrom(null);
    await reload();
    return null;
  };
  const write = async (): Promise<Message | null> => {
    const file = await pickTemplatePath(draft.name || t("template"));
    if (!file) return null;
    await templateJob({ do: "write", path: file, template: draft });
    return { kind: "done", title: t("saved", fileName(file)), text: "" };
  };
  /** Dosyadan gelen şablon kaydedilene kadar taslaktır. */
  const take = (x: Template) => {
    setDraft(x);
    setFrom(null);
    setGroup("client");
    setNode("sheet");
  };
  const read = async (): Promise<Message | null> => {
    const file = await pickTemplate();
    if (file) take(await templateJob<Template>({ do: "read", path: file }));
    return null;
  };
  const extract = async (): Promise<Message | null> => {
    const file = await pickFrom(t("tplExtractPick"));
    if (!file) return null;
    const { template, found } = await templateJob<{ template: Template; found: { bands: number; scale: boolean; title: boolean; boxes: boolean; unknown: string[] } }>({ do: "extract", path: file });
    take({ ...template, name: fileName(file).replace(/\.[^.]*$/, "") });
    const missing = [!found.scale && t("tplNoScale"), !found.title && t("tplNoTitle"), !found.boxes && t("tplNoBoxes"), found.unknown.length > 0 && t("tplUnknown", found.unknown.slice(0, 5).join(", "))].filter(Boolean);
    return { kind: "done", title: t("tplExtracted", formatCount(found.bands)), text: [...missing, t("tplExtractedText")].join(" ") };
  };
  const [unit, setUnit] = useState<number>(1);
  const block = async (): Promise<Message | null> => {
    const file = await pickFrom(t("tplBlockPick"));
    if (file) change({ block: await templateJob<NonNullable<Template["block"]>>({ do: "title", path: file, unit }) });
    return null;
  };

  const own = (g: TemplateGroup) => library.filter((l) => l.group === g);
  const current = (x: Template, place: Library | null) => (place ? from?.group === place.group && from.name === x.name : !from && draft.name === x.name);
  const item = (x: Template, place: Library | null) => (
    <button key={x.name} className="item" aria-current={current(x, place)} onClick={() => !current(x, place) && void choose(x, place)}>{x.name}</button>
  );
  const row = (n: Node, name: ReactNode, note = "", deep = true) => (
    <button key={String(n)} className={deep ? "item deep" : "item"} aria-current={node === n} onClick={() => setNode(n)}>{name}{note && <small>{note}</small>}</button>
  );
  const chosen = typeof node === "number" ? draft.bands[node] : undefined;
  const variables = node === "block" ? TITLES : [...SECTION, ...(draft.kind === "sewer" ? SEWER : [])];
  /** Tıklanan değişken, seçili bölümün metnine eklenir. */
  const insert = (v: string) => {
    if (typeof node === "number" && chosen) setBand(node, { value: chosen.value + v });
    else if (node === "head") change({ title: `${draft.title} ${v}`.trim() });
    else if (node === "boxes") change({ boxes: [...draft.boxes, v] });
    else void navigator.clipboard.writeText(v);
  };

  return (
    <Workspace className="template" name={t("tplEditor")} leftLabel={t("tplLibrary")} rightLabel={t("properties")} onClose={onClose}
      crumbs={[t("tplCrumb"), <b key="n">{draft.name || t("tplNoName")}</b>]}
      tabs={<span className="tag">{`v${draft.version + (dirty ? 1 : 0)}${dirty || !from ? ` · ${t("tplDraft")}` : ""}`}</span>}
      actions={<>
        <button className="cool" disabled={busy} title={t("tplExtractHelp")} onClick={() => act(extract)}>{t("tplExtract")}</button>
        <button disabled={busy} onClick={() => act(read)}>{t("tplRead")}</button>
        <button disabled={busy} onClick={() => act(write)}>{t("tplWrite")}</button>
        <button className="primary" disabled={busy || !draft.name.trim()} title={t("tplSaveHelp")} onClick={() => act(save)}>{t("tplSave")}</button>
      </>}
      left={<nav>
        <Sec>{t("tplReady")}</Sec>
        {ready().map((x) => item(x, null))}
        <Sec>{t("tplCompany")}</Sec>
        {own("company").map((l) => item(l.template, l))}
        {!own("company").length && <p className="hint">{t("tplNone")}</p>}
        <Sec>{t("tplClient")}</Sec>
        {own("client").map((l) => item(l.template, l))}
        {!own("client").length && <p className="hint">{t("tplNone")}</p>}
        <Sec>{t("tplTree")}</Sec>
        {row("sheet", `▾ ${t("tplSheet")}`, `${draft.paper} · 1:${draft.scale}`, false)}
        {row("block", t("tplBlock"), draft.block ? t("tplBlockDwg") : t("tplBlockOwn"))}
        {row("head", t("tplHead"), draft.title.match(/\{[^}]*\}/)?.[0])}
        {row("boxes", t("tplBoxes"))}
        {row("draw", `▾ ${t("tplDraw")}`, "", false)}
        <span className="deep">{[draft.ground && t("tplGroundLine"), draft.design && t("tplDesignLine"), draft.hatch && t("tplHatch")].filter(Boolean).join(" · ") || "–"}</span>
        {row("slopes", t("tplSlopes"), draft.slopes ? "" : t("tplOff"))}
        {row("bands", `▾ ${t("tplBands")}`, "", false)}
        {draft.bands.map((b, i) => row(i, b.title || b.value))}
        <button className="item deep add" onClick={() => {
          change({ bands: [...draft.bands, band(t("tplDifference"), "{KOT_FARKI}")] });
          setNode(draft.bands.length);
        }}>+ {t("tplAddBand")}</button>
      </nav>}
      right={<>
        {chosen && typeof node === "number" && (
          <section className="ctl">
            <Sec>{t("tplBandOf", chosen.title || chosen.value)}</Sec>
            <Text label={t("tplBandTitle")} value={chosen.title} onChange={(title) => setBand(node, { title })} />
            <Text label={t("tplValue")} value={chosen.value} onChange={(value) => setBand(node, { value })} />
            <div className="two">
              <Typed label={t("tplFormat")} value={chosen.format} read={(s) => (/^\+?0([.,]0{1,6})?$/.test(s) ? s : null)} onChange={(format) => setBand(node, { format })} />
              <Choice label={t("tplUnit")} value={chosen.feet ? "ft" : "m"} options={[["m", "m"], ["ft", "ft"]]} onChange={(v) => setBand(node, { feet: v === "ft" })} />
              <Size label={t("tplText")} value={chosen.text} min={0.5} max={20} onChange={(text) => setBand(node, { text })} />
              <Choice label={t("tplTurn")} value={chosen.vertical ? "1" : "0"} options={[["1", t("tplVertical")], ["0", t("tplHorizontal")]]} onChange={(v) => setBand(node, { vertical: v === "1" })} />
              <Size label={t("tplHeight")} value={chosen.height} min={2} max={100} onChange={(height) => setBand(node, { height })} />
              <Text label={t("tplLayer")} value={chosen.layer} onChange={(layer) => setBand(node, { layer })} />
            </div>
            <p className="hint">{t("tplWhere")}</p>
            <Check label={t("tplBreaks")} value={chosen.breaks} onChange={(breaks) => setBand(node, { breaks })} />
            <Check label={t("tplToes")} value={chosen.toes} onChange={(toes) => setBand(node, { toes })} />
            <Check label={t("tplGroundBreaks")} value={chosen.ground} onChange={(ground) => setBand(node, { ground })} />
            <div className="every">
              <Check label={t("tplEvery")} value={chosen.every !== null} onChange={(on) => setBand(node, { every: on ? 5 : null })} />
              {chosen.every !== null && <Size label={t("tplEveryStep")} unit="m" value={chosen.every} min={0.1} max={1000} onChange={(every) => setBand(node, { every })} />}
            </div>
            <div className="two buttons">
              <button disabled={node === 0} onClick={() => shift(node, -1)}>{t("tplUp")}</button>
              <button disabled={node === draft.bands.length - 1} onClick={() => shift(node, 1)}>{t("tplDown")}</button>
              <button onClick={() => {
                change({ bands: draft.bands.filter((_, i) => i !== node) });
                setNode("bands");
              }}>{t("tplRemoveBand")}</button>
            </div>
          </section>
        )}
        {node === "sheet" && (
          <section className="ctl">
            <Sec>{t("tplSheet")}</Sec>
            <Text label={t("tplName")} value={draft.name} onChange={(name) => change({ name })} />
            <div className="two">
              <Choice<TemplateGroup> label={t("tplGroup")} value={group} options={[["company", t("tplCompany")], ["client", t("tplClient")]]} onChange={setGroup} />
              <Choice label={t("tplKind")} value={draft.kind} options={[["road", t("tplKindRoad")], ["sewer", t("tplKindSewer")]]} onChange={(kind) => (change({ kind }), setAt(0))} />
              <Choice label={t("plotPaper")} value={draft.paper} options={PAPERS.map((p) => [p, p] as const)} onChange={(paper) => change({ paper })} />
              <Choice label={t("plotDirection")} value={draft.landscape ? "1" : "0"} options={[["1", t("plotLandscape")], ["0", t("plotPortrait")]]} onChange={(v) => change({ landscape: v === "1" })} />
              <Num label={t("plotCrossScale")} value={draft.scale} min={1} max={100000} list={SCALES} onChange={(v) => v && change({ scale: v })} />
            </div>
            {from && <button className="more" disabled={busy} onClick={() => act(remove)}>{t("tplRemove")}</button>}
          </section>
        )}
        {node === "block" && (
          <section className="ctl">
            <Sec>{t("tplBlock")}</Sec>
            <p className="hint">{draft.block ? t("tplBlockSize", formatNumber(draft.block.size[0], 1), formatNumber(draft.block.size[1], 1)) : t("tplBlockHint")}</p>
            <Choice label={t("tplBlockUnit")} value={String(unit)} options={[["1", "mm"], ["10", "cm"], ["1000", "m"]]} onChange={(v) => setUnit(Number(v))} />
            <button disabled={busy} onClick={() => act(block)}>{t("tplBlockTake")}</button>
            {draft.block && <button onClick={() => change({ block: null })}>{t("tplBlockDrop")}</button>}
          </section>
        )}
        {node === "head" && (
          <section className="ctl">
            <Sec>{t("tplHead")}</Sec>
            <Text label={t("tplHead")} value={draft.title} onChange={(title) => change({ title })} />
            <Text label={t("tplNote")} value={draft.note} onChange={(note) => change({ note })} />
          </section>
        )}
        {node === "boxes" && (
          <section className="ctl">
            <Sec>{t("tplBoxes")}</Sec>
            <label className="field">{t("tplBoxRows")}<textarea rows={6} value={draft.boxes.join("\n")} onChange={(e) => change({ boxes: e.target.value ? e.target.value.split("\n") : [] })} /></label>
          </section>
        )}
        {(node === "draw" || node === "slopes") && (
          <section className="ctl">
            <Sec>{t("tplDraw")}</Sec>
            <Check label={t("tplGroundLine")} value={draft.ground} onChange={(ground) => change({ ground })} />
            <Check label={t("tplDesignLine")} value={draft.design} onChange={(design) => change({ design })} />
            <Check label={t("tplHatchLong")} value={draft.hatch} onChange={(hatch) => change({ hatch })} />
            <Check label={t("tplSlopes")} value={draft.slopes} onChange={(slopes) => change({ slopes })} />
          </section>
        )}
        {node === "bands" && <section className="ctl"><Sec>{t("tplBands")}</Sec><p className="hint">{t("tplBandsHint")}</p></section>}
        <section>
          <Sec>{t("tplVariables")}</Sec>
          <div className="chips">{variables.map((v) => <button key={v} title={t(`tplVar_${v}` as MessageKey)} onClick={() => insert(`{${v}}`)}>{`{${v}}`}</button>)}</div>
        </section>
        <section className="ctl">
          <Sec>{t("tplDisplay")}</Sec>
          <div className="two">
            <Choice label={t("tplStation")} value={draft.feet ? "ft" : "m"} options={[["m", "0+000.00"], ["ft", "0+00 (ft)"]]} onChange={(v) => change({ feet: v === "ft" })} />
            <Choice label={t("tplDecimal")} value={draft.decimal} options={[[".", t("tplPoint")], [",", t("tplComma")]]} onChange={(decimal) => change({ decimal })} />
          </div>
        </section>
      </>}>
      <div className="strip">
        <span>{t("tplData")}</span>
        <output className="mono">{view && (view.sample ? t("tplSample") : `${t(draft.kind === "road" ? "tplRoad" : "tplSewer")} · ${draft.kind === "road" ? "km " : ""}${view.name}`)}</output>
        <button aria-label={t("tplPrevious")} disabled={!view || at === 0} onClick={() => setAt(Math.min(at, view!.count - 1) - 1)}>‹</button>
        <button aria-label={t("tplNext")} disabled={!view || at >= view.count - 1} onClick={() => setAt(at + 1)}>›</button>
        <label>{t("tplZoom")}<select value={zoom} onChange={(e) => setZoom(Number(e.target.value))}>{ZOOMS.map((z) => <option key={z} value={z}>%{z}</option>)}</select></label>
      </div>
      <div className="desk">
        <div className="scroll">
          {view && <SheetPreview view={view} zoom={zoom} label={t("tplPreview", draft.name)} picked={typeof node === "number" ? node : -1} heights={draft.bands.map((b) => b.height)} onPick={setNode} onHeight={(i, height) => setBand(i, { height })} />}
          {fault && <p className="fault" role="alert">{fault}</p>}
        </div>
        {view && (
          <div className="mini">
            <p>{t("tplLayout", draft.paper, formatCount(view.sample ? view.layout.columns * view.layout.rows : view.layout.first))}</p>
            <div className={draft.landscape ? "page" : "page tall"}>
              <div style={{ gridTemplateColumns: `repeat(${view.layout.columns}, minmax(0, 1fr))`, gridTemplateRows: `repeat(${view.layout.rows}, minmax(0, 1fr))` }}>
                {Array.from({ length: Math.min(view.layout.columns * view.layout.rows, 60) }, (_, i) => <i key={i} className={i === at ? "on" : undefined} />)}
              </div>
              <b title={t("tplBlock")} />
            </div>
            {view.layout.large > 0 && <p className="care">{t("plotLarge", formatCount(view.layout.large))}</p>}
          </div>
        )}
      </div>
      <p className="foot">{view?.sample ? `${t("tplSampleHint")} ` : ""}{t("tplFoot")}</p>
    </Workspace>
  );
}

/** Yalnız geçerli metni dışarı verir. */
function Typed({ label, value, read, onChange }: { label: string; value: string; read(s: string): string | null; onChange(v: string): void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <label className="field">{label}
      <input value={text} aria-invalid={read(text) === null} onBlur={() => setText(value)} onChange={(e) => {
        setText(e.target.value);
        const v = read(e.target.value);
        if (v !== null) onChange(v);
      }} />
    </label>
  );
}
/** Birimi alanın içinde yazan ölçü. */
function Size({ label, value, min, max, unit = "mm", onChange }: { label: string; value: number; min: number; max: number; unit?: string; onChange(v: number): void }) {
  const show = (v: number) => `${unit === "mm" && v < 10 ? formatNumber(v, 1) : v} ${unit}`;
  const [text, setText] = useState<string | null>(null);
  const read = (s: string) => {
    const v = parseNumber(s.replace(unit, "").trim());
    return v !== null && v >= min && v <= max ? v : null;
  };
  return (
    <label className="field">{label}
      <input value={text ?? show(value)} aria-invalid={text !== null && read(text) === null} onFocus={(e) => e.target.select()} onBlur={() => setText(null)} onChange={(e) => {
        setText(e.target.value);
        const v = read(e.target.value);
        if (v !== null) onChange(v);
      }} />
    </label>
  );
}

const hex = (c: number) => `#${c.toString(16).padStart(6, "0")}`;
function SheetPreview({ view, zoom, label, picked, heights, onPick, onHeight }: { view: TemplatePreview; zoom: number; label: string; picked: number; heights: number[]; onPick(i: number): void; onHeight(i: number, mm: number): void }) {
  const [w, h] = view.size;
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{ y: number; height: number } | null>(null);
  const mark = (m: TemplateMark, i: number) => {
    const points = m.kind === "text" ? "" : m.points.map((p) => `${p[0].toFixed(3)},${(h - p[1]).toFixed(3)}`).join(" ");
    if (m.kind === "area") return <polygon key={i} points={points} fill={hex(m.color)} />;
    if (m.kind === "line") return <polyline key={i} data-layer={m.layer} points={points} fill="none" stroke={hex(m.color)} strokeWidth={m.width} strokeDasharray={m.dash.join(" ") || undefined} />;
    return (
      <text key={i} data-layer={m.layer} transform={`translate(${m.at[0]} ${h - m.at[1]}) rotate(${-m.rot})`} y={m.align[1] * m.h} fontSize={m.h / view.cap} fill={hex(m.color)}
        textAnchor={m.align[0] === 0 ? "start" : m.align[0] === 1 ? "end" : "middle"}>{m.text}</text>
    );
  };
  const box = view.bands[picked];
  /** ekranın pikseli kaç mm */
  const mm = () => w / svg.current!.getBoundingClientRect().width;
  return (
    <svg ref={svg} className="paper" style={{ width: `${zoom}%`, maxWidth: `calc(var(--sheet) * ${zoom / 100})` }} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={label}
      onPointerMove={(e) => drag.current && picked >= 0 && onHeight(picked, Math.min(100, Math.max(2, Math.round((drag.current.height + (e.clientY - drag.current.y) * mm()) * 2) / 2)))}
      onPointerUp={() => (drag.current = null)}>
      <rect className="white" width={w} height={h} />
      {view.marks.map(mark)}
      {view.bands.map(([x0, y0, x1, y1], i) => <rect key={i} className="pick" x={x0} y={h - y1} width={x1 - x0} height={y1 - y0} onClick={() => onPick(i)} />)}
      {box && (
        <g className="chosen">
          <rect x={box[0] - 0.6} y={h - box[3] - 0.6} width={box[2] - box[0] + 1.2} height={box[3] - box[1] + 1.2} />
          {[0, 0.5, 1].flatMap((f) => [box[3], box[1]].map((y, k) => (
            <rect key={`${f}${k}`} className={k ? "grip down" : "grip"} x={box[0] + (box[2] - box[0]) * f - 1.1} y={h - y - 1.1} width={2.2} height={2.2}
              onPointerDown={k ? (e) => {
                svg.current!.setPointerCapture(e.pointerId);
                drag.current = { y: e.clientY, height: heights[picked] };
              } : undefined} />
          )))}
        </g>
      )}
    </svg>
  );
}
