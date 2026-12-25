import { useMemo, useState, type ReactNode, type Ref } from "react";
import { formatCount, t } from "../i18n";
import { css } from "../render/texts";
import type { LayerRow, StandardReport } from "./api";
import type { Command } from "./commands";
import { faultText } from "./LayersView";
import { useRows } from "./rows";
import { withUnit } from "./units";

/** Katman satırının boyu, piksel (`.layers li`). */
const ROW = 24;

/** Arazi çalışmasının ağaçta gösterilen özeti. */
export interface TerrainBrief {
  /** zemin yüzeyinin adı; kurulmadıysa boş */
  ground: string;
  /** karşılaştırılan yüzeyin adı ya da kotu */
  reference: string;
  /** kazı − dolgu, m³ */
  net: number | null;
  /** tasarlanan yolun boyu, kazı − dolgu */
  road: { length: number; net: number } | null;
}
export const NO_TERRAIN: TerrainBrief = { ground: "", reference: "", net: null, road: null };

interface Props {
  name: string;
  layers: LayerRow[];
  /** standart denetiminin sonucu */
  odd: StandardReport | null;
  visible: readonly boolean[];
  onVisible(v: boolean[]): void;
  /** katman başına nokta sayısı */
  points: [string, number][];
  terrain: TerrainBrief;
  /** canlı kümeler: adı, sayısı; tıklanınca seçilir */
  sets: { name: string; count: number }[];
  onSet(name: string): void;
  /** açık modüllerin adları; tıklanınca paneli açılır */
  modules: Command[];
  onTerrain(road: boolean): void;
  onLayers(): void;
  epsg: number;
  /** imlecin yeri; App doğrudan yazar */
  place: { lat: Ref<HTMLOutputElement>; lon: Ref<HTMLOutputElement>; geoid: Ref<HTMLOutputElement> };
  tasks: Command[];
}

type Branch = "project" | "sets" | "layers" | "points" | "surfaces" | "results" | "crs";
const START: Branch[] = ["project", "sets", "surfaces", "results"];
const KEY = "gezginAcik";
const saved = (): Branch[] => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "") as Branch[];
  } catch {
    return START;
  }
};
const signed = (v: number) => `${v > 0 ? "+" : ""}${withUnit("volume", v, 1)}`;

export function Explorer({ name, layers, visible, onVisible, odd, points, sets, onSet, terrain, modules, onTerrain, onLayers, epsg, place, tasks }: Props) {
  const [open, setOpen] = useState(saved);
  const is = (b: Branch) => open.includes(b);
  const toggle = (b: Branch) => {
    const next = is(b) ? open.filter((x) => x !== b) : [...open, b];
    localStorage.setItem(KEY, JSON.stringify(next));
    setOpen(next);
  };
  /** Dalın adı ve içi; `arrow` yoksa ok yalnız açıkken görünür. */
  const branch = (b: Branch, title: string, value: ReactNode, children: ReactNode, className = "") => (
    <>
      <button className={`tr ${b === "project" ? "" : "in1"} ${className}`} aria-expanded={is(b)} onClick={() => toggle(b)}>
        <span className="name">{is(b) ? "▾ " : ""}{title}</span>
        {value !== null && <output>{value}</output>}
      </button>
      {is(b) && children}
    </>
  );
  const leaf = (title: string, value: ReactNode, run?: () => void, accent = false) => (
    <button key={title} className="tr in2" disabled={!run} onClick={run}>
      <span className="name">{title}</span>
      {value !== null && <output className={accent ? "accent" : undefined}>{value}</output>}
    </button>
  );
  const none = (text: string) => <p className="none">{text}</p>;
  const all = (on: boolean) => onVisible(layers.map((l) => on && !l.frozen && !l.gone)); // donuk katman topluca çözülmez
  const shown = useMemo(() => layers.flatMap((l, i) => (l.gone ? [] : [{ l, i }])), [layers]);
  const rows = useRows(shown.length, ROW);
  const wrong = useMemo(() => new Map(odd?.layers.map((o) => [o.name, faultText(o)]) ?? []), [odd]);
  const pointCount = points.reduce((n, p) => n + p[1], 0);
  return (
    <aside className="explorer" aria-label={t("explorer")}>
      <h2 className="sec">{t("explorer")}</h2>
      {branch("project", name, null, (
        <>
          {branch("layers", t("layers"), formatCount(shown.length), (
            <div className="layers">
              <div className="row">
                <button onClick={() => all(true)}>{t("allOn")}</button>
                <button onClick={() => all(false)}>{t("allOff")}</button>
                <button onClick={onLayers} title={t("layersHint")}>{t("layersManage")}</button>
              </div>
              <ul ref={rows.ref}>
                {rows.before > 0 && <li aria-hidden="true" style={{ height: rows.before }} />}
                {shown.slice(rows.first, rows.last).map(({ l, i }) => (
                  <li key={i}>
                    <label title={l.frozen ? `${l.name} · ${t("layerIs_frozen")}` : l.name}>
                      <input type="checkbox" checked={visible[i] ?? true} aria-label={t("layerToggle", l.name)} onChange={(e) => onVisible(visible.with(i, e.target.checked))} />
                      <i style={{ background: css(l.color) }} />
                      <span className="name">{l.name}</span>
                      {l.frozen && <span className="frozen" aria-hidden="true">❄</span>}
                      {wrong.has(l.name) && <span className="odd" role="img" aria-label={wrong.get(l.name)} title={wrong.get(l.name)}>!</span>}
                      <small>{formatCount(l.count)}</small>
                    </label>
                  </li>
                ))}
                {rows.after > 0 && <li aria-hidden="true" style={{ height: rows.after }} />}
              </ul>
            </div>
          ))}
          {branch("points", t("explorerPoints"), formatCount(pointCount), points.length ? points.map(([n, k]) => leaf(n, formatCount(k))) : none(t("explorerNoPoints")))}
          {sets.length > 0 && branch("sets", t("sets"), formatCount(sets.length), sets.map((s) => leaf(s.name, formatCount(s.count), () => onSet(s.name))))}
          {branch("surfaces", t("explorerSurfaces"), null, terrain.ground ? (
            <>
              {leaf(terrain.ground, null, () => onTerrain(false))}
              {terrain.reference && leaf(terrain.reference, null, () => onTerrain(false))}
            </>
          ) : none(t("explorerNoSurface")))}
          {branch("results", t("explorerResults"), null, (
            <>
              {terrain.net !== null && leaf(t("explorerVolume"), signed(terrain.net), () => onTerrain(false), true)}
              {terrain.road && leaf(t("explorerRoad"), signed(terrain.road.net), () => onTerrain(true), true)}
              {modules.map((m) => leaf(m.title, null, m.run))}
              {terrain.net === null && !terrain.road && !modules.length && none(t("explorerNoResult"))}
            </>
          ))}
          {branch("crs", t("crs"), epsg, null)}
          {/* kapalıyken de yazılır: imleç değerleri doğrudan bu alanlara gider */}
          <dl className="place" hidden={!is("crs")}>
            <dt>{t("latitude")}</dt><dd><output ref={place.lat}>–</output></dd>
            <dt>{t("longitude")}</dt><dd><output ref={place.lon}>–</output></dd>
            <dt title={t("geoidTitle")}>{t("geoid")}</dt><dd><output ref={place.geoid}>–</output></dd>
          </dl>
        </>
      ), "root")}
      <h2 className="sec tasks">{t("tasks")}</h2>
      {tasks.map((c) => <button key={c.title} className="tr" disabled={c.disabled} title={c.hint} onClick={c.run}>{c.title}</button>)}
    </aside>
  );
}
