import { useEffect, useMemo, useRef, useState } from "react";
import { formatCount, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import { editFind, type FoundObject } from "./api";
import { search, type Command } from "./commands";
import { Icon } from "./icons";
import type { Layer } from "../drawing/wire";

/** Öbek başına gösterilen satır. */
const MOST = { commands: 8, layers: 5, objects: 6, settings: 5 };
type Group = keyof typeof MOST;
interface Row { group: Group; title: string; detail?: string; color?: number; keys?: string; on?: boolean; run(): void }

interface Props {
  open: boolean;
  onOpen(open: boolean): void;
  commands: Command[];
  /** ayarlar: çalışınca ayar penceresini o ayarda açar */
  settings: Command[];
  layers: readonly Layer[];
  onLayer(name: string): void;
  onObject(o: FoundObject): void;
}

/** Bütün işlerde, katmanlarda, nesnelerde ve ayarlarda arama (Ctrl+K). */
export function Palette({ open, onOpen, commands, settings, layers, onLayer, onObject }: Props) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [objects, setObjects] = useState<{ query: string; list: FoundObject[] }>({ query: "", list: [] });
  const input = useRef<HTMLInputElement>(null);
  const latest = useRef(onOpen);
  latest.current = onOpen;
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.key.toLowerCase() !== "k") return;
      e.preventDefault();
      latest.current(true);
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  useEffect(() => {
    if (!open) return;
    const from = document.activeElement as HTMLElement | null;
    input.current!.focus();
    // kapanırken temizlenir: açılışta temizlemek, hemen yazılan ilk harfleri silebilir
    return () => {
      setQuery("");
      setActive(0);
      from?.focus?.();
    };
  }, [open]);
  // nesneler çizimde aranır; liste komutları bekletmez
  useEffect(() => {
    const q = query.trim();
    if (!open || !q || !layers.length) return;
    let live = true;
    const wait = setTimeout(() => void editFind(q, MOST.objects).then((list) => live && setObjects({ query: q, list }), () => {}), 60);
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [open, query]);

  const rows = useMemo<Row[]>(() => {
    if (!open) return [];
    const of = (group: Group, list: Command[]) => search(list, query).filter((c) => !c.disabled).slice(0, MOST[group]).map((c): Row => ({ group, title: c.title, detail: c.hint, keys: c.keys, on: c.on, run: c.run }));
    const q = query.trim();
    if (!q) return of("commands", commands);
    const named = search(layers.map((l) => ({ title: l.name, run: () => onLayer(l.name) })), q).slice(0, MOST.layers);
    return [
      ...of("commands", commands),
      ...named.map((c): Row => {
        const l = layers.find((l) => l.name === c.title)!;
        return { group: "layers", title: c.title, detail: formatCount(l.count), color: l.color, run: c.run };
      }),
      ...(objects.query === q ? objects.list : []).map((o): Row => ({ group: "objects", title: o.name, detail: `${t(o.point ? "kind_Point" : "kind_Text")} · ${o.layer}`, run: () => onObject(o) })),
      ...of("settings", settings),
    ];
  }, [open, query, commands, settings, layers, objects]);
  if (!open) return null;
  const run = (r: Row | undefined) => {
    if (!r) return;
    onOpen(false);
    r.run();
  };
  const at = Math.min(active, rows.length - 1);
  return (
    <div className="veil palette" onPointerDown={(e) => e.target === e.currentTarget && onOpen(false)}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label={t("search")}>
        <label>
          <Icon name="search" size={14} width={2} />
          <input ref={input} role="combobox" aria-expanded={rows.length > 0} aria-controls="arama" aria-activedescendant={rows.length ? `arama-${at}` : undefined} aria-label={t("search")} placeholder={t("searchAll")} value={query} spellCheck={false} autoComplete="off"
            onChange={(e) => (setQuery(e.target.value), setActive(0))}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Escape") onOpen(false);
              else if (e.key === "Enter") run(rows[at]);
              else if (e.key === "ArrowDown") setActive(Math.min(at + 1, rows.length - 1));
              else if (e.key === "ArrowUp") setActive(Math.max(at - 1, 0));
              else return;
              e.preventDefault();
            }} />
          <kbd>Esc</kbd>
        </label>
        <div id="arama" role="listbox" aria-label={t("search")}>
          {rows.map((r, i) => (
            <div key={i} role="presentation">
              {r.group !== rows[i - 1]?.group && <h2 className="sec">{t(`search_${r.group}` as MessageKey)}</h2>}
              <button id={`arama-${i}`} role="option" aria-selected={i === at} tabIndex={-1} ref={(el) => void (i === at && el?.scrollIntoView({ block: "nearest" }))} onPointerMove={() => i !== at && setActive(i)} onClick={() => run(r)}>
                <span className="tick">{r.on ? "✓" : r.color !== undefined ? <i style={{ background: css(r.color) }} /> : null}</span>
                <span className="name">{r.title}</span>
                {r.detail && <small>{r.detail}</small>}
                {r.keys && <kbd>{r.keys}</kbd>}
              </button>
            </div>
          ))}
          {!rows.length && <p>{t("searchNone")}</p>}
        </div>
      </div>
    </div>
  );
}
