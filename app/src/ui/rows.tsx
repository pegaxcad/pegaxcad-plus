/** Uzun listelerin yalnız görünen satırları çizilir. */
import { useEffect, useLayoutEffect, useMemo, useState } from "react";
import { formatCount, searchKey, t } from "../i18n";

/** Bundan kısa liste bütünüyle çizilir. */
export const ALL = 60;
/** Kaydırılırken boş kalmasın diye görünenin iki yanında çizilen satır. */
const SPARE = 10;
/** Süzgeç bu kadar (ms) değişmeyince yedek satırlar da çizilir; yazarken yalnız görünenler çizilir. */
const CALM = 120;

/** `ref` kaydırılan öğeye, `before` ve `after` (piksel) listenin çizilmeyen başına ve sonuna konur; `filter` listenin süzgecidir. */
export function useRows(count: number, height: number, filter = "") {
  const [box, ref] = useState<HTMLElement | null>(null);
  const [seen, setSeen] = useState({ first: 0, count: ALL });
  const [calm, setCalm] = useState({ filter, on: true });
  // süzgeç eskisine hemen dönse de yeniden beklenir
  if (calm.filter !== filter) setCalm({ filter, on: false });
  useEffect(() => {
    const timer = setTimeout(() => setCalm((c) => (c.on ? c : { ...c, on: true })), CALM);
    return () => clearTimeout(timer);
  }, [filter]);
  useLayoutEffect(() => {
    if (!box) return;
    const look = () => {
      const [first, count] = [Math.floor(box.scrollTop / height), Math.ceil(box.clientHeight / height) + 1];
      setSeen((s) => (s.first === first && s.count === count ? s : { first, count }));
    };
    look();
    box.addEventListener("scroll", look, { passive: true });
    const size = new ResizeObserver(look);
    size.observe(box);
    return () => (box.removeEventListener("scroll", look), size.disconnect());
  }, [box, height]);
  const spare = calm.on ? SPARE : 0;
  const top = Math.min(seen.first, Math.max(0, count - seen.count));
  const first = count <= ALL ? 0 : Math.max(0, top - spare);
  const last = count <= ALL ? count : Math.min(count, top + seen.count + spare);
  return { ref, first, last, before: first * height, after: (count - last) * height, reveal: (i: number) => {
    if (box && (i * height < box.scrollTop || (i + 1) * height > box.scrollTop + box.clientHeight - height)) box.scrollTop = Math.max(0, i * height - box.clientHeight / 2);
  } };
}

/** Ad süzgeci: virgülle ayrılmış kalıplardan biri. `*` yoksa adın içinde aranır, varsa bütün ad uymalıdır. */
export function nameFilter(text: string): (key: string) => boolean {
  const list = text.split(",").map((s) => searchKey(s.trim())).filter(Boolean).map((s) => {
    if (!s.includes("*")) return (k: string) => k.includes(s);
    const r = new RegExp(`^${s.split("*").map((p) => p.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*")}$`);
    return (k: string) => r.test(k);
  });
  return (k) => !list.length || list.some((f) => f(k));
}

const ROW = 24;
/** Aranabilir işaret listesi. */
export function Checks({ label, names, on, onChange }: { label: string; names: readonly string[]; on(name: string): boolean; onChange(name: string, on: boolean): void }) {
  const [text, setText] = useState("");
  const shown = useMemo(() => {
    const ok = nameFilter(text);
    return names.filter((n) => ok(searchKey(n)));
  }, [names, text]);
  const r = useRows(shown.length, ROW, text);
  return (
    <div className="checks" role="group" aria-label={label}>
      {names.length > 12 && <input placeholder={t("layersSearch")} aria-label={t("layersSearch")} value={text} onChange={(e) => setText(e.target.value)} />}
      <ul ref={r.ref}>
        <li style={{ height: r.before }} />
        {shown.slice(r.first, r.last).map((n) => <li key={n} style={{ height: ROW }}><label title={n}><input type="checkbox" checked={on(n)} onChange={(e) => onChange(n, e.target.checked)} /><span className="name">{n}</span></label></li>)}
        <li style={{ height: r.after }} />
      </ul>
      {names.length > 12 && <small>{t("layersCount", formatCount(shown.length))}</small>}
    </div>
  );
}
