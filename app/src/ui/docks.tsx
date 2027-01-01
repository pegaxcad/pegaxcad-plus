import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { Guard } from "./faults";

/** Taşınabilen paneller. `side`: özellikler, `tool`: açık modülün paneli. */
export type PanelId = "explorer" | "terrain" | "tool" | "side" | "layers" | "command";
export const PANEL_IDS: readonly PanelId[] = ["explorer", "terrain", "tool", "side", "layers", "command"];
export type Side = "left" | "bottom";
const SIDES: readonly Side[] = ["left", "bottom"];
/** Yüzen pencerenin yeri ve boyu, çizim alanının sol üstünden CSS pikseli. */
export interface Spot { x: number; y: number; w: number; h: number }

/** Panellerin yeri. Kenarda öbekler yan yanadır; öbekteki paneller sekme olur. Sağ kenar hep boştur: oraya panel konmaz. */
export interface Layout {
  left: PanelId[][];
  bottom: PanelId[][];
  /** çizimin üstünde pencere olarak duranlar */
  floats: PanelId[];
  /** pencerelerin son yeri; hiç taşınmamış olanınki yoktur */
  spots: Partial<Record<PanelId, Spot>>;
  /** öbeğinde öne getirilenler, sonuncusu en önde */
  front: PanelId[];
  hidden: PanelId[];
  /** ayrı pencerede duranlar; kenardaki yerleri korunur */
  windows: PanelId[];
  /** düzenin sürümü; 3: Özellikler solda, modüller yüzen pencerede, sağ kenar boş */
  rev?: number;
}
const REV = 3;
export const DEFAULT_LAYOUT: Layout = { left: [["side"], ["explorer"]], bottom: [["command"]], floats: ["terrain", "tool", "layers"], spots: {}, front: [], hidden: ["explorer", "layers"], windows: [], rev: REV };

const spot = (v: unknown): v is Spot => !!v && (["x", "y", "w", "h"] as const).every((k) => Number.isFinite((v as Spot)[k]));
/** Kayıttan gelen düzen: önceki sürümünki yeni düzene geçer; bilinmeyen ve yinelenen panel atılır, eksik olan yerine konur. */
export function normal(l: Partial<Layout> | null | undefined): Layout {
  if (!l || typeof l !== "object" || (l.rev ?? 0) < REV) return structuredClone(DEFAULT_LAYOUT);
  const seen = new Set<PanelId>();
  const known = (p: unknown): p is PanelId => PANEL_IDS.includes(p as PanelId);
  const once = (g: unknown) => (Array.isArray(g) ? g.filter((p): p is PanelId => known(p) && !seen.has(p) && !!seen.add(p)) : []);
  const groups = (side: Side) => (Array.isArray(l[side]) ? l[side] : []).map(once).filter((g) => g.length);
  const out: Layout = { left: groups("left"), bottom: groups("bottom"), floats: once(l.floats), spots: {}, front: [], hidden: [], windows: [], rev: REV };
  for (const p of PANEL_IDS) if (!seen.has(p)) {
    const side = SIDES.find((k) => DEFAULT_LAYOUT[k].some((g) => g.includes(p)));
    if (side) out[side].push([p]);
    else out.floats.push(p);
  }
  for (const k of ["front", "hidden", "windows"] as const) out[k] = (Array.isArray(l[k]) ? l[k] : []).filter(known);
  for (const [k, v] of Object.entries(l.spots ?? {})) if (known(k) && spot(v)) out.spots[k] = { x: v.x, y: v.y, w: v.w, h: v.h };
  return out;
}

/** Bırakılan yer: kenarın dışına yeni öbek, bir panelin öbeği, çizimin üstü, ayrı pencere. */
type Target = { side: Side } | { join: PanelId } | { float: Spot | null } | { window: true };
const without = (l: Layout, id: PanelId): Layout => {
  const drop = (g: PanelId[][]) => g.map((g) => g.filter((p) => p !== id)).filter((g) => g.length);
  return { ...l, left: drop(l.left), bottom: drop(l.bottom), floats: l.floats.filter((p) => p !== id), windows: l.windows.filter((p) => p !== id) };
};
export function moved(l: Layout, id: PanelId, to: Target): Layout {
  if ("window" in to) return { ...l, windows: [...l.windows.filter((p) => p !== id), id] };
  if ("join" in to && to.join === id) return l;
  const rest = without(l, id);
  const front = [...l.front.filter((p) => p !== id), id];
  if ("float" in to) return { ...rest, front, floats: [...rest.floats, id], spots: to.float ? { ...rest.spots, [id]: to.float } : rest.spots };
  if ("side" in to) return { ...rest, front, [to.side]: to.side === "left" ? [[id], ...rest.left] : [...rest[to.side], [id]] };
  const join = (g: PanelId[][]) => g.map((g) => (g.includes(to.join) ? [...g, id] : g));
  return { ...rest, front, left: join(rest.left), bottom: join(rest.bottom) };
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
export const Panel = ({ id, children }: { id: PanelId; children: ReactNode }) => createPortal(<Guard part="panel">{children}</Guard>, hostOf(id));

export const panelTitle = (id: PanelId) => t(({ explorer: "explorer", terrain: "terrain", tool: "panelTool", side: "properties", layers: "layers", command: "command" } as const)[id]);

export function Slot({ id, hidden }: { id: PanelId; hidden: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // yeniden eklemek kaydırma yerini ve odağı bozar
    if (hostOf(id).parentNode !== ref.current) ref.current!.append(hostOf(id));
  });
  return <div ref={ref} className="slot" hidden={hidden} />;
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

/** Yüzen pencerenin ilk ölçüsü ve en küçüğü. */
const [WIDE, HIGH, LEAST_W, LEAST_H] = [350, 560, 260, 160];
/** Çizimin üstünde duran pencereler: başlığından taşınır, köşesinden boyutlanır, yeri hatırlanır. */
export function Floats({ layout, present, onLayout, area, snug = [] }: Omit<DockProps, "side"> & { area: () => HTMLElement | null; /** boyu içeriği kadar olan pencereler */ snug?: readonly PanelId[] }) {
  const shown = layout.floats.filter((p) => present.has(p) && !layout.hidden.includes(p) && !layout.windows.includes(p));
  const [room, setRoom] = useState({ w: 0, h: 0 });
  const some = shown.length > 0;
  useLayoutEffect(() => {
    const box = area();
    if (!some || !box) return;
    const fit = () => setRoom({ w: box.clientWidth, h: box.clientHeight });
    fit();
    const size = new ResizeObserver(fit);
    size.observe(box);
    return () => size.disconnect();
  }, [some]);
  // boşalan pencerenin gövdesi durur: içeriği hep aynı düğümdedir
  return layout.floats.filter((p) => !layout.windows.includes(p)).map((id) => {
    const own = layout.spots[id];
    const [w, h] = [Math.max(LEAST_W, Math.min(own?.w ?? WIDE, room.w - 8)), Math.max(LEAST_H, Math.min(own?.h ?? HIGH, room.h - 8))];
    // ilk yeri çizimin sağ üstüdür ama kenara yapışmaz
    const [x, y] = [Math.max(0, Math.min(own?.x ?? room.w - w - 24 - 28 * Math.max(0, shown.indexOf(id)), room.w - w)), Math.max(0, Math.min(own?.y ?? 16 + 28 * Math.max(0, shown.indexOf(id)), room.h - h))];
    const size = (e: React.PointerEvent<HTMLElement>) => {
      const knob = e.currentTarget;
      const from = { x: e.clientX, y: e.clientY };
      knob.setPointerCapture(e.pointerId);
      let next: Spot = { x, y, w, h };
      const win = knob.parentElement!;
      const move = (m: PointerEvent) => {
        next = { x, y, w: Math.max(LEAST_W, Math.min(w + m.clientX - from.x, room.w - x)), h: Math.max(LEAST_H, Math.min(h + m.clientY - from.y, room.h - y)) };
        Object.assign(win.style, { width: `${next.w}px`, height: `${next.h}px` });
      };
      const up = () => {
        knob.removeEventListener("pointermove", move);
        onLayout({ ...layout, spots: { ...layout.spots, [id]: next } });
      };
      knob.addEventListener("pointermove", move);
      knob.addEventListener("pointerup", up, { once: true });
    };
    const on = shown.includes(id);
    return (
      <div key={id} className="floatwin" data-float={id} role="dialog" aria-label={panelTitle(id)} hidden={!on} style={{ left: x, top: y, width: w, height: snug.includes(id) ? "auto" : h, maxHeight: h, zIndex: 8 + Math.max(0, layout.front.indexOf(id)) }}
        onPointerDownCapture={() => layout.front.at(-1) !== id && onLayout({ ...layout, front: [...layout.front.filter((q) => q !== id), id] })}>
        <Slot id={id} hidden={false} />
        <i className="grow" onPointerDown={size} aria-hidden="true" />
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
    let drag: { id: PanelId; x: number; y: number; on: boolean; to: Target | null; /** yüzen pencerenin tutulan yeri ve kutusu */ box: DOMRect | null } | null = null;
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
      if (r.bottom - y < NEAR / 2) return [{ side: "bottom" }, at(r.left, r.bottom - 120, r.width, 120)];
      const d = drag!;
      const stage = document.querySelector(".stage")!.getBoundingClientRect();
      const [w, h] = [d.box?.width ?? WIDE, d.box?.height ?? HIGH];
      const [left, top] = [x - (d.box ? d.x - d.box.left : 60), y - (d.box ? d.y - d.box.top : 14)];
      return [{ float: { x: Math.max(0, left - stage.left), y: Math.max(0, top - stage.top), w, h } }, d.box ? null : at(left, top, w, h)];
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
      drag = { id, x: e.clientX, y: e.clientY, on: false, to: null, box: el.closest(".floatwin")?.getBoundingClientRect() ?? null };
    };
    const move = (e: PointerEvent) => {
      if (!drag) return;
      if (!drag.on && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 6) return;
      drag.on = true;
      document.body.classList.add("docking");
      const [to, r] = aim(e.clientX, e.clientY);
      drag.to = to;
      // pencere imleçle gelir
      const win = drag.box && document.querySelector<HTMLElement>(`.floatwin[data-float="${drag.id}"]`);
      if (win && to && "float" in to && to.float) Object.assign(win.style, { left: `${to.float.x}px`, top: `${to.float.y}px` });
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
