/** Yüzey sekmesinin komutları: üçgen oluşturma, noktalarını ve üçgenlerini düzenleme, sınır, görünüm, hesap. */
import { formatCount, formatNumber, t } from "../../i18n";
import { fileName, pickOutput, PLAIN_STYLE, pointJob, surfaceJob, terrainHeights, terrainPick, type Edit, type EditTool, type Compared, type Input, type NamedSurface, type P2, type P3, type Pick, type Proposal, type Repair, type Source, type SurfaceProblem, type SurfaceStyle, type Taken, type TerrainSettings } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, path, type Io, type Picked } from "../flow";
import type { Result } from "../ResultPanel";
import { KINDS as PROBLEMS, nextId, shadeRows, surfaceFrom, TOOL_NAMES } from "../surfaces";
import { withUnit } from "../units";
import { follow, latest, Rounds, type Site, type SiteFlow } from "./site";
import { tour, type Stop } from "./tour";

/** Yüzeye girebilen türler. */
const KINDS = ["Point", "Line", "Polyline", "LwPolyline", "Polygon", "Face3d", "Spline", "Arc"] as const;
const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Spline", "Arc"] as const;
/** Tıklamada seçme uzaklığı, piksel. */
const REACH = 12;
/** Önizlemede çizilen en çok kenar. */
const EDGES = 20000;
const [LINE, WARN] = ["#4cc9f0", "#f5a524"];
const n = formatCount;
const sameSource = (a: Source, b: Source) => a.kind === b.kind && (a.kind === "named" && b.kind === "named" ? a.id === b.id : a.kind === "none" || (b.kind !== "none" && b.kind !== "named" && a.kind !== "named" && a.layer === b.layer));

const surfacesOf = (s: TerrainSettings): NamedSurface[] => s.surfaces ?? [];
export const surfaceOf = (s: TerrainSettings, id?: number) => surfacesOf(s).find((x) => x.id === (id ?? (s.ground.kind === "named" ? s.ground.id : -1)));
export const patch = (s: TerrainSettings, id: number, by: Partial<NamedSurface> | ((own: NamedSurface) => Partial<NamedSurface>)): TerrainSettings => ({ ...s, surfaces: surfacesOf(s).map((x) => (x.id === id ? { ...x, ...(typeof by === "function" ? by(x) : by) } : x)) });
/** Adsız (katmandan kurulan) zemin adlı yüzey olur; düzeltmeleri de ona geçer. */
function owned(s: TerrainSettings, layers: readonly string[]): TerrainSettings {
  const g = s.ground;
  if (g.kind === "named" || g.kind === "none") return s;
  const list = surfacesOf(s);
  const made = surfaceFrom(list, g, (g.layer !== null && layers[g.layer]) || t("surfNewName", String(nextId(list))), { breaklines: s.breaklines, maxEdge: s.maxEdge, style: { ...PLAIN_STYLE, ...s.style, interval: s.interval, triangles: s.showTriangles, shade: s.shade }, fit: false });
  const ground: Source = { kind: "named", id: made.id };
  return { ...s, ground, surfaces: [...list, made], edits: s.edits.map((e) => (sameSource(e.source, g) ? { ...e, source: ground } : e)) };
}
/** Komutun yüzeyi: tekse sorulmaz, birden çoksa sorulur ve son yüzey varsayılandır. */
export async function which(io: Io, site: Site): Promise<{ s: TerrainSettings; own: NamedSurface }> {
  let s = owned(await site.terrain(), site.layers());
  const list = surfacesOf(s);
  if (!list.length) throw t("flNoSurface");
  if (list.length > 1) {
    const now = surfaceOf(s) ?? list.at(-1)!;
    const id = await io.choice(t("flSurface"), list.map((x) => ({ id: String(x.id), label: x.name })), String(now.id));
    s = { ...s, ground: { kind: "named", id: Number(id) } };
  }
  const own = surfaceOf(s) ?? list[0];
  s = { ...s, ground: { kind: "named", id: own.id } };
  site.showSurface();
  await site.put(s);
  return { s, own };
}
const groupOf = (own: NamedSurface | number) => `*yuzey-${typeof own === "number" ? own : own.id}`;

/** Üçgenlerin önizlemesi; seçim değiştikçe arkada hesaplanır. */
function preview(io: Io, site: Site, edge: () => number | null) {
  let lines: P2[][] = [];
  io.draw(() => ({ shapes: lines.map((points) => ({ points, color: `${LINE}90`, width: 0.8 })), marks: [] }));
  const ask = latest((ids: number[]) => (ids.length < 3 ? Promise.resolve(null) : surfaceJob<Taken>({ do: "take", ids, edge: edge(), draw: EDGES })), (r) => {
    lines = (r?.edges ?? []) as P2[][];
    io.repaint();
  });
  return { ask, clear: () => ((lines = []), io.draw(null)), site };
}
/** Kotu 0 olan noktalar: ötekilerden belirgin uzaksa sorulur, yanında kot yazısı varsa ondan alınabilir. */
async function zeros(io: Io, site: Site, picked: Picked, got: Taken): Promise<{ picked: Picked; zero: boolean }> {
  if (!got.zeros || !got.doubtful) return { picked, zero: true };
  const steps = [{ op: "levelText", max: 5 }];
  const near = await pointJob<{ steps: { changed: number }[] }>({ do: "preview", ids: got.zeroIds, steps, surface: null }).catch(() => null);
  io.flash(got.zeroIds);
  const what = await io.choice(t("flZeros", n(got.zeros)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }, ...(near?.steps[0]?.changed ? [{ id: "text", label: t("flFromText") }] : [])], "no");
  if (what !== "text") return { picked, zero: what === "yes" };
  const r = await site.task(() => pointJob<{ ids: number[] }>({ do: "apply", ids: got.zeroIds, steps, surface: null }));
  io.log(t("flZerosRead", n(near!.steps[0].changed)));
  const gone = new Set(got.zeroIds);
  return { picked: { ...picked, ids: [...picked.ids.filter((i) => !gone.has(i)), ...r.ids] }, zero: false };
}
/** Seçim: kenar sınırı aynı istemde değişir. */
async function gather(io: Io, site: Site, start: Picked | undefined, edge0: number | null): Promise<{ picked: Picked; edge: number | null }> {
  let edge = edge0;
  let from = start;
  const show = preview(io, site, () => edge);
  for (;;) {
    const got = await io.objects(t("flPickObjects"), { kinds: KINDS, start: from, change: show.ask, options: [{ id: "edgeLimit", label: t("flEdge", edge === 0 ? t("flOff") : edge === null ? t("flSuggested") : `${formatNumber(edge, 2)} m`) }] });
    if (!got.option) {
      show.clear();
      return { picked: got, edge };
    }
    from = got;
    const r = got.ids.length > 2 ? await io.wait(surfaceJob<Taken>({ do: "take", ids: got.ids, draw: 0 })) : null;
    const v = await io.number(t("flEdgeAsk"), edge || r?.suggested || null, { measure: "distance", digits: 2, options: [{ id: "off", label: t("flOff") }, { id: "auto", label: t("flSuggested") }] });
    edge = optionIn(v) === "off" ? 0 : optionIn(v) === "auto" || v === null ? null : Math.max(0, v as number);
  }
}
/** Bütünüyle verilen katmanlar kuralla, ötekiler kimlikleriyle. */
async function inputsOf(site: Site, id: number, picked: Picked, zero: boolean): Promise<Input[]> {
  const out: Input[] = [];
  const layers = site.layers();
  for (const name of picked.layers) {
    const layer = layers.indexOf(name);
    if (layer < 0) continue;
    out.push({ kind: "points", layer }, { kind: "triangles", layer });
  }
  if (!out.length) {
    await site.edit({ cmd: "group", name: groupOf(id), ids: picked.ids }).catch((e) => {
      // seçim aynı kaldıysa grup da aynıdır
      if ((e as { code?: string })?.code !== "nothing") throw e;
    });
    out.push({ kind: "objects", group: groupOf(id), zero });
  }
  return out;
}
/** Kaç tane alındığı, alınmadığı ve sonucu. */
function tell(io: Io, name: string, got: Taken, made: { vertices: number; triangles: number } | null, fresh: boolean) {
  const parts = [got.points && t("flTookPoints", n(got.points)), got.lines && t("flTookLines", n(got.lines)), got.faces && t("flTookFaces", n(got.faces))].filter(Boolean);
  if (parts.length) io.log(t("flTook", parts.join(", ")));
  if (got.flat) io.log(t("flFlat", n(got.flat)));
  if (got.zeros && !got.zero) io.log(t("flZerosLeft", n(got.zeros)));
  if (got.edge > 0) io.log(t("flTrimmed", withUnit("length", got.edge, 2), n(got.removed)) + (got.lonely ? ` ${t("flLonely", n(got.lonely))}` : ""));
  if (got.left.length) io.log(t("flLeft", n(got.left.length)));
  io.log(t(fresh ? "flMade" : "flRenewed", name, n(made?.vertices ?? got.vertices), n(made?.triangles ?? got.triangles)));
  if (got.left.length) io.flash(got.left);
}

/** Üçgen oluştur; `own`: noktaları düzenlenen yüzey. */
async function build(io: Io, site: Site, own?: NamedSurface, start?: Picked) {
  const first = await gather(io, site, start, own ? own.maxEdge : null);
  if (!first.picked.ids.length) throw t("flNothing");
  const got = await io.wait(surfaceJob<Taken>({ do: "take", ids: first.picked.ids, edge: first.edge, draw: 0 }));
  const { picked, zero } = await zeros(io, site, first.picked, got);
  const final = await io.wait(surfaceJob<Taken>({ do: "take", ids: picked.ids, edge: first.edge, zero, draw: 0, visible: site.visible() }));
  if (!final.triangles) throw t(final.flat && !final.points ? "flAllFlat" : "flFew");
  let s = await site.terrain();
  const list = surfacesOf(s);
  const id = own?.id ?? nextId(list);
  const inputs = await inputsOf(site, id, picked, zero);
  const maxEdge = first.edge ?? final.suggested;
  const name = own?.name ?? t("surfNewName", String(id));
  if (own) s = patch(s, id, { inputs, maxEdge });
  else s = { ...s, surfaces: [...list, surfaceFrom(list, { kind: "none" }, name, { inputs, maxEdge, fit: false, style: { ...PLAIN_STYLE, triangles: true } })] };
  site.showSurface();
  const r = await io.wait(site.put({ ...s, ground: { kind: "named", id } }, true));
  tell(io, name, final, r?.surfaces.find((x) => x.id === id)?.info ?? null, !own);
  site.show({ kind: "surface", id });
}
/** Yüzeyin şimdiki kaynağı seçim olarak. */
async function sourceOf(site: Site, own: NamedSurface): Promise<Picked> {
  const ids = new Set<number>();
  const layers: string[] = [];
  const names = site.layers();
  for (const i of own.inputs) {
    if (i.kind === "objects") for (const id of await surfaceJob<number[]>({ do: "members", group: i.group })) ids.add(id);
    if (i.kind === "points" || i.kind === "triangles" || i.kind === "contours") {
      const l = await surfaceJob<number[]>({ do: "members", layer: i.layer, lines: i.kind === "contours" });
      l.forEach((id) => ids.add(id));
      const name = i.layer === null ? null : names[i.layer];
      if (name && !layers.includes(name)) layers.push(name);
    }
  }
  return { ids: [...ids], layers };
}

const near = (tool: EditTool, site: Site) => (p: P2) => terrainPick(tool, p[0], p[1], tool === "addPoint" ? 0 : REACH * site.pixel());
const shapeOf = (k: Pick, color = WARN): Sketch => (k.shape.length === 1 ? { shapes: [], marks: [{ at: k.shape[0], color }] } : { shapes: [{ points: k.shape, color, closed: true, width: 2 }], marks: [] });
/** Yüzey düzeltmesi: yer gösterilir, varsa değer sorulur, bitirilene kadar yinelenir. */
const edits = (tool: EditTool, first: () => string, more?: (io: Io, site: Site, hit: Pick) => Promise<Partial<Edit> | null>): SiteFlow => async (io, site) => {
  await which(io, site);
  const rounds = new Rounds<TerrainSettings>();
  for (;;) {
    follow(io, near(tool, site), (k) => shapeOf(k));
    const given = site.at;
    site.at = null;
    const a = given ? { p: given, z: null } : await io.point(first(), { free: tool !== "addPoint", options: rounds.some ? [{ id: "undo", label: t("option_undo") }] : [] });
    if (!a) break;
    if (chose(a)) {
      await site.put(rounds.pop()!);
      continue;
    }
    const hit = await near(tool, site)(a.p);
    if (!hit) {
      io.log(t(tool === "addPoint" ? "surfOutsideHere" : "terrainNothing"), true);
      continue;
    }
    io.draw(() => shapeOf(hit));
    const own = more ? await more(io, site, hit) : { x: hit.x, y: hit.y, z: null };
    if (!own) continue;
    const s = await site.terrain();
    const edit: Edit = { source: s.ground, tool, x: hit.x, y: hit.y, z: null, ...own };
    const r = await site.put({ ...s, edits: [...s.edits, edit] });
    if (r?.skippedEdits.includes(s.edits.length)) {
      await site.put(s);
      io.log(t("terrainRefused"), true);
    } else rounds.push(s);
  }
};
const levelOf = (label: () => string): NonNullable<Parameters<typeof edits>[2]> => async (io, _site, hit) => {
  const z = await io.number(label(), hit.z, { measure: "level", digits: 3 });
  return typeof z === "number" ? { x: hit.x, y: hit.y, z } : null;
};

/** Sınır, delik ya da gizli bölge: kapalı çizgi seçilir ya da çizilir. */
const zone = (key: "outer" | "holes" | "hide"): SiteFlow => async (io, site) => {
  const { own } = await which(io, site);
  const got = await io.objects(t(key === "outer" ? "flPickRing" : "flPickRings"), { kinds: ["Polyline", "LwPolyline", "Polygon", "Circle", "Ellipse", "Spline"], options: [{ id: "drawIt", label: t("flDraw") }] });
  let rings: P2[][];
  if (got.option || !got.ids.length) {
    const ring = await path(io, t("askStart"), t("askNext"), { min: 3, close: t("option_close"), undo: t("option_undo"), sketch: (l, p) => ({ shapes: [{ points: p ? [...l, p] : l, color: WARN, closed: true, dashed: true }], marks: [] }) });
    if (!ring) throw t("flNothing");
    rings = [ring.points];
  } else rings = await surfaceJob<P2[][]>({ do: "rings", ids: got.ids });
  if (!rings.length) throw t("digNoRing");
  const s = await site.terrain();
  const r = await site.put(patch(s, own.id, (x) => (key === "outer" ? { outer: rings[0] } : { [key]: [...(x[key] ?? []), ...rings] })));
  io.log(t("flZone", own.name, n(r?.surfaces.find((x) => x.id === own.id)?.info?.triangles ?? 0)));
};
const breaks: SiteFlow = async (io, site) => {
  const { own } = await which(io, site);
  const got = await io.objects(t("flPickBreaks"), { kinds: LINES, options: [{ id: "drawIt", label: t("flDraw") }] });
  let lines: P3[][];
  if (got.option || !got.ids.length) {
    const line = await path(io, t("askStart"), t("askNext"), { undo: t("option_undo"), sketch: (l, p) => ({ shapes: [{ points: p ? [...l, p] : l, color: WARN, width: 2 }], marks: [] }) });
    if (!line) throw t("flNothing");
    const z = await terrainHeights(line.points);
    if (z.some((v, i) => v === null && line.z[i] === null)) throw t("surfOutsideHere");
    lines = [line.points.map((p, i): P3 => [p[0], p[1], line.z[i] ?? z[i]!])];
  } else lines = await surfaceJob<P3[][]>({ do: "lines", ids: got.ids, id: own.id });
  await site.put(patch(await site.terrain(), own.id, (x) => ({ breaks: [...(x.breaks ?? []), ...lines] })));
  io.log(t("surfBreaksAdded", n(lines.length)));
};
const change = (f: (s: TerrainSettings, own: NamedSurface, io: Io, site: Site) => Partial<NamedSurface> | null | Promise<Partial<NamedSurface> | null>): SiteFlow => async (io, site) => {
  const { own } = await which(io, site);
  const by = await f(await site.terrain(), own, io, site);
  if (by) await site.put(patch(await site.terrain(), own.id, by));
  site.show({ kind: "surface", id: own.id });
};
const style = (f: (now: SurfaceStyle, io: Io) => Partial<SurfaceStyle> | Promise<Partial<SurfaceStyle>>): SiteFlow => change(async (_, own, io) => {
  const now = { ...PLAIN_STYLE, ...own.style };
  return { style: { ...now, ...(await f(now, io)) } };
});
const value = (v: number | { option: string } | null, was: number) => (typeof v === "number" ? v : was);
export const intervalOf = (own: NamedSurface, used: number) => own.style?.interval ?? used;

const REPAIR: Repair = { long: 0, trim: true, spikes: true, flat: true, ridge: true, thin: true, angle: 3 };
const signed = (v: number, digits = 3) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${formatNumber(Math.abs(v), digits)}`;
/** Zemine düzeltme ekler; yapılamayan düzeltme konmaz. Dönen: yapılan sayısı. */
async function correct(io: Io, site: Site, list: readonly Omit<Edit, "source">[]): Promise<number> {
  const s = await site.terrain();
  const all = [...s.edits, ...list.map((e) => ({ ...e, source: s.ground }))];
  const r = await io.wait(site.put({ ...s, edits: all }));
  const refused = new Set(r?.skippedEdits.filter((i) => i >= s.edits.length));
  if (refused.size) {
    await io.wait(site.put({ ...s, edits: all.filter((_, i) => !refused.has(i)) }));
    io.log(t("terrainRefused"), true);
  }
  return list.length - refused.size;
}
/** Yüzeyin sorunları gezilir. `kinds`: aranan türler; kullanıcı birine indirebilir. Üçgen ve kot yalnız onayla değişir. */
const inspect = (kinds: readonly SurfaceProblem["kind"][]): SiteFlow => async (io, site) => {
  const { own } = await which(io, site);
  const rounds = new Rounds<TerrainSettings>();
  let repair: Repair = { ...REPAIR, long: Number(site.last.surfaceLong ?? 0), angle: Number(site.last.surfaceAngle ?? 3) };
  let only: SurfaceProblem["kind"] | "" = "";
  const wanted = (k: SurfaceProblem["kind"]) => (only ? k === only : kinds.includes(k));
  const fixing = async (f: () => Promise<unknown>) => {
    rounds.push(await site.terrain());
    await f();
  };
  let found: SurfaceProblem[] = [];
  const load = async (): Promise<Stop[]> => {
    const all = await surfaceJob<SurfaceProblem[]>({ do: "problems", id: own.id, angle: repair.angle });
    found = all.filter((q) => wanted(q.kind));
    const counts = kinds.map((k) => [t(PROBLEMS[k][0]), all.filter((q) => q.kind === k).length] as const).filter(([, c]) => c);
    if (counts.length) io.log(counts.map(([k, c]) => `${k}: ${n(c)}`).join(", "));
    return found.map((q) => {
      const edit = (tool: EditTool, z: number | null = null) => () => fixing(() => correct(io, site, [{ tool, x: q.x, y: q.y, z }]));
      return {
        at: [q.x, q.y], color: PROBLEMS[q.kind][1],
        text: [t(PROBLEMS[q.kind][0]), `${formatNumber(q.z, 3)} m`, ...(q.expected === undefined ? [] : [t("surfExpected", formatNumber(q.expected, 2), formatNumber(q.times ?? 0, 0))])].join("; "),
        fixes: [
          ...(q.expected === undefined ? [] : [{ id: "expected", label: t("surfUseExpected"), run: edit("setZ", Math.round(q.expected * 1000) / 1000) }]),
          ...(q.kind === "doubt" || q.kind === "spike" ? [{ id: "out", label: t("surfKeepOut"), run: edit("removeVertex") }] : [{ id: "triangle", label: t("terrainRemoveTriangle"), run: edit("removeTriangle") }]),
        ],
      };
    });
  };
  /** Bütün düzeltmeler: önce sayıları ve hacme etkisi yazılır, onaylanırsa yapılır. */
  const all = async () => {
    const levels = found.filter((q) => q.kind === "doubt" && q.expected !== undefined).map((q) => ({ tool: "setZ" as const, x: q.x, y: q.y, z: Math.round(q.expected! * 1000) / 1000, auto: true }));
    const any = (k: SurfaceProblem["kind"]) => found.some((q) => q.kind === k);
    const plan = { ...repair, trim: wanted("long"), spikes: wanted("spike"), flat: wanted("flat"), ridge: wanted("flat") && repair.ridge, thin: wanted("thin") };
    const got = plan.trim || plan.spikes || plan.flat || plan.thin ? await io.wait(surfaceJob<Proposal>({ do: "propose", id: own.id, repair: plan })) : null;
    const list = [...levels, ...(got?.edits ?? [])];
    if (!list.length) return io.log(t(any("steep") ? "flSteepOnly" : "flNoFix")), false;
    if (got) {
      io.draw(() => ({ shapes: got.gone.map((points) => ({ points, color: PROBLEMS.long[1], closed: true, dashed: true, fill: "rgba(240, 90, 80, 0.18)" })), marks: list.slice(0, 2000).filter((e) => e.tool !== "trim").map((e) => ({ at: [e.x, e.y] as const, color: "#5fbf6a", sparse: true })) }));
      io.log(t("flFixEffect", n(got.before.triangles), n(got.after.triangles), withUnit("volume", -got.cut, 1), withUnit("volume", got.fill, 1)));
    }
    if ((await io.choice(t("flFixAsk", n(list.length)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "no")) !== "yes") return false;
    await fixing(async () => io.log(t("surfRepaired", n(await correct(io, site, list)))));
    return true;
  };
  const more = () => [
    { id: "kind", label: t("flKind", only ? t(PROBLEMS[only][0]) : t("flAll")) },
    ...(kinds.includes("long") ? [{ id: "long", label: t("flLong", repair.long ? `${formatNumber(repair.long, 1)} m` : t("flSuggested")) }] : []),
    ...(kinds.includes("thin") ? [{ id: "angle", label: t("flAngle", formatNumber(repair.angle, 1)) }] : []),
    ...(kinds.includes("flat") ? [{ id: "ridge", label: t("flRidge", t(repair.ridge ? "thOn" : "thOff")) }] : []),
    ...(rounds.some ? [{ id: "undo", label: t("option_undo") }] : []),
  ];
  const options = {
    clean: t("surfClean"), all,
    get more() {
      return kinds.length > 1 || rounds.some ? more() : [];
    },
    async on(id: string) {
      if (id === "undo") await io.wait(site.put(rounds.pop()!));
      if (id === "kind") only = (await io.choice(t("flKindAsk"), [{ id: "all", label: t("flAll") }, ...kinds.map((k) => ({ id: k, label: t(PROBLEMS[k][0]) }))], only || "all")).replace(/^all$/, "") as typeof only;
      if (id === "ridge") repair = { ...repair, ridge: !repair.ridge };
      if (id === "long" || id === "angle") {
        const v = await io.number(t(id === "long" ? "surfLongLimit" : "surfAngle"), id === "long" ? repair.long || null : repair.angle, { digits: 1, measure: id === "long" ? "distance" : "none", options: id === "long" ? [{ id: "auto", label: t("flSuggested") }] : [] });
        const next = typeof v === "number" && v > 0 ? v : id === "long" ? 0 : repair.angle;
        repair = { ...repair, [id]: id === "angle" ? Math.min(30, next) : next };
        site.last[id === "long" ? "surfaceLong" : "surfaceAngle"] = repair[id];
      }
      return false;
    },
  };
  await tour(io, site, load, options);
  site.show({ kind: "surface", id: own.id });
};
/** Yüzeyin düzeltmeleri: satırdan yerine gidilir, tek tek geri alınır. */
const editsOf = (s: TerrainSettings, own: NamedSurface): Result => {
  const mine = s.edits.map((e, i) => ({ e, i })).filter(({ e }) => e.source.kind === "named" && e.source.id === own.id);
  return {
    title: `${t("c_surfaceEdits")} – ${own.name}`, notes: mine.length ? [] : [t("surfNoEdits")],
    table: {
      head: [t("flEditName"), "E", "N", t("roadZ")], digits: [null, 3, 3, 3],
      rows: mine.map(({ e }) => [t(TOOL_NAMES[e.tool]) + (e.auto ? ` (${t("surfAutoTag")})` : ""), ...(e.tool === "trim" ? [null, null, e.z] : [e.x, e.y, e.z])]),
      at: (k) => (mine[k].e.tool === "trim" ? null : [mine[k].e.x, mine[k].e.y]),
      act: {
        label: t("flUndoEdit"),
        async run(site, k) {
          const now = await site.terrain();
          const at = now.edits.findIndex((e) => JSON.stringify(e) === JSON.stringify(mine[k].e));
          const next = { ...now, edits: now.edits.filter((_, i) => i !== at) };
          await site.put(next);
          site.result(editsOf(next, surfaceOf(next, own.id) ?? own));
        },
      },
    },
  };
};

export const SURFACE_FLOWS: Record<string, SiteFlow> = {
  surfaceRepair: inspect(["long", "spike", "flat", "thin", "steep"]),
  surfaceCheck: inspect(["doubt", "spike", "long", "thin", "flat", "steep"]),
  surfaceSuspect: inspect(["doubt"]),
  surfaceEdits: async (io, site) => {
    const { s, own } = await which(io, site);
    site.result(editsOf(s, own));
  },
  surfaceStyle: async (io, site) => {
    const { own } = await which(io, site);
    site.show({ kind: "surface", id: own.id });
    io.log(t("flStyleHere", own.name));
  },
  surfaceSimplify: async (io, site) => {
    const { own } = await which(io, site);
    type Less = { before: number; after: number; points: P2; deviation: number };
    const job = (most: number) => ({ do: "simplify", id: own.id, most, layer: "YUZEY_SADE" }) as const;
    let most = Number(site.last.simplify ?? 0.05);
    for (;;) {
      const v = await io.number(t("surfMost"), most, { digits: 3 });
      if (typeof v !== "number" || v <= 0) throw t("error_invalid");
      site.last.simplify = most = v;
      const got = await io.wait(surfaceJob<Less>({ ...job(most), dry: true }));
      const what = await io.choice(t("flSimplify", n(got.points[0] - got.points[1]), n(got.points[0]), formatNumber(got.deviation, 3)), [{ id: "draw", label: t("flToDrawing") }, { id: "file", label: t("surfToFile") }, { id: "again", label: t("flOtherLimit") }], "draw");
      if (what === "again") continue;
      if (what === "file") {
        const path = await pickOutput(own.name, "sade", ["xml", "dwg", "ncz"]);
        if (!path) continue;
        await io.wait(surfaceJob<Less>({ ...job(most), path }));
        io.log(t("surfSaved", fileName(path)));
      } else await io.wait(site.task(() => surfaceJob<Less>(job(most))));
      return io.log(t("flSimplified", n(got.points[1]), n(got.after)));
    }
  },
  surfaceCompare: async (io, site) => {
    const { own } = await which(io, site);
    const { ids } = await io.objects(t("flComparePick"), { kinds: ["Point"] });
    if (!ids.length) throw t("flNothing");
    const r = await io.wait(surfaceJob<Compared>({ do: "compare", id: own.id, points: ids }));
    io.log(t("flCompared", n(r.count), signed(r.mean), formatNumber(r.rms, 3)));
    site.result({
      title: `${t("c_surfaceCompare")} – ${own.name}`,
      rows: [[t("surfCount"), n(r.count)], [t("surfOutside"), n(r.outside)], [t("surfMean"), `${signed(r.mean)} m`], [t("surfRms"), `${formatNumber(r.rms, 3)} m`], [t("surfMax"), `${formatNumber(Math.abs(r.max), 3)} m`]],
      table: { head: [t("wordPoint"), "E", "N", t("roadZ"), t("roadNet")], digits: [null, 3, 3, 3, 3], rows: r.rows.map((q) => [q[1] || "–", q[2], q[3], q[4], q[5]]), at: (i) => [r.rows[i][2], r.rows[i][3]] },
    });
  },
  surfaceNew: (io, site) => build(io, site),
  surfacePoints: async (io, site) => {
    const { own } = await which(io, site);
    await build(io, site, own, await sourceOf(site, own));
  },
  surfaceAdd: async (io, site) => {
    const { own } = await which(io, site);
    const more = await io.objects(t("flPickMore"), { kinds: KINDS });
    if (!more.ids.length) throw t("flNothing");
    const was = await sourceOf(site, own);
    const ids = [...new Set([...was.ids, ...more.ids])];
    const layers = [...new Set([...was.layers, ...more.layers])];
    const s = await site.terrain();
    const old = own.inputs.find((i) => i.kind === "objects");
    const zero = old?.kind === "objects" && !!old.zero;
    let inputs: Input[];
    if (more.layers.length && layers.length === new Set(layers).size && !old) inputs = [...own.inputs, ...(await inputsOf(site, own.id, more, zero))];
    else {
      // tek tek verilenler tek kümede durur; katman kuralı varsa yanında kalır
      const own1 = old ? await surfaceJob<number[]>({ do: "members", group: groupOf(own) }) : [];
      inputs = [...own.inputs.filter((i) => i.kind !== "objects"), ...(await inputsOf(site, own.id, { ids: [...new Set([...own1, ...more.ids])], layers: [] }, zero))];
    }
    const got = await surfaceJob<Taken>({ do: "take", ids, edge: own.maxEdge, zero: true, draw: 0, visible: site.visible() });
    const r = await io.wait(site.put(patch(s, own.id, { inputs }), true));
    tell(io, own.name, got, r?.surfaces.find((x) => x.id === own.id)?.info ?? null, false);
    site.show({ kind: "surface", id: own.id });
  },
  surfaceEdge: change(async (_, own, io, site) => {
    const { ids } = await sourceOf(site, own);
    const got = ids.length ? await surfaceJob<Taken>({ do: "take", ids, draw: 0 }) : null;
    const v = await io.number(t("flEdgeAsk"), own.maxEdge || got?.suggested || null, { measure: "distance", digits: 2, options: [{ id: "off", label: t("flOff") }] });
    const maxEdge = optionIn(v) ? 0 : value(v, own.maxEdge);
    if (maxEdge && ids.length) {
      const now = await surfaceJob<Taken>({ do: "take", ids, edge: maxEdge, draw: 0 });
      io.log(t("flTrimmed", withUnit("length", maxEdge, 2), n(now.removed)) + (now.lonely ? ` ${t("flLonely", n(now.lonely))}` : ""));
    }
    return { maxEdge };
  }),
  surfaceFit: change((_, own, io) => (io.log(t(own.fit ? "flFitOff" : "flFitOn")), { fit: !own.fit })),
  surfaceFlip: edits("flip", () => t("flFlip")),
  surfaceTriangleRemove: edits("removeTriangle", () => t("flTriangleRemove")),
  surfacePointRemove: edits("removeVertex", () => t("flPointRemove")),
  surfaceSetZ: edits("setZ", () => t("flSetZ"), levelOf(() => t("flLevel"))),
  surfacePointAdd: edits("addPoint", () => t("flPointAdd"), levelOf(() => t("flLevel"))),
  surfacePointMove: edits("movePoint", () => t("flPointMove"), async (io, _s, hit) => {
    const to = await io.point(t("flPointTo"), { from: [hit.x, hit.y] });
    return to && !chose(to) ? { x: hit.x, y: hit.y, z: null, to: [to.p] } : null;
  }),
  surfaceTriangleAdd: edits("addTriangle", () => t("flCorner", "1"), async (io, site, hit) => {
    const held = [hit];
    while (held.length < 3) {
      follow(io, near("addTriangle", site), (k) => shapeOf(k), () => ({ shapes: [{ points: held.map((h): P2 => [h.x, h.y]), color: WARN, dashed: true }], marks: held.map((h) => ({ at: [h.x, h.y] as P2, color: WARN })) }));
      const a = await io.point(t("flCorner", String(held.length + 1)), { free: true });
      if (!a || chose(a)) return null;
      const next = await near("addTriangle", site)(a.p);
      if (next && !held.some((h) => h.x === next.x && h.y === next.y)) held.push(next);
      else io.log(t("terrainNothing"), true);
    }
    return { x: held[0].x, y: held[0].y, z: null, to: held.map((h): P2 => [h.x, h.y]) };
  }),
  surfaceRaise: async (io, site) => {
    await which(io, site);
    const a = await io.number(t("flRaise"), Number(site.last.raise ?? 0) || null, { options: [{ id: "inside", label: t("flInside") }] });
    let ring: P2[] = [];
    let dz = a;
    if (optionIn(a)) {
      const got = await io.objects(t("flPickRing"), { kinds: ["Polyline", "LwPolyline", "Polygon", "Circle"] });
      ring = (await surfaceJob<P2[][]>({ do: "rings", ids: got.ids }))[0] ?? [];
      if (!ring.length) throw t("digNoRing");
      dz = await io.number(t("flRaise"), Number(site.last.raise ?? 0) || null);
    }
    if (typeof dz !== "number" || !dz) throw t("flNothing");
    site.last.raise = dz;
    const s = await site.terrain();
    await site.put({ ...s, edits: [...s.edits, { source: s.ground, tool: "raise", x: ring[0]?.[0] ?? 0, y: ring[0]?.[1] ?? 0, z: dz, ...(ring.length ? { to: ring } : {}) }] });
    io.log(t("flRaised", withUnit("length", dz, 3)));
  },
  surfaceGrade: async (io, site) => {
    const { ids } = await io.objects(t("flPickLines"), { kinds: LINES });
    if (!ids.length) throw t("flNothing");
    const own = [{ id: "own", label: t("surfOwn") }];
    const from = await io.number(t("surfFrom"), null, { options: own });
    const to = await io.number(t("surfTo"), null, { options: own });
    const r = await site.task(() => surfaceJob<{ ids: number[] }>({ do: "grade", ids, from: typeof from === "number" ? from : null, to: typeof to === "number" ? to : null }));
    io.log(t("surfGraded", n(r.ids.length)));
  },
  surfaceMerge: async (io, site) => {
    const s = owned(await site.terrain(), site.layers());
    const list = surfacesOf(s);
    if (list.length < 2) throw t("surfMergeNeed");
    const options = list.map((x) => ({ id: String(x.id), label: x.name }));
    const below = await io.choice(t("flBelow"), options, options[0].id);
    const above = await io.choice(t("flAbove"), options.filter((o) => o.id !== below), options.find((o) => o.id !== below)!.id);
    const made = surfaceFrom(list, { kind: "none" }, t("surfMerged"), { inputs: [{ kind: "surface", id: Number(below) }, { kind: "surface", id: Number(above) }], fit: false, style: { ...PLAIN_STYLE, triangles: true } });
    const r = await site.put({ ...s, ground: { kind: "named", id: made.id }, surfaces: [...list, made] });
    const info = r?.surfaces.find((x) => x.id === made.id)?.info;
    io.log(t("flMade", made.name, n(info?.vertices ?? 0), n(info?.triangles ?? 0)));
    site.show({ kind: "surface", id: made.id });
  },
  surfaceDelete: async (io, site) => {
    const { s, own } = await which(io, site);
    if ((await io.choice(t("flDelete", own.name), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes")) !== "yes") return;
    const surfaces = surfacesOf(s).filter((x) => x.id !== own.id).map((x) => ({ ...x, inputs: x.inputs.filter((i) => i.kind !== "surface" || i.id !== own.id) }));
    const gone: Source = { kind: "named", id: own.id };
    await site.put({ ...s, surfaces, ground: surfaces.length ? { kind: "named", id: surfaces.at(-1)!.id } : { kind: "none" }, edits: s.edits.filter((e) => !sameSource(e.source, gone)),
      reference: s.reference.kind === "surface" && sameSource(s.reference.source, gone) ? { kind: "none" } : s.reference });
    site.show(null);
    io.log(t("flDeleted", own.name));
  },
  surfaceBreak: breaks,
  surfaceBreakClear: change(() => ({ breaks: [] })),
  surfaceOuter: zone("outer"),
  surfaceOuterClear: change(() => ({ outer: [] })),
  surfaceHole: zone("holes"),
  surfaceHide: zone("hide"),
  surfaceHoleClear: change(() => ({ holes: [], hide: [] })),
  surfaceContours: style(async (now, io) => {
    const v = await io.number(t("flInterval"), now.interval ?? 1, { digits: 2, options: [{ id: "auto", label: t("flSuggested") }, { id: "off", label: t("flOff") }] });
    if (optionIn(v) === "off") return { interval: 0 };
    const major = await io.number(t("surfMajor"), now.major, { digits: 0 });
    return { interval: optionIn(v) ? null : value(v, now.interval ?? 1), major: Math.max(1, Math.round(value(major, now.major))) };
  }),
  surfaceHalf: style((now) => ({ half: !now.half })),
  surfaceSmooth: style(async (now, io) => ({ smooth: Math.max(0, Math.min(5, Math.round(value(await io.number(t("flSmooth"), now.smooth, { digits: 0 }), now.smooth)))) })),
  surfaceLabels: style((now) => ({ labels: !now.labels })),
  surfaceSlope: style((now) => ({ shade: now.shade === "slope" ? "none" : "slope" })),
  surfaceAspect: style((now) => ({ shade: now.shade === "aspect" ? "none" : "aspect" })),
  surfaceLevels: style((now) => ({ shade: now.shade === "level" ? "none" : "level" })),
  surfaceDraw: async (io, site) => {
    await which(io, site);
    const r = await site.task(() => surfaceJob<{ count: number }>({ do: "contours" }));
    io.log(t("surfDrawn", n(r.count)));
  },
  surfaceWater: async (io, site) => {
    const { own } = await which(io, site);
    const drops: P3[][] = [];
    for (;;) {
      follow(io, (p) => surfaceJob<{ path: P3[]; length: number; drop: number }>({ do: "water", id: own.id, x: p[0], y: p[1] }), (w) => ({ shapes: [{ points: w.path.map((q): P2 => [q[0], q[1]]), color: "#4f9de0", width: 2 }], marks: [] }),
        () => ({ shapes: drops.map((l) => ({ points: l.map((q): P2 => [q[0], q[1]]), color: "#4f9de0", width: 2 })), marks: [] }));
      const a = await io.point(t("flWater"), { free: true, options: drops.length ? [{ id: "undo", label: t("option_undo") }] : [] });
      if (!a) return;
      if (chose(a)) {
        await site.edit({ cmd: "undo" });
        drops.pop();
        continue;
      }
      try {
        const w = await site.task(() => surfaceJob<{ path: P3[]; length: number; drop: number }>({ do: "water", id: own.id, x: a.p[0], y: a.p[1], layer: t("flWaterLayer") }));
        drops.push(w.path);
        io.log(t("flWaterRun", withUnit("length", w.length, 2), withUnit("length", w.drop, 2)));
      } catch {
        io.log(t("surfOutsideHere"), true);
      }
    }
  },
  surfaceLegend: async (io, site) => {
    const { own } = await which(io, site);
    const a = await io.point(t("surfLegendHint"));
    if (!a || chose(a)) return;
    await site.task(() => surfaceJob({ do: "legend", at: a.p, row: 20 * site.pixel(), title: own.name }));
  },
  surfaceStats: async (io, site) => {
    const { s, own } = await which(io, site);
    // sorunlu yerlerin sayısı yalnız istenince bulunur
    const r = await io.wait(site.put({ ...s, quality: true }));
    await site.put(s);
    const f = r?.surface;
    site.show({ kind: "surface", id: own.id });
    if (!f) throw t("flNoSurface");
    io.log(t("flStats", own.name, n(f.vertices), n(f.triangles), withUnit("area", f.area, 2), formatNumber(f.zMin, 2), formatNumber(f.zMax, 2)));
    const [q, v] = [r!.quality, r!.volume];
    const m2 = (a: number) => withUnit("area", a, 2);
    const classes = (title: string, l: { name: string; area: number }[]) => ({ title, head: [t("flClass"), t("terrainArea"), "%"], digits: [null, 2, 1], rows: l.map((x) => [x.name, x.area, (100 * x.area) / (f.area || 1)]) });
    site.result({
      title: `${t("c_surfaceStats")}: ${own.name}`,
      rows: [
        [t("terrainVertexCount"), n(f.vertices)], [t("terrainTriangleCount"), n(f.triangles)], [t("terrainArea"), m2(f.area)], [t("terrainHeights"), `${formatNumber(f.zMin, 2)} – ${withUnit("length", f.zMax, 2)}`], [t("terrainContours"), n(r!.contours)],
        ...(q ? ([["terrainLongEdge", q.longEdge], ["terrainThin", q.thin], ["terrainSpikes", q.spikes], ["terrainSteep", q.steep], ["terrainFlat", q.flat]] as const).map(([k, c]): [string, string] => [t(k), n(c)]) : []),
        ...(v && v.area > 0 ? [[t("terrainCut"), withUnit("volume", v.cut, 1)], [t("terrainFill"), withUnit("volume", v.fill, 1)], [t("terrainNet"), withUnit("volume", v.cut - v.fill, 1)], [t("terrainCommonArea"), m2(v.area)], [t("terrainCell"), withUnit("length", v.cell, 2)]] as [string, string][] : []),
      ],
      notes: [...(f.duplicates > 0 ? [t("terrainDuplicates", n(f.duplicates))] : []), ...(f.failedBreaklines > 0 ? [t("terrainFailedBreaklines", n(f.failedBreaklines))] : []), ...(r!.tooManyContours ? [t("terrainTooMany")] : []), ...(v && !v.area ? [t("terrainNoOverlap")] : [])],
      more: [classes(t("terrainSlopes"), shadeRows(r, "slope")), classes(t("terrainShadeAspect"), shadeRows(r, "aspect")), ...(r!.bands.length ? [classes(t("terrainShadeLevel"), shadeRows(r, "level"))] : [])],
    });
  },
};
