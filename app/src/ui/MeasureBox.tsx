/** Ölçme sonuçları: çizimin üstünde duran küçük pencere, hesap makinesi ve hızlı ölç. */
import { useEffect, useRef, useState, type ReactNode } from "react";
import { formatCount, formatNumber, t, type MessageKey } from "../i18n";
import { evaluate } from "../calc";
import type { P2 } from "./api";
import { Icon } from "./icons";
import { useSettings } from "./settings";

export interface Measured {
  title: string;
  rows: [label: string, value: string][];
  /** nokta ya da kenar listesi; başlığıyla */
  table?: { head: string[]; rows: string[][] };
  /** hesap makinesine giden değerler */
  at?: P2;
  flat?: number;
  /** sonucu çizime yazar */
  write?(): void;
}

/** Panoya: satırlar sekmeyle ayrılır, tabloya olduğu gibi yapışır. */
const plain = (m: Measured) => [...m.rows.map((r) => r.join("\t")), ...(m.table ? ["", m.table.head.join("\t"), ...m.table.rows.map((r) => r.join("\t"))] : [])].join("\n");
export const copyText = async (text: string) => {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
};

function Float({ name, className = "", onClose, children }: { name: string; className?: string; onClose(): void; children: ReactNode }) {
  return (
    <section className={`floating ${className}`} role="region" aria-label={name} onKeyDown={(e) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      onClose();
    }}>
      <header><h2>{name}</h2><button aria-label={t("closePanel", name)} onClick={onClose}><Icon name="close" size={12} width={2} /></button></header>
      {children}
    </section>
  );
}

export function MeasureBox({ value: m, onClose }: { value: Measured; onClose(): void }) {
  const [copied, setCopied] = useState("");
  useEffect(() => setCopied(""), [m]);
  return (
    <Float name={m.title} className="measured" onClose={onClose}>
      <dl className="kv numbers">{m.rows.flatMap(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`}>{v}</dd>])}</dl>
      {m.table && (
        <div className="scroll"><table className="pt"><thead><tr>{m.table.head.map((h) => <th key={h}>{h}</th>)}</tr></thead>
          <tbody>{m.table.rows.slice(0, 200).map((r, i) => <tr key={i}>{r.map((v, k) => <td key={k}>{v}</td>)}</tr>)}</tbody></table></div>
      )}
      {m.table && m.table.rows.length > 200 && <p className="hint">{t("listMore", formatCount(m.table.rows.length - 200))}</p>}
      <div className="row">
        <button onClick={() => void copyText(plain(m)).then((ok) => setCopied(t(ok ? "measureCopied" : "measureNoClipboard")))}>{t("measureCopy")}</button>
        {m.write && <button className="primary" onClick={m.write}>{t("measureWrite")}</button>}
        <output role="status">{copied}</output>
      </div>
    </Float>
  );
}

/** İmlecin çevresi: dört yönde uzaklık, en yakın çizgi ve içinde durulan alan. */
export interface Nearby { at: P2; sides: (number | null)[]; near: { distance: number; at: P2; length: number } | null; area: number | null }

const UNITS = {
  length: { m: 1, cm: 0.01, mm: 0.001, km: 1000, ft: 0.3048, usft: 1200 / 3937, in: 0.0254, mi: 1609.344 },
  area: { "m²": 1, "dönüm": 1000, ha: 10_000, "km²": 1e6, "ft²": 0.3048 ** 2, acre: 4046.8564224 },
  angle: { grad: 1, "°": 1 / 0.9, rad: 200 / Math.PI },
} as const;
type Quantity = keyof typeof UNITS;

/** `pick`: çizimden değer ister; sonuç `picked` olarak gelir. */
export function Calculator({ picked, onPick, onSend, onClose }: { picked: { value: string; count: number } | null; onPick(what: "x" | "y" | "distance"): void; onSend(text: string): void; onClose(): void }) {
  const [text, setText] = useState("");
  const [past, setPast] = useState<[string, number][]>([]);
  const [kind, setKind] = useState<Quantity>("length");
  const [from, setFrom] = useState("m");
  const [to, setTo] = useState("cm");
  const box = useRef<HTMLInputElement>(null);
  const { digits } = useSettings();
  const value = evaluate(text);
  const good = text.trim() !== "" && Number.isFinite(value);
  const insert = (s: string) => {
    const at = box.current?.selectionStart ?? text.length;
    const end = box.current?.selectionEnd ?? at;
    setText(text.slice(0, at) + s + text.slice(end));
    requestAnimationFrame(() => (box.current?.focus(), box.current?.setSelectionRange(at + s.length, at + s.length)));
  };
  useEffect(() => {
    if (picked) insert(picked.value);
  }, [picked?.count]);
  useEffect(() => box.current?.focus(), []);
  const units = UNITS[kind] as Record<string, number>;
  const plain = (v: number) => String(Number(v.toPrecision(15)));
  const enter = () => {
    if (!good) return;
    setPast((l) => [[text, value] as [string, number], ...l].slice(0, 20));
    setText(plain(value));
  };
  return (
    <Float name={t("calculator")} className="calculator" onClose={onClose}>
      <input ref={box} className="mono" aria-label={t("calcInput")} value={text} placeholder="125.40 * 2 + 3/4" spellCheck={false} autoComplete="off" aria-invalid={text.trim() !== "" && !good} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => {
        if (e.key === "Escape") return;
        e.stopPropagation();
        if (e.key === "Enter") enter();
      }} />
      <output className="mono result" aria-label={t("calcResult")}>{good ? `= ${formatNumber(value, Math.max(digits, 4))}` : "–"}</output>
      <div className="keys">
        {["7", "8", "9", "/", "4", "5", "6", "*", "1", "2", "3", "-", "0", ".", "(", ")"].map((k) => <button key={k} onClick={() => insert(k)}>{k}</button>)}
        <button onClick={() => insert("+")}>+</button>
        <button onClick={() => (setText(""), box.current?.focus())}>C</button>
        <button className="primary two" onClick={enter}>=</button>
      </div>
      <div className="row">{(["x", "y", "distance"] as const).map((k) => <button key={k} title={t("calcPickHint")} onClick={() => onPick(k)}>{t(`calcPick_${k}` as MessageKey)}</button>)}</div>
      <div className="convert">
        <select aria-label={t("calcQuantity")} value={kind} onChange={(e) => {
          const k = e.target.value as Quantity;
          const all = Object.keys(UNITS[k]);
          (setKind(k), setFrom(all[0]), setTo(all[1]));
        }}>{(Object.keys(UNITS) as Quantity[]).map((k) => <option key={k} value={k}>{t(`calc_${k}` as MessageKey)}</option>)}</select>
        <select aria-label={t("calcFrom")} value={from} onChange={(e) => setFrom(e.target.value)}>{Object.keys(units).map((u) => <option key={u}>{u}</option>)}</select>→
        <select aria-label={t("calcTo")} value={to} onChange={(e) => setTo(e.target.value)}>{Object.keys(units).map((u) => <option key={u}>{u}</option>)}</select>
        <button disabled={!good} onClick={() => setText(plain((value * units[from]) / units[to]))}>{t("calcConvert")}</button>
      </div>
      <button className="primary" disabled={!good} title={t("calcSendHint")} onClick={() => onSend(plain(value))}>{t("calcSend")}</button>
      {past.length > 0 && <ul>{past.map(([s, v], i) => <li key={i}><button onClick={() => setText(s)}><span className="mono">{s}</span><output className="mono">{formatNumber(v, digits)}</output></button></li>)}</ul>}
    </Float>
  );
}
