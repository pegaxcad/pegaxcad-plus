/** Yazdırma: modelin bir alanı ya da paftalar; önizleme aynı penceredeki asıl sayfadır. */
import { useEffect, useMemo, useState, type RefObject } from "react";
import { createPortal, flushSync } from "react-dom";
import type { Box } from "../drawing/wire";
import { formatCount, t, type MessageKey } from "../i18n";
import { errorText, pickOutput, sheetsJob, SHEET_FORMATS, type P2, type PlotSettings, type SavedFence, type Sheet, type SheetFormat, type SheetSet, type SheetSetup } from "./api";
import type { CanvasHandle } from "./Canvas";
import { Dialog } from "./Dialog";
import { outlineOf } from "./fence";
import { Check, Choice, Num, Text } from "./form";
import { today } from "./PlotPanel";
import { SetupFields } from "./SheetSetup";
import { fitScale, nameOf, parseRange, PORT, rectOf, roomOf, SCALES, SETUP, sizeOf } from "./sheets";

type Target = "printer" | SheetFormat;
const TARGETS: readonly Target[] = ["printer", ...SHEET_FORMATS];
const KEPT = "yazdirma";
interface Choices { target: Target; dpi: number; apart: boolean; setup: SheetSetup }
const read = (): Choices => {
  const none: Choices = { target: "pdf", dpi: 300, apart: false, setup: SETUP };
  try {
    return { ...none, ...(JSON.parse(localStorage.getItem(KEPT) ?? "{}") as Partial<Choices>) };
  } catch {
    return none;
  }
};

/** Sayfaları sistemin yazdırma penceresine verir: her sayfa kendi kâğıdında, kenar boşluksuz. */
async function toPrinter(set: SheetSet, which: readonly number[], dpi: number, show: (pages: { src: string; size: P2 }[] | null) => void, step: (done: number) => void) {
  const pages: { src: string; size: P2 }[] = [];
  for (const [k, index] of which.entries()) {
    const r = await sheetsJob<{ image: string; size: P2 }>({ do: "show", set, index, dpi });
    pages.push({ src: `data:image/png;base64,${r.image}`, size: r.size });
    step(k + 1);
  }
  show(pages);
  await Promise.all([...document.querySelectorAll<HTMLImageElement>(".printpages img")].map((i) => i.decode()));
  try {
    print();
  } finally {
    show(null);
  }
}

export function PrintDialog({ path, sheets, index, all, settings, words, epsg, shifts, setups, extent, fence, canvas, onStarted, onClose }: {
  path: string; sheets: readonly Sheet[]; /** açık pafta; modeldeyken null */ index: number | null; /** bütün set seçili açılır */ all: boolean;
  settings: PlotSettings; words: Record<string, string>; epsg: number; shifts: readonly number[]; setups: readonly SheetSetup[]; extent: Box | null; fence: SavedFence | null;
  canvas: RefObject<CanvasHandle | null>; onStarted(total: number): void; onClose(): void;
}) {
  const [source, setSource] = useState<"model" | "sheets">(sheets.length && (all || index !== null) ? "sheets" : "model");
  const [c, setC] = useState(read);
  const [range, setRange] = useState(all || index === null ? (sheets.length > 1 ? `1-${sheets.length}` : "1") : String(index + 1));
  const [area, setArea] = useState<"view" | "all" | "fence">("view");
  /** boş: alan kâğıda sığan en büyük yuvarlak ölçekte */
  const [scale, setScale] = useState<number | null>(null);
  const [shift, setShift] = useState<P2>([0, 0]);
  const [at, setAt] = useState(0);
  const [page, setPage] = useState<string | null>(null);
  const [fault, setFault] = useState("");
  const [busy, setBusy] = useState("");
  const [printing, setPrinting] = useState<{ src: string; size: P2 }[] | null>(null);
  const set = (v: Partial<Choices>) => {
    const next = { ...c, ...v };
    localStorage.setItem(KEPT, JSON.stringify(next));
    setC(next);
  };
  const box = useMemo((): [number, number, number, number] | null => {
    if (area === "fence" && fence) {
      const p = outlineOf(fence.fence).points;
      return [Math.min(...p.map((q) => q[0])), Math.min(...p.map((q) => q[1])), Math.max(...p.map((q) => q[0])), Math.max(...p.map((q) => q[1]))];
    }
    if (area === "all" && extent) return [extent.x0, extent.y0, extent.x1, extent.y1];
    const v = canvas.current?.view();
    return v ? [v.x - v.width / v.scale / 2, v.y - v.height / v.scale / 2, v.x + v.width / v.scale / 2, v.y + v.height / v.scale / 2] : null;
  }, [area, extent, fence]);
  const frame = rectOf(roomOf(c.setup));
  const fit = box ? fitScale(box, frame) : 1000;
  const k = (scale ?? fit) / 1000;
  const turn = area === "view" ? (canvas.current?.view().turn ?? 0) : 0;
  const model: Sheet = {
    name: "", setup: c.setup, contents: false,
    // kayma kâğıtta sağa ve yukarı artıdır: merkez ters yöne gider
    ports: box ? [{ ...PORT, grid: c.setup.frame, border: c.setup.frame, frame, scale: scale ?? fit, rot: (turn * 180) / Math.PI,
      center: [(box[0] + box[2]) / 2 - (shift[0] * Math.cos(turn) - shift[1] * Math.sin(turn)) * k, (box[1] + box[3]) / 2 - (shift[0] * Math.sin(turn) + shift[1] * Math.cos(turn)) * k] }] : [],
  };
  const list = source === "model" ? [model] : sheets;
  const which = source === "model" ? [0] : parseRange(range, sheets.length);
  const job: SheetSet = { list, settings: { ...settings, date: settings.date || today() }, words, crs: epsg, shifts };
  const shown = which?.[Math.min(at, which.length - 1)];
  const key = JSON.stringify([job, shown]);
  useEffect(() => {
    if (shown === undefined) return setPage(null);
    let live = true;
    const timer = setTimeout(() => {
      const [w, h] = sizeOf(list[shown].setup);
      // önizleme, penceresine sığan sıklıkta
      const dpi = Math.min(110, Math.max(30, (900 / Math.max(w, h)) * 25.4 * devicePixelRatio));
      sheetsJob<{ image: string }>({ do: "show", set: job, index: shown, dpi }).then((r) => live && (setPage(`data:image/png;base64,${r.image}`), setFault("")), (e) => live && (setPage(null), setFault(errorText(e))));
    }, 80);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [key]);

  const run = async () => {
    if (!which?.length) return;
    setBusy(t("printPreparing", "0", formatCount(which.length)));
    setFault("");
    try {
      if (c.target === "printer") {
        await toPrinter(job, which, Math.min(c.dpi, 300), (p) => flushSync(() => setPrinting(p)), (n) => setBusy(t("printPreparing", formatCount(n), formatCount(which.length))));
        return onClose();
      }
      const file = await pickOutput(path, t("sheetSuffix"), [c.target === "tiff" ? "tif" : c.target]);
      if (!file) return;
      const r = await sheetsJob<{ total: number }>({ do: "write", set: job, which, format: c.target, path: file, dpi: c.dpi, apart: c.apart });
      onStarted(r.total);
      onClose();
    } catch (e) {
      setFault(errorText(e));
    } finally {
      setBusy("");
    }
  };
  const raster = c.target === "png" || c.target === "tiff" || c.target === "printer";
  return (
    <Dialog title={t("print").replace(/…$/, "")} onClose={onClose} wide>
      <div className="printdialog">
        <div className="preview" data-ready={page ? "" : undefined}>
          {page ? <img src={page} alt={t("printPreview")} /> : <p className="hint">{fault || t("refReading")}</p>}
          {which && which.length > 1 && (
            <div className="row">
              <button aria-label={t("printBefore")} disabled={at <= 0} onClick={() => setAt(at - 1)}>‹</button>
              <span>{Math.min(at, which.length - 1) + 1} / {which.length} · {nameOf(list, shown!)}</span>
              <button aria-label={t("printAfter")} disabled={at >= which.length - 1} onClick={() => setAt(at + 1)}>›</button>
            </div>
          )}
        </div>
        <div className="exportdialog">
          <Choice label={t("printTarget")} value={c.target} options={TARGETS.map((v) => [v, t(`printTarget_${v}` as MessageKey)] as const)} onChange={(target) => set({ target })} />
          {raster && <Num label={t("printDpi")} value={c.dpi} min={50} max={1200} list={[100, 150, 200, 300, 400, 600]} onChange={(dpi) => dpi && set({ dpi })} />}
          <Choice label={t("printWhat")} value={source} options={[["model", t("printModel")], ...(sheets.length ? [["sheets", t("printSheets")] as const] : [])]} onChange={(v) => (setSource(v), setAt(0))} />
          {source === "sheets" ? (
            <>
              <Text label={t("printRange", String(sheets.length))} value={range} placeholder="1-3, 5" onChange={(v) => (setRange(v), setAt(0))} />
              {!which && <p className="warn">{t("printRangeBad", String(sheets.length))}</p>}
              {c.target === "pdf" && which && which.length > 1 && <Check label={t("printApart")} value={c.apart} onChange={(apart) => set({ apart })} />}
            </>
          ) : (
            <>
              <Choice label={t("printArea")} value={area} options={[["view", t("printArea_view")] as const, ["all", t("printArea_all")] as const, ...(fence ? [["fence", t("printArea_fence")] as const] : [])]} onChange={(v: "view" | "all" | "fence") => setArea(v)} />
              <Num label={t("sheetScale")} value={scale} min={1} max={1e6} hint={t("printFit", String(fit))} list={SCALES} onChange={setScale} />
              <div className="pair">
                <Num label={t("printShiftX")} value={shift[0]} min={-2000} max={2000} onChange={(v) => v !== null && setShift([v, shift[1]])} />
                <Num label={t("printShiftY")} value={shift[1]} min={-2000} max={2000} onChange={(v) => v !== null && setShift([shift[0], v])} />
              </div>
              {setups.length > 0 && <Choice label={t("sheetSetupSaved")} value={c.setup.name} options={[["", t("sheetSetupOwn")], ...setups.map((o) => [o.name, o.name] as [string, string])]} onChange={(n) => set({ setup: setups.find((o) => o.name === n) ?? { ...c.setup, name: "" } })} />}
              <SetupFields value={c.setup} onChange={(v) => set({ setup: { ...c.setup, ...v, name: "" } })} />
            </>
          )}
          {fault && page && <p className="warn" role="status">{fault}</p>}
          <div className="acts"><button onClick={onClose}>{t("dialogCancel")}</button><button className="primary" disabled={!!busy || !which?.length || !!(fault && !page)} onClick={() => void run()}>{busy || t(c.target === "printer" ? "printGo" : "dialogSave")}</button></div>
        </div>
      </div>
      {printing && createPortal(
        <div className="printpages">
          {/* ilk sayfa adsızdır: adlı sayfadan önce tarayıcı boş bir sayfa basar */}
          <style>{printing.map((p, i) => `@page ${i ? `p${i}` : ""}{size:${p.size[0]}mm ${p.size[1]}mm;margin:0}`).join("")}</style>
          {printing.map((p, i) => <img key={i} src={p.src} alt="" style={{ page: i ? `p${i}` : undefined, width: `${p.size[0]}mm`, height: `${p.size[1]}mm` }} />)}
        </div>, document.body)}
    </Dialog>
  );
}
