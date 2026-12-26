/** Koordinat araçları: nokta ve liste dönüşümü, datum parametreleri, izdüşüm düzeltmesi, çizimin sistemini değiştirme. */
import { useEffect, useMemo, useState } from "react";
import { formatCount, formatNumber, locale, parseNumber, t } from "../i18n";
import { errorText, exchange, fileName, measureJob, pickOutput, type Converted, type Crs, type Message, type NamedPoint, type ShiftSet } from "./api";
import { CrsPicker } from "./CrsPicker";
import { Check, Choice } from "./form";
import { Page, useActs } from "./Workspace";

const GEOGRAPHIC = 4326;
const SHOWN = 500;
/** `ad a b kot` satırları; ad yoksa sıra numarası. Ayraç boşluk, noktalı virgül ya da sekmedir. */
export function parsePoints(text: string): { points: NamedPoint[]; bad: number[] } {
  const points: NamedPoint[] = [];
  const bad: number[] = [];
  text.split("\n").forEach((line, i) => {
    if (!line.trim() || /^\s*[#*]/.test(line)) return;
    const w = line.trim().split(/[\s;]+/);
    // iki ya da üç sayı koordinattır; dördüncü sözcük varsa ilki addır
    const named = w.length > 3 || !Number.isFinite(parseNumber(w[0]) ?? NaN);
    const [a, b, z] = (named ? w.slice(1) : w).map((v) => parseNumber(v));
    if (a == null || b == null || !Number.isFinite(a) || !Number.isFinite(b) || Number.isNaN(z ?? 0)) return void bad.push(i + 1);
    points.push([named ? w[0] : String(points.length + 1), a, b, z ?? null]);
  });
  return { points, bad };
}

export function CoordView({ path, epsg, systems, shifts, points: drawn, onShifts, onMoved, onClose, onMessage }: {
  path: string; epsg: number; systems: Crs[]; shifts: readonly number[];
  /** çizimin seçili ya da görünen noktaları */
  points(): Promise<NamedPoint[]>;
  onShifts(l: number[]): void;
  /** çizim yeni sisteme geçti */
  onMoved(epsg: number): Promise<void>;
  onClose(): void; onMessage(m: Message | null): void;
}) {
  const [text, setText] = useState("");
  const [from, setFrom] = useState(epsg);
  const [to, setTo] = useState(epsg);
  const [geo, setGeo] = useState({ from: false, to: true });
  const [geoid, setGeoid] = useState<"0" | "1" | "-1">("0");
  const [sets, setSets] = useState<{ datum: string | null; accuracy: number | null; sets: ShiftSet[] }[]>([]);
  const [r, setR] = useState<{ points: Converted[]; accuracy: number | null } | null>(null);
  const [fault, setFault] = useState("");
  const [zone, setZone] = useState(epsg);
  const [busy, act] = useActs(t("coordTitle"), onMessage);
  const { points, bad } = useMemo(() => parsePoints(text), [text]);
  const [a, b] = [geo.from ? GEOGRAPHIC : from, geo.to ? GEOGRAPHIC : to];
  const input = JSON.stringify([points, a, b, geoid, shifts]);
  useEffect(() => {
    if (!points.length) return setR(null), setFault("");
    let live = true;
    const timer = setTimeout(() => measureJob<{ points: Converted[]; accuracy: number | null }>({ do: "convert", points, from: a, to: b, shifts, geoid: Number(geoid) }).then((v) => live && (setR(v), setFault("")), (e) => live && (setR(null), setFault(errorText(e)))), 200);
    return () => (clearTimeout(timer), void (live = false));
  }, [input]);
  // dönüşüme giren sistemlerin datumları
  const used = JSON.stringify([...new Set([...(geo.from ? [] : [from]), ...(geo.to ? [] : [to]), ...(zone === epsg ? [] : [epsg, zone])])]);
  useEffect(() => {
    let live = true;
    void Promise.all((JSON.parse(used) as number[]).map((crs) => measureJob<{ datum: string | null; accuracy: number | null; sets: ShiftSet[] }>({ do: "shifts", crs }).catch(() => null))).then((l) => {
      if (!live) return;
      const all = l.filter((x) => x !== null && x.sets.length > 0) as { datum: string | null; accuracy: number | null; sets: ShiftSet[] }[];
      setSets(all.filter((x, i) => all.findIndex((y) => y.datum === x.datum) === i));
    });
    return () => void (live = false);
  }, [used]);
  const degrees = b === GEOGRAPHIC;
  const digits = degrees ? 9 : 4;
  const head = [t("importNo"), t(degrees ? "latitude" : "east"), t(degrees ? "longitude" : "north"), "Z", t("identifyScale"), t("coordGround")];
  const save = () => act(async () => {
    const file = await pickOutput(path, t("coordSuffix"), ["csv", "txt", "xlsx"]);
    if (!file || !r) return null;
    await exchange({ do: "table", path: file, title: t("coordTitle"), head, rows: r.points.map((p) => [p.name, p.at[0], p.at[1], p.z, p.scale, p.ground]), decimals: digits, comma: locale === "tr" });
    return { kind: "done", title: t("saved", fileName(file)), text: t("exportDone", formatCount(r.points.length)) };
  });
  const list = (s: { datum: string | null; accuracy: number | null; sets: ShiftSet[] }) => {
    const own = s.sets.find((x) => shifts.includes(x.code)) ?? s.sets.find((x) => x.chosen);
    return (
      <div key={s.datum} className="shiftset">
        <Choice label={`${s.datum} → WGS84`} value={String(own?.code ?? "")} options={[...(own ? [] : [["", t("coordNoSet")] as const]), ...s.sets.map((x) => [String(x.code), `${x.name} · ${x.accuracy === null ? "?" : `${formatNumber(x.accuracy, x.accuracy < 1 ? 2 : 0)} m`} · EPSG:${x.code}`] as const)]}
          onChange={(v) => {
            const rest = shifts.filter((k) => !s.sets.some((x) => x.code === k));
            const x = s.sets.find((x) => String(x.code) === v);
            onShifts(!x || x.chosen ? rest : [...rest, x.code]);
          }} />
        {own && <p className="hint">{own.area} · {t(own.seven ? "coordSeven" : "coordThree")}: <span className="mono">{[...own.t, ...(own.seven ? [...own.r, own.ds] : [])].join("  ")}</span></p>}
      </div>
    );
  };
  return (
    <Page className="importpage coordpage" name={t("coordTitle")} crumb={fileName(path)} back={t("spaceBack")} onClose={onClose}>
      <div className="main">
        <div className="cards">
          <section className="card stack">
            <h2>{t("coordInput")}</h2>
            <textarea rows={8} spellCheck={false} wrap="off" className="mono" aria-label={t("coordInput")} placeholder={geo.from ? "P1  39.92077  32.85411  940.2" : "P1  465436.826  4204429.105  940.2"} value={text} onChange={(e) => setText(e.target.value)} />
            <p className="hint">{t(geo.from ? "coordInputGeo" : "coordInputHint")}</p>
            {bad.length > 0 && <p className="warn" role="alert">{t("cadBad", bad.slice(0, 12).join(", "))}</p>}
            <div className="row"><button onClick={() => act(async () => {
              const l = await drawn();
              setGeo((g) => ({ ...g, from: false }));
              setFrom(epsg);
              setText(l.map((p) => p.map((v) => (v === null ? "" : String(v).replace(/\s+/g, "_"))).join("  ").trim()).join("\n"));
              return null;
            })}>{t("coordFromDrawing")}</button></div>
          </section>
          <section className="card stack">
            <h2>{t("importSystem")}</h2>
            <div className="systempick"><span>{t("importSource")}</span><Check label={t("importGeographic")} value={geo.from} onChange={(v) => setGeo({ ...geo, from: v })} />{!geo.from && <CrsPicker list={systems} epsg={from} onChange={setFrom} />}</div>
            <div className="systempick"><span>{t("importTarget")}</span><Check label={t("importGeographic")} value={geo.to} onChange={(v) => setGeo({ ...geo, to: v })} />{!geo.to && <CrsPicker list={systems} epsg={to} onChange={setTo} />}</div>
            <Choice label={t("coordHeight")} value={geoid} options={[["0", t("coordKeep")], ["1", t("coordToOrthometric")], ["-1", t("coordToEllipsoid")]]} onChange={(v) => setGeoid(v as typeof geoid)} />
            {sets.map(list)}
          </section>
        </div>
        {fault && <p className="warn" role="alert">{fault}</p>}
        {r && (
          <section className="card stack">
            <div className="verdict"><h2>{t("coordResult")}</h2><span>{t("coordAccuracy")}: <b className="mono">{r.accuracy === null ? t("coordExact") : `± ${formatNumber(r.accuracy, r.accuracy < 1 ? 2 : 1)} m`}</b></span>
              {r.points.some((p) => !p.inside) && <span className="amber">{t("importOutsideText", formatCount(r.points.filter((p) => !p.inside).length), `EPSG:${b === GEOGRAPHIC ? a : b}`)}</span>}
              <button disabled={busy} onClick={save}>{t("coordSave")}</button></div>
            <div className="scroll framed"><table className="pt"><thead><tr>{head.map((h) => <th key={h}>{h}</th>)}</tr></thead>
              <tbody>{r.points.slice(0, SHOWN).map((p, i) => (
                <tr key={i} className={p.inside ? undefined : "care"}><td className="l">{p.name}</td><td>{formatNumber(p.at[0], digits)}</td><td>{formatNumber(p.at[1], digits)}</td><td>{p.z === null ? "–" : formatNumber(p.z, 4)}</td>
                  <td>{p.scale === null ? "–" : formatNumber(p.scale, 9)}</td><td>{p.ground === null ? "–" : formatNumber(p.ground, 2)}</td></tr>
              ))}</tbody></table></div>
            {r.points.length > SHOWN && <p className="hint">{t("surveyMore", formatCount(r.points.length - SHOWN))}</p>}
          </section>
        )}
        <section className="card stack">
          <h2>{t("coordDrawing")}</h2>
          <p className="hint">{t("coordDrawingHint")}</p>
          <div className="systempick"><span>EPSG:{epsg} →</span><CrsPicker list={systems} epsg={zone} onChange={setZone} />
            <button className="primary" disabled={busy || zone === epsg} onClick={() => act(async () => {
              const done = await measureJob<{ added: number; lost: number }>({ do: "move", from: epsg, to: zone, shifts });
              await onMoved(zone);
              return { kind: "done", title: t("coordTitle"), text: t("coordMoved", formatCount(done.added), `EPSG:${zone}`) + (done.lost ? ` ${t("coordLost", formatCount(done.lost))}` : "") };
            })}>{t("coordMove")}</button></div>
        </section>
      </div>
    </Page>
  );
}
