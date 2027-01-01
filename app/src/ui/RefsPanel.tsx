/** Referans yöneticisi: dış çizimler, projeler, görüntüler ve PDF. */
import { useEffect, useImperativeHandle, useState, type Ref, type RefObject } from "react";
import { formatCoord, formatCount, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { confirmRemove, errorText, fileName, pickReference, refsJob, type Attached, type Crs, type Message, type P2, type RefFit, type RefRow } from "./api";
import type { CanvasHandle, Sketch } from "./Canvas";
import { CrsPicker } from "./CrsPicker";
import { Cell, Check, Choice } from "./form";
import { Icon } from "./icons";
import { useConfirm, useParts, useShow } from "./jobs";
import { Checks } from "./rows";

const MARK = "#ff8a3d";
const TARGET = "#3fb950";
/** Yeri bilinmeyen görüntü ilk açılışta görünümün bu kadarını kaplar. */
const FIRST = 0.6;

/** Yerine oturtma: gösterilen nokta çiftleri. */
interface Fitting { pairs: [P2, P2][]; affine: boolean }

export interface RefsHandle {
  /** Dosya sorar ve ekler. */
  attach(): void;
}
interface Props {
  ref: Ref<RefsHandle>;
  canvas: RefObject<CanvasHandle | null>;
  epsg: number;
  systems: Crs[];
  list: readonly Attached[];
  onChange(l: Attached[]): void;
  rows: readonly RefRow[];
  changed: readonly number[];
  onReload(ids: readonly number[]): void;
  /** Çizime işlendi; kapalı kalacak katmanlar. */
  onBound(hidden: string[]): Promise<void>;
  onMessage(m: Message | null): void;
}

export function RefsPanel({ ref, canvas, epsg, systems, list, onChange, rows, changed, onReload, onBound, onMessage }: Props) {
  const [picked, setPicked] = useState<number | null>(null);
  const open = useParts("refs")("list");
  const show = useShow();
  const [fitting, setFitting] = useState<Fitting | null>(null);
  /** gösterilirken çizilen şekil */
  const [sketch, setSketch] = useState<Sketch | null>(null);
  const [fit, setFit] = useState<RefFit | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState(false);
  const r = list.find((a) => a.id === picked) ?? list[0];
  const row = rows.find((q) => q.id === r?.id);
  const set = (id: number, c: Partial<Attached>) => onChange(list.map((a) => (a.id === id ? { ...a, ...c } : a)));
  const state = (a: Attached) => (changed.includes(a.id) ? "changed" : rows.find((q) => q.id === a.id)?.state);

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    onMessage(null);
    try {
      await f();
    } catch (e) {
      onMessage({ kind: "error", title: t("refs"), text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  const attach = () => act(async () => {
    const path = await pickReference(t("refAttach").replace(/…$/, ""));
    if (typeof path !== "string") return;
    const id = Math.max(0, ...list.map((a) => a.id)) + 1;
    onChange([...list, { id, path, absolute: false, overlay: false, visible: true, page: 0, inverse: false, alpha: 100 }]);
    setPicked(id);
  });

  // koordinatı bilinmeyen görüntü görünümün ortasına konur; sonra noktalarla oturtulur
  useEffect(() => {
    const lost = rows.filter((q) => q.size && !q.corners && list.some((a) => a.id === q.id && !a.place));
    if (!lost.length || !canvas.current) return;
    const v = canvas.current.view();
    onChange(list.map((a) => {
      const q = lost.find((q) => q.id === a.id);
      if (!q?.size) return a;
      const k = (FIRST * Math.min(v.width / q.size[0], v.height / q.size[1])) / v.scale;
      return { ...a, crs: epsg, place: [k, 0, v.x - (k * q.size[0]) / 2, 0, -k, v.y + (k * q.size[1]) / 2] };
    }));
  }, [rows]);

  // yerine oturtma: her yeni noktada artıklar
  const pairs = fitting?.pairs ?? [];
  const fitKey = JSON.stringify([r?.id, pairs, fitting?.affine]);
  useEffect(() => {
    if (pairs.length < 2) return setFit(null), setFault("");
    let live = true;
    refsJob<RefFit>({ do: "fit", id: r.id, pairs, affine: !!fitting?.affine && pairs.length > 2 }).then((f) => live && (setFit(f), setFault("")), (e) => live && (setFit(null), setFault(errorText(e))));
    return () => void (live = false);
  }, [fitKey]);
  useEffect(() => (setFitting(null), setSketch(null)), [r?.id, open]);

  useEffect(() => {
    if (!open) return;
    const s: Sketch = sketch ?? { shapes: r?.clip?.length ? [{ points: r.clip, closed: true, color: MARK }] : [], marks: [] };
    const all = pairs.flatMap(([a, b], i) => [{ at: a, color: MARK, label: String(i + 1) }, { at: b, color: TARGET }]);
    canvas.current?.sketch({ shapes: [...s.shapes, ...pairs.map(([a, b]) => ({ points: [a, b], closed: false, color: TARGET }))], marks: [...s.marks, ...all] }, 2);
    return () => canvas.current?.sketch({ shapes: [], marks: [] }, 2);
  }, [open, sketch, fitting, r?.clip]);

  const clipBox = () => show(async (io) => {
    const first = await io.point(t("refBoxStart"));
    if (!first || !("p" in first)) return;
    const a = first.p;
    setSketch({ shapes: [], marks: [{ at: a, color: MARK }] });
    try {
      for (;;) {
        const second = await io.point(t("refBoxEnd"));
        if (!second || !("p" in second)) return;
        // görünüme dik dikdörtgen
        const p = second.p;
        const turn = canvas.current!.view().turn;
        const [c, s] = [Math.cos(turn), Math.sin(turn)];
        const along = (p[0] - a[0]) * c + (p[1] - a[1]) * s;
        const b: P2 = [a[0] + along * c, a[1] + along * s];
        if (Math.abs(along) < 1e-6 || Math.hypot(p[0] - b[0], p[1] - b[1]) < 1e-6) continue;
        return set(r.id, { clip: [a, b, p, [a[0] + p[0] - b[0], a[1] + p[1] - b[1]]] });
      }
    } finally {
      setSketch(null);
    }
  });
  const clipRing = () => show(async (io) => {
    const points: P2[] = [];
    try {
      for (;;) {
        const q = await io.point(t("refRingHint"), { from: points.at(-1) });
        if (!q || !("p" in q)) break;
        points.push(q.p);
        setSketch({ shapes: [{ points: [...points], closed: points.length > 2, color: MARK }], marks: [] });
      }
      if (points.length > 2) set(r.id, { clip: points });
    } finally {
      setSketch(null);
    }
  });
  const fitShow = () => show(async (io) => {
    let list = pairs;
    try {
      for (;;) {
        // görüntünün kendi noktası yakalanamaz: yalnız hedef yakalanır
        const from = await io.point(t("refFitFrom", String(list.length + 1)), { free: !!row?.size });
        if (!from || !("p" in from)) return;
        setSketch({ shapes: [], marks: [{ at: from.p, color: MARK, label: String(list.length + 1) }] });
        const to = await io.point(t("refFitTo"), { from: from.p });
        if (!to || !("p" in to)) return;
        list = [...list, [from.p, to.p]];
        setSketch(null);
        setFitting((f) => ({ affine: !!f?.affine, pairs: list }));
      }
    } finally {
      setSketch(null);
    }
  });
  const settle = () => {
    if (fit) set(r.id, { place: fit.place, crs: fit.crs });
    setFitting(null);
  };
  useConfirm(open, () => void (fit && settle()));
  useImperativeHandle(ref, () => ({ attach: () => void attach() }));

  const system = (n: number | null | undefined) => systems.find((c) => c[0] === n)?.[1] ?? (n ? `EPSG:${n}` : "");
  const bind = () => act(async () => {
    const b = await refsJob<{ added: number; lost: number; hidden: string[] }>({ do: "bind", id: r.id });
    onChange(list.filter((a) => a.id !== r.id));
    await onBound(b.hidden);
    onMessage({ kind: "done", title: t("refs"), text: t("refBound", formatCount(b.added)) });
  });
  return (
    <section className="jobform refs" hidden={!open} aria-label={t("refs")}>
      <div className="tools">
        <button className="primary" disabled={busy} onClick={() => void attach()}>{t("refAttach")}</button>
        <button disabled={!list.length} onClick={() => onReload(list.map((a) => a.id))}>{t("refReloadAll")}</button>
      </div>
      {!list.length && <p className="hint">{t("refNone")}</p>}
      <ul className="reflist" aria-label={t("refs")}>
        {list.map((a) => {
          const [s, name] = [state(a), fileName(a.path)];
          return (
            <li key={a.id} aria-current={a.id === r?.id || undefined} data-state={s}>
              <button className="eye" aria-label={t("refVisible", name)} aria-pressed={a.visible} onClick={() => set(a.id, { visible: !a.visible })}><Icon name={a.visible ? "eye" : "eye-off"} /></button>
              <button className="name" title={a.path} onClick={() => setPicked(a.id)}>{name}</button>
              <small>{s ? t(`ref_${s}` as MessageKey) : t("refReading")}</small>
            </li>
          );
        })}
      </ul>
      {r && (
        <>
          <dl className="kv">
            <dt>{t("refPath")}</dt><dd title={row?.file ?? r.path}>{r.path}</dd>
            {row?.method && <><dt>{t("refMethod")}</dt><dd>{t(`refMethod_${row.method}` as MessageKey)}</dd><dt>{t("refAccuracy")}</dt><dd>{row.accuracy === null ? t("refAccuracyUnknown") : row.accuracy ? `± ${formatNumber(row.accuracy, 2)} m` : t("refAccuracyExact")}</dd></>}
            {row?.count !== undefined && <><dt>{t("propObjects")}</dt><dd>{formatCount(row.count)}</dd></>}
            {row?.size && <><dt>{t("refSize")}</dt><dd>{row.size.join(" × ")} px</dd></>}
          </dl>
          {state(r) === "missing" && <p className="warn">{t("refMissingText")}</p>}
          {state(r) === "failed" && <p className="warn">{row?.error === "cycle" ? t("refCycle") : t("refFailedText", row?.error ?? "")}</p>}
          {!!row?.lost && <p className="warn">{t("refLost", formatCount(row.lost))}</p>}
          <div className="tools">
            <button onClick={() => onReload([r.id])}>{t("refReload")}</button>
            <button onClick={() => void act(async () => {
              const path = await pickReference(t("refFind").replace(/…$/, ""));
              if (typeof path === "string") set(r.id, { path, relative: undefined });
            })}>{t("refFind")}</button>
            <button disabled={busy || !row?.layers} title={t("refBindTitle")} onClick={() => void bind()}>{t("refBind")}</button>
            <button onClick={() => void act(async () => {
              if (await confirmRemove(t("refDetachText", fileName(r.path)))) onChange(list.filter((a) => a.id !== r.id));
            })}>{t("refDetach")}</button>
          </div>
          <Choice label={t("refPathKind")} value={r.absolute ? "1" : "0"} options={[["0", t("refRelative")], ["1", t("refAbsolute")]]} onChange={(v) => set(r.id, { absolute: v === "1", relative: undefined })} />
          <Choice label={t("refKind")} value={r.overlay ? "1" : "0"} options={[["0", t("refKindAttach")], ["1", t("refKindOverlay")]]} onChange={(v) => set(r.id, { overlay: v === "1" })} />
          <div className="refsystem"><span>{t("crs")}</span><CrsPicker list={systems} epsg={r.crs ?? row?.from ?? epsg} onChange={(crs) => set(r.id, { crs })} /></div>
          {(row?.from ?? epsg) !== epsg && <p className="hint">{t("refTurned", system(row?.from), system(epsg))}</p>}
          {row?.pages !== undefined && row.pages > 1 && <Choice label={t("refPage")} value={String(r.page)} options={Array.from({ length: row.pages }, (_, i) => [String(i), String(i + 1)] as const)} onChange={(v) => set(r.id, { page: Number(v) })} />}
          {row?.size && <label className="field">{t("refAlpha")}<input type="range" min={10} max={100} step={5} value={r.alpha} onChange={(e) => set(r.id, { alpha: Number(e.target.value) })} /></label>}

          <h2>{t("refClip")}</h2>
          <div className="tools">
            <button onClick={() => void clipBox()}>{t("refClipBox")}</button>
            <button onClick={() => void clipRing()}>{t("refClipRing")}</button>
            <button disabled={!r.clip?.length} onClick={() => set(r.id, { clip: [], inverse: false })}>{t("refClipOff")}</button>
          </div>
          <Check label={t("refClipInverse")} value={r.inverse} disabled={!r.clip?.length} onChange={(inverse) => set(r.id, { inverse })} />

          <h2>{t("refFit")}</h2>
          <div className="tools">
            <button disabled={!row || !(row.layers || row.corners)} onClick={() => void fitShow()}>{t("refFitStart")}</button>
            {fitting && <button disabled={!fit} onClick={settle}>{t("refFitApply")}</button>}
          </div>
          {fitting && pairs.length > 0 && (
            <div className="grid">
              <table aria-label={t("refFit")}>
                <thead><tr><th>#</th><th>{t("refFitX")}</th><th>{t("refFitY")}</th><th>{t("refResidual")}</th><th /></tr></thead>
                <tbody>
                  {pairs.map(([a, b], i) => {
                    const v = fit?.residuals[i];
                    const move = (k: 0 | 1) => (s: string) => setFitting({ ...fitting, pairs: pairs.map((p, j) => (j === i ? [a, k ? [b[0], parseNumber(s)!] : [parseNumber(s)!, b[1]]] : p)) });
                    return (
                      <tr key={i} className={fit?.suspect === i ? "warn" : undefined}>
                        <td>{i + 1}</td>
                        {([0, 1] as const).map((k) => <td key={k}><Cell label={`${t(k ? "refFitY" : "refFitX")} ${i + 1}`} value={formatCoord(b[k])} ok={(s) => parseNumber(s) !== null} onChange={move(k)} /></td>)}
                        <td>{v ? formatNumber(Math.hypot(...v), 3) : "–"}</td>
                        <td><button aria-label={t("refFitRemove", String(i + 1))} onClick={() => setFitting({ ...fitting, pairs: pairs.filter((_, j) => j !== i) })}><Icon name="kapat" /></button></td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
          {fitting && row?.size && <Check label={t("refAffine")} value={fitting.affine} disabled={pairs.length < 3} onChange={(affine) => setFitting({ ...fitting, affine })} />}
          {fault && <p className="warn">{fault}</p>}
          {fit && <p role="status">{t("refFitResult", formatNumber(fit.scale[0], 6), fit.s0 === null ? "–" : formatNumber(fit.s0, 3))}</p>}

          {row?.layers && (
            <>
              <h2>{t("layers")}</h2>
              <Checks label={t("refLayers")} names={row.layers.map((l) => l.name)} on={(n) => !r.hidden?.includes(n)} onChange={(n, on) => set(r.id, { hidden: on ? r.hidden?.filter((h) => h !== n) : [...(r.hidden ?? []), n] })} />
            </>
          )}
        </>
      )}
    </section>
  );
}
