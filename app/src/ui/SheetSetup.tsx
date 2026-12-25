/** Sayfa ayarı: kâğıt, renk, kalınlık ve çizgi tablosu. Pafta paneli ile yazdırma penceresi ortak kullanır. */
import { t, type MessageKey } from "../i18n";
import type { Pen, SheetSetup } from "./api";
import { Cell, Check, Choice, Num } from "./form";
import { Icon } from "./icons";
import { PAPERS } from "./sheets";

const TONES = ["color", "black", "gray"] as const;
const FRESH: Pen = { color: "", layer: "", ink: "" };
const isHex = (s: string) => !s || /^#[0-9a-f]{6}$/i.test(s);

export function SetupFields({ value: s, onChange }: { value: SheetSetup; onChange(c: Partial<SheetSetup>): void }) {
  const pen = (i: number, c: Partial<Pen>) => onChange({ pens: s.pens.map((p, j) => (j === i ? { ...p, ...c } : p)) });
  return (
    <>
      <div className="pair">
        <Choice label={t("plotPaper")} value={s.paper} options={PAPERS.map((p) => [p, p] as const)} onChange={(paper) => onChange({ paper })} />
        <Choice label={t("plotDirection")} value={s.landscape ? "1" : "0"} options={[["1", t("plotLandscape")], ["0", t("plotPortrait")]]} onChange={(v) => onChange({ landscape: v === "1" })} />
      </div>
      <div className="pair">
        <Choice label={t("sheetTone")} value={s.tone} options={TONES.map((v) => [v, t(`sheetTone_${v}` as MessageKey)] as const)} onChange={(tone) => onChange({ tone })} />
        <Num label={t("plotLineWidth")} title={t("plotLineWidthTitle")} value={s.lineWidth} min={0} max={5} onChange={(v) => v !== null && onChange({ lineWidth: v })} />
      </div>
      <Check label={t("sheetFrame")} value={s.frame} onChange={(frame) => onChange({ frame })} />
      <details className="pens" open={s.pens.length > 0 || undefined}>
        <summary>{t("sheetPens")}</summary>
        <p className="hint">{t("sheetPensHint")}</p>
        {s.pens.length > 0 && (
          <div className="grid">
            <table aria-label={t("sheetPens")}>
              <thead><tr><th>{t("penColor")}</th><th>{t("penLayer")}</th><th>{t("penWidth")}</th><th>{t("penInk")}</th><th /></tr></thead>
              <tbody>
                {s.pens.map((p, i) => (
                  <tr key={i}>
                    <td><Cell label={`${t("penColor")} ${i + 1}`} value={p.color} ok={isHex} onChange={(color) => pen(i, { color })} /></td>
                    <td><Cell label={`${t("penLayer")} ${i + 1}`} value={p.layer} onChange={(layer) => pen(i, { layer })} /></td>
                    <td><Cell label={`${t("penWidth")} ${i + 1}`} value={p.width === undefined ? "" : String(p.width)} ok={(v) => !v || (Number(v.replace(",", ".")) >= 0 && Number(v.replace(",", ".")) <= 5)} onChange={(v) => pen(i, { width: v ? Number(v.replace(",", ".")) : undefined })} /></td>
                    <td><Cell label={`${t("penInk")} ${i + 1}`} value={p.ink} ok={isHex} onChange={(ink) => pen(i, { ink })} /></td>
                    <td><button aria-label={t("penRemove", String(i + 1))} onClick={() => onChange({ pens: s.pens.filter((_, j) => j !== i) })}><Icon name="close" size={10} width={2} /></button></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <div className="tools"><button onClick={() => onChange({ pens: [...s.pens, FRESH] })}>{t("penAdd")}</button></div>
      </details>
    </>
  );
}
