/** Altyapı sekmesinin komutları: boru çizme, baca taşıma, elle verilen değerler, çizime işleme. Hesap `pegax_project::utility`'dedir. */
import { formatCount, formatNumber, t, type MessageKey } from "../../i18n";
import { errorText, fileName, pickOutput, utility, type P2, type UtilityNet, type UtilityNode, type UtilityNodeEdit, type UtilityPipe, type UtilityPipeEdit, type UtilityProfile, type UtilityResult, type UtilitySettings } from "../api";
import type { Sketch } from "../Canvas";
import { chose, optionIn, type FlowOption, type Io } from "../flow";
import type { ResultTable } from "../ResultPanel";
import { find, utilitySettings, withNode } from "../UtilityPanel";
import { withUnit } from "../units";
import { Rounds, type Site, type SiteFlow } from "./site";

export const NETS = ["sewer", "storm", "water"] as const;
export const NET_COLORS: Record<UtilityNet, string> = { sewer: "#c98b4e", storm: "#5bb98c", water: "#4fb3d9" };
const HOT = "#f5a524";
const REACH = 12;
const n2 = (v: number) => formatNumber(v, 2);
export const netName = (n: UtilityNet) => t(`util${n[0].toUpperCase()}${n.slice(1)}` as MessageKey);
const now = (site: Site) => utilitySettings(site.modules().utility);
const netOf = (site: Site, s: UtilitySettings): UtilityNet => {
  const last = site.last.net as UtilityNet | undefined;
  return last && (s[last]?.layer || !NETS.some((n) => s[n].layer)) ? last : (NETS.find((n) => s[n].layer) ?? "sewer");
};
export const withPipe = (list: readonly UtilityPipeEdit[], at: P2, c: Partial<UtilityPipeEdit>): UtilityPipeEdit[] => {
  const old = find(list, at);
  const e: UtilityPipeEdit = { ...(old ?? { d: null, slope: null, pump: null, reverse: false }), ...c, at };
  return [...list.filter((o) => o !== old), ...(e.d !== null || e.slope !== null || e.pump ? [e] : [])];
};
export const withNet = (s: UtilitySettings, net: UtilityNet, by: { layer?: string; nodes?: UtilityNodeEdit[]; pipes?: UtilityPipeEdit[] }): UtilitySettings => ({ ...s, [net]: { ...s[net], ...by } });
export const solveNet = (s: UtilitySettings, net: UtilityNet) => utility<UtilityResult>({ do: "solve", net, settings: s, draw: null });
const tell = (io: Io, net: UtilityNet, r: UtilityResult) => {
  io.log(t("flNetDone", netName(net), formatCount(r.pipes.length), formatCount(r.nodes.length), withUnit("length", r.pipes.reduce((a, p) => a + p.length, 0), 2)));
  if (r.fault) io.log(errorText(r.fault), true);
  else if (r.missing) io.log(t("flNetGround", formatCount(r.missing)), true);
  const bad = r.pipes.filter((p) => p.flags?.length).length;
  if (bad) io.log(t("flNetFlags", formatCount(bad)), true);
};
/** Şebekesi olan ağ ve sonucu. */
async function begin(io: Io, site: Site): Promise<{ s: UtilitySettings; net: UtilityNet; r: UtilityResult }> {
  const s = now(site);
  const had = NETS.filter((n) => s[n].layer);
  if (!had.length) throw t("flNoNet");
  const kind = site.thing();
  let net = kind && (kind.kind === "node" || kind.kind === "pipe") ? kind.net : netOf(site, s);
  if (had.length > 1 && !kind) net = (await io.choice(t("flNetKind"), had.map((n) => ({ id: n, label: netName(n) })), net)) as UtilityNet;
  site.last.net = net;
  return { s, net, r: await io.wait(solveNet(s, net)) };
}
const gap = (a: P2, b: P2) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const toLine = (l: readonly P2[], p: P2) => l.slice(1).reduce((best, b, i) => {
  const a = l[i];
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const k = Math.min(1, Math.max(0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return Math.min(best, Math.hypot(a[0] + k * dx - p[0], a[1] + k * dy - p[1]));
}, Infinity);
const least = <T,>(list: readonly T[], away: (v: T) => number, most: number) => list.reduce<[T | null, number]>((b, v) => (away(v) < b[1] ? [v, away(v)] : b), [null, most])[0];
export const nodeAt = (r: UtilityResult, p: P2, reach: number) => least(r.nodes, (n) => gap(n.at, p), reach);
export const pipeAt = (r: UtilityResult, p: P2, reach: number) => least(r.pipes, (n) => toLine(n.line, p), reach);

const flag = (f: string) => t(`utilFlag${f[0].toUpperCase()}${f.slice(1)}` as MessageKey);
function pipeTable(net: UtilityNet, r: UtilityResult): ResultTable {
  const name = (p: UtilityPipe) => `${r.nodes[p.from ?? p.ends[0]].name}–${r.nodes[p.to ?? p.ends[1]].name}`;
  const notes = (p: UtilityPipe) => (p.flags ?? []).map(flag).join(", ");
  const or = (v: number | undefined) => v ?? null;
  const common = { warn: (i: number) => !!r.pipes[i].flags?.length, at: (i: number) => r.pipes[i].at };
  if (net === "water") return { ...common, head: [t("utilPipe"), t("utilLength"), "Ø", "Q (L/s)", "V (m/s)", t("utilLoss"), "J (m/km)", t("utilNote")], digits: [null, 2, 0, 2, 2, 2, 2, null], rows: r.pipes.map((p) => [name(p), p.length, p.pump ? t("utilPump") : or(p.d), or(p.q), or(p.v), or(p.loss), or(p.unit), notes(p)]) };
  const storm = net === "storm";
  return {
    ...common, head: [t("utilPipe"), t("utilLength"), "Ø", "J (‰)", "Q (L/s)", "h/D (%)", "V (m/s)", t("utilUp"), t("utilDown"), ...(storm ? [t("utilTime")] : []), t("utilNote")], digits: [null, 2, 0, 2, 2, 1, 2, 2, 2, ...(storm ? [2] : []), null],
    rows: r.pipes.map((p) => [name(p), p.length, or(p.d), or(p.slope), or(p.q), or(p.fill), or(p.v), or(p.up), or(p.down), ...(storm ? [or(p.time)] : []), notes(p)]),
  };
}
/** Boru: hat türü, bacalar sırayla; borular arkadan çizilir. */
const drawPipe: SiteFlow = async (io, site) => {
  let s = now(site);
  const net = (await io.choice(t("flNetKind"), NETS.map((n) => ({ id: n, label: netName(n) })), netOf(site, s))) as UtilityNet;
  site.last.net = net;
  const layer = s[net].layer || t(`flNetLayer_${net}` as MessageKey);
  const points: P2[] = [];
  const own: { d: number | null; slope: number | null }[] = [];
  let [d, slope] = [null as number | null, null as number | null];
  const color = NET_COLORS[net];
  io.draw((p) => ({
    shapes: [{ points: p && points.length ? [...points, p] : [...points], color, width: 3 }],
    marks: [...points.map((at) => ({ at, color })), ...points.slice(1).flatMap((b, i) => (own[i + 1].d ? [{ at: [(points[i][0] + b[0]) / 2, (points[i][1] + b[1]) / 2] as P2, color, label: `Ø${formatNumber(own[i + 1].d!, 0)}`, plain: true }] : []))],
  }));
  for (;;) {
    const a = await io.point(t(points.length ? "flManholeNext" : "flManholeFrom"), {
      from: points.at(-1), options: [
        { id: "d", label: t("flDiameter", d === null ? t("flAuto") : formatNumber(d, 0)) }, ...(net === "water" ? [] : [{ id: "slope", label: t("flPipeSlope", slope === null ? t("flAuto") : n2(slope)) }]),
        ...(points.length ? [{ id: "undo", label: t("option_undo") }] : []),
      ],
    });
    if (!a) break;
    if (!chose(a)) {
      if (points.length && gap(points.at(-1)!, a.p) < 0.02) continue;
      points.push(a.p);
      own.push({ d, slope });
    } else if (a.option === "undo") points.pop(), own.pop();
    else {
      const diameter = a.option === "d";
      const v = await io.number(t(diameter ? "flDiameterAsk" : "flSlopeAsk"), diameter ? d : slope, { digits: diameter ? 0 : 2, options: [{ id: "auto", label: t("flAuto") }] });
      const given = typeof v === "number" ? v : optionIn(v) ? null : diameter ? d : slope;
      if (given !== null && given <= 0) throw t("error_invalid");
      if (diameter) d = given;
      else slope = given;
    }
    io.repaint();
  }
  if (points.length < 2) throw t("flPipeShort");
  // her boru ayrı çizgidir: ucu, birleştiği yer ve köşe bacadır
  await site.edit({ cmd: "add", shapes: points.slice(1).map((b, i) => ({ kind: "path", points: [[points[i][0], points[i][1], 0, 0], [b[0], b[1], 0, 0]] })), layer });
  let pipes = s[net].pipes;
  points.slice(1).forEach((b, i) => {
    const e = own[i + 1];
    if (e.d !== null || e.slope !== null) pipes = withPipe(pipes, [(points[i][0] + b[0]) / 2, (points[i][1] + b[1]) / 2], e);
  });
  s = withNet(s, net, { layer, pipes });
  site.set("utility", s);
  tell(io, net, await io.wait(solveNet(s, net)));
  site.show({ kind: "node", net, at: points[0] });
};
/** Var olan çizgiler şebeke olur: seçilen çizginin katmanı. */
const adopt = (net: UtilityNet): SiteFlow => async (io, site) => {
  const s = now(site);
  const hit = await io.object(t("flNetPick", netName(net)), { kinds: ["Line", "Polyline", "LwPolyline", "Polygon"], options: s[net].layer ? [{ id: "table", label: t("flTable") }] : [] });
  site.last.net = net;
  if (hit && chose(hit)) return site.window("utility");
  const next = hit ? withNet(s, net, { layer: hit.layer }) : s;
  if (!next[net].layer) throw t("flNothing");
  if (hit) site.set("utility", next);
  io.log(t("flNetLayerNow", netName(net), next[net].layer));
  tell(io, net, await io.wait(solveNet(next, net)));
};

interface Parts { s: UtilitySettings; net: UtilityNet; r: UtilityResult }
const ring = (n: UtilityNode | null): Sketch["marks"] => (n ? [{ at: n.at, color: HOT, hot: true, label: n.name }] : []);
/** Baca ya da boru gösterilir; bitirilene kadar yinelenir. */
const onNet = (want: "node" | "pipe", text: string, f: (io: Io, site: Site, q: Parts, n: UtilityNode | null, p: UtilityPipe | null) => Promise<UtilitySettings | null>, options: FlowOption[] = []): SiteFlow => async (io, site) => {
  const q = await begin(io, site);
  const rounds = new Rounds<UtilitySettings>();
  const given = site.thing();
  let first = !site.at && given?.kind === want ? given.at : null;
  const reach = () => REACH * site.pixel();
  for (;;) {
    let p = first;
    const once = !!first;
    first = null;
    if (!p) {
      io.draw((c) => {
        if (!c) return { shapes: [], marks: [] };
        if (want === "node") return { shapes: [], marks: ring(nodeAt(q.r, c, reach())) };
        const on = pipeAt(q.r, c, reach());
        return { shapes: on ? [{ points: on.line, color: HOT, width: 4 }] : [], marks: [] };
      });
      const at = site.at;
      site.at = null;
      const a = at ? { p: at, z: null } : await io.point(t(text as MessageKey), { free: true, options: [...options, ...(rounds.some ? [{ id: "undo", label: t("option_undo") }] : [])] });
      if (!a) return;
      if (chose(a)) {
        q.s = rounds.pop()!;
        site.set("utility", q.s);
        q.r = await io.wait(solveNet(q.s, q.net));
        continue;
      }
      p = a.p;
    }
    const n = want === "node" ? nodeAt(q.r, p, reach()) : null;
    const pipe = want === "pipe" ? pipeAt(q.r, p, reach()) : null;
    if (!n && !pipe) {
      if (once) continue;
      io.log(t(want === "node" ? "flNoNode" : "flNoPipe"), true);
      continue;
    }
    io.draw(() => ({ shapes: pipe ? [{ points: pipe.line, color: HOT, width: 4 }] : [], marks: ring(n) }));
    const next = await f(io, site, q, n, pipe);
    if (next) {
      rounds.push(q.s);
      q.s = next;
      site.set("utility", next);
      q.r = await io.wait(solveNet(next, q.net));
      tell(io, q.net, q.r);
      site.show(n ? { kind: "node", net: q.net, at: n.at } : { kind: "pipe", net: q.net, at: pipe!.at });
    }
    if (once) return;
  }
};
const move: SiteFlow = async (io, site) => {
  const q = await begin(io, site);
  const given = site.thing();
  let first = !site.at && given?.kind === "node" ? given.at : site.at;
  site.at = null;
  const reach = () => REACH * site.pixel();
  for (;;) {
    io.draw((c) => ({ shapes: [], marks: c ? ring(nodeAt(q.r, c, reach())) : [] }));
    const a = first ? { p: first, z: null } : await io.point(t("flNodePick"), { free: true });
    first = null;
    if (!a || chose(a)) return;
    const n = nodeAt(q.r, a.p, reach());
    if (!n) {
      io.log(t("flNoNode"), true);
      continue;
    }
    if (!n.loose) {
      io.log(t("flNodeFixed"), true);
      continue;
    }
    const i = q.r.nodes.indexOf(n);
    const tied = q.r.pipes.filter((p) => p.ends.includes(i));
    io.draw((c) => ({ shapes: c ? tied.map((p) => ({ points: p.ends[0] === i ? [c, ...p.line.slice(1)] : [...p.line.slice(0, -1), c], color: NET_COLORS[q.net], width: 3 })) : [], marks: c ? [{ at: c, color: HOT, hot: true, label: n.name }] : [] }));
    const to = await io.point(t("flPointTo"), { from: n.at });
    if (!to || chose(to)) continue;
    const kept = await site.task(() => utility<{ nodes: UtilityNodeEdit[]; pipes: UtilityPipeEdit[] }>({ do: "move", net: q.net, settings: q.s, from: n.at, to: to.p }));
    q.s = withNet(q.s, q.net, { nodes: kept.nodes, pipes: kept.pipes });
    site.set("utility", q.s);
    q.r = await io.wait(solveNet(q.s, q.net));
    tell(io, q.net, q.r);
    site.show({ kind: "node", net: q.net, at: to.p });
  }
};

export const NETWORK_FLOWS: Record<string, SiteFlow> = {
  utilityDraw: drawPipe,
  utilitySewer: adopt("sewer"),
  utilityStorm: adopt("storm"),
  utilityWater: adopt("water"),
  utilityMove: move,
  /** Akış, seçilen bacaya doğru döner. */
  utilityTurn: onNet("node", "flOutletPick", async (io, _site, q, n) => {
    if (q.net === "water") throw t("flNoOutlet");
    const nodes = q.s[q.net].nodes.map((e) => ({ ...e, outlet: false })).filter((e) => e.ground !== null || e.load !== null || e.head !== null || (e.invert ?? null) !== null);
    io.log(t("flOutletNow", n!.name));
    return withNet(q.s, q.net, { nodes: withNode(nodes, n!.at, { outlet: true }) });
  }),
  utilityNode: onNet("node", "flNodePick", async (io, _site, q, n) => {
    const old = find(q.s[q.net].nodes, n!.at);
    const auto = [{ id: "auto", label: t("flAuto") }];
    const ask = async (text: MessageKey, value: number | null | undefined) => {
      const v = await io.number(t(text), value ?? null, { measure: "level", digits: 2, options: auto });
      return typeof v === "number" ? v : optionIn(v) ? null : undefined;
    };
    const ground = await ask("flNodeGround", old?.ground ?? n!.ground);
    const level = await ask(q.net === "water" ? "flNodeHead" : "flNodeInvert", q.net === "water" ? (old?.head ?? null) : (old?.invert ?? n!.invert));
    const by: Partial<UtilityNodeEdit> = {};
    // boş Enter: gösterilen değer elle verilmiş sayılmaz
    if (ground !== undefined && ground !== (n!.ground ?? null)) by.ground = ground;
    if (q.net === "water") level !== undefined && (by.head = level);
    else if (level !== undefined && level !== (n!.invert ?? null)) by.invert = level;
    return Object.keys(by).length ? withNet(q.s, q.net, { nodes: withNode(q.s[q.net].nodes, n!.at, by) }) : null;
  }),
  utilityPipe: onNet("pipe", "flPipePick", async (io, _site, q, _n, p) => {
    const auto = [{ id: "auto", label: t("flAuto") }];
    const old = find(q.s[q.net].pipes, p!.at);
    const d = await io.number(t("flDiameterAsk"), old?.d ?? p!.d ?? null, { digits: 0, options: auto });
    const slope = q.net === "water" ? null : await io.number(t("flSlopeAsk"), old?.slope ?? p!.slope ?? null, { digits: 2, options: auto });
    const by: Partial<UtilityPipeEdit> = {};
    if (optionIn(d)) by.d = null;
    else if (typeof d === "number" && d !== (p!.d ?? null)) by.d = d;
    if (q.net !== "water") {
      if (optionIn(slope)) by.slope = null;
      else if (typeof slope === "number" && Math.abs(slope - (p!.slope ?? NaN)) > 1e-9 && slope !== p!.slope) by.slope = slope;
      else if (typeof slope === "number" && p!.slope === undefined) by.slope = slope;
    }
    if ((by.d ?? 1) <= 0 || (by.slope ?? 1) <= 0) throw t("error_invalid");
    return Object.keys(by).length ? withNet(q.s, q.net, { pipes: withPipe(q.s[q.net].pipes, p!.at, by) }) : null;
  }),
  utilityFlows: async (io, site) => {
    const q = await begin(io, site);
    tell(io, q.net, q.r);
    if (!q.r.solved) return;
    const most = (f: (p: UtilityPipe) => number | undefined) => Math.max(...q.r.pipes.map((p) => f(p) ?? 0));
    io.log(q.net === "water" ? t("flFlowsWater", n2(most((p) => Math.abs(p.q ?? 0))), n2(most((p) => p.v))) : t("flFlows", n2(q.r.out ?? most((p) => p.q)), formatNumber(most((p) => p.fill), 1), n2(most((p) => p.v))));
    site.result({ title: t("c_utilityFlows"), rows: [[t("flNetKind"), netName(q.net)]], table: pipeTable(q.net, q.r) });
  },
  /** Borular, bacalar ve metraj. */
  utilityReport: async (io, site) => {
    const q = await begin(io, site);
    if (!q.r.solved) throw q.r.fault ? errorText(q.r.fault) : t("utilMissing", formatCount(q.r.missing));
    const { net, r } = q;
    const bill = r.bill!;
    const source = r.source ?? [];
    site.result({
      title: t("c_utilityReport"),
      rows: [[t("flNetKind"), netName(net)], ...bill.lengths.map(([d, l]) => [`Ø${d}`, withUnit("length", l, 2)] as const), [t("utilCut"), formatNumber(bill.cut, 2)], [t("utilBore"), formatNumber(bill.bore, 2)]],
      notes: [
        t(net === "water" ? "utilTotalWater" : "utilTotal", formatCount(r.pipes.length), n2(bill.lengths.reduce((n, l) => n + l[1], 0)), n2(r.out!)),
        ...(net === "sewer" ? [t("utilSewage", n2(source[0] * 1000), n2(source[1] * 1000), n2(source[2] * 1000))] : net === "storm" ? [t("utilCatchment", formatNumber(source[0], 4), formatNumber(source[1], 3))] : []),
      ],
      table: pipeTable(net, r),
      more: [{
        title: t(net === "water" ? "utilJunction" : "utilNode"),
        head: net === "water" ? [t("utilJunction"), t("utilGround"), t("utilDemand"), t("utilHead"), t("utilPressure"), t("utilNote")] : [t("utilNode"), t("utilGround"), t("utilInvert"), t("utilDepth"), t("utilNote")],
        digits: [null, 2, 2, 2, 2, null], at: (i) => r.nodes[i].at, warn: (i) => !!r.nodes[i].flag,
        rows: r.nodes.map((n) => [n.name, n.ground, ...(net === "water" ? [n.tank ? t("utilTank") : (n.demand ?? null), n.head ?? null, n.pressure ?? null] : [n.invert ?? null, n.depth ?? null]), n.flag ? flag(n.flag) : n.outlet ? t("utilOutlet") : ""]),
      }],
    });
  },
  /** Hesabın bulduğu çaplar elle verilmiş sayılır: sonra değişmez. */
  utilityFreeze: async (io, site) => {
    const q = await begin(io, site);
    const own = q.s[q.net].pipes;
    const sized = q.r.pipes.filter((p) => !p.pump && p.d !== undefined);
    if (!sized.length) throw t("flNothing");
    site.set("utility", withNet(q.s, q.net, { pipes: [...own.filter((e) => e.pump), ...sized.map((p) => ({ ...(find(own, p.at) ?? { slope: null, pump: null, reverse: false }), at: p.at, d: p.d! }))] }));
    io.log(t("flPipesFixed", formatCount(sized.length)));
  },
  /** LandXML boru ağı. */
  utilitySave: async (io, site) => {
    const q = await begin(io, site);
    const file = await io.wait(pickOutput("", t(`utilSuffix${q.net[0].toUpperCase()}${q.net.slice(1)}` as MessageKey), ["xml"]));
    if (!file) return;
    const { count } = await io.wait(utility<{ count: number }>({ do: "export", net: q.net, settings: q.s, name: netName(q.net), path: file }));
    io.log(`${t("saved", fileName(file))} ${t("utilExported", formatCount(count))}`);
  },
  /** Plan çizimi; istenirse boy kesit, gösterilen yere. */
  utilityDrawOut: async (io, site) => {
    const q = await begin(io, site);
    const cap = `${q.net[0].toUpperCase()}${q.net.slice(1)}`;
    const layer = t(`utilLayer${cap}` as MessageKey);
    const what = q.net === "water" ? "plan" : await io.choice(t("flDrawWhat"), [{ id: "plan", label: t("flPlan") }, { id: "profile", label: t("roadStepProfile") }], "plan");
    if (what === "plan") await site.task(() => utility({ do: "solve", net: q.net, settings: q.s, draw: layer }));
    else {
      io.draw((c) => ({ shapes: [], marks: c ? ring(nodeAt(q.r, c, REACH * site.pixel())) : [] }));
      const a = await io.point(t("flProfileFrom"), { free: true });
      const n = a && !chose(a) ? nodeAt(q.r, a.p, REACH * site.pixel()) : null;
      if (!n) throw t("flNoNode");
      io.draw(null);
      const at = await io.point(t("flChartPlace"));
      if (!at || chose(at)) throw t("flNothing");
      await site.task(() => utility<UtilityProfile>({ do: "profile", net: q.net, settings: q.s, from: n.at, draw: { at: at.p, layer, vertical: 10, words: [t("utilGround"), t("utilInvert"), t("utilDepth"), t("utilLength")] } }));
    }
    io.log(t("utilDrawn", `${layer}_…`));
  },
};
