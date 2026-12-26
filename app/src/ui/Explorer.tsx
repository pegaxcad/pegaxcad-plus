import { useMemo, useState, type ReactNode, type Ref } from "react";
import { formatCount, searchKey, t } from "../i18n";
import { css } from "../render/texts";
import type { LayerRow, StandardReport } from "./api";
import type { Command } from "./commands";
import { Drop } from "./Drop";
import { Icon, type IconName } from "./icons";
import { faultText } from "./LayersView";
import { nameFilter, useRows } from "./rows";
import { withUnit } from "./units";

/** Katman satırının boyu, piksel (`.layers li`). */
const ROW = 25;

/** Arazi çalışmasının ağaçta gösterilen özeti. */
export interface TerrainBrief {
  /** zemin yüzeyinin adı; kurulmadıysa boş */
  ground: string;
  /** karşılaştırılan yüzeyin adı ya da kotu */
  reference: string;
  /** kazı − dolgu, m³ */
  net: number | null;
  /** kazı, dolgu (m³) ve hesaplanan alan (m²) */
  volume: { cut: number; fill: number; area: number } | null;
  /** tasarlanan yolun boyu, kazı − dolgu */
  road: { length: number; net: number } | null;
}
export const NO_TERRAIN: TerrainBrief = { ground: "", reference: "", net: null, volume: null, road: null };

interface Props {
  name: string;
  layers: LayerRow[];
  /** standart denetiminin sonucu */
  odd: StandardReport | null;
  visible: readonly boolean[];
  onVisible(v: boolean[]): void;
  /** yeni nesnelerin katmanı */
  layer: string;
  onLayer(name: string): void;
  onLock(name: string, locked: boolean): void;
  onNewLayer(name: string): void;
  /** katman başına nokta sayısı */
  points: [string, number][];
  terrain: TerrainBrief;
  /** arazi panelinde kesit hattı var */
  section: boolean;
  /** canlı kümeler: adı, sayısı; tıklanınca seçilir */
  sets: { name: string; count: number }[];
  onSet(name: string): void;
  /** açık modüllerin adları; tıklanınca paneli açılır */
  modules: Command[];
  onTerrain(road: boolean): void;
  onLayers(): void;
  /** paftaların adları */
  sheets: string[];
  onSheet(i: number): void;
  epsg: number;
  /** imlecin yeri; App doğrudan yazar */
  place: { lat: Ref<HTMLOutputElement>; lon: Ref<HTMLOutputElement>; geoid: Ref<HTMLOutputElement> };
  /** “+” menüsü */
  tasks: Command[];
  search: Command;
}

type Branch = "project" | "sets" | "layers" | "points" | "surfaces" | "results" | "road" | "network" | "structures" | "sheets" | "crs";
const START: Branch[] = ["project", "sets", "surfaces", "results", "road", "layers"];
const KEY = "agacAcik";
const ICONS: Record<Exclude<Branch, "layers">, IconName> = { project: "proje", sets: "grupla", points: "nokta", surfaces: "arazi", results: "kazi-dolgu", road: "yol", network: "altyapi", structures: "yapilar", sheets: "pafta", crs: "koordinat" };
const saved = (): Branch[] => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "") as Branch[];
  } catch {
    return START;
  }
};
const signed = (v: number) => `${v > 0 ? "+" : ""}${withUnit("volume", v, 1)}`;

export function Explorer({ name, layers, visible, onVisible, layer, onLayer, onLock, onNewLayer, odd, points, sets, onSet, terrain, section, modules, onTerrain, onLayers, sheets, onSheet, epsg, place, tasks, search }: Props) {
  const [open, setOpen] = useState(saved);
  /** açık küçük kutu: süzgeç ya da yeni katman */
  const [box, setBox] = useState<"" | "find" | "new">("");
  const [text, setText] = useState("");
  const is = (b: Branch) => open.includes(b);
  const toggle = (b: Branch) => {
    const next = is(b) ? open.filter((x) => x !== b) : [...open, b];
    localStorage.setItem(KEY, JSON.stringify(next));
    setOpen(next);
  };
  const branch = (b: Exclude<Branch, "layers">, title: string, value: ReactNode, children: ReactNode) => (
    <>
      <button className={`tr ${b === "project" ? "root" : "in1"}`} aria-expanded={is(b)} onClick={() => toggle(b)}>
        <Icon name={is(b) ? "chevron-down" : "chevron-right"} size={12} />
        <Icon name={ICONS[b]} />
        <span className="name">{title}</span>
        {value !== null && <output>{value}</output>}
      </button>
      {is(b) && children}
    </>
  );
  const leaf = (title: string, icon: IconName, value: ReactNode, run?: () => void, accent = false) => (
    <button key={title} className="tr in2" disabled={!run} onClick={run}>
      <Icon name={icon} />
      <span className="name">{title}</span>
      {value !== null && <output className={accent ? "accent" : undefined}>{value}</output>}
    </button>
  );
  const none = (text: string) => <p className="none">{text}</p>;
  const all = (on: boolean) => onVisible(layers.map((l) => on && !l.frozen && !l.gone)); // donuk katman topluca çözülmez
  const shown = useMemo(() => {
    const ok = nameFilter(box === "find" ? text : "");
    return layers.flatMap((l, i) => (l.gone || !ok(searchKey(l.name)) ? [] : [{ l, i }]));
  }, [layers, box, text]);
  const rows = useRows(shown.length, ROW);
  const wrong = useMemo(() => new Map(odd?.layers.map((o) => [o.name, faultText(o)]) ?? []), [odd]);
  const pointCount = points.reduce((n, p) => n + p[1], 0);
  const used = (...ids: string[]) => modules.filter((m) => ids.includes(m.id.replace("open:", "")));
  const module = (m: Command) => leaf(m.title, m.icon ?? "proje", null, m.run);
  const [earth, road, network] = [used("volume", "pit", "grading"), used("junction"), used("utility")];
  const swap = (b: "find" | "new") => (setText(""), setBox(box === b ? "" : b));
  return (
    <aside className="explorer" aria-label={t("explorer")}>
      <h2 className="ph">
        <span className="name">{t("explorerTitle")}</span>
        <button className="ib" data-command={search.id} aria-label={t("search")} title={t("search")} onClick={search.run}><Icon name="search" /></button>
        <Drop title={t("tasks")} label={t("explorerAdd")} items={tasks} className="ib"><Icon name="plus" /></Drop>
      </h2>
      <div className="tree">
        {branch("project", name, null, (
          <>
            {branch("surfaces", t("explorerTerrain"), null, terrain.ground ? (
              <>
                {leaf(terrain.ground, "yuzey", "TIN", () => onTerrain(false))}
                {terrain.reference && leaf(terrain.reference, "yuzey", null, () => onTerrain(false))}
                {section && leaf(t("terrainSection"), "kesit", null, () => onTerrain(false))}
              </>
            ) : none(t("explorerNoSurface")))}
            {branch("results", t("explorerEarth"), null, (
              <>
                {terrain.net !== null && leaf(t("explorerVolume"), "kubaj", signed(terrain.net), () => onTerrain(false), true)}
                {earth.map(module)}
                {terrain.net === null && !earth.length && none(t("explorerNoResult"))}
              </>
            ))}
            {branch("structures", t("groupStructures"), null, none(t("ribbonLater")))}
            {branch("road", t("explorerRoads"), null, (
              <>
                {terrain.road && leaf(t("explorerRoad"), "yol", signed(terrain.road.net), () => onTerrain(true), true)}
                {road.map(module)}
                {!terrain.road && !road.length && none(t("explorerNoRoad"))}
              </>
            ))}
            {branch("network", t("utility"), null, network.length ? network.map(module) : none(t("explorerNoResult")))}
            {used("survey", "cadastre").map((m) => <button key={m.id} className="tr in1 single" onClick={m.run}><Icon name={m.icon ?? "proje"} /><span className="name">{m.title}</span></button>)}
            {branch("points", t("explorerPoints"), formatCount(pointCount), points.length ? points.map(([n, k]) => leaf(n, "nokta", formatCount(k))) : none(t("explorerNoPoints")))}
            {sets.length > 0 && branch("sets", t("sets"), formatCount(sets.length), sets.map((s) => leaf(s.name, "grupla", formatCount(s.count), () => onSet(s.name))))}
            {branch("sheets", t("explorerSheets"), sheets.length ? formatCount(sheets.length) : null, sheets.length ? sheets.map((n, i) => leaf(n, "pafta", null, () => onSheet(i))) : none(t("explorerNoSheet")))}
            {branch("crs", t("crs"), epsg, null)}
            {/* kapalıyken de yazılır: imleç değerleri doğrudan bu alanlara gider */}
            <dl className="place" hidden={!is("crs")}>
              <dt>{t("latitude")}</dt><dd><output ref={place.lat}>–</output></dd>
              <dt>{t("longitude")}</dt><dd><output ref={place.lon}>–</output></dd>
              <dt title={t("geoidTitle")}>{t("geoid")}</dt><dd><output ref={place.geoid}>–</output></dd>
            </dl>
          </>
        ))}
      </div>
      <section className="layers" aria-label={t("layers")} data-open={is("layers") || undefined}>
        <div className="ph">
          <button className="tr" aria-expanded={is("layers")} onClick={() => toggle("layers")}><span className="name">{t("layers")}</span><output>{formatCount(layers.filter((l) => !l.gone).length)}</output></button>
          {is("layers") && <>
            <button className="ib" aria-label={t("allOn")} title={t("allOn")} onClick={() => all(true)}><Icon name="eye" /></button>
            <button className="ib" aria-label={t("allOff")} title={t("allOff")} onClick={() => all(false)}><Icon name="eye-off" /></button>
            <button className="ib" aria-label={t("layersManage")} title={t("layersHint")} onClick={onLayers}><Icon name="katmanlar" /></button>
            <button className="ib" aria-label={t("layersFilter")} title={t("layersFilter")} aria-pressed={box === "find"} onClick={() => swap("find")}><Icon name="filter" /></button>
            <button className="ib" aria-label={t("layersNew")} title={t("layersNew")} aria-pressed={box === "new"} onClick={() => swap("new")}><Icon name="plus" /></button>
          </>}
        </div>
        {is("layers") && box && (
          <form className="layerbox" onSubmit={(e) => {
            e.preventDefault();
            if (box !== "new" || !text.trim()) return;
            onNewLayer(text.trim());
            swap("new");
          }}>
            <input autoFocus aria-label={t(box === "find" ? "layersFilter" : "layersNewName")} placeholder={t(box === "find" ? "layersSearchHint" : "layersNewName")} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), swap(box))} />
          </form>
        )}
        {is("layers") && (
          <ul ref={rows.ref}>
            {rows.before > 0 && <li aria-hidden="true" style={{ height: rows.before }} />}
            {shown.slice(rows.first, rows.last).map(({ l, i }) => (
              <li key={i} aria-current={l.name === layer || undefined}>
                <label title={l.frozen ? `${l.name} · ${t("layerIs_frozen")}` : l.name}>
                  <input type="checkbox" checked={visible[i] ?? true} aria-label={t("layerToggle", l.name)} onChange={(e) => onVisible(visible.with(i, e.target.checked))} />
                  <Icon name={visible[i] ?? true ? "eye" : "eye-off"} />
                </label>
                <button className="lock" aria-label={t("layerSwitch", l.name)} aria-pressed={l.locked} title={t(l.locked ? "layersUnlock" : "layersDoLock")} onClick={() => onLock(l.name, !l.locked)}><Icon name={l.locked ? "lock" : "lock-open"} /></button>
                <i style={{ background: css(l.color) }} />
                <button className="name" tabIndex={-1} title={t("layerCurrent")} onDoubleClick={() => onLayer(l.name)}>{l.name}</button>
                {l.frozen && <span className="frozen" aria-hidden="true">❄</span>}
                {wrong.has(l.name) && <span className="odd" role="img" aria-label={wrong.get(l.name)} title={wrong.get(l.name)}>!</span>}
                {l.name === layer && <em>{t("layerIsCurrent")}</em>}
                <small>{formatCount(l.count)}</small>
              </li>
            ))}
            {rows.after > 0 && <li aria-hidden="true" style={{ height: rows.after }} />}
          </ul>
        )}
      </section>
    </aside>
  );
}
