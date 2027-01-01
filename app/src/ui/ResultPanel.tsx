/** Komutun sonuç penceresi: ad ve değer satırları ya da tablo. Yalnız sonucu, kopyalama ve dışa aktarma düğmelerini gösterir. */
import { Fragment, useState } from "react";
import { formatCount, formatNumber, formatSheet, sheet, t } from "../i18n";
import { errorText, pickOutput, writeText, type P2 } from "./api";
import { csv } from "./form";
import type { Site } from "./flows/site";
import { useRows } from "./rows";

export type Value = string | number | null;
export interface ResultTable {
  head: readonly string[];
  /** sayı sütunlarının basamağı; yazıda boş */
  digits?: readonly (number | null)[];
  /** panoya ve dosyaya giden ondalık, ekrandakinden çoksa */
  fine?: readonly number[];
  rows: readonly (readonly Value[])[];
  warn?(i: number): boolean;
  /** satırın çizimdeki yeri */
  at?(i: number): P2 | null;
  /** satıra basınca yapılan iş; tek adımda geri alınır */
  pick?(site: Site, i: number): Promise<unknown>;
  /** satırın düğmesi; tek adımda geri alınır */
  act?: { label: string; run(site: Site, i: number): Promise<unknown> };
}
export interface ExtraTable { title: string; head: readonly string[]; digits?: readonly (number | null)[]; rows: readonly (readonly Value[])[]; warn?(i: number): boolean; at?(i: number): P2 | null }
export interface Result {
  title: string;
  rows?: readonly (readonly [string, string])[];
  notes?: readonly string[];
  table?: ResultTable;
  /** aynı sonucun öteki tabloları */
  more?: readonly ExtraTable[];
}
/** Hesap yenilendikçe yeniden kurulan sonuç; null: gösterilecek bir şey kalmadı. */
export type ResultOf = Result | (() => Result | null);
const ROW = 24;
/** ek tablonun ekrana yazılan satırı; dosyada hepsi vardır */
const MORE = 200;
const shown = (v: Value, digits?: number | null) => (v === null ? "–" : typeof v === "number" ? formatNumber(v, digits ?? 2) : v);

/** Sonucun iki düğmesi: tablolama programına kopyalar, CSV dosyasına yazar. */
export function Output({ title, path, rows = [], head = [], body, digits, more = [] }: { more?: readonly ExtraTable[]; title: string; path: string; head?: readonly string[]; rows?: readonly (readonly Value[])[]; /** tablodan önceki ad ve değer satırları */ body?: readonly (readonly [string, string])[]; digits?: readonly (number | null)[] }) {
  const [error, setError] = useState("");
  const pairs = body ?? [];
  /** Yazılacak satırlar: sayının ondalığı dilin ayracıyla, ad ve açıklama olduğu gibi. */
  const lines = () => {
    const cells = (l: readonly (readonly Value[])[], d?: readonly (number | null)[]) => l.map((r) => r.map((v, k) => (v === null ? "" : typeof v === "number" ? formatSheet(v, d?.[k] ?? 3) : v)));
    return [
      ...pairs.map(([name, v]) => [name, /^[-+]?\d/.test(v) ? sheet(v) : v]), ...(pairs.length && head.length ? [[]] : []),
      ...(head.length ? [[...head], ...cells(rows, digits)] : []), ...more.flatMap((m) => [[], [m.title], [...m.head], ...cells(m.rows, m.digits)]),
    ];
  };
  const copy = () => void navigator.clipboard.writeText(lines().map((r) => r.join("\t")).join("\n"));
  const save = async () => {
    setError("");
    try {
      const file = await pickOutput(path, title.toLocaleLowerCase("tr").replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, ""), ["csv"]);
      if (file) await writeText(file, csv(lines()));
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <>
      {error && <p className="warn" role="alert">{error}</p>}
      <div className="tools output"><button onClick={copy}>{t("resultCopy")}</button><button onClick={() => void save()}>{t("resultSave")}</button></div>
    </>
  );
}

interface Props {
  result: Result;
  /** çıktı dosyasının önerilen yeri */
  path: string;
  onGo(p: P2): void;
  /** satırın işi, kendi geri alma adımıyla */
  apply(title: string, f: (site: Site) => Promise<unknown>): void;
}
export function ResultPanel({ result: { title, rows = [], notes = [], table, more }, path, onGo, apply }: Props) {
  const [at, setAt] = useState(-1);
  const list = useRows(table?.rows.length ?? 0, ROW);
  const pick = (i: number) => {
    setAt(i);
    const p = table!.at?.(i);
    if (p) onGo(p);
    if (table!.pick) apply(title, (site) => table!.pick!(site, i));
  };
  const can = !!(table?.at || table?.pick);
  return (
    <section className="jobform result" aria-label={title}>
      {notes.map((n) => <p key={n} className="hint">{n}</p>)}
      {rows.length > 0 && <dl className="kv">{rows.map(([k, v]) => <Fragment key={k}><dt>{k}</dt><dd>{v}</dd></Fragment>)}</dl>}
      {table && (
        <div className="grid rows" ref={list.ref}>
          <table aria-label={title}>
            <thead><tr>{table.head.map((h, i) => <th key={i}>{h}</th>)}{table.act && <th />}</tr></thead>
            <tbody>
              {list.before > 0 && <tr style={{ height: list.before }} />}
              {table.rows.slice(list.first, list.last).map((r, k) => {
                const i = list.first + k;
                return (
                  <tr key={i} style={{ height: ROW }} className={[can && "pick", i === at && "sel", table.warn?.(i) && "warn"].filter(Boolean).join(" ") || undefined} onClick={can ? () => pick(i) : undefined}>
                    {r.map((v, c) => <td key={c} className={typeof v === "number" ? "num" : undefined}>{shown(v, table.digits?.[c])}</td>)}
                    {table.act && <td><button className="link" onClick={(e) => (e.stopPropagation(), apply(table.act!.label, (site) => table.act!.run(site, i)))}>{table.act.label}</button></td>}
                  </tr>
                );
              })}
              {list.after > 0 && <tr style={{ height: list.after }} />}
            </tbody>
          </table>
        </div>
      )}
      {table && !table.rows.length && <p className="hint">{t("resultEmpty")}</p>}
      {more?.map((m) => (
        <Fragment key={m.title}>
          <h3>{m.title}</h3>
          <div className="grid rows"><table aria-label={m.title}>
            <thead><tr>{m.head.map((h, i) => <th key={i}>{h}</th>)}</tr></thead>
            <tbody>{m.rows.slice(0, MORE).map((r, i) => <tr key={i} className={[m.at && "pick", m.warn?.(i) && "warn"].filter(Boolean).join(" ") || undefined} onClick={m.at ? () => { const p = m.at!(i); if (p) onGo(p); } : undefined}>{r.map((v, c) => <td key={c} className={typeof v === "number" ? "num" : undefined}>{shown(v, m.digits?.[c])}</td>)}</tr>)}</tbody>
          </table></div>
          {m.rows.length > MORE && <p className="hint">{t("resultRest", formatCount(m.rows.length - MORE))}</p>}
        </Fragment>
      ))}
      <Output title={title} path={path} body={rows} more={more} head={table?.head} rows={table?.rows} digits={table?.fine ?? table?.digits} />
    </section>
  );
}
