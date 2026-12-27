import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";

/** Taşınabilen paneller. `side`: özellikler, `tool`: açık modülün paneli. */
export type PanelId = "explorer" | "terrain" | "tool" | "side" | "layers" | "command";
export const PANEL_IDS: readonly PanelId[] = ["explorer", "terrain", "tool", "side", "layers", "command"];
export type Side = "left" | "right" | "bottom";
const SIDES: readonly Side[] = ["left", "right", "bottom"];

/** Panellerin yeri. Her kenarda öbekler yan yanadır; öbekteki paneller sekme olur. */
export interface Layout {
  left: PanelId[][];
  right: PanelId[][];
  bottom: PanelId[][];
  /** öbeğinde öne getirilenler, sonuncusu en önde */
  front: PanelId[];
  hidden: PanelId[];
  /** ayrı pencerede duranlar; kenardaki yerleri korunur */
  windows: PanelId[];
  /** düzenin sürümü; 2: proje ağacı kendiliğinden açık durmaz */
  rev?: number;
}
export const DEFAULT_LAYOUT: Layout = { left: [["explorer"]], right: [["terrain"], ["tool"], ["side"], ["layers"]], bottom: [["command"]], front: [], hidden: ["explorer", "side", "layers"], windows: [], rev: 2 };

/** Kayıttan gelen düzen: bilinmeyen ve yinelenen panel atılır, eksik olan yerine konur. */
export function normal(l: Partial<Layout> | null | undefined): Layout {
  const seen = new Set<PanelId>();
  const known = (p: unknown): p is PanelId => PANEL_IDS.includes(p as PanelId);
  const groups = (side: Side) => {
    const g = Array.isArray(l?.[side]) ? l[side] : [];
    return g.map((g) => (Array.isArray(g) ? g.filter((p) => known(p) && !seen.has(p) && seen.add(p)) : [])).filter((g) => g.length);
  };
  const out: Layout = { left: groups("left"), right: groups("right"), bottom: groups("bottom"), front: [], hidden: [], windows: [], rev: 2 };
  for (const side of SIDES) for (const [p] of DEFAULT_LAYOUT[side]) if (!seen.has(p)) out[side].push([p]);
  for (const k of ["front", "hidden", "windows"] as const) out[k] = (Array.isArray(l?.[k]) ? l[k] : []).filter(known);
  if (!l) {
    out.hidden = [...DEFAULT_LAYOUT.hidden];
    return out;
  }
  if ((l.rev ?? 0) < 2 && !out.hidden.includes("explorer")) out.hidden.push("explorer");
  // önceki sürümün düzeninde katman paneli yoktur: kenarda durur
  if (![l.left, l.right, l.bottom].some((g) => Array.isArray(g) && g.some((k) => Array.isArray(k) && k.includes("layers")))) out.hidden.push("layers");
  return out;
}

/** Bırakılan yer: kenarın dışına yeni öbek, bir panelin öbeği, ayrı pencere. */
type Target = { side: Side } | { join: PanelId } | { window: true };
const without = (l: Layout, id: PanelId): Layout => {
  const drop = (g: PanelId[][]) => g.map((g) => g.filter((p) => p !== id)).filter((g) => g.length);
  return { ...l, left: drop(l.left), right: drop(l.right), bottom: drop(l.bottom), windows: l.windows.filter((p) => p !== id) };
};
export function moved(l: Layout, id: PanelId, to: Target): Layout {
  if ("window" in to) return { ...l, windows: [...l.windows.filter((p) => p !== id), id] };
  if ("join" in to && to.join === id) return l;
  const rest = without(l, id);
  const front = [...l.front.filter((p) => p !== id), id];
  if ("side" in to) return { ...rest, front, [to.side]: to.side === "left" ? [[id], ...rest.left] : [...rest[to.side], [id]] };
  const join = (g: PanelId[][]) => g.map((g) => (g.includes(to.join) ? [...g, id] : g));
  return { ...rest, front, left: join(rest.left), right: join(rest.right), bottom: join(rest.bottom) };
}

/** Panellerin kalıcı düğümleri: yer değişince içerik yeniden kurulmaz. */
const hosts = new Map<PanelId, HTMLDivElement>();
export function hostOf(id: PanelId): HTMLDivElement {
  let host = hosts.get(id);
  if (!host) {
    hosts.set(id, (host = document.createElement("div")));
    host.className = "host";
    host.dataset.panel = id;
  }
  return host;
}
/** Panelin içeriği; nerede durduğu `Dock`'un işidir. */
export const Panel = ({ id, children }: { id: PanelId; children: ReactNode }) => createPortal(children, hostOf(id));

export const panelTitle = (id: PanelId) => t(({ explorer: "explorer", terrain: "terrain", tool: "panelTool", side: "properties", layers: "layers", command: "command" } as const)[id]);

export function Slot({ id, hidden }: { id: PanelId; hidden: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // yeniden eklemek kaydırma yerini ve odağı bozar
    if (hostOf(id).parentNode !== ref.current) ref.current!.append(hostOf(id));
  });
  return <div ref={ref} className="slot" hidden={hidden} />;
}

/** Kenarda kapalı duran panellerin dik düğmeleri. */
export function Rail({ side, items }: { side: "left" | "right"; items: { id: PanelId; on: boolean; run(): void }[] }) {
  if (!items.length) return null;
  return <div className={`rail ${side}`} role="toolbar" aria-label={t("panels")}>{items.map((i) => <button key={i.id} data-rail={i.id} aria-pressed={i.on} title={t(i.on ? "panelHide" : "panelShow", panelTitle(i.id))} onClick={i.run}>{panelTitle(i.id)}</button>)}</div>;
}

interface DockProps { side: Side; layout: Layout; /** şimdi gösterecek bir şeyi olanlar */ present: ReadonlySet<PanelId>; onLayout(l: Layout): void }
/** Bir kenardaki öbekler. */
export function Dock({ side, layout, present, onLayout }: DockProps) {
  return layout[side].map((group) => {
    const shown = group.filter((p) => present.has(p) && !layout.hidden.includes(p) && !layout.windows.includes(p));
    const front = shown.reduce<PanelId | null>((a, b) => (a && layout.front.indexOf(a) >= layout.front.indexOf(b) ? a : b), null);
    return (
      <div key={group[0]} className={`dockgroup ${side}`} hidden={!shown.length}>
        {shown.length > 1 && (
          <div className="docktabs" role="tablist" aria-label={t("panels")}>
            {shown.map((p) => (
              <button key={p} role="tab" data-drag={p} aria-selected={p === front} onClick={() => onLayout({ ...layout, front: [...layout.front.filter((q) => q !== p), p] })}>{panelTitle(p)}</button>
            ))}
          </div>
        )}
        {group.filter((p) => !layout.windows.includes(p)).map((p) => <Slot key={p} id={p} hidden={p !== front} />)}
      </div>
    );
  });
}

/** Başlığından tutulan panelin sürüklenmesi. Panelin üstündeki bu yükseklikte tutulur, piksel. */
const HEAD = 44;
/** Komut satırının başlığı yoktur: üst kenarından tutulur. */
const EDGE = 6;
/** Kenara bu kadar yaklaşınca yapışır. */
const NEAR = 90;

export function DockDrag({ layout, onLayout, area }: { layout: Layout; onLayout(l: Layout): void; area: () => DOMRect }) {
  const [mark, setMark] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  const latest = useRef({ layout, onLayout, area });
  latest.current = { layout, onLayout, area };
  useEffect(() => {
    let drag: { id: PanelId; x: number; y: number; on: boolean; to: Target | null } | null = null;
    const aim = (x: number, y: number): [Target | null, DOMRect | null] => {
      if (x < 0 || y < 0 || x > innerWidth || y > innerHeight) return [{ window: true }, null];
      for (const el of document.elementsFromPoint(x, y)) {
        const host = el.closest<HTMLElement>(".dockgroup");
        const over = host?.querySelector<HTMLElement>(".slot:not([hidden]) > .host")?.dataset.panel as PanelId | undefined;
        if (!host || !over) continue;
        const r = host.getBoundingClientRect();
        // başlığın üstü: sekme olur
        if (y - r.top < HEAD && over !== drag!.id) return [{ join: over }, r];
        break;
      }
      const r = latest.current.area();
      const at = (left: number, top: number, w: number, h: number) => new DOMRect(left, top, w, h);
      if (x - r.left < NEAR) return [{ side: "left" }, at(r.left, r.top, 250, r.height)];
      if (r.right - x < NEAR) return [{ side: "right" }, at(r.right - 300, r.top, 300, r.height)];
      if (r.bottom - y < NEAR) return [{ side: "bottom" }, at(r.left, r.bottom - 120, r.width, 120)];
      return [null, null];
    };
    const down = (e: PointerEvent) => {
      const el = e.target as HTMLElement;
      if (e.button || !(el instanceof Element)) return;
      const tab = el.closest<HTMLElement>("[data-drag]")?.dataset.drag as PanelId | undefined;
      // sekme şeridinin boşluğu öndeki paneli taşır
      const host = el.closest<HTMLElement>(".host") ?? (el.classList.contains("docktabs") ? el.parentElement!.querySelector<HTMLElement>(".slot:not([hidden]) .host") : null);
      if (!tab && (!host || el.closest("button, input, select, textarea, a"))) return;
      const id = tab ?? (host!.dataset.panel as PanelId);
      if (!tab && e.clientY - host!.getBoundingClientRect().top > (id === "command" ? EDGE : HEAD)) return;
      drag = { id, x: e.clientX, y: e.clientY, on: false, to: null };
    };
    const move = (e: PointerEvent) => {
      if (!drag) return;
      if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) return;
      drag.on = true;
      document.body.classList.add("docking");
      const [to, r] = aim(e.clientX, e.clientY);
      drag.to = to;
      setMark(r && { left: r.left, top: r.top, width: r.width, height: r.height });
    };
    const end = () => {
      drag = null;
      document.body.classList.remove("docking");
      setMark(null);
    };
    const up = () => {
      const d = drag;
      end();
      if (d?.on && d.to) latest.current.onLayout(moved(latest.current.layout, d.id, d.to));
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && drag?.on && (e.stopPropagation(), end());
    addEventListener("pointerdown", down);
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", end);
    addEventListener("keydown", key, true);
    return () => {
      removeEventListener("pointerdown", down);
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", end);
      removeEventListener("keydown", key, true);
    };
  }, []);
  return mark && <div className="dropmark" style={mark} />;
}

/**
 * `node`'u gösteren ayrı pencere: biçimleri ve kısayolları ana pencereninkidir. Pencere kapanınca `gone` çağrılır. Dönen işlev
 * pencereyi kapatır; pencere engellendiyse `null`.
 */
export function childWindow(name: string, title: string, size: string, node: HTMLElement, gone: () => void): (() => void) | null {
  const w = window.open("", name, `popup,${size}`);
  if (!w) return null;
  const d = w.document;
  d.documentElement.lang = document.documentElement.lang;
  d.documentElement.dataset.theme = document.documentElement.dataset.theme;
  d.head.replaceChildren(...[...document.querySelectorAll('style, link[rel="stylesheet"]')].map((s) => {
    const copy = s.cloneNode(true) as HTMLElement;
    if (s instanceof HTMLLinkElement) (copy as HTMLLinkElement).href = s.href;
    return copy;
  }));
  // başlık da `head`tedir: biçemlerden sonra yazılır
  d.title = `${title} — PegaXCad+`;
  d.body.className = "panelwindow";
  d.body.replaceChildren(node);
  let live = true;
  const left = () => {
    if (!live) return;
    live = false;
    // düğüm, pencere ölmeden ana belgeye döner
    document.adoptNode(node);
    gone();
  };
  // kısayollar ana penceredekilerdir
  const key = (e: KeyboardEvent) => {
    if ((e.target as HTMLElement).closest?.("input, select, textarea")) return;
    const { key, code, ctrlKey, shiftKey, altKey, metaKey } = e;
    if (!dispatchEvent(new KeyboardEvent("keydown", { key, code, ctrlKey, shiftKey, altKey, metaKey, cancelable: true }))) e.preventDefault();
  };
  const shut = () => w.close();
  w.addEventListener("pagehide", left);
  w.addEventListener("keydown", key);
  addEventListener("pagehide", shut);
  return () => {
    live = false;
    removeEventListener("pagehide", shut);
    document.adoptNode(node);
    w.close();
  };
}

/** Ayrı penceredeki panel. Pencere kapanınca panel eski kenarına döner. */
export function DockWindow({ id, onClose }: { id: PanelId; onClose(): void }) {
  const close = useRef(onClose);
  close.current = onClose;
  // düzen etkisi: panel, kenardaki yerine konmadan önce pencereden ayrılır
  useLayoutEffect(() => {
    const shut = childWindow(`pegax-${id}`, panelTitle(id), "width=380,height=720", hostOf(id), () => close.current());
    // engellendiyse kenarda kalır
    if (!shut) return close.current();
    return shut;
  }, [id]);
  return null;
}
