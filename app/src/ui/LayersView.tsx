/** Katmanlar ekranı: bütün özellikler, süzgeç ve gruplar, toplu işler, katman durumları, standart; seçili katmanın özeti ve kot yazılarından kot atama. */
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { formatCount, formatNumber, searchKey, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import {
  errorText, layerJob, layerLinetypes, layersOf, type Change, type EditState, type LayerFilter, type LayerLevels, type LayerMark, type LayerRow, type LayerStyle, type LayerSummary, type Message, type Modules, type P2,
  type StandardReport,
} from "./api";
import { NameDialog } from "./Dialog";
import { Cell } from "./form";
import { FilterDialog, MergeDialog, RenameDialog, StandardBox } from "./LayerDialogs";
import { PlanView, type PlanNote, type PlanShape } from "./PlanView";
import { ALL, nameFilter, useRows } from "./rows";
import { boxOf, Notice, Page, useActs } from "./Workspace";
import { withUnit } from "./units";

/** DXF ve DWG'nin tanıdığı kalınlıklar, 1/100 mm (`pegax_edit::LINEWEIGHTS`); −3: programın varsayılanı. */
export const WEIGHTS = [-3, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
/** Haritada kotu yazılan en çok alan. */
const NOTES = 400;
/** Satırın yüksekliği, piksel (`.lt` ile birlikte değişir). */
const ROW = 45;
export const weight = (w: number) => (w === -1 ? t("propByLayer") : w === -2 ? t("propByBlock") : w < 0 ? t("lwDefault") : `${formatNumber(w / 100, 2)} mm`);
const LINES: Record<string, MessageKey> = { CONTINUOUS: "ltContinuous", CENTER: "ltCenter", DASHED: "ltDashed", HIDDEN: "ltHidden", DASHDOT: "ltDashdot", DOT: "ltDot", DIVIDE: "ltDivide", BORDER: "ltBorder", PHANTOM: "ltPhantom", SINIR: "ltBoundary", CIT: "ltFence", ISTINAT: "ltWall", AYIRICI: "ltLane", BYLAYER: "propByLayer", BYBLOCK: "propByBlock" };
/** Çizgi tipinin adı; sonundaki 2 yarım, X2 iki kat boydur. */
export const lineName = (n: string) => {
  const u = n.toUpperCase();
  if (LINES[u]) return t(LINES[u]);
  const [, base, size] = /^(.*?)(X2|2)$/.exec(u) ?? [];
  return base && LINES[base] ? `${t(LINES[base])} (${size === "2" ? "½" : "2×"})` : n;
};

/** Rengin adı: ton ve açıklık. */
export function colorName(argb: number): string {
  const [r, g, b] = [16, 8, 0].map((s) => ((argb >> s) & 255) / 255);
  const [max, min] = [Math.max(r, g, b), Math.min(r, g, b)];
  if (max < 0.12) return t("colorBlack");
  if (max - min < 0.12) return t(max > 0.85 ? "colorWhite" : "colorGray");
  const d = max - min;
  const hue = 60 * (max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4);
  if (hue >= 15 && hue < 45 && max < 0.8) return t("colorBrown");
  const names: [number, MessageKey][] = [[15, "colorRed"], [45, "colorOrange"], [70, "colorYellow"], [165, "colorGreen"], [205, "colorCyan"], [255, "colorBlue"], [290, "colorPurple"], [335, "colorMagenta"], [361, "colorRed"]];
  return t(names.find((n) => hue < n[0])![1]);
}

const middle = (r: P2[]): P2 => [r.reduce((s, p) => s + p[0], 0) / r.length, r.reduce((s, p) => s + p[1], 0) / r.length];

type Dialogs = "" | "filter" | "group" | "state" | "merge" | "rename";
export function LayersView({ all, file, seen, onVisible, current, onCurrent, selected, run, revision, modules, onModule, odd, start, onState, onStandard, onSelect, onClose, onMessage, onMenu }: {
  file: string;
  /** katman sırasıyla: açık ve donuk değil */
  seen: readonly boolean[];
  onVisible(v: boolean[]): void;
  /** yeni nesnelerin katmanı */
  current: string;
  onCurrent(name: string): void;
  /** çizimin katman tablosu, silinenlerle */
  all: LayerRow[];
  /** çizimde seçili nesneler */
  selected: number[];
  run(c: Change): Promise<EditState>;
  revision: number;
  modules: Modules;
  onModule<K extends keyof Modules>(k: K, v: Modules[K]): void;
  /** standart denetiminin sonucu */
  odd: StandardReport | null;
  /** açılışta görünen süzgeç */
  start: string;
  /** katman durumu: `save` adıyla kaydeder, `apply` uygular */
  onState(what: "save" | "apply", name: string): void;
  /** standarda uydurur; `only`: yalnız bu katmanlar */
  onStandard(only?: string[]): Promise<Message | null>;
  /** nesneleri çizimde seçer */
  onSelect(ids: number[]): void;
  onClose(): void;
  onMessage(m: Message | null): void;
  /** katman satırının sağ tık menüsü */
  onMenu(x: number, y: number, name: string): void;
}) {
  const [linetypes, setLinetypes] = useState<string[]>([]);
  const [short, setShort] = useState<[string, string][]>([]);
  const [foreign, setForeign] = useState<[string, string][]>([]);
  const [name, setName] = useState(current);
  /** tabloda seçili satırlar; ayrıntısı gösterilen `name`'dir */
  const [picked, setPicked] = useState<readonly string[]>([current]);
  const [query, setQuery] = useState("");
  const [filled, setFilled] = useState(false);
  const [own, setOwn] = useState<number[] | null>(null);
  /** `f:` süzgeç, `g:` grup, `s:` durum */
  const [view, setView] = useState(start);
  const [dialog, setDialog] = useState<Dialogs>("");
  const [fresh, setFresh] = useState<string | null>(null);
  const [summary, setSummary] = useState<LayerSummary | null>(null);
  const [levels, setLevels] = useState<LayerLevels | null>(null);
  const [prefix, setPrefix] = useState<string | null>(null);
  const [map, setMap] = useState(false);
  const [busy, act] = useActs(t("layers"), onMessage);
  const anchor = useRef(current);
  const { layerFilters: filters = [], layerGroups: groups = [], layerStates: setups = [] } = modules;

  useEffect(() => {
    let live = true;
    const fail = (e: unknown) => live && onMessage({ kind: "error", title: t("layers"), text: errorText(e) });
    layerLinetypes().then((l) => live && setLinetypes(l), fail);
    // liste adları beklemesin
    Promise.all([layerJob<[string, string][]>({ do: "names" }), layerJob<[string, string][]>({ do: "names", dwg: true })]).then(([n, d]) => live && (setShort(n), setForeign(d)), fail);
    return () => void (live = false);
  }, [revision]);
  useEffect(() => {
    let live = true;
    layerJob<LayerSummary>({ do: "summary", layer: name }).then((r) => live && setSummary(r), () => live && setSummary(null));
    layerJob<LayerLevels | null>({ do: "levels", layer: name, prefix }).then((r) => live && setLevels(r), () => live && setLevels(null));
    return () => void (live = false);
  }, [name, prefix, revision]);

  const rows = useMemo(() => all.map((l, i) => ({ ...l, i, key: searchKey(l.name) })).filter((l) => !l.gone), [all]);
  const wrong = useMemo(() => new Map(odd?.layers.map((o) => [o.name, o]) ?? []), [odd]);
  const pick = (n: string) => {
    setName(n);
    setPrefix(null);
    setMap(false);
  };
  const press = (n: string, ctrl: boolean, shift: boolean) => {
    if (shift) {
      const [a, b] = [shown.findIndex((l) => l.name === anchor.current), shown.findIndex((l) => l.name === n)];
      if (a >= 0) return setPicked(shown.slice(Math.min(a, b), Math.max(a, b) + 1).map((l) => l.name)), pick(n);
    }
    anchor.current = n;
    if (ctrl) {
      const next = picked.includes(n) ? picked.filter((p) => p !== n) : [...picked, n];
      if (!next.length) return;
      setPicked(next);
      return pick(next.includes(n) ? n : next.at(-1)!);
    }
    setPicked([n]);
    if (n !== name) pick(n);
  };
  /** Satırın özelliği; satır seçimin içindeyse bütün seçilenlerinki, tek adımda. */
  const targets = (n: string) => (picked.length > 1 && picked.includes(n) ? picked : [n]);
  const set = (n: string, style: LayerStyle) =>
    act(async () => (await run(targets(n).length > 1 ? { cmd: "layers", list: targets(n).map((x) => [x, style]) } : { cmd: "layer", name: n, ...style }), null));
  const shown = useMemo(() => {
    const [kind, title] = [view.slice(0, 2), view.slice(2)];
    const filter: LayerFilter | undefined = kind === "f:" ? filters.find((f) => f.name === title) : kind === "s:" ? { name: "", text: "", states: [title as LayerMark], linetype: "", color: "" } : undefined;
    const group = kind === "g:" ? new Set(groups.find((g) => g.name === title)?.layers) : null;
    const [found, named] = [nameFilter(query), nameFilter(filter?.text ?? "")];
    const is = (l: (typeof rows)[number], s: LayerMark): boolean => {
      switch (s) {
        case "used": return l.count > 0;
        case "empty": return !l.count;
        case "hidden": return !l.frozen && !seen[l.i];
        case "frozen": return l.frozen;
        case "locked": return l.locked;
        case "noPlot": return !l.plot;
        case "current": return l.name === current;
        case "odd": return wrong.has(l.name);
      }
    };
    return rows.filter((l) => found(l.key) && (!filled || l.count > 0) && (!own || own.includes(l.i)) && (!group || group.has(l.name))
      && (!filter || (named(l.key) && filter.states.every((s) => is(l, s)) && (!filter.linetype || filter.linetype.toUpperCase() === l.linetype.toUpperCase()) && (!filter.color || filter.color.toLowerCase() === css(l.color).toLowerCase()))));
  }, [rows, query, filled, own, view, filters, groups, seen, current, wrong]);
  const page = useRows(shown.length, ROW, query);
  const one = rows.find((l) => l.name === name);

  const plan = useMemo(() => {
    if (!map || !levels) return null;
    const shapes: PlanShape[] = [
      ...levels.missing.map((s) => ({ points: s.ring, closed: true, color: "muted", dash: [4, 3] })),
      ...levels.items.map((s) => ({ points: s.ring, closed: true, color: "select", fill: "select", fade: 0.12 })),
      ...levels.conflicts.map((s) => ({ points: s.ring, closed: true, color: "bad", fill: "bad", fade: 0.2, width: 2 })),
    ];
    const notes: PlanNote[] = [
      ...levels.items.slice(0, NOTES).map((s) => ({ at: middle(s.ring), text: formatNumber(s.z, 2), mono: true, color: "select-light" })),
      ...levels.conflicts.slice(0, NOTES).map((s) => ({ at: middle(s.ring), text: t("layersConflict"), color: "bad" })),
    ];
    return { shapes, notes, view: boxOf(shapes.map((s) => s.points as P2[])) };
  }, [map, levels]);

  const only = (n: string) => (setPicked([n]), pick(n));
  const add = () => {
    const n = fresh?.trim();
    setFresh(null);
    if (n) act(async () => {
      await run({ cmd: "layer", name: n });
      only(n);
      return null;
    });
  };
  const turn = (l: (typeof rows)[number]) => {
    const [on, of] = [!seen[l.i], new Set(targets(l.name))];
    onVisible(all.map((r, i) => (of.has(r.name) ? on : !!seen[i])));
  };
  const kinds = summary && Object.entries(summary.kinds).sort((a, b) => b[1] - a[1]);
  const total = kinds?.reduce((n, k) => n + k[1], 0) ?? 0;
  const objects = !summary || !kinds ? "–" : summary.closed && summary.closed === total ? t("layersClosed", formatCount(total)) : formatCount(total);
  const toggle = (l: (typeof rows)[number], on: boolean, label: [MessageKey, MessageKey], sign: [string, string], change: () => void, kind = "") => (
    <td className="s"><button className={on && kind ? `ic ${kind}` : "ic"} disabled={busy} aria-label={`${t(label[on ? 0 : 1])}: ${l.name}`} aria-pressed={on} onClick={(e) => (e.stopPropagation(), change())}>{sign[on ? 0 : 1]}</button></td>
  );
  const COLUMNS: [number, ReactNode, string?][] = [
    [64, t("layersShow"), "s"], [68, t("layersFreeze"), "s"], [48, t("layersLock"), "s"], [64, t("layersPlot"), "s"], [56, t("layersColor"), "s"], [210, t("layersName")], [84, t("layersObjects"), "r"], [150, t("layersLine")], [100, t("layersWeight"), "r"], [106, t("layersClear"), "r"], [160, t("layersNote")],
  ];
  const shared = (list: readonly [string, string][], title: string) => list.length > 0 && (
    <Notice kind="care" title={title}>
      {list.slice(0, 8).map(([a, b]) => <span key={a} className="mono">{`${a} → ${b}`}<br /></span>)}
      {list.length > 8 && t("layersMore", formatCount(list.length - 8))}
    </Notice>
  );

  return (
    <Page className="layerspage" name={t("layers")} crumb={`${file} · ${t("layersCount", formatCount(rows.length))}`} back={t("spaceBack")} onClose={onClose}>
      <div className="main">
        {plan ? (
          <>
            <div className="bar">
              <h2>{t("layersMatches", name)}</h2>
              <p className="legend"><i className="ok" />{t("layersMatched")} {formatCount(levels!.items.length)}<i className="none" />{t("layersNoText")} {formatCount(levels!.missing.length)}<i className="bad" />{t("layersConflict")} {formatCount(levels!.conflicts.length)}</p>
              <button className="end" onClick={() => setMap(false)}>{t("layersTable")}</button>
            </div>
            <PlanView label={t("layersMatches", name)} view={plan.view} shapes={plan.shapes} notes={plan.notes} />
          </>
        ) : (
          <>
            <div className="bar">
              <label className="find">
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
                <input placeholder={t("layersSearch")} aria-label={t("layersSearch")} title={t("layersSearchHint")} value={query} onChange={(e) => setQuery(e.target.value)} />
              </label>
              <button className="chip" aria-pressed={filled} onClick={() => setFilled(!filled)}>{t("layersHideEmpty")}</button>
              <button className="chip" aria-pressed={!!own} disabled={!selected.length && !own} title={selected.length ? undefined : t("layersNoSelection")}
                onClick={() => (own ? setOwn(null) : void layersOf(selected).then(setOwn, () => {}))}>{t("layersOfSelected")}</button>
              <select className="chip" aria-label={t("layersFilter")} value={view} onChange={(e) => (e.target.value === "+" ? setDialog("filter") : setView(e.target.value))}>
                <option value="">{t("layersAll")}</option>
                <optgroup label={t("layersFilters")}>
                  {(["used", "hidden", "frozen", "locked", "noPlot"] as const).map((s) => <option key={s} value={`s:${s}`}>{t(`layerIs_${s}`)}</option>)}
                  {odd && <option value="s:odd">{t("layerIs_odd")}</option>}
                  {filters.map((f) => <option key={f.name} value={`f:${f.name}`}>{f.name}</option>)}
                </optgroup>
                {groups.length > 0 && <optgroup label={t("layersGroups")}>{groups.map((g) => <option key={g.name} value={`g:${g.name}`}>{`${g.name} (${formatCount(g.layers.length)})`}</option>)}</optgroup>}
                <option value="+">{t("layersNewFilter")}</option>
              </select>
              {/^[fg]:/.test(view) && <button className="chip" onClick={() => {
                const n = view.slice(2);
                if (view[0] === "f") onModule("layerFilters", filters.filter((f) => f.name !== n));
                else onModule("layerGroups", groups.filter((g) => g.name !== n));
                setView("");
              }}>{t("layersForget", view.slice(2))}</button>}
              {fresh === null ? <button className="primary end" disabled={busy} onClick={() => setFresh("")}>+ {t("layersNew")}</button> : (
                <form className="end" onSubmit={(e) => (e.preventDefault(), add())}>
                  <input autoFocus aria-label={t("layersNewName")} placeholder={t("layersNewName")} value={fresh} onChange={(e) => setFresh(e.target.value)} onKeyDown={(e) => {
                    if (e.key !== "Escape") return;
                    e.stopPropagation();
                    setFresh(null);
                  }} />
                  <button className="primary" disabled={!fresh.trim()}>{t("layersAdd")}</button>
                </form>
              )}
            </div>
            <div className="bar small" role="toolbar" aria-label={t("layersBulk")}>
              <span className="key">{t("layersPicked", formatCount(picked.length))}</span>
              <button disabled={busy} onClick={() => setPicked(shown.map((l) => l.name))}>{t("layersPickAll")}</button>
              <button disabled={busy || rows.length < 2} onClick={() => setDialog("merge")}>{t("layersMerge")}</button>
              <button disabled={busy} onClick={() => setDialog("rename")}>{t("layersRename")}</button>
              <button disabled={busy} onClick={() => setDialog("group")}>{t("layersGroup")}</button>
              <button disabled={busy} onClick={() => act(async () => {
                const s = await run({ cmd: "deleteLayers", names: [...picked] });
                const kept = s.report?.kept ?? 0;
                if (kept < picked.length) only(all.find((l) => l.name === current)?.name ?? "0");
                return kept ? { kind: "error", title: t("layersDelete"), text: t("layersKept", formatCount(kept)) } : null;
              })}>{t("layersDelete")}</button>
            </div>
            <div className="scroll" ref={page.ref}>
              <table className="lt" data-count={shown.length}>
                <colgroup>{COLUMNS.map((c, i) => <col key={i} style={{ width: c[0] }} />)}</colgroup>
                <thead><tr>{COLUMNS.map((c, i) => <th key={i} className={c[2]}>{c[1]}</th>)}</tr></thead>
                {page.before > 0 && <tbody aria-hidden="true"><tr className="gap" style={{ height: page.before }} /></tbody>}
                <tbody>
                  {shown.slice(page.first, page.last).map((l) => {
                    const on = !!seen[l.i];
                    const fault = wrong.get(l.name);
                    return (
                      <tr key={l.i} className={on ? undefined : "off"} aria-selected={picked.includes(l.name)} onClick={(e) => (e.target as HTMLElement).closest("select, input, .ic") || press(l.name, e.ctrlKey || e.metaKey, e.shiftKey)}
                        onContextMenu={(e) => (e.preventDefault(), only(l.name), onMenu(e.clientX, e.clientY, l.name))}>
                        {toggle(l, on, ["layersHide", "layersReveal"], ["●", "○"], () => turn(l))}
                        {toggle(l, l.frozen, ["layersThaw", "layersDoFreeze"], ["❄", "○"], () => set(l.name, { frozen: !l.frozen }), "frozen")}
                        {toggle(l, l.locked, ["layersUnlock", "layersDoLock"], ["■", "○"], () => set(l.name, { locked: !l.locked }), "locked")}
                        {toggle(l, l.plot, ["layersNoPlot", "layersDoPlot"], ["●", "○"], () => set(l.name, { plot: !l.plot }))}
                        <td className="s"><Swatch color={l.color} name={l.name} onChange={(color) => set(l.name, { color })} /></td>
                        <td className="mono"><button className="pickname" title={fault ? faultText(fault) : l.name}>{l.name}</button>{fault && <span className="odd" role="img" aria-label={faultText(fault)} title={faultText(fault)}>!</span>}</td>
                        <td className="mono r">{formatCount(l.count)}</td>
                        <td><List full={shown.length <= ALL} label={`${t("layersLine")}: ${l.name}`} disabled={busy} value={l.linetype} list={linetypes} text={lineName} onChange={(v) => set(l.name, { linetype: v })} /></td>
                        <td className="mono r"><List full={shown.length <= ALL} label={`${t("layersWeight")}: ${l.name}`} disabled={busy} value={String(l.lineweight)} list={WEIGHTS.map(String)} text={(v) => weight(Number(v))} onChange={(v) => set(l.name, { lineweight: Number(v) })} /></td>
                        <td className="mono r"><Cell label={`${t("layersClear")}: ${l.name}`} value={String(l.transparency)} suffix="%" disabled={busy} ok={(v) => /^\d+$/.test(v) && Number(v) <= 90} onChange={(v) => set(l.name, { transparency: Number(v) })} /></td>
                        <td><Cell label={`${t("layersNote")}: ${l.name}`} value={l.description ?? ""} disabled={busy} onChange={(description) => set(l.name, { description })} /></td>
                      </tr>
                    );
                  })}
                </tbody>
                {page.after > 0 && <tbody aria-hidden="true"><tr className="gap" style={{ height: page.after }} /></tbody>}
              </table>
              {!shown.length && <p className="none">{t("layersNone")}</p>}
            </div>
            <p className="key">{t("layersKey")}</p>
          </>
        )}
      </div>
      <aside aria-label={t("layersProperties")}>
        <div>
          <small>{t("layersSelected")}</small>
          <h2 className="mono">{name}</h2>
          {current === name ? <p className="key">{t("layersCurrent")}</p> : <button className="link" onClick={() => onCurrent(name)}>{t("layersMakeCurrent")}</button>}
        </div>
        {one && (
          <dl className="facts">
            <dt>{t("layersObjects")}</dt><dd title={kinds?.map((k) => `${t(`kind_${k[0]}` as MessageKey)}: ${formatCount(k[1])}`).join("\n")}>{objects}</dd>
            {!!summary?.closed && <><dt>{t("layersArea")}</dt><dd className="mono">{withUnit("area", summary.area, 2)}</dd></>}
            {!!summary?.closed && <><dt>{t("layersLevel")}</dt><dd className={summary.flat ? "amber" : undefined}>{summary.flat === summary.closed ? t("layersFlat") : summary.flat ? t("layersSomeFlat", formatCount(summary.flat)) : t("layersLevelled")}</dd></>}
            <dt>{t("layersColor")}</dt><dd><i className="sw" style={{ background: css(one.color) }} />{colorName(one.color)}</dd>
            <dt>{t("layersLineWeight")}</dt><dd>{lineName(one.linetype)} · <span className="mono">{weight(one.lineweight)}</span></dd>
          </dl>
        )}
        {levels && !!(levels.items.length || levels.conflicts.length) && (
          <section className="offer">
            <h3><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true"><path d="M13 2L4 14h7l-1 8 9-12h-7z" /></svg>{t("layersOffer")}</h3>
            <p>{t("layersOfferText", `${levels.prefix}:`)}</p>
            {levels.prefixes.length > 1 && (
              <label>{t("layersPrefix")}
                <select value={levels.prefix} onChange={(e) => setPrefix(e.target.value)}>{levels.prefixes.map(([p, n]) => <option key={p} value={p}>{`${p} (${formatCount(n)})`}</option>)}</select>
              </label>
            )}
            <p className="muted">
              {t("layersFound", levels.layers.join(", "), formatCount(levels.texts), levels.prefix)} {t("layersMatch", formatCount(levels.items.length), formatCount(levels.total))}
              {levels.repeated > 0 && ` ${t("layersRepeated")}`}
              {levels.conflicts.length > 0 && <b> {t("layersConflicts", formatCount(levels.conflicts.length))}</b>}
            </p>
            <div className="two">
              <button onClick={() => setMap(!map)}>{t(map ? "layersTable" : "layersShowMatches")}</button>
              <button className="primary" disabled={busy || !levels.items.length} onClick={() => act(async () => {
                const n = await layerJob<number>({ do: "setLevels", layer: name, prefix: levels.prefix });
                await run({ cmd: "state" });
                return { kind: "done", title: name, text: n ? t("layersAssigned", formatCount(n)) : t("layersSame") };
              })}>{t("layersAssign")}</button>
            </div>
          </section>
        )}
        {shared(short, t("layersNcz"))}
        {shared(foreign, t("layersDwg"))}
        <section className="setups" aria-label={t("layerStates")}>
          <h3>{t("layerStates")}</h3>
          <p className="muted">{t("layerStatesHint")}</p>
          <ul>{setups.map((s) => <li key={s.name}><button className="link" title={t("layerStateApply")} onClick={() => onState("apply", s.name)}>{s.name}</button><button className="link shut" aria-label={t("layersForget", s.name)} title={t("layersForget", s.name)} onClick={() => onModule("layerStates", setups.filter((o) => o !== s))}>×</button></li>)}</ul>
          <button onClick={() => setDialog("state")}>{t("layerStateSave")}</button>
        </section>
        <StandardBox standard={modules.standard} report={odd} busy={busy} act={act} onChange={(s) => onModule("standard", s)} onFix={onStandard} onShow={() => setView("s:odd")} onSelect={onSelect}
          onLayers={(list) => run({ cmd: "layers", list })} names={rows} linetypes={linetypes} />
      </aside>
      {dialog === "filter" && <FilterDialog linetypes={linetypes} standard={!!odd} start={query} onClose={() => setDialog("")} onSave={(f) => (onModule("layerFilters", [...filters.filter((o) => o.name !== f.name), f]), setView(`f:${f.name}`))} />}
      {dialog === "group" && <NameDialog title={t("layersGroup").replace(/…$/, "")} onClose={() => setDialog("")} onSave={(n) => (onModule("layerGroups", [...groups.filter((g) => g.name !== n), { name: n, layers: [...picked] }]), setView(`g:${n}`))} />}
      {dialog === "state" && <NameDialog title={t("layerStateSave").replace(/…$/, "")} onClose={() => setDialog("")} onSave={(n) => onState("save", n)} />}
      {dialog === "merge" && <MergeDialog names={picked} layers={rows} onClose={() => setDialog("")} onMerge={(to) => act(async () => {
        const s = await run({ cmd: "mergeLayers", names: [...picked], to });
        if (picked.includes(current)) onCurrent(to);
        only(to);
        const { kept = 0, skipped = 0 } = s.report ?? {};
        return kept || skipped ? { kind: "error", title: t("layersMerge").replace(/…$/, ""), text: [skipped && t("editSkipped", formatCount(skipped)), kept && t("layersKept", formatCount(kept))].filter(Boolean).join(" ") } : null;
      })} />}
      {dialog === "rename" && <RenameDialog names={(picked.length > 1 ? rows.filter((l) => picked.includes(l.name)) : rows).map((l) => l.name)} start={picked.length > 1 ? "" : name} onClose={() => setDialog("")} onRename={(list) => act(async () => {
        await run({ cmd: "renameLayers", list });
        const to = new Map(list);
        if (to.has(current)) onCurrent(to.get(current)!);
        setPicked(picked.map((n) => to.get(n) ?? n));
        pick(to.get(name) ?? name);
        return null;
      })} />}
    </Page>
  );
}

/** Standarttan ayrılığın açıklaması. */
export const faultText = (o: StandardReport["layers"][number]) =>
  o.unknown ? (o.to ? t("stdRename", o.to) : t("stdUnknown")) : t("stdProps", o.props.map((p) => t(p === "color" ? "layersColor" : p === "linetype" ? "layersLine" : "layersWeight")).join(", "));

/** `full` değilse (uzun tablo) seçenekler ancak liste açılacakken yazılır. */
function List({ label, value, list, text, full, disabled, onChange }: { label: string; value: string; list: readonly string[]; text(v: string): string; full: boolean; disabled: boolean; onChange(v: string): void }) {
  const [near, setNear] = useState(false);
  const all = full || near;
  const come = () => setNear(true);
  return (
    <select aria-label={label} disabled={disabled} value={value} onPointerEnter={come} onFocus={come} onChange={(e) => onChange(e.target.value)}>
      {!(all && list.includes(value)) && <option value={value}>{text(value)}</option>}
      {all && list.map((v) => <option key={v} value={v}>{text(v)}</option>)}
    </select>
  );
}

/** Renk karesi; seçici kapanınca bir kez uygulanır ki sürükleme geri almayı doldurmasın. */
export function Swatch({ color, name, onChange }: { color: number; name: string; onChange(c: number): void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const done = () => {
    if (draft && draft !== css(color)) onChange(parseInt(draft.slice(1), 16));
    setDraft(null);
  };
  useEffect(() => {
    if (draft === null) return;
    const timer = setTimeout(done, 400);
    return () => clearTimeout(timer);
  }, [draft]);
  return <input type="color" className="sw" aria-label={t("editLayerColor", name)} value={draft ?? css(color)} onChange={(e) => setDraft(e.target.value)} />;
}
