import { useState, type ReactNode, type Ref } from "react";
import { formatCount, parseNumber, t, type MessageKey } from "../i18n";
import { SNAP_KINDS, type Angles, type BatchState, type FenceMode, type SnapKind } from "./api";
import type { Command } from "./commands";
import { PICKS, type Fence, type Modes } from "./EditPanel";
import { FENCE_MODES } from "./fence";
import { Glyph } from "./glyphs";
import { useDismiss } from "./Header";
import { Icon } from "./icons";
import type { SettingName } from "./SettingsView";
import { setSettings, useSettings } from "./settings";
import { unitName } from "./units";

const FENCES: readonly Fence[] = ["auto", "inside", "crossing"];

function Choice<T extends string>({ label, value, list, onChange }: { label: string; value: T; list: readonly (readonly [T, string])[]; onChange(v: T): void }) {
  const [open, setOpen] = useState(false);
  const root = useDismiss(open, () => setOpen(false));
  return (
    <div className="choice" ref={root} onKeyDown={(e) => e.key === "Escape" && open && (e.stopPropagation(), setOpen(false))}>
      <button aria-haspopup="listbox" aria-expanded={open} aria-label={`${label}: ${list.find(([k]) => k === value)?.[1]}`} title={label} onClick={() => setOpen(!open)}>{list.find(([k]) => k === value)?.[1]}</button>
      {open && (
        <div className="menu" role="listbox" aria-label={label}>
          {list.map(([k, name]) => <button key={k} role="option" aria-selected={k === value} onClick={() => (onChange(k), setOpen(false))}>{name}</button>)}
        </div>
      )}
    </div>
  );
}

/** Açık yakalama türleri simgeleriyle; tıklayınca listesi açılır. */
function Snaps({ off }: { off: boolean }) {
  const s = useSettings();
  const [open, setOpen] = useState(false);
  const root = useDismiss(open, () => setOpen(false));
  const turn = (k: SnapKind) => setSettings({ snaps: s.snaps.includes(k) ? s.snaps.filter((o) => o !== k) : [...s.snaps, k] });
  return (
    <div className="choice snaps" ref={root} onKeyDown={(e) => e.key === "Escape" && open && (e.stopPropagation(), setOpen(false))}>
      <button aria-haspopup="true" aria-expanded={open} aria-label={t("snapKinds")} title={`${t("snapKinds")}: ${s.snaps.map((k) => t(`snap_${k}`)).join(", ")}`} data-off={off || undefined} data-kinds={s.snaps.join(" ")} onClick={() => setOpen(!open)}>
        {s.snaps.length ? SNAP_KINDS.filter((k) => s.snaps.includes(k)).map((k) => <Glyph key={k} kind={k} />) : t("snapNone")}
      </button>
      {open && <div className="menu" role="menu" aria-label={t("snapKinds")}>{SNAP_KINDS.map((k) => <button key={k} role="menuitemcheckbox" aria-checked={s.snaps.includes(k)} onClick={() => turn(k)}><Glyph kind={k} />{t(`snap_${k}`)}</button>)}</div>}
    </div>
  );
}

interface Props {
  renderer: string;
  angles: Angles;
  /** çizimde çit varsa kipi */
  fence: FenceMode | null;
  onFence(m: FenceMode): void;
  modes: Modes;
  onModes(change: Partial<Modes>): void;
  scaleBox: Ref<HTMLInputElement>;
  onScale(n: number): void;
  /** kipin komutu */
  command(k: keyof Modes): Command;
  /** çizgi kalınlığı gösteriminin komutu */
  weights: Command;
  /** seçili nesne sayısı */
  picked: number;
  layer: string;
  onLayer(): void;
  /** standarda uymayan katman ve nesne sayısı; standart yoksa null */
  odd: number | null;
  onOdd(): void;
  onSetting(k: SettingName): void;
  /** arka plandaki çıktı */
  batch: BatchState | null;
  onStop(): void;
  /** diskte değişen referans sayısı */
  changedRefs: number;
  onRefs(): void;
  /** imleç koordinatı */
  place: ReactNode;
  /** model ve pafta sekmeleri */
  sheets: ReactNode;
  /** koordinat sistemi */
  children: ReactNode;
}

/** Alt satır, soldan sağa: model ve paftalar, seçim sayısı, imleç, yalnız simgeli kipler, seçim ve çit kipi, geçerli katman, ölçek, sistem, birimler. */
export function StatusBar({ angles, fence, onFence, renderer, modes, onModes, scaleBox, onScale, command, weights, picked, layer, onLayer, odd, onOdd, onSetting, batch, onStop, changedRefs, onRefs, place, sheets, children }: Props) {
  const s = useSettings();
  const mode = (k: "snap" | "ortho" | "polar" | "grid" | "track" | "tip") => {
    const c = command(k);
    return <button key={k} className="sg" data-command={c.id} aria-pressed={modes[k]} title={t(k === "tip" ? "statusTipTitle" : (`${c.id}Title` as MessageKey))} onClick={c.run}><Icon name={c.icon!} />{k === "tip" ? t("statusTip") : c.title}</button>;
  };
  const unit = (k: SettingName, text: string) => <button title={t(`set_${k}` as MessageKey)} onClick={() => onSetting(k)}>{text}</button>;
  return (
    <footer data-renderer={renderer}>
      {sheets}
      {picked > 0 && <span className="picked">{t("statusPicked", formatCount(picked))}</span>}
      {place}
      <span className="modes">
      {(["grid", "ortho", "polar", "snap", "tip"] as const).map(mode)}
      <button className="sg" data-command={weights.id} aria-pressed={weights.on} disabled={weights.disabled} title={t("statusWeightsTitle")} onClick={weights.run}><Icon name={weights.icon!} />{t("statusWeights")}</button>
      {mode("track")}
      </span>
      <span className="extras">
        <Snaps off={!modes.snap} />
        <Choice label={t("pickMode")} value={modes.pick} list={PICKS.map((k) => [k, t(`pick_${k}`)] as const)} onChange={(pick) => onModes({ pick })} />
        {fence ? <Choice label={t("fenceMode")} value={fence} list={FENCE_MODES.map((k) => [k, t(`fence_${k}`)] as const)} onChange={onFence} />
          : <Choice label={t("fenceMode")} value={modes.fence} list={FENCES.map((k) => [k, t(`fence_${k}`)] as const)} onChange={(fence) => onModes({ fence })} />}
        <button className="current" title={t("ribbonLayer")} onClick={onLayer}>{layer}</button>
        {batch?.running && <span className="batch" role="status"><progress max={batch.total} value={batch.done} aria-label={t("batchTitle")} /> {t("batchDone", formatCount(batch.done), formatCount(batch.total))} <button data-command="printStop" onClick={onStop}>{t("batchStop")}</button></span>}
        {changedRefs > 0 && <button className="refschanged" title={t("refChangedTitle")} onClick={onRefs}>{t("refChanged", formatCount(changedRefs))}</button>}
        {!!odd && <button className="oddcount" title={t("standardShow")} onClick={onOdd}>{t("stdCount", formatCount(odd))}</button>}
        <form title={t("scaleTitle")} onSubmit={(e) => {
          e.preventDefault();
          const box = e.currentTarget.elements.namedItem("scale") as HTMLInputElement;
          const n = parseNumber(box.value.replace(/^\s*1\s*[/:]/, "").replace(/\s/g, ""));
          box.blur();
          if (n && n > 0) onScale(n);
        }}>
          1/<input ref={scaleBox} name="scale" aria-label={t("scaleBox")} autoComplete="off" onFocus={(e) => e.target.select()} onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Escape") e.currentTarget.blur();
          }} />
        </form>
      </span>
      {children}
      <span className="units">{unit("units_length", unitName("length"))}·<button title={`${t("set_angle")}: ${t(angles.unit === "grad" ? "angleGrad" : "angleDegree")} · ${t(angles.geodetic ? "angleGeodetic" : "angleMath")}`} onClick={() => onSetting("angle")}>{angles.unit === "grad" ? t("angleGrad").toLowerCase() : "°"} {angles.geodetic ? "K↻" : "D↺"}</button>·{unit("digits", (10 ** -s.digits).toFixed(s.digits))}</span>
    </footer>
  );
}
