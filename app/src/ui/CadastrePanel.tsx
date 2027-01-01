/** Kadastro ve imarın ayarları: parsel katmanı ve 18. madde. İşlerin kendisi akıştır (`flows/cadastre.ts`). */
import type { Layer } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";
import type { CadastreSettings } from "./api";
import { Check, Choice, Field, Num } from "./form";
import { useParts } from "./jobs";

/** `pegax_project::CadastreSettings::default` */
export const CADASTRE_DEFAULTS: CadastreSettings = {
  parcels: "", names: "", network: false, titles: "", accuracy: 0, zone: "", margin: 0, public: [], site: "", plots: "", plotNames: "", limit: 45, lots: "",
};
interface Props { layers: readonly Layer[]; settings: CadastreSettings | undefined; onChange(s: CadastreSettings): void }

export function CadastrePanel({ layers, settings: given, onChange }: Props) {
  const s = { ...CADASTRE_DEFAULTS, ...given };
  const on = useParts("cadastre");
  const set = (c: Partial<CadastreSettings>) => onChange({ ...s, ...c });
  const names = [...new Set([...layers.map((l) => l.name)])];
  /** Kayıtlı katman çizimde yoksa da görünür. */
  const layer = (label: MessageKey, value: string, empty: MessageKey, change: (v: string) => void) => (
    <Choice label={t(label)} value={value} options={[["", t(empty)], ...[...new Set(value ? [...names, value] : names)].map((n) => [n, n] as const)]} onChange={change} />
  );
  const titles = (
    <Field label={t("cadTitles")} title={t("cadTitlesHelp")}>
      <textarea rows={4} spellCheck={false} wrap="off" value={s.titles} placeholder={t("cadTitlesExample")} onChange={(e) => set({ titles: e.target.value })} />
    </Field>
  );

  return (
    <div className="jobform survey" aria-label={t("cadastre")}>
      <div className="pair">
        {layer("cadParcels", s.parcels, "cadChoose", (parcels) => set({ parcels }))}
        {layer("cadNames", s.names, "cadSame", (names) => set({ names }))}
      </div>
      {on("settings") && (
        <>
          <Check label={t("cadNetwork")} value={s.network} onChange={(network) => set({ network })} />
          {titles}
          <p className="hint">{t("cadTitlesHelp")}</p>
          <Num label={t("cadAccuracy")} title={t("cadAccuracyTitle")} value={s.accuracy} min={0} max={100} list={[0, 0.09, 0.21, 0.35, 0.6]} onChange={(v) => v !== null && set({ accuracy: v })} />
        </>
      )}
      {on("arrange") && (
        <>
          <div className="pair">
            {layer("cadPlots", s.plots, "cadChoose", (plots) => set({ plots }))}
            {layer("cadPlotNames", s.plotNames, "cadSame", (plotNames) => set({ plotNames }))}
            {layer("cadSite", s.site, "cadUnion", (site) => set({ site }))}
            <Num label={t("cadMost")} value={s.limit} min={0} max={100} onChange={(v) => v !== null && set({ limit: v })} />
          </div>
          <details open={!s.public.length}>
            <summary>{t("cadPublic")}{s.public.length > 0 && `: ${s.public.join(", ")}`}</summary>
            <div className="choices">
              {[...new Set([...names, ...s.public])].map((n) => <Check key={n} label={n} value={s.public.includes(n)} onChange={(on) => set({ public: on ? [...s.public, n] : s.public.filter((p) => p !== n) })} />)}
            </div>
          </details>
          {titles}
          <Field label={t("cadLots")} title={t("cadLotsHelp")}>
            <textarea rows={2} spellCheck={false} wrap="off" value={s.lots} placeholder={t("cadLotsExample")} onChange={(e) => set({ lots: e.target.value })} />
          </Field>
          <p className="hint">{t("cadLotsHelp")}</p>
        </>
      )}
    </div>
  );
}
