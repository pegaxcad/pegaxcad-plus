/** Seçilenin özellikleri: genel, geometri, köşe tablosu, mühendislik, ek veri. Değerler nesneden okunur, değişiklik `setProp` ile gider. */
import { useEffect, useMemo, useState } from "react";
import { formatCount, formatExact, formatNumber, parseNumber, t, type MessageKey } from "../i18n";
import { layerLinetypes, type Change, type Info, type P2 } from "./api";
import type { Look } from "./Ribbon";
import { Cell } from "./form";
import { lineName, weight, WEIGHTS } from "./LayersView";
import { useRows } from "./rows";
import { withUnit } from "./units";

/** ACI: katmanınki, bloğunki, kırmızı … beyaz */
const COLORS = [256, 0, 1, 2, 3, 4, 5, 6, 7];
const CLEAR = [-1, -2, 0, 10, 20, 30, 40, 50, 60, 70, 80, 90];
/** Köşe satırının boyu, piksel (`.vertices tr`). */
const ROW = 23;
/** Alan hedefinin kenarı: ilk köşesi ve yazılan alan. */
export interface EdgeGoal { index: number; area: string }
type Props = Omit<Extract<Change, { cmd: "props" }>, "cmd" | "ids">;

const own = (v: string | number | null, plain: readonly (string | number)[]) => v !== null && !plain.includes(typeof v === "string" ? v.toUpperCase() : v);

export function Properties({ info, title, kind, layers, fields, heights, surface, near, edge, scale, onNarrow, onProp, onVertex, onMark, onShow, onEdge, onReach, onFields, onScale }: {
  info: Info;
  title: string;
  kind: string;
  layers: readonly { name: string }[];
  /** çizimin ek veri alanları */
  fields: readonly string[];
  /** köşelerin kotları: nesnenin ya da yüzeyin */
  heights: { own: boolean; z: (number | null)[] };
  surface: string;
  /** imlecin altındaki köşe */
  near: number | null;
  edge: EdgeGoal | null;
  /** çizgi tiplerinin genel ölçeği */
  scale: number;
  onNarrow(kind: string): void;
  onProp(p: Props): void;
  onVertex(index: number, to: [number, number, number]): void;
  /** tabloda üzerinde durulan köşe */
  onMark(index: number | null): void;
  onShow(at: P2): void;
  onEdge(e: EdgeGoal | null): void;
  /** hedef alanı uygular */
  onReach(): void;
  onFields(list: string[]): void;
  onScale(v: number): void;
}) {
  const s = info.single;
  const closed = !!s?.closed;
  const [linetypes, setLinetypes] = useState<string[]>([]);
  useEffect(() => void layerLinetypes().then(setLinetypes, () => {}), []);
  const names = useMemo(() => layers.map((l) => <option key={l.name}>{l.name}</option>), [layers]);
  const varies = <option value="">{t("editMixed")}</option>;
  /** Nesneye özel değer işaretlidir; katmandan ve bloktan gelen değildir. */
  const row = (label: string, special: boolean, input: React.ReactNode) => (
    <>
      <dt className={special ? "own" : undefined} title={special ? t("propOwn") : undefined}>{label}</dt>
      <dd>{input}</dd>
    </>
  );
  const special = [own(info.color, [256, 0]), own(info.linetype, ["BYLAYER", "BYBLOCK"]), own(info.lineweight, [-1, -2]), own(info.transparency, [-1, -2])];
  const points = Object.keys(info.kinds).join() === "Point";
  const mixed = [info.color, info.linetype, info.lineweight, info.transparency].includes(null);
  const clearText = (v: number) => (v === -1 ? t("propByLayer") : v === -2 ? t("propByBlock") : `${v}%`);
  const data = [...fields.filter((f) => !info.data.some((d) => d[0].toLocaleLowerCase("tr") === f.toLocaleLowerCase("tr"))).map((f): [string, string | null] => [f, ""]), ...info.data];
  const lengths = useMemo(() => (closed && s ? s.vertices.map((v, i) => { const w = s.vertices[(i + 1) % s.vertices.length]; return Math.hypot(w[0] - v[0], w[1] - v[1]); }) : []), [s, closed]);
  const goal = edge && parseNumber(edge.area);
  return (
    <>
      <h2 className="sec">{Object.keys(info.kinds).length === 1 ? `${t(`kind_${Object.keys(info.kinds)[0]}` as MessageKey)} (${formatCount(Object.values(info.kinds)[0])})` : title}</h2>
      <h2 className="sec">{t("propGeneral")}</h2>
      <dl className="kv">
        {s ? <><dt>{t("propKind")}</dt><dd>{kind}</dd></> : Object.entries(info.kinds).map(([k, n]) => [<dt key={k}><button className="narrow" data-command={`narrow:${k}`} title={t("narrowTo", t(`kind_${k}` as MessageKey))} onClick={() => onNarrow(k)}>{t(`kind_${k}` as MessageKey)}</button></dt>, <dd key={`${k}=`} className="mono">{formatCount(n)}</dd>])}
        <dt>{t("editLayerOf")}</dt>
        <dd className="mono">
          <select aria-label={t("editLayerOf")} value={info.layer ?? ""} onChange={(e) => onProp({ layer: e.target.value })}>
            {info.layer === null && varies}
            {names}
          </select>
        </dd>
        {row(t("propColor"), special[0], (
          <select aria-label={t("editColor")} value={info.color ?? ""} onChange={(e) => onProp({ color: Number(e.target.value) })}>
            {info.color === null && varies}
            {info.color !== null && !COLORS.includes(info.color) && <option value={info.color}>{info.color}</option>}
            {COLORS.map((k) => <option key={k} value={k}>{k === 256 ? t("propByLayer") : k === 0 ? t("propByBlock") : t(`color_${k}` as MessageKey)}</option>)}
          </select>
        ))}
        {row(t("layersLine"), special[1], (
          <select aria-label={t("layersLine")} value={info.linetype ?? ""} onChange={(e) => onProp({ linetype: e.target.value })}>
            {info.linetype === null && varies}
            {info.linetype !== null && !["ByLayer", "ByBlock", ...linetypes].includes(info.linetype) && <option value={info.linetype}>{lineName(info.linetype)}</option>}
            {["ByLayer", "ByBlock", ...linetypes].map((n) => <option key={n} value={n}>{lineName(n)}</option>)}
          </select>
        ))}
        {row(t("propLineScale"), own(info.linetypeScale, [1]), <Cell label={t("propLineScale")} value={info.linetypeScale === null ? null : formatExact(info.linetypeScale)} ok={(v) => (parseNumber(v) ?? 0) > 0} onChange={(v) => onProp({ linetypeScale: parseNumber(v)! })} />)}
        {row(t("layersWeight"), special[2], (
          <select aria-label={t("layersWeight")} value={info.lineweight ?? ""} onChange={(e) => onProp({ lineweight: Number(e.target.value) })}>
            {info.lineweight === null && varies}
            {[-1, -2, ...WEIGHTS].map((w) => <option key={w} value={w}>{weight(w)}</option>)}
          </select>
        ))}
        {row(t("layersClear"), special[3], (
          <select aria-label={t("layersClear")} value={info.transparency ?? ""} onChange={(e) => onProp({ transparency: Number(e.target.value) })}>
            {info.transparency === null && varies}
            {info.transparency !== null && !CLEAR.includes(info.transparency) && <option value={info.transparency}>{clearText(info.transparency)}</option>}
            {CLEAR.map((v) => <option key={v} value={v}>{clearText(v)}</option>)}
          </select>
        ))}
        {info.locked > 0 && <><dt>{t("propLocked")}</dt><dd className="mono">{formatCount(info.locked)}</dd></>}
      </dl>
      {points && <h2 className="sec">{t("kind_Point")}</h2>}
      <dl className="kv">
        {s?.name && !s.name.startsWith("*") && <><dt>{t("editName")}</dt><dd className="mono">{s.name}</dd></>}
        {s?.code && <><dt>{t("editCode")}</dt><dd className="mono">{s.code}</dd></>}
        {points && <>
          {!s && <><dt>{t("editName")}</dt><dd>{t("editMixed")}</dd></>}
          <dt>{t("propLevel")}</dt><dd><Cell label={t("propLevel")} value={info.level === null ? null : formatExact(info.level)} ok={(v) => !Number.isNaN(parseNumber(v) ?? NaN)} onChange={(v) => onProp({ z: parseNumber(v)! })} /></dd>
        </>}
      </dl>
      {(special.includes(true) || mixed) && <div className="tools"><button onClick={() => onProp({ color: 256, linetype: "ByLayer", lineweight: -1, transparency: -1 })}>{t("propAllByLayer")}</button></div>}
      {(info.length !== null || info.levels || s?.radius != null) && <h2 className="sec">{t("propEngineering")}</h2>}
      <dl className="kv numbers">
        {info.area !== null && <><dt>{t("editArea")}</dt><dd>{withUnit("area", info.area, 2)}</dd></>}
        {info.length !== null && <><dt>{t(closed ? "propPerimeter" : "editLength")}</dt><dd>{withUnit("length", info.length, closed ? 2 : 3)}</dd></>}
        {s?.radius != null && <><dt>{t("editRadiusOf")}</dt><dd>{withUnit("length", s.radius, 3)}</dd></>}
        {info.vertices > 1 && <><dt>{t("propCount")}</dt><dd>{formatCount(info.vertices)}</dd></>}
        <Levels info={info} heights={heights} />
        {!!info.slope && <><dt>{t("propSlope")}</dt><dd>%{formatNumber(info.slope, 2)}</dd></>}
      </dl>
      {closed && s && s.vertices.length > 2 && info.area !== null && (edge === null ? (
        <div className="tools"><button onClick={() => onEdge({ index: 0, area: formatNumber(info.area!, 2).replace(/\s/g, "") })}>{t("areaGoal")}</button></div>
      ) : (
        <form className="goal" aria-label={t("areaGoal")} onSubmit={(e) => (e.preventDefault(), goal && goal > 0 && onReach())}>
          <p className="hint">{t("areaGoalHint")}</p>
          <div className="pair">
            <label className="field">{t("areaEdge")}<select value={edge.index} onChange={(e) => onEdge({ ...edge, index: Number(e.target.value) })}>{lengths.map((l, i) => <option key={i} value={i}>{`${i + 1}–${((i + 1) % lengths.length) + 1} · ${withUnit("length", l, 2)}`}</option>)}</select></label>
            <label className="field">{t("areaTarget")}<input autoFocus inputMode="decimal" value={edge.area} aria-invalid={!(goal && goal > 0)} onChange={(e) => onEdge({ ...edge, area: e.target.value })} /></label>
          </div>
          <div className="tools"><button disabled={!(goal && goal > 0)}>{t("editApply")}</button><button type="button" onClick={() => onEdge(null)}>{t("dialogCancel")}</button></div>
        </form>
      ))}
      {!!s?.vertices.length && (
        <>
          <h2 className="sec">{t(s.vertices.length > 1 ? "propVertices" : "propPlace")}</h2>
          <Vertices list={s.vertices} heights={heights} near={near} onVertex={onVertex} onMark={onMark} onShow={onShow} />
          <p className="hint">{heights.own ? t("propFromObject") : surface ? t("propFromSurface", surface) : t("propNoHeights")}</p>
        </>
      )}
      <Data list={data} fields={fields} onSet={(name, value) => onProp({ data: [[name, value]] })} onFields={onFields} />
      <details>
        <summary>{t("propLineScaleAll")}</summary>
        <label className="field">{t("propLineScaleAllHint")}<Cell label={t("propLineScaleAll")} value={formatExact(scale)} ok={(v) => (parseNumber(v) ?? 0) > 0} onChange={(v) => onScale(parseNumber(v)!)} /></label>
      </details>
    </>
  );
}

/** Seçim yokken: yeni nesnenin katmanı, rengi, çizgi tipi ve kalınlığı; altında çizimin birimi, sistemi ve ölçeği. */
export function Idle({ layers, layer, look, facts, onLayer, onLook }: { layers: readonly { name: string }[]; layer: string; look: Look; facts: readonly (readonly [string, string])[]; onLayer(name: string): void; onLook(v: Partial<Look>): void }) {
  const [linetypes, setLinetypes] = useState<string[]>([]);
  useEffect(() => void layerLinetypes().then(setLinetypes, () => {}), []);
  const row = (label: string, value: string | number | null, list: readonly (readonly [string | number, string])[], put: (v: string) => void) => (
    <>
      <dt>{label}</dt>
      <dd><select aria-label={label} value={value ?? ""} onChange={(e) => put(e.target.value)}>{list.map(([k, name]) => <option key={k} value={k}>{name}</option>)}</select></dd>
    </>
  );
  return (
    <>
      <p className="nopick">{t("propNone")}</p>
      <h2 className="sec">{t("propGeneral")}</h2>
      <dl className="kv">
        {row(t("propColor"), look.color, COLORS.map((k) => [k, k === 256 ? t("propByLayer") : k === 0 ? t("propByBlock") : t(`color_${k}` as MessageKey)]), (v) => onLook({ color: Number(v) }))}
        {row(t("editLayerOf"), layer, layers.map((l) => [l.name, l.name]), onLayer)}
        {row(t("layersLine"), look.linetype, ["ByLayer", "ByBlock", ...linetypes].map((n) => [n, lineName(n)]), (linetype) => onLook({ linetype }))}
        {row(t("layersWeight"), look.lineweight, [-1, -2, ...WEIGHTS].map((w) => [w, weight(w)]), (v) => onLook({ lineweight: Number(v) }))}
      </dl>
      <h2 className="sec">{t("propertiesDrawing")}</h2>
      <dl className="kv numbers">{facts.map(([k, v]) => [<dt key={k}>{k}</dt>, <dd key={`${k}=`} title={v}>{v}</dd>])}</dl>
    </>
  );
}

function Levels({ info, heights }: { info: Info; heights: { own: boolean; z: (number | null)[] } }) {
  const found = heights.own ? [] : heights.z.filter((z) => z !== null);
  const [a, b] = !heights.own && found.length > 1 ? [Math.min(...found), Math.max(...found)] : (info.levels ?? [0, 0]);
  if ((!info.levels || (!a && !b)) && !found.length) return null;
  if (info.count > 1 && a !== b) return <><dt>{t("propLowest")}</dt><dd>{formatNumber(a, 3)} m</dd><dt>{t("propHighest")}</dt><dd>{formatNumber(b, 3)} m</dd></>;
  return <><dt>{t("propHeights")}</dt><dd>{a === b ? formatNumber(a, 2) : `${formatNumber(a, 2)} – ${formatNumber(b, 2)}`} m</dd></>;
}

/** Köşeler: sayıya tıklayınca düzenlenir, satırın üstünde durunca köşe çizimde işaretlenir. */
function Vertices({ list, heights, near, onVertex, onMark, onShow }: { list: [number, number, number][]; heights: { own: boolean; z: (number | null)[] }; near: number | null; onVertex(index: number, to: [number, number, number]): void; onMark(i: number | null): void; onShow(at: P2): void }) {
  const rows = useRows(list.length, ROW);
  const [cell, setCell] = useState<{ row: number; column: number; text: string } | null>(null);
  useEffect(() => setCell(null), [list]);
  useEffect(() => void (near !== null && rows.reveal(near)), [near]);
  const save = () => {
    if (!cell) return;
    const [v, old] = [parseNumber(cell.text), list[cell.row]];
    if (v === null || Number.isNaN(v)) return;
    setCell(null);
    if (v !== old[cell.column]) onVertex(cell.row, old.with(cell.column, v) as [number, number, number]);
  };
  return (
    <div className="vertexbox" ref={rows.ref} onPointerLeave={() => onMark(null)}>
      <table className="vertices">
        <thead><tr><th>{t("propNo")}</th><th>{t("propEast")}</th><th>{t("propNorth")}</th><th>Z</th></tr></thead>
        <tbody>
          {rows.before > 0 && <tr aria-hidden="true" style={{ height: rows.before }} />}
          {list.slice(rows.first, rows.last).map((v, k) => {
            const i = rows.first + k;
            const z = heights.own ? v[2] : heights.z[i];
            return (
              <tr key={i} aria-selected={near === i} onPointerEnter={() => onMark(i)}>
                <td><button title={t("propShowVertex")} onClick={() => onShow([v[0], v[1]])}>{i + 1}</button></td>
                {[v[0], v[1], z].map((x, column) => (
                  <td key={column}>{cell?.row === i && cell.column === column ? (
                    <input autoFocus aria-label={`${i + 1} ${[t("propEast"), t("propNorth"), "Z"][column]}`} value={cell.text} aria-invalid={Number.isNaN(parseNumber(cell.text) ?? NaN)} onFocus={(e) => e.target.select()} onChange={(e) => setCell({ ...cell, text: e.target.value })} onBlur={save} onKeyDown={(e) => {
                      if (e.key === "Enter") save();
                      if (e.key !== "Escape") return;
                      e.stopPropagation();
                      setCell(null);
                    }} />
                  ) : <button aria-label={`${i + 1} ${[t("propEast"), t("propNorth"), "Z"][column]}`} onClick={() => setCell({ row: i, column, text: formatExact(v[column]) })}>{x == null ? "–" : formatNumber(x, 2)}</button>}</td>
                ))}
              </tr>
            );
          })}
          {rows.after > 0 && <tr aria-hidden="true" style={{ height: rows.after }} />}
        </tbody>
      </table>
    </div>
  );
}

/** Nesnenin ek verisi; alanlar çizimindir, değer nesnenindir. */
function Data({ list, fields, onSet, onFields }: { list: [string, string | null][]; fields: readonly string[]; onSet(name: string, value: string): void; onFields(list: string[]): void }) {
  const [name, setName] = useState("");
  const clean = name.trim();
  const ok = !!clean && clean.length <= 40 && !/[={}[\]]/.test(clean) && !list.some((d) => d[0].toLocaleLowerCase("tr") === clean.toLocaleLowerCase("tr"));
  return (
    <section className="data" aria-label={t("propData")}>
      <h2 className="sec">{t("propData")}</h2>
      <dl className="kv">
        {list.map(([n, v]) => (
          <div key={n} className="pairrow">
            <dt title={n}>{n}</dt>
            <dd><Cell label={n} value={v} ok={(s) => s.length <= 200} onChange={(s) => onSet(n, s)} />{fields.includes(n) && v === "" && <button className="link" aria-label={t("layersForget", n)} title={t("layersForget", n)} onClick={() => onFields(fields.filter((f) => f !== n))}>×</button>}</dd>
          </div>
        ))}
      </dl>
      <form className="addfield" onSubmit={(e) => {
        e.preventDefault();
        if (!ok) return;
        onFields([...fields, clean]);
        setName("");
      }}>
        <input aria-label={t("propNewData")} placeholder={t("propNewData")} list="ek-veri" value={name} onChange={(e) => setName(e.target.value)} />
        <datalist id="ek-veri">{([t("dataOwner"), t("dataSheet"), t("dataState")]).map((n) => <option key={n}>{n}</option>)}</datalist>
        <button disabled={!ok}>+</button>
      </form>
    </section>
  );
}
