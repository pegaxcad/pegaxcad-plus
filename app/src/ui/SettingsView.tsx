import { useState, type ReactNode } from "react";
import { formatNumber, locale, LOCALES, parseNumber, t, type Locale, type MessageKey } from "../i18n";
import type { Angles, SavedView, SnapKind } from "./api";
import { SNAP_KINDS } from "./api";
import { Dialog } from "./Dialog";
import { Glyph } from "./glyphs";
import { UNIT_LIST, type Measure, type Units } from "./units";
import { setLanguage, setSettings, useSettings, type Settings } from "./settings";

/** Ayarlar ve öbekleri; Ctrl+K bunları adıyla bulur. */
export const SETTING_GROUPS = {
  look: ["theme", "language", "cursor", "badge", "fade", "hiddenLayer"],
  view: ["zoomStep", "animate", "pxmm", "trueNorth", "follow", "quickRight"],
  map: ["map", "satellite", "mapPlot"],
  select: ["pickBox", "clickNew", "pickList", "pickFill", "pickInside", "gripLimit", "shared"],
  snap: ["snapReach", "snapOrder", "tentative", "polarStep"],
  units: ["units_length", "units_area", "units_volume", "unitDigits", "digits", "angle", "angleWay"],
  safety: ["backup", "backupKeep", "who", "watch"],
} as const;
export type SettingName = (typeof SETTING_GROUPS)[keyof typeof SETTING_GROUPS][number];
export const settingTitle = (k: SettingName) => t(`set_${k}` as MessageKey);

/** Ekranda ölçülen çizginin boyu, CSS pikseli. */
const RULER = 400;

/** Ekranın gerçek ölçüsü: çizgi cetvelle ölçülür. */
export function Ruler({ onDone }: { onDone?(): void }) {
  const { pxmm } = useSettings();
  const [text, setText] = useState(pxmm ? formatNumber(RULER / pxmm, 1) : "");
  const v = parseNumber(text);
  const ok = !!v && v > 20 && v < 1000;
  return (
    <form className="ruler" onSubmit={(e) => {
      e.preventDefault();
      if (!ok) return;
      setSettings({ pxmm: RULER / v });
      onDone?.();
    }}>
      <i style={{ width: RULER }} />
      <label>{t("rulerLength")}<input value={text} aria-invalid={!!text && !ok} inputMode="decimal" onChange={(e) => setText(e.target.value)} />mm</label>
      <button className="primary" disabled={!ok}>{t("editApply")}</button>
    </form>
  );
}
/** İlk açılışta sorulur; geçilirse 96 dpi sayılır. */
export function Calibration({ onClose }: { onClose(): void }) {
  const skip = () => {
    setSettings({ pxmm: 96 / 25.4 });
    onClose();
  };
  return (
    <Dialog title={t("rulerTitle")} onClose={skip}>
      <p className="hint">{t("rulerText")}</p>
      <Ruler onDone={onClose} />
      <div className="acts"><button onClick={skip}>{t("rulerSkip")}</button></div>
    </Dialog>
  );
}

/** Yakalama türlerinin önceliği; öndeki kazanır. */
function SnapOrder() {
  const { snapOrder } = useSettings();
  // sonradan eklenen türler sonda durur
  const list: SnapKind[] = [...snapOrder, ...SNAP_KINDS.filter((k) => !snapOrder.includes(k))];
  const swap = (i: number, j: number) => setSettings({ snapOrder: list.with(i, list[j]).with(j, list[i]) });
  return (
    <ol className="snaporder">
      {list.map((k, i) => <li key={k}><Glyph kind={k} /><span>{t(`snap_${k}`)}</span><button aria-label={t("orderUp", t(`snap_${k}`))} disabled={!i} onClick={() => swap(i, i - 1)}>↑</button><button aria-label={t("orderDown", t(`snap_${k}`))} disabled={i === list.length - 1} onClick={() => swap(i, i + 1)}>↓</button></li>)}
    </ol>
  );
}

/** Ayar penceresi. `at`: vurgulanan ayar; `north`: grid kuzeyinin coğrafi kuzeyden farkı, radyan. */
export function SettingsView({ at, north, angles, onAngles, units, onUnits, user, onClose }: { /** projenin gösterim birimleri */ units: Units; onUnits(u: Units): void; /** işletim sistemindeki kullanıcı */ user: string; at: SettingName | null; north: number | null; /** projenin açı birimi ve yönü */ angles: Angles; onAngles(a: Angles): void; onClose(): void }) {
  const s = useSettings();
  const check = (k: { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings]) => <input type="checkbox" checked={s[k]} onChange={(e) => setSettings({ [k]: e.target.checked })} />;
  const select = <T extends string>(value: T, list: readonly (readonly [T, string])[], set: (v: T) => void) => (
    <select value={value} onChange={(e) => set(e.target.value as T)}>{list.map(([k, name]) => <option key={k} value={k}>{name}</option>)}</select>
  );
  const range = (k: "cursor" | "fade", min: number, max: number, text: string) => (
    <span className="range"><input type="range" min={min} max={max} step={5} value={s[k]} onChange={(e) => setSettings({ [k]: Number(e.target.value) })} /><output>{text}</output></span>
  );
  const pixels = (k: "pickBox" | "snapReach", min: number, max: number) => <span className="range"><input type="number" min={min} max={max} value={s[k]} onChange={(e) => e.target.validity.valid && e.target.value && setSettings({ [k]: Number(e.target.value) })} /><output>px</output></span>;
  const unit = (kind: Measure) => select(units[kind], Object.entries(UNIT_LIST[kind]).map(([k, [name]]) => [k, name] as const), (v) => onUnits({ ...units, [kind]: v }));
  const fields: Record<SettingName, ReactNode> = {
    theme: select(s.theme, [["dark", t("themeDark")], ["light", t("themeLight")]], (theme) => setSettings({ theme })),
    language: select(locale, Object.entries(LOCALES) as [Locale, string][], setLanguage),
    cursor: range("cursor", 0, 100, s.cursor ? `%${s.cursor}` : "40 px"),
    badge: check("badge"),
    fade: range("fade", 10, 100, `%${s.fade}`),
    zoomStep: select(String(s.zoomStep), ["1.1", "1.25", "1.5", "2"].map((v) => [v, `×${v}`] as const), (v) => setSettings({ zoomStep: Number(v) })),
    animate: check("animate"),
    pxmm: <Ruler />,
    trueNorth: <span className="range">{check("trueNorth")}<output>{north === null ? "–" : t("northDifference", formatNumber((north * 200) / Math.PI, 4), formatNumber((north * 180) / Math.PI, 4))}</output></span>,
    follow: check("follow"),
    quickRight: check("quickRight"),
    map: select(s.map, [["", t("mapNone")], ["street", t("mapStreet")], ["satellite", t("mapSatellite")]], (map) => setSettings({ map })),
    satellite: <input value={s.satellite} spellCheck={false} placeholder="https://…/{z}/{x}/{y}" onChange={(e) => setSettings({ satellite: e.target.value.trim() })} />,
    mapPlot: check("mapPlot"),
    units_length: unit("length"),
    units_area: unit("area"),
    units_volume: unit("volume"),
    unitDigits: <span className="range">{(["length", "area", "volume", "angle"] as const).map((k, i) => <input key={k} type="number" min={0} max={8} aria-label={`${t("set_unitDigits")}: ${k === "angle" ? t("set_angle") : t(`set_units_${k}`)}`} value={units.digits[i]} onChange={(e) => e.target.validity.valid && e.target.value && onUnits({ ...units, digits: units.digits.with(i, Number(e.target.value)) as Units["digits"] })} />)}</span>,
    backup: select(String(s.backup), [0, 1, 5, 10, 30].map((v) => [String(v), v ? t("minutes", String(v)) : t("off")] as const), (v) => setSettings({ backup: Number(v) })),
    backupKeep: <input type="number" min={1} max={100} value={s.backupKeep} onChange={(e) => e.target.validity.valid && e.target.value && setSettings({ backupKeep: Number(e.target.value) })} />,
    who: <input value={s.who} placeholder={user} onChange={(e) => setSettings({ who: e.target.value.slice(0, 80) })} />,
    watch: check("watch"),
    digits: select(String(s.digits), ["0", "1", "2", "3", "4"].map((v) => [v, formatNumber(10 ** -Number(v), Number(v))] as const), (v) => setSettings({ digits: Number(v) })),
    // projeninki değişir; sonraki projeler de bununla başlar
    angle: select(angles.unit, [["grad", t("angleGrad")], ["degree", t("angleDegree")]], (unit) => (setSettings({ angle: unit }), onAngles({ ...angles, unit }))),
    angleWay: select(angles.geodetic ? "geodetic" : "math", [["geodetic", t("angleGeodetic")], ["math", t("angleMath")]], (v) => onAngles({ ...angles, geodetic: v === "geodetic" })),
    pickBox: pixels("pickBox", 2, 25),
    clickNew: check("clickNew"),
    hiddenLayer: select(s.hiddenLayer, [["ask", t("hiddenAsk")], ["keep", t("hiddenKeep")], ["drop", t("hiddenDrop")]], (hiddenLayer) => setSettings({ hiddenLayer })),
    pickList: check("pickList"),
    pickFill: check("pickFill"),
    pickInside: check("pickInside"),
    gripLimit: <input type="number" min={0} max={100000} value={s.gripLimit} onChange={(e) => e.target.validity.valid && e.target.value && setSettings({ gripLimit: Number(e.target.value) })} />,
    shared: check("shared"),
    snapReach: pixels("snapReach", 4, 30),
    tentative: check("tentative"),
    polarStep: select(String(s.polarStep), [5, 9, 10, 15, 18, 22.5, 30, 45, 90].map((v) => [String(v), `${formatNumber(v, v % 1 ? 1 : 0)}° · ${formatNumber(v / 0.9, 2).replace(/[.]?0+$/, "")} g`] as const), (v) => setSettings({ polarStep: Number(v) })),
    snapOrder: <SnapOrder />,
  };
  return (
    <Dialog title={t("settings")} onClose={onClose} wide>
      <div className="settings">
        {(Object.keys(SETTING_GROUPS) as (keyof typeof SETTING_GROUPS)[]).map((g) => (
          <section key={g}>
            <h2 className="sec">{t(`setGroup_${g}`)}</h2>
            {SETTING_GROUPS[g].map((k) => (
              // cetvelin kendi formu ve alanı vardır
              <div key={k} role="group" aria-label={settingTitle(k)} className={k === at ? "set here" : "set"} ref={(el) => void (k === at && el && !el.dataset.seen && ((el.dataset.seen = "1"), el.scrollIntoView({ block: "center" }), el.querySelector<HTMLElement>("select, input")?.focus()))}>
                <span>{settingTitle(k)}<small>{t(`set_${k}Hint` as MessageKey)}</small></span>
                {fields[k]}
              </div>
            ))}
          </section>
        ))}
      </div>
    </Dialog>
  );
}

/** Kayıtlı görünümler: uygula, adını değiştir, sil. */
export function ViewsDialog({ views, onChange, onApply, onClose }: { views: readonly SavedView[]; onChange(v: SavedView[]): void; onApply(v: SavedView): void; onClose(): void }) {
  return (
    <Dialog title={t("views")} onClose={onClose}>
      {!views.length && <p className="hint">{t("viewsNone")}</p>}
      <ul className="views">
        {views.map((v, i) => (
          <li key={i}>
            <input aria-label={t("dialogName")} value={v.name} onChange={(e) => onChange(views.with(i, { ...v, name: e.target.value }))} />
            <kbd>{v.key && `Alt+${v.key}`}</kbd>
            <button onClick={() => (onApply(v), onClose())}>{t("viewApply")}</button>
            <button onClick={() => onChange(views.filter((_, k) => k !== i))}>{t("editDelete")}</button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
