/** Nokta sekmesinin toplu işleri: noktaları seç, değer, önizleme, Enter. */
import { formatCount, formatNumber, t, type MessageKey } from "../../i18n";
import { pointJob, surfaceJob, type P2, type SurfaceProblem } from "../api";
import type { Sketch } from "../Canvas";
import { chose, type Io } from "../flow";
import type { Step } from "../PointsPanel";
import type { Site, SiteFlow } from "./site";
import { tour, type Stop } from "./tour";

type Cells = [name: string, y: number, x: number, z: number | null, code: string];
interface Tried { count: number; changed: number; rows: [number, Cells, Cells][]; steps: { changed: number; skipped: number; unsure: number }[]; clashes: string[]; clashCount: number }
type Row = [id: number, name: string, y: number, x: number, z: number | null, code: string, layer: string, original: boolean];
/** Planda adı yazılan en çok nokta. */
const NAMED = 2000;
const [NEW, OLD, LEVEL] = ["#4cc9f0", "#a9b3be", "#f5a524"];
const LINES = ["Line", "Polyline", "LwPolyline", "Polygon", "Arc", "Spline", "Circle"];

/** Eski ve yeni yer, değişen ad ve kot. */
function shown(r: Tried): Sketch {
  const out: Sketch = { shapes: [], marks: [] };
  const some = r.rows.length <= NAMED;
  for (const [, was, now] of r.rows) {
    const [a, b]: P2[] = [[was[1], was[2]], [now[1], now[2]]];
    if (some && (a[0] !== b[0] || a[1] !== b[1])) out.shapes.push({ points: [a, b], color: OLD, width: 1, dashed: true });
    out.marks.push({ at: b, color: NEW, square: true });
    if (!some) continue;
    const names = now[0] !== was[0] ? `${was[0] || "–"} → ${now[0] || "–"}` : now[4] !== was[4] ? `${was[4] || "–"} → ${now[4] || "–"}` : "";
    if (names) out.marks.push({ at: b, color: NEW, label: names, plain: true, down: -14, sparse: true });
    if (now[3] !== was[3]) out.marks.push({ at: b, color: LEVEL, label: `${was[3] === null ? "–" : formatNumber(was[3], 3)} → ${now[3] === null ? "–" : formatNumber(now[3], 3)}`, plain: true, down: 14, mono: true, sparse: true });
  }
  return out;
}
async function pointsOf(io: Io): Promise<number[]> {
  const { ids } = await io.objects(t("flPickPoints"), { kinds: ["Point"] });
  if (!ids.length) throw t("flNothing");
  return ids;
}
/** Birden çok yüzey varsa hangisi; null: zemin. */
async function surfaceFor(io: Io, site: Site): Promise<number | null> {
  const s = await site.terrain();
  const list = s.surfaces ?? [];
  if (s.ground.kind === "none" && !list.length) throw t("flNoSurface");
  if (list.length < 2) return s.ground.kind === "none" ? list[0].id : null;
  const now = s.ground.kind === "named" ? s.ground.id : list.at(-1)!.id;
  return Number(await io.choice(t("flSurface"), list.map((x) => ({ id: String(x.id), label: x.name })), String(now)));
}
/** Önizleme ve onay: Enter yazar. */
async function write(io: Io, site: Site, ids: number[], steps: Step[], surface: number | null = null) {
  const r = await io.wait(pointJob<Tried>({ do: "preview", ids, steps, surface }));
  if (r.clashCount) throw t("flClash", formatCount(r.clashCount), r.clashes.slice(0, 5).join(", "));
  if (!r.changed) throw t("flUnchanged");
  const skipped = r.steps.reduce((n, s) => n + s.skipped, 0);
  if (skipped) io.log(t("flSkipped", formatCount(skipped)));
  const sketch = shown(r);
  io.draw(() => sketch);
  const ok = await io.choice(t("flApply", formatCount(r.changed)), [{ id: "yes", label: t("flYes") }, { id: "no", label: t("flNo") }], "yes");
  if (ok !== "yes") throw t("flUnchanged");
  await site.task(() => pointJob({ do: "apply", ids, steps, surface }));
  io.log(t("flPointsDone", formatCount(r.changed)));
}
const last = (site: Site, key: string, otherwise: number) => Number(site.last[key] ?? otherwise);
async function ask(io: Io, site: Site, text: MessageKey, key: string, otherwise: number, o: Parameters<Io["number"]>[2] = {}): Promise<number> {
  const v = await io.number(t(text), last(site, key, otherwise), o);
  if (typeof v !== "number") throw t("flNothing");
  site.last[key] = v;
  return v;
}
async function word(io: Io, site: Site, text: MessageKey, key: string, otherwise = ""): Promise<string> {
  const v = await io.text(t(text), String(site.last[key] ?? otherwise));
  site.last[key] = v;
  return v;
}
/** Seçim, değer, önizleme, Enter. */
const bulk = (value: (io: Io, site: Site, ids: number[]) => Promise<Step | null>, onto = false): SiteFlow => async (io, site) => {
  const ids = await pointsOf(io);
  const surface = onto ? await surfaceFor(io, site) : null;
  const step = await value(io, site, ids);
  if (step) await write(io, site, ids, [step], surface);
};
/** Fark, iki noktayla ya da sayıyla. */
const shift = async (io: Io, site: Site, ids: number[]): Promise<Step | null> => {
  const a = await io.point(t("flBase"), { options: [{ id: "value", label: t("flByValue") }] });
  if (!a) throw t("flNothing");
  if (chose(a)) return { op: "shift", dy: await ask(io, site, "ptShiftY", "shiftY", 0), dx: await ask(io, site, "ptShiftX", "shiftX", 0) };
  const rows = ids.length <= 20000 ? await pointJob<Row[]>({ do: "list", ids }) : [];
  io.draw((p) => (p ? { shapes: [{ points: [a.p, p], color: OLD, dashed: true }], marks: rows.map((r) => ({ at: [r[2] + p[0] - a.p[0], r[3] + p[1] - a.p[1]] as P2, color: NEW, square: true })) } : { shapes: [], marks: [] }));
  const b = await io.point(t("flPointTo"), { from: a.p });
  if (!b || chose(b)) throw t("flNothing");
  return { op: "shift", dy: b.p[0] - a.p[0], dx: b.p[1] - a.p[1] };
};
/** Yeni noktaların adı ve kodu; hepsi hazır değerle gelir. */
async function made(io: Io, site: Site, make: object, surface: number | null) {
  const prefix = await word(io, site, "ptPrefix", "madePrefix", "N");
  const start = Math.max(0, Math.round(await ask(io, site, "ptStart", "madeStart", 1, { digits: 0 })));
  const r = await site.task(() => pointJob<{ ids: number[]; flat: number }>({ do: "make", make, layer: site.layer(), prefix, start, code: "", surface }));
  site.last.madeStart = start + r.ids.length;
  io.log(t("ptMade", formatCount(r.ids.length)) + (r.flat ? ` ${t("flFlatMade", formatCount(r.flat))}` : ""));
  site.select(r.ids);
}
const onLines = (how: "corners" | "along"): SiteFlow => async (io, site) => {
  const { ids } = await io.objects(t("flPickLines"), { kinds: LINES });
  if (!ids.length) throw t("flNothing");
  const step = how === "along" ? await ask(io, site, "ptAlongStep", "alongStep", 10, { measure: "distance", digits: 2 }) : 0;
  await made(io, site, how === "along" ? { how, ids, step } : { how, ids }, null);
};
type Fault = "place" | "name" | "level" | "odd";
/** Hatalı noktalar; yüzeye uymayanlar en şüpheliden başlar. */
async function faulty(site: Site, what: Fault, surface: number | null): Promise<number[]> {
  if (what !== "odd") return (await pointJob<{ ids: number[] }>({ do: "find", what, visible: site.visible() })).ids;
  const bad = (await surfaceJob<SurfaceProblem[]>({ do: "problems", id: surface, angle: 5 })).filter((p) => p.kind === "spike" || p.kind === "doubt").sort((a, b) => (b.times ?? 0) - (a.times ?? 0));
  const key = (x: number, y: number) => `${x.toFixed(3)};${y.toFixed(3)}`;
  const at = new Map<string, number>();
  for (const r of await pointJob<Row[]>({ do: "list", visible: site.visible() })) at.set(key(r[2], r[3]), at.get(key(r[2], r[3])) ?? r[0]);
  return [...new Set(bad.flatMap((p) => at.get(key(p.x, p.y)) ?? []))];
}
const found = (what: Fault): SiteFlow => async (io, site) => {
  const ids = await io.wait(faulty(site, what, what === "odd" ? await surfaceFor(io, site) : null));
  io.log(ids.length ? t("ptFound", formatCount(ids.length)) : t("ptNone"));
  site.select(ids);
};
/** Bütün denetimler: hatalı noktalar tek tek gezilir; silme ve kot verme yalnız istenince yapılır. */
const check: SiteFlow = async (io, site) => {
  const s = await site.terrain();
  const surface = s.ground.kind === "none" ? undefined : s.ground.kind === "named" ? s.ground.id : null;
  const colors = { place: "#ff5c5c", name: "#ff5c5c", level: LEVEL, odd: NEW } as const;
  await tour(io, site, async () => {
    const rows = new Map((await pointJob<Row[]>({ do: "list", visible: site.visible() })).map((r) => [r[0], r]));
    const out: Stop[] = [];
    for (const what of ["place", "name", "level", "odd"] as const) {
      if (what === "odd" && surface === undefined) continue;
      for (const id of await faulty(site, what, surface ?? null)) {
        const r = rows.get(id);
        if (!r) continue;
        const drop = { id: "drop", label: t("flDrop"), run: () => site.edit({ cmd: "delete", ids: [id] }) };
        out.push({ at: [r[2], r[3]], color: colors[what], text: `${r[1] || "–"}: ${t(`ptFault_${what}`)}`, ...(what === "name" ? {} : { fixes: what === "level" ? [{ id: "level", label: t("ptLevel"), run: async () => {
          const z = await io.number(t("ptLevel"), null, { measure: "level", mark: [r[2], r[3]] });
          if (typeof z === "number") await site.task(() => pointJob({ do: "set", id, cell: "z", value: String(z) }));
        } }] : [drop] }) });
      }
    }
    return out;
  }, { clean: t("ptNone") });
};

export const POINT_FLOWS: Record<string, SiteFlow> = {
  pointSwap: bulk(async () => ({ op: "swap" })),
  pointShift: bulk(shift),
  pointRound: bulk(async (io, site) => {
    const digits = await io.choice(t("ptDigits"), [{ id: "3", label: "mm" }, { id: "2", label: "cm" }, { id: "1", label: "dm" }], String(site.last.round ?? "3"));
    site.last.round = digits;
    return { op: "round", digits: Number(digits) };
  }),
  pointRaise: bulk(async (io, site) => ({ op: "raise", dz: await ask(io, site, "ptDelta", "raisePoint", 0) })),
  pointDrape: bulk(async () => ({ op: "drape" }), true),
  pointSame: bulk(async (io, site) => ({ op: "level", z: await ask(io, site, "ptLevel", "samePoint", 0, { measure: "level" }) })),
  pointLevelText: bulk(async (io, site) => ({ op: "levelText", max: await ask(io, site, "ptMax", "textMax", 5, { measure: "distance", digits: 2 }) })),
  pointNameText: bulk(async (io, site) => ({ op: "nameText", max: await ask(io, site, "ptMax", "textMax", 5, { measure: "distance", digits: 2 }) })),
  pointTimes: bulk(async (io, site) => ({ op: "times", k: await ask(io, site, "ptTimes", "times", 0.001, { digits: 6 }) })),
  pointNoLevelSet: bulk(async () => ({ op: "clear" })),
  pointNumber: bulk(async (io, site) => {
    const prefix = await word(io, site, "ptPrefix", "numberPrefix");
    const start = Math.max(0, Math.round(await ask(io, site, "ptStart", "numberStart", 1, { digits: 0 })));
    const step = Math.max(1, Math.round(await ask(io, site, "ptStep", "numberStep", 1, { digits: 0 })));
    const order = await io.choice(t("ptOrder"), (["list", "north", "west", "nearest"] as const).map((k) => ({ id: k, label: t(`ptOrder_${k}`) })), String(site.last.numberOrder ?? "list"));
    site.last.numberOrder = order;
    return { op: "number", prefix, start, step, width: 0, order: order as "list" };
  }),
  pointAffix: bulk(async (io, site) => ({ op: "affix", prefix: await word(io, site, "ptPrefix", "affixBefore"), suffix: await word(io, site, "ptSuffix", "affixAfter") })),
  pointReplace: bulk(async (io, site) => ({ op: "replace", find: await word(io, site, "ptFind", "findName"), to: await word(io, site, "ptTo", "findTo") })),
  pointCode: bulk(async (io, site) => ({ op: "code", code: await word(io, site, "ptCode", "pointCode") })),
  pointOriginal: async (io, site) => {
    const ids = await pointsOf(io);
    const r = await site.task(() => pointJob<{ ids: number[] }>({ do: "original", ids }));
    io.log(t("ptRestored", formatCount(r.ids.length)));
  },
  pointCorners: onLines("corners"),
  pointAlong: onLines("along"),
  pointGrid: async (io, site) => {
    const surface = await surfaceFor(io, site);
    const step = await ask(io, site, "ptGridStep", "gridStep", 10, { measure: "distance", digits: 2 });
    const { ids } = await io.objects(t("flGridRing"), { kinds: ["Polyline", "LwPolyline", "Polygon", "Circle"] });
    const ring = ids.length ? (await surfaceJob<P2[][]>({ do: "rings", ids }))[0] : [];
    if (!ring) throw t("digNoRing");
    await made(io, site, { how: "grid", step, ring }, surface);
  },
  pointCheck: check,
  pointTwins: found("place"),
  pointSameName: found("name"),
  pointNoLevel: found("level"),
  pointOdd: found("odd"),
};
