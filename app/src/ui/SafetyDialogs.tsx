/** Veri güvenliğinin pencereleri: işlem günlüğü ve yedekler. */
import { useEffect, useMemo, useState } from "react";
import { formatCount, formatNumber, formatTime, searchKey, t, type MessageKey } from "../i18n";
import { backupList, errorText, fileName, type Act, type Backup } from "./api";
import { doneText } from "./CommandDialogs";
import { Dialog } from "./Dialog";

/** Günlüğün ekranda bir kerede çizilen satırı. */
const MOST = 500;
const OWN: Record<string, MessageKey> = { undo: "editUndo", redo: "editRedo", save: "journalSave", open: "journalOpen", restore: "journalRestore" };
export const actText = (a: Act) => (OWN[a.cmd] ? `${t(OWN[a.cmd])}${a.count && a.count > 1 ? ` ×${formatCount(a.count)}` : ""}${a.name ? `: ${a.name}` : ""}` : doneText({ cmd: a.cmd, count: a.count ?? 0, value: null, name: a.name ?? null }));

export function JournalDialog({ list, onSave, onClose }: { list: readonly Act[]; onSave(csv: string): void; onClose(): void }) {
  const [query, setQuery] = useState("");
  const rows = useMemo(() => {
    const q = searchKey(query).trim();
    return list.map((a) => ({ a, text: actText(a) })).reverse().filter((r) => !q || searchKey(`${r.a.who} ${r.text}`).includes(q));
  }, [list, query]);
  const cell = (s: string) => `"${(/^[=+\-@\t]/.test(s) ? `'${s}` : s).replaceAll('"', '""')}"`;
  return (
    <Dialog title={t("journal").replace(/…$/, "")} onClose={onClose} wide>
      <p className="hint">{t("journalHint")}</p>
      <input className="wide" aria-label={t("journalFilter")} placeholder={t("journalFilter")} value={query} onChange={(e) => setQuery(e.target.value)} />
      <div className="scroll history">
        <table className="journal">
          <thead><tr><th>{t("journalWhen")}</th><th>{t("journalWho")}</th><th>{t("journalWhat")}</th></tr></thead>
          <tbody>{rows.slice(0, MOST).map((r, i) => <tr key={i}><td>{formatTime(r.a.at)}</td><td>{r.a.who}</td><td>{r.text}</td></tr>)}</tbody>
        </table>
        {!rows.length && <p className="hint">{t("journalNone")}</p>}
      </div>
      <div className="acts"><button disabled={!rows.length} onClick={() => onSave([[t("journalWhen"), t("journalWho"), t("journalWhat")], ...rows.toReversed().map((r) => [new Date(r.a.at).toISOString(), r.a.who, r.text])].map((l) => l.map(cell).join(";")).join("\r\n"))}>{t("journalSaveAs")}</button></div>
    </Dialog>
  );
}

export function BackupsDialog({ tab, onOpen, onNow, onClose }: { tab: number; onOpen(b: Backup): void; /** şimdi yedekler */ onNow: (() => Promise<void>) | null; onClose(): void }) {
  const [list, setList] = useState<Backup[] | null>(null);
  const [error, setError] = useState("");
  const load = () => backupList(tab).then(setList, (e) => setError(errorText(e)));
  useEffect(() => void load(), []);
  return (
    <Dialog title={t("backups").replace(/…$/, "")} onClose={onClose}>
      <p className="hint">{t("backupsHint")}</p>
      {error && <p className="warn" role="alert">{error}</p>}
      {list && !list.length && <p className="hint">{t("backupsNone")}</p>}
      <ul className="views backups">
        {list?.map((b) => (
          <li key={b.id}><div title={b.file ?? b.drawing}><strong>{fileName(b.file ?? b.drawing)}</strong><small>{formatTime(b.saved)} · {formatNumber(b.size / 1024, 0)} KB</small></div><button onClick={() => (onClose(), onOpen(b))}>{t("backupOpen")}</button></li>
        ))}
      </ul>
      {onNow && <div className="acts"><button onClick={() => void onNow().then(load, (e) => setError(errorText(e)))}>{t("backupNow")}</button></div>}
    </Dialog>
  );
}
