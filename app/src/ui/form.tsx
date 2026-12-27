/** Panellerin ortak alanları. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { formatExact, locale, parseNumber, t } from "../i18n";
import { Icon } from "./icons";

/** Panelin başlığı ve kapatma düğmesi. */
export function PanelHead({ title, onClose, children }: { title: string; onClose(): void; children?: ReactNode }) {
  return (
    <div className="panelhead">
      <h2 className="sec">{title}{children}</h2>
      <button aria-label={t("closePanel", title)} title={t("closePanel", title)} onClick={onClose}><Icon name="kapat" /></button>
    </div>
  );
}

export function Field({ label, title, children }: { label: string; title?: string; children: ReactNode }) {
  return <label className="field" title={title}>{label}{children}</label>;
}

/** Yazılan değer, alandan çıkınca ya da Enter'la uygulanır. `value` null: seçilenler ayrı değer taşır. */
export function Cell({ label, value, suffix = "", none, disabled, ok = () => true, onChange }: { label: string; value: string | null; suffix?: string; /** değer yokken gösterilen */ none?: string; disabled?: boolean; ok?(v: string): boolean; onChange(v: string): void }) {
  const [text, setText] = useState<string | null>(null);
  const dropped = useRef(false);
  const plain = (s: string) => s.replace(suffix, "").trim();
  const bad = text !== null && !(value === null && !text) && !ok(plain(text));
  return <input className="cell" aria-label={label} title={value ?? undefined} placeholder={value === null ? (none ?? t("editMixed")) : undefined} disabled={disabled} aria-invalid={bad} value={text ?? (value === null ? "" : `${value}${suffix}`)} onFocus={() => ((dropped.current = false), setText(value ?? ""))} onChange={(e) => setText(e.target.value)}
    onBlur={() => (!dropped.current && text !== null && !bad && plain(text) !== (value ?? "") && onChange(plain(text)), setText(null))} onKeyDown={(e) => {
      if (e.key === "Enter") e.preventDefault(), e.currentTarget.blur();
      if (e.key !== "Escape") return;
      e.stopPropagation();
      dropped.current = true;
      e.currentTarget.blur();
    }} />;
}

export function Text({ label, value, placeholder, onChange }: { label: string; value: string; placeholder?: string; onChange(v: string): void }) {
  return <Field label={label}><input value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} /></Field>;
}

export function Check({ label, title, value, disabled, onChange }: { label: string; title?: string; value: boolean; disabled?: boolean; onChange(v: boolean): void }) {
  return <label className="check" title={title}><input type="checkbox" checked={value} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />{label}</label>;
}

/** Seçenekler: değer → ad. */
export function Choice<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: readonly (readonly [T, string])[]; onChange(v: T): void }) {
  return (
    <Field label={label}>
      <select value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map(([v, name]) => <option key={v} value={v}>{name}</option>)}
      </select>
    </Field>
  );
}

interface NumberProps {
  label: string;
  title?: string;
  value: number | null;
  /** uçlar dahil */
  min?: number;
  max?: number;
  /** boş bırakılabilir; boşken gösterilen öneri */
  hint?: string;
  /** açılan öneriler */
  list?: readonly number[];
  onChange(v: number | null): void;
}
/** Sayı alanı: yalnız geçerli değer dışarı verilir; geçersiz yazı işaretlenir, alandan çıkınca son geçerli değere döner. */
export function Num({ label, title, value, min = -Infinity, max = Infinity, hint, list, onChange }: NumberProps) {
  const [text, setText] = useState(formatExact(value));
  const read = (s: string) => {
    const v = parseNumber(s);
    return v === null ? (hint === undefined ? NaN : null) : v >= min && v <= max ? v : NaN;
  };
  useEffect(() => {
    if (!Object.is(read(text), value)) setText(formatExact(value));
  }, [value]);
  const id = list && `oneri-${label}`;
  return (
    <Field label={label} title={title}>
      <input value={text} placeholder={hint} list={id} aria-invalid={Number.isNaN(read(text))} onBlur={() => setText(formatExact(value))}
        onChange={(e) => {
          setText(e.target.value);
          const v = read(e.target.value);
          if (!Number.isNaN(v) && v !== value) onChange(v);
        }} />
      {list && <datalist id={id}>{list.map((n) => <option key={n} value={n} />)}</datalist>}
    </Field>
  );
}

/** Panelin fareyi beklediğini bildirir; beklemeyen panel açıkken plan seçim ve çizimindir. */
export type OnHold = (cancel: (() => void) | null) => void;
export function useHold(on: boolean, cancel: () => void, onHold: OnHold) {
  const latest = useRef(cancel);
  latest.current = cancel;
  useEffect(() => {
    if (!on) return;
    onHold(() => latest.current());
    return () => onHold(null);
  }, [on]);
}

/** `onPick`: satır tıklanabilir. */
export function Table({ head, rows, warn, onPick }: { head: string[]; rows: ReactNode[][]; warn?(i: number): boolean; onPick?(i: number): void }) {
  return (
    <div className="grid">
      <table>
        <thead><tr>{head.map((h, i) => <th key={i}>{h}</th>)}</tr></thead>
        <tbody>{rows.map((r, i) => <tr key={i} className={[warn?.(i) && "warn", onPick && "pick"].filter(Boolean).join(" ") || undefined} onClick={onPick && (() => onPick(i))}>{r.map((c, k) => <td key={k}>{c}</td>)}</tr>)}</tbody>
      </table>
    </div>
  );
}

/** dosyaya yazılan ayraç: virgüllü ondalıkta noktalı virgül */
const separator = () => (locale === "tr" ? ";" : ",");
export const csv = (rows: (string | number | null)[][], SEP = separator()) =>
  rows.map((r) => r.map((c) => (c === null ? "" : typeof c === "number" ? String(c) : /[";,\n]/.test(c) && (c.includes(SEP) || /["\n]/.test(c)) ? `"${c.replaceAll('"', '""')}"` : c)).join(SEP)).join("\r\n") + "\r\n";

/** `0xRRGGBB` → `#rrggbb` */
export const hex = (c: number) => `#${c.toString(16).padStart(6, "0")}`;
