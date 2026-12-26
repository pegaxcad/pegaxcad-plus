/** Çizim açık değilken: son dosyalar, şablondan yeni, örnekler, kurtarılacak çalışmalar. */
import { useEffect, useState } from "react";
import { formatTime, t } from "../i18n";
import { fileName, packageFolder, packageJob, SAMPLES, type Found, type Message, type Package, type PackageRow } from "./api";
import { Icon } from "./icons";
import { packageName, packageNote } from "./PackageDialog";
import { Recovery } from "./Recovery";
import { forget, useRecent } from "./recent";

export function StartScreen({ tab, onOpen, onPath, onNew, onSample, onRecover, onMessage }: {
  tab: number; onOpen(): void; onPath(path: string): void; /** paket verilirse ondan */ onNew(p?: Package): void; onSample(name: string): void; onRecover(f: Found): void; onMessage(m: Message): void;
}) {
  const recent = useRecent();
  const [packages, setPackages] = useState<PackageRow[]>([]);
  useEffect(() => void packageFolder().then((folder) => packageJob<PackageRow[]>({ do: "list", folder })).then(setPackages, () => {}), []);
  return (
    <div className="empty start">
      <h1>{t("emptyTitle")}</h1>
      <p>{t("emptyHint")}</p>
      <div className="row">
        <button className="primary" onClick={onOpen}>{t("open")}</button>
        <button onClick={() => onNew()}>{t("newDrawing")}</button>
      </div>
      <Recovery tab={tab} onOpen={onRecover} onMessage={onMessage} />
      <div className="startcolumns">
        <section aria-label={t("startRecent")}>
          <h2>{t("startRecent")}</h2>
          {!recent.length && <p>{t("startRecentNone")}</p>}
          <ul>{recent.map((r) => (
            <li key={r.path}>
              <button className="item" title={r.path} onClick={() => onPath(r.path)}><strong>{fileName(r.path)}</strong><small>{formatTime(r.at)}</small></button>
              <button className="shut" aria-label={t("startForget", fileName(r.path))} title={t("startForget", fileName(r.path))} onClick={() => forget(r.path)}><Icon name="close" size={11} /></button>
            </li>
          ))}</ul>
        </section>
        <section aria-label={t("startTemplates")}>
          <h2>{t("startTemplates")}</h2>
          <ul>{packages.map(({ group, package: p }) => (
            <li key={`${group}/${p.name}`}><button className="item" title={packageNote(p)} onClick={() => onNew(p)}><strong>{packageName(p.name)}</strong><small>{t(`stdGroup_${group}`)} · {t("packageVersion", String(p.version))}</small></button></li>
          ))}</ul>
        </section>
        <section aria-label={t("startSamples")}>
          <h2>{t("startSamples")}</h2>
          <ul>{SAMPLES.map((s) => <li key={s}><button className="item" onClick={() => onSample(s)}><strong>{t(`sample_${s}`)}</strong><small>{t(`sample_${s}Note`)}</small></button></li>)}</ul>
        </section>
      </div>
    </div>
  );
}
