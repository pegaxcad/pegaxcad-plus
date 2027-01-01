/** Ölçü defterinin hesapları: dengeleme ve poligon. Defter `survey` kutusundadır; hesap `pegax_project::survey`'de. */
import { formatCount, formatNumber, t, type MessageKey } from "../../i18n";
import { survey, type P2, type SurveyDrawn, type SurveySettings, type SurveySolution, type Traverse } from "../api";
import type { Sketch } from "../Canvas";
import type { Io } from "../flow";
import type { ExtraTable, Result } from "../ResultPanel";
import { SURVEY_DEFAULTS } from "../SurveyPanel";
import type { Site, SiteFlow } from "./site";

const [COLOR, WARN] = ["#4fb3d9", "#f2a33a"];
const key = (s: string) => t(`survey${s}` as MessageKey);
const kindOf = (k: string) => key(`Kind${k[0].toUpperCase()}${k.slice(1)}`);
const mm = (v: number | null | undefined) => (v === null || v === undefined ? null : v * 1000);

/** Hata elipsi; `k` kez büyütülmüş. */
function ellipse(at: P2, [a, b, turn]: readonly [number, number, number], unit: number, k: number): P2[] {
  const w = turn * unit;
  return Array.from({ length: 37 }, (_, i) => {
    const [u, v] = [k * a * Math.cos((i * Math.PI) / 18), k * b * Math.sin((i * Math.PI) / 18)];
    return [at[0] + u * Math.sin(w) + v * Math.cos(w), at[1] + u * Math.cos(w) - v * Math.sin(w)];
  });
}
/** Ağ: ölçüler, uyuşumsuzlar ve elipsler (en büyüğü 24 piksel). */
function net(s: SurveySolution, unit: number, pixel: number): Sketch {
  const sketch: Sketch = { shapes: [], marks: [] };
  const at = new Map(s.points.map((p) => [p.name, p.at]));
  const rays = new Map(s.residuals.map((r) => [[r.from, r.to].sort().join("\n"), r]));
  s.residuals.filter((r) => r.out).forEach((r) => rays.set([r.from, r.to].sort().join("\n"), r));
  for (const r of rays.values()) {
    const ends = [at.get(r.from), at.get(r.to)];
    if (ends[0] && ends[1]) sketch.shapes.push({ points: ends as P2[], color: r.out ? WARN : COLOR, dashed: r.kind === "height", width: r.out ? 2 : 1 });
  }
  const k = (24 * pixel) / Math.max(1e-9, ...s.points.map((p) => p.ellipse?.[0] ?? 0));
  for (const p of s.points.slice(0, 3000)) {
    if (p.ellipse) sketch.shapes.push({ points: ellipse(p.at, p.ellipse, unit, k), closed: true, color: WARN });
    sketch.marks.push({ at: p.at, color: COLOR, square: p.kind === "known", label: p.name });
  }
  return sketch;
}
function solved(s: SurveySolution, unit: string, angles: number): Result {
  const out = s.residuals.filter((r) => r.out).length;
  const quality = (q: SurveySolution["plan"]) => (q ? `${formatNumber(q.s0, 2)} (${t("surveyDof")} ${q.dof}${q.limit === null || q.limit === undefined ? "" : `, τ ${formatNumber(q.limit, 2)}`})` : "–");
  const size = Math.max(0, ...s.points.map((p) => (p.s ? Math.hypot(...p.s) : 0)));
  // önce uyuşumsuzlar, sonra sınırına en yakın ölçüler
  const worst = [...s.residuals].sort((a, b) => Number(b.out) - Number(a.out) || (b.tau ?? 0) - (a.tau ?? 0));
  const checks = s.checks.filter((c) => c.collimation !== null || c.index !== null || c.worst);
  return {
    title: t("c_surveySolve"),
    rows: [[t("surveyS0Plan"), quality(s.plan)], [t("surveyS0Height"), quality(s.height)], [t("surveyWorstPoint"), size ? `${formatNumber(size * 100, 1)} cm` : "–"]],
    notes: [
      out ? t("surveyOut", formatCount(out)) : s.plan?.limit || s.height?.limit ? t("surveyClean") : t("surveyNoTest"),
      ...(s.bad.length ? [t("surveyBadRows", s.bad.slice(0, 12).join(", "))] : []),
      ...(s.missing.length ? [t("surveyMissing", s.missing.slice(0, 12).join(", ") + (s.missing.length > 12 ? "…" : ""))] : []),
    ],
    table: {
      head: [t("surveyPoint"), t("surveyKind"), "Y", "X", "Z", t("surveyColumnCode"), "sY (mm)", "sX (mm)", "sZ (mm)", "a (mm)", "b (mm)", t("surveyAzimuth")],
      digits: [null, null, 3, 3, 3, null, 1, 1, 1, 1, 1, angles],
      rows: s.points.map((p) => [p.name, kindOf(p.kind), p.at[0], p.at[1], p.z, p.code, mm(p.s?.[0]), mm(p.s?.[1]), mm(p.sz), mm(p.ellipse?.[0]), mm(p.ellipse?.[1]), p.ellipse?.[2] ?? null]),
      at: (i) => s.points[i].at,
    },
    more: [
      { title: t("surveyResiduals"), head: [t("surveyMeasure"), t("surveyFrom"), t("surveyTo"), t("surveyValue"), "v", "", t("surveyRedundancy"), "τ", ""], digits: [null, null, null, 4, 1, null, 2, 2, null], warn: (i) => worst[i].out,
        rows: worst.map((r) => [kindOf(r.kind), r.from, r.to, r.value, r.v, r.kind === "direction" ? unit : "mm", r.r, r.tau, r.out ? t("surveyOutMark") : ""]) },
      ...(checks.length ? [{ title: t("surveyChecks"), head: [t("surveyStation"), t("surveyCollimation", unit), t("surveyIndex", unit), t("surveySpread", unit)], digits: [null, 1, 1, 1], rows: checks.map((c) => [c.station + (c.worst ? ` (${c.worst})` : ""), c.collimation, c.index, c.worst ? c.spread : null]) } satisfies ExtraTable] : []),
    ],
  };
}
/** Poligonun hataları ve sınırları. */
function closings(r: Traverse, small: string) {
  const m = (v: number) => `${formatNumber(v * 100, 1)} cm`;
  const list = [
    r.angle && { name: t("surveyCloseAngle"), value: `${formatNumber(r.angle.value, 1)} ${small}`, limit: `${formatNumber(r.angle.limit, 1)} ${small}`, ok: r.angle.ok },
    r.across && { name: t("surveyCloseAcross"), value: m(r.across.value), limit: m(r.across.limit), ok: r.across.ok },
    r.along && { name: t("surveyCloseAlong"), value: m(r.along.value), limit: m(r.along.limit), ok: r.along.ok },
    r.height && { name: t("surveyCloseHeight"), value: m(r.height.value), limit: m(r.height.limit), ok: r.height.ok },
  ];
  return list.filter((c) => !!c);
}
function routed(r: Traverse, small: string, angles: number): Result {
  const c = closings(r, small);
  return {
    title: t("c_surveyRoute"),
    rows: [...c.map((x) => [x.name, `${x.value} / ${x.limit}${x.ok ? "" : " ⚠"}`] as const), [t("surveySide"), `${formatNumber(r.length, 3)} m`]],
    notes: [c.length ? t(c.every((x) => x.ok) ? "surveyInside" : "surveyOver") : t("surveyOpenRoute")],
    table: {
      head: [t("surveyPoint"), t("surveyBreak"), t("surveyAzimuth"), t("surveySide"), t("surveySideDifference"), "Y", "X", "Z"],
      digits: [null, angles, angles, 3, 4, 3, 3, 3],
      rows: r.legs.map((l) => [l.name, l.angle, l.azimuth, l.length, l.difference, l.at[0], l.at[1], l.z]),
      at: (i) => r.legs[i].at,
    },
  };
}
const book = (site: Site): SurveySettings => {
  const s = { ...SURVEY_DEFAULTS, ...site.modules().survey };
  if (!s.book.trim()) throw t("flNoBook");
  return s;
};
/** Önizlenen noktalar istenirse çizime eklenir; sonuç penceresi her durumda açılır. */
async function offer(io: Io, site: Site, s: SurveySettings, route: boolean, points: P2[]) {
  if (!points.length) return;
  io.log(t("flSurveyPoints", formatCount(points.length)));
  const yes = await io.choice(t("flSurveyDraw"), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes");
  if (yes !== "yes") return;
  const layer = s.layer.trim() || t("surveyLayerName");
  const r = await site.task(() => survey<SurveyDrawn>({ do: "draw", settings: s, layer, route }));
  io.log([t("surveyAdded", formatCount(r.added), layer), ...(r.replaced ? [t("surveyReplaced", formatCount(r.replaced))] : []), ...(r.missing ? [t("surveyNoGeoid", formatCount(r.missing))] : [])].join(" "));
}
const units = (s: SurveySettings) => (s.angle === "gon" ? { unit: Math.PI / 200, small: "cc", digits: 4 } : { unit: Math.PI / 180, small: "″", digits: 5 });

export const SURVEY_FLOWS: Record<string, SiteFlow> = {
  /** Çizimdeki bilinen noktalar defterin başına yazılır. */
  surveyKnown: async (io, site) => {
    const s = book(site);
    const r = await io.wait(survey<{ text: string; count: number }>({ do: "known", settings: s, visible: site.visible() }));
    if (r.count) site.set("survey", { ...s, book: r.text + s.book });
    io.log(t("surveyKnownFound", formatCount(r.count)));
  },
  surveySolve: async (io, site) => {
    const s = book(site);
    const r = await io.wait(survey<SurveySolution>({ do: "solve", settings: s }));
    const { unit, small, digits } = units(s);
    io.draw(() => net(r, unit, site.pixel()));
    if (r.points.length) site.reveal(r.points[0].at);
    await offer(io, site, s, false, r.points.map((p) => p.at));
    site.result(solved(r, small, digits));
  },
  /** Poligon: bağlandığı nokta, geçtiği noktalar, kapandığı nokta; hepsi adlarıyla. */
  surveyRoute: async (io, site) => {
    const was = book(site);
    const route = (await io.text(t("surveyRoutePoints"), was.route)).trim();
    if (!route) throw t("flNothing");
    const back = (await io.text(t("surveyRouteBack"), was.back)).trim();
    const ahead = (await io.text(t("surveyRouteAhead"), was.ahead)).trim();
    const s = { ...was, route, back, ahead };
    site.set("survey", s);
    const r = await io.wait(survey<Traverse>({ do: "traverse", settings: s }));
    const { small, digits } = units(s);
    io.draw(() => ({ shapes: [{ points: r.legs.map((l) => l.at), color: COLOR, width: 2 }], marks: r.legs.map((l) => ({ at: l.at, color: COLOR, label: l.name })) }));
    if (r.legs.length) site.reveal(r.legs[0].at);
    await offer(io, site, s, true, r.legs.map((l) => l.at));
    site.result(routed(r, small, digits));
  },
};
