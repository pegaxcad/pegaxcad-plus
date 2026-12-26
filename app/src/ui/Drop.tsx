import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { Item } from "./commands";
import { MenuItems, stepItem } from "./ContextMenu";
import { useDismiss } from "./Header";

interface Props {
  /** açtığı menünün adı */
  title: string;
  /** düğmenin okunan adı; yoksa içindeki yazı */
  label?: string;
  items: readonly Item[];
  className?: string;
  disabled?: boolean;
  tip?: string;
  children: ReactNode;
}
/** Menü açan düğme. Menü ekrana göre durur: kayan şeritte kesilmez, ekrandan taşmaz. */
export function Drop({ title, label, items, className, disabled, tip, children }: Props) {
  const [open, setOpen] = useState(false);
  const root = useDismiss(open, () => setOpen(false));
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ left: 0, top: 0, maxHeight: 0 });
  useLayoutEffect(() => {
    if (!open) return;
    const put = () => {
      const [b, m] = [button.current!.getBoundingClientRect(), menu.current!.getBoundingClientRect()];
      const top = b.bottom + 2;
      setPlace({ left: Math.max(4, Math.min(b.left, innerWidth - m.width - 4)), top, maxHeight: innerHeight - top - 8 });
    };
    put();
    // iç öbek açılınca genişlik değişir
    const size = new ResizeObserver(put);
    size.observe(menu.current!);
    addEventListener("resize", put);
    return () => (size.disconnect(), removeEventListener("resize", put));
  }, [open]);
  // odak menünün dışına düşse de Esc önce menüyü kapatır
  useEffect(() => {
    if (!open) return;
    const shut = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      button.current!.focus();
      setOpen(false);
    };
    addEventListener("keydown", shut, true);
    return () => removeEventListener("keydown", shut, true);
  }, [open]);
  const key = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!open) setOpen(true);
      else stepItem(menu.current!, e.key === "ArrowDown" ? 1 : -1);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <div className="drop" ref={root} onKeyDown={key}>
      <button ref={button} className={className} aria-haspopup="menu" aria-expanded={open} aria-label={label} data-tip={tip} disabled={disabled} onClick={() => setOpen(!open)}>{children}</button>
      {open && <div ref={menu} className="menu fixed" role="menu" aria-label={title} style={place}><MenuItems items={items} onDone={() => setOpen(false)} /></div>}
    </div>
  );
}
