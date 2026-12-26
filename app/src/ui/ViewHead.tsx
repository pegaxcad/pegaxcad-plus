import { useSyncExternalStore, type ReactNode, type Ref } from "react";
import { t } from "../i18n";
import type { Command, Item } from "./commands";
import { Drop } from "./Drop";
import type { TerrainBrief } from "./Explorer";
import { Icon } from "./icons";
import { withUnit } from "./units";

/** Çizimin üstündeki başlık: görünümün adı ve ölçeği, model ile paftalar, kazı ve dolgu renkleri, görünüm düğmeleri. */
export function ViewHead({ title, note, scale, legend, solid, panes, all, children }: { title: string; note: string; /** ekranın ölçeği; App doğrudan yazar */ scale?: Ref<HTMLElement>; legend: boolean; solid: Command; panes: Item[]; all: Command; children: ReactNode }) {
  return (
    <div className="viewhead">
      <b>{title}</b><span className="note">{note}</span>{scale && <span className="mono" ref={scale} />}
      {children}
      <span className="end">
        {legend && <><span className="key"><i className="cutbox" />{t("explorerCut")}</span><span className="key"><i className="fillbox" />{t("explorerFill")}</span></>}
        <button className="ib" data-command={solid.id} aria-label={solid.title} aria-pressed={solid.on} title={solid.title} disabled={solid.disabled} onClick={solid.run}><Icon name="3d-cube-sphere" /></button>
        <Drop title={t("groupPanes")} label={t("viewGrid")} items={panes} className="ib"><Icon name="layout-grid" /></Drop>
        <button className="ib" data-command={all.id} aria-label={all.title} title={all.title} disabled={all.disabled} onClick={all.run}><Icon name="maximize" /></button>
      </span>
    </div>
  );
}

const tall = matchMedia("(min-height: 1000px)");
/** Pencere alttaki iki bölmeye yetecek kadar yüksek mi. */
export const useTall = () => useSyncExternalStore((f) => (tall.addEventListener("change", f), () => tall.removeEventListener("change", f)), () => tall.matches);

/** Alttaki metraj bölmesi: açık hesapların miktarları. Hesap yoksa boş durur, örnek sayı yazılmaz. */
export function QuantityPane({ brief, all, onClose }: { brief: TerrainBrief; all: Command; onClose?: () => void }) {
  const signed = (v: number) => `${v > 0 ? "+" : ""}${withUnit("volume", v, 1)}`;
  const v = brief.volume;
  const rows: [string, string, string][] = [
    ...(v ? [[t("explorerCut"), withUnit("volume", v.cut, 1), "up"], [t("explorerFill"), withUnit("volume", v.fill, 1), "down"], [t("paneNet"), signed(v.cut - v.fill), v.cut > v.fill ? "up" : "down"], [t("paneArea"), withUnit("area", v.area, 1), ""]] as [string, string, string][] : []),
    ...(brief.road ? [[t("paneRoadNet"), signed(brief.road.net), brief.road.net > 0 ? "up" : "down"] as [string, string, string]] : []),
  ];
  return (
    <section className="quantity" aria-label={t("paneQuantity")}>
      <div className="panehead"><b>{t("paneQuantity")}</b><span>{[brief.ground, brief.reference].filter(Boolean).join(" → ")}</span><button className="ib" data-command={all.id} aria-label={all.title} title={all.title} disabled={all.disabled} onClick={all.run}><Icon name="file-export" /></button>{onClose && <button className="ib" aria-label={t("paneClose")} title={t("paneClose")} onClick={onClose}><Icon name="kapat" /></button>}</div>
      {rows.length ? (
        <table>
          <thead><tr><th>{t("paneWork")}</th><th>{t("paneAmount")}</th></tr></thead>
          <tbody>{rows.map(([name, value, way]) => <tr key={name}><td>{name}</td><td className={way}>{value}</td></tr>)}</tbody>
        </table>
      ) : <p className="none">{t("paneQuantityEmpty")}</p>}
    </section>
  );
}
