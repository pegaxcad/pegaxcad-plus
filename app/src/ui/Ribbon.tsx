import { useState } from "react";
import type { Layer } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";
import { css } from "../render/texts";
import type { Tool } from "./EditPanel";
import { useDismiss } from "./Header";
import { Icon, type IconName } from "./icons";

/** Şeritteki gruplar; `transform` ve `stakeout` ölçü panelini açar, ötekiler çizim aracıdır. */
const GROUPS = [
  ["ribbonDraw", ["segment", "line", "polygon", "point", "text"]],
  ["ribbonChange", ["move", "copy", "offset", "extend", "trim"]],
  ["ribbonMeasure", ["measure", "area", "azimuth"]],
  ["ribbonCoordinate", ["transform", "stakeout"]],
] as const satisfies readonly (readonly [MessageKey, readonly IconName[]])[];
export type RibbonItem = (typeof GROUPS)[number][1][number];

interface Props {
  disabled: boolean;
  /** seçili çizim aracı */
  tool: Tool | "";
  layers: Layer[];
  layer: string;
  onPick(item: RibbonItem): void;
  onLayer(name: string): void;
  /** yeni katman ekler ya da rengini değiştirir */
  onChangeLayer(name: string, color: number): void;
}

export function Ribbon({ disabled, tool, layers, layer, onPick, onLayer, onChangeLayer }: Props) {
  return (
    <div className="ribbon" role="toolbar" aria-label={t("ribbon")}>
      {GROUPS.map(([title, items]) => (
        <div key={title} className="group" role="group" aria-label={t(title)}>
          <div>
            {items.map((k) => {
              const name = `edit${k[0].toUpperCase()}${k.slice(1)}` as MessageKey;
              return (
                <button key={k} aria-pressed={tool === k} disabled={disabled} title={t(`${name}Hint` as MessageKey)} onClick={() => onPick(k)}>
                  <Icon name={k} />
                  {t(name)}
                </button>
              );
            })}
          </div>
          <div className="label" aria-hidden="true">{t(title)}</div>
        </div>
      ))}
      <div className="group last">
        <LayerPicker disabled={disabled} layers={layers} layer={layer} onLayer={onLayer} onChangeLayer={onChangeLayer} />
        <div className="label" aria-hidden="true">{t("ribbonLayer")}</div>
      </div>
    </div>
  );
}

function LayerPicker({ disabled, layers, layer, onLayer, onChangeLayer }: Pick<Props, "disabled" | "layers" | "layer" | "onLayer" | "onChangeLayer">) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const root = useDismiss(open, () => setOpen(false));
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
      {open && (
        <div className="menu">
          <div role="listbox" aria-label={t("editLayer")}>
            {layers.map((l) => (
              <button key={l.name} role="option" aria-selected={l.name === layer} onClick={() => (onLayer(l.name), setOpen(false))}>
                <i style={{ background: css(l.color) }} />
                <span className="name">{l.name}</span>
              </button>
            ))}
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
