import { useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Command, Item } from "./commands";
import { useDismiss } from "./Header";
import { Icon } from "./icons";

const Row = ({ c }: { c: Command }) => (
  <>
    <span className="tick" aria-hidden="true">{c.on ? "✓" : ""}</span>
    {c.icon ? <Icon name={c.icon} /> : <span className="ico" />}
    <span className="name">{c.title}</span>
    {c.keys && <kbd>{c.keys.split(" ")[0]}</kbd>}
  </>
);
/** Menünün satırları; iç öbek yerinde açılır. */
export function MenuItems({ items, onDone }: { items: readonly Item[]; onDone(): void }) {
  const [sub, setSub] = useState("");
  return items.flatMap((c): Item[] => (c && "sub" in c ? [c, ...(sub === c.title ? c.sub : [])] : [c])).map((c, k) =>
    !c ? <hr key={k} /> : "sub" in c ? (
      <button key={k} role="menuitem" className="into" aria-expanded={sub === c.title} onClick={() => setSub(sub === c.title ? "" : c.title)}>
        <span className="tick" aria-hidden="true">{sub === c.title ? "▾" : "▸"}</span><span className="name">{c.title}</span>
      </button>
    ) : (
      <button key={k} role={c.on === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={c.on} data-command={c.id} disabled={c.disabled} title={c.hint} onClick={() => {
        onDone();
        c.run();
      }}><Row c={c} /></button>
    ),
  );
}
/** Ok tuşlarının gezdiği sıradaki satır. */
export function stepItem(root: HTMLElement, d: 1 | -1) {
  const items = [...root.querySelectorAll<HTMLButtonElement>("[role^=menuitem]:enabled:not([aria-haspopup])")];
  const at = items.indexOf(document.activeElement as HTMLButtonElement);
  if (items.length) items[(at + d + items.length + (d < 0 && at < 0 ? 1 : 0)) % items.length].focus();
}

export interface MenuAt { x: number; y: number; title: string; items: Item[] }
/** Sağ tık menüsü: imlecin yanında açılır, ekrandan taşmaz. */
export function ContextMenu({ at, onClose }: { at: MenuAt; onClose(): void }) {
  const root = useDismiss(true, onClose);
  const from = useRef(document.activeElement as HTMLElement | null);
  const [place, setPlace] = useState({ left: at.x, top: at.y });
  useLayoutEffect(() => {
    const put = () => {
      const r = root.current!.getBoundingClientRect();
      setPlace({ left: Math.max(0, Math.min(at.x, innerWidth - r.width - 4)), top: Math.max(0, Math.min(at.y, innerHeight - r.height - 4)) });
    };
    put();
    root.current!.focus();
    const size = new ResizeObserver(put);
    size.observe(root.current!);
    return () => size.disconnect();
  }, [at]);
  const done = () => {
    from.current?.focus?.();
    onClose();
  };
  const key = (e: KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Escape") done();
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") stepItem(root.current!, e.key === "ArrowDown" ? 1 : -1);
    else return;
    e.preventDefault();
  };
  return (
    <div ref={root} className="menu context" role="menu" aria-label={at.title} tabIndex={-1} style={place} onKeyDown={key} onContextMenu={(e) => e.preventDefault()}>
      <MenuItems items={at.items} onDone={done} />
    </div>
  );
}
