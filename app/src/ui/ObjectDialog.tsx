import { useState } from "react";
import { formatCount, t, type MessageKey } from "../i18n";
import type { Info } from "./api";
import { Dialog } from "./Dialog";
import { withUnit } from "./units";

/** Yazının, bloğun ya da parselin değişen metinleri; `id` null: yeni ad yazısı. */
export type Texts = { id: number | null; text: string }[];

/** Çift tıklanan nesnenin düzenleyicisi: yazıda metin, blokta öznitelikler, kapalı alanda adı ve ölçüleri, ötekilerde ölçüler. */
export function ObjectDialog({ id, info, onSave, onClose }: { id: number; info: Info; onSave(list: Texts): void; onClose(): void }) {
  const s = info.single!;
  const kind = s.text !== null ? "text" : s.attributes?.length ? "block" : s.closed ? "parcel" : "other";
  const rows: { id: number | null; label: string; text: string }[] =
    kind === "text" ? [{ id, label: t("editText"), text: s.text! }] : kind === "block" ? s.attributes!.map(([id, tag, value]) => ({ id, label: tag, text: value })) : kind === "parcel" ? [{ id: s.title_id, label: t("parcelName"), text: s.title ?? "" }] : [];
  const [texts, setTexts] = useState(rows.map((r) => r.text));
  const title = kind === "text" ? t("objectText") : kind === "block" ? t("objectBlock", s.name ?? "") : kind === "parcel" ? t("objectParcel") : t(`kind_${s.kind}` as MessageKey);
  const facts: [string, string][] = [
    [t("editLayerOf"), info.layer ?? ""],
    ...(info.area !== null ? [[t("editArea"), withUnit("area", info.area, 2)] as [string, string]] : []),
    ...(info.length !== null ? [[t(s.closed ? "propPerimeter" : "editLength"), withUnit("length", info.length, 2)] as [string, string]] : []),
    ...(s.vertices.length > 1 ? [[t("propCount"), formatCount(s.vertices.length)] as [string, string]] : []),
  ];
  return (
    <Dialog title={title} onClose={onClose}>
      <form data-kind={kind} onSubmit={(e) => {
        e.preventDefault();
        onSave(rows.flatMap((r, i) => (texts[i] !== r.text && texts[i].trim() ? [{ id: r.id, text: texts[i] }] : [])));
      }}>
        {rows.map((r, i) => (
          <label key={i} className="field">{r.label}
            <input value={texts[i]} disabled={kind === "text" && s.linked} title={s.linked ? t("linkedHint") : undefined} autoComplete="off" onChange={(e) => setTexts(texts.with(i, e.target.value))} />
          </label>
        ))}
        <dl className="kv numbers">{facts.flatMap(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`}>{v}</dd>])}</dl>
        <div className="acts">
          <button type="button" onClick={onClose}>{t(rows.length ? "dialogCancel" : "dismiss")}</button>
          {rows.length > 0 && <button className="primary">{t("dialogSave")}</button>}
        </div>
      </form>
    </Dialog>
  );
}
