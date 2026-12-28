/** Komutun sonuç penceresi: ad ve değer satırları. */
import { Fragment } from "react";
import { t } from "../i18n";
import { PanelHead } from "./form";

export interface Result {
  title: string;
  rows: readonly (readonly [string, string])[];
  /** ayrıntılı ekranı açan komut */
  more: string;
}
export function ResultPanel({ result, onClose, onMore }: { result: Result; onClose(): void; onMore(id: string): void }) {
  return (
    <aside className="terrain result" aria-label={result.title}>
      <PanelHead title={result.title} onClose={onClose} />
      <dl className="kv">{result.rows.map(([k, v]) => <Fragment key={k}><dt>{k}</dt><dd>{v}</dd></Fragment>)}</dl>
      <div className="tools">
        <button onClick={() => void navigator.clipboard.writeText(result.rows.map((r) => r.join("\t")).join("\n"))}>{t("resultCopy")}</button>
        <button onClick={() => onMore(result.more)}>{t("resultMore")}</button>
      </div>
    </aside>
  );
}
