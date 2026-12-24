import { useEffect, useMemo, useRef, useState } from "react";
import { searchKey, t } from "../i18n";
import type { Crs } from "./api";

/** Listede bir kerede gösterilen en çok satır. */
const LIMIT = 100;

export function CrsPicker({ list, epsg, onChange }: { list: Crs[]; epsg: number; onChange(epsg: number): void }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const root = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const items = useRef<HTMLUListElement>(null);
  const keys = useMemo(() => list.map((c) => searchKey(c.join(" "))), [list]);
  const found = useMemo(() => {
    const words = searchKey(query).split(/\s+/).filter(Boolean);
    return list.filter((_, i) => words.every((w) => keys[i].includes(w)));
  }, [list, keys, query]);
  const shown = found.slice(0, LIMIT);

  const close = () => {
    setOpen(false);
    setQuery("");
    setActive(0);
  };
  const choose = (c: Crs | undefined) => {
    if (!c) return;
    onChange(c[0]);
    close();
    button.current?.focus();
  };

  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => !root.current!.contains(e.target as Node) && close();
    addEventListener("pointerdown", outside, true);
    return () => removeEventListener("pointerdown", outside, true);
  }, [open]);
  useEffect(() => {
    // gövde süslü ayraçta: scrollIntoView yeni tarayıcılarda Promise döndürür, React onu temizleme işlevi sanır
    items.current?.children[active]?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const onKey = (e: React.KeyboardEvent) => {
    e.stopPropagation(); // Home çizimi değil metni ilgilendirir
    if (e.key === "Escape") {
      close();
      button.current?.focus();
    } else if (e.key === "Enter") choose(shown[active]);
    else if (e.key === "ArrowDown") setActive(Math.min(active + 1, shown.length - 1));
    else if (e.key === "ArrowUp") setActive(Math.max(active - 1, 0));
    else return;
    e.preventDefault();
  };

  const name = list.find((c) => c[0] === epsg)?.[1] ?? `EPSG:${epsg}`;
  return (
    <span className="crs" ref={root}>
      <button ref={button} title={t("crsTitle")} aria-label={`${t("crs")}: ${name}`} aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>
        {name}
      </button>
      {open && (
        <div className="picker" onKeyDown={onKey}>
          <input
            autoFocus
            role="combobox"
            aria-expanded
            aria-controls="crs-list"
            aria-activedescendant={shown[active] && `crs-${shown[active][0]}`}
            aria-label={t("crsSearch")}
            placeholder={t("crsSearch")}
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActive(0);
            }}
          />
          <ul ref={items} id="crs-list" role="listbox" aria-label={t("crs")}>
            {shown.map((c, i) => (
              <li key={c[0]} id={`crs-${c[0]}`} role="option" aria-selected={c[0] === epsg} className={i === active ? "active" : ""} onClick={() => choose(c)}>
                <span className="name">{c[1]}</span>
                <small>{c[2] && `${c[2]} · `}{c[0]}</small>
              </li>
            ))}
          </ul>
          {found.length !== shown.length && <p>{t("crsMore", found.length - shown.length)}</p>}
          {!found.length && <p>{t("crsNone")}</p>}
        </div>
      )}
    </span>
  );
}
