import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { t } from "../i18n";
import type { Command, Menu } from "./commands";
import { MenuItems, stepItem } from "./ContextMenu";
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
  const key = (e: KeyboardEvent) => {
    const at = open >= 0 ? open : menus.findIndex((_, i) => top(i) === document.activeElement);
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") show(at + (e.key === "ArrowRight" ? 1 : -1));
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (open < 0) setOpen(at);
      else stepItem(root.current!, e.key === "ArrowDown" ? 1 : -1);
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
              <MenuItems key={i} items={m.items} onDone={() => setOpen(-1)} />
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}

export function Header({ menus, search, quick, children }: { menus: Menu[]; /** hızlı erişim çubuğu */ quick: readonly Command[]; search: Command; children: ReactNode }) {
  return (
    <header className="top">
      <div className="logo" aria-hidden="true">P</div>
      <strong>PegaXCad+</strong>
      <MenuBar menus={menus} />
      {quick.length > 0 && (
        <div className="quickbar" role="toolbar" aria-label={t("quickBar")}>
          {quick.map((c) => <button key={c.id} data-command={c.id} aria-label={c.title} title={[c.title, c.keys?.split(" ")[0]].filter(Boolean).join(" · ")} aria-pressed={c.on} disabled={c.disabled} onClick={c.run}>{c.icon ? <Icon name={c.icon} size={15} /> : c.title.replace(/…$/, "")}</button>)}
        </div>
      )}
      <div className="files">{children}</div>
      <button className="search" data-command={search.id} aria-label={t("search")} onClick={search.run}>
        <Icon name="search" size={13} width={2} />
        <span className="name">{t("search")}</span>
        <kbd>{search.keys?.split(" ")[0].replaceAll("+", " ")}</kbd>
      </button>
    </header>
  );
}
