/** Özellikler paletinde modül nesnesi: yüzey, yol, some, kazı alanı, baca, boru, kavşak. Değişiklik `apply` ile tek adımdır. */
import type { ReactNode } from "react";
import { formatCount, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { PLAIN_STYLE, type Modules, type SurfaceStyle, type TerrainReport, type TerrainSettings } from "./api";
import { patch } from "./flows/surface";
import type { Site, Thing } from "./flows/site";
import { Cell } from "./form";
import { withUnit } from "./units";

export interface ThingProps {
  thing: Thing;
  work: TerrainSettings | null;
  modules: Modules;
  report: TerrainReport | null;
  layers: readonly string[];
  apply(title: string, f: (site: Site) => Promise<unknown>): void;
  onRun(id: string): void;
  onThing(t: Thing | null): void;
}
/** Bir satır: yalnız gösterilen değer, yazılan sayı ya da seçim. */
export const Row = ({ label, children }: { label: string; children: ReactNode }) => <><dt>{label}</dt><dd title={typeof children === "string" ? children : undefined}>{children}</dd></>;
export const Rows = ({ title, children }: { title: string; children: ReactNode }) => <><h2 className="sec">{title}</h2><dl className="kv">{children}</dl></>;
export function Num({ label, value, digits = 3, suffix = "", none, ok, onChange }: { label: string; value: number | null | undefined; digits?: number; suffix?: string; none?: string; ok?(v: number): boolean; onChange(v: number | null): void }) {
  return <Row label={label}><Cell label={label} value={value == null ? null : formatNumber(value, digits).replace(/(\.\d*?)0+$/, "$1").replace(/\.$/, "")} suffix={suffix} none={none ?? ""}
    ok={(s) => (!s && none !== undefined) || (Number.isFinite(parseNumber(s) ?? NaN) && (ok?.(parseNumber(s)!) ?? true))} onChange={(s) => onChange(s ? parseNumber(s) : null)} /></Row>;
}
export const Word = ({ label, value, onChange }: { label: string; value: string; onChange(v: string): void }) => <Row label={label}><Cell label={label} value={value} ok={(s) => !!s.trim()} onChange={(s) => onChange(s.trim())} /></Row>;
export const Choice = ({ label, value, list, onChange }: { label: string; value: string | number; list: readonly (readonly [string | number, string])[]; onChange(v: string): void }) => (
  <Row label={label}><select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)}>{list.map(([k, name]) => <option key={k} value={k}>{name}</option>)}</select></Row>
);
export const Flag = ({ label, value, onChange }: { label: string; value: boolean; onChange(v: boolean): void }) => <Choice label={label} value={value ? 1 : 0} list={[[1, t("thOn")], [0, t("thOff")]]} onChange={(v) => onChange(v === "1")} />;
export const Acts = ({ ids, onRun }: { ids: readonly string[]; onRun(id: string): void }) => <div className="tools">{ids.map((id) => <button key={id} data-command={id} onClick={() => onRun(id)}>{t(`c_${id}` as MessageKey)}</button>)}</div>;

function SurfaceThing({ thing, work, report, layers, apply, onRun }: ThingProps & { thing: { id: number } }) {
  const own = work?.surfaces?.find((s) => s.id === thing.id);
  if (!own || !work) return null;
  const style: SurfaceStyle = { ...PLAIN_STYLE, ...own.style };
  const ground = work.ground.kind === "named" && work.ground.id === own.id;
  const info = report?.surfaces.find((s) => s.id === own.id)?.info;
  const level = ground ? report?.surface : null;
  const step = style.interval ?? (ground ? report?.interval : null) ?? null;
  const change = (by: Parameters<typeof patch>[2]) => apply(t("thSurface"), async (site) => site.put(patch(await site.terrain(), own.id, by)));
  const look = (by: Partial<SurfaceStyle>) => change((s) => ({ style: { ...PLAIN_STYLE, ...s.style, ...by } }));
  const source = own.inputs.map((i) =>
    i.kind === "objects" ? t("thSourcePicked") : i.kind === "group" ? t("thSourceGroup", i.name) : i.kind === "surface" ? (work.surfaces?.find((s) => s.id === i.id)?.name ?? "") : i.layer === null ? t("terrainAll") : t("thSourceLayer", layers[i.layer] ?? ""));
  return (
    <>
      <p className="thingname"><strong>{t("thSurface")} (1)</strong></p>
      <Rows title={t("propGeneral")}>
        <Word label={t("editName")} value={own.name} onChange={(name) => change({ name })} />
      </Rows>
      <Rows title={t("thData")}>
        <Row label={t("thSource")}>{[...new Set(source)].join(", ")}</Row>
        <Row label={t("thPoints")}>{formatCount(info?.vertices ?? 0)}</Row>
        <Row label={t("thTriangles")}>{formatCount(info?.triangles ?? 0)}</Row>
        <Num label={t("thEdge")} value={own.maxEdge || null} digits={2} suffix=" m" none={t("thOff")} ok={(v) => v >= 0} onChange={(v) => change({ maxEdge: v ?? 0 })} />
        <Flag label={t("thFit")} value={own.fit} onChange={(fit) => change({ fit })} />
        {(own.breaks?.length ?? 0) > 0 && <Row label={t("thBreaks")}>{formatCount(own.breaks!.length)}</Row>}
      </Rows>
      <Rows title={t("thLook")}>
        <Flag label={t("thTriangles2")} value={style.triangles} onChange={(triangles) => look({ triangles })} />
        <Flag label={t("thContours")} value={style.interval !== 0} onChange={(on) => look({ interval: on ? null : 0 })} />
        {style.interval !== 0 && <>
          <Num label={t("thMinor")} value={step} digits={2} suffix=" m" ok={(v) => v > 0} onChange={(interval) => look({ interval })} />
          <Num label={t("thMajor")} value={step === null ? null : step * style.major} digits={2} suffix=" m" ok={(v) => v > 0} onChange={(v) => look({ major: Math.max(1, Math.round(v! / (step || 1))) })} />
          <Flag label={t("thLabels")} value={style.labels} onChange={(labels) => look({ labels })} />
        </>}
        <Choice label={t("thShade")} value={style.shade} list={(["none", "slope", "aspect", "level"] as const).map((k) => [k, t(`thShade_${k}`)])} onChange={(v) => look({ shade: v as SurfaceStyle["shade"] })} />
      </Rows>
      {info && <Rows title={t("thResult")}>
        <Row label={t("editArea")}>{withUnit("area", info.area, 2)}</Row>
        {level && <><Row label={t("propLowest")}>{`${formatNumber(level.zMin, 2)} m`}</Row><Row label={t("propHighest")}>{`${formatNumber(level.zMax, 2)} m`}</Row></>}
      </Rows>}
      <Acts ids={["surfacePoints", "surfaceCheck", "surfaceStyle"]} onRun={onRun} />
    </>
  );
}

export function ThingView(p: ThingProps) {
  if (p.thing.kind === "surface") return <SurfaceThing {...p} thing={p.thing} />;
  return null;
}
