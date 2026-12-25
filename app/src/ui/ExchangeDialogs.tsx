/** Dışa aktarma, aplikasyon listesi ve nokta grubu pencereleri. */
import { useEffect, useMemo, useState } from "react";
import { formatCount, formatNumber, locale, parseNumber, t, type MessageKey } from "../i18n";
import { editAsk, errorText, exchange, fileName, measureJob, pickOutput, survey, writeReport, type Column, type Crs, type ExportScope, type Message, type P2, type PointFormat, type SavedFence, type SavedQuery, type StakeRow } from "./api";
import { CrsPicker } from "./CrsPicker";
import { Dialog } from "./Dialog";
import { Check, Choice, Field, Num, Text } from "./form";

const LISTS = ["csv", "txt", "xlsx"] as const;
const SHAPES = ["kml", "kmz", "geojson", "shp", "dxf", "dwg", "ncz"] as const;
type Kind = (typeof LISTS)[number] | (typeof SHAPES)[number];
const COLUMNS: readonly Exclude<Column, "skip">[] = ["name", "east", "north", "z", "code", "lat", "lon", "height", "note", "source"];
const SEPARATORS = ["semicolon", "comma", "tab", "space"] as const;
const GEOGRAPHIC = 4326;
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);

/** Adla saklanan dışa aktarma ayarı; bu bilgisayarda kalır. */
interface Setup { name: string; kind: Kind; columns: Column[]; separator: PointFormat["separator"]; comma: boolean; decimals: number; head: boolean; to: number | null }
const read = <T,>(key: string): T[] => {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "[]") as T[];
  } catch {
    return [];
  }
};
const START: Setup = { name: "", kind: "csv", columns: ["name", "east", "north", "z", "code"], separator: "semicolon", comma: false, decimals: 3, head: true, to: null };

interface Common {
  path: string;
  epsg: number;
  visible: readonly boolean[];
  selection: readonly number[];
  shifts: readonly number[];
  onMessage(m: Message): void;
  onClose(): void;
}

export function ExportDialog({ path, epsg, systems, visible, selection, groups, sets, fence, shifts, onMessage, onClose }: Common & { systems: Crs[]; groups: readonly { name: string; ids: number[] }[]; sets: readonly { name: string }[]; fence: SavedFence | null }) {
  const [s, setS] = useState<Setup>(START);
  const [saved, setSaved] = useState(() => read<Setup>("disaAktarma"));
  const [scope, setScope] = useState(selection.length ? "ids" : "all");
  const [busy, setBusy] = useState(false);
  const [fault, setFault] = useState("");
  const set = (c: Partial<Setup>) => setS({ ...s, ...c });
  const list = (LISTS as readonly string[]).includes(s.kind);
  const wanted: ExportScope = scope === "ids" ? { kind: "ids", ids: [...selection] } : scope === "fence" && fence ? { kind: "fence", fence: fence.fence, mode: fence.mode }
    : scope.startsWith("set:") ? { kind: "set", name: scope.slice(4) } : scope.startsWith("group:") ? { kind: "ids", ids: groups.find((g) => g.name === scope.slice(6))?.ids ?? [] } : { kind: "all" };
  const scopes: [string, string][] = [["all", t("exportAll")], ...(selection.length ? [["ids", t("exportSelected", formatCount(selection.length))] as [string, string]] : []), ...(fence ? [["fence", t("exportFence")] as [string, string]] : []),
    ...sets.map((q): [string, string] => [`set:${q.name}`, q.name]), ...groups.map((g): [string, string] => [`group:${g.name}`, g.name])];
  const save = async () => {
    setBusy(true);
    setFault("");
    try {
      const file = await pickOutput(path, t("exportSuffix"), [s.kind]);
      if (!file) return;
      const to = s.to === epsg ? null : s.to;
      let count: number;
      if (list) {
        const format: PointFormat = { separator: s.separator, columns: s.columns, skip: 0, decimals: s.decimals, decimal: s.comma ? "comma" : "point" };
        // coğrafi sütunlar her sistemde yazılır; hedef sistem yalnız düzlem değerlerini değiştirir
        count = await survey<number>({ do: "export", path: file, format, crs: epsg, visible, scope: wanted, to: to === GEOGRAPHIC ? null : to, shifts, head: s.head ? s.columns.map((c) => t(`importColumn${capital(c)}` as MessageKey)) : [] });
      } else {
        const r = await exchange<{ written?: number; count?: number; lost?: number } | number>({ do: "export", path: file, scope: wanted, visible, crs: epsg, to, title: fileName(path).replace(/\.[^.]*$/, ""), area: t("editArea"), shifts });
        count = typeof r === "number" ? r : (r.written ?? r.count ?? 0);
      }
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("exportDone", formatCount(count)) });
      onClose();
    } catch (e) {
      setFault(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  const keep = (l: Setup[]) => {
    localStorage.setItem("disaAktarma", JSON.stringify(l));
    setSaved(l);
  };
  const move = (c: Column, by: number) => {
    const i = s.columns.indexOf(c);
    const to = i + by;
    if (to < 0 || to >= s.columns.length) return;
    const l = [...s.columns];
    [l[i], l[to]] = [l[to], l[i]];
    set({ columns: l });
  };
  return (
    <Dialog title={t("exportTitle")} onClose={onClose} wide>
      <div className="exportdialog">
        <div className="pair">
          <Choice label={t("exportKind")} value={s.kind} options={[...LISTS, ...SHAPES].map((k) => [k, t(`exportKind_${k}` as MessageKey)] as const)} onChange={(kind) => set({ kind })} />
          <Choice label={t("exportScope")} value={scope} options={scopes} onChange={setScope} />
        </div>
        {list ? (
          <>
            <fieldset><legend>{t("exportColumns")}</legend>
              <ul className="columns">
                {[...s.columns, ...COLUMNS.filter((c) => !s.columns.includes(c))].map((c) => {
                  const name = t(`importColumn${capital(c)}` as MessageKey);
                  const on = s.columns.includes(c);
                  return (
                    <li key={c}>
                      <Check label={name} value={on} onChange={(v) => set({ columns: v ? [...s.columns, c] : s.columns.filter((x) => x !== c) })} />
                      {on && <><button aria-label={t("exportUp", name)} disabled={s.columns[0] === c} onClick={() => move(c, -1)}>↑</button><button aria-label={t("exportDown", name)} disabled={s.columns.at(-1) === c} onClick={() => move(c, 1)}>↓</button></>}
                    </li>
                  );
                })}
              </ul>
            </fieldset>
            <div className="pair">
              {s.kind !== "xlsx" && <Choice label={t("surveySeparator")} value={s.separator} options={SEPARATORS.map((v) => [v, t(`surveySeparator${capital(v)}` as MessageKey)] as const)} onChange={(separator) => set({ separator, comma: separator === "comma" ? false : s.comma })} />}
              <Num label={t("editDigits")} value={s.decimals} min={0} max={9} onChange={(v) => v !== null && Number.isInteger(v) && set({ decimals: v })} />
            </div>
            {s.kind !== "xlsx" && s.separator !== "comma" && <Check label={t("exportComma")} value={s.comma} onChange={(comma) => set({ comma })} />}
            <Check label={t("exportHead")} value={s.head} onChange={(head) => set({ head })} />
          </>
        ) : <p className="hint">{t(`exportNote_${["kml", "kmz"].includes(s.kind) ? "kml" : ["geojson", "shp"].includes(s.kind) ? "gis" : "cad"}`)}</p>}
        {!["kml", "kmz"].includes(s.kind) && (
          <div className="row systempick">
            <span>{t("exportSystem")}</span>
            <CrsPicker list={systems} epsg={s.to === null || s.to === GEOGRAPHIC ? epsg : s.to} onChange={(to) => set({ to: to === epsg ? null : to })} />
            {["geojson", "shp"].includes(s.kind) && <Check label={t("exportGeographic")} value={s.to === GEOGRAPHIC} onChange={(on) => set({ to: on ? GEOGRAPHIC : null })} />}
          </div>
        )}
        <div className="row">
          <select aria-label={t("exportSaved")} value="" onChange={(e) => {
            const found = saved.find((q) => q.name === e.target.value);
            if (found) setS({ ...START, ...found });
          }}><option value="">{t("exportSaved")}</option>{saved.map((q) => <option key={q.name}>{q.name}</option>)}</select>
          <Text label={t("dialogName")} value={s.name} onChange={(name) => set({ name })} />
          <button disabled={!s.name.trim()} onClick={() => keep([...saved.filter((q) => q.name !== s.name.trim()), { ...s, name: s.name.trim() }])}>{t("exportKeep")}</button>
          {saved.some((q) => q.name === s.name.trim()) && <button onClick={() => keep(saved.filter((q) => q.name !== s.name.trim()))}>{t("exportForget")}</button>}
        </div>
        {fault && <p className="warn" role="alert">{fault}</p>}
        <div className="acts"><button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={busy || (list && !s.columns.length)} onClick={() => void save()}>{t("exportRun")}</button></div>
      </div>
    </Dialog>
  );
}

interface Stakeout { station: { name: string; at: P2; z: number | null }; back: { name: string; at: P2; z: number | null } | null; rows: StakeRow[] }
/** Aplikasyon listesi: durulan noktadan her noktaya semt, bakılan noktadan açı ve mesafe. */
export function StakeoutDialog({ path, epsg, systems, visible, selection, onMessage, onClose }: Common & { systems: Crs[] }) {
  const [station, setStation] = useState("");
  const [back, setBack] = useState("");
  const [r, setR] = useState<Stakeout | null>(null);
  const [fault, setFault] = useState("");
  const input = JSON.stringify([station.trim(), back.trim()]);
  useEffect(() => {
    if (!station.trim()) return setR(null), setFault("");
    let live = true;
    const timer = setTimeout(() => measureJob<Stakeout>({ do: "stakeout", station, back: back.trim() || null, ids: [...selection], visible }).then((v) => live && (setR(v), setFault("")), (e) => live && (setR(null), setFault(errorText(e)))), 200);
    return () => (clearTimeout(timer), void (live = false));
  }, [input]);
  const head = [t("importNo"), t("east"), t("north"), "Z", t("measureAzimuth"), ...(r?.back ? [t("stakeAngle")] : []), t("stakeDistance")];
  const cells = (x: StakeRow) => [x.name, x.at[0], x.at[1], x.z, x.azimuth, ...(r?.back ? [x.angle] : []), x.distance];
  const digits = [0, 3, 3, 3, 4, ...(r?.back ? [4] : []), 3];
  const save = async () => {
    try {
      const file = await pickOutput(path, t("stakeSuffix"), ["pdf", "xlsx", "csv"]);
      if (!file || !r) return;
      if (/\.pdf$/i.test(file)) {
        const place = (p: Stakeout["station"]) => `${p.name}  ${formatNumber(p.at[0], 3)}  ${formatNumber(p.at[1], 3)}${p.z === null ? "" : `  ${formatNumber(p.z, 3)}`}`;
        await writeReport(file, { title: t("stakeTitle"), subtitle: fileName(path), footer: `EPSG:${epsg} ${systems.find((c) => c[0] === epsg)?.[1] ?? ""}`, blocks: [
          { kind: "rows", rows: [[t("stakeStation"), place(r.station)], ...(r.back ? [[t("stakeBack"), place(r.back)] as [string, string]] : [])] },
          { kind: "table", head, rows: r.rows.map((x) => cells(x).map((v, i) => (v === null ? "–" : typeof v === "string" ? v : formatNumber(v, digits[i])))) },
        ] });
      } else await exchange({ do: "table", path: file, title: t("stakeTitle"), head, rows: r.rows.map(cells), decimals: 4, comma: locale === "tr" });
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("exportDone", formatCount(r.rows.length)) });
      onClose();
    } catch (e) {
      setFault(errorText(e));
    }
  };
  return (
    <Dialog title={t("stakeTitle")} onClose={onClose} wide>
      <p className="hint">{t(selection.length ? "stakeSelected" : "stakeVisible")}</p>
      <div className="pair"><Text label={t("stakeStation")} value={station} placeholder="P12" onChange={setStation} /><Text label={t("stakeBack")} value={back} placeholder="P47" onChange={setBack} /></div>
      {fault && <p className="warn" role="alert">{fault}</p>}
      {r && (
        <div className="scroll"><table className="pt"><thead><tr>{head.map((h) => <th key={h}>{h}</th>)}</tr></thead>
          <tbody>{r.rows.slice(0, 200).map((x, k) => <tr key={k}>{cells(x).map((v, i) => <td key={i}>{v === null ? "–" : typeof v === "string" ? v : formatNumber(v, digits[i])}</td>)}</tr>)}</tbody></table></div>
      )}
      {r && r.rows.length > 200 && <p className="hint">{t("surveyMore", formatCount(r.rows.length - 200))}</p>}
      <div className="acts"><button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!r} onClick={() => void save()}>{t("stakeSave")}</button></div>
    </Dialog>
  );
}

const COLORS = ["#ff8800", "#4cc9f0", "#3fb950", "#ff7ad9", "#ffe14d", "#b48cff"];
const quoted = (s: string) => (/^[\p{L}\d_./-]+$/u.test(s) ? s : `"${s.replaceAll('"', "")}"`);
/** Nokta grubu: kod, kot ve numara kuralından canlı küme; üyeleri çizimde grubun rengiyle görünür. */
export function PointGroupDialog({ saved, visible, onSaved, onClose }: { saved: readonly SavedQuery[]; visible: readonly boolean[]; onSaved(l: SavedQuery[]): void; onClose(): void }) {
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [low, setLow] = useState("");
  const [high, setHigh] = useState("");
  const [first, setFirst] = useState("");
  const [last, setLast] = useState("");
  const [color, setColor] = useState(COLORS[0]);
  const [count, setCount] = useState<number | null>(null);
  const text = useMemo(() => {
    const tr = locale === "tr";
    const [and, between] = tr ? ["ve", "arasında"] : ["and", "between"];
    const range = (field: string, a: string, b: string) => {
      const [p, q] = [parseNumber(a), parseNumber(b)];
      if (p !== null && q !== null) return `${field} ${between} ${p} ${q}`;
      return p !== null ? `${field} >= ${p}` : q !== null ? `${field} <= ${q}` : "";
    };
    return [tr ? "tür = nokta" : "type = point", code.trim() && `${tr ? "kod" : "code"} = ${quoted(code.trim())}`, range(tr ? "kot" : "elevation", low, high), range("no", first, last)].filter(Boolean).join(` ${and} `);
  }, [code, low, high, first, last]);
  useEffect(() => {
    let live = true;
    editAsk(text, visible, [], null).then((r) => live && setCount("ids" in r ? r.ids.length : null), () => live && setCount(null));
    return () => void (live = false);
  }, [text]);
  return (
    <Dialog title={t("pointGroupTitle")} onClose={onClose}>
      <Text label={t("dialogName")} value={name} onChange={setName} />
      <Text label={t("importColumnCode")} value={code} placeholder="ZEMIN" onChange={setCode} />
      <div className="pair"><Text label={t("groupLevelFrom")} value={low} onChange={setLow} /><Text label={t("groupLevelTo")} value={high} onChange={setHigh} /></div>
      <div className="pair"><Text label={t("groupNumberFrom")} value={first} onChange={setFirst} /><Text label={t("groupNumberTo")} value={last} onChange={setLast} /></div>
      <Field label={t("groupColor")}><input type="color" value={color} onChange={(e) => setColor(e.target.value)} /></Field>
      <p className="hint mono">{text}</p>
      <p role="status">{count === null ? "–" : t("queryFound", formatCount(count))}</p>
      <div className="acts"><button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!name.trim() || count === null} onClick={() => (onSaved([...saved.filter((q) => q.name !== name.trim()), { name: name.trim(), text, live: true, color }]), onClose())}>{t("dialogSave")}</button></div>
    </Dialog>
  );
}
