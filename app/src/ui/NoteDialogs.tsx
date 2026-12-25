import { useEffect, useMemo, useState } from "react";
import { formatCount, formatNumber, formatSheet, t } from "../i18n";
import { errorText, noteAsk, notesJob, TIPS, type AttributeTable, type BlockFrom, type BlockRow, type DimStyle, type EditState, type Info, type LabelStyle, type LabelTarget, type NoteJob, type TableData, type Tables, type TextHit, type TextSearch, type TextStyle } from "./api";
import { Dialog } from "./Dialog";
import { Check, Choice, csv, Num, Text } from "./form";
import { Cells } from "./NoteEditor";
import { styleNames } from "./NoteParts";
import { useRows } from "./rows";
import { setSettings, useSettings } from "./settings";

/** Pencerelerin çizimi değiştirdiği yol; hata iletisi null döndürür. */
export type NoteRun = (job: NoteJob, from?: BlockFrom[]) => Promise<EditState | null>;
interface Common { run: NoteRun; onClose(): void }

/* ---------------------------------------------------------------- stiller */

const NEW_TEXT: TextStyle = { name: "", font: "arial.ttf", big_font: "", height: 0, width: 1, oblique: 0, flags: 0, generation: 0 };
const NEW_DIM: DimStyle = { name: "", scale: 1000, tip: "arrow", tipSize: 2.5, height: 2.5, gap: 0.8, beyond: 1.25, offset: 0.6, digits: 2, angleDigits: 4, unit: "m", suffix: false, angleUnit: "grad", tolerance: null, flat: false, ground: false, comma: false, color: 0, textColor: 0, textStyle: null };
export const NEW_LABEL: LabelStyle = { name: "", target: "area", form: "{alan} m²", digits: 2, height: 2, layer: "", textStyle: null, d: [0.6, 0.4] };
const TARGETS: readonly LabelTarget[] = ["area", "edges", "line", "point"];
type Tab = "texts" | "dims" | "labels";

/** Yazı, ölçü ve etiket stilleri; kaydedilince o stili kullananlar aynı adımda yenilenir. */
export function StylesDialog({ tables: start, tab: first, layers, onStandard, run, onClose }: Common & { tables: Tables; tab: Tab; layers: readonly { name: string }[]; /** paketteki stiller; seçili standart yoksa null */ onStandard: (() => Promise<Tables>) | null }) {
  const [tables, setTables] = useState(start);
  const [tab, setTab] = useState<Tab>(first);
  const [at, setAt] = useState(0);
  const [note, setNote] = useState("");
  const list: readonly { name: string }[] = tables[tab];
  const k = Math.min(at, list.length - 1);
  const put = (l: readonly { name: string }[]) => (setNote(""), setTables({ ...tables, [tab]: l }));
  const edit = (v: object) => {
    const old = list[k].name;
    const next = { ...tables, [tab]: list.map((s, i) => (i === k ? { ...s, ...v } : s)) };
    // otomatik etiketin stili adıyla bağlıdır
    if (tab === "labels" && "name" in v) next.auto = next.auto.map((a) => (a.style === old ? { ...a, style: String(v.name) } : a));
    setTables(next);
    setNote("");
  };
  const named = (base: string) => {
    let n = 1;
    while (list.some((s) => s.name === `${base} ${n}`)) n++;
    return `${base} ${n}`;
  };
  const text = tables.texts[k];
  const dim = tables.dims[k];
  const label = tables.labels[k];
  const fonts = styleNames(tables.texts, "styleNone");
  return (
    <Dialog title={t("styles").replace(/…$/, "")} onClose={onClose} wide>
      <form className="styles" onSubmit={async (e) => {
        e.preventDefault();
        if (JSON.stringify(tables) === JSON.stringify(start)) return onClose();
        if (await run({ op: "setTables", tables })) onClose();
        else setNote(t("stylesBad"));
      }}>
        <div className="chips" role="tablist">{(["texts", "dims", "labels"] as const).map((b) => <button key={b} type="button" role="tab" aria-selected={tab === b} aria-pressed={tab === b} onClick={() => (setTab(b), setAt(0))}>{t(`styles_${b}`)}</button>)}</div>
        <div className="styleslist">
          <div>
            <ul aria-label={t(`styles_${tab}`)}>{list.map((s, i) => <li key={i}><button type="button" aria-pressed={i === k} onClick={() => setAt(i)}>{s.name || "–"}</button></li>)}</ul>
            <div className="tools">
              <button type="button" onClick={() => (put([...list, { ...(tab === "texts" ? NEW_TEXT : tab === "dims" ? NEW_DIM : NEW_LABEL), name: named(t(`style_${tab}`)) }]), setAt(list.length))}>{t("styleAdd")}</button>
              <button type="button" disabled={k < 0} onClick={() => (put([...list, { ...list[k], name: named(list[k].name) }]), setAt(list.length))}>{t("styleCopy")}</button>
              <button type="button" disabled={k < 0} onClick={() => setTables({ ...tables, [tab]: list.filter((_, i) => i !== k), ...(tab === "labels" ? { auto: tables.auto.filter((a) => a.style !== list[k].name) } : {}) })}>{t("editDelete")}</button>
            </div>
          </div>
          <div className="stylesform" key={`${tab}${k}`}>
            {k < 0 && <p className="hint">{t("stylesNone")}</p>}
            {tab === "texts" && text && (
              <>
                <Text label={t("dialogName")} value={text.name} onChange={(name) => edit({ name })} />
                <Text label={t("styleFont")} value={text.font} onChange={(font) => edit({ font })} />
                <div className="pair">
                  <Num label={t("styleHeight0")} value={text.height} min={0} onChange={(v) => edit({ height: v ?? 0 })} />
                  <Num label={t("styleWidth")} value={text.width} min={0.01} max={100} onChange={(v) => edit({ width: v ?? 1 })} />
                  <Num label={t("styleOblique")} value={text.oblique} min={-79} max={79} onChange={(v) => edit({ oblique: v ?? 0 })} />
                </div>
              </>
            )}
            {tab === "dims" && dim && (
              <>
                <Text label={t("dialogName")} value={dim.name} onChange={(name) => edit({ name })} />
                <div className="pair">
                  <Num label={t("styleScale")} value={dim.scale} min={1e-6} onChange={(v) => v && edit({ scale: v })} />
                  <Num label={t("styleHeight")} value={dim.height} min={0.01} max={1000} onChange={(v) => v && edit({ height: v })} />
                  <Choice label={t("styleTip")} value={dim.tip} options={TIPS.map((k) => [k, t(`tip_${k}`)] as const)} onChange={(tip) => edit({ tip })} />
                  <Num label={t("styleTipSize")} value={dim.tipSize} min={0} max={1000} onChange={(v) => edit({ tipSize: v ?? 0 })} />
                  <Num label={t("styleGap")} value={dim.gap} min={0} max={1000} onChange={(v) => edit({ gap: v ?? 0 })} />
                  <Num label={t("styleBeyond")} value={dim.beyond} min={0} max={1000} onChange={(v) => edit({ beyond: v ?? 0 })} />
                  <Num label={t("styleOffset")} value={dim.offset} min={0} max={1000} onChange={(v) => edit({ offset: v ?? 0 })} />
                  <Choice label={t("textStyle")} value={dim.textStyle ?? ""} options={fonts} onChange={(s) => edit({ textStyle: s || null })} />
                  <Choice label={t("styleUnit")} value={dim.unit} options={(["m", "cm", "mm", "km"] as const).map((u) => [u, u] as const)} onChange={(unit) => edit({ unit })} />
                  <Num label={t("editDigits")} value={dim.digits} min={0} max={8} onChange={(v) => v !== null && edit({ digits: Math.round(v) })} />
                  <Choice label={t("styleAngle")} value={dim.angleUnit} options={(["grad", "deg", "dms"] as const).map((u) => [u, t(`angle_${u}`)] as const)} onChange={(angleUnit) => edit({ angleUnit })} />
                  <Num label={t("styleAngleDigits")} value={dim.angleDigits} min={0} max={8} onChange={(v) => v !== null && edit({ angleDigits: Math.round(v) })} />
                  <Num label={t("styleTolUp")} value={dim.tolerance?.[0] ?? null} hint="–" min={0} onChange={(v) => edit({ tolerance: v === null ? null : [v, dim.tolerance?.[1] ?? v] })} />
                  <Num label={t("styleTolDown")} value={dim.tolerance?.[1] ?? null} hint="–" min={0} onChange={(v) => edit({ tolerance: v === null ? null : [dim.tolerance?.[0] ?? v, v] })} />
                  <Num label={t("styleColor")} value={dim.color} min={0} max={255} onChange={(v) => edit({ color: Math.round(v ?? 0) })} />
                  <Num label={t("styleTextColor")} value={dim.textColor} min={0} max={255} onChange={(v) => edit({ textColor: Math.round(v ?? 0) })} />
                </div>
                <Check label={t("styleSuffix")} value={dim.suffix} onChange={(suffix) => edit({ suffix })} />
                <Check label={t("styleComma")} value={dim.comma} onChange={(comma) => edit({ comma })} />
                <Check label={t("styleFlat")} value={dim.flat} onChange={(flat) => edit({ flat })} />
                <Check label={t("styleGround")} title={t("styleGroundHint")} value={dim.ground} onChange={(ground) => edit({ ground })} />
              </>
            )}
            {tab === "labels" && label && (
              <>
                <Text label={t("dialogName")} value={label.name} onChange={(name) => edit({ name })} />
                <Text label={t("labelForm")} value={label.form} onChange={(form) => edit({ form })} />
                <p className="hint">{t("labelFields")}</p>
                <div className="pair">
                  <Choice label={t("labelTarget")} value={label.target} options={TARGETS.map((k) => [k, t(`target_${k}`)] as const)} onChange={(target) => edit({ target })} />
                  <Choice label={t("editLayerOf")} value={label.layer} options={[["", t("labelLayerOf")], ...layers.map((l): [string, string] => [l.name, l.name])]} onChange={(layer) => edit({ layer })} />
                  <Num label={t("editHeight")} value={label.height} min={1e-6} onChange={(v) => v && edit({ height: v })} />
                  <Num label={t("editDigits")} value={label.digits} min={0} max={8} onChange={(v) => v !== null && edit({ digits: Math.round(v) })} />
                  <Num label={t("labelDx")} value={label.d[0]} onChange={(v) => v !== null && edit({ d: [v, label.d[1]] })} />
                  <Num label={t("labelDy")} value={label.d[1]} onChange={(v) => v !== null && edit({ d: [label.d[0], v] })} />
                  <Choice label={t("textStyle")} value={label.textStyle ?? ""} options={fonts} onChange={(s) => edit({ textStyle: s || null })} />
                </div>
              </>
            )}
          </div>
        </div>
        {note && <p className="warn" role="alert">{note}</p>}
        <div className="acts">
          {onStandard && <button type="button" onClick={() => void onStandard().then(setTables, (e) => setNote(errorText(e)))}>{t("stylesFrom")}</button>}
          <button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary">{t("dialogSave")}</button>
        </div>
      </form>
    </Dialog>
  );
}

/* ---------------------------------------------------------------- bul, değiştir, yazım */

const START_SEARCH: Omit<TextSearch, "ids" | "visible"> = { find: "", exact: false, word: false };
interface SearchProps extends Common { visible: readonly boolean[]; selection: readonly number[]; revision: number; onShow(ids: number[]): void }
export function FindDialog({ visible, selection, revision, run, onShow, onClose }: SearchProps) {
  const [s, setS] = useState(START_SEARCH);
  const [to, setTo] = useState("");
  const [inside, setInside] = useState(selection.length > 1);
  const [hits, setHits] = useState<TextHit[]>([]);
  const [told, setTold] = useState("");
  const search: TextSearch = { ...s, ids: inside ? [...selection] : [], visible };
  useEffect(() => {
    if (!s.find) return setHits([]);
    let live = true;
    noteAsk<TextHit[]>({ op: "find", search }).then((l) => live && setHits(l), () => live && setHits([]));
    return () => void (live = false);
  }, [s, inside, revision]);
  const free = hits.filter((h) => !h.linked);
  const swap = async (ids: number[]) => {
    const r = await run({ op: "replace", search: { ...search, ids }, to });
    if (r) setTold(t("replaced", formatCount(r.report?.count ?? 0)));
  };
  return (
    <Dialog title={t("textFind").replace(/…$/, "")} onClose={onClose} wide>
      <form onSubmit={(e) => (e.preventDefault(), free.length && void swap(search.ids))}>
        <div className="pair">
          <label className="field">{t("findWhat")}<input autoFocus autoComplete="off" value={s.find} onChange={(e) => (setTold(""), setS({ ...s, find: e.target.value }))} /></label>
          <Text label={t("findTo")} value={to} onChange={setTo} />
        </div>
        <Check label={t("findExact")} value={s.exact} onChange={(exact) => setS({ ...s, exact })} />
        <Check label={t("findWord")} value={s.word} onChange={(word) => setS({ ...s, word })} />
        <Check label={t("findInside", formatCount(selection.length))} disabled={!selection.length} value={inside} onChange={setInside} />
        <p className="hint" role="status">{told || (s.find ? t("found", formatCount(hits.reduce((n, h) => n + h.count, 0)), formatCount(hits.length)) : t("findHint"))}{hits.length > free.length && ` ${t("findLinked", formatCount(hits.length - free.length))}`}</p>
        <ul className="hits">{hits.slice(0, 100).map((h) => <li key={h.id}><button type="button" onClick={() => onShow([h.id])}>{h.text}</button>{!h.linked && <button type="button" onClick={() => void swap([h.id])}>{t("replaceOne")}</button>}</li>)}</ul>
        <div className="acts"><button type="button" onClick={onClose}>{t("dismiss")}</button><button className="primary" disabled={!free.length}>{t("replaceAll")}</button></div>
      </form>
    </Dialog>
  );
}

interface Misspelt { word: string; ids: number[] }
export function SpellDialog({ visible, selection, revision, run, onShow, onClose }: SearchProps) {
  const { spell, dictionary } = useSettings();
  const [list, setList] = useState<Misspelt[] | null>(null);
  const [passed, setPassed] = useState<string[]>([]);
  const [k, setK] = useState(0);
  const [ideas, setIdeas] = useState<string[]>([]);
  const [to, setTo] = useState("");
  const [note, setNote] = useState("");
  const inside = selection.length > 1;
  const search: TextSearch = { find: "", exact: true, word: true, ids: inside ? [...selection] : [], visible };
  useEffect(() => {
    let live = true;
    notesJob<Misspelt[]>({ do: "spell", search, languages: spell, known: dictionary }).then((l) => live && (setList(l), setNote("")), (e) => live && setNote(errorText(e)));
    return () => void (live = false);
  }, [revision, spell, dictionary]);
  const left = list?.filter((w) => !passed.includes(w.word)) ?? [];
  const now = left[Math.min(k, left.length - 1)];
  useEffect(() => {
    setIdeas([]);
    setTo("");
    if (!now) return;
    let live = true;
    notesJob<string[]>({ do: "suggest", word: now.word, languages: spell }).then((l) => live && (setIdeas(l), setTo(l[0] ?? "")), () => {});
    return () => void (live = false);
  }, [now?.word]);
  return (
    <Dialog title={t("textSpell").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={(e) => (e.preventDefault(), now && to.trim() && void run({ op: "replace", search: { ...search, find: now.word }, to: to.trim() }))}>
        <div className="pair">{(["tr", "en"] as const).map((l) => <Check key={l} label={t(`spell_${l}`)} value={spell.includes(l)} onChange={(on) => setSettings({ spell: on ? [...spell, l] : spell.filter((x) => x !== l) })} />)}</div>
        <p className="hint" role="status">{note || (list ? (left.length ? t("spellFound", formatCount(left.length)) : t("spellFine")) : t("searching"))}</p>
        <ul className="hits">{left.slice(0, 200).map((w, i) => <li key={w.word}><button type="button" aria-pressed={w === now} onClick={() => (setK(i), onShow(w.ids))}>{w.word}</button><small>{formatCount(w.ids.length)}</small></li>)}</ul>
        {now && (
          <>
            <Text label={t("findTo")} value={to} onChange={setTo} />
            <div className="chips">{ideas.map((s) => <button key={s} type="button" onClick={() => setTo(s)}>{s}</button>)}</div>
          </>
        )}
        <div className="acts">
          <button type="button" disabled={!now} onClick={() => setPassed([...passed, now.word])}>{t("spellPass")}</button>
          <button type="button" disabled={!now} onClick={() => setSettings({ dictionary: [...dictionary, now.word] })}>{t("spellLearn")}</button>
          <button className="primary" disabled={!now || !to.trim()}>{t("replaceAll")}</button>
        </div>
      </form>
    </Dialog>
  );
}

/* ---------------------------------------------------------------- toplu etiket */

/** Çizimde stil yokken sunulan etiketler. */
export const readyLabels = (): LabelStyle[] => [
  { ...NEW_LABEL, name: t("readyArea"), form: "{alan} m²" },
  { ...NEW_LABEL, name: t("readyNameArea"), form: "{ad} {alan} m²" },
  { ...NEW_LABEL, name: t("readyLevelLabel"), target: "point", form: "{kot}", height: 1.5 },
  { ...NEW_LABEL, name: t("readyName"), target: "point", form: "{ad}", height: 1.5 },
  { ...NEW_LABEL, name: t("readyEdge"), target: "edges", form: "{uzunluk}", height: 1.5 },
  { ...NEW_LABEL, name: t("readyBearing"), target: "edges", form: "{semt:4} / {uzunluk}", height: 1.5 },
];
export function LabelDialog({ tables, selection, layers, onLabel, onDeclutter, run, onClose }: Common & { tables: Tables; selection: readonly number[]; layers: readonly { name: string }[]; onLabel(style: LabelStyle, ids: number[]): Promise<number | null>; onDeclutter(): Promise<string | null> }) {
  const ready = readyLabels().filter((r) => !tables.labels.some((l) => l.name === r.name));
  const list = [...tables.labels, ...ready];
  const [at, setAt] = useState(0);
  const [inside, setInside] = useState(selection.length > 0);
  const [layer, setLayer] = useState("");
  const [told, setTold] = useState("");
  const style = list[Math.min(at, list.length - 1)];
  const auto = tables.auto.find((a) => a.style === style.name);
  return (
    <Dialog title={t("labelAll").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={async (e) => {
        e.preventDefault();
        const n = await onLabel(style, inside ? [...selection] : []);
        if (n !== null) setTold(t("labelled", formatCount(n)));
      }}>
        <Choice label={t("labelStyle")} value={String(at)} options={list.map((s, i) => [String(i), `${s.name} — ${s.form}`] as const)} onChange={(v) => (setTold(""), setAt(Number(v)))} />
        <Check label={t("findInside", formatCount(selection.length))} disabled={!selection.length} value={inside} onChange={setInside} />
        <fieldset className="one">
          <legend>{t("labelAutoTitle")}</legend>
          <Choice label={t("editLayerOf")} value={auto?.layer ?? layer} options={[["", t("labelAnyLayer")], ...layers.map((l): [string, string] => [l.name, l.name])]} onChange={(v) => (setLayer(v), auto && void run({ op: "setTables", tables: { ...tables, auto: tables.auto.map((a) => (a === auto ? { ...a, layer: v } : a)) } }))} />
          <Check label={t("labelAuto")} value={!!auto} onChange={(on) => void run({ op: "setTables", tables: { ...tables, labels: tables.labels.includes(style) ? tables.labels : [...tables.labels, style], auto: on ? [...tables.auto, { style: style.name, layer }] : tables.auto.filter((a) => a !== auto) } })} />
        </fieldset>
        <p className="hint" role="status">{told}</p>
        <div className="acts"><button type="button" onClick={() => void onDeclutter().then((s) => s && setTold(s))}>{t("declutter")}</button><button className="primary">{t("labelDo")}</button></div>
      </form>
    </Dialog>
  );
}

/* ---------------------------------------------------------------- tablo */

type Source = "blank" | "points" | "corners" | "attributes" | "kubaj";
export interface NewTable { cells: string[][]; data?: TableData; uses?: number[] }
/** Yeni tablo: elle, Excel'den ya da çizime bağlı. */
export function TableDialog({ info, selection, onPlace, onClose }: { info: Info | null; selection: readonly number[]; onPlace(table: NewTable): void; onClose(): void }) {
  const [source, setSource] = useState<Source>("blank");
  const [cells, setCells] = useState(() => Array.from({ length: 4 }, () => ["", "", ""]));
  const kinds = info?.kinds ?? {};
  const able: Record<Source, boolean> = { blank: true, points: !!kinds.Point, corners: info?.length !== null && !!info?.count, attributes: !!kinds.Insert, kubaj: true };
  const heads: Partial<Record<Source, string[][]>> = {
    points: [[t("tableNo"), "Y (m)", "X (m)", "Z (m)"]],
    corners: [[t("tableCorner"), "Y (m)", "X (m)", t("tableEdge")]],
  };
  return (
    <Dialog title={t("editTable").replace(/…$/, "")} onClose={onClose} wide>
      <form className="noteform" onSubmit={(e) => {
        e.preventDefault();
        if (source === "blank") return onPlace({ cells });
        onPlace({ cells: heads[source] ?? [[""]], data: source === "kubaj" ? { of: "named", name: "kubaj" } : { of: source }, ...(source === "kubaj" ? {} : { uses: [...selection] }) });
      }}>
        <Choice label={t("tableSource")} value={source} options={(["blank", "points", "corners", "attributes", "kubaj"] as const).map((k) => [k, t(`table_${k}`)] as const)} onChange={(v) => setSource(v as Source)} />
        {source === "blank" ? <Cells cells={cells} onChange={setCells} /> : <p className={able[source] ? "hint" : "warn"}>{t(able[source] ? (source === "kubaj" ? "tableKubaj" : "tableLiveHint") : "tableSelect")}</p>}
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!able[source]}>{t("tablePlace")}</button></div>
      </form>
    </Dialog>
  );
}

/* ---------------------------------------------------------------- öznitelikler */

/** Bir bloğun bütün yerleşimlerindeki değerler: düzenlenir, dosyaya ve çizime tablo olarak aktarılır. */
export function AttributesDialog({ name: first, revision, run, onSave, onTable, onShow, onClose }: Common & { name: string; revision: number; onSave(csv: string, name: string): void; onTable(uses: number[]): void; onShow(ids: number[]): void }) {
  const [blocks, setBlocks] = useState<BlockRow[]>([]);
  const [name, setName] = useState(first);
  const [table, setTable] = useState<AttributeTable>({ tags: [], rows: [] });
  const [find, setFind] = useState("");
  useEffect(() => void noteAsk<BlockRow[]>({ op: "blocks" }).then((l) => {
    const some = l.filter((b) => b.attributes.length);
    setBlocks(some);
    if (!some.some((b) => b.name === name)) setName(some[0]?.name ?? "");
  }, () => {}), []);
  useEffect(() => {
    if (name) noteAsk<AttributeTable>({ op: "attributeTable", name }).then(setTable, () => {});
  }, [name, revision]);
  const rows = useMemo(() => table.rows.filter((r) => !find || r.values.some((v) => v.toLocaleLowerCase("tr").includes(find.toLocaleLowerCase("tr")))), [table, find]);
  const shown = useRows(rows.length, 28);
  return (
    <Dialog title={t("attributeTable").replace(/…$/, "")} onClose={onClose} wide>
      <form className="attributes" onSubmit={(e) => e.preventDefault()}>
        <div className="pair"><Choice label={t("block")} value={name} options={blocks.length ? blocks.map((b) => [b.name, `${b.name} (${formatCount(b.count)})`] as const) : [["", t("attributeNone")]]} onChange={setName} /><Text label={t("rowsFind")} value={find} onChange={setFind} /></div>
        <div className="cells" ref={shown.ref}>
          <table>
            <thead><tr><th>{t("tableNo")}</th>{table.tags.map((g) => <th key={g}>{g}</th>)}<th>Y</th><th>X</th></tr></thead>
            <tbody>
              {shown.before > 0 && <tr style={{ height: shown.before }} />}
              {rows.slice(shown.first, shown.last).map((r, k) => (
                <tr key={r.id}><th><button type="button" onClick={() => onShow([r.id])}>{shown.first + k + 1}</button></th>{r.values.map((v, j) => <td key={`${j}${v}`}><input aria-label={`${table.tags[j]} ${shown.first + k + 1}`} defaultValue={v} onBlur={(e) => e.target.value !== v && void run({ op: "setAttributes", id: r.id, values: { [table.tags[j]]: e.target.value } })} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} /></td>)}<td className="num">{formatNumber(r.p[0], 3)}</td><td className="num">{formatNumber(r.p[1], 3)}</td></tr>
              ))}
              {shown.after > 0 && <tr style={{ height: shown.after }} />}
            </tbody>
          </table>
        </div>
        <div className="acts">
          <button type="button" disabled={!rows.length} onClick={() => onSave(csv([[...table.tags, "Y", "X"], ...rows.map((r) => [...r.values, formatSheet(r.p[0], 3), formatSheet(r.p[1], 3)])]), name)}>{t("attributeCsv")}</button>
          <button type="button" className="primary" disabled={!rows.length} onClick={() => onTable(rows.map((r) => r.id))}>{t("attributeDraw")}</button>
        </div>
      </form>
    </Dialog>
  );
}
