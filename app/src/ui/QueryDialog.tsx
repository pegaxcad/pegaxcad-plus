import { useEffect, useRef, useState } from "react";
import { formatCount, locale, t, type MessageKey } from "../i18n";
import { editAsk, LIKES, type FenceShape, type Like, type QueryError, type SavedQuery } from "./api";
import { Dialog } from "./Dialog";
import { setSettings, useSettings } from "./settings";

/** Hazır sorgular: mühendislik soruları ve denetimler. Sorgu dili iki dilde de aynı yorumlanır. */
const READY: readonly { key: MessageKey; tr: string; en: string }[] = [
  { key: "readyInside", tr: "tür = nokta ve içinde(parsel 128/4)", en: "type = point and inside(parcel 128/4)" },
  { key: "readyAxis", tr: "katman içerir bina ve uzaklık(eksen) < 20", en: "layer contains building and distance(axis) < 20" },
  { key: "readyLevel", tr: "tür = nokta ve kot arasında 920 925", en: "type = point and elevation between 920 925" },
  { key: "readyOpen", tr: "açık poligon", en: "open polygon" },
  { key: "readyDouble", tr: "çift nesne", en: "duplicate" },
  { key: "readyBare", tr: "etiketsiz ve katman içerir parsel", en: "unlabeled and layer contains parcel" },
  { key: "readyZero", tr: "sıfır uzunluk", en: "zero length" },
  { key: "readyCrossed", tr: "kendini kesen", en: "self intersecting" },
];
/** Kural oluşturucunun alanları: iki dildeki adı ve değerinin türü. */
const FIELDS = [["tür", "type", "kind"], ["katman", "layer", "layer"], ["renk", "color", "text"], ["çizgitipi", "linetype", "text"], ["uzunluk", "length", "number"], ["alan", "area", "number"], ["kot", "elevation", "number"], ["kod", "code", "text"], ["no", "no", "text"], ["blok", "block", "text"], ["yazı", "text", "text"]] as const;
const KIND_WORDS = [["nokta", "point"], ["çizgi", "line"], ["polyline", "polyline"], ["poligon", "polygon"], ["daire", "circle"], ["yay", "arc"], ["yazı", "text"], ["blok", "block"], ["tarama", "hatch"]] as const;
const SIGNS = { number: ["=", "!=", "<", ">", "<=", ">="], text: ["=", "!=", "contains", "starts"] } as const;
const WORDS = { contains: ["içerir", "contains"], starts: ["ile başlar", "starts with"] } as const;
interface Rule { join: "and" | "or"; field: number; sign: string; value: string }
const lang = () => (locale === "tr" ? 0 : 1);
const quoted = (s: string) => (/^[\p{L}\d_./-]+$/u.test(s) ? s : `"${s.replaceAll('"', "")}"`);
/** Alanlar ve çizimin ek verisi. */
const fieldsOf = (data: readonly string[]) => [...FIELDS, ...data.map((n) => (/^[\p{L}\d_]+$/u.test(n) ? [`veri.${n}`, `data.${n}`, "text"] : [`[${n}]`, `[${n}]`, "text"]) as [string, string, "text"])];
/** Kuralların yazılı hali. */
const written = (rules: readonly Rule[], fields: ReturnType<typeof fieldsOf>) =>
  rules.filter((r) => r.value.trim()).map((r, i) => {
    const l = lang();
    const sign = r.sign in WORDS ? WORDS[r.sign as keyof typeof WORDS][l] : r.sign;
    return `${i ? `${r.join === "and" ? ["ve", "and"][l] : ["veya", "or"][l]} ` : ""}${fields[r.field][l]} ${sign} ${fields[r.field][2] === "number" ? r.value.trim() : quoted(r.value.trim())}`;
  }).join(" ");

interface Props {
  start: string;
  /** ek veri alanları */
  fields: string[] | undefined;
  layers: readonly { name: string }[];
  visible: readonly boolean[];
  selection: number[];
  fence: FenceShape | null;
  saved: readonly SavedQuery[];
  onSaved(list: SavedQuery[]): void;
  onSelect(ids: number[]): void;
  onClose(): void;
}
/** Yazılı sorgu: yazdıkça sınanır, yanlışın yeri altı çizili gösterilir; kural satırları sorguyu yazar. */
export function QueryDialog({ start, fields: data = [], layers, visible, selection, fence, saved, onSaved, onSelect, onClose }: Props) {
  const fields = fieldsOf(data);
  const [text, setText] = useState(start);
  const [state, setState] = useState<{ text: string; count: number; error: QueryError | null } | null>(null);
  const [rules, setRules] = useState<Rule[]>([]);
  const [name, setName] = useState("");
  const wanted = useRef(text);
  wanted.current = text;
  const run = async (s: string) => {
    const r = await editAsk(s, visible, selection, fence);
    if (wanted.current === s) setState({ text: s, count: "ids" in r ? r.ids.length : 0, error: "error" in r ? r.error : null });
    return "ids" in r ? r.ids : null;
  };
  useEffect(() => {
    if (!text.trim()) return setState(null);
    const id = setTimeout(() => void run(text).catch(() => {}), 200);
    return () => clearTimeout(id);
  }, [text]);
  const write = (next: Rule[]) => {
    setRules(next);
    setText(written(next, fields));
  };
  const error = state?.text === text ? state.error : null;
  const good = state?.text === text && !error;
  const keep = (live: boolean) => {
    const n = name.trim();
    if (n && good) onSaved([...saved.filter((q) => q.name !== n), { name: n, text, live }]);
    setName("");
  };
  return (
    <Dialog title={t("selectQuery").replace(/…$/, "")} onClose={onClose} wide>
      <form className="query" onSubmit={(e) => {
        e.preventDefault();
        void run(text).then((ids) => {
          if (!ids) return;
          onClose();
          onSelect(ids);
        }, () => {});
      }}>
        <label className="field">{t("queryText")}
          <input name="query" value={text} autoFocus spellCheck={false} autoComplete="off" aria-invalid={!!error} placeholder={READY[2][locale === "tr" ? "tr" : "en"]} onChange={(e) => (setRules([]), setText(e.target.value))} />
        </label>
        <p className="queryresult" role="status" data-from={error?.from} data-to={error?.to}>
          {error ? <><code>{text.slice(0, error.from)}<mark>{text.slice(error.from, error.to) || " "}</mark>{text.slice(error.to)}</code> {t(`query_${error.code}`)}</> : state && good ? t("queryCount", formatCount(state.count)) : " "}
        </p>
        <h2 className="sec">{t("queryRules")}</h2>
        {rules.map((r, i) => {
          const [, , type] = fields[r.field];
          const set = (change: Partial<Rule>) => write(rules.with(i, { ...r, ...change }));
          return (
            <div key={i} className="rule">
              {i ? <select aria-label={t("queryJoin")} value={r.join} onChange={(e) => set({ join: e.target.value as Rule["join"] })}><option value="and">{t("queryAnd")}</option><option value="or">{t("queryOr")}</option></select> : <span />}
              <select aria-label={t("queryField")} value={r.field} onChange={(e) => set({ field: Number(e.target.value), sign: "=", value: "" })}>{fields.map((f, k) => <option key={k} value={k}>{f[lang()]}</option>)}</select>
              <select aria-label={t("querySign")} value={r.sign} onChange={(e) => set({ sign: e.target.value })}>{SIGNS[type === "number" ? "number" : "text"].map((k) => <option key={k} value={k}>{k in WORDS ? WORDS[k as keyof typeof WORDS][lang()] : k}</option>)}</select>
              {type === "kind" ? <select aria-label={t("queryValue")} value={r.value} onChange={(e) => set({ value: e.target.value })}><option value="" />{KIND_WORDS.map((k) => <option key={k[0]} value={k[lang()]}>{k[lang()]}</option>)}</select>
                : <input aria-label={t("queryValue")} value={r.value} list={type === "layer" ? "sorgu-katman" : undefined} autoComplete="off" onChange={(e) => set({ value: e.target.value })} />}
              <button type="button" aria-label={t("queryDrop")} onClick={() => write(rules.filter((_, k) => k !== i))}>×</button>
            </div>
          );
        })}
        <datalist id="sorgu-katman">{layers.map((l) => <option key={l.name}>{l.name}</option>)}</datalist>
        <button type="button" className="add" onClick={() => setRules([...rules, { join: "and", field: 0, sign: "=", value: "" }])}>{t("queryAdd")}</button>
        <h2 className="sec">{t("queryReady")}</h2>
        <div className="ready">{READY.map((q) => <button key={q.key} type="button" title={q[locale === "tr" ? "tr" : "en"]} onClick={() => (setRules([]), setText(q[locale === "tr" ? "tr" : "en"]))}>{t(q.key)}</button>)}</div>
        <h2 className="sec">{t("querySaved")}</h2>
        <ul className="saved">
          {saved.map((q) => (
            <li key={q.name}>
              <button type="button" title={q.text} onClick={() => (setRules([]), setText(q.text))}>{q.name}</button>
              <label className="check" title={t("queryLiveHint")}><input type="checkbox" checked={q.live} onChange={(e) => onSaved(saved.map((o) => (o === q ? { ...q, live: e.target.checked } : o)))} />{t("queryLive")}</label>
              <button type="button" aria-label={t("queryForget", q.name)} title={t("editDelete")} onClick={() => onSaved(saved.filter((o) => o !== q))}>×</button>
            </li>
          ))}
        </ul>
        <div className="keep">
          <input aria-label={t("queryName")} placeholder={t("queryName")} value={name} autoComplete="off" onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), keep(false))} />
          <button type="button" disabled={!name.trim() || !good} onClick={() => keep(false)}>{t("dialogSave")}</button>
          <button type="button" disabled={!name.trim() || !good} title={t("queryLiveHint")} onClick={() => keep(true)}>{t("querySaveLive")}</button>
        </div>
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!!error || !text.trim()}>{t("editSelect")}</button></div>
      </form>
    </Dialog>
  );
}

/** Benzerini seçte türle birlikte eşleşmesi gerekenler. */
export function SimilarDialog({ onSelect, onClose }: { onSelect(by: Like[]): void; onClose(): void }) {
  const { similarBy } = useSettings();
  return (
    <Dialog title={t("similarTitle")} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        onClose();
        onSelect(similarBy);
      }}>
        <p className="hint">{t("similarHint")}</p>
        {LIKES.map((k) => <label key={k} className="check"><input type="checkbox" checked={similarBy.includes(k)} onChange={(e) => setSettings({ similarBy: LIKES.filter((o) => (o === k ? e.target.checked : similarBy.includes(o))) })} />{t(`like_${k}`)}</label>)}
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary">{t("editSelect")}</button></div>
      </form>
    </Dialog>
  );
}
