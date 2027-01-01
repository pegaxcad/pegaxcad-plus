import { Fragment, useMemo, useState, type MouseEvent, type ReactNode, type Ref } from "react";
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

/** Ağaçtaki yüzey: 0 olanı katmandan kurulan (adsız) zemindir. */
export interface SurfaceLeaf { id: number; name: string; points: number; breaks: number; outer: boolean; edits: number }
export interface RoadLeaf { id: number; name: string; length: number | null; net: number | null }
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
  /** adlı yüzeyler; zemin adsızsa listede yoktur */
  surfaces: SurfaceLeaf[];
  roads: RoadLeaf[];
  /** zemin olan yüzey ve çalışılan yol */
  surfaceId: number;
  roadId: number;
  /** çalışılan yolun adı; güzergâhı yoksa boş */
  roadName: string;
}
export const NO_TERRAIN: TerrainBrief = { ground: "", reference: "", net: null, volume: null, road: null, surfaces: [], roads: [], surfaceId: 0, roadId: 0, roadName: "" };

/** Ağaç satırının türü: sağ tık menüsü buna göre açılır. */
export type LeafKind = "surface" | "road" | "dig" | "points" | "group" | "sheet" | "section";
/** Yüzeyin ve yolun altındaki satırlar. */
export type SurfacePart = "points" | "breaks" | "contours" | "outer" | "edits";
export type RoadPart = "route" | "grade" | "super" | "section" | "slopes" | "volume";

interface Props {
  name: string;
  /** nokta grupları ve sayıları */
  points: [string, number][];
  pointTotal: number;
  onPoints(): void;
  terrain: TerrainBrief;
  /** ağaçta seçili duran */
  focus: { kind: "surface" | "road" | "dig"; id: number } | null;
  onSurface(id: number, part?: SurfacePart): void;
  onRoad(id: number, part?: RoadPart): void;
  /** kazının aşamaları */
  digs: string[];
  onDig(stage: number): void;
  /** satırın sağ tık menüsü */
  onMenu(kind: LeafKind, id: number, at: { x: number; y: number }): void;
  /** arazi panelinde kesit hattı var */
  section: boolean;
  onSection(): void;
  /** canlı kümeler: adı, sayısı; tıklanınca seçilir */
  sets: { name: string; count: number }[];
  onSet(name: string): void;
  /** açık modüllerin adları; tıklanınca paneli açılır */
  modules: Command[];
  onTerrain(road: boolean): void;
  /** paftaların adları */
  sheets: string[];
  onSheet(i: number): void;
  epsg: number;
  /** imlecin yeri; App doğrudan yazar */
  place: { lat: Ref<HTMLOutputElement>; lon: Ref<HTMLOutputElement>; geoid: Ref<HTMLOutputElement> };
  /** “+” menüsü */
  tasks: Command[];
  search: Command;
  onClose(): void;
}

type Branch = "project" | "sets" | "points" | "surfaces" | "results" | "road" | "network" | "structures" | "sections" | "sheets" | "crs" | `surface:${number}` | `road:${number}`;
const START: Branch[] = ["project", "sets", "surfaces", "results", "road"];
const KEY = "agacAcik";
const ICONS: Record<Exclude<Branch, `surface:${number}` | `road:${number}`>, IconName> = { project: "proje", sets: "grupla", points: "v3/nokta", surfaces: "v3/yuzey", results: "v3/kazal", road: "v3/yol", network: "v3/boru", structures: "v3/yapi", sections: "v3/kesit", sheets: "v3/pafta", crs: "koordinat" };
const saved = (): Branch[] => {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "") as Branch[];
  } catch {
    return START;
  }
};
const signed = (v: number) => `${v > 0 ? "+" : ""}${withUnit("volume", v, 1)}`;

export function Explorer({ name, points, pointTotal, onPoints, sets, onSet, terrain, focus, onSurface, onRoad, digs, onDig, onMenu, section, onSection, modules, onTerrain, sheets, onSheet, epsg, place, tasks, search, onClose }: Props) {
  const [open, setOpen] = useState(saved);
  const is = (b: Branch) => open.includes(b);
  const toggle = (b: Branch) => {
    const next = is(b) ? open.filter((x) => x !== b) : [...open, b];
    localStorage.setItem(KEY, JSON.stringify(next));
    setOpen(next);
  };
  const menu = (kind: LeafKind, id: number) => (e: MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    onMenu(kind, id, { x: e.clientX, y: e.clientY });
  };
  const branch = (b: keyof typeof ICONS, title: string, value: ReactNode, children: ReactNode, kind?: LeafKind) => (
    <>
      <button className={`tr ${b === "project" ? "root" : "in1"}`} aria-expanded={is(b)} onClick={() => toggle(b)} onContextMenu={kind && menu(kind, -1)}>
        <Icon name={is(b) ? "chevron-down" : "chevron-right"} size={12} />
        <Icon name={ICONS[b]} />
        <span className="name">{title}</span>
        {value !== null && <output>{value}</output>}
      </button>
      {is(b) && children}
    </>
  );
  const leaf = (title: string, icon: IconName, value: ReactNode, run?: () => void, accent = false, onContext?: (e: MouseEvent) => void) => (
    <button key={title} className="tr in2" disabled={!run} onClick={run} onContextMenu={onContext}>
      <Icon name={icon} />
      <span className="name">{title}</span>
      {value !== null && <output className={accent ? "accent" : undefined}>{value}</output>}
    </button>
  );
  /** Kendi alt satırları olan yüzey ya da yol. */
  const node = (b: `surface:${number}` | `road:${number}`, title: string, icon: IconName, value: ReactNode, run: () => void, on: boolean, kind: LeafKind, id: number, parts: [string, IconName, ReactNode, () => void][]) => (
    <Fragment key={b}>
      <div className="tr in2 node" aria-current={on || undefined} onContextMenu={menu(kind, id)}>
        <button className="twist" aria-expanded={is(b)} aria-label={title} onClick={() => toggle(b)}><Icon name={is(b) ? "chevron-down" : "chevron-right"} size={12} /></button>
        <button className="body" onClick={run}><Icon name={icon} /><span className="name">{title}</span>{value !== null && <output>{value}</output>}</button>
      </div>
      {is(b) && parts.map(([text, icon, n, run]) => <button key={text} className="tr in3" onClick={run}><Icon name={icon} /><span className="name">{text}</span>{n !== null && <output>{n}</output>}</button>)}
    </Fragment>
  );
  const none = (text: string) => <p className="none">{text}</p>;
  const used = (...ids: string[]) => modules.filter((m) => ids.includes(m.id.replace("open:", "")));
  const module = (m: Command) => leaf(m.title, m.icon ?? "proje", null, m.run);
  const [earth, road, network] = [used("volume", "pit", "grading"), used("junction"), used("utility")];
  const plain = terrain.ground && !terrain.surfaceId;
  const picked = (kind: "surface" | "road", id: number) => focus?.kind === kind && focus.id === id;
  return (
    <aside className="explorer" aria-label={t("explorer")}>
      <h2 className="ph">
        <span className="name">{t("explorerTitle")}</span>
        <button className="ib" data-command={search.id} aria-label={t("search")} title={t("search")} onClick={search.run}><Icon name="search" /></button>
        <Drop title={t("tasks")} label={t("explorerAdd")} items={tasks} className="ib"><Icon name="plus" /></Drop>
        <button className="ib" aria-label={t("panelHide", t("explorer"))} title={t("panelHide", t("explorer"))} onClick={onClose}><Icon name="kapat" /></button>
      </h2>
      <div className="tree">
        {branch("project", name, null, (
          <>
            {branch("points", t("explorerPoints"), formatCount(pointTotal), points.length ? points.map(([n, k]) => leaf(n, "v3/nokta", formatCount(k), onPoints)) : none(t("explorerNoPoints")), "points")}
            {sets.length > 0 && branch("sets", t("explorerGroups"), formatCount(sets.length), sets.map((s, i) => leaf(s.name, "grupla", formatCount(s.count), () => onSet(s.name), false, menu("group", i))))}
            {branch("surfaces", t("explorerSurfaces"), terrain.surfaces.length ? formatCount(terrain.surfaces.length) : null, terrain.ground || terrain.surfaces.length ? (
              <>
                {plain && leaf(terrain.ground, "v3/yuzey", "TIN", () => onSurface(0), false, menu("surface", 0))}
                {terrain.surfaces.map((s) => node(`surface:${s.id}`, s.name, "v3/yuzey", null, () => onSurface(s.id), picked("surface", s.id), "surface", s.id, [
                  [t("explorerPoints"), "v3/nokta", s.points ? formatCount(s.points) : null, () => onSurface(s.id, "points")],
                  [t("partBreaks"), "v3/kirik", s.breaks ? formatCount(s.breaks) : null, () => onSurface(s.id, "breaks")],
                  [t("partContours"), "v3/eetik", null, () => onSurface(s.id, "contours")],
                  [t("partOuter"), "v3/sinir", s.outer ? "✓" : null, () => onSurface(s.id, "outer")],
                  [t("partEdits"), "v3/nek", s.edits ? formatCount(s.edits) : null, () => onSurface(s.id, "edits")],
                ]))}
                {terrain.reference && leaf(terrain.reference, "yuzey", null, () => onTerrain(false))}
              </>
            ) : none(t("explorerNoSurface")), "surface")}
            {branch("road", t("explorerRoads"), terrain.roads.length > 1 ? formatCount(terrain.roads.length) : null, (
              <>
                {terrain.roads.map((r) => node(`road:${r.id}`, r.name, "v3/yol", r.net !== null ? signed(r.net) : r.length === null ? null : withUnit("length", r.length / 1000, 3).replace(/ m$/, " km"), () => onRoad(r.id), picked("road", r.id), "road", r.id, [
                  [t("groupRoute"), "v3/some", null, () => onRoad(r.id, "route")],
                  [t("roadRed"), "v3/duseyk", null, () => onRoad(r.id, "grade")],
                  [t("partSuper"), "v3/dever", null, () => onRoad(r.id, "super")],
                  [t("roadTemplate"), "v3/tip", null, () => onRoad(r.id, "section")],
                  [t("partSlopes"), "v3/hendek", null, () => onRoad(r.id, "slopes")],
                  [t("roadEarthwork"), "v3/ist", r.net === null ? null : signed(r.net), () => onRoad(r.id, "volume")],
                ]))}
                {road.map(module)}
                {!terrain.roads.length && !road.length && none(t("explorerNoRoad"))}
              </>
            ), "road")}
            {branch("results", t("explorerEarth"), digs.length ? formatCount(digs.length) : null, (
              <>
                {digs.map((d, i) => leaf(d, "v3/kazal", null, () => onDig(i), false, menu("dig", i)))}
                {terrain.net !== null && leaf(t("explorerVolume"), "kubaj", signed(terrain.net), () => onTerrain(false), true)}
                {earth.map(module)}
                {terrain.net === null && !earth.length && !digs.length && none(t("explorerNoResult"))}
              </>
            ), "dig")}
            {branch("network", t("utility"), null, network.length ? network.map(module) : none(t("explorerNoResult")))}
            {branch("structures", t("groupStructures"), null, none(t("ribbonLater")))}
            {used("survey", "cadastre").map((m) => <button key={m.id} className="tr in1 single" onClick={m.run}><Icon name={m.icon ?? "proje"} /><span className="name">{m.title}</span></button>)}
            {branch("sections", t("explorerSections"), null, section ? leaf(t("terrainSection"), "v3/kesit", null, onSection, false, menu("section", 0)) : none(t("explorerNoSection")))}
            {branch("sheets", t("explorerSheets"), sheets.length ? formatCount(sheets.length) : null, sheets.length ? sheets.map((n, i) => leaf(n, "v3/pafta", null, () => onSheet(i), false, menu("sheet", i))) : none(t("explorerNoSheet")))}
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
    </aside>
  );
}

interface LayerProps {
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
  onLayers(): void;
  /** başlığın sağındaki iğne ve kapatma */
  children: ReactNode;
}
/** Katman paneli: görünürlük, kilit, geçerli katman. */
export function LayerPanel({ layers, visible, onVisible, layer, onLayer, onLock, onNewLayer, odd, onLayers, children }: LayerProps) {
  /** açık küçük kutu: süzgeç ya da yeni katman */
  const [box, setBox] = useState<"" | "find" | "new">("");
  const [text, setText] = useState("");
  const all = (on: boolean) => onVisible(layers.map((l) => on && !l.frozen && !l.gone)); // donuk katman topluca çözülmez
  const shown = useMemo(() => {
    const ok = nameFilter(box === "find" ? text : "");
    return layers.flatMap((l, i) => (l.gone || !ok(searchKey(l.name)) ? [] : [{ l, i }]));
  }, [layers, box, text]);
  const rows = useRows(shown.length, ROW);
  const wrong = useMemo(() => new Map(odd?.layers.map((o) => [o.name, faultText(o)]) ?? []), [odd]);
  const swap = (b: "find" | "new") => (setText(""), setBox(box === b ? "" : b));
  return (
    <aside className="layers" aria-label={t("layers")}>
      <h2 className="ph">
        <span className="name">{t("layers")} <output>{formatCount(layers.filter((l) => !l.gone).length)}</output></span>
          <button className="ib" aria-label={t("allOn")} title={t("allOn")} onClick={() => all(true)}><Icon name="eye" /></button>
          <button className="ib" aria-label={t("allOff")} title={t("allOff")} onClick={() => all(false)}><Icon name="eye-off" /></button>
          <button className="ib" aria-label={t("layersManage")} title={t("layersHint")} onClick={onLayers}><Icon name="katmanlar" /></button>
          <button className="ib" aria-label={t("layersFilter")} title={t("layersFilter")} aria-pressed={box === "find"} onClick={() => swap("find")}><Icon name="filter" /></button>
          <button className="ib" aria-label={t("layersNew")} title={t("layersNew")} aria-pressed={box === "new"} onClick={() => swap("new")}><Icon name="plus" /></button>
        {children}
      </h2>
      {box && (
        <form className="layerbox" onSubmit={(e) => {
          e.preventDefault();
          if (box !== "new" || !text.trim()) return;
          onNewLayer(text.trim());
          swap("new");
        }}>
          <input autoFocus aria-label={t(box === "find" ? "layersFilter" : "layersNewName")} placeholder={t(box === "find" ? "layersSearchHint" : "layersNewName")} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), swap(box))} />
        </form>
      )}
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
    </aside>
  );
}
