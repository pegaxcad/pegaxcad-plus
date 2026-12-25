import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { formatExact, parseNumber, t } from "../i18n";
import type { P2, Para, TextStyle } from "./api";
import { parse, read, show, write } from "./mtext";

/** Yazıya eklenebilen alanlar; adları iki dilde de tanınır. */
export const FIELD_NAMES = ["AD", "KOT", "ALAN", "CEVRE", "UZUNLUK", "Y", "X", "TARIH", "PROJE_ADI"] as const;
const SIGNS = ["²", "³", "°", "±", "ø", "ᵍ", "≤", "≥", "×", "·"];
/** Düzenleyicideki yazının en küçük ve en büyük boyu, piksel. */
const [SMALL, LARGE] = [13, 48];
/** 1–9: bağlantı noktası; satır üst, orta, alt. */
const CORNERS = [1, 2, 3, 4, 5, 6, 7, 8, 9] as const;

interface Props {
  start: Omit<Para, "p">;
  styles: readonly TextStyle[];
  /** yazının ekrandaki yeri ve bir çizim biriminin pikseli */
  at: P2;
  scale: number;
  onSave(p: Omit<Para, "p">): void;
  onClose(): void;
}
/** Çok satırlı yazının yerinde düzenleyicisi. Ctrl+Enter ya da dışına tıklamak kaydeder, Esc vazgeçer. */
export function TextEditor({ start, styles, at, scale, onSave, onClose }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState(() => ({ height: formatExact(start.height), width: formatExact(start.width), rot: formatExact(start.rot), spacing: formatExact(start.spacing), attach: start.attach, style: start.style ?? "", columns: String(start.columns?.[0] ?? 1), gap: formatExact(start.columns?.[1] ?? start.height * 2) }));
  const [color, setColor] = useState("#ff0000");
  const [place, setPlace] = useState<P2>(at);
  const [bad, setBad] = useState(false);
  const font = useRef("");
  useEffect(() => {
    const { list, font: f } = parse(start.raw, start.height);
    font.current = f;
    show(list, page.current!);
    page.current!.focus();
    const s = getSelection()!;
    s.selectAllChildren(page.current!);
    if (start.raw) s.collapseToEnd();
    document.execCommand("styleWithCSS", false, "false");
    document.execCommand("defaultParagraphSeparator", false, "div");
  }, []);
  // ekranın dışına taşmaz
  useLayoutEffect(() => {
    const r = box.current!.getBoundingClientRect();
    setPlace([Math.max(8, Math.min(at[0], innerWidth - r.width - 8)), Math.max(8, Math.min(at[1], innerHeight - r.height - 8))]);
  }, []);
  const save = () => {
    const [height, width, rot, spacing, gap] = [form.height, form.width, form.rot, form.spacing, form.gap].map((v) => parseNumber(v) ?? NaN);
    const count = Math.round(parseNumber(form.columns) ?? NaN);
    const text = page.current!.innerText.trim();
    if (!text && !start.raw) return onClose();
    if (!text || !(height > 0) || !(width >= 0) || !Number.isFinite(rot) || !(spacing >= 0.25 && spacing <= 4) || !(count >= 1 && count <= 20) || (count > 1 && !(gap >= 0 && width > gap * (count - 1)))) return setBad(true);
    const natural = (["r", "l", "c"] as const)[form.attach % 3];
    onSave({ raw: write(read(page.current!), height, font.current || undefined, natural), height, width, rot, spacing, attach: form.attach, style: form.style || null, columns: count > 1 ? [count, gap] : null });
  };
  /** Düğmeye basmak seçimi bozmaz. */
  const hold = { onPointerDown: (e: React.PointerEvent) => e.preventDefault(), type: "button" as const };
  const run = (command: string, value?: string) => {
    page.current!.focus();
    document.execCommand(command, false, value);
  };
  /** İmlecin ya da seçimin paragrafları. */
  const paragraphs = () => {
    const s = getSelection();
    const p = page.current!;
    if (!s?.rangeCount || !p.contains(s.anchorNode)) return [];
    const r = s.getRangeAt(0);
    // ilk satır henüz bloğa girmemiş olabilir
    if ([...p.childNodes].some((n) => !(n instanceof HTMLDivElement))) show(read(p), p);
    const all = [...p.children] as HTMLElement[];
    const hit = all.filter((d) => r.intersectsNode(d));
    return hit.length ? hit : all.slice(-1);
  };
  const indent = (by: number) => {
    for (const d of paragraphs()) {
      const n = Math.max(0, Math.min(10, Number(d.dataset.indent ?? 0) + by));
      d.style.marginLeft = n ? `${1.5 * n}em` : "";
      if (n) d.dataset.indent = String(n);
      else delete d.dataset.indent;
    }
  };
  const list = () => {
    const l = paragraphs();
    const on = l.every((d) => d.dataset.list !== undefined);
    for (const d of l) on ? delete d.dataset.list : (d.dataset.list = "");
  };
  const side = (a: string) => paragraphs().forEach((d) => (d.dataset.align = a));
  const set = (change: Partial<typeof form>) => (setBad(false), setForm({ ...form, ...change }));
  const cell = (k: "height" | "width" | "rot" | "spacing" | "columns" | "gap", label: string) => <label>{label}<input aria-label={label} value={form[k]} onChange={(e) => set({ [k]: e.target.value })} /></label>;
  const tall = parseNumber(form.height) || start.height;
  const em = Math.min(LARGE, Math.max(SMALL, tall * scale * 1.4));
  const wide = (parseNumber(form.width) || 0) * (em / 1.4 / tall);
  const columns = Math.max(1, Math.round(parseNumber(form.columns) || 1));
  return (
    <>
      <div className="editveil" onPointerDown={(e) => (e.preventDefault(), save())} />
      <div ref={box} className="textedit" role="dialog" aria-label={t("editMtext")} style={{ left: place[0], top: place[1] }} onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Escape") onClose();
        else if (e.key === "Enter" && e.ctrlKey) save();
        else if (e.key === "Tab" && e.target === page.current) {
          e.preventDefault();
          if (e.shiftKey) indent(-1);
          else run("insertText", "\t");
        }
      }}>
        <div className="textbar" role="toolbar" aria-label={t("textFormat")}>
          <button {...hold} aria-label={t("textBold")} title={`${t("textBold")} (Ctrl+B)`} onClick={() => run("bold")}><b>B</b></button>
          <button {...hold} aria-label={t("textItalic")} title={`${t("textItalic")} (Ctrl+I)`} onClick={() => run("italic")}><i>I</i></button>
          <button {...hold} aria-label={t("textUnder")} title={`${t("textUnder")} (Ctrl+U)`} onClick={() => run("underline")}><u>U</u></button>
          <button {...hold} aria-label={t("textStrike")} title={t("textStrike")} onClick={() => run("strikeThrough")}><s>S</s></button>
          <input type="color" aria-label={t("textColor")} title={t("textColor")} value={color} onChange={(e) => (setColor(e.target.value), run("foreColor", e.target.value))} />
          <button {...hold} title={t("textColorApply")} aria-label={t("textColorApply")} style={{ color }} onClick={() => run("foreColor", color)}>A</button>
          <i className="gap" />
          <button {...hold} aria-label={t("textList")} title={t("textList")} onClick={list}>1.</button>
          <button {...hold} aria-label={t("textIndent")} title={t("textIndent")} onClick={() => indent(1)}>⇥</button>
          <button {...hold} aria-label={t("textOutdent")} title={`${t("textOutdent")} (Shift+Tab)`} onClick={() => indent(-1)}>⇤</button>
          <button {...hold} aria-label={t("textTab")} title={`${t("textTab")} (Tab)`} onClick={() => run("insertText", "\t")}>↹</button>
          {(["l", "c", "r"] as const).map((a) => <button key={a} {...hold} aria-label={t(`textSide_${a}`)} title={t(`textSide_${a}`)} onClick={() => side(a)}>{a === "l" ? "⟸" : a === "c" ? "⇔" : "⟹"}</button>)}
          <i className="gap" />
          {SIGNS.map((s) => <button key={s} {...hold} aria-label={t("textSign", s)} onClick={() => run("insertText", s)}>{s}</button>)}
          <select aria-label={t("fieldInsert")} value="" onChange={(e) => run("insertText", `{${e.target.value}}`)}><option value="">{t("fieldInsert")}</option>{FIELD_NAMES.map((f) => <option key={f} value={f}>{t(`field_${f}`)}</option>)}</select>
        </div>
        <div ref={page} className="textpage" role="textbox" aria-multiline="true" aria-label={t("editText")} contentEditable suppressContentEditableWarning spellCheck={false} style={{ fontSize: em, minWidth: 220, ...(wide > 0 ? { width: Math.min(wide, innerWidth - 60) } : {}), ...(columns > 1 ? { columnCount: columns } : {}) }}
          onPaste={(e) => {
            // başka programın biçimi değil yazısı gelir
            const text = e.clipboardData.getData("text/plain");
            if (!text) return;
            e.preventDefault();
            run("insertText", text);
          }} />
        <div className="textform">
          {cell("height", t("editHeight"))}{cell("width", t("textWidth"))}{cell("rot", t("textAngle"))}{cell("spacing", t("textSpacing"))}{cell("columns", t("textColumns"))}{columns > 1 && cell("gap", t("textGap"))}
          <label>{t("textStyle")}<select aria-label={t("textStyle")} value={form.style} onChange={(e) => set({ style: e.target.value })}><option value="">{t("styleNone")}</option>{styles.map((s) => <option key={s.name}>{s.name}</option>)}</select></label>
          <span className="anchor" role="radiogroup" aria-label={t("textAnchor")}>{CORNERS.map((k) => <button key={k} type="button" role="radio" aria-checked={form.attach === k} aria-label={t("textAnchorAt", String(k))} onClick={() => set({ attach: k })} />)}</span>
          <span className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button type="button" className="primary" onClick={save}>{t("dialogSave")}</button></span>
        </div>
        {bad && <p className="warn" role="alert">{t("edit_invalid")}</p>}
      </div>
    </>
  );
}
