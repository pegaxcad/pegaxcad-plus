/** Katmanlar ekranı: göster, kilitle, renk, çizgi tipi, kalınlık; seçili katmanın özeti ve kot yazılarından kot atama. */
import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { formatCount, formatNumber, searchKey, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import { change, errorText, layerJob, layerLinetypes, layersOf, type Change, type EditState, type LayerLevels, type LayerSummary, type Message, type P2 } from "./api";
import { PlanView, type PlanNote, type PlanShape } from "./PlanView";
import { boxOf, Notice, Page, useActs } from "./Workspace";

/** DXF ve DWG'nin tanıdığı kalınlıklar, 1/100 mm (`pegax_edit::LINEWEIGHTS`); −3: programın varsayılanı. */
const WEIGHTS = [-3, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
/** Haritada kotu yazılan en çok alan. */
const NOTES = 400;
const weight = (w: number) => (w < 0 ? t("lwDefault") : `${formatNumber(w / 100, 2)} mm`);
const LINES: Record<string, MessageKey> = { CONTINUOUS: "ltContinuous", CENTER: "ltCenter", DASHED: "ltDashed", HIDDEN: "ltHidden", DASHDOT: "ltDashdot", DOT: "ltDot" };
const line = (n: string) => (LINES[n.toUpperCase()] ? t(LINES[n.toUpperCase()]) : n);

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

export function LayersView({ file, visible, onVisible, current, onCurrent, selected, run, revision, onClose, onMessage, onMenu }: {
  file: string;
  visible: readonly boolean[];
  onVisible(v: boolean[]): void;
  /** yeni nesnelerin katmanı */
  current: string;
  onCurrent(name: string): void;
  /** çizimde seçili nesneler */
  selected: number[];
  run(c: Change): Promise<EditState>;
  revision: number;
  onClose(): void;
  onMessage(m: Message | null): void;
  /** katman satırının sağ tık menüsü */
  onMenu(x: number, y: number, name: string): void;
}) {
  const [rows, setRows] = useState<EditState["layers"]>([]);
  const [linetypes, setLinetypes] = useState<string[]>([]);
  const [short, setShort] = useState<[string, string][]>([]);
  const [name, setName] = useState(current);
  const [query, setQuery] = useState("");
  const [filled, setFilled] = useState(false);
  const [own, setOwn] = useState<number[] | null>(null);
  const [fresh, setFresh] = useState<string | null>(null);
  const [summary, setSummary] = useState<LayerSummary | null>(null);
  const [levels, setLevels] = useState<LayerLevels | null>(null);
  const [prefix, setPrefix] = useState<string | null>(null);
  const [map, setMap] = useState(false);
  const [busy, act] = useActs(t("layers"), onMessage);

  useEffect(() => {
    let live = true;
    Promise.all([change({ cmd: "state" }), layerLinetypes(), layerJob<[string, string][]>({ do: "names" })]).then(([s, l, n]) => {
      if (live) (setRows(s.layers), setLinetypes(l), setShort(n));
    }, (e) => live && onMessage({ kind: "error", title: t("layers"), text: errorText(e) }));
    return () => void (live = false);
  }, [revision]);
  useEffect(() => {
    let live = true;
    layerJob<LayerSummary>({ do: "summary", layer: name }).then((r) => live && setSummary(r), () => live && setSummary(null));
    layerJob<LayerLevels | null>({ do: "levels", layer: name, prefix }).then((r) => live && setLevels(r), () => live && setLevels(null));
    return () => void (live = false);
  }, [name, prefix, revision]);

  const pick = (n: string) => {
    setName(n);
    setPrefix(null);
    setMap(false);
  };
  const set = (n: string, style: { color?: number; lineweight?: number; linetype?: string; locked?: boolean }) =>
    act(async () => (await run({ cmd: "layer", name: n, ...style }), null));
  const words = useDeferredValue(query);
  const shown = useMemo(() => {
    const k = searchKey(words.trim());
    return rows.map((l, i) => ({ ...l, i })).filter((l) => (!k || searchKey(l.name).includes(k)) && (!filled || l.count > 0) && (!own || own.includes(l.i)));
  }, [rows, words, filled, own]);
  const at = rows.findIndex((l) => l.name === name);
  const one = rows[at];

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

  const add = () => {
    const n = fresh?.trim();
    setFresh(null);
    if (n) act(async () => {
      await run({ cmd: "layer", name: n });
      pick(n);
      return null;
    });
  };
  const kinds = summary && Object.entries(summary.kinds).sort((a, b) => b[1] - a[1]);
  const total = kinds?.reduce((n, k) => n + k[1], 0) ?? 0;
  const objects = !summary || !kinds ? "–" : summary.closed && summary.closed === total ? t("layersClosed", formatCount(total)) : formatCount(total);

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
                <input placeholder={t("layersSearch")} aria-label={t("layersSearch")} value={query} onChange={(e) => setQuery(e.target.value)} />
              </label>
              <button className="chip" aria-pressed={filled} onClick={() => setFilled(!filled)}>{t("layersHideEmpty")}</button>
              <button className="chip" aria-pressed={!!own} disabled={!selected.length && !own} title={selected.length ? undefined : t("layersNoSelection")}
                onClick={() => (own ? setOwn(null) : void layersOf(selected).then(setOwn, () => {}))}>{t("layersOfSelected")}</button>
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
            <div className="scroll">
              <table className="lt">
                <colgroup>{[7, 7, 7, 26, 13, 22, 18].map((w, i) => <col key={i} style={{ width: `${w}%` }} />)}</colgroup>
                <thead><tr><th>{t("layersShow")}</th><th>{t("layersLock")}</th><th>{t("layersColor")}</th><th>{t("layersName")}</th><th className="r">{t("layersObjects")}</th><th>{t("layersLine")}</th><th className="r">{t("layersWeight")}</th></tr></thead>
                <tbody>
                  {shown.map((l) => {
                    const on = visible[l.i] ?? l.visible;
                    return (
                      <tr key={l.name} className={on ? undefined : "off"} aria-selected={l.name === name} onClick={() => l.name !== name && pick(l.name)} onContextMenu={(e) => (e.preventDefault(), pick(l.name), onMenu(e.clientX, e.clientY, l.name))}>
                        <td><button className="ic" aria-label={`${t(on ? "layersHide" : "layersReveal")}: ${l.name}`} aria-pressed={on} onClick={() => onVisible(rows.map((r, i) => (i === l.i ? !on : (visible[i] ?? r.visible))))}>{on ? "●" : "○"}</button></td>
                        <td><button className={l.locked ? "ic locked" : "ic"} disabled={busy} aria-label={`${t(l.locked ? "layersUnlock" : "layersDoLock")}: ${l.name}`} aria-pressed={l.locked} onClick={() => set(l.name, { locked: !l.locked })}>{l.locked ? "■" : "○"}</button></td>
                        <td><Swatch color={l.color} name={l.name} onChange={(color) => set(l.name, { color })} /></td>
                        <td className="mono"><button className="pickname" title={l.name} onClick={() => pick(l.name)}>{l.name}</button></td>
                        <td className="mono r">{formatCount(l.count)}</td>
                        <td><select aria-label={`${t("layersLine")}: ${l.name}`} disabled={busy} value={l.linetype} onChange={(e) => set(l.name, { linetype: e.target.value })}>
                          {!linetypes.includes(l.linetype) && <option value={l.linetype}>{line(l.linetype)}</option>}
                          {linetypes.map((n) => <option key={n} value={n}>{line(n)}</option>)}
                        </select></td>
                        <td className="mono r"><select aria-label={`${t("layersWeight")}: ${l.name}`} disabled={busy} value={l.lineweight} onChange={(e) => set(l.name, { lineweight: Number(e.target.value) })}>
                          {!WEIGHTS.includes(l.lineweight) && <option value={l.lineweight}>{weight(l.lineweight)}</option>}
                          {WEIGHTS.map((w) => <option key={w} value={w}>{weight(w)}</option>)}
                        </select></td>
                      </tr>
                    );
                  })}
                </tbody>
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
            {!!summary?.closed && <><dt>{t("layersArea")}</dt><dd className="mono">{formatNumber(summary.area, 2)} m²</dd></>}
            {!!summary?.closed && <><dt>{t("layersLevel")}</dt><dd className={summary.flat ? "amber" : undefined}>{summary.flat === summary.closed ? t("layersFlat") : summary.flat ? t("layersSomeFlat", formatCount(summary.flat)) : t("layersLevelled")}</dd></>}
            <dt>{t("layersColor")}</dt><dd><i className="sw" style={{ background: css(one.color) }} />{colorName(one.color)}</dd>
            <dt>{t("layersLineWeight")}</dt><dd>{line(one.linetype)} · <span className="mono">{weight(one.lineweight)}</span></dd>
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
        {short.length > 0 && (
          <Notice kind="care" title={t("layersNcz")}>
            {short.slice(0, 8).map(([a, b]) => <span key={a} className="mono">{`${a} → ${b}`}<br /></span>)}
            {short.length > 8 && t("layersMore", formatCount(short.length - 8))}
          </Notice>
        )}
      </aside>
    </Page>
  );
}

/** Renk karesi; seçici kapanınca bir kez uygulanır ki sürükleme geri almayı doldurmasın. */
function Swatch({ color, name, onChange }: { color: number; name: string; onChange(c: number): void }) {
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
