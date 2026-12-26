/** Eklentilerin yönetimi ve eklenti paneli. */
import { useEffect, useRef, useState } from "react";
import { parseNumber, t } from "../i18n";
import { confirmAct, errorText } from "./api";
import { Dialog } from "./Dialog";
import { readExtension, type Spec, type useExtensions } from "./extensions";
import { Field as Labelled, PanelHead } from "./form";

type Extensions = ReturnType<typeof useExtensions>;
export type Values = Record<string, string | number>;
export const startValues = (s: Spec): Values => Object.fromEntries(s.fields.map((f) => [f.name, f.value]));

export function ExtensionsDialog({ extensions, onClose }: { extensions: Extensions; onClose(): void }) {
  const file = useRef<HTMLInputElement>(null);
  const [note, setNote] = useState("");
  const load = async (f: File | undefined) => {
    if (!f) return;
    const e = f.size < 2_000_000 ? readExtension(await f.text()) : null;
    if (!e) return setNote(t("extBad"));
    // kod çalıştırılacak: kullanıcı onaylar
    if (!(await confirmAct(t("extensions"), t("extAsk", e.name, e.version, e.description)))) return;
    extensions.install(e);
    setNote(t("extAdded", e.name));
  };
  return (
    <Dialog title={t("extensions").replace(/…$/, "")} onClose={onClose}>
      <p className="hint">{t("extHint")}</p>
      {note && <p className="warn" role="status">{note}</p>}
      <ul className="views extensions">
        {extensions.list.map((e) => (
          <li key={e.name}>
            <label className="check"><input type="checkbox" checked={e.on} aria-label={t("extOn", e.name)} onChange={(o) => extensions.turn(e.name, o.target.checked)} /><span><strong>{e.name}</strong> {e.version}<small>{e.description}</small></span></label>
            <button onClick={() => void confirmAct(t("extensions"), t("extRemoveText", e.name)).then((ok) => ok && extensions.remove(e.name))}>{t("editDelete")}</button>
          </li>
        ))}
      </ul>
      {!extensions.list.length && <p className="hint">{t("extNone")}</p>}
      <div className="acts"><button className="primary" onClick={() => file.current!.click()}>{t("extAdd")}</button></div>
      <input ref={file} type="file" accept=".js" hidden aria-label={t("extAdd")} onChange={(e) => (void load(e.target.files?.[0]), (e.target.value = ""))} />
    </Dialog>
  );
}

/** Eklentinin alanları ve düğmeleri; nesne türünde yerleştirme düğmesi. `editing`: seçili eklenti nesnesinin değerleri. */
export function ExtensionPanel({ open, spec, start, editing, placing, onRun, onPlace, onUpdate, onClose }: {
  open: boolean; spec: Spec; start: Values; editing: boolean; placing: boolean;
  onRun(button: string, values: Values): Promise<unknown>; onPlace(values: Values): void; onUpdate(values: Values): Promise<unknown>; onClose(): void;
}) {
  const [text, setText] = useState<Record<string, string>>({});
  const [rows, setRows] = useState<[string, string][]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const key = JSON.stringify([spec.ext, spec.id, start]);
  useEffect(() => (setText(Object.fromEntries(Object.entries(start).map(([k, v]) => [k, String(v)]))), setRows([]), setError("")), [key]);
  const values = (): Values => Object.fromEntries(spec.fields.map((f) => [f.name, typeof f.value === "number" ? (parseNumber(text[f.name] ?? "") ?? NaN) : (text[f.name] ?? "")]));
  const bad = spec.fields.some((f) => typeof f.value === "number" && parseNumber(text[f.name] ?? "") === null);
  const act = (f: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    f().then((r) => {
      const list = (r as { rows?: unknown } | null)?.rows;
      if (Array.isArray(list)) setRows(list.slice(0, 1000).flatMap((l) => (Array.isArray(l) ? [[String(l[0] ?? ""), String(l[1] ?? "")] as [string, string]] : [])));
    }, (e) => setError(e instanceof Error ? e.message : errorText(e))).finally(() => setBusy(false));
  };
  return (
    <aside className="terrain extension" hidden={!open} aria-label={spec.title}>
      <PanelHead title={spec.title} onClose={onClose} />
      {spec.hint && <p className="hint">{spec.hint}</p>}
      {spec.fields.map((f) => <Labelled key={f.name} label={f.title}><input value={text[f.name] ?? ""} aria-invalid={typeof f.value === "number" && parseNumber(text[f.name] ?? "") === null} onChange={(e) => setText((s) => ({ ...s, [f.name]: e.target.value }))} /></Labelled>)}
      <div className="tools">
        {spec.kind === "object"
          ? <>
            <button className="primary" aria-pressed={placing} disabled={busy || bad} onClick={() => onPlace(values())}>{t("extPlace")}</button>
            <button disabled={busy || bad || !editing} onClick={() => act(() => onUpdate(values()))}>{t("extUpdate")}</button>
          </>
          : spec.buttons.map((b) => <button key={b.name} disabled={busy || bad} onClick={() => act(() => onRun(b.name, values()))}>{b.title}</button>)}
      </div>
      {placing && <p className="hint" role="status">{t("extPlaceHint")}</p>}
      {error && <p className="warn" role="alert">{error}</p>}
      {rows.length > 0 && <dl className="kv" aria-label={t("extResult")}>{rows.map(([a, b], i) => [<dt key={`${i}a`}>{a}</dt>, <dd key={`${i}b`}>{b}</dd>])}</dl>}
    </aside>
  );
}
