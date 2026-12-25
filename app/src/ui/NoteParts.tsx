import { useEffect, useState } from "react";
import { formatCount, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { noteAsk, type BlockField, type BlockRow, type Info, type NoteJob, type Tables } from "./api";
import { parseAngle } from "./draft";
import { Check, Choice, Text } from "./form";
import { FIELD_NAMES } from "./TextEditor";
import { ALIGNS, type Form, type OptionId, type Tool } from "./tools";

const positive = (s: string) => (parseNumber(s) ?? 0) > 0;
const angle = (s: string) => !Number.isNaN(parseAngle(s || "0"));
export const styleNames = (l: readonly { name: string }[], none: MessageKey): [string, string][] => [["", t(none)], ...l.map((s): [string, string] => [s.name, s.name])];

/** Çizimdeki kullanıcı blokları; çizim değişince yenilenir. */
export function useBlocks(on: boolean, revision: number, lines = false) {
  const [list, setList] = useState<BlockRow[]>([]);
  useEffect(() => {
    if (!on) return;
    let live = true;
    noteAsk<BlockRow[]>({ op: "blocks", lines }).then((l) => live && setList(l), () => {});
    return () => void (live = false);
  }, [on, revision, lines]);
  return list;
}

/** Yazı, ölçü ve blok araçlarının alanları. */
export function NoteFields({ tool, way, form, set, tables, revision }: { tool: Tool; way: OptionId | undefined; form: Form; set(f: Partial<Form>): void; tables: Tables; revision: number }) {
  const blocks = useBlocks(tool === "insert" || tool === "leader", revision);
  const [asked, setAsked] = useState<BlockField[]>([]);
  useEffect(() => {
    if (tool !== "insert" || !form.block) return setAsked([]);
    let live = true;
    const start = form.values ? (JSON.parse(form.values) as Record<string, string>) : {};
    // kütüphaneden gelecek bloğun yalnız etiketleri bilinir
    const known = () => Object.keys(start).map((tag): BlockField => ({ tag, prompt: "", default: "", hidden: false }));
    noteAsk<BlockField[]>({ op: "blockFields", name: form.block }).then((l) => {
      if (!live) return;
      const list = l.length ? l : known();
      setAsked(list);
      set({ values: JSON.stringify(Object.fromEntries(list.map((f) => [f.tag, start[f.tag] || f.default]))) });
    }, () => live && setAsked(known()));
    return () => void (live = false);
  }, [tool, form.block, revision]);
  const field = (k: keyof Form, label: string, ok: (s: string) => boolean = () => true) => (
    <label className="field">{label}<input value={form[k]} aria-invalid={!ok(form[k])} onChange={(e) => set({ [k]: e.target.value })} /></label>
  );
  const style = <Choice label={t("dimStyle")} value={form.dimStyle} options={styleNames(tables.dims, "styleFirst")} onChange={(dimStyle) => set({ dimStyle })} />;
  const textStyle = <Choice label={t("textStyle")} value={form.style} options={styleNames(tables.texts, "styleNone")} onChange={(style) => set({ style })} />;
  const size = <div className="pair">{field("height", t("editHeight"), positive)}{field("angle", t("textAngle"), angle)}</div>;
  switch (tool) {
    case "text":
      return (
        <>
          {field("text", t("editText"))}
          <div className="pair">
            <Choice label={t("textAlign")} value={form.align} options={ALIGNS.map((a) => [a, t(`align_${a.replace(",", "")}` as MessageKey)] as const)} onChange={(align) => set({ align })} />
            {textStyle}
          </div>
          <Choice label={t("fieldInsert")} value="" options={[["", t("fieldPick")], ...FIELD_NAMES.map((f) => [f, t(`field_${f}`)] as const)]} onChange={(f) => f && set({ text: `${form.text}{${f}}` })} />
        </>
      );
    case "mtext": return <>{size}{textStyle}</>;
    case "dim": return <>{style}<div className="pair">{field("dimText", t("dimText"))}{way === "rotated" && field("turn", t("dimTurn"), (s) => Number.isFinite(parseNumber(s) ?? NaN))}</div></>;
    case "leader":
      return (
        <>
          <label className="field">{t("leaderText")}<textarea rows={2} value={form.leaderText} onChange={(e) => set({ leaderText: e.target.value, leaderBlock: "" })} /></label>
          <Choice label={t("leaderBlock")} value={form.leaderBlock} options={styleNames(blocks, "leaderNoBlock")} onChange={(leaderBlock) => set({ leaderBlock })} />
          {style}
        </>
      );
    case "symbol": return <><div className="pair">{field("height", t("editHeight"), positive)}</div>{style}</>;
    case "table": return field("height", t("editHeight"), positive);
    case "attribute":
      return (
        <>
          {field("tag", t("attributeTag"), (s) => !!s.trim())}
          {field("prompt", t("attributePrompt"))}
          {field("default", t("attributeDefault"))}
          {size}
          <Check label={t("attributeHidden")} value={!!form.hidden} onChange={(on) => set({ hidden: on ? "1" : "" })} />
        </>
      );
    case "define": return <>{field("block", t("blockName"), (s) => !!s.trim())}<Check label={t("blockConvert")} value={!!form.convert} onChange={(on) => set({ convert: on ? "1" : "" })} /></>;
    case "insert": {
      const values = form.values ? (JSON.parse(form.values) as Record<string, string>) : {};
      const here = blocks.some((b) => b.name === form.block);
      return (
        <>
          <Choice label={t("block")} value={form.block} options={[...(here ? [] : [[form.block, form.block || t("blockPick")] as [string, string]]), ...blocks.map((b): [string, string] => [b.name, `${b.name} (${formatCount(b.count)})`])]} onChange={(block) => set({ block, from: "", values: "" })} />
          <div className="pair">{field("grow", t("blockScale"), positive)}{field("angle", t("textAngle"), angle)}</div>
          {asked.map((f) => <Text key={f.tag} label={f.prompt ? `${f.prompt} (${f.tag})` : f.tag} value={values[f.tag] ?? ""} onChange={(v) => set({ values: JSON.stringify({ ...values, [f.tag]: v }) })} />)}
        </>
      );
    }
  }
  return null;
}

/** Seçilen notun, etiketin ya da bloğun bağı ve işleri. */
export function NotePart({ info, id, tables, onEdit, onNote, onLeg, onDrop }: { info: Info; id: number; tables: Tables; onEdit(): void; onNote(job: NoteJob, after?: "select" | "keep"): void; onLeg(): void; onDrop(): void }) {
  const s = info.single;
  const n = s?.note;
  if (!s || (!n && !s.label && !s.block)) return null;
  const kind = n?.shape.kind;
  const styled = kind && !["table", "pin", "field"].includes(kind);
  const angular = kind === "angle";
  return (
    <section className="notepart" aria-label={t("notePart")} data-note={kind ?? ""} data-broken={n?.broken || undefined}>
      <h2 className="sec">{n ? t(`note_${n.shape.kind}`) : s.label ? t("noteLabel") : `${t("block")} ${s.block}`}</h2>
      {n?.broken && <p className="warn">{t("noteBroken")}</p>}
      {s.measured != null && <dl className="kv numbers"><dt>{t("noteMeasured")}</dt><dd>{formatNumber(s.measured, 4)}{angular ? "°" : " m"}</dd></dl>}
      {s.label?.style && <dl className="kv"><dt>{t("labelStyle")}</dt><dd>{s.label.style}</dd></dl>}
      {styled && <Choice label={t("dimStyle")} value={n!.style ?? ""} options={styleNames(tables.dims, "styleFirst")} onChange={(style) => onNote({ op: "edit", id, style })} />}
      <div className="tools">
        {kind && kind !== "pin" && <button data-command="noteEdit" onClick={onEdit}>{t("noteEdit")}</button>}
        {kind === "leader" && <><button data-command="editLeg" onClick={onLeg}>{t("editLeg")}</button><button onClick={onDrop}>{t("option_dropLeg")}</button></>}
        {n?.broken && <button data-command="noteReconnect" onClick={() => onNote({ op: "reconnect", ids: [id] })}>{t("noteReconnect")}</button>}
        {s.block && <button data-command="blockOpen" onClick={() => onNote({ op: "open", id }, "keep")}>{t("blockOpen")}</button>}
        {kind === "pin" && <button data-command="noteUnpin" onClick={() => onNote({ op: "unpin", ids: [id] })}>{t("noteUnpin")}</button>}
      </div>
    </section>
  );
}
