/** Katmanlar ekranının pencereleri: süzgeç, birleştirme, toplu ad, standart paketi; kapatılan katmanın hesaptaki yeri. */
import { useEffect, useMemo, useState } from "react";
import { formatCount, searchKey, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import { confirmRemove, fileName, LAYER_STATES, layerJob, pickStandard, pickStandardPath, standardFolder, standardJob, type EditState, type LayerFilter, type LayerRow, type LayerRule, type LayerStyle, type Message, type Standard, type StandardReport, type TemplateGroup } from "./api";
import { KINDS } from "./CommandDialogs";
import { Dialog } from "./Dialog";
import { faultText, lineName, weight, WEIGHTS } from "./LayersView";
import { nameFilter, useRows } from "./rows";

export function FilterDialog({ linetypes, standard, start, onSave, onClose }: { linetypes: readonly string[]; standard: boolean; start: string; onSave(f: LayerFilter): void; onClose(): void }) {
  const [f, setF] = useState<LayerFilter>({ name: start, text: start, states: [], linetype: "", color: "" });
  const set = (c: Partial<LayerFilter>) => setF({ ...f, ...c });
  return (
    <Dialog title={t("layersNewFilter").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        if (!f.name.trim()) return;
        onSave({ ...f, name: f.name.trim() });
        onClose();
      }}>
        <label className="field">{t("dialogName")}<input autoFocus value={f.name} onChange={(e) => set({ name: e.target.value })} /></label>
        <label className="field">{t("layersPattern")}<input value={f.text} placeholder="YOL_*, KESIT_*" onChange={(e) => set({ text: e.target.value })} /></label>
        <fieldset><legend>{t("layersStateIs")}</legend>
          {LAYER_STATES.filter((s) => standard || s !== "odd").map((s) => <label key={s} className="check"><input type="checkbox" checked={f.states.includes(s)} onChange={(e) => set({ states: e.target.checked ? [...f.states, s] : f.states.filter((o) => o !== s) })} />{t(`layerIs_${s}`)}</label>)}
        </fieldset>
        <label className="field">{t("layersLine")}<select value={f.linetype} onChange={(e) => set({ linetype: e.target.value })}><option value="">{t("layersAny")}</option>{linetypes.map((n) => <option key={n} value={n}>{lineName(n)}</option>)}</select></label>
        <label className="check"><input type="checkbox" checked={!!f.color} onChange={(e) => set({ color: e.target.checked ? "#ff0000" : "" })} />{t("layersColor")}{f.color && <input type="color" aria-label={t("layersColor")} value={f.color} onChange={(e) => set({ color: e.target.value })} />}</label>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!f.name.trim()}>{t("dialogSave")}</button></div>
      </form>
    </Dialog>
  );
}

export function MergeDialog({ names, layers, onMerge, onClose }: { names: readonly string[]; layers: readonly { name: string }[]; onMerge(to: string): void; onClose(): void }) {
  const others = useMemo(() => layers.filter((l) => !names.includes(l.name)), [names, layers]);
  const [to, setTo] = useState(others[0]?.name ?? "");
  const title = names.length > 1 ? t("layersCount", formatCount(names.length)) : names[0];
  return (
    <Dialog title={t("layerMergeTitle", title)} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        onClose();
        if (to) onMerge(to);
      }}>
        <p className="hint">{t("layerMergeText", title)}</p>
        <label className="field">{t("layerMergeTo")}<select value={to} onChange={(e) => setTo(e.target.value)}>{others.map((l) => <option key={l.name}>{l.name}</option>)}</select></label>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!to}>{t("editJoin")}</button></div>
      </form>
    </Dialog>
  );
}

/** `YOL_*` → `KGM_*`: her `*` kendi yerine geçer. Yıldızsız yazı adın içinde aranıp değiştirilir. */
export function renamed(name: string, from: string, to: string): string {
  if (!from) return name;
  if (!from.includes("*")) return name.replaceAll(from, to);
  const m = new RegExp(`^${from.split("*").map((p) => p.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join("(.*)")}$`, "iu").exec(name);
  if (!m) return name;
  let k = 0;
  return to.replace(/\*/g, () => m[++k] ?? "");
}
export function RenameDialog({ names, start, onRename, onClose }: { names: readonly string[]; start: string; onRename(list: [string, string][]): void; onClose(): void }) {
  const [from, setFrom] = useState(start);
  const [to, setTo] = useState(start);
  const list = useMemo(() => names.filter((n) => n !== "0").map((n): [string, string] => [n, renamed(n, from, to).trim()]).filter(([a, b]) => b && a !== b), [names, from, to]);
  return (
    <Dialog title={t("layersRename").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        if (!list.length) return;
        onClose();
        onRename(list);
      }}>
        <p className="hint">{t("layersRenameHint")}</p>
        <label className="field">{t("layersFrom")}<input autoFocus value={from} placeholder="YOL_*" onChange={(e) => setFrom(e.target.value)} /></label>
        <label className="field">{t("layersTo")}<input value={to} placeholder="KGM_*" onChange={(e) => setTo(e.target.value)} /></label>
        <p className="hint" role="status">{t("layersRenamed", formatCount(list.length))}</p>
        <div className="scroll mono preview">{list.slice(0, 50).map(([a, b]) => <div key={a}>{`${a} → ${b}`}</div>)}</div>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!list.length}>{t("editApply")}</button></div>
      </form>
    </Dialog>
  );
}

/** Hesapta kullanılan katman kapatıldı. */
export function HiddenDialog({ names, onDone }: { names: readonly string[]; onDone(drop: boolean, always: boolean): void }) {
  const [always, setAlways] = useState(false);
  return (
    <Dialog title={t("hiddenTitle")} onClose={() => onDone(false, false)}>
      <form onSubmit={(e) => (e.preventDefault(), onDone(false, always))}>
        <p>{t("hiddenText", names.slice(0, 5).join(", ") + (names.length > 5 ? "…" : ""))}</p>
        <p className="hint">{t("hiddenHint")}</p>
        <label className="check"><input type="checkbox" checked={always} onChange={(e) => setAlways(e.target.checked)} />{t("hiddenAlways")}</label>
        <div className="acts"><button type="button" onClick={() => onDone(true, always)}>{t("hiddenDrop")}</button><button className="primary">{t("hiddenKeep")}</button></div>
      </form>
    </Dialog>
  );
}

/** Hazır paketlerin adı ve açıklaması çevrilir; projede dosyadaki adıyla durur. */
export const READY: Record<string, MessageKey> = { "KGM (yol)": "stdKgm", "TKGM (kadastro)": "stdTkgm", "İller Bankası (altyapı)": "stdIller" };
export const READY_NOTE = "Düzenlenebilir başlangıç; kurumun resmî katman listesi değildir.";
const packName = (s: Standard) => (READY[s.name] ? t(READY[s.name]) : s.name);
interface Package { group: "ready" | TemplateGroup; standard: Standard }
type Act = (f: () => Promise<Message | null>) => void;
/** Standardın seçimi, denetimin sonucu ve paketler. */
export function StandardBox({ standard, report, busy, act, onChange, onFix, onShow, onSelect, onLayers, names, linetypes }: {
  standard: Standard | undefined;
  report: StandardReport | null;
  busy: boolean;
  act: Act;
  onChange(s: Standard | undefined): void;
  onFix(only?: string[]): Promise<Message | null>;
  onShow(): void;
  onSelect(ids: number[]): void;
  onLayers(list: [string, LayerStyle][]): Promise<EditState>;
  names: readonly LayerRow[];
  linetypes: readonly string[];
}) {
  const [list, setList] = useState<Package[]>([]);
  const [edited, setEdited] = useState<Package | null>(null);
  const load = async () => setList(await standardJob<Package[]>({ do: "list", folder: await standardFolder() }));
  useEffect(() => void load().catch(() => {}), []);
  const same = (s: Standard) => JSON.stringify(s) === JSON.stringify(standard);
  const at = standard ? list.findIndex((p) => same(p.standard)) : -1;
  const from = list[at];
  const missing = standard?.layers.filter((r) => !r.name.includes("*") && !names.some((l) => l.name.toUpperCase() === r.name.toUpperCase())) ?? [];
  const bad = report ? report.layers.length + report.own + report.kind : 0;
  return (
    <section className="standard" aria-label={t("standard")}>
      <h3>{t("standard")}</h3>
      <select aria-label={t("stdPackage")} value={standard ? (at < 0 ? "own" : String(at)) : ""} onChange={(e) => e.target.value !== "own" && onChange(e.target.value === "" ? undefined : list[Number(e.target.value)].standard)}>
        <option value="">{t("stdNone")}</option>
        {standard && at < 0 && <option value="own">{t("stdOwn", packName(standard))}</option>}
        {(["ready", "company", "client"] as const).map((g) => list.some((p) => p.group === g) && <optgroup key={g} label={t(`stdGroup_${g}`)}>{list.map((p, i) => p.group === g && <option key={i} value={i}>{packName(p.standard)}</option>)}</optgroup>)}
      </select>
      {standard?.description && <p className="muted">{standard.description === READY_NOTE ? t("stdReadyNote") : standard.description}</p>}
      {report && (
        <div role="status" data-odd={bad}>
          <p className={bad ? "bad" : "good"}>{bad ? t("stdOdd", formatCount(report.layers.length), formatCount(report.own + report.kind)) : t("stdFine")}</p>
          <ul>{report.layers.slice(0, 5).map((o) => <li key={o.name}><span className="mono">{o.name}</span><small>{faultText(o)}</small></li>)}</ul>
          {report.own > 0 && <p className="muted">{t("stdObjectsOwn", formatCount(report.own))}</p>}
          {report.kind > 0 && <p className="muted">{t("stdObjectsKind", formatCount(report.kind))}</p>}
          <div className="two">
            {report.layers.length > 0 && <button onClick={onShow}>{t("stdShow")}</button>}
            {report.ids.length > 0 && <button onClick={() => onSelect(report.ids)}>{t("stdSelect")}</button>}
            {bad > 0 && <button className="primary" disabled={busy} onClick={() => act(() => onFix())}>{t("stdFix")}</button>}
          </div>
        </div>
      )}
      <div className="two">
        {missing.length > 0 && <button disabled={busy} onClick={() => act(async () => (await onLayers(missing.map((r) => [r.name, { color: r.color, linetype: r.linetype, lineweight: r.lineweight, description: r.description }])), null))}>{t("stdAdd", formatCount(missing.length))}</button>}
        <button disabled={busy} onClick={() => act(async () => (setEdited({ group: "company", standard: await layerJob<Standard>({ do: "extract", name: "" }) }), null))}>{t("stdExtract")}</button>
        {standard && <button onClick={() => setEdited(from && from.group !== "ready" ? from : { group: "company", standard })}>{t("stdEdit")}</button>}
        <button disabled={busy} onClick={() => act(async () => {
          const path = await pickStandard();
          if (path) onChange(await standardJob<Standard>({ do: "read", path }));
          return null;
        })}>{t("stdRead")}</button>
        {standard && <button disabled={busy} onClick={() => act(async () => {
          const path = await pickStandardPath(standard.name);
          if (!path) return null;
          await standardJob({ do: "write", path, standard });
          return { kind: "done", title: t("saved", fileName(path)), text: "" };
        })}>{t("stdWrite")}</button>}
        {from && from.group !== "ready" && <button disabled={busy} onClick={() => act(async () => {
          if (!(await confirmRemove(t("stdRemoveText", from.standard.name)))) return null;
          await standardJob({ do: "remove", folder: await standardFolder(), group: from.group as TemplateGroup, name: from.standard.name });
          await load();
          return null;
        })}>{t("editDelete")}</button>}
      </div>
      {edited && <StandardDialog start={edited} linetypes={linetypes} onClose={() => setEdited(null)} onSave={(group, s) => act(async () => {
        const old = list.find((p) => p === edited);
        await standardJob({ do: "store", folder: await standardFolder(), group, standard: s, was: old ? [old.group as TemplateGroup, old.standard.name] : null });
        await load();
        setEdited(null);
        onChange(s);
        return null;
      })} />}
    </section>
  );
}

const RULE = 33;
/** Tür öbekleri: katmanda durabilecekler. */
const HOLDS: [string, readonly string[]][] = [["any", []], ["lines", ["Line", "LwPolyline", "Polyline", "Polygon", "Arc", "Circle", "Spline", "Ellipse"]], ["texts", ["Text", "MText", "Attrib"]], ["points", ["Point", "Insert"]]];
/** Paketin katmanları. */
function StandardDialog({ start, linetypes, onSave, onClose }: { start: Package; linetypes: readonly string[]; onSave(group: TemplateGroup, s: Standard): void; onClose(): void }) {
  const [s, setS] = useState(start.standard);
  const [group, setGroup] = useState<TemplateGroup>(start.group === "client" ? "client" : "company");
  const [query, setQuery] = useState("");
  const shown = useMemo(() => {
    const ok = nameFilter(query);
    return s.layers.map((r, i) => ({ r, i })).filter(({ r }) => ok(searchKey(r.name)));
  }, [s.layers, query]);
  const rows = useRows(shown.length, RULE);
  const rule = (i: number, c: Partial<LayerRule>) => setS({ ...s, layers: s.layers.with(i, { ...s.layers[i], ...c }) });
  const holds = (r: LayerRule) => HOLDS.find(([, k]) => JSON.stringify([...k].sort()) === JSON.stringify([...(r.kinds ?? [])].sort()))?.[0] ?? "own";
  const wrong = (n: string) => !n.trim() || /[<>/\\":;?|=`,]/.test(n);
  return (
    <Dialog title={t("stdEdit").replace(/…$/, "")} onClose={onClose} wide>
      <form className="rules" onSubmit={(e) => {
        e.preventDefault();
        if (s.name.trim() && !s.layers.some((r) => wrong(r.name))) onSave(group, { ...s, name: s.name.trim(), layers: s.layers.map((r) => ({ ...r, name: r.name.trim() })) });
      }}>
        <div className="pair">
          <label className="field">{t("dialogName")}<input autoFocus value={s.name} aria-invalid={!s.name.trim()} onChange={(e) => setS({ ...s, name: e.target.value })} /></label>
          <label className="field">{t("stdShelf")}<select value={group} onChange={(e) => setGroup(e.target.value as TemplateGroup)}><option value="company">{t("stdGroup_company")}</option><option value="client">{t("stdGroup_client")}</option></select></label>
        </div>
        <label className="field">{t("layersNote")}<input value={s.description} onChange={(e) => setS({ ...s, description: e.target.value })} /></label>
        <label className="check"><input type="checkbox" checked={s.byLayer} onChange={(e) => setS({ ...s, byLayer: e.target.checked })} />{t("stdByLayer")}</label>
        <div className="keysbar"><input placeholder={t("layersSearch")} aria-label={t("layersSearch")} value={query} onChange={(e) => setQuery(e.target.value)} /><button type="button" onClick={() => (setQuery(""), setS({ ...s, layers: [{ name: "" }, ...s.layers] }))}>{t("stdAddRule")}</button></div>
        <div className="scroll" ref={rows.ref}>
          <table>
            <thead><tr><th>{t("layersName")}</th><th>{t("stdAliases")}</th><th>{t("layersColor")}</th><th>{t("layersLine")}</th><th>{t("layersWeight")}</th><th>{t("stdHolds")}</th><th /></tr></thead>
            {rows.before > 0 && <tbody><tr style={{ height: rows.before }} /></tbody>}
            <tbody>
              {shown.slice(rows.first, rows.last).map(({ r, i }) => (
                <tr key={i} style={{ height: RULE }}>
                  <td><input className="mono" aria-label={t("layersName")} aria-invalid={wrong(r.name)} value={r.name} onChange={(e) => rule(i, { name: e.target.value })} /></td>
                  <td><input aria-label={`${t("stdAliases")}: ${r.name}`} value={(r.aliases ?? []).join(", ")} onChange={(e) => rule(i, { aliases: e.target.value.split(/,\s*/).filter((a, k, l) => a || k === l.length - 1) })} onBlur={() => rule(i, { aliases: r.aliases?.filter((a) => a.trim()) })} /></td>
                  <td><input type="checkbox" aria-label={`${t("layersColor")}: ${r.name}`} checked={r.color !== undefined} onChange={(e) => rule(i, { color: e.target.checked ? 0xffffff : undefined })} />{r.color !== undefined && <input type="color" aria-label={t("editLayerColor", r.name)} value={css(r.color)} onChange={(e) => rule(i, { color: parseInt(e.target.value.slice(1), 16) })} />}</td>
                  <td><select aria-label={`${t("layersLine")}: ${r.name}`} value={r.linetype ?? ""} onChange={(e) => rule(i, { linetype: e.target.value || undefined })}><option value="">{t("layersAny")}</option>{r.linetype && !linetypes.includes(r.linetype) && <option>{r.linetype}</option>}{linetypes.map((n) => <option key={n} value={n}>{lineName(n)}</option>)}</select></td>
                  <td><select aria-label={`${t("layersWeight")}: ${r.name}`} value={r.lineweight ?? ""} onChange={(e) => rule(i, { lineweight: e.target.value === "" ? undefined : Number(e.target.value) })}><option value="">{t("layersAny")}</option>{WEIGHTS.map((w) => <option key={w} value={w}>{weight(w)}</option>)}</select></td>
                  <td><select aria-label={`${t("stdHolds")}: ${r.name}`} title={r.kinds?.filter((k) => KINDS.includes(k)).map((k) => t(`kind_${k}` as MessageKey)).join(", ")} value={holds(r)} onChange={(e) => rule(i, { kinds: [...HOLDS.find(([k]) => k === e.target.value)![1]] })}>{holds(r) === "own" && <option value="own">{t("stdHolds_own")}</option>}{HOLDS.map(([k]) => <option key={k} value={k}>{t(`stdHolds_${k}` as MessageKey)}</option>)}</select></td>
                  <td><button type="button" className="clear" aria-label={t("layersForget", r.name)} onClick={() => setS({ ...s, layers: s.layers.filter((_, k) => k !== i) })}>×</button></td>
                </tr>
              ))}
            </tbody>
            {rows.after > 0 && <tbody><tr style={{ height: rows.after }} /></tbody>}
          </table>
        </div>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!s.name.trim() || s.layers.some((r) => wrong(r.name))}>{t("dialogSave")}</button></div>
      </form>
    </Dialog>
  );
}
