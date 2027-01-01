/** Revizyon karşılaştırma: eklenen yeşil, silinen kırmızı, değişen sarı. Hesap Rust'tadır (`pegax_project::compare`). */
import { useState } from "react";
import { formatCount, formatNumber, t, type MessageKey } from "../i18n";
import { fileName, type Difference, type DiffRow, type P2 } from "./api";
import { Check } from "./form";
import { Output } from "./ResultPanel";
import { signedUnit, withUnit } from "./units";

export type What = DiffRow["what"];
export const WHATS: readonly What[] = ["added", "removed", "changed"];
/** Listede bir kerede gösterilen satır. */
const PAGE = 200;

const gap = (kind: "length" | "area" | "volume", [a, b]: readonly [number, number], digits: number) => `${withUnit(kind, a, digits)} → ${withUnit(kind, b, digits)} (${signedUnit(kind, b - a, digits)})`;
const pair = (v: P2) => `${formatCount(v[0])} → ${formatCount(v[1])}`;

export function ComparePanel({ path, file, result, shown, onShown, onRow }: { path: string; /** karşılaştırılan eski dosya */ file: string; result: Difference | null; shown: readonly What[]; onShown(w: What[]): void; onRow(r: DiffRow): void }) {
  const [layer, setLayer] = useState("");
  const [most, setMost] = useState(PAGE);
  const rows = result?.rows.filter((r) => shown.includes(r.what) && (!layer || r.layer === layer)) ?? [];
  const total = result?.counts.reduce((a, b) => a + b, 0) ?? 0;
  const detail = (r: DiffRow) => [
    ...(r.how.length ? [r.how.map((h) => t(`how_${h}` as MessageKey)).join(", ")] : []),
    ...(r.shift ? [withUnit("length", r.shift, 3)] : []),
    ...(r.area ? [gap("area", r.area, 2)] : []),
    ...(r.text ? [`“${r.text[0]}” → “${r.text[1]}”`] : []),
    ...(r.layers ? [r.layers.join(" → ")] : []),
  ].join(" · ");
  return (
    <section className="jobform compare" aria-label={t("compare")}>
      {!result && <p className="hint">{t("compareHint")}</p>}
      {result && (
        <>
          <p title={file}>{t("compareOld")}: <strong>{fileName(file)}</strong></p>
          <div className="diffcounts" role="group" aria-label={t("compareShow")}>
            {WHATS.map((w, i) => <Check key={w} label={`${t(`diff_${w}`)} ${formatCount(result.counts[i])}`} value={shown.includes(w)} onChange={(on) => onShown(WHATS.filter((o) => (o === w ? on : shown.includes(o))))} />)}
          </div>
          {!total && <p className="good" role="status">{t("compareSame", formatCount(result.same))}</p>}
          <h2 className="sec">{t("compareSums")}</h2>
          <dl className="kv diffsums">
            <dt>{t("propObjects")}</dt><dd>{pair(result.total.count)}</dd>
            <dt>{t("compareLength")}</dt><dd>{gap("length", result.total.length, 2)}</dd>
            <dt>{t("compareArea")}</dt><dd>{gap("area", result.total.area, 2)}</dd>
            {result.ground && <><dt>{t("compareGround")}</dt><dd>{t("compareGroundText", withUnit("volume", result.ground.cut, 0), withUnit("volume", result.ground.fill, 0), withUnit("area", result.ground.area, 0))}</dd></>}
            {result.figures.map(({ name, value: [a, b] }) => {
              const kind = name === "roadLength" ? "length" : "volume";
              const one = (v: number | null) => (v === null ? "–" : withUnit(kind, v, kind === "length" ? 2 : 0));
              return [<dt key={name}>{t(`figure_${name}` as MessageKey)}</dt>, <dd key={`${name}v`}>{a !== null && b !== null ? gap(kind, [a, b], kind === "length" ? 2 : 0) : `${one(a)} → ${one(b)}`}</dd>];
            })}
          </dl>
          {result.layers.length > 0 && (
            <div className="scroll">
              <table className="difflayers">
                <thead><tr><th>{t("editLayer")}</th><th>{t("propObjects")}</th><th>{t("compareArea")}</th></tr></thead>
                <tbody>{result.layers.map((l) => <tr key={l.name} aria-selected={l.name === layer} onClick={() => setLayer(l.name === layer ? "" : l.name)}><td>{l.name}</td><td>{pair(l.count)}</td><td>{l.area[0] === l.area[1] ? "" : signedUnit("area", l.area[1] - l.area[0], 2)}</td></tr>)}</tbody>
              </table>
            </div>
          )}
          <h2 className="sec">{t("compareList")}{layer && ` · ${layer}`}</h2>
          <ul className="diffrows" aria-label={t("compareList")}>
            {rows.slice(0, most).map((r, i) => (
              <li key={i}><button data-what={r.what} onClick={() => onRow(r)}><strong>{t(`kind_${r.kind}` as MessageKey)}</strong><span>{r.layer}</span><small>{detail(r)}</small></button></li>
            ))}
          </ul>
          {rows.length > most && <button onClick={() => setMost(most + PAGE)}>{t("compareMore", formatNumber(rows.length - most, 0))}</button>}
          {result.rows.length < total && <p className="muted">{t("compareCut", formatCount(result.rows.length), formatCount(total))}</p>}
          <Output title={t("compare")} path={path} head={[t("compareShow"), t("propKind"), t("editLayer"), "E", "N", "Δ m", "m²", "m²"]} digits={[null, null, null, 3, 3, 4, 2, 2]}
            rows={result.rows.map((r) => [t(`diff_${r.what}`), t(`kind_${r.kind}` as MessageKey), r.layer, (r.box[0] + r.box[2]) / 2, (r.box[1] + r.box[3]) / 2, r.shift ?? null, ...(r.area ?? [null, null])])} />
        </>
      )}
    </section>
  );
}
