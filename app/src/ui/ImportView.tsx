/** Nokta / GNSS içe aktarma: dosya, sütunlar, koordinat sistemi, denetim, çizime ekleme. */
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { formatCount, formatNumber, t, type MessageKey } from "../i18n";
import { errorText, exchange, fileName, pickSurvey, survey, type Peeked, type Column, type Crs, type Message, type P2, type PointCheck, type PointFormat, type SurveyDrawn, type SurveyPreview, type SurveySettings } from "./api";
import { CrsPicker } from "./CrsPicker";
import { Check, Choice, Num, Text } from "./form";
import { PlanView } from "./PlanView";
import { boxOf, Page, useActs } from "./Workspace";
import { SURVEY_DEFAULTS } from "./SurveyPanel";

const STEPS = ["File", "Columns", "System", "Check", "Done"] as const;
type Step = (typeof STEPS)[number];
const COLUMNS: readonly Column[] = ["skip", "name", "east", "north", "z", "code", "lat", "lon", "height", "note", "source"];
const SEPARATORS = ["tab", "semicolon", "comma", "space"] as const;
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const key = (s: string, ...a: (string | number)[]) => t(`import${s}` as MessageKey, ...a);
/** Listede bir kerede gösterilen uyarı. */
const WARNINGS = 20;
const CLASHES = ["replace", "skip", "renumber"] as const;
/** Adla saklanan sütun düzenleri; bu bilgisayarda kalır. */
const LAYOUTS = "nokta-duzenleri";
type Layout = { name: string; format: PointFormat };
const layoutsOf = (): Layout[] => {
  try {
    return JSON.parse(localStorage.getItem(LAYOUTS) ?? "[]") as Layout[];
  } catch {
    return [];
  }
};

/** Uyarılı satır ya da komşusu: tabloda önce gelir. */
const near = (rows: PointCheck["rows"], r: PointCheck["rows"][number]) => rows.some((x) => x.state !== "good" && Math.abs(x.index - r.index) <= 1);

export function ImportView({ target, epsg, systems, shifts, settings: given, onChange, onClose, onDrawn, onMessage, onInstrument }: {
  /** açık çizimin adı */
  target: string;
  epsg: number;
  systems: Crs[];
  /** seçilen datum parametreleri */
  shifts: readonly number[];
  settings: SurveySettings | undefined;
  onChange(s: SurveySettings): void;
  onClose(): void;
  onDrawn(at: P2[]): Promise<void>;
  onMessage(m: Message | null): void;
  /** dosya nokta listesi değil, alet dosyası */
  onInstrument(): void;
}) {
  const s = { ...SURVEY_DEFAULTS, ...given };
  const layer = s.layer.trim() || t("surveyLayerName");
  const [step, setStep] = useState<Step>("File");
  const [path, setPath] = useState("");
  const [found, setFound] = useState<SurveyPreview | null>(null);
  const [format, setFormat] = useState<PointFormat | null>(null);
  const [source, setSource] = useState<number | null>(null);
  const [check, setCheck] = useState<PointCheck | null>(null);
  const [fault, setFault] = useState("");
  /** kullanıcının kararları: ortalanacak ya da ayrı kalacak adlar, dışarıda bırakılan ya da tutulan noktalar */
  const [merge, setMerge] = useState<Record<string, boolean>>({});
  const [skip, setSkip] = useState<Record<number, boolean>>({});
  const [spot, setSpot] = useState<{ at: P2; name: string } | null>(null);
  const [drawn, setDrawn] = useState<SurveyDrawn | null>(null);
  const [clash, setClash] = useState<(typeof CLASHES)[number]>("replace");
  const [group, setGroup] = useState("");
  const [layouts, setLayouts] = useState(layoutsOf);
  const [layoutName, setLayoutName] = useState("");
  /** nokta listesi olmayan dosyanın içindekiler */
  const [shape, setShape] = useState<Peeked | null>(null);
  const [busy, act] = useActs(t("importTitle"), onMessage);
  const keepLayouts = (l: Layout[]) => {
    localStorage.setItem(LAYOUTS, JSON.stringify(l));
    setLayouts(l);
  };
  const system = (n: number) => `EPSG:${n} · ${systems.find((c) => c[0] === n)?.[1] ?? ""}`;

  const read = async (file: string, f: PointFormat | null) => {
    const r = await survey<SurveyPreview>({ do: "read", path: file, format: f });
    setPath(file);
    setFound(r);
    setFormat(f ?? r.format);
    return r;
  };
  const open = () => act(async () => {
    const file = await pickSurvey();
    if (!file) return null;
    const peeked = await exchange<Peeked>({ do: "peek", path: file });
    if (!peeked.list) {
      setPath(file);
      setSource(null);
      [setFound, setFormat, setDrawn].forEach((f) => f(null));
      setShape(peeked);
      return null;
    }
    setShape(null);
    const r = await read(file, null);
    [setMerge, setSkip].forEach((f) => f({}));
    setSource(null);
    setDrawn(null);
    if (!r.book) setStep(r.count ? "Check" : "Columns");
    return null;
  });
  const reform = (c: Partial<PointFormat>) => {
    const f = { ...format!, ...c };
    setFormat(f);
    [setMerge, setSkip].forEach((f) => f({}));
    void read(path, f).catch((e) => onMessage({ kind: "error", title: fileName(path), text: errorText(e) }));
  };

  const wanted = found && !found.book ? JSON.stringify([path, format, source, epsg, s.geoid, shifts]) : "";
  useEffect(() => {
    if (!wanted) return setCheck(null);
    let live = true;
    survey<PointCheck>({ do: "check", path, format, source, crs: epsg, geoid: s.geoid, shifts }).then((r) => live && (setCheck(r), setFault("")), (e) => live && (setCheck(null), setFault(errorText(e))));
    return () => void (live = false);
  }, [wanted]);

  const skipped = Object.keys(skip).filter((k) => skip[Number(k)]).map(Number);
  const names = check?.repeats.filter((r) => merge[r.name]).map((r) => r.name) ?? [];
  const count = check ? check.count - skipped.length - check.repeats.filter((r) => merge[r.name]).reduce((n, r) => n + r.count - 1, 0) : 0;
  const warnings = check ? check.repeats.length + check.levels.length + (check.ellipsoidal && !s.geoid ? 1 : 0) + (check.outside ? 1 : 0) + (check.missing ? 1 : 0) + (check.swapped ? 1 : 0) + (check.taken ? 1 : 0) : 0;
  const take = () => act(async () => {
    const r = await survey<SurveyDrawn>({ do: "import", path, format, source, crs: epsg, geoid: s.geoid, average: false, merge: names, skip: skipped, layer, clash, group: group.trim() || null, shifts });
    setDrawn(r);
    setStep("Done");
    await onDrawn(check!.points);
    return null;
  });
  /** Kapalı biçimleri (KML, DXF…) doğrudan çizime katar. */
  const takeShape = () => act(async () => {
    const r = await exchange<{ added: number; lost: number }>({ do: "import", path, source, crs: epsg, shifts });
    await onDrawn([]);
    setDrawn({ added: r.added, replaced: 0, missing: 0 });
    setShape(null);
    setStep("Done");
    return r.lost ? { kind: "done", title: fileName(path), text: t("importLost", formatCount(r.lost)) } : null;
  });
  /** Y ile X sütunları yer değiştirir. */
  const swap = () => reform({ columns: format!.columns.map((c) => (c === "east" ? "north" : c === "north" ? "east" : c)) });
  const plan = useMemo(() => {
    if (!spot || !check) return null;
    // noktanın çevresi: en yakın elli nokta
    const near = check.points.map((p) => ({ p, d: Math.hypot(p[0] - spot.at[0], p[1] - spot.at[1]) })).sort((a, b) => a.d - b.d).slice(0, 50).map((x) => x.p);
    const marks = check.points.length > 4000 ? near : check.points;
    return { view: boxOf([near.length ? near : [spot.at]], 0.1), notes: [...marks.map((at) => ({ at, text: "·", size: 16, color: "muted" })), { at: spot.at, text: "◎", size: 20, color: "accent" }, { at: spot.at, text: spot.name, dy: -20, mono: true, color: "accent" }] };
  }, [spot, check]);

  const done = (k: Step) => (k === "File" ? !!found && !found.book : k === "Done" ? !!drawn : !!check && (k !== "Check" || !!drawn));
  const able = (k: Step) => k === "File" || (k === "Done" ? !!drawn : !!found && !found.book);
  const badge = path && format && !found?.book && <span className="mono filebadge">{[fileName(path), t("importBy", t(`surveySeparator${capital(format.separator)}` as MessageKey).toLocaleLowerCase()), check && (check.encoding === "utf8" ? "UTF-8" : "Windows-1254")].filter(Boolean).join(" · ")}</span>;
  const geoidOff = check?.ellipsoidal && !s.geoid;
  const setGeoid = (geoid: boolean) => onChange({ ...s, geoid });

  const columns = format && (
    <section className="card">
      <h2>{t("importMap")}</h2>
      {(step === "Check" ? format.columns.map((c, i) => ({ c, i })).filter((x) => x.c !== "skip") : Array.from({ length: Math.min(30, Math.max(format.columns.length, ...(found?.rows ?? []).map((r) => r.length))) }, (_, i) => ({ c: format.columns[i] ?? "skip", i }))).map(({ c, i }) => (
        <div className="map" key={i}><span className="mono">{t("importColumn", i + 1)}</span>→
          {step === "Check" ? <span>{key(`Column${capital(c)}`)}</span> : (
            <select aria-label={t("importColumn", i + 1)} value={c} onChange={(e) => {
              const all = Array.from({ length: Math.max(format.columns.length, i + 1) }, (_, k) => format.columns[k] ?? "skip");
              reform({ columns: all.map((x, k): Column => (k === i ? (e.target.value as Column) : x === e.target.value ? "skip" : x)) });
            }}>{COLUMNS.map((v) => <option key={v} value={v}>{key(`Column${capital(v)}`)}</option>)}</select>
          )}
        </div>
      ))}
    </section>
  );
  const crs = (
    <section className="card">
      <h2>{t("importSystem")}</h2>
      <div className="systems">
        <div><small>{t("importSource")}</small>{check?.geographic ? <div className="mono">{t("importGeographic")}</div> : step === "System" ? <CrsPicker list={systems} epsg={source ?? epsg} onChange={(v) => setSource(v === epsg ? null : v)} /> : <div className="mono">{system(source ?? epsg)}</div>}</div>
        <div><small>{t("importTarget")}</small><div className="mono amber">{system(epsg)}</div></div>
        {check?.ellipsoidal && (
          <div className={s.geoid ? "geoid on" : "geoid"}>
            {s.geoid ? <p>{t("importGeoidOn")}</p> : <p>{t("importGeoidOff")}<b>{t("importEllipsoidal")}</b>{t("importGeoidOff2")}</p>}
            <button onClick={() => setGeoid(!s.geoid)}>{t(s.geoid ? "importGeoidDrop" : "importGeoidPick")}</button>
          </div>
        )}
      </div>
    </section>
  );
  const warn = (id: string, title: string, text: ReactNode, buttons?: ReactNode) => <div className="warning" key={id}><b>{title}</b><span>{text}</span>{buttons && <span className="acts">{buttons}</span>}</div>;
  const degrees = (v: number) => formatNumber(v, 7);
  const next = STEPS[STEPS.indexOf(step) + 1];

  return (
    <Page className="importpage" name={t("importTitle")} crumb={`→ ${target}`} back={t(drawn ? "spaceBack" : "importCancel")} onClose={onClose}>
      <nav aria-label={t("importSteps")}>
        {STEPS.map((k, i) => (
          <button key={k} className={done(k) && step !== k ? "step done" : "step"} aria-current={step === k ? "step" : undefined} disabled={!able(k)} onClick={() => (setStep(k), setSpot(null))}>
            <i>{done(k) && step !== k ? "✓" : i + 1}</i>{key(`Step${k}`)}
          </button>
        ))}
      </nav>
      <div className="main">
        <div className="title"><h1>{key(`Step${step}`)}</h1>{badge}</div>
        {fault && step !== "File" && <p className="warn" role="alert">{fault}</p>}

        {step === "File" && (
          <section className="card stack">
            <p>{t("importHint")}</p>
            {found?.book && <p className="warn" role="alert">{t("importInstrument", fileName(path))}</p>}
            <div className="row">
              <button className="primary" disabled={busy} onClick={open}>{t("importPick")}</button>
              {found?.book && <button onClick={onInstrument}>{t("importSurvey")}</button>}
            </div>
            {shape && (
              <>
                <p><b className="mono">{fileName(path)}</b>: {([[shape.points, "importPoints"], [shape.lines, "importLines"], [shape.areas, "importAreas"], [shape.others, "importOthers"]] as [number, MessageKey][]).filter(([n]) => n).map(([n, k]) => t(k, formatCount(n))).join(", ") || t("importNothing")}</p>
                {shape.skipped > 0 && <p className="warn">{t("importLost", formatCount(shape.skipped))}</p>}
                <div className="systempick"><span>{t("importSource")}</span>{shape.epsg !== null || shape.geographic ? <b className="mono">{shape.geographic ? t("importGeographic") : system(shape.epsg!)}</b> : <CrsPicker list={systems} epsg={source ?? epsg} onChange={(v) => setSource(v === epsg ? null : v)} />}<span>→</span><b className="mono amber">{system(epsg)}</b></div>
                <div className="row"><button className="primary" disabled={busy || shape.points + shape.lines + shape.areas + shape.others === 0} onClick={takeShape}>{t("importShape")}</button></div>
              </>
            )}
          </section>
        )}

        {step === "Columns" && format && found && (
          <>
            <section className="card fields">
              <Choice label={t("surveySeparator")} value={format.separator} options={SEPARATORS.map((v) => [v, t(`surveySeparator${capital(v)}` as MessageKey)] as const)} onChange={(separator) => reform({ separator })} />
              <Num label={t("surveySkip")} value={format.skip} min={0} max={1e6} onChange={(v) => v !== null && Number.isInteger(v) && reform({ skip: v })} />
              <Choice label={t("importDecimal")} value={format.decimal ?? "point"} options={[["point", t("importDecimalPoint")], ["comma", t("importDecimalComma")]]} onChange={(decimal) => reform({ decimal })} />
              <Choice label={t("importEncoding")} value={format.encoding ?? found.encoding} options={[["utf8", "UTF-8"], ["windows1254", "Windows-1254"]]} onChange={(encoding) => reform({ encoding })} />
            </section>
            <section className="card fields">
              <Choice label={t("importLayouts")} value="" options={[["", t("importLayoutPick")], ...layouts.map((l) => [l.name, l.name] as const)]} onChange={(v) => {
                const l = layouts.find((l) => l.name === v);
                if (l) (setLayoutName(l.name), reform(l.format));
              }} />
              <Text label={t("dialogName")} value={layoutName} onChange={setLayoutName} />
              <button disabled={!layoutName.trim()} onClick={() => keepLayouts([...layouts.filter((l) => l.name !== layoutName.trim()), { name: layoutName.trim(), format }])}>{t("exportKeep")}</button>
              {layouts.some((l) => l.name === layoutName.trim()) && <button onClick={() => keepLayouts(layouts.filter((l) => l.name !== layoutName.trim()))}>{t("exportForget")}</button>}
            </section>
            {found.swapped && <div className="warning"><b>{t("importSwapped")}</b><span>{t("importSwappedText")}</span><span className="acts"><button onClick={swap}>{t("importSwap")}</button></span></div>}
            {columns}
            <div className="scroll framed"><table className="pt"><thead><tr>{Array.from({ length: Math.max(1, ...found.rows.map((r) => r.length)) }, (_, i) => <th key={i}>{t("importColumn", i + 1)}</th>)}</tr></thead>
              <tbody>{found.rows.map((r, i) => <tr key={i}>{r.map((c, k) => <td key={k}>{c}</td>)}</tr>)}</tbody></table></div>
          </>
        )}
        {step === "System" && crs}

        {step === "Check" && check && format && (
          <>
            <div className="cards">{columns}{crs}</div>
            <section className="card">
              <div className="verdict">
                <h2>{t("importVerdict")}</h2>
                <span><b className="mono">{formatCount(check.count)}</b> {t("importRead")}</span>
                <span className={check.bad.length ? "bad" : "good"} title={check.bad.slice(0, 50).join(", ")}>{t("importErrors", formatCount(check.bad.length))}</span>
                <span className={warnings ? "amber" : "good"}>{t("importWarnings", formatCount(warnings))}</span>
              </div>
              {check.bad.length > 0 && warn("bad", t("importUnread"), check.faults.length ? check.faults.slice(0, 6).map((f) => t(f.text ? "importFault" : "importFaultEmpty", f.line, key(`Column${capital(f.column)}`), f.text)).join(" · ") + (check.bad.length > 6 ? "…" : "") : t("importUnreadText", check.bad.slice(0, 10).join(", ") + (check.bad.length > 10 ? "…" : "")), <button onClick={() => setStep("Columns")}>{t("importStepColumns")}</button>)}
              {check.swapped && warn("swapped", t("importSwapped"), t("importSwappedText"), <button onClick={swap}>{t("importSwap")}</button>)}
              {check.taken > 0 && warn("taken", t("importTaken"), t("importTakenText", formatCount(check.taken)), CLASHES.map((k) => <button key={k} aria-pressed={clash === k} onClick={() => setClash(k)}>{key(`Clash${capital(k)}`)}</button>))}
              {check.outside > 0 && warn("outside", t("importOutside"), t("importOutsideText", formatCount(check.outside), system(epsg)), <button onClick={() => setStep("System")}>{t("importSystem")}</button>)}
              {check.repeats.slice(0, WARNINGS).map((r) => warn(`r${r.name}`, t("importRepeat"), <><span className="mono">{r.name}</span> {t("importRepeatText", formatCount(r.count))} <span className="mono">{formatNumber(r.spread, 3)} m</span></>, (
                <>
                  <button aria-pressed={merge[r.name] === true} onClick={() => setMerge({ ...merge, [r.name]: true })}>{t("importAverage")}</button>
                  <button aria-pressed={merge[r.name] === false} onClick={() => setMerge({ ...merge, [r.name]: false })}>{t(r.count === 2 ? "importBoth" : "importAll")}</button>
                </>
              )))}
              {check.repeats.length > WARNINGS && warn("more", t("importRepeat"), t("importMore", formatCount(check.repeats.length - WARNINGS)), <button onClick={() => setMerge(Object.fromEntries(check.repeats.map((r) => [r.name, true])))}>{t("importAverageAll")}</button>)}
              {check.levels.slice(0, WARNINGS).map((l) => warn(`l${l.index}`, t("importLevel"), <><span className="mono">{l.name}</span> {t(l.dz < 0 ? "importLower" : "importHigher", formatNumber(Math.abs(l.dz), Math.abs(l.dz) < 10 ? 1 : 0))}</>, (
                <>
                  <button aria-pressed={spot?.at === l.at} onClick={() => setSpot(spot?.at === l.at ? null : { at: l.at, name: l.name })}>{t("importMapShow")}</button>
                  <button aria-pressed={!!skip[l.index]} onClick={() => setSkip({ ...skip, [l.index]: !skip[l.index] })}>{t("importSkip")}</button>
                </>
              )))}
              {check.levels.length > WARNINGS && warn("moreLevels", t("importLevel"), t("importMore", formatCount(check.levels.length - WARNINGS)), <button onClick={() => setSkip(Object.fromEntries(check.levels.map((l) => [l.index, true])))}>{t("importSkipAll")}</button>)}
              {geoidOff && warn("geoid", t("importHeight"), t("importNoGeoid"), <button onClick={() => setGeoid(true)}>{t("importGeoidPick")}</button>)}
              {check.missing > 0 && warn("missing", t("importHeight"), t("surveyNoGeoid", formatCount(check.missing)))}
              {plan && <div className="where"><PlanView label={t("importMapLabel", spot!.name)} view={plan.view} shapes={[]} notes={plan.notes} /></div>}
            </section>
            <div className="scroll framed">
              <table className="pt">
                <colgroup>{[10, 14, 14, 11, 14, 15, 9, 13].map((w, i) => <col key={i} style={{ width: `${w}%` }} />)}</colgroup>
                <thead><tr><th className="l">{t("importNo")}</th><th>{t(check.geographic ? "importLat" : "importFromEast")}</th><th>{t(check.geographic ? "importLon" : "importFromNorth")}</th><th>{t(check.ellipsoidal ? "importH" : "importZ")}</th><th>{t("importEast")}</th><th>{t("importNorth")}</th><th className="l">{t("importColumnCode")}</th><th className="l">{t("importState")}</th></tr></thead>
                <tbody>
                  {[...check.rows].sort((a, b) => Number(near(check.rows, b)) - Number(near(check.rows, a))).map((r) => (
                    <tr key={r.index} className={skip[r.index] ? "off" : r.state === "good" ? undefined : "care"}>
                      <td className="l">{r.name}</td>
                      {r.from.map((v, k) => <td key={k}>{check.geographic ? degrees(v) : formatNumber(v, 3)}</td>)}
                      <td>{r.h === null ? "" : formatNumber(r.h, 3)}</td><td>{formatNumber(r.at[0], 3)}</td><td>{formatNumber(r.at[1], 3)}</td>
                      <td className="l">{r.code}</td><td className="l state">{skip[r.index] ? t("importSkipped") : key(`State${capital(r.state)}`)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {check.count > check.rows.length && <p className="key">{t("importRows", formatCount(check.rows.length), formatCount(check.count))}</p>}
          </>
        )}

        {step === "Done" && drawn && (
          <section className="card stack">
            <p><b className="mono">{formatCount(drawn.added)}</b> {t("importAdded", layer)}</p>
            {drawn.replaced > 0 && <p>{t("surveyReplaced", formatCount(drawn.replaced))}</p>}
            {!!drawn.skipped && <p>{t("importClashSkipped", formatCount(drawn.skipped))}</p>}
            {!!drawn.renamed && <p>{t("importClashRenamed", formatCount(drawn.renamed))}</p>}
            {skipped.length > 0 && <p>{t("importLeft", formatCount(skipped.length))}</p>}
            <div className="row"><button className="primary" onClick={onClose}>{t("spaceBack")}</button><button onClick={() => setStep("File")}>{t("importAgain")}</button></div>
          </section>
        )}
        {step !== "File" && step !== "Done" && (
          <div className="foot">
            {step === "Check" && <><Text label={t("surveyLayer")} value={s.layer} placeholder={t("surveyLayerName")} onChange={(layer) => onChange({ ...s, layer })} />
              <Text label={t("importGroup")} value={group} placeholder={t("importGroupNone")} onChange={setGroup} />
              {!!check?.repeats.length && <Check label={t("importAverageAll")} value={check.repeats.every((r) => merge[r.name])} onChange={(on) => setMerge(Object.fromEntries(check.repeats.map((r) => [r.name, on])))} />}</>}
            <button className="end" onClick={() => setStep(STEPS[STEPS.indexOf(step) - 1])}>{t("importBack")}</button>
            {step === "Check" ? <button className="primary" disabled={busy || !count} onClick={take}>{t("importTake", formatCount(count))}</button> : <button className="primary" disabled={!check} onClick={() => setStep(next)}>{t("importNext")}</button>}
          </div>
        )}
      </div>
    </Page>
  );
}
