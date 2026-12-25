/** Komutların pencereleri: kısayollar, işlem geçmişi, sorguyla seçme, dizi, katman birleştirme. */
import { useEffect, useMemo, useRef, useState } from "react";
import { formatCount, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { editHistory, errorText, type History, type P2, type StepDone } from "./api";
import { search, type Command } from "./commands";
import { Dialog } from "./Dialog";
import { assign, assignable, bindings, chord, LATER, LATER_KEYS, readProfile, setKeymap, useKeymap } from "./keymap";

type What = "short" | "keys";
const parts = (s: string) => s.toLowerCase().split(" ").filter(Boolean);

/** Bütün komutlar, iki dildeki adları, kısa adları ve tuşları. Kullanılan tuş onaysız atanmaz. */
export function ShortcutsDialog({ commands, onClose }: { commands: readonly Command[]; onClose(): void }) {
  const map = useKeymap();
  const [query, setQuery] = useState("");
  /** tuşu beklenen komut */
  const [waiting, setWaiting] = useState("");
  const [clash, setClash] = useState<{ id: string; what: What; value: string; with: Command[] } | null>(null);
  const [note, setNote] = useState("");
  const [name, setName] = useState("");
  const file = useRef<HTMLInputElement>(null);
  const profile = map.profiles[map.active];
  const shown = useMemo(() => (query.trim() ? search(commands, query) : commands), [query, commands, map]);
  /** Atar; başka komut kullanıyorsa sorar. */
  const give = (id: string, what: What, value: string) => {
    setNote("");
    setClash(null);
    const wanted = parts(value);
    const soon = wanted.find((w) => (what === "short" ? LATER[w] : Object.keys(LATER_KEYS).some((k) => k.toLowerCase() === w)));
    if (soon) return setNote(t("keysLater", soon.toUpperCase()));
    const others = commands.filter((c) => c.id !== id && parts(c[what] ?? "").some((k) => wanted.includes(k)));
    if (others.length) return setClash({ id, what, value, with: others });
    assign(id, what, value);
  };
  const force = () => {
    const { id, what, value, with: others } = clash!;
    const wanted = parts(value);
    for (const o of others) assign(o.id, what, (o[what] ?? "").split(" ").filter((k) => !wanted.includes(k.toLowerCase())).join(" "));
    assign(id, what, value);
    setClash(null);
  };
  const save = () => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([JSON.stringify(profile, null, 2)], { type: "application/json" }));
    a.download = `${profile.name}.pegaxtus.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
  const load = async (f: File | undefined) => {
    const p = f && readProfile(await f.text().then(JSON.parse).catch(() => null));
    if (!p) return setNote(t("keysBadFile"));
    const rest = map.profiles.filter((o) => o.name !== p.name);
    setKeymap({ active: rest.length, profiles: [...rest, p] });
    setNote(t("keysLoaded", p.name));
  };
  const title = (id: string) => commands.find((c) => c.id === id)?.title ?? id;
  return (
    <Dialog title={t("helpShortcuts").replace(/…$/, "")} onClose={onClose} wide>
      <div className="keysbar">
        <label>{t("keysProfile")}
          <select value={map.active} onChange={(e) => setKeymap({ ...map, active: Number(e.target.value) })}>{map.profiles.map((p, i) => <option key={p.name} value={i}>{p.name}</option>)}</select>
        </label>
        <form onSubmit={(e) => {
          e.preventDefault();
          const n = name.trim();
          if (!n || map.profiles.some((p) => p.name === n)) return setNote(t("keysNameTaken"));
          setKeymap({ active: map.profiles.length, profiles: [...map.profiles, { ...profile, name: n }] });
          setName("");
        }}>
          <input aria-label={t("keysNewProfile")} placeholder={t("keysNewProfile")} value={name} onChange={(e) => setName(e.target.value)} />
          <button disabled={!name.trim()}>{t("keysDuplicate")}</button>
        </form>
        <button onClick={save}>{t("keysExport")}</button>
        <button onClick={() => file.current!.click()}>{t("keysImport")}</button>
        <input ref={file} type="file" accept=".json" hidden onChange={(e) => (void load(e.target.files?.[0]), (e.target.value = ""))} />
        <button disabled={!Object.keys(profile.short).length && !Object.keys(profile.keys).length} onClick={() => setKeymap({ ...map, profiles: map.profiles.map((p) => (p === profile ? { ...p, short: {}, keys: {} } : p)) })}>{t("keysReset")}</button>
      </div>
      {profile.name === "Netcad" && <p className="hint">{t("keysNetcad")}</p>}
      <input className="wide" aria-label={t("keysFilter")} placeholder={t("keysFilter")} value={query} onChange={(e) => setQuery(e.target.value)} />
      {note && <p className="warn" role="status">{note}</p>}
      {clash && (
        <div className="warn clash" role="alert">
          {t("keysClash", clash.value.toUpperCase(), clash.with.map((c) => c.title).join(", "), title(clash.id))}
          <button className="primary" onClick={force}>{t("keysForce")}</button>
          <button onClick={() => setClash(null)}>{t("dialogCancel")}</button>
        </div>
      )}
      <div className="scroll keys">
        <table>
          <thead><tr><th>{t("keysCommand")}</th><th>{t("keysOther")}</th><th>{t("keysShort")}</th><th>{t("keysKey")}</th></tr></thead>
          <tbody>
            {shown.map((c) => (
              <tr key={c.id} data-command={c.id}>
                <td className="title">{c.title}</td>
                <td className="other">{c.other}</td>
                <td><input key={c.short} aria-label={`${t("keysShort")}: ${c.title}`} defaultValue={c.short?.toUpperCase()} spellCheck={false}
                  onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  onBlur={(e) => {
                    const v = parts(e.target.value).join(" ");
                    if (v !== (c.short ?? "")) give(c.id, "short", v);
                    e.target.value = (bindings(c.id).short || "").toUpperCase();
                  }} /></td>
                <td>
                  <button className="key" aria-label={`${t("keysKey")}: ${c.title}`} aria-pressed={waiting === c.id} onClick={() => setWaiting(waiting === c.id ? "" : c.id)} onBlur={() => setWaiting("")}
                    onKeyDown={(e) => {
                      if (waiting !== c.id) return;
                      e.preventDefault();
                      e.stopPropagation();
                      if (e.key === "Escape") return setWaiting("");
                      const k = chord(e.nativeEvent);
                      if (!k) return;
                      setWaiting("");
                      if (assignable(k)) give(c.id, "keys", k);
                      else setNote(t("keysPlain", k));
                    }}>{waiting === c.id ? t("keysPress") : c.keys || "–"}</button>
                  {c.keys && <button className="clear" aria-label={`${t("keysClear")}: ${c.title}`} title={t("keysClear")} onClick={() => assign(c.id, "keys", "")}>×</button>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Dialog>
  );
}

const TITLES: Record<string, MessageKey> = {
  add: "menuDraw", delete: "editDelete", move: "editMove", copy: "editCopy", rotate: "editRotate", scale: "editScale", mirror: "editMirror", offset: "editOffset", trim: "editTrim", extend: "editExtend", fillet: "editFillet",
  explode: "editExplode", join: "editJoin", split: "editSplit", vertex: "historyVertex", props: "properties", label: "editLabels", array: "editArray", paste: "editPaste", arrange: "groupOrder", layer: "layers",
};
/** "Ofset: 3 nesne, 2.50 m" */
export function doneText({ cmd, count, value, name }: StepDone): string {
  const unit = value === null ? "" : cmd === "rotate" ? `${formatNumber(value, 4)}°` : cmd === "scale" ? `×${formatNumber(value, 4)}` : `${formatNumber(value, 2)} m`;
  const title = name ? t("macroNamed", name) : t(TITLES[cmd] ?? "historyModule");
  return count ? `${title}: ${[t("historyObjects", formatCount(count)), unit].filter(Boolean).join(", ")}` : title;
}
/** Bütün adımlar; tıklanan adımın sonrasına dönülür. */
export function HistoryDialog({ revision, onGoto, onClose }: { revision: number; onGoto(revision: number): Promise<void>; onClose(): void }) {
  const [h, setH] = useState<History | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    editHistory().then((h) => live && setH(h), (e) => live && setError(errorText(e)));
    return () => void (live = false);
  }, [revision]);
  const go = (r: number) => void onGoto(r).catch((e) => setError(errorText(e)));
  return (
    <Dialog title={t("historyTitle")} onClose={onClose}>
      <p className="hint">{t("historyHint")}</p>
      {error && <p className="warn">{error}</p>}
      <div className="scroll history" role="listbox" aria-label={t("historyTitle")}>
        {h && [{ id: h.first, text: t("historyStart") }, ...h.steps.map((s) => ({ id: s.id, text: doneText(s) }))].map((s, i) => (
          <button key={s.id} role="option" aria-selected={i === h.at} className={i > h.at ? "undone" : undefined} ref={(el) => void (i === h.at && el?.scrollIntoView({ block: "nearest" }))} onClick={() => go(s.id)}><span className="mono">{i}</span>{s.text}</button>
        ))}
      </div>
    </Dialog>
  );
}

export const KINDS = ["Line", "LwPolyline", "Polyline", "Circle", "Arc", "Point", "Text", "MText", "Insert", "Hatch", "Spline", "Ellipse", "Dimension", "Leader", "Solid", "Attrib", "Trace", "Face3d", "Ole2Frame", "Other"];
const COLORS = [256, 1, 2, 3, 4, 5, 6, 7];
export interface Query { kind: string | null; layer: string | null; color: number | null }
export function QueryDialog({ layers, onQuery, onClose }: { layers: readonly { name: string }[]; onQuery(q: Query): void; onClose(): void }) {
  const [q, setQ] = useState<Query>({ kind: null, layer: null, color: null });
  const any = <option value="">{t("queryAny")}</option>;
  return (
    <Dialog title={t("selectQuery").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        onClose();
        onQuery(q);
      }}>
        <label className="field">{t("propKind")}<select value={q.kind ?? ""} onChange={(e) => setQ({ ...q, kind: e.target.value || null })}>{any}{KINDS.map((k) => <option key={k} value={k}>{t(`kind_${k}` as MessageKey)}</option>)}</select></label>
        <label className="field">{t("editLayerOf")}<select value={q.layer ?? ""} onChange={(e) => setQ({ ...q, layer: e.target.value || null })}>{any}{layers.map((l) => <option key={l.name}>{l.name}</option>)}</select></label>
        <label className="field">{t("propColor")}<select value={q.color ?? ""} onChange={(e) => setQ({ ...q, color: e.target.value ? Number(e.target.value) : null })}>{any}{COLORS.map((k) => <option key={k} value={k}>{k === 256 ? t("propByLayer") : t(`color_${k}` as MessageKey)}</option>)}</select></label>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary">{t("editSelect")}</button></div>
      </form>
    </Dialog>
  );
}

export interface ArrayOf { rows: number; columns: number; d: P2 }
/** Dikdörtgen dizi: satır, sütun ve aralıkları. */
export function ArrayDialog({ onArray, onClose }: { onArray(a: ArrayOf): void; onClose(): void }) {
  const [f, setF] = useState({ rows: "2", columns: "3", x: "10", y: "10" });
  const [rows, columns, x, y] = [f.rows, f.columns, f.x, f.y].map((s) => parseNumber(s) ?? NaN);
  const whole = (n: number) => Number.isInteger(n) && n >= 1;
  const ok = whole(rows) && whole(columns) && rows * columns > 1 && Number.isFinite(x) && Number.isFinite(y);
  const field = (k: keyof typeof f, label: string, good: boolean) => <label className="field">{label}<input value={f[k]} aria-invalid={!good} onChange={(e) => setF({ ...f, [k]: e.target.value })} /></label>;
  return (
    <Dialog title={t("editArray").replace(/…$/, "")} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        if (!ok) return;
        onClose();
        onArray({ rows, columns, d: [x, y] });
      }}>
        {field("rows", t("arrayRows"), whole(rows))}
        {field("columns", t("arrayColumns"), whole(columns))}
        {field("x", t("arrayX"), Number.isFinite(x))}
        {field("y", t("arrayY"), Number.isFinite(y))}
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!ok}>{t("editApply")}</button></div>
      </form>
    </Dialog>
  );
}

export function MergeDialog({ name, layers, onMerge, onClose }: { name: string; layers: readonly { name: string }[]; onMerge(to: string): void; onClose(): void }) {
  const others = layers.filter((l) => l.name !== name);
  const [to, setTo] = useState(others[0]?.name ?? "");
  return (
    <Dialog title={t("layerMergeTitle", name)} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        onClose();
        if (to) onMerge(to);
      }}>
        <p className="hint">{t("layerMergeText", name)}</p>
        <label className="field">{t("layerMergeTo")}<select value={to} onChange={(e) => setTo(e.target.value)}>{others.map((l) => <option key={l.name}>{l.name}</option>)}</select></label>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!to}>{t("editJoin")}</button></div>
      </form>
    </Dialog>
  );
}
