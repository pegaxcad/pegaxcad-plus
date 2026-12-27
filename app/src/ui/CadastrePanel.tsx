import { useEffect, useImperativeHandle, useState, type Ref, type RefObject } from "react";
import type { Layer } from "../drawing/wire";
import { formatCount, formatNumber, formatSheet, parseNumber, t, type MessageKey } from "../i18n";
import {
  cadastre, errorText, fileName, pickOutput, writeText, type Arrangement, type CadastreSettings, type Message, type P2, type ParcelList, type ParcelMerge, type ParcelSplit, type ParcelTaking, type SplitBy, type SplitWay,
} from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { Check, Choice, csv, Field, Num, Table, Text, PanelHead, useHold, type OnHold } from "./form";

/** `pegax_project::CadastreSettings::default` */
export const CADASTRE_DEFAULTS: CadastreSettings = {
  parcels: "", names: "", network: false, titles: "", accuracy: 0, zone: "", margin: 0, public: [], site: "", plots: "", plotNames: "", limit: 45, lots: "",
};
const TABS = ["list", "split", "taking", "arrange"] as const;
type Tab = (typeof TABS)[number];
const COLOR = "#4fb3d9";
const PICK = "#f2a33a";
/** Tabloda gösterilen satır; çizelgede hepsi vardır. */
const SHOWN = 200;
/** köşe tutma, piksel */
const SNAP = 12;

const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
const m2 = (v: number) => formatNumber(v, 2);
const plain = (v: number) => formatSheet(v, 2);
const rate = (v: number) => formatNumber(v, 7);
const gcd = (a: number, b: number): number => (b ? gcd(b, a % b) : a);

export interface CadastreHandle {
  click(p: { x: number; y: number }): void;
  /** `layer`'daki parseli bölmeye başlar; `at` parselin içindedir. */
  split(layer: string, at: P2): void;
}
interface Props {
  ref: Ref<CadastreHandle>;
  open: boolean;
  onClose(): void;
  onHold: OnHold;
  canvas: RefObject<CanvasHandle | null>;
  /** açık dosya; çıktının adı ondan önerilir */
  path: string;
  layers: readonly Layer[];
  /** çizim değişince sonuçlar yenilenir */
  revision: number;
  settings: CadastreSettings | undefined;
  onChange(s: CadastreSettings): void;
  onDrawn(): Promise<void>;
  onMessage(m: Message | null): void;
}

export function CadastrePanel({ ref, open, onClose, onHold, canvas, path, layers, revision, settings: given, onChange, onDrawn, onMessage }: Props) {
  const s = { ...CADASTRE_DEFAULTS, ...given };
  const [tab, setTab] = useState<Tab>("list");
  const [list, setList] = useState<ParcelList | null>(null);
  const [parts, setParts] = useState<ParcelSplit | null>(null);
  const [merge, setMerge] = useState<ParcelMerge | null>(null);
  const [taking, setTaking] = useState<ParcelTaking | null>(null);
  const [plan, setPlan] = useState<Arrangement | null>(null);
  const [mode, setMode] = useState<"split" | "merge">("split");
  const [way, setWay] = useState<SplitWay>("across");
  const [by, setBy] = useState<SplitBy>("count");
  const [sizes, setSizes] = useState("2");
  /** ifraz edilecek parselde tıklanan yer ve o anki köşe tutma uzaklığı */
  const [at, setAt] = useState<{ p: P2; near: number } | null>(null);
  const [picks, setPicks] = useState<{ name: string; at: P2 }[]>([]);
  /** parselin planda gösterilmesi bekleniyor */
  const [pointing, setPointing] = useState(true);
  useHold(open && tab === "split" && pointing && !!s.parcels, () => setPointing(false), onHold);
  const [target, setTarget] = useState("");
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const set = (c: Partial<CadastreSettings>) => onChange({ ...s, ...c });
  const splitting = tab === "split" && mode === "split";
  const numbers = sizes.split(/[\s;]+/).filter(Boolean).map(parseNumber);
  const wanted = numbers.some((v) => v === null) ? [] : (numbers as number[]);
  const splitJob = (draw: boolean) => ({ do: "split", settings: s, at: at!.p, near: way === "point" ? at!.near : 0, way, by, sizes: wanted, draw }) as const;

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("cadastre"), text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  // sonuç, girdi ya da çizim değiştikçe yenilenir
  const input = JSON.stringify([tab, revision, s, tab === "split" && [mode, way, by, sizes, at, picks]]);
  useEffect(() => {
    if (!open) return;
    let live = true;
    const ready = s.parcels && (tab === "list" || tab === "taking" || (tab === "arrange" && s.plots) || (tab === "split" && (splitting ? at && wanted.length : picks.length)));
    const timer = setTimeout(async () => {
      const [l, p, m, k, a] = [tab === "list", splitting, tab === "split" && !splitting, tab === "taking", tab === "arrange"];
      try {
        const r = !ready ? null
          : l ? await cadastre<ParcelList>({ do: "list", settings: s })
          : p ? await cadastre<ParcelSplit>(splitJob(false))
          : m ? await cadastre<ParcelMerge>({ do: "merge", settings: s, at: picks.map((q) => q.at), draw: false })
          : await cadastre<ParcelTaking | Arrangement>({ do: k ? "taking" : "arrange", settings: s, draw: null });
        if (!live) return;
        setList(l ? (r as ParcelList | null) : null);
        setParts(p ? (r as ParcelSplit | null) : null);
        setMerge(m ? (r as ParcelMerge | null) : null);
        setTaking(k ? (r as ParcelTaking | null) : null);
        setPlan(a ? (r as Arrangement | null) : null);
        setFault("");
      } catch (e) {
        if (!live) return;
        [setList, setParts, setMerge, setTaking, setPlan].forEach((f) => f(null));
        setFault(errorText(e));
      }
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [open, input]);

  useImperativeHandle(ref, () => ({
    click: ({ x, y }) => {
      if (tab !== "split" || !s.parcels) return;
      if (splitting) return setPointing(false), setAt({ p: [x, y], near: SNAP * (canvas.current?.pixel() ?? 0) });
      // yeniden tıklanan parsel seçimden çıkar
      void (async () => {
        try {
          const [{ name }] = (await cadastre<ParcelMerge>({ do: "merge", settings: s, at: [[x, y]], draw: false })).rows;
          setPicks((l) => (l.some((q) => q.name === name) ? l.filter((q) => q.name !== name) : [...l, { name, at: [x, y] }]));
        } catch (e) {
          onMessage({ kind: "error", title: t("cadastre"), text: errorText(e) });
        }
      })();
    },
    split(layer, p) {
      if (layer && layer !== s.parcels) set({ parcels: layer });
      setTab("split");
      setMode("split");
      setPointing(false);
      setAt({ p, near: SNAP * (canvas.current?.pixel() ?? 0) });
    },
  }));

  // çizimdeki önizleme
  useEffect(() => {
    const sketch: Sketch = { shapes: [], marks: [] };
    const ring = (points: P2[], color: string) => sketch.shapes.push({ points, closed: true, color, width: 2 });
    const word = (p: P2, label: string, color = COLOR) => sketch.marks.push({ at: p, label, color, plain: true });
    if (open) {
      parts?.rows.forEach((r) => {
        r.rings.forEach((q) => ring(q, COLOR));
        word(r.at, `${r.name}  ${m2(r.area)}`);
      });
      if (parts) sketch.shapes.push({ points: parts.line, color: PICK, width: 3 });
      if (parts && way === "point") sketch.marks.push({ at: parts.line[0], color: PICK });
      merge?.rings.forEach((q) => ring(q, merge.ready ? COLOR : PICK));
      merge?.rows.forEach((r) => word(r.at, r.name));
      taking?.rows.slice(0, 1000).forEach((r) => {
        r.rings.forEach((q) => ring(q, PICK));
        word(r.at, `${r.name}  ${m2(r.taken)}`, PICK);
      });
      list?.flaws.slice(0, 1000).forEach((f) => {
        f.rings.forEach((q) => sketch.shapes.push({ points: q, closed: true, color: f.gap ? COLOR : PICK, width: 2, fill: `${f.gap ? COLOR : PICK}55` }));
        word(f.at, `${t(f.gap ? "cadHole" : "cadOverlap")} ${m2(f.area)}`, f.gap ? COLOR : PICK);
      });
      list?.rows.filter((r) => r.ok === false).slice(0, 1000).forEach((r) => sketch.marks.push({ at: r.at, color: PICK, label: r.name }));
    }
    canvas.current?.sketch(sketch, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [open, parts, merge, taking, list]);

  const report = (suffix: string, rows: (string | number | null)[][]) =>
    act(async () => {
      const file = await pickOutput(path, suffix, ["csv", "txt"]);
      if (!file) return;
      await writeText(file, csv(rows));
      onMessage({ kind: "done", title: t("saved", fileName(file)), text: t("surveyReportText") });
    });
  const drawTo = (job: "taking" | "arrange", name: string) =>
    act(async () => {
      await cadastre({ do: job, settings: s, draw: target.trim() || name });
      await onDrawn();
      onMessage({ kind: "done", title: t("cadastre"), text: t("cadDrawn", target.trim() || name) });
    });

  const names = [...new Set([...layers.map((l) => l.name)])];
  /** Kayıtlı katman çizimde yoksa da görünür. */
  const layer = (label: MessageKey, value: string, empty: MessageKey, change: (v: string) => void) => (
    <Choice label={t(label)} value={value} options={[["", t(empty)], ...[...new Set(value ? [...names, value] : names)].map((n) => [n, n] as const)]} onChange={change} />
  );
  /** Tıklanan satırın parseli görünüme gelir. */
  const show = (r: { at: P2; area: number }) => {
    const d = Math.sqrt(r.area);
    canvas.current?.frame([[r.at[0] - d, r.at[1] - d], [r.at[0] + d, r.at[1] + d]]);
  };
  const cut = <T,>(rows: T[]) => rows.slice(0, SHOWN);
  const more = (n: number) => n > SHOWN && <p className="hint">{t("surveyMore", formatCount(n - SHOWN))}</p>;
  const bad = (lines: number[] | undefined) => !!lines?.length && <p className="warn">{t("cadBad", lines.slice(0, 12).join(", "))}</p>;
  const titles = (
    <Field label={t("cadTitles")} title={t("cadTitlesHelp")}>
      <textarea rows={4} spellCheck={false} wrap="off" value={s.titles} placeholder={t("cadTitlesExample")} onChange={(e) => set({ titles: e.target.value })} />
    </Field>
  );

  return (
    <aside className="terrain survey" hidden={!open} aria-label={t("cadastre")}>
      <PanelHead title={t("cadastre")} onClose={onClose} />
      <div className="tabs" role="group" aria-label={t("cadastre")}>
        {TABS.map((v) => <button key={v} aria-pressed={tab === v} onClick={() => setTab(v)}>{t(`cad${capital(v)}` as MessageKey)}</button>)}
      </div>
      <div className="pair">
        {layer("cadParcels", s.parcels, "cadChoose", (parcels) => set({ parcels }))}
        {layer("cadNames", s.names, "cadSame", (names) => set({ names }))}
      </div>
      {tab === "list" && (
        <>
          <Check label={t("cadNetwork")} value={s.network} onChange={(network) => set({ network })} />
          {titles}
          <p className="hint">{t("cadTitlesHelp")}</p>
          <Num label={t("cadAccuracy")} title={t("cadAccuracyTitle")} value={s.accuracy} min={0} max={100} list={[0, 0.09, 0.21, 0.35, 0.6]} onChange={(v) => v !== null && set({ accuracy: v })} />
        </>
      )}

      {tab === "split" && (
        <>
          <Choice label={t("cadMode")} value={mode} options={[["split", t("cadModeSplit")], ["merge", t("cadModeMerge")]]} onChange={(v) => (setMode(v), setPointing(true))} />
          <div className="tools"><button aria-pressed={pointing} onClick={() => setPointing(!pointing)}>{t("cadPoint")}</button></div>
          {splitting && (
            <>
              <Choice label={t("cadWay")} value={way} options={(["across", "parallel", "point"] as const).map((v) => [v, t(`cadWay${capital(v)}` as MessageKey)] as const)}
                onChange={(v) => {
                  setWay(v);
                  if (v === "point" && by === "widths") setBy("areas");
                }} />
              <div className="pair">
                <Choice label={t("cadBy")} value={by} options={(["count", "areas", "widths"] as const).filter((v) => way !== "point" || v !== "widths").map((v) => [v, t(`cadBy${capital(v)}` as MessageKey)] as const)} onChange={(v) => setBy(v)} />
                <Text label={t("cadSizes")} value={sizes} placeholder={by === "count" ? "3" : "500 450"} onChange={setSizes} />
              </div>
            </>
          )}
          <p className="hint">{t(!splitting ? "cadMergeHint" : way === "point" ? "cadSplitPointHint" : "cadSplitHint")}</p>
        </>
      )}

      {tab === "taking" && (
        <>
          <div className="pair">
            {layer("cadZone", s.zone, "cadRoad", (zone) => set({ zone }))}
            {!s.zone && <Num label={t("cadMargin")} value={s.margin} min={0} max={1000} onChange={(v) => v !== null && set({ margin: v })} />}
          </div>
          {titles}
        </>
      )}

      {tab === "arrange" && (
        <>
          <div className="pair">
            {layer("cadPlots", s.plots, "cadChoose", (plots) => set({ plots }))}
            {layer("cadPlotNames", s.plotNames, "cadSame", (plotNames) => set({ plotNames }))}
            {layer("cadSite", s.site, "cadUnion", (site) => set({ site }))}
            <Num label={t("cadMost")} value={s.limit} min={0} max={100} onChange={(v) => v !== null && set({ limit: v })} />
          </div>
          <details open={!s.public.length}>
            <summary>{t("cadPublic")}{s.public.length > 0 && `: ${s.public.join(", ")}`}</summary>
            <div className="choices">
              {[...new Set([...names, ...s.public])].map((n) => <Check key={n} label={n} value={s.public.includes(n)} onChange={(on) => set({ public: on ? [...s.public, n] : s.public.filter((p) => p !== n) })} />)}
            </div>
          </details>
          {titles}
          <Field label={t("cadLots")} title={t("cadLotsHelp")}>
            <textarea rows={2} spellCheck={false} wrap="off" value={s.lots} placeholder={t("cadLotsExample")} onChange={(e) => set({ lots: e.target.value })} />
          </Field>
          <p className="hint">{t("cadLotsHelp")}</p>
        </>
      )}
      {fault && <p className="warn" role="status">{fault}</p>}

      {list && (
        <>
          <p role="status">{t("cadCount", formatCount(list.count), m2(list.area))}</p>
          {bad(list.bad)}
          {list.unknown.length > 0 && <p className="warn">{t("cadUnknown", list.unknown.slice(0, 12).join(", "))}</p>}
          {list.rows.some((r) => r.ok === false) && <p className="warn">{t("cadOver", formatCount(list.rows.filter((r) => r.ok === false).length))}</p>}
          <Table head={[t("cadParcel"), t("cadArea"), t("cadTitleArea"), t("cadDifference"), t("cadLimit")]} warn={(i) => list.rows[i].ok === false} onPick={(i) => show(list.rows[i])}
            rows={cut(list.rows).map((r) => [r.name, m2(r.area), r.title === null ? "" : m2(r.title), r.title === null ? "" : m2(r.title - r.area), m2((r.range[1] - r.range[0]) / 2)])} />
          {more(list.rows.length)}
          {list.flaws.length > 0 && (
            <>
              <p className="warn">{t("cadFlaws", formatCount(list.flaws.length))}</p>
              <Table head={[t("cadFlaw"), t("cadParcel"), "m²"]} rows={cut(list.flaws).map((f) => [t(f.gap ? "cadHole" : "cadOverlap"), f.names.join(" · "), m2(f.area)])} />
            </>
          )}
          <div className="tools"><button className="wide" disabled={busy} onClick={() => report(t("cadSuffixList"), [
            [t("cadParcel"), t("cadArea"), t("cadTitleArea"), t("cadDifference"), t("cadLimit")],
            ...list.rows.map((r) => [r.name, plain(r.area), r.title === null ? null : plain(r.title), r.title === null ? null : plain(r.title - r.area), plain((r.range[1] - r.range[0]) / 2)]),
          ])}>{t("cadReport")}</button></div>
        </>
      )}

      {parts && (
        <>
          <h2>{parts.name} · {m2(parts.area)} m²</h2>
          <Table head={[t("cadPiece"), "m²"]} rows={parts.rows.map((r) => [r.name, m2(r.area)])} />
          {parts.rows.filter((r) => r.parts > 1).map((r) => <p key={r.name} className="warn">{r.name} {t("cadPieces", formatCount(r.parts))}</p>)}
          <div className="tools"><button className="wide" disabled={busy || parts.rows.length < 2} onClick={() => act(async () => {
            const r = await cadastre<ParcelSplit>(splitJob(true));
            setAt(null);
            await onDrawn();
            onMessage({ kind: "done", title: t("cadModeSplit"), text: t("cadSplitDone", r.name, formatCount(r.rows.length)) });
          })}>{t("cadDoSplit")}</button></div>
        </>
      )}

      {merge && (
        <>
          <Table head={[t("cadParcel"), "m²"]} rows={merge.rows.map((r) => [r.name, m2(r.area)])} />
          <dl>
            <dt>{t("cadSum")}</dt><dd>{m2(merge.sum)}</dd>
            {merge.ready && <><dt>{t("cadMerged")}</dt><dd>{m2(merge.area)}</dd></>}
          </dl>
          {!merge.ready && merge.rows.length > 1 && <p className="warn" role="status">{t("cadNotNext")}</p>}
          <div className="tools"><button className="wide" disabled={busy || !merge.ready} onClick={() => act(async () => {
            const n = merge.rows.length;
            await cadastre({ do: "merge", settings: s, at: picks.map((q) => q.at), draw: true });
            setPicks([]);
            await onDrawn();
            onMessage({ kind: "done", title: t("cadModeMerge"), text: t("cadMergeDone", formatCount(n)) });
          })}>{t("cadDoMerge")}</button></div>
        </>
      )}

      {taking && (
        <>
          {bad(taking.bad)}
          {taking.open > 0 && <p className="warn">{t("cadOpen", formatCount(taking.open))}</p>}
          <p role="status">{taking.rows.length ? t("cadTakingTotal", formatCount(taking.rows.length), m2(taking.rows.reduce((n, r) => n + r.taken, 0))) : t("cadNoTaking")}</p>
          <Table head={[t("cadParcel"), t("cadSize"), t("cadTaken"), t("cadLeft"), t("cadRemains")]} onPick={(i) => show(taking.rows[i])} rows={cut(taking.rows).map((r) => [r.name, m2(r.title ?? r.area), m2(r.taken), m2(r.left), r.pieces])} />
          {more(taking.rows.length)}
          <Text label={t("cadLayer")} value={target} placeholder={t("cadTakingLayer")} onChange={setTarget} />
          <div className="tools">
            <button disabled={busy || !taking.rows.length} onClick={() => drawTo("taking", t("cadTakingLayer"))}>{t("cadDraw")}</button>
            <button disabled={busy || !taking.rows.length} onClick={() => report(t("cadSuffixTaking"), [
              [t("cadParcel"), t("cadArea"), t("cadTitleArea"), t("cadTaken"), t("cadLeft"), t("cadRemains")],
              ...taking.rows.map((r) => [r.name, plain(r.area), r.title === null ? null : plain(r.title), plain(r.taken), plain(r.left), r.pieces]),
            ])}>{t("cadReport")}</button>
          </div>
        </>
      )}

      {plan && (
        <>
          {bad(plan.bad)}
          {bad(plan.badLots)}
          <h2>{t("cadDop")}</h2>
          <dl>
            <dt>{t("cadRate")}</dt><dd>{rate(plan.rate)}</dd>
            <dt>{t("cadNeed")}</dt><dd>{m2(plan.need)}</dd>
            <dt>{t("cadSiteArea")}</dt><dd>{m2(plan.site)}</dd>
            <dt>{t("cadRegistered")}</dt><dd>{m2(plan.registered)}</dd>
            <dt>{t("cadFree")}</dt><dd>{m2(plan.free)}</dd>
            <dt>{t("cadPublicArea")}</dt><dd>{m2(plan.public)}</dd>
            <dt>{t("cadPlotted")}</dt><dd>{m2(plan.plotted)}</dd>
          </dl>
          {Math.abs(plan.gap) > Math.max(1, plan.site * 1e-4) && <p className="warn">{t("cadGap", m2(plan.gap))}</p>}
          {plan.wanted > plan.rate && <p className="warn" role="status">{t("cadOverLimit", rate(plan.wanted), m2(plan.parcels.reduce((n, p) => n + p.taken, 0)))}</p>}
          {plan.missing > 0.01 && <p className="warn">{t("cadMissing", m2(plan.missing))}</p>}
          {plan.surplus > 0.01 && <p className="warn">{t("cadSurplus", m2(plan.surplus))}</p>}
          <Table head={[t("cadParcel"), t("cadTitleArea"), t("cadCut"), t("cadExpropriated"), t("cadDue")]} onPick={(i) => show(plan.parcels[i])} rows={cut(plan.parcels).map((p) => [p.name, m2(p.area), p.exempt ? t("cadExempt") : m2(p.cut), m2(p.taken), m2(p.left)])} />
          {more(plan.parcels.length)}
          <h2>{t("cadShares")}</h2>
          <Table head={[t("cadPlot"), t("cadPlotArea"), t("cadParcel"), "m²"]} rows={cut(shares(plan)).map((r) => [r.plot, m2(r.of), r.parcel, m2(r.area / 100)])} />
          {more(plan.lots.length)}
          <Text label={t("cadLayer")} value={target} placeholder={t("cadLotsLayer")} onChange={setTarget} />
          <div className="tools">
            <button disabled={busy} onClick={() => drawTo("arrange", t("cadLotsLayer"))}>{t("cadDraw")}</button>
            <button disabled={busy} onClick={() => report(t("cadSuffixArrange"), arrangeRows(plan))}>{t("cadReport")}</button>
          </div>
        </>
      )}
    </aside>
  );
}

/** Dağıtım, imar parseli sırasıyla; hisse, imar parselinin 0,01 m² birimindeki alanına göredir. */
function shares(p: Arrangement) {
  return [...p.lots].sort((a, b) => a[1] - b[1] || a[0] - b[0]).map(([from, to, area]) => {
    const whole = Math.round(p.plots[to].area * 100);
    const k = gcd(area, whole);
    return { plot: p.plots[to].name, of: p.plots[to].area, parcel: p.parcels[from].name, area, share: `${area / k}/${whole / k}` };
  });
}
function arrangeRows(p: Arrangement): (string | number | null)[][] {
  return [
    [t("cadSiteArea"), plain(p.site)], [t("cadRegistered"), plain(p.registered)], [t("cadFree"), plain(p.free)], [t("cadPublicArea"), plain(p.public)], [t("cadPlotted"), plain(p.plotted)],
    [t("cadNeed"), plain(p.need)], [t("cadRate"), formatSheet(p.rate, 7)], [],
    [t("cadParcel"), t("cadTitleArea"), t("cadComputed"), t("cadCeded"), t("cadCut"), t("cadExpropriated"), t("cadDue")],
    ...p.parcels.map((r) => [r.name, plain(r.area), plain(r.computed), plain(r.ceded), r.exempt ? t("cadExempt") : plain(r.cut), plain(r.taken), plain(r.left)]), [],
    [t("cadPlot"), t("cadPlotArea"), t("cadParcel"), "m²", t("cadShare")],
    ...shares(p).map((r) => [r.plot, plain(r.of), r.parcel, plain(r.area / 100), r.share]),
  ];
}
