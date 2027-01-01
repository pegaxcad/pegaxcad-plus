/** Kadastro ve imar: parsel listesi, ifraz, tevhit, kamulaştırma, 18. madde dağıtımı. Hesap `pegax_project::cadastre`'dedir. */
import { formatCount, formatNumber, parseNumber, t, type MessageKey } from "../../i18n";
import { cadastre, type Arrangement, type CadastreSettings, type P2, type ParcelList, type ParcelMerge, type ParcelSplit, type ParcelTaking, type SplitBy, type SplitWay } from "../api";
import { CADASTRE_DEFAULTS } from "../CadastrePanel";
import type { Sketch } from "../Canvas";
import { chose, type Io } from "../flow";
import type { Result } from "../ResultPanel";
import type { Site, SiteFlow } from "./site";

const [COLOR, PICK] = ["#4fb3d9", "#f2a33a"];
/** köşe tutma, piksel */
const SNAP = 12;
/** planda çizilen en çok parsel */
const SHOWN = 1000;
const m2 = (v: number) => formatNumber(v, 2);
const gcd = (a: number, b: number): number => (b ? gcd(b, a % b) : a);
const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc"];
const settings = (site: Site): CadastreSettings => ({ ...CADASTRE_DEFAULTS, ...site.modules().cadastre });
const badRows = (l: readonly number[] | undefined) => (l?.length ? [t("cadBad", l.slice(0, 12).join(", "))] : []);

/** Parsel katmanı bir kez, parselin çizgisine tıklanarak verilir. */
async function parcels(io: Io, site: Site): Promise<CadastreSettings> {
  const s = settings(site);
  if (s.parcels && site.layers().includes(s.parcels)) return s;
  const h = await io.object(t("flParcelLayer"), { kinds: LINES });
  if (!h || chose(h)) throw t("flNothing");
  const next = { ...s, parcels: h.layer };
  site.set("cadastre", next);
  io.log(t("flParcelLayerNow", h.layer));
  return next;
}
const yesNo = () => [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }];
const ring = (sketch: Sketch, points: P2[], color: string) => void sketch.shapes.push({ points, closed: true, color, width: 2 });
const word = (sketch: Sketch, at: P2, label: string, color = COLOR) => void sketch.marks.push({ at, label, color, plain: true });

function listed(list: ParcelList): Result {
  const over = list.rows.filter((r) => r.ok === false).length;
  return {
    title: t("c_cadastre"),
    notes: [
      t("cadCount", formatCount(list.count), m2(list.area)), ...badRows(list.bad),
      ...(list.unknown.length ? [t("cadUnknown", list.unknown.slice(0, 12).join(", "))] : []), ...(over ? [t("cadOver", formatCount(over))] : []), ...(list.flaws.length ? [t("cadFlaws", formatCount(list.flaws.length))] : []),
    ],
    table: {
      head: [t("cadParcel"), t("cadArea"), t("cadTitleArea"), t("cadDifference"), t("cadLimit")], digits: [null, 2, 2, 2, 2],
      rows: list.rows.map((r) => [r.name, r.area, r.title, r.title === null ? null : r.title - r.area, (r.range[1] - r.range[0]) / 2]),
      warn: (i) => list.rows[i].ok === false, at: (i) => list.rows[i].at,
    },
    more: list.flaws.length ? [{ title: t("cadFlaw"), head: [t("cadFlaw"), t("cadParcel"), "m²"], digits: [null, null, 2], rows: list.flaws.map((f) => [t(f.gap ? "cadHole" : "cadOverlap"), f.names.join(" · "), f.area]), at: (i) => list.flaws[i].at }] : [],
  };
}
/** Dağıtım, imar parseli sırasıyla; hisse, imar parselinin 0,01 m² birimindeki alanına göredir. */
function shares(p: Arrangement) {
  return [...p.lots].sort((a, b) => a[1] - b[1] || a[0] - b[0]).map(([from, to, area]) => {
    const whole = Math.round(p.plots[to].area * 100);
    const k = gcd(area, whole);
    return { plot: p.plots[to].name, of: p.plots[to].area, parcel: p.parcels[from].name, area, share: `${area / k}/${whole / k}` };
  });
}
function arranged(p: Arrangement): Result {
  return {
    title: t("c_parcelShares"),
    rows: [
      [t("cadRate"), formatNumber(p.rate, 7)], [t("cadNeed"), m2(p.need)], [t("cadSiteArea"), m2(p.site)], [t("cadRegistered"), m2(p.registered)], [t("cadFree"), m2(p.free)], [t("cadPublicArea"), m2(p.public)], [t("cadPlotted"), m2(p.plotted)],
    ],
    notes: [
      ...badRows(p.bad), ...badRows(p.badLots),
      ...(Math.abs(p.gap) > Math.max(1, p.site * 1e-4) ? [t("cadGap", m2(p.gap))] : []),
      ...(p.wanted > p.rate ? [t("cadOverLimit", formatNumber(p.wanted, 7), m2(p.parcels.reduce((n, q) => n + q.taken, 0)))] : []),
      ...(p.missing > 0.01 ? [t("cadMissing", m2(p.missing))] : []), ...(p.surplus > 0.01 ? [t("cadSurplus", m2(p.surplus))] : []),
    ],
    table: {
      head: [t("cadParcel"), t("cadTitleArea"), t("cadComputed"), t("cadCeded"), t("cadCut"), t("cadExpropriated"), t("cadDue")], digits: [null, 2, 2, 2, 2, 2, 2],
      rows: p.parcels.map((r) => [r.name, r.area, r.computed, r.ceded, r.exempt ? t("cadExempt") : r.cut, r.taken, r.left]), at: (i) => p.parcels[i].at,
    },
    more: [{ title: t("cadShares"), head: [t("cadPlot"), t("cadPlotArea"), t("cadParcel"), "m²", t("cadShare")], digits: [null, 2, null, 2, null], rows: shares(p).map((r) => [r.plot, r.of, r.parcel, r.area / 100, r.share]) }],
  };
}
/** Sonucu çizime ekler: ayrı katmana, tek adımda. */
async function draw(io: Io, site: Site, job: "taking" | "arrange", s: CadastreSettings, name: string) {
  const layer = (await io.text(t("flDrawLayer"), name, { options: [{ id: "no", label: t("flNoDraw") }] })).trim();
  if (!layer || layer === "no") return;
  await site.task(() => cadastre({ do: job, settings: s, draw: layer }));
  io.log(t("cadDrawn", layer));
}

export const CADASTRE_FLOWS: Record<string, SiteFlow> = {
  cadastre: async (io, site) => {
    const s = await parcels(io, site);
    const r = await io.wait(cadastre<ParcelList>({ do: "list", settings: s }));
    if (!r.count) throw t("flNoParcel", s.parcels);
    site.result(listed(r));
  },
  parcelSplit: async (io, site) => {
    const s = await parcels(io, site);
    const way = (await io.choice(t("cadWay"), (["across", "parallel", "point"] as const).map((v) => ({ id: v, label: t(`cadWay${v[0].toUpperCase()}${v.slice(1)}` as MessageKey) })), String(site.last.splitWay ?? "across"))) as SplitWay;
    site.last.splitWay = way;
    const kinds = (["count", "areas", "widths"] as const).filter((v) => way !== "point" || v !== "widths");
    const had = site.last.splitBy as SplitBy;
    const by = (await io.choice(t("cadBy"), kinds.map((v) => ({ id: v, label: t(`cadBy${v[0].toUpperCase()}${v.slice(1)}` as MessageKey) })), kinds.includes(had) ? had : "count")) as SplitBy;
    site.last.splitBy = by;
    let sizes: number[] = [];
    while (!sizes.length) {
      const text = await io.text(t("cadSizes"), String(site.last[`split_${by}`] ?? (by === "count" ? "2" : "")));
      const l = text.split(/[\s;]+/).filter(Boolean).map(parseNumber);
      if (!l.length) throw t("flNothing");
      if (l.some((v) => v === null || v <= 0)) io.log(t("error_invalid"), true);
      else (sizes = l as number[]), (site.last[`split_${by}`] = text);
    }
    const given = site.at;
    site.at = null;
    let at = given;
    while (!at) {
      const a = await io.point(t(way === "point" ? "cadSplitPointHint" : "cadSplitHint"), { free: true });
      if (!a || chose(a)) throw t("flNothing");
      at = a.p;
    }
    const job = { settings: s, at, near: way === "point" ? SNAP * site.pixel() : 0, way, by, sizes } as const;
    const r = await io.wait(cadastre<ParcelSplit>({ do: "split", ...job, draw: false }));
    const sketch: Sketch = { shapes: [], marks: [] };
    r.rows.forEach((x) => (x.rings.forEach((q) => ring(sketch, q, COLOR)), word(sketch, x.at, `${x.name}  ${m2(x.area)}`)));
    sketch.shapes.push({ points: r.line, color: PICK, width: 3 });
    io.draw(() => sketch);
    for (const x of r.rows) if (x.parts > 1) io.log(`${x.name} ${t("cadPieces", formatCount(x.parts))}`, true);
    if (r.rows.length < 2) throw t("flUnchanged");
    if ((await io.choice(t("flSplitApply", r.name, formatCount(r.rows.length)), yesNo(), "yes")) !== "yes") throw t("flUnchanged");
    await site.task(() => cadastre({ do: "split", ...job, draw: true }));
    io.log(t("cadSplitDone", r.name, formatCount(r.rows.length)));
  },
  parcelMerge: async (io, site) => {
    const s = await parcels(io, site);
    let picks: { name: string; at: P2 }[] = [];
    let r: ParcelMerge | null = null;
    io.draw(() => {
      const sketch: Sketch = { shapes: [], marks: [] };
      r?.rings.forEach((q) => ring(sketch, q, r!.ready ? COLOR : PICK));
      r?.rows.forEach((x) => word(sketch, x.at, x.name));
      return sketch;
    });
    for (;;) {
      const a = await io.point(r?.ready ? t("flMergeMore", formatCount(picks.length), m2(r.area)) : t("cadMergeHint"), { free: true });
      if (!a || chose(a)) break;
      try {
        // yeniden tıklanan parsel seçimden çıkar
        const [{ name }] = (await cadastre<ParcelMerge>({ do: "merge", settings: s, at: [a.p], draw: false })).rows;
        picks = picks.some((q) => q.name === name) ? picks.filter((q) => q.name !== name) : [...picks, { name, at: a.p }];
        r = picks.length ? await cadastre<ParcelMerge>({ do: "merge", settings: s, at: picks.map((q) => q.at), draw: false }) : null;
        if (r && !r.ready && picks.length > 1) io.log(t("cadNotNext"), true);
      } catch (e) {
        io.log(typeof e === "string" ? e : t("flNoParcelHere"), true);
      }
      io.repaint();
    }
    if (!r?.ready) throw t("flNothing");
    await site.task(() => cadastre({ do: "merge", settings: s, at: picks.map((q) => q.at), draw: true }));
    io.log(t("cadMergeDone", formatCount(picks.length)));
  },
  /** Kamulaştırma: sınır bir katmandaki kapalı çizgiler ya da yolun şev uçlarıdır. */
  parcelTaking: async (io, site) => {
    let s = await parcels(io, site);
    const a = await io.object(t("flTakingZone"), { kinds: LINES, fresh: true, options: [{ id: "road", label: t("cadRoad") }, ...(s.zone ? [{ id: "same", label: s.zone }] : [])] });
    if (!a || (chose(a) && a.option === "road")) {
      const margin = await io.number(t("cadMargin"), s.margin, { measure: "distance", digits: 2 });
      s = { ...s, zone: "", margin: typeof margin === "number" ? Math.max(0, margin) : s.margin };
    } else if (!chose(a)) s = { ...s, zone: a.layer };
    site.set("cadastre", s);
    const r = await io.wait(cadastre<ParcelTaking>({ do: "taking", settings: s, draw: null }));
    const sketch: Sketch = { shapes: [], marks: [] };
    r.rows.slice(0, SHOWN).forEach((x) => (x.rings.forEach((q) => ring(sketch, q, PICK)), word(sketch, x.at, `${x.name}  ${m2(x.taken)}`, PICK)));
    io.draw(() => sketch);
    if (!r.rows.length) throw t("cadNoTaking");
    await draw(io, site, "taking", s, t("cadTakingLayer"));
    site.result({
      title: t("c_parcelTaking"),
      notes: [t("cadTakingTotal", formatCount(r.rows.length), m2(r.rows.reduce((n, x) => n + x.taken, 0))), ...badRows(r.bad), ...(r.open > 0 ? [t("cadOpen", formatCount(r.open))] : [])],
      table: {
        head: [t("cadParcel"), t("cadArea"), t("cadTitleArea"), t("cadTaken"), t("cadLeft"), t("cadRemains")], digits: [null, 2, 2, 2, 2, 0],
        rows: r.rows.map((x) => [x.name, x.area, x.title, x.taken, x.left, x.pieces]), at: (i) => r.rows[i].at,
      },
    });
  },
  parcelShares: async (io, site) => {
    const s = await parcels(io, site);
    if (!s.plots) throw t("flNoPlots");
    const r = await io.wait(cadastre<Arrangement>({ do: "arrange", settings: s, draw: null }));
    await draw(io, site, "arrange", s, t("cadLotsLayer"));
    site.result(arranged(r));
  },
};
