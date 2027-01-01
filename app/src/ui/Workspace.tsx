/** Tasarımdaki tam ekran hesap ekranlarının ortak çerçevesi ve parçaları. */
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { formatCount, formatNumber, parseNumber, t } from "../i18n";
import { errorText, fileName, pickPdfPath, siteShapes, writeReport, type Area, type ClosedShape, type Message, type P2, type ReportBlock } from "./api";
import { Logo } from "./Header";
import { withUnit } from "./units";

export interface SpaceProps {
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  /** çizimin ve arazi hesabının numarası: değişince hesap yenilenir */
  revision: string;
  onClose(): void;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
  /** arazi paneli: zemin seçmek için */
  onTerrain(): void;
}

function useEscape(onClose: () => void) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // yazılan alan önce bırakılır, sonraki Esc pencereyi kapatır
      if (e.target instanceof HTMLInputElement && !/^(range|checkbox|radio)$/.test(e.target.type)) e.target.blur();
      else onClose();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, [onClose]);
}

export function Workspace({ className = "", name, crumbs, badge, tabs, actions, left, right, children, leftLabel, rightLabel, wide, onClose }: {
  className?: string; name: string; crumbs: ReactNode[]; badge?: string; tabs?: ReactNode; actions: ReactNode; left: ReactNode; right: ReactNode; children: ReactNode; leftLabel: string; rightLabel?: string; wide?: boolean; onClose(): void;
}) {
  useEscape(onClose);
  // yol ve altyapı kendi başına ekrandır; ötekiler ortada duran penceredir
  const screen = className === "road" || className === "utility";
  return (
    <div className={`space ${className}${screen ? "" : " framed"}`} role={screen ? "region" : "dialog"} aria-label={name}>
      <header className="top">
        {screen && <Logo />}
        <strong>{name}</strong>
        <div className="crumbs">{crumbs.map((c, i) => <span key={i}>{i > 0 && " › "}{c}</span>)}</div>
        {tabs}
        {badge && <span className="badge">{badge}</span>}
        <div className="acts"><button onClick={onClose}>{t("spaceBack")}</button>{actions}</div>
      </header>
      <aside className="left" aria-label={leftLabel}>{left}</aside>
      <div className="middle">{children}</div>
      <aside className={wide ? "right wide" : "right"} aria-label={rightLabel ?? t("spaceResults")}>{right}</aside>
    </div>
  );
}

/** Tasarımdaki tam ekran sayfa (Katmanlar, içe aktarma): üstte adı, altında sayfanın kendi bölümleri. */
export function Page({ className, name, crumb, back, onClose, children }: { className: string; name: string; crumb: string; back: string; onClose(): void; children: ReactNode }) {
  useEscape(onClose);
  return (
    <div className={`space page framed ${className}`} role="dialog" aria-label={name}>
      <header className="top">
        <strong>{name}</strong>
        <div className="crumbs">{crumb}</div>
        <div className="acts"><button onClick={onClose}>{back}</button></div>
      </header>
      {children}
    </div>
  );
}

export const Sec = ({ children }: { children: ReactNode }) => <h2 className="sec">{children}</h2>;
/** Ad – değer satırları; boş satır atlanır. */
export const Facts = ({ rows }: { rows: ([string, ReactNode, string?] | false)[] }) => (
  <dl className="kv numbers">{rows.map((r) => r && [<dt key={r[0]}>{r[0]}</dt>, <dd key={`${r[0]}=`} className={r[2]}>{r[1]}</dd>])}</dl>
);
export const Total = ({ kind, label, value, unit, note }: { kind: "cut" | "fill"; label: string; value: string; unit?: string; note?: string }) => (
  <div className={`total ${kind}`}><span>{label}</span><b>{value}</b>{unit && <small>{unit}</small>}{note && <small>{note}</small>}</div>
);
export const Notice = ({ kind, title, children }: { kind: "good" | "care" | "alert" | "note"; title: string; children?: ReactNode }) => (
  <div className={`notes ${kind}`} role={kind === "alert" ? "alert" : undefined}>{title}{children && <p>{children}</p>}</div>
);

/** Sürgü ve elle yazılabilen değeri. Sürgünün uçları (`min`, `max`) önerilen aralıktır; yazılan değer `low`–`high` içinde kalır. */
export function Slide({ label, value, unit, digits, min, max, step, low = min, high = max, sign, onChange, onDone }: {
  /** değerin önündeki im */
  sign?: string;
  label: string; value: number; unit: string; digits: number; min: number; max: number; step: number; low?: number; high?: number; onChange(v: number): void; onDone?(): void;
}) {
  const id = useId();
  const [text, setText] = useState<string | null>(null);
  const box = useRef<HTMLInputElement>(null);
  // kutudayken hesap bitip değer değişirse seçim kalkar, yazılan sayı eskisinin sonuna eklenirdi
  useLayoutEffect(() => {
    if (text === null && box.current === document.activeElement) box.current?.select();
  }, [value]);
  const read = (s: string) => {
    const v = parseNumber(s.replace(/\s/g, ""));
    return v !== null && v >= low && v <= high ? v : null;
  };
  const leave = () => {
    const v = text === null ? null : read(text);
    setText(null);
    if (v !== null && v !== value) onChange(v);
  };
  return (
    <div className="slide">
      <div>
        <label htmlFor={id}>{label}</label>
        <span>
          {sign}<input ref={box} className="exact" aria-label={t("spaceExact", label)} inputMode="decimal" value={text ?? formatNumber(value, digits)} size={Math.max(sign ? 1 : 4, (text ?? formatNumber(value, digits)).length)} aria-invalid={text !== null && read(text) === null}
            onFocus={(e) => e.target.select()} onChange={(e) => setText(e.target.value)} onBlur={leave} onKeyDown={(e) => {
              if (e.key === "Enter") leave();
              if (e.key === "Escape") setText(null);
            }} />
          {unit && ` ${unit}`}
        </span>
      </div>
      <input id={id} type="range" min={Math.min(min, value)} max={Math.max(max, value)} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} onPointerUp={onDone} onKeyUp={onDone} />
    </div>
  );
}
/** Şev eğimi, yatay : 1. */
export function Ratio({ label, value, list, onChange }: { label: string; value: number; list: readonly number[]; onChange(v: number): void }) {
  const all = list.includes(value) ? list : [...list, value].sort((a, b) => a - b);
  return (
    <label className="line">{label}
      <select value={value} onChange={(e) => onChange(Number(e.target.value))}>{all.map((v) => <option key={v} value={v}>{v} : 1</option>)}</select>
    </label>
  );
}

export const areaText = (v: number, digits = 2) => withUnit("area", v, digits);
const same = (a: Area, b: Area) => JSON.stringify(a.ring) === JSON.stringify(b.ring);

/** Çizimdeki kapalı çizgilerden biri. */
export function ShapePick({ label, shapes, value, none, onChange }: { label: string; shapes: readonly ClosedShape[]; value: Area; none?: string; onChange(a: Area): void }) {
  const at = shapes.findIndex((s) => same(s, value));
  return (
    <select className="shape" aria-label={label} value={at < 0 ? (value.ring.length ? "own" : "") : at} onChange={(e) => {
      const s = shapes[Number(e.target.value)];
      onChange(e.target.value === "" || !s ? { name: "", ring: [] } : { name: s.name, ring: s.ring });
    }}>
      <option value="">{none ?? t("spaceChoose")}</option>
      {at < 0 && value.ring.length > 0 && <option value="own">{value.name || t("spaceOwn")}</option>}
      {shapes.map((s, i) => <option key={i} value={i}>{`${s.name || s.layer} · ${s.name ? `${s.layer} · ` : ""}${areaText(s.area, 0)}`}</option>)}
    </select>
  );
}

export function useShapes(revision: string): { shapes: ClosedShape[]; more: boolean } {
  const [found, setFound] = useState<{ shapes: ClosedShape[]; more: boolean }>({ shapes: [], more: false });
  useEffect(() => {
    let live = true;
    siteShapes().then((r) => live && setFound(r), () => {});
    return () => void (live = false);
  }, [revision]);
  return found;
}
/** Noktayı içeren en küçük şekil. */
export function shapeAt<T extends { ring: P2[] }>(shapes: readonly T[], [x, y]: P2): T | null {
  const inside = (r: P2[]) => r.reduce((on, a, i) => {
    const b = r[(i + 1) % r.length];
    return a[1] > y !== b[1] > y && x < a[0] + ((y - a[1]) / (b[1] - a[1])) * (b[0] - a[0]) ? !on : on;
  }, false);
  const size = (r: P2[]) => Math.abs(r.reduce((s, a, i) => s + (a[0] - r[0][0]) * (r[(i + 1) % r.length][1] - r[0][1]) - (r[(i + 1) % r.length][0] - r[0][0]) * (a[1] - r[0][1]), 0));
  return shapes.filter((s) => inside(s.ring)).reduce<T | null>((b, s) => (!b || size(s.ring) < size(b.ring) ? s : b), null);
}

/** Son girdinin sonucu: hesap sürerken gelen istekler tek isteğe iner; eski sonuç yenisi gelene kadar ekranda kalır. */
export function useLatest<T>(key: string | null, run: () => Promise<T>): { result: T | null; fault: string; code: string; busy: boolean } {
  const [state, setState] = useState({ result: null as T | null, fault: "", code: "", busy: false });
  const c = useRef({ wanted: key, run, running: false, live: true }).current;
  Object.assign(c, { wanted: key, run });
  const loop = useCallback(async () => {
    if (c.running) return;
    c.running = true;
    setState((s) => ({ ...s, busy: true }));
    for (;;) {
      const key = c.wanted;
      const next = key === null ? { result: null, fault: "", code: "" } : await c.run().then((result) => ({ result, fault: "", code: "" }), (e) => ({ result: null, fault: errorText(e), code: String((e as { code?: string })?.code ?? "") }));
      if (!c.live) break;
      if (key !== c.wanted) {
        if (next.result) setState({ ...next, busy: true });
        continue;
      }
      setState({ ...next, busy: false });
      break;
    }
    c.running = false;
  }, []);
  useEffect(() => void loop(), [key]);
  useEffect(() => {
    c.live = true;
    return () => void (c.live = false);
  }, []);
  return state;
}

/** Zemin yoksa ya da hesap olmadıysa ortada duran açıklama. */
export function Trouble({ fault, code, onTerrain }: { fault: string; code: string; onTerrain(): void }) {
  if (!fault) return null;
  return (
    <div className="trouble" role="alert">
      <p>{fault}</p>
      {["site_no_ground", "site_reference"].includes(code) && <button className="primary" onClick={onTerrain}>{t("spaceTerrain")}</button>}
    </div>
  );
}

/** Düğmelerin işi: süren iş, hata ve bitiş iletisi. */
export function useActs(title: string, onMessage: (m: Message | null) => void): [boolean, (f: () => Promise<Message | null>) => void] {
  const [busy, setBusy] = useState(false);
  return [busy, (f) => {
    setBusy(true);
    onMessage(null);
    f().then(onMessage, (e) => onMessage({ kind: "error", title, text: errorText(e) })).finally(() => setBusy(false));
  }];
}
export async function saveReport(path: string, suffix: string, title: string, blocks: ReportBlock[]): Promise<Message | null> {
  const file = await pickPdfPath(path, suffix);
  if (!file) return null;
  await writeReport(file, { title, subtitle: [fileName(path), new Date().toLocaleDateString()].filter(Boolean).join(" · "), footer: t("reportFooter"), blocks });
  return { kind: "done", title: t("saved", fileName(file)), text: t("reportDone") };
}
export const signed = (v: number, digits: number) => (v < 0 ? "−" : "+") + formatNumber(Math.abs(v), digits);
export const count = formatCount;

export const lerp = (a: readonly number[], b: readonly number[], f: number) => a.map((v, i) => v + (b[i] - v) * f);
/** Bütün noktaları saran kutu, kenarında payla. */
export function boxOf(rings: readonly (readonly P2[])[], pad = 0.06): [number, number, number, number] | null {
  const p = rings.flat();
  if (!p.length) return null;
  const [xs, ys] = [p.map((q) => q[0]), p.map((q) => q[1])];
  const b = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  const m = pad * Math.max(b[2] - b[0], b[3] - b[1], 1);
  return [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
}
export const middle = (r: readonly P2[]): P2 => {
  const b = boxOf([r], 0)!;
  return [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
};
/** Dik köşeli dörtgenin kenarları; değilse null. */
export function sidesOf(r: readonly P2[]): P2 | null {
  if (r.length !== 4) return null;
  const d = r.map((p, i): P2 => [r[(i + 1) % 4][0] - p[0], r[(i + 1) % 4][1] - p[1]]);
  const l = d.map((v) => Math.hypot(...v));
  const square = d.every((v, i) => Math.abs(v[0] * d[(i + 1) % 4][0] + v[1] * d[(i + 1) % 4][1]) < 1e-3 * l[i] * l[(i + 1) % 4]);
  return square ? [Math.max(l[0], l[1]), Math.min(l[0], l[1])] : null;
}
