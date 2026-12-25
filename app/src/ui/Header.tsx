import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../i18n";
import type { Command, Menu } from "./commands";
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
  /** açılmış iç öbek */
  const [sub, setSub] = useState("");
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
              {m.items.flatMap((c) => (c && "sub" in c ? [c, ...(sub === c.title ? c.sub : [])] : [c])).map((c, k) =>
                !c ? <hr key={k} /> : "sub" in c ? (
                  <button key={k} role="menuitem" className="into" aria-expanded={sub === c.title} onClick={() => setSub(sub === c.title ? "" : c.title)}>
                    <span className="tick">{sub === c.title ? "▾" : "▸"}</span><span className="name">{c.title}</span>
                  </button>
                ) : (
                  <button key={k} role={c.on === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={c.on} disabled={c.disabled} title={c.hint} onClick={() => {
                    setOpen(-1);
                    c.run();
                  }}><Row c={c} /></button>
                ),
              )}
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}

export function Header({ menus, onSearch, children }: { menus: Menu[]; onSearch(): void; children: ReactNode }) {
  return (
    <header className="top">
      <div className="logo" aria-hidden="true">P</div>
      <strong>PegaXCad+</strong>
      <MenuBar menus={menus} />
      <div className="files">{children}</div>
      <button className="search" aria-label={t("search")} onClick={onSearch}>
        <Icon name="search" size={13} width={2} />
        <span className="name">{t("search")}</span>
        <kbd>Ctrl K</kbd>
      </button>
    </header>
  );
}
