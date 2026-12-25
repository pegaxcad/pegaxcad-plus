import { useState } from "react";
import { formatExact, formatNumber, parseNumber, t } from "../i18n";
import type { Note, Tables } from "./api";
import { Dialog } from "./Dialog";
import { Choice, Field } from "./form";
import { styleNames } from "./NoteParts";

/** Sütunun harfi: A, B, … AA. */
const letter = (k: number): string => (k >= 26 ? letter(Math.floor(k / 26) - 1) : "") + String.fromCharCode(65 + (k % 26));
/** Panodan gelen tablo: Excel sekmeyle ayırır, içinde satır sonu olan hücreyi tırnaklar. */
export function pasted(s: string): string[][] {
  const rows: string[][] = [[""]];
  let quoted = false;
  const text = s.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  for (let k = 0; k < text.length; k++) {
    const row = rows.at(-1)!;
    const ch = text[k];
    if (quoted) {
      if (ch !== '"') row[row.length - 1] += ch === "\n" ? " " : ch;
      else if (text[k + 1] === '"') (row[row.length - 1] += '"'), k++;
      else quoted = false;
    } else if (ch === '"' && !row.at(-1)) quoted = true;
    else if (ch === "\t") row.push("");
    else if (ch === "\n") rows.push([""]);
    else row[row.length - 1] += ch;
  }
  return rows;
}
const LIMIT = 200;
/** Tablonun hücreleri. Yapıştırılan çok hücreli veri imlecin hücresinden başlar; tablo gerektiği kadar büyür. */
export function Cells({ cells, fixed, onChange }: { cells: string[][]; /** canlı tablo: yalnız başlık değişir */ fixed?: boolean; onChange(c: string[][]): void }) {
  const columns = Math.max(1, ...cells.map((r) => r.length));
  const full = cells.map((r) => Array.from({ length: columns }, (_, k) => r[k] ?? ""));
  return (
    <>
      <div className="cells">
        <table>
          <thead><tr><th />{full[0]?.map((_, k) => <th key={k}>{letter(k)}</th>)}</tr></thead>
          <tbody>
            {full.slice(0, LIMIT).map((row, i) => (
              <tr key={i}><th>{i + 1}</th>{row.map((v, k) => (
                <td key={k}><input aria-label={`${letter(k)}${i + 1}`} value={v} readOnly={fixed && i > 0} onChange={(e) => onChange(full.with(i, row.with(k, e.target.value)))} onPaste={(e) => {
                  const add = pasted(e.clipboardData.getData("text/plain"));
                  if (fixed || (add.length < 2 && add[0].length < 2)) return;
                  e.preventDefault();
                  const [n, m] = [Math.max(full.length, i + add.length), Math.max(columns, k + Math.max(...add.map((r) => r.length)))];
                  onChange(Array.from({ length: n }, (_, a) => Array.from({ length: m }, (_, b) => add[a - i]?.[b - k] ?? full[a]?.[b] ?? "")));
                }} /></td>
              ))}</tr>
            ))}
          </tbody>
        </table>
      </div>
      {!fixed && (
        <div className="tools">
          <button type="button" onClick={() => onChange([...full, full[0].map(() => "")])}>{t("tableRow")}</button>
          <button type="button" onClick={() => onChange(full.map((r) => [...r, ""]))}>{t("tableColumn")}</button>
          <button type="button" disabled={full.length < 2} onClick={() => onChange(full.slice(0, -1))}>{t("tableRowOff")}</button>
          <button type="button" disabled={columns < 2} onClick={() => onChange(full.map((r) => r.slice(0, -1)))}>{t("tableColumnOff")}</button>
        </div>
      )}
      <p className="hint">{t(fixed ? "tableLiveHint" : "tableHint")}</p>
    </>
  );
}

interface Props {
  note: Note;
  value: number | null;
  tables: Tables;
  onSave(change: { shape?: object; style?: string; text?: string; height?: number }): void;
  onClose(): void;
}
/** Çift tıklanan ölçünün, işaret çizgisinin, tablonun, sembolün ya da alanlı yazının düzenleyicisi. */
export function NoteEditor({ note, value, tables, onSave, onClose }: Props) {
  const { shape } = note;
  const kind = shape.kind;
  const [text, setText] = useState(kind === "field" ? (shape.form ?? "") : (note.text ?? ""));
  const [style, setStyle] = useState(note.style ?? "");
  const [height, setHeight] = useState(formatExact(note.height ?? null));
  const [cells, setCells] = useState(shape.cells ?? [[""]]);
  const sized = ["table", "symbol", "leader"].includes(kind);
  const tall = height.trim() ? parseNumber(height) : null;
  const bad = (sized && height.trim() !== "" && !((tall ?? 0) > 0)) || (["leader", "field"].includes(kind) && !text.trim() && !shape.block);
  return (
    <Dialog title={t(`note_${kind}`)} onClose={onClose} wide={kind === "table"}>
      <form className="noteform" data-kind={kind} onSubmit={(e) => {
        e.preventDefault();
        if (bad) return;
        onSave({
          ...(kind === "table" ? { shape: { ...shape, cells, widths: [] } } : kind === "field" ? { shape: { ...shape, form: text } } : kind === "symbol" ? {} : { text }),
          ...(kind !== "table" && kind !== "field" ? { style } : {}),
          ...(sized && tall ? { height: tall } : {}),
        });
      }}>
        {value !== null && <p className="hint">{t("noteMeasured")}: {formatNumber(value, 4)}{kind === "angle" ? "°" : " m"}</p>}
        {kind === "table" ? <Cells cells={cells} fixed={!!shape.data} onChange={setCells} />
          : kind === "leader" ? <Field label={t("leaderText")}><textarea rows={3} autoFocus value={text} onChange={(e) => setText(e.target.value)} /></Field>
          : kind === "symbol" ? null
          : <Field label={t(kind === "field" ? "noteForm" : "dimText")} title={kind === "field" ? undefined : t("dimTextHint")}><input autoFocus autoComplete="off" value={text} placeholder={kind === "field" ? "" : "<>"} onChange={(e) => setText(e.target.value)} /></Field>}
        {kind !== "table" && kind !== "field" && <Choice label={t("dimStyle")} value={style} options={styleNames(tables.dims, "styleFirst")} onChange={setStyle} />}
        {sized && <Field label={t("editHeight")}><input value={height} aria-invalid={bad} onChange={(e) => setHeight(e.target.value)} /></Field>}
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={bad}>{t("dialogSave")}</button></div>
      </form>
    </Dialog>
  );
}
