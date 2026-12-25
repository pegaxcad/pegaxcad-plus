import { useMemo, useState } from "react";
import type { Layer } from "../drawing/wire";
import { searchKey, t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import type { Tool } from "./EditPanel";
import type { Command } from "./commands";
import { useDismiss } from "./Header";
import { Icon, type IconName } from "./icons";
import { nameFilter, useRows } from "./rows";

/** Listenin satırı, piksel; aranabilen listenin boyu. */
const [ROW, LONG] = [28, 12];

/** Giriş sekmesinden sonraki sekmeler; `context` yalnız uygun nesne seçiliyken durur. */
export interface RibbonTab { id: string; title: string; groups: { title: string; items: Command[]; /** küçük düğmeler, üç satır */ small?: boolean }[]; context?: boolean }

/** Giriş sekmesindeki gruplar; `transform` ve `stakeout` ölçü panelini açar, ötekiler çizim aracıdır. */
const GROUPS = [
  ["ribbonDraw", ["segment", "line", "polygon", "point", "text"]],
  ["ribbonChange", ["move", "copy", "offset", "extend", "trim"]],
  ["ribbonMeasure", ["measure", "area", "azimuth"]],
  ["ribbonCoordinate", ["transform", "stakeout"]],
] as const satisfies readonly (readonly [MessageKey, readonly IconName[]])[];
export type RibbonItem = (typeof GROUPS)[number][1][number];

interface Props {
  tabs: RibbonTab[];
  tab: string;
  onTab(id: string): void;
  disabled: boolean;
  /** seçili çizim aracı */
  tool: Tool | "";
  layers: Layer[];
  layer: string;
  /** giriş sekmesindeki düğmenin komutu */
  home(item: RibbonItem): Command;
  onLayer(name: string): void;
  /** seçili nesnenin katmanını geçerli yapar */
  pick: Command;
  /** yeni katman ekler ya da rengini değiştirir */
  onChangeLayer(name: string, color: number): void;
}

export function Ribbon({ tabs, tab, onTab, disabled, tool, layers, layer, home, pick, onLayer, onChangeLayer }: Props) {
  const open = tabs.find((k) => k.id === tab);
  return (
    <div className="ribbon">
    <div className="groups" role="toolbar" aria-label={t("ribbon")}>
      {open && open.id !== "home" && open.groups.map((g) => (
        <div key={g.title} className="group" role="group" aria-label={g.title}>
          <div className={g.small ? "small" : undefined}>
            {g.items.map((c) => (
              <button key={c.id} data-command={c.id} aria-pressed={c.on} disabled={c.disabled} title={[c.hint, c.keys?.split(" ")[0]].filter(Boolean).join(" · ") || c.title} onClick={c.run}>
                {c.icon && <Icon name={c.icon} size={g.small ? 13 : 18} />}
                <span>{c.title.replace(/…$/, "")}</span>
              </button>
            ))}
          </div>
          <div className="label" aria-hidden="true">{g.title}</div>
        </div>
      ))}
      {(!open || open.id === "home") && GROUPS.map(([title, items]) => (
        <div key={title} className="group" role="group" aria-label={t(title)}>
          <div>
            {items.map((k) => {
              const c = home(k);
              return (
                <button key={k} data-command={c.id} aria-pressed={tool === k} disabled={c.disabled} title={c.hint} onClick={c.run}>
                  <Icon name={k} />
                  {c.title}
                </button>
              );
            })}
          </div>
          <div className="label" aria-hidden="true">{t(title)}</div>
        </div>
      ))}
      {(!open || open.id === "home") && <div className="group last">
        <LayerPicker pick={pick} disabled={disabled} layers={layers} layer={layer} onLayer={onLayer} onChangeLayer={onChangeLayer} />
        <div className="label" aria-hidden="true">{t("ribbonLayer")}</div>
      </div>}
    </div>
    <div className="ribbontabs" role="tablist" aria-label={t("ribbonTabs")}>
      {tabs.map((k) => <button key={k.id} role="tab" className={k.context ? "context" : undefined} aria-selected={k.id === (open?.id ?? "home")} onClick={() => onTab(k.id)}>{k.title}</button>)}
    </div>
    </div>
  );
}

function LayerPicker({ pick, disabled, layers, layer, onLayer, onChangeLayer }: Pick<Props, "pick" | "disabled" | "layers" | "layer" | "onLayer" | "onChangeLayer">) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [query, setQuery] = useState("");
  const root = useDismiss(open, () => setOpen(false));
  const shown = useMemo(() => {
    const ok = nameFilter(query);
    return open ? layers.filter((l) => ok(searchKey(l.name))) : [];
  }, [layers, query, open]);
  const rows = useRows(shown.length, ROW);
  const color = (n: string) => css(layers.find((l) => l.name === n)?.color ?? 0xffffff);
  return (
    <div className="layerpicker" ref={root} onKeyDown={(e) => {
      if (e.key !== "Escape" || !open) return;
      e.stopPropagation();
      setOpen(false);
    }}>
      <button disabled={disabled} aria-haspopup="listbox" aria-expanded={open} aria-label={`${t("editLayer")}: ${layer}`} onClick={() => setOpen(!open)}>
        <i style={{ background: color(layer) }} />
        <span className="name">{layer}</span>
        <span className="arrow">▾</span>
      </button>
      <button className="oflayer" data-command={pick.id} disabled={pick.disabled} title={pick.hint} aria-label={pick.title} onClick={pick.run}><Icon name="brush" size={13} /></button>
      {open && (
        <div className="menu">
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
