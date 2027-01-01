/**
 * Modül komutlarının iletişim kutusu ve sonuç penceresi (`docs/v4.md`, 0.4.1). Ayarı ve hesabı taşıyan bileşenler hep kuruludur ama
 * görünmez; komut, bileşenin yalnız kendi alanlarını (`parts`) ortada gösterir. Kenarda duran bir form yoktur.
 */
import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { Guard } from "./faults";
import type { Flow } from "./flow";
import { Icon } from "./icons";

/** İşin bileşeni: arazi (`""`) ya da modülün adı (`App.tsx` › `tool`). */
export interface Job {
  way: "dialog" | "result";
  tool: string;
  /** bileşenin gösterilen bölümleri */
  parts: readonly string[];
  /** pencerenin altında bileşenin çizimi de durur: boy kesit, en kesit, tablo */
  chart?: boolean;
  /** ilk boyu, piksel */
  size?: readonly [number, number];
}
const dialog = (tool: string, parts: readonly string[], more: Partial<Job> = {}): Job => ({ way: "dialog", tool, parts, ...more });
const result = (tool: string, parts: readonly string[], more: Partial<Job> = {}): Job => ({ way: "result", tool, parts, ...more });
const WIDE = { chart: true, size: [900, 620] } as const;
/** tek çizgeli pencere */
const FLAT = { ...WIDE, size: [900, 400] as [number, number] };

/** Komut → penceresi. Burada olmayan komut akıştır, hemen çalışır ya da kendi dosya penceresini açar. */
export const JOBS: Record<string, Job> = {
  terrain: dialog("", ["ground"]),
  sectionCut: result("", ["section"], FLAT),
  roadRoutes: dialog("", ["routes"]),
  roadGrade: dialog("", ["grade"], WIDE),
  roadSection: dialog("", ["template", "layers"], WIDE),
  roadParts: dialog("", ["parts"], WIDE),
  roadSlopes: dialog("", ["slopes"], WIDE),
  roadDitch: dialog("", ["ditch"], WIDE),
  roadDepots: dialog("", ["depots"], WIDE),
  roadProfile: result("", ["profile"], WIDE),
  roadSight: result("", ["sight"], WIDE),
  roadMass: result("", ["mass"], FLAT),
  points: dialog("points", ["steps"]),
  pointTable: result("points", ["table"], { chart: true, size: [860, 520] }),
  digRules: dialog("dig", ["rules"]),
  digSoils: dialog("dig", ["soils"]),
  digLevels: dialog("dig", ["levels"], { size: [560, 620] }),
  digShape: dialog("dig", ["shape"], { size: [420, 640] }),
  digStages: dialog("dig", ["stages"]),
  digSection: result("dig", ["section"], WIDE),
  digSheets: dialog("dig", ["sheets"]),
  digPlan: dialog("dig", ["plan"]),
  digStakes: dialog("dig", ["stakes"]),
  digMesh: dialog("dig", ["mesh"]),
  survey: dialog("survey", ["book"], { size: [820, 620] }),
  editTransform: dialog("survey", ["fit"], { size: [760, 560] }),
  editStakeout: dialog("survey", ["stake"]),
  parcelSettings: dialog("cadastre", ["settings"]),
  parcelArrange: dialog("cadastre", ["arrange"], { size: [620, 640] }),
  utility: dialog("utility", ["settings"], { size: [460, 640] }),
  utilityProfile: result("utility", ["profile"], WIDE),
  junctionSetup: dialog("junction", ["settings"]),
  plot: dialog("plot", ["plan"]),
  roadSheets: dialog("plot", ["cross"]),
  refs: dialog("refs", ["list"], { size: [620, 560] }),
  sheetSetup: dialog("sheet", ["setup"]),
  sheetTitles: dialog("sheet", ["titles"]),
  tags: dialog("tags", ["all"]),
  cursor: dialog("cursor", ["all"]),
  blocks: dialog("blocks", ["library"], { size: [620, 560] }),
  codesPlace: dialog("blocks", ["codes"]),
  compareTable: result("compare", ["all"], { size: [620, 560] }),
  solidSetup: dialog("solid", ["setup"]),
  ext: dialog("ext", ["all"]),
  result: result("result", ["all"], { size: [420, 360] }),
};
/** Komutu söylenmeden açılan bileşenin işi. */
const PLAIN: Record<string, string> = { points: "pointTable", dig: "digRules", survey: "survey", cadastre: "parcelSettings", utility: "utility", junction: "junctionSetup", plot: "plot", refs: "refs", tags: "tags", cursor: "cursor", blocks: "blocks", compare: "compareTable", ext: "ext", result: "result" };
/** Açık bileşenin işi: söylenen iş o bileşeninse o, değilse bileşenin kendi işi. */
export const jobOf = (id: string, tool: string): string => (JOBS[id]?.tool === tool ? id : (PLAIN[tool] ?? ""));

interface Shared {
  /** `bileşen/bölüm` */
  parts: ReadonlySet<string>;
  /** Tamam'ın işi: yanlış dönerse pencere açık kalır */
  confirm: RefObject<(() => unknown) | null>;
  show(f: Flow): Promise<void>;
  /** son kapanan kutu Tamam ile mi kapandı */
  kept: RefObject<boolean>;
}
const Context = createContext<Shared>({ parts: new Set(), confirm: { current: null }, show: () => Promise.resolve(), kept: { current: false } });
export const JobProvider = Context.Provider;
/** Bileşenin şu an gösterilen bölümleri; iki bileşende aynı adlı bölüm olabilir. */
export function useParts(tool: string): (...any: string[]) => boolean {
  const { parts } = useContext(Context);
  return (...any) => any.some((p) => parts.has(`${tool}/${p}`));
}
/** “Göster”: kutu çekilir, komut satırı sorar, yanıt verilince ya da Esc'de kutu döner. */
export const useShow = () => useContext(Context).show;
/** Tamam'a basılınca yapılacak iş (`on` iken). Yaptıkları da pencerenin tek adımındadır; yanlış dönerse pencere kapanmaz. */
export function useConfirm(on: boolean, f: () => unknown) {
  const { confirm } = useContext(Context);
  const now = useRef(f);
  now.current = f;
  useLayoutEffect(() => {
    if (!on) return;
    const run = () => now.current();
    confirm.current = run;
    return () => void (confirm.current === run && (confirm.current = null));
  }, [on]);
}

/** Projede durmayan değer: kutu Vazgeç ile kapanırsa açıldığı andaki haline döner. */
export function useRestore<T>(on: boolean, value: T, put: (v: T) => void) {
  const { kept } = useContext(Context);
  const now = useRef({ value, put });
  now.current = { value, put };
  useLayoutEffect(() => {
    if (!on) return;
    const from = now.current.value;
    return () => void (!kept.current && now.current.put(from));
  }, [on]);
}

/** Bileşenlerin kalıcı düğümleri: pencere açılıp kapanınca içerik yeniden kurulmaz. */
const hosts = new Map<string, HTMLDivElement>();
const hostOf = (id: string) => {
  let host = hosts.get(id);
  if (!host) {
    hosts.set(id, (host = document.createElement("div")));
    host.className = "jobhost";
  }
  return host;
};
/** İşin bileşeni; `id`: `terrain` ya da `tool`. */
export const JobPanel = ({ id, children }: { id: "terrain" | "tool"; children: ReactNode }) => createPortal(<Guard part="panel">{children}</Guard>, hostOf(id));
function Host({ id, hidden }: { id: string; hidden: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (hostOf(id).parentNode !== ref.current) ref.current!.append(hostOf(id));
  });
  return <div ref={ref} hidden={hidden} />;
}

interface Spot { x: number; y: number; w: number; h: number }
const PLACES = "sonucYerleri";
const places = (): Record<string, Spot> => {
  try {
    const l = JSON.parse(localStorage.getItem(PLACES) ?? "{}") as Record<string, Spot>;
    return l && typeof l === "object" ? l : {};
  } catch {
    return {};
  }
};
const [LEAST_W, LEAST_H, GAP] = [300, 180, 8];

interface Props {
  /** işin kimliği; boşsa pencere kapalıdır */
  id: string;
  title: string;
  /** çizimden bir şey gösteriliyor: kutu çekilir, bitince döner */
  away: boolean;
  /** bileşenlerin çizimlerinin yerleri; hepsi hep durur */
  docks: readonly (readonly [tool: string, set: (e: HTMLDivElement | null) => void])[];
  onOk(): void;
  /** Tamam'a basıldı, işi sürüyor */
  busy?: boolean;
  onClose(): void;
  /** çizimde süren iş ve seçim yok: Esc sonuç penceresini kapatır */
  idle(): boolean;
}
/** Açık işin penceresi: iletişim kutusu (Tamam, Vazgeç) ya da taşınan sonuç penceresi. */
export function JobWindow({ id, title, away, docks, onOk, onClose, idle, busy }: Props) {
  const job = JOBS[id] as Job | undefined;
  const box = useRef<HTMLDivElement>(null);
  const modal = job?.way === "dialog";
  const [spot, setSpot] = useState<Spot | null>(null);
  const [room, setRoom] = useState({ w: innerWidth, h: innerHeight });
  useEffect(() => {
    const fit = () => setRoom({ w: innerWidth, h: innerHeight });
    addEventListener("resize", fit);
    return () => removeEventListener("resize", fit);
  }, []);
  // iletişim kutusu hep ortadadır; sonuç penceresinin yeri komutuyla hatırlanır
  useLayoutEffect(() => setSpot(!modal && id ? (places()[id] ?? null) : null), [id]);
  const open = !!job && !away;
  useEffect(() => {
    if (!open || !box.current) return;
    const from = document.activeElement as HTMLElement | null;
    // sonuç penceresi çizimin tuşlarını almaz; kutunun ilk alanı hazırdır
    // kapalı duran bileşenlerin alanları da oradadır
    if (modal) ([...box.current.querySelectorAll<HTMLElement>(".jobbody :is(input, select, textarea):not([disabled], [type=color])")].find((e) => e.checkVisibility()) ?? box.current).focus({ preventScroll: true });
    const own = box.current;
    return () => {
      // gizlenen kutuda kalan odak sonraki tuşu yutar
      if (own.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
      if (modal && from?.isConnected) from.focus?.({ preventScroll: true });
    };
  }, [open, id]);
  const latest = useRef({ onOk, onClose, idle, busy });
  latest.current = { onOk, onClose, idle, busy };
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => {
      const own = box.current!;
      const at = e.target as HTMLElement;
      const inside = own.contains(at);
      // üstte açılan başka pencere (dosya, ad, liste) kendi tuşlarını alır
      if (!inside && at !== document.body && at.closest?.(".veil, .menu, [role=dialog], [role=menu]")) return;
      if (!modal && !inside) {
        // çizimdeki iş önce bırakılır
        if (e.key === "Escape" && latest.current.idle()) latest.current.onClose();
        return;
      }
      if (modal && !inside && at === document.body) {
        e.stopImmediatePropagation();
        own.focus();
      } else if (!inside) return;
      if (e.key === "Escape" && at === document.body) latest.current.onClose();
    };
    addEventListener("keydown", key, true);
    return () => removeEventListener("keydown", key, true);
  }, [open, modal]);
  // içerik başka yerde kurulup buraya taşınır: React'in olayları bu kutuya uğramaz, tuşlar doğrudan dinlenir (alanların kendi tuşlarından sonra)
  useEffect(() => {
    const own = box.current!;
    const key = (e: KeyboardEvent) => {
      // çizimin harf tuşları pencerenin içindeyken çalışmaz; sonuç penceresinde Ctrl'li ve F tuşları programındır
      if (!modal && (e.ctrlKey || e.metaKey || /^F\d+$/.test(e.key)) && !/^(INPUT|TEXTAREA|SELECT)$/.test((e.target as HTMLElement).tagName)) return;
      e.stopPropagation();
      if (e.defaultPrevented) return;
      if (e.key === "Escape") return e.preventDefault(), latest.current.onClose();
      const at = e.target as HTMLElement;
      if (e.key !== "Enter" || !modal || /^(TEXTAREA|BUTTON|SUMMARY)$/.test(at.tagName)) return;
      e.preventDefault();
      // alan, yazılanı çıkışta verir
      at.blur?.();
      setTimeout(() => !latest.current.busy && latest.current.onOk());
    };
    own.addEventListener("keydown", key);
    return () => own.removeEventListener("keydown", key);
  }, [modal]);
  const [w, h] = [Math.max(LEAST_W, Math.min(spot?.w ?? job?.size?.[0] ?? 420, room.w - 2 * GAP)), Math.max(LEAST_H, Math.min(spot?.h ?? job?.size?.[1] ?? 560, room.h - 2 * GAP))];
  const [x, y] = [Math.max(GAP, Math.min(spot?.x ?? (room.w - w) / 2, room.w - w - GAP)), Math.max(GAP, Math.min(spot?.y ?? (room.h - h) / 2, room.h - h - GAP))];
  const free = !modal && !!job;
  /** Başlıktan taşır, köşeden boyutlandırır. */
  const drag = (grow: boolean) => (e: React.PointerEvent<HTMLElement>) => {
    if (!free || e.button || (e.target as HTMLElement).closest("button")) return;
    const own = e.currentTarget;
    const from = { x: e.clientX, y: e.clientY };
    own.setPointerCapture(e.pointerId);
    let next: Spot = { x, y, w, h };
    const move = (m: PointerEvent) => {
      const [dx, dy] = [m.clientX - from.x, m.clientY - from.y];
      next = grow
        ? { x, y, w: Math.max(LEAST_W, Math.min(w + dx, room.w - x - GAP)), h: Math.max(LEAST_H, Math.min(h + dy, room.h - y - GAP)) }
        : { x: Math.max(GAP, Math.min(x + dx, room.w - w - GAP)), y: Math.max(GAP, Math.min(y + dy, room.h - h - GAP)), w, h };
      setSpot(next);
    };
    own.addEventListener("pointermove", move);
    own.addEventListener("pointerup", () => {
      own.removeEventListener("pointermove", move);
      localStorage.setItem(PLACES, JSON.stringify({ ...places(), [id]: next }));
    }, { once: true });
  };
  return (
    <div className={modal ? "jobveil" : "jobfree"} hidden={!open}>
      <div ref={box} className={`jobwin ${!open ? "" : modal ? "dialog" : "resultwin"}`} role="dialog" aria-modal={modal || undefined} aria-label={title} data-job={id || undefined} data-chart={job?.chart || undefined} tabIndex={-1}
        style={free ? { left: x, top: y, width: w, height: h } : { width: Math.min(job?.size?.[0] ?? 460, room.w - 2 * GAP), ...(job?.chart ? { height: Math.min(job.size?.[1] ?? 560, room.h - 2 * GAP) } : {}), maxHeight: room.h - 2 * GAP }}>
        <header onPointerDown={drag(false)}><h2>{title}</h2><button className="quit" aria-label={t("closePanel", title)} title={t("closePanel", title)} onClick={onClose}><Icon name="kapat" /></button></header>
        <div className="jobbody">
          <Host id="terrain" hidden={!job || job.tool !== ""} />
          <Host id="tool" hidden={!job || job.tool === ""} />
          {docks.map(([tool, set]) => <div key={tool} ref={set} className={`dock ${tool || "ground"}dock`} hidden={!job?.chart || job.tool !== tool} />)}
        </div>
        {modal && <div className="acts" aria-busy={busy || undefined}>{busy && <span className="muted" role="status">{t("terrainWorking")}</span>}<button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" data-ok disabled={busy} onClick={onOk}>{t("dialogOk")}</button></div>}
        {free && <i className="grow" onPointerDown={drag(true)} aria-hidden="true" />}
      </div>
    </div>
  );
}
