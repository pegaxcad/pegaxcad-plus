import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { Layer } from "../drawing/wire";
import { searchKey, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import type { Info } from "./api";
import type { Command, Item } from "./commands";
import { Drop } from "./Drop";
import { useDismiss } from "./Header";
import { Down, hasLarge, Icon } from "./icons";
import { lineName, weight, WEIGHTS } from "./LayersView";
import { nameFilter, useRows } from "./rows";

/** Listenin satırı, piksel; aranabilen listenin boyu. */
const [ROW, LONG] = [28, 12];

export interface RibbonItem {
  /** komutun kimliği; yalnız menü açan ya da hazırlanan düğmede boş */
  id: string;
  label: string;
  icon?: string;
  big?: boolean;
  command?: Command;
  /** yazısı yalnız ipucunda */
  bare?: boolean;
  /** oku açınca gelenler */
  more: Item[];
  later?: boolean;
}
export interface RibbonGroup { title: string; items: RibbonItem[]; rest: Item[]; boxes?: "layer" | "look"; /** her genişlikte yalnız simge */ icons?: boolean }
/** `module`: ayırıcıdan sonraki sekmeler. */
export interface RibbonTab { id: string; title: string; groups: RibbonGroup[]; module?: boolean }

/** Seçilenin, seçim yoksa yeni nesnenin renk, çizgi tipi ve kalınlığı. */
export type Look = Pick<Info, "color" | "linetype" | "lineweight">;
interface Props {
  tabs: RibbonTab[];
  tab: string;
  onTab(id: string): void;
  /** Dosya düğmesinin menüsü */
  file: Item[];
  disabled: boolean;
  layers: Layer[];
  layer: string;
  onLayer(name: string): void;
  /** yeni katman ekler ya da rengini değiştirir */
  onChangeLayer(name: string, color: number): void;
  look: Look | null;
  onLook(v: Partial<{ [K in keyof Look]: NonNullable<Look[K]> }>): void;
  linetypes: readonly string[];
}

const plain = (s: string) => s.replace(/…$/, "");
function Button({ i }: { i: RibbonItem }) {
  const c = i.command;
  const face: ReactNode = (
    <>
      {i.icon && <>{i.big && <Icon name={i.icon} size={hasLarge(i.icon) ? 32 : 16} />}<Icon name={i.icon} /></>}
      {!i.bare && <span>{i.label}</span>}
    </>
  );
  const shape = `${i.big ? "b1" : "b2"}${i.more.length ? " split" : ""}${i.bare ? " bare" : ""}`;
  const down = <Down />;
  if (i.later) return <div className={shape} data-tip={i.label} data-tip-text={t("ribbonLater")}><button aria-disabled="true" data-later>{face}</button></div>;
  if (!c) return <div className={shape} data-tip={i.label}><Drop title={i.label} items={i.more} className="whole">{face}<i className="arrow">{down}</i></Drop></div>;
  return (
    <div className={shape} data-on={c.on || undefined} data-off={c.disabled || undefined}>
      <span className="act" data-tip={c.id}><button data-command={c.id} aria-label={i.bare ? i.label : undefined} aria-pressed={c.on} disabled={c.disabled} onClick={c.run}>{face}</button></span>
      {i.more.length > 0 && <Drop title={i.label} label={t("ribbonMore", i.label)} items={i.more} className="arrow">{down}</Drop>}
    </div>
  );
}

/** Şerit: dar pencerede gruplar sağdan başlayarak küçülür; önce büyük düğmeler küçülür, sonra yazılar kalkar. */
export function Ribbon({ tabs, tab, onTab, file, disabled, layers, layer, onLayer, onChangeLayer, look, onLook, linetypes }: Props) {
  const open = tabs.find((k) => k.id === tab) ?? tabs[0];
  const strip = useRef<HTMLDivElement>(null);
  const shape = open?.groups.map((g) => `${g.title}:${g.items.map((i) => `${i.label}${i.more.length}`).join()}`).join("|");
  useLayoutEffect(() => {
    const root = strip.current!;
    const fit = () => {
      const groups = [...root.children] as HTMLElement[];
      for (const g of groups) g.dataset.level = g.dataset.icons ? "2" : "0";
      for (const level of ["1", "2"]) for (const g of [...groups].reverse()) {
        if (root.scrollWidth <= root.clientWidth) return;
        if (!g.dataset.icons) g.dataset.level = level;
      }
    };
    fit();
    const size = new ResizeObserver(fit);
    size.observe(root);
    return () => size.disconnect();
  }, [open?.id, shape]);
  return (
    <div className="ribbon">
      <div className="ribbontabs">
        <Drop title={t("menuFile")} items={file} className="filebutton">{t("menuFile")}</Drop>
        <div role="tablist" aria-label={t("ribbonTabs")}>
          {tabs.map((k) => <button key={k.id} role="tab" data-tab={k.id} className={k.module && !tabs[tabs.indexOf(k) - 1]?.module ? "apart" : undefined} aria-selected={k.id === open?.id} onClick={() => onTab(k.id)}>{k.title}</button>)}
        </div>
      </div>
      <div className="groups" role="toolbar" aria-label={t("ribbon")} ref={strip} onWheel={(e) => (e.currentTarget.scrollLeft += e.deltaY)}>
        {open?.groups.map((g, n) => (
          <div key={`${open.id}${n}`} className="group" data-icons={g.icons || undefined} role="group" aria-label={g.title}>
            <div className="items">
              {g.items.filter((i) => i.big).map((i) => <Button key={i.id || i.label} i={i} />)}
              {g.boxes === "look" && <Boxes disabled={disabled} look={look} onLook={onLook} linetypes={linetypes} />}
              {g.boxes !== "layer" ? g.items.filter((i) => !i.big).map((i) => <Button key={i.id || i.label} i={i} />) : (
                <div className="layerstack">
                  <LayerPicker disabled={disabled} layers={layers} layer={layer} onLayer={onLayer} onChangeLayer={onChangeLayer} />
                  <div>{g.items.filter((i) => !i.big).slice(0, -1).map((i) => <Button key={i.id} i={i} />)}</div>
                  <div>{g.items.slice(-1).map((i) => <Button key={i.id} i={i} />)}</div>
                </div>
              )}
            </div>
            <div className="label">
              <span aria-hidden="true">{g.title}</span>
              {g.rest.length === 1 && g.rest[0] && "run" in g.rest[0] ? <button className="rest" data-command={g.rest[0].id} data-tip={g.rest[0].id} disabled={g.rest[0].disabled} aria-label={plain(g.rest[0].title)} onClick={g.rest[0].run}><Down /></button>
                : g.rest.length > 0 && <Drop title={g.title} label={t("ribbonRest", g.title)} items={g.rest} className="rest"><Down /></Drop>}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
/** Seçilenin (seçim yoksa yeni nesnenin) rengi, kalınlığı ve çizgi tipi. */
function Boxes({ disabled, look, onLook, linetypes }: Pick<Props, "disabled" | "look" | "onLook" | "linetypes">) {
  const box = (label: MessageKey, value: string | number | null, list: readonly (readonly [string | number, string])[], put: (v: string) => void) => (
    <span className="cb" data-tip={t(label)}>
      <select aria-label={t(label)} disabled={disabled || !look} value={value ?? ""} onChange={(e) => put(e.target.value)}>
        {value === null && <option value="">{t("editMixed")}</option>}
        {value !== null && !list.some(([k]) => k === value) && <option value={value}>{value}</option>}
        {list.map(([k, name]) => <option key={k} value={k}>{name}</option>)}
      </select>
      <Down />
    </span>
  );
  return (
    <div className="boxes">
      {box("boxColor", look?.color ?? null, [256, 0, 1, 2, 3, 4, 5, 6, 7].map((k) => [k, k === 256 ? t("propByLayer") : k === 0 ? t("propByBlock") : t(`color_${k}` as MessageKey)]), (v) => onLook({ color: Number(v) }))}
      {box("boxWeight", look?.lineweight ?? null, [-1, -2, ...WEIGHTS].map((w) => [w, weight(w)]), (v) => onLook({ lineweight: Number(v) }))}
      {box("boxLinetype", look?.linetype ?? null, ["ByLayer", "ByBlock", ...linetypes].map((n) => [n, lineName(n)]), (linetype) => onLook({ linetype }))}
    </div>
  );
}

function LayerPicker({ disabled, layers, layer, onLayer, onChangeLayer }: Pick<Props, "disabled" | "layers" | "layer" | "onLayer" | "onChangeLayer">) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [query, setQuery] = useState("");
  const root = useDismiss(open, () => setOpen(false));
  const button = useRef<HTMLButtonElement>(null);
  const shown = useMemo(() => {
    const ok = nameFilter(query);
    return open ? layers.filter((l) => ok(searchKey(l.name))) : [];
  }, [layers, query, open]);
  const rows = useRows(shown.length, ROW);
  const color = (n: string) => css(layers.find((l) => l.name === n)?.color ?? 0xffffff);
  const under = open ? button.current?.getBoundingClientRect() : undefined;
  return (
    <div className="layerpicker" ref={root} onKeyDown={(e) => {
      if (e.key !== "Escape" || !open) return;
      e.stopPropagation();
      setOpen(false);
    }}>
      <button ref={button} className="cb" disabled={disabled} aria-haspopup="listbox" aria-expanded={open} aria-label={`${t("editLayer")}: ${layer}`} onClick={() => setOpen(!open)}>
        <Icon name={layers.find((l) => l.name === layer)?.visible === false ? "eye-off" : "eye"} />
        <i style={{ background: color(layer) }} />
        <span className="name">{layer}</span>
        <Down />
      </button>
      {open && (
        <div className="menu fixed" style={{ left: under?.left, top: (under?.bottom ?? 0) + 2 }}>
          {layers.length > LONG && <input autoFocus placeholder={t("layersSearch")} aria-label={t("layersSearch")} value={query} onChange={(e) => setQuery(e.target.value)} />}
          <div role="listbox" aria-label={t("editLayer")} ref={rows.ref}>
            {rows.before > 0 && <div style={{ height: rows.before }} />}
            {shown.slice(rows.first, rows.last).map((l) => (
              <button key={l.name} role="option" aria-selected={l.name === layer} onClick={() => (onLayer(l.name), setOpen(false))}>
                <i style={{ background: css(l.color) }} />
                <span className="name">{l.name}</span>
              </button>
            ))}
            {rows.after > 0 && <div style={{ height: rows.after }} />}
          </div>
          <form onSubmit={(e) => {
            e.preventDefault();
            if (!name.trim()) return;
            onChangeLayer(name.trim(), 0xffffff);
            setName("");
            setOpen(false);
          }}>
            <input value={name} placeholder={t("editNewLayer")} aria-label={t("editNewLayer")} onChange={(e) => setName(e.target.value)} />
            <input type="color" aria-label={t("editLayerColor", layer)} title={t("editLayerColor", layer)} value={color(layer)} onChange={(e) => onChangeLayer(layer, parseInt(e.target.value.slice(1), 16))} />
          </form>
        </div>
      )}
    </div>
  );
}
