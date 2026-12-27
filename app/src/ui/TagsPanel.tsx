/** Ekran etiketleri ile çizgi kalınlığı ve imleç panelleri. Değişiklik anında görünür; ikisi de kullanıcının ayarlarındadır, çizime yazılmaz. */
import { useState, type ReactNode } from "react";
import { t, type MessageKey } from "../i18n";
import { Num, PanelHead } from "./form";
import { CURSOR_START, setSettings, tagShow, TAGS, useSettings, type Settings, type TagKind, type TagShow } from "./settings";

/** Hazır etiket takımları. */
export const TAG_SETS: readonly { name: MessageKey; show: TagShow }[] = [
  { name: "tagSetPlain", show: tagShow() },
  { name: "tagSetLand", show: tagShow("name", "level", "corner", "triangle") },
  { name: "tagSetParcel", show: tagShow("areaName", "area", "length") },
  { name: "tagSetCheck", show: tagShow("name", "level", "length", "corner", "areaName", "area", "triangle") },
];
/** Hazır imleçler. */
export const CURSOR_SETS: readonly { name: MessageKey; set: Partial<Settings> }[] = [
  { name: "cursorSmall", set: { cursor: 3, cursorWidth: 1, pickBox: 4, snapMark: 10 } },
  { name: "cursorMedium", set: { cursor: 10, cursorWidth: 1, pickBox: 6, snapMark: 12 } },
  { name: "cursorWhole", set: { cursor: 100, cursorWidth: 1, pickBox: 6, snapMark: 14 } },
  { name: "cursorBig", set: { cursor: 100, cursorWidth: 2.5, pickBox: 10, snapReach: 16, snapMark: 22 } },
];
const holds = (s: Settings, set: Partial<Settings>) => Object.entries(set).every(([k, v]) => s[k as keyof Settings] === v);
const sameShow = (a: TagShow, b: TagShow) => TAGS.every((k) => a[k] === b[k]);
export const cursorSetOn = holds;
export const tagSetOn = (s: Settings, show: TagShow) => sameShow(s.tags, show);
/** Sonsuz imleci açar; kapatınca eski boyuna döner. */
export const toggleEndless = (s: Settings) => setSettings(s.cursor >= 100 ? { cursor: s.cursorBefore >= 100 ? 0 : s.cursorBefore } : { cursorBefore: s.cursor, cursor: 100 });

function Chips({ list, onSave, label }: { label: string; list: { name: string; on: boolean; run(): void; drop?(): void }[]; onSave(name: string): void }) {
  const [name, setName] = useState<string | null>(null);
  const save = () => {
    if (name?.trim()) onSave(name.trim());
    setName(null);
  };
  return (
    <div className="chips" role="group" aria-label={label}>
      {list.map((c) => (
        <span key={c.name} className="chip" data-on={c.on || undefined}>
          <button aria-pressed={c.on} onClick={c.run}>{c.name}</button>
          {c.drop && <button className="drop1" aria-label={t("setDrop", c.name)} title={t("setDrop", c.name)} onClick={c.drop}>×</button>}
        </span>
      ))}
      {name === null ? <span className="chip"><button onClick={() => setName("")}>+ {t("setSave")}</button></span>
        : <input autoFocus aria-label={t("setName")} placeholder={t("setName")} value={name} onChange={(e) => setName(e.target.value)} onBlur={save} onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") save();
          if (e.key === "Escape") setName(null);
        }} />}
    </div>
  );
}
const Switch = ({ label, note, value, sample, onChange }: { label: string; note?: string; value: boolean; sample?: string; onChange(v: boolean): void }) => (
  <label className="switch"><input type="checkbox" role="switch" checked={value} onChange={(e) => onChange(e.target.checked)} /><span>{label}{note && <small>{note}</small>}</span>{sample && <output>{sample}</output>}</label>
);
const Slide = ({ label, value, min, max, step = 1, text, ends, onChange }: { label: string; value: number; min: number; max: number; step?: number; text: string; ends?: [string, string]; onChange(v: number): void }) => (
  <label className="slide"><span>{label}<output>{text}</output></span><input type="range" aria-label={label} aria-valuetext={text} min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />{ends && <small><i>{ends[0]}</i><i>{ends[1]}</i></small>}</label>
);
const COLORS = ["#eceef1", "#4cc9f0", "#ffc700", "#5bd778", "#f0705a"];
function Colors({ label, value, auto, onChange }: { label: string; value: string; auto: string; onChange(v: string): void }) {
  return (
    <div className="colors" role="group" aria-label={label}>
      <span>{t("tagColor")}</span>
      <button aria-pressed={!value} onClick={() => onChange("")}>{auto}</button>
      {COLORS.map((c) => <button key={c} className="dot1" aria-pressed={value === c} aria-label={c} style={{ background: c }} onClick={() => onChange(c)} />)}
      <label title={t("tagOwnColor")}>+<input type="color" aria-label={`${label}: ${t("tagOwnColor")}`} value={value || COLORS[0]} onChange={(e) => onChange(e.target.value)} /></label>
    </div>
  );
}

/** Etiketler ve kalınlık. */
export function TagsPanel({ weights, onWeights, picked, onWrite, onClose }: { weights: boolean; onWeights(): void; picked: number; onWrite(): void; onClose(): void }) {
  const s = useSettings();
  const one = (k: TagKind, note?: MessageKey) => <Switch key={k} label={t(`tag_${k}`)} note={note && t(note)} value={s.tags[k]} onChange={(v) => setSettings({ tags: { ...s.tags, [k]: v } })} />;
  const part = (title: MessageKey, children: ReactNode) => <section aria-label={t(title)}><h3>{t(title)}</h3>{children}</section>;
  return (
    <aside className="terrain looks" aria-label={t("tagsTitle")}>
      <PanelHead title={t("tagsTitle")} onClose={onClose} />
      <div className="panelpage">
        <Chips label={t("tagSets")} onSave={(name) => setSettings({ tagSets: [...s.tagSets.filter((o) => o.name !== name), { name, show: s.tags }] })} list={[
          ...TAG_SETS.map((k) => ({ name: t(k.name), on: tagSetOn(s, k.show), run: () => setSettings({ tags: k.show }) })),
          ...s.tagSets.map((k) => ({ name: k.name, on: tagSetOn(s, k.show), run: () => setSettings({ tags: k.show }), drop: () => setSettings({ tagSets: s.tagSets.filter((o) => o !== k) }) })),
        ]} />
        {part("wordPoint", [one("name"), one("level"), one("code")])}
        {part("tagLine", [one("length"), one("corner", "tagCornerNote"), one("bearing")])}
        {part("tagAreas", [one("areaName", "tagAreaNote"), one("area"), one("triangle")])}
        {part("tagWeight", (
          <>
            <Switch label={t("show_weights")} value={weights} onChange={onWeights} />
            <Switch label={t("c_thickPicked")} sample={`${s.thickPx} px`} value={s.thick} onChange={(thick) => setSettings({ thick })} />
            {s.thick && <Slide label={t("tagThick")} text={`${s.thickPx} px`} value={s.thickPx} min={1} max={8} onChange={(thickPx) => setSettings({ thickPx })} />}
          </>
        ))}
        {part("tagText", (
          <>
            <Num label={t("tagSize")} value={s.tagSize} min={8} max={32} onChange={(v) => v !== null && setSettings({ tagSize: v })} />
            <Switch label={t("tagApart")} note={t("tagApartNote")} value={s.tagsApart} onChange={(tagsApart) => setSettings({ tagsApart })} />
          </>
        ))}
        <div className="applyrow"><button className="primary" disabled={!picked || !TAGS.some((k) => k !== "triangle" && s.tags[k])} onClick={onWrite}>{t("tagWrite")}</button></div>
        <p className="hint">{t("tagNote")}</p>
      </div>
    </aside>
  );
}

/** İmleç. */
export function CursorPanel({ onClose }: { onClose(): void }) {
  const s = useSettings();
  const own = Object.fromEntries(Object.keys(CURSOR_START).map((k) => [k, s[k as keyof Settings]])) as Partial<Settings>;
  const px = (v: number) => `${v} px`;
  return (
    <aside className="terrain looks" aria-label={t("c_cursor")}>
      <PanelHead title={t("c_cursor")} onClose={onClose} />
      <div className="panelpage">
        <Chips label={t("cursorSets")} onSave={(name) => setSettings({ cursorSets: [...s.cursorSets.filter((o) => o.name !== name), { name, set: own }] })} list={[
          ...CURSOR_SETS.map((k) => ({ name: t(k.name), on: holds(s, k.set), run: () => setSettings(k.set) })),
          ...s.cursorSets.map((k) => ({ name: k.name, on: holds(s, k.set), run: () => setSettings(k.set), drop: () => setSettings({ cursorSets: s.cursorSets.filter((o) => o !== k) }) })),
        ]} />
        <Slide label={t("cursorSize")} value={s.cursor} min={0} max={100} text={s.cursor >= 100 ? t("cursorAll") : s.cursor ? `%${s.cursor}` : "40 px"} ends={[t("cursorSmall"), t("cursorScreen")]} onChange={(cursor) => setSettings({ cursor, ...(cursor < 100 ? { cursorBefore: cursor } : {}) })} />
        <Slide label={t("cursorWidth")} value={s.cursorWidth} min={1} max={4} step={0.5} text={px(s.cursorWidth)} onChange={(cursorWidth) => setSettings({ cursorWidth })} />
        <Slide label={t("cursorOpacity")} value={s.cursorOpacity} min={10} max={100} step={5} text={`%${s.cursorOpacity}`} onChange={(cursorOpacity) => setSettings({ cursorOpacity })} />
        <Colors label={t("cursorColor")} value={s.cursorColor} auto={t("cursorAuto")} onChange={(cursorColor) => setSettings({ cursorColor })} />
        <section aria-label={t("cursorBox")}><h3>{t("cursorBox")}</h3>
          <Slide label={t("cursorPick")} value={s.pickBox} min={2} max={25} text={px(s.pickBox)} onChange={(pickBox) => setSettings({ pickBox })} />
          <Colors label={t("cursorPickColor")} value={s.pickColor} auto={t("cursorAuto")} onChange={(pickColor) => setSettings({ pickColor })} />
        </section>
        <section aria-label={t("cursorSnap")}><h3>{t("cursorSnap")}</h3>
          <Slide label={t("cursorReach")} value={s.snapReach} min={4} max={30} text={px(s.snapReach)} onChange={(snapReach) => setSettings({ snapReach })} />
          <Slide label={t("cursorMark")} value={s.snapMark} min={8} max={32} text={px(s.snapMark)} onChange={(snapMark) => setSettings({ snapMark })} />
          <Colors label={t("cursorMarkColor")} value={s.snapColor} auto={t("cursorAuto")} onChange={(snapColor) => setSettings({ snapColor })} />
        </section>
        <section aria-label={t("cursorWays")}><h3>{t("cursorWays")}</h3>
          <Switch label={t("cursorBeside")} value={s.badge} onChange={(badge) => setSettings({ badge })} />
          <Switch label={t("cursorLevel")} note={t("cursorLevelNote")} value={s.cursorLevel} onChange={(cursorLevel) => setSettings({ cursorLevel })} />
          <Switch label={t("cursorQuiet")} note={t("cursorQuietNote")} value={s.cursorQuiet} onChange={(cursorQuiet) => setSettings({ cursorQuiet })} />
          <Switch label={t("cursorTurn")} value={s.cursorTurn} onChange={(cursorTurn) => setSettings({ cursorTurn })} />
        </section>
        <div className="tools"><button onClick={() => setSettings(CURSOR_START)}>{t("cursorReset")}</button></div>
      </div>
    </aside>
  );
}
