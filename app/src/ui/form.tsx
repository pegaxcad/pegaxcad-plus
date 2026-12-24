/** Panellerin ortak alanları. */
import { useEffect, useState, type ReactNode } from "react";
import { formatExact, parseNumber } from "../i18n";

export function Field({ label, title, children }: { label: string; title?: string; children: ReactNode }) {
  return <label className="field" title={title}>{label}{children}</label>;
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
