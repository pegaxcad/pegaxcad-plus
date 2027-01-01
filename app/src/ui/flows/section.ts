/** Kesit al: iki nokta ya da çizgi, sonra kesitin yeri. Kesit, çizimde çizgi ve yazı olarak ya da ayrı görünümde durur. */
import { formatNumber, t } from "../../i18n";
import { editOutline, terrainSections, type P2, type Section, type Shape, type TerrainSettings } from "../api";
import { chose, path, type Io } from "../flow";
import { niceStep } from "../../render/decor";
import { withUnit } from "../units";
import type { Site, SiteFlow } from "./site";
import { which } from "./surface";

const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline"] as const;
const LINE = "#4cc9f0";

/** Boy ya da en kesitin gerçek ölçüde çizimi; sol alt köşesi `at`, düşey `k` kat büyütülür. */
export function chartShapes(s: Section, at: P2, k: number, title: string, label: (d: number) => string = (d) => formatNumber(d, 0)): Shape[] {
  const known = [...s.z, ...s.reference].filter((z) => Number.isFinite(z));
  if (!known.length || s.d.length < 2) return [];
  const [d0, d1] = [s.d[0], s.d[s.d.length - 1]];
  const length = d1 - d0;
  const h = length / 90;
  const step = niceStep(Math.max(h * 2.2, (Math.max(...known) - Math.min(...known)) * k / 6) / k);
  const low = Math.floor(Math.min(...known) / step - 0.5) * step;
  const high = Math.ceil(Math.max(...known) / step + 0.5) * step;
  const X = (d: number) => at[0] + h * 6 + d - d0;
  const Y = (z: number) => at[1] + h * 3 + (z - low) * k;
  const out: Shape[] = [];
  const line = (points: P2[]) => points.length > 1 && out.push({ kind: "path", points: points.map(([x, y]) => [x, y, 0, 0]) });
  const text = (p: P2, text: string, align: [number, number], rot = 0) => out.push({ kind: "text", p: [p[0], p[1], 0], height: h, text, align, rot });
  line([[X(d0), Y(high)], [X(d0), Y(low)], [X(d1), Y(low)], [X(d1), Y(high)], [X(d0), Y(high)]]);
  for (let z = low; z <= high + step / 9; z += step) {
    line([[X(d0) - h / 2, Y(z)], [X(d0), Y(z)]]);
    text([X(d0) - h, Y(z)], formatNumber(z, step < 1 ? 2 : 0), [2, 2]);
  }
  const along = niceStep(length / 8);
  for (let d = Math.ceil(d0 / along) * along; d <= d1 + 1e-6; d += along) {
    line([[X(d), Y(low)], [X(d), Y(low) - h / 2]]);
    text([X(d), Y(low) - h * 1.6], label(d), [1, 2]);
  }
  const run = (d: ArrayLike<number>, z: ArrayLike<number>) => {
    let part: P2[] = [];
    for (let i = 0; i < z.length; i++) {
      if (Number.isFinite(z[i])) part.push([X(d[i]), Y(z[i])]);
      else line(part), (part = []);
    }
    line(part);
  };
  run(s.d, s.z);
  if (s.reference.length) run(s.referenceD ?? s.d, s.reference);
  text([X(d0), Y(high) + h * 1.2], title, [0, 1]);
  return out;
}
const drawn = (l: readonly Shape[]) => l.flatMap((q) => (q.kind === "path" ? [{ points: q.points.map((v): P2 => [v[0], v[1]]), color: LINE, width: 1 }] : []));
/** Kesitin yeri sorulur: gösterilirse çizime yazılır, Enter ayrı görünümde açar. */
export async function placeChart(io: Io, site: Site, s: Section, title: string, exaggeration: number, window: string, label?: (d: number) => string): Promise<void> {
  let k = Number(site.last[`kat-${window}`] ?? exaggeration);
  for (;;) {
    io.draw((p) => ({ shapes: p ? drawn(chartShapes(s, p, k, title, label)) : [], marks: [] }));
    const at = await io.point(t("flChartPlace"), { value: t("flWindow"), options: [{ id: "window", label: t("flWindow") }, { id: "k", label: t("flExaggeration", formatNumber(k, 0)) }] });
    if (at && chose(at) && at.option === "k") {
      const v = await io.number(t("flExaggerationAsk"), k, { digits: 1 });
      if (typeof v === "number" && v > 0) site.last[`kat-${window}`] = k = v;
      continue;
    }
    if (!at || chose(at)) return site.window(window);
    await site.edit({ cmd: "add", shapes: chartShapes(s, at.p, k, title, label), layer: t("flChartLayer") });
    return io.log(t("flChartDone", title));
  }
}

/** Var olan hattı taşır; sürerken kesiti de imlecin yanında yenilenir. */
async function moveLine(io: Io, site: Site, s: TerrainSettings): Promise<P2[]> {
  const was = s.section.path;
  const from = await io.point(t("flSectionMoveFrom"), { free: true });
  if (!from || chose(from)) throw t("flNothing");
  const shifted = (p: P2): P2[] => was.map((q) => [q[0] + p[0] - from.p[0], q[1] + p[1] - from.p[1]]);
  let chart: Section | null = null;
  let [busy, next]: [boolean, P2 | null] = [false, null];
  let live = true;
  const follow = async (p: P2): Promise<void> => {
    if (busy) return void (next = p);
    busy = true;
    try {
      await site.put({ ...s, section: { ...s.section, path: shifted(p) } });
      if (live) chart = (await terrainSections())[0];
      if (live) io.repaint();
    } finally {
      busy = false;
    }
    const q = next;
    next = null;
    if (q && live) await follow(q);
  };
  let seen = "";
  io.draw((p) => {
    if (!p) return { shapes: [{ points: was, color: LINE, width: 1.6 }], marks: [] };
    if (String(p) !== seen) (seen = String(p)), void follow(p).catch(() => {});
    const at: P2 = [p[0] + 24 * site.pixel(), p[1] + 24 * site.pixel()];
    return { shapes: [{ points: shifted(p), color: LINE, width: 1.6 }, ...(chart ? drawn(chartShapes(chart, at, 1, "")) : [])], marks: [] };
  });
  try {
    const to = await io.point(t("flSectionMoveTo"), { from: from.p });
    if (!to || chose(to)) throw t("flNothing");
    return shifted(to.p);
  } finally {
    live = false;
    io.draw(null);
  }
}

const sectionCut: SiteFlow = async (io, site) => {
  const { s, own } = await which(io, site);
  const got = await path(io, t("flSectionFrom"), t("flSectionTo"), {
    max: 2, undo: t("option_undo"),
    more: [{ id: "line", label: t("flFromLine") }, ...(s.section.path.length > 1 ? [{ id: "show", label: t("flSectionShow") }, { id: "move", label: t("flSectionMove") }, { id: "half", label: t("flSectionHalf") }, { id: "drop", label: t("flDrop") }] : [])], sketch: (l, p) => ({ shapes: [{ points: p ? [...l, p] : l, color: LINE, width: 1.6 }], marks: [] }),
  });
  if (!got) throw t("flNothing");
  let line = got.points;
  if (got.option === "show") return site.window("sectionCut");
  if (got.option === "drop") {
    await site.put({ ...s, section: { ...s.section, path: [] } });
    return io.log(t("flSectionGone"));
  }
  if (got.option === "half") {
    const half = await io.number(t("flSectionWide"), s.section.half, { digits: 2 });
    if (typeof half !== "number" || half <= 0) throw t("error_invalid");
    await io.wait(site.put({ ...s, section: { ...s.section, half } }));
    return site.window("sectionCut");
  }
  if (got.option === "move") line = await moveLine(io, site, s);
  else if (got.option) {
    const o = await io.object(t("flPickLine"), { kinds: LINES });
    if (!o || chose(o)) throw t("flNothing");
    const [points] = await editOutline([o.id]);
    if (!points || points.length < 2) throw t("flNothing");
    line = points;
  }
  const length = line.slice(1).reduce((a, p, i) => a + Math.hypot(p[0] - line[i][0], p[1] - line[i][1]), 0);
  await io.wait(site.put({ ...s, section: { ...s.section, path: line, station: got.option === "move" ? s.section.station : length / 2 } }));
  const [along] = await terrainSections();
  if (!along || ![...along.z].some(Number.isFinite)) throw t("flSectionEmpty");
  const z = [...along.z].filter(Number.isFinite);
  io.log(t("flSectionDone", withUnit("length", length, 2), formatNumber(Math.min(...z), 2), formatNumber(Math.max(...z), 2)));
  await placeChart(io, site, along, t("flSectionTitle", own.name), 1, "sectionCut");
};
export const SECTION_FLOWS: Record<string, SiteFlow> = { sectionCut };
