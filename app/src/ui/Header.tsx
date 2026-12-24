import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../i18n";
import { search, type Command, type Menu } from "./commands";
import { Icon } from "./icons";

/** Dışına basılınca ya da Escape'te kapanır. */
export function useDismiss(open: boolean, close: () => void) {
  const root = useRef<HTMLDivElement>(null);
  const latest = useRef(close);
  latest.current = close;
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => !root.current?.contains(e.target as Node) && latest.current();
    addEventListener("pointerdown", outside, true);
    return () => removeEventListener("pointerdown", outside, true);
  }, [open]);
  return root;
}

const Row = ({ c }: { c: Command }) => (
  <>
    <span className="tick">{c.on ? "✓" : ""}</span>
    <span className="name">{c.title}</span>
    {c.keys && <kbd>{c.keys}</kbd>}
  </>
);

/** Üst menü: ok tuşlarıyla gezilir; biri açıkken üstüne gelinen açılır. */
function MenuBar({ menus }: { menus: Menu[] }) {
  const [open, setOpen] = useState(-1);
  const root = useDismiss(open >= 0, () => setOpen(-1));
  const top = (i: number) => root.current!.querySelectorAll<HTMLButtonElement>("[aria-haspopup]")[(i + menus.length) % menus.length];
  const show = (i: number) => {
    const k = (i + menus.length) % menus.length;
    setOpen(k);
    top(k).focus();
  };
  const step = (d: 1 | -1) => {
    const items = [...root.current!.querySelectorAll<HTMLButtonElement>("[role^=menuitem]:enabled:not([aria-haspopup])")];
    if (items.length) items[(items.indexOf(document.activeElement as HTMLButtonElement) + d + items.length + (d < 0 && !items.includes(document.activeElement as HTMLButtonElement) ? 1 : 0)) % items.length].focus();
  };
  const key = (e: KeyboardEvent) => {
    const at = open >= 0 ? open : menus.findIndex((_, i) => top(i) === document.activeElement);
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") show(at + (e.key === "ArrowRight" ? 1 : -1));
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (open < 0) setOpen(at);
      else step(e.key === "ArrowDown" ? 1 : -1);
    } else if (e.key === "Escape" && open >= 0) {
      top(open).focus();
      setOpen(-1);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <nav aria-label={t("menu")} role="menubar" ref={root as never} onKeyDown={key}>
      {menus.map((m, i) => (
        <div key={m.title}>
          <button role="menuitem" aria-haspopup="menu" aria-expanded={open === i} onClick={() => setOpen(open === i ? -1 : i)} onPointerEnter={() => open >= 0 && open !== i && show(i)}>{m.title}</button>
          {open === i && (
            <div className="menu" role="menu" aria-label={m.title}>
              {m.items.map((c, k) =>
                c ? (
                  <button key={k} role={c.on === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={c.on} disabled={c.disabled} title={c.hint} onClick={() => {
                    setOpen(-1);
                    c.run();
                  }}><Row c={c} /></button>
                ) : <hr key={k} />,
              )}
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}

/** Bütün işlerde arama (Ctrl+K). */
function Search({ all }: { all: Command[] }) {
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const root = useDismiss(open, () => setOpen(false));
  const found = useMemo(() => (open ? search(all, query).filter((c) => !c.disabled).slice(0, 12) : []), [open, all, query]);
  const run = (c: Command | undefined) => {
    if (!c) return;
    setOpen(false);
    setQuery("");
    input.current!.blur();
    c.run();
  };
  useEffect(() => {
    const key = (e: globalThis.KeyboardEvent) => {
      if (!e.ctrlKey || e.key.toLowerCase() !== "k") return;
      e.preventDefault();
      input.current!.focus();
      input.current!.select();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  return (
    <div className="search" ref={root}>
      <label>
        <Icon name="search" size={13} width={2} />
        <input ref={input} role="combobox" aria-expanded={open} aria-controls="arama" aria-label={t("search")} placeholder={t("search")} value={query}
          onFocus={() => (setOpen(true), setActive(0))}
          onChange={(e) => (setQuery(e.target.value), setActive(0), setOpen(true))}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Escape") (setOpen(false), input.current!.blur());
            else if (e.key === "Enter") run(found[active]);
            else if (e.key === "ArrowDown") setActive(Math.min(active + 1, found.length - 1));
            else if (e.key === "ArrowUp") setActive(Math.max(active - 1, 0));
            else return;
            e.preventDefault();
          }} />
        <kbd>Ctrl K</kbd>
      </label>
      {open && (
        <div className="menu" id="arama" role="listbox" aria-label={t("search")}>
          {found.map((c, i) => (
            <button key={i} role="option" aria-selected={i === active} tabIndex={-1} onPointerEnter={() => setActive(i)} onClick={() => run(c)}><Row c={c} /></button>
          ))}
          {!found.length && <p>{t("searchNone")}</p>}
        </div>
      )}
    </div>
  );
}

export function Header({ menus, commands, children }: { menus: Menu[]; commands: Command[]; children: ReactNode }) {
  return (
    <header className="top">
      <div className="logo" aria-hidden="true">P</div>
      <strong>PegaXCad+</strong>
      <MenuBar menus={menus} />
      <div className="files">{children}</div>
      <Search all={commands} />
    </header>
  );
}
