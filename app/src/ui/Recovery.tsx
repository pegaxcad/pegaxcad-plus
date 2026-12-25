import { useEffect, useState } from "react";
import { formatTime, t } from "../i18n";
import { confirmDelete, errorText, fileName, recoveryDiscard, recoveryList, type Found, type Message } from "./api";

/** Önceki çalışmalardan kalan kurtarma kopyaları; çizim açık değilken gösterilir. */
export function Recovery({ tab, onOpen, onMessage }: { tab: number; onOpen(f: Found): void; onMessage(m: Message): void }) {
  const [found, setFound] = useState<Found[]>([]);
  const failed = (e: unknown) => onMessage({ kind: "error", title: t("recovery"), text: errorText(e) });
  useEffect(() => void recoveryList(tab).then(setFound, failed), []);
  if (!found.length) return null;
  const discard = async (f: Found) => {
    try {
      if (!(await confirmDelete(fileName(f.file ?? f.drawing)))) return;
      await recoveryDiscard(f.id, tab);
      setFound(await recoveryList(tab));
    } catch (e) {
      failed(e);
    }
  };
  return (
    <section className="recovery" aria-label={t("recovery")}>
      <h2>{t("recovery")}</h2>
      <p>{t("recoveryHint")}</p>
      <ul>
        {found.map((f) => (
          <li key={f.id}>
            <div title={f.file ?? f.drawing}>
              <strong>{fileName(f.file ?? f.drawing)}</strong>
              <small>{f.file ? formatTime(f.saved) : t("recoveryNoProject", formatTime(f.saved))}</small>
              {f.newer && <small className="warn">{t("recoveryNewer")}</small>}
            </div>
            <button className="primary" onClick={() => onOpen(f)}>{t("recoveryOpen")}</button>
            <button onClick={() => void discard(f)}>{t("recoveryDelete")}</button>
          </li>
        ))}
      </ul>
    </section>
  );
}
