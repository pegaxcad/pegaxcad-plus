import { useCallback, useEffect, useImperativeHandle, useRef, useState, type ReactNode, type Ref } from "react";
import type { Drawing } from "../drawing/wire";
import { formatCount, formatNumber, parseNumber, t } from "../i18n";
import {
  errorText, terrainAt, terrainChoices, terrainOverlay, terrainUpdate,
  type Choice, type Source, type TerrainReport, type TerrainSettings,
} from "./api";

type Point = { x: number; y: number };
export interface TerrainHandle { cursor(p: Point | null): void }

interface Props {
  ref: Ref<TerrainHandle>;
  open: boolean;
  onOverlay(d: Drawing): void;
}

/** Sayı alanlarının yazılı hali; geçerli olunca ayara geçer. */
interface Form {
  ground: string;
  breaklines: boolean;
  maxEdge: string;
  interval: string;
  /** "", "level" ya da kaynak */
  reference: string;
  level: string;
  showTriangles: boolean;
  quality: boolean;
}
const EMPTY: Form = { ground: "", breaklines: true, maxEdge: "", interval: "", reference: "", level: "", showTriangles: false, quality: false };

const NONE: Source = { kind: "none" };
const parseSource = (s: string): Source => (s ? JSON.parse(s) : NONE);

const positive = (v: number | null) => v === null || v > 0;
const finite = (v: number | null) => v === null || Number.isFinite(v);

/** Alanlardan biri geçersizse null. */
function settingsOf(f: Form): TerrainSettings | null {
  const [maxEdge, interval, level] = [f.maxEdge, f.interval, f.level].map(parseNumber);
  if (!positive(maxEdge) || !positive(interval) || !finite(level)) return null;
  return {
    ground: parseSource(f.ground),
    breaklines: f.breaklines,
    maxEdge: maxEdge ?? 0,
    interval,
    reference:
      f.reference === "level" ? (level === null ? { kind: "none" } : { kind: "level", z: level })
      : f.reference ? { kind: "surface", source: parseSource(f.reference) }
      : { kind: "none" },
    showTriangles: f.showTriangles,
    quality: f.quality,
  };
}

/** Eğim sınıfları (`pegax_tin::analysis::SLOPE_CLASSES`). */
const SLOPES = ["%0–5", "%5–15", "%15–30", "%30+"];

export function TerrainPanel({ ref, open, onOverlay }: Props) {
  const [choices, setChoices] = useState<Choice[] | null>(null);
  const [form, setForm] = useState(EMPTY);
  const [report, setReport] = useState<TerrainReport | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const z = useRef<HTMLOutputElement>(null);
  const slope = useRef<HTMLOutputElement>(null);
  const aspect = useRef<HTMLOutputElement>(null);
  const work = useRef({ live: true, open, wanted: null as TerrainSettings | null, running: false, at: null as Point | null, asking: false });
  work.current.open = open;

  /** İmlecin altındaki yüzey; aynı anda tek istek, sonuç imlecin son yerine ait. */
  const ask = useCallback(async () => {
    const c = work.current;
    if (c.asking) return;
    c.asking = true;
    try {
      for (;;) {
        const at = c.open ? c.at : null;
        const s = at && (await terrainAt(at.x, at.y).catch(() => null));
        if (!c.live) return;
        if (at && c.at !== at) continue;
        z.current!.value = s ? `${formatNumber(s.z, 3)} m` : "–";
        slope.current!.value = s?.slope != null ? `%${formatNumber(s.slope, 2)}` : "–";
        aspect.current!.value = s?.aspect != null ? `${formatNumber(s.aspect, 2)} grad` : "–";
        return;
      }
    } finally {
      c.asking = false;
    }
  }, []);
  useImperativeHandle(ref, () => ({
    cursor(p) {
      work.current.at = p;
      if (work.current.open) void ask();
    },
  }));

  /** Ayar değiştikçe hesap: aynı anda tek istek; bu sırada gelen ayarlardan yalnız sonuncusu hesaplanır. */
  const compute = useCallback(async (s: TerrainSettings) => {
    const c = work.current;
    c.wanted = s;
    if (c.running) return;
    c.running = true;
    setWorking(true);
    try {
      let stale = false;
      while (c.wanted && c.live) {
        const next: TerrainSettings = c.wanted;
        c.wanted = null;
        const r = await terrainUpdate(next);
        stale ||= r.overlayChanged;
        if (c.wanted || !c.live) continue;
        setReport(r);
        setError("");
        void ask();
        if (stale) {
          const d = await terrainOverlay();
          stale = false;
          if (c.live) onOverlay(d);
        }
      }
    } catch (e) {
      if (c.live) setError(errorText(e));
    } finally {
      c.running = false;
      if (c.live) setWorking(false);
    }
  }, []);

  useEffect(() => {
    const c = work.current;
    c.live = true;
    return () => void (c.live = false);
  }, []);

  // kaynaklar ve ilk hesap, panel ilk açıldığında
  useEffect(() => {
    if (!open || choices) return;
    terrainChoices().then(
      (list) => {
        if (!work.current.live) return;
        setChoices(list);
        if (list.length) setForm({ ...EMPTY, ground: JSON.stringify(list[0].source) });
      },
      (e) => work.current.live && setError(errorText(e)),
    );
  }, [open, choices]);

  const settings = settingsOf(form);
  const key = settings && JSON.stringify(settings);
  useEffect(() => {
    if (choices?.length && key) void compute(JSON.parse(key));
  }, [choices, key]);

  const set = (change: Partial<Form>) => setForm({ ...form, ...change });
  const number = (field: "maxEdge" | "interval" | "level", label: string, ok: (v: number | null) => boolean, hint?: string, placeholder?: string) => (
    <label className="field" title={hint}>
      {label}
      <input
        value={form[field]}
        inputMode="decimal"
        placeholder={placeholder}
        aria-invalid={!ok(parseNumber(form[field]))}
        onChange={(e) => set({ [field]: e.target.value })}
      />
    </label>
  );
  const check = (field: "breaklines" | "showTriangles" | "quality", label: string) => (
    <label className="check">
      <input type="checkbox" checked={form[field]} onChange={(e) => set({ [field]: e.target.checked })} />
      {label}
    </label>
  );
  const sources = (kind: "triangles" | "points", label: string) => {
    const list = choices?.filter((c) => c.source.kind === kind) ?? [];
    return list.length > 0 && (
      <optgroup label={label}>
        {list.map((c) => {
          const v = JSON.stringify(c.source);
          return <option key={v} value={v}>{c.layer || t("terrainAll")} ({formatCount(c.count)})</option>;
        })}
      </optgroup>
    );
  };
  const options = <>{sources("triangles", t("terrainTriangles"))}{sources("points", t("terrainPoints"))}</>;
  const used = [form.ground, form.reference === "level" ? "" : form.reference].map(parseSource).filter((s) => s.kind === "points");
  const lines = Math.max(0, ...used.map((s) => choices?.find((c) => JSON.stringify(c.source) === JSON.stringify(s))?.lines ?? 0));

  const table = (rows: [string, ReactNode][]) => (
    <dl className={working ? "old" : undefined}>
      {rows.map(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`}>{v}</dd>])}
    </dl>
  );
  const m = (v: number) => `${formatNumber(v, 2)} m`;
  const m2 = (v: number) => `${formatNumber(v, 1)} m²`;
  const m3 = (v: number) => `${formatNumber(v, 1)} m³`;
  const s = report?.surface;
  const q = report?.quality;
  const v = report?.volume;

  return (
    <aside className="terrain" hidden={!open} aria-label={t("terrain")} onKeyDown={(e) => e.key === "Home" && e.stopPropagation()}>
      <h2>{t("terrain")} {working && <small role="status">{t("terrainWorking")}</small>}</h2>
      {error && <p className="warn" role="alert">{error}</p>}
      {choices?.length === 0 && <p>{t("terrainNone")}</p>}
      {!!choices?.length && (
        <>
          <label className="field">
            {t("terrainGround")}
            <select value={form.ground} onChange={(e) => set({ ground: e.target.value })}>
              <option value="">{t("terrainOff")}</option>
              {options}
            </select>
          </label>
          {lines > 0 && check("breaklines", t("terrainBreaklines", formatCount(lines)))}
          {used.length > 0 && number("maxEdge", t("terrainMaxEdge"), positive, t("terrainMaxEdgeTitle"))}
          {number("interval", t("terrainInterval"), positive, undefined, report?.surface && !form.interval ? formatNumber(report.interval, 2) : "")}
          {check("showTriangles", t("terrainShowTriangles"))}
          {check("quality", t("terrainQuality"))}
          <label className="field">
            {t("terrainReference")}
            <select value={form.reference} onChange={(e) => set({ reference: e.target.value })}>
              <option value="">{t("terrainNoReference")}</option>
              <option value="level">{t("terrainLevel")}</option>
              {options}
            </select>
          </label>
          {form.reference === "level" && number("level", t("terrainLevelValue"), finite)}
          {report && !s && form.ground && !working && <p className="warn">{t("terrainFailed")}</p>}
          {s && s.duplicates > 0 && <p className="warn">{t("terrainDuplicates", formatCount(s.duplicates))}</p>}
          {s && s.failedBreaklines > 0 && <p className="warn">{t("terrainFailedBreaklines", formatCount(s.failedBreaklines))}</p>}
          {report?.tooManyContours && <p className="warn">{t("terrainTooMany")}</p>}
        </>
      )}
      <div hidden={!s}>
        <h2>{t("terrainCursor")}</h2>
        <dl>
          <dt>{t("terrainZ")}</dt><dd><output ref={z}>–</output></dd>
          <dt>{t("terrainSlope")}</dt><dd><output ref={slope}>–</output></dd>
          <dt>{t("terrainAspect")}</dt><dd><output ref={aspect}>–</output></dd>
        </dl>
      </div>
      {v && (
        <>
          <h2>{t("terrainVolume")}</h2>
          {v.area > 0
            ? table([
                [t("terrainCut"), m3(v.cut)], [t("terrainFill"), m3(v.fill)], [t("terrainNet"), m3(v.cut - v.fill)],
                [t("terrainCommonArea"), m2(v.area)], [t("terrainCell"), m(v.cell)],
              ])
            : <p className="warn">{t("terrainNoOverlap")}</p>}
        </>
      )}
      {s && (
        <>
          <h2>{t("terrainSurface")}</h2>
          {table([
            [t("terrainTriangleCount"), formatCount(s.triangles)], [t("terrainVertexCount"), formatCount(s.vertices)],
            [t("terrainArea"), m2(s.area)], [t("terrainHeights"), `${formatNumber(s.zMin, 2)} – ${m(s.zMax)}`],
            [t("terrainContours"), formatCount(report.contours)],
          ])}
          <h2>{t("terrainSlopes")}</h2>
          {table(s.slopeAreas.map((a, i) => [SLOPES[i], m2(a)]))}
        </>
      )}
      {q && (
        <>
          <h2>{t("terrainIssues")}</h2>
          {table([
            [t("terrainLongEdge"), formatCount(q.longEdge)], [t("terrainThin"), formatCount(q.thin)], [t("terrainSpikes"), formatCount(q.spikes)],
            [t("terrainSteep"), formatCount(q.steep)], [t("terrainFlat"), formatCount(q.flat)],
          ])}
        </>
      )}
    </aside>
  );
}
