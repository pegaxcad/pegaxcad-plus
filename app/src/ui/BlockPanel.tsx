import { useEffect, useMemo, useRef, useState } from "react";
import { formatCount, locale, searchKey, t } from "../i18n";
import { confirmReplace, errorText, fileName, noteAsk, notesJob, pickBlockPath, pickFolder, SYMBOL_GROUPS, type BlockFrom, type BlockRow, type LibraryFile, type MapSymbol, type Modules, type P2 } from "./api";
import { Check, Num, PanelHead } from "./form";
import type { NoteRun } from "./NoteDialogs";
import { useBlocks } from "./NoteParts";
import { setSettings, useSettings } from "./settings";

/** Bloğun küçük resmi. */
export function BlockSketch({ lines }: { lines: readonly P2[][] }) {
  const { d, box } = useMemo(() => {
    const all = lines.flat();
    const [xs, ys] = [all.map((p) => p[0]), all.map((p) => p[1])];
    const least = (v: number[]) => v.reduce((a, b) => Math.min(a, b), Infinity);
    const most = (v: number[]) => v.reduce((a, b) => Math.max(a, b), -Infinity);
    const [x0, y0, x1, y1] = all.length ? [least(xs), least(ys), most(xs), most(ys)] : [0, 0, 1, 1];
    const s = Math.max(x1 - x0, y1 - y0, 1e-9);
    const at = ([x, y]: P2) => `${(((x - (x0 + x1) / 2) / s) * 36).toFixed(1)} ${((((y0 + y1) / 2 - y) / s) * 36).toFixed(1)}`;
    return { d: lines.map((l) => `M${l.map(at).join("L")}`).join(""), box: "-20 -20 40 40" };
  }, [lines]);
  return <svg viewBox={box} width="40" height="40" aria-hidden="true"><path d={d} fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" vectorEffect="non-scaling-stroke" /></svg>;
}

/** Kütüphaneden eklenecek blok. */
export interface Pick { name: string; from: BlockFrom | null; tags: string[] }
interface Item extends Pick { key: string; title: string; lines: P2[][]; note?: string; words: string }
interface Props {
  revision: number;
  /** araç açılır; `drag`: sürükleniyor, bırakılınca konur */
  onPick(p: Pick, drag: boolean): void;
  onDrop(on: boolean): void;
  run: NoteRun;
  selection(): number[];
  layer: string;
  rules: Modules["codeRules"];
  onRules(r: Modules["codeRules"]): void;
  onTable(name: string): void;
  onSaid(text: string, error?: boolean): void;
  onClose(): void;
}
/** Çizimin blokları, harita sembolleri ve kütüphane klasörleri; ada göre aranır, çizime sürüklenir. */
export function BlockPanel({ revision, onPick, onDrop, run, selection, layer, rules, onRules, onTable, onSaid, onClose }: Props) {
  const { blockFolders } = useSettings();
  const here = useBlocks(true, revision, true);
  const [symbols, setSymbols] = useState<MapSymbol[]>([]);
  const [files, setFiles] = useState<{ path: string; name: string }[]>([]);
  const [read, setRead] = useState<Record<string, LibraryFile | null>>({});
  const [find, setFind] = useState("");
  const [note, setNote] = useState("");
  const [chosen, setChosen] = useState("");
  const drag = useRef<{ x: number; y: number; pick: Pick; moved: boolean } | null>(null);
  useEffect(() => void notesJob<MapSymbol[]>({ do: "symbols" }).then(setSymbols, () => {}), []);
  const load = () => notesJob<{ path: string; name: string }[]>({ do: "library", folders: blockFolders }).then((l) => (setFiles(l), setRead({}), setNote("")), (e) => setNote(errorText(e)));
  useEffect(() => void load(), [blockFolders]);
  // dosyalar sırayla okunur: arama bloğun adında da çalışır
  useEffect(() => {
    let live = true;
    void (async () => {
      for (const f of files) {
        const r = await notesJob<LibraryFile>({ do: "contents", path: f.path }).catch(() => null);
        if (!live) return;
        setRead((old) => ({ ...old, [f.path]: r }));
      }
    })();
    return () => void (live = false);
  }, [files]);
  useEffect(() => {
    const move = (e: PointerEvent) => {
      const d = drag.current;
      if (!d || d.moved || Math.hypot(e.clientX - d.x, e.clientY - d.y) < 6) return;
      d.moved = true;
      onPick(d.pick, true);
    };
    const up = (e: PointerEvent) => {
      const d = drag.current;
      drag.current = null;
      if (d?.moved) onDrop(e.target instanceof Element && !!e.target.closest(".canvas"));
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    return () => (removeEventListener("pointermove", move), removeEventListener("pointerup", up));
  });
  const words = (...s: string[]) => searchKey(s.join(" "));
  const ok = (i: Item) => !find.trim() || searchKey(find).split(/\s+/).every((w) => i.words.includes(w));
  const groups: { key: string; title: string; items: Item[]; busy?: boolean }[] = [
    { key: "here", title: t("blocksHere"), items: here.map((b): Item => ({ key: `c:${b.name}`, name: b.name, title: b.name, lines: b.lines, from: null, tags: b.attributes, note: `${formatCount(b.count)}${b.dynamic ? ` · ${t("blockDynamic")}` : ""}`, words: words(b.name) })) },
    ...SYMBOL_GROUPS.map((g) => ({ key: g, title: t(`symbols_${g}`), items: symbols.filter((s) => s.group === g).map((s): Item => ({ key: `s:${s.name}`, name: s.name, title: locale === "tr" ? s.tr : s.en, lines: s.lines, from: { symbol: s.name }, tags: [], note: s.codes[0], words: words(s.name, s.tr, s.en, ...s.codes) })) })),
    ...files.map((f) => {
      const r = read[f.path];
      const of = (name: string, lines: P2[][], tags: string[], inFile: string): Item => ({ key: `f:${f.path}:${inFile}`, name, title: name, lines, from: { file: { path: f.path, name: inFile } }, tags, words: words(name, f.name) });
      return { key: f.path, title: f.name, busy: r === undefined, items: !r ? [] : [...r.blocks.map((b) => of(b.name, b.lines, b.attributes, b.name)), ...(r.whole ? [of(r.whole.name, r.whole.lines, [], "")] : [])] };
    }),
  ];
  const unused = here.filter((b) => !b.count).map((b) => b.name);
  const mine = here.find((b) => b.name === chosen);
  const store = async () => {
    const path = await pickBlockPath(chosen);
    if (!path) return;
    try {
      await notesJob({ do: "store", name: chosen, path }).catch(async (e: { code?: string }) => {
        if (e?.code !== "library_exists") throw e;
        if (!(await confirmReplace(chosen))) return Promise.reject(null);
        return notesJob({ do: "store", name: chosen, path, replace: true });
      });
      onSaid(t("libraryStored", chosen, fileName(path)));
      void load();
    } catch (e) {
      if (e) setNote(errorText(e));
    }
  };
  return (
    <aside className="terrain blocks" aria-label={t("blocks")}>
      <PanelHead title={t("blocks")} onClose={onClose} />
      <input className="find" type="search" aria-label={t("blocksFind")} placeholder={t("blocksFind")} value={find} onChange={(e) => setFind(e.target.value)} />
      {groups.map((g) => {
        const items = g.items.filter(ok);
        if (!items.length && (find || !g.busy) && !(g.key === "here" && !find)) return null;
        return (
          <details key={g.key} open={g.key === "here" || !!find || undefined} data-group={g.key}>
            <summary>{g.title} <small>{g.busy ? "…" : formatCount(items.length)}</small></summary>
            {!items.length && !g.busy && <p className="hint">{t("blocksNone")}</p>}
            <div className="blockgrid">
              {items.map((i) => (
                <button key={i.key} data-block={i.name} aria-pressed={g.key === "here" ? i.name === chosen : undefined} title={i.title} onPointerDown={(e) => e.button === 0 && (drag.current = { x: e.clientX, y: e.clientY, pick: i, moved: false })}
                  onDragStart={(e) => e.preventDefault()} onClick={() => (g.key === "here" && setChosen(i.name), onPick(i, false))}>
                  <BlockSketch lines={i.lines} /><span>{i.title}</span>{i.note && <small>{i.note}</small>}
                </button>
              ))}
            </div>
          </details>
        );
      })}
      {mine && (
        <div className="tools" role="group" aria-label={chosen}>
          <button onClick={() => void store()}>{t("libraryStore")}</button>
          <button disabled={!mine.attributes.length} onClick={() => onTable(chosen)}>{t("attributeTable")}</button>
        </div>
      )}
      <div className="tools">
        <button onClick={() => void pickFolder().then((p) => p && !blockFolders.includes(p) && setSettings({ blockFolders: [...blockFolders, p] }))}>{t("libraryAdd")}</button>
        <button onClick={() => void load()}>{t("libraryReload")}</button>
        <button disabled={!unused.length} title={unused.slice(0, 10).join(", ")} onClick={() => void run({ op: "purge", names: unused }).then((s) => s && onSaid(t("blocksPurged", formatCount(s.report?.count ?? unused.length))))}>{t("blocksPurge")}</button>
      </div>
      {blockFolders.length > 0 && <ul className="folders">{blockFolders.map((f) => <li key={f}><span title={f}>{f}</span><button aria-label={t("libraryRemove", f)} onClick={() => setSettings({ blockFolders: blockFolders.filter((x) => x !== f) })}>×</button></li>)}</ul>}
      {note && <p className="warn" role="alert">{note}</p>}
      <Codes symbols={symbols} here={here} revision={revision} rules={rules} onRules={onRules} run={run} selection={selection} layer={layer} onSaid={onSaid} />
    </aside>
  );
}

/** Nokta koduna göre sembol: hazır kodlar ve projenin kuralları. */
function Codes({ symbols, here, revision, rules = [], onRules, run, selection, layer, onSaid }: { symbols: MapSymbol[]; here: BlockRow[]; revision: number; rules: Modules["codeRules"]; onRules: Props["onRules"]; run: NoteRun; selection: Props["selection"]; layer: string; onSaid: Props["onSaid"] }) {
  const [codes, setCodes] = useState<Record<string, number>>({});
  const [open, setOpen] = useState(false);
  const [scale, setScale] = useState(1);
  const [inside, setInside] = useState(false);
  useEffect(() => {
    if (open) noteAsk<Record<string, number>>({ op: "codeList" }).then(setCodes, () => {});
  }, [open, revision]);
  // projedeki kural hazır kodun önündedir
  const ready = useMemo(() => symbols.flatMap((s) => s.codes.map((code) => ({ code, block: s.name }))), [symbols]);
  const all = [...rules, ...ready];
  const bare = (c: string) => searchKey(c.split(/[\s.-]/)[0].replace(/\d+$/, ""));
  const of = (code: string) => (all.find((r) => searchKey(r.code) === searchKey(code)) ?? all.find((r) => searchKey(r.code) === bare(code)))?.block ?? "";
  const names = [...new Set([...here.map((b) => b.name), ...symbols.map((s) => s.name)])];
  const title = (n: string) => {
    const s = symbols.find((s) => s.name === n);
    return s ? (locale === "tr" ? s.tr : s.en) : n;
  };
  const list = Object.entries(codes).sort((a, b) => b[1] - a[1]);
  const apply = async () => {
    const used = new Set(list.map(([c]) => of(c)).filter(Boolean));
    const from = symbols.filter((s) => used.has(s.name) && !here.some((b) => b.name === s.name)).map((s): BlockFrom => ({ symbol: s.name }));
    const s = await run({ op: "codes", rules: list.flatMap(([code]) => (of(code) ? [{ code, block: of(code) }] : [])), scale, ids: inside ? selection() : [], layer }, from);
    if (s) onSaid(t("codesDone", formatCount(s.report?.count ?? 0), formatCount(s.report?.left ?? 0)));
  };
  return (
    <details className="codes" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>{t("codes")}</summary>
      <p className="hint">{t("codesHint")}</p>
      {!list.length ? <p className="hint">{t("codesNone")}</p> : (
        <>
          <ul className="coderows">{list.slice(0, 200).map(([code, n]) => (
            <li key={code}><span className="mono">{code}</span><small>{formatCount(n)}</small>
              <select aria-label={t("codesFor", code)} value={of(code)} onChange={(e) => onRules([...rules.filter((r) => searchKey(r.code) !== searchKey(code)), { code, block: e.target.value }])}>
                <option value="">{t("codesSkip")}</option>{names.map((b) => <option key={b} value={b}>{title(b)}</option>)}
              </select>
            </li>
          ))}</ul>
          <div className="pair"><Num label={t("blockScale")} value={scale} min={1e-6} onChange={(v) => v && setScale(v)} /></div>
          <Check label={t("codesInside")} value={inside} onChange={setInside} />
          <div className="tools"><button data-command="codesPlace" disabled={!list.some(([c]) => of(c))} onClick={() => void apply()}>{t("codesPlace")}</button></div>
        </>
      )}
    </details>
  );
}
