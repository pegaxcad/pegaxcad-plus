import { useEffect, useState } from "react";
import { t } from "../i18n";
import type { Command } from "./commands";
import { Icon } from "./icons";

/** Üstünde bu kadar durunca açılır, ms. */
const DELAY = 500;
interface At { x: number; y: number; id: string; text: string }

/** Başlık ve şerit düğmelerinin ipucu: simge, ad, kısayol, açıklama. `data-tip` komutun kimliği ya da düz yazıdır. */
export function Tips({ find }: { find(id: string): Command | undefined }) {
  const [at, setAt] = useState<At | null>(null);
  useEffect(() => {
    let on: Element | null = null;
    let timer = 0;
    const leave = () => {
      clearTimeout(timer);
      on = null;
      setAt(null);
    };
    const over = (e: PointerEvent) => {
      const next = e.target instanceof Element ? e.target.closest("[data-tip]") : null;
      if (next === on) return;
      leave();
      if (!next) return;
      on = next;
      timer = window.setTimeout(() => {
        // `display: contents` olanın kutusu yoktur
        const r = [next, next.firstElementChild ?? next].map((e) => e.getBoundingClientRect()).find((r) => r.width) ?? next.getBoundingClientRect();
        if (next.isConnected) setAt({ x: r.left, y: r.bottom + 6, id: (next as HTMLElement).dataset.tip!, text: (next as HTMLElement).dataset.tipText ?? "" });
      }, DELAY);
    };
    document.addEventListener("pointerover", over);
    document.addEventListener("pointerdown", leave, true);
    document.addEventListener("keydown", leave, true);
    document.documentElement.addEventListener("pointerleave", leave);
    return () => {
      leave();
      document.removeEventListener("pointerover", over);
      document.removeEventListener("pointerdown", leave, true);
      document.removeEventListener("keydown", leave, true);
      document.documentElement.removeEventListener("pointerleave", leave);
    };
  }, []);
  if (!at) return null;
  const c = find(at.id);
  const keys = c?.keys?.split(" ")[0];
  return (
    <div className="tip" role="tooltip" ref={(e) => {
      if (e) e.style.left = `${Math.max(4, Math.min(at.x, innerWidth - e.offsetWidth - 4))}px`;
    }} style={{ top: at.y }}>
      <b>{c?.icon && <Icon name={c.icon} />}{(c?.title ?? at.id).replace(/…$/, "")}</b>
      {keys && <span>{t("tipShortcut", keys)}</span>}
      {(at.text || c?.hint) && <p>{at.text || c?.hint}</p>}
    </div>
  );
}
