/**
 * Çok satırlı yazının düzenleyicideki hali ile DWG'nin biçim kodları arasındaki çeviri. Çizicinin okuduğu kodlar
 * (`pegax_model::mtext`): `\L \K \C \c \f…|b1|i1; \p \P`. Tanınmayan kod düzenleyicide görünmez ama paragrafın başında saklanır.
 */
export interface Style { b: boolean; i: boolean; u: boolean; s: boolean; /** #rrggbb; boşsa yazının rengi */ color: string }
export interface Run extends Style { text: string }
/** `indent`: sol girinti, düzey; `list`: numaralı; `align`: boş, l, c, r */
export interface Paragraph { runs: Run[]; indent: number; list: boolean; align: "" | "l" | "c" | "r" }
const PLAIN: Style = { b: false, i: false, u: false, s: false, color: "" };
/** Bir girinti düzeyi, yazı yüksekliğinin katı. */
const INDENT = 3;
const ACI = ["", "#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ffffff", "#808080", "#c0c0c0"];
const same = (a: Style, b: Style) => a.b === b.b && a.i === b.i && a.u === b.u && a.s === b.s && a.color === b.color;

/** Biçim kodlarından paragraflar. `height`: yazı yüksekliği (girintiler çizim birimindedir). `font`: yazının tipi. */
export function parse(raw: string, height: number): { list: Paragraph[]; font: string } {
  const list: Paragraph[] = [];
  let now: Style = { ...PLAIN };
  let font = "";
  let [indent, align] = [0, "" as Paragraph["align"]];
  const stack: Style[] = [];
  let p: Paragraph = { runs: [], indent, list: false, align };
  const put = (text: string) => {
    const l = p.runs.at(-1);
    if (l && same(l, now)) l.text += text;
    else p.runs.push({ ...now, text });
  };
  const end = () => {
    // "1.<sekme>" ile başlayan girintili paragraf listenin öğesidir
    const first = p.runs[0];
    const mark = first && /^\d+[.)]\t/.exec(first.text);
    if (mark && p.indent > 0) {
      p.list = true;
      p.indent--;
      first.text = first.text.slice(mark[0].length);
      if (!first.text) p.runs.shift();
    }
    list.push(p);
  };
  const s = raw.replace(/\^I/g, "\t").replace(/%%d/gi, "°").replace(/%%c/gi, "ø").replace(/%%p/gi, "±").replace(/\\U\+([0-9a-f]{4})/gi, (_, h: string) => String.fromCharCode(parseInt(h, 16)));
  for (let k = 0; k < s.length; k++) {
    const ch = s[k];
    if (ch === "{") stack.push({ ...now });
    else if (ch === "}") now = stack.pop() ?? now;
    else if (ch !== "\\") put(ch);
    else {
      const code = s[++k];
      const value = () => {
        const to = s.indexOf(";", k);
        const v = s.slice(k + 1, to < 0 ? s.length : to);
        k = to < 0 ? s.length : to;
        return v;
      };
      if (code === "P") {
        end();
        p = { runs: [], indent, list: false, align };
      } else if (code === "~") put("\u00a0");
      else if (code === "L" || code === "l") now = { ...now, u: code === "L" };
      else if (code === "K" || code === "k") now = { ...now, s: code === "K" };
      else if (code === "C") {
        const c = Number(value());
        now = { ...now, color: ACI[c] ?? "" };
      } else if (code === "c") {
        const c = Number(value());
        now = { ...now, color: c ? `#${[c & 255, (c >> 8) & 255, (c >> 16) & 255].map((v) => v.toString(16).padStart(2, "0")).join("")}` : "" };
      } else if (code === "f" || code === "F") {
        const [name, ...parts] = value().split("|");
        font ||= name;
        for (const q of parts) if (/^[bi][01]$/.test(q)) now = { ...now, [q[0]]: q[1] === "1" };
      } else if (code === "S") put(value().replace(/[\^#]/, "/"));
      else if (code === "p") {
        for (const q of value().split(",")) {
          const m = /^x?(q|l)(.*)$/.exec(q.trim());
          if (m?.[1] === "q") align = (/^[lcr]/.exec(m[2])?.[0] ?? "") as Paragraph["align"];
          if (m?.[1] === "l") indent = Math.max(0, Math.round((parseFloat(m[2]) || 0) / (INDENT * height)));
        }
        [p.indent, p.align] = [indent, align];
      } else if (/[HWQTA]/.test(code)) value();
      else if (!/[OoNn]/.test(code)) put(code ?? "");
    }
  }
  end();
  return { list, font };
}

const safe = (s: string) => s.replace(/[\\{}]/g, "\\$&").replaceAll("\u00a0", "\\~").replace(/\r|\n/g, " ");
/** Paragrafların biçim kodları. `natural`: hizası seçilmemiş paragrafın hizası. */
export function write(list: readonly Paragraph[], height: number, font = "Arial", natural: "l" | "c" | "r" = "l"): string {
  let n = 0;
  const sided = list.some((p) => p.align);
  const coded = list.some((p) => p.indent || p.list || p.align);
  const size = (v: number) => String(Number((v * height).toFixed(6)));
  return list.map((p) => {
    n = p.list ? n + 1 : 0;
    const level = p.indent + (p.list ? 1 : 0);
    // özellik sonraki paragrafa geçer: biri yazılınca hepsi yazılır
    const head = coded ? `\\p${p.list ? `i-${size(INDENT * 0.7)}` : "i0"},l${size(level * INDENT)}${p.list ? `,t${size(level * INDENT)}` : ""}${sided ? `,q${p.align || natural}` : ""};` : "";
    const runs = p.runs.filter((r) => r.text).map((r) => {
      const c = r.color ? ACI.indexOf(r.color) : 0;
      const [red, green, blue] = [1, 3, 5].map((k) => parseInt(r.color.slice(k, k + 2) || "0", 16));
      const codes = [r.b || r.i ? `\\f${font}|b${+r.b}|i${+r.i};` : "", r.u ? "\\L" : "", r.s ? "\\K" : "", c > 0 ? `\\C${c};` : r.color ? `\\c${red | (green << 8) | (blue << 16)};` : ""].join("");
      return codes ? `{${codes}${safe(r.text)}}` : safe(r.text);
    }).join("");
    return `${head}${p.list ? `${n}.\t` : ""}${runs}`;
  }).join("\\P");
}

const hexOf = (c: string) => {
  const m = /^rgba?\((\d+), ?(\d+), ?(\d+)/.exec(c);
  return m ? `#${m.slice(1, 4).map((v) => Number(v).toString(16).padStart(2, "0")).join("")}` : /^#[0-9a-f]{6}$/i.test(c) ? c.toLowerCase() : "";
};
/** Paragrafları düzenleyicinin düğümüne kurar. */
export function show(list: readonly Paragraph[], to: HTMLElement) {
  const blocks = list.map((p) => {
    const el = document.createElement("div");
    if (p.indent) (el.dataset.indent = String(p.indent)), (el.style.marginLeft = `${1.5 * p.indent}em`);
    if (p.list) el.dataset.list = "";
    if (p.align) el.dataset.align = p.align;
    for (const r of p.runs) {
      let node: Node = document.createTextNode(r.text);
      for (const [on, tag] of [[r.b, "b"], [r.i, "i"], [r.u, "u"], [r.s, "s"]] as const) {
        if (!on) continue;
        const w = document.createElement(tag);
        w.append(node);
        node = w;
      }
      if (r.color) {
        const w = document.createElement("span");
        w.style.color = r.color;
        w.append(node);
        node = w;
      }
      el.append(node);
    }
    if (!el.textContent) el.replaceChildren(document.createElement("br"));
    return el;
  });
  to.replaceChildren(...blocks);
}
const BLOCKS = /^(DIV|P|LI|H\d|TR)$/;
/** Düzenleyicinin düğümünden paragraflar; yapıştırılan yazının tanınmayan biçimi bırakılır. */
export function read(from: HTMLElement): Paragraph[] {
  const list: Paragraph[] = [];
  let p: Paragraph | null = null;
  const open = (el?: HTMLElement): Paragraph => {
    list.push((p = { runs: [], indent: Number(el?.dataset.indent ?? 0), list: el?.dataset.list !== undefined || el?.parentNode?.nodeName === "OL", align: (el?.dataset.align ?? "") as Paragraph["align"] }));
    return p;
  };
  const walk = (node: Node, style: Style) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const text = node.textContent!.replace(/[\r\n]+/g, " ").replaceAll("\u200b", "");
      if (!text) return;
      const q = p ?? open();
      const l = q.runs.at(-1);
      if (l && same(l, style)) l.text += text;
      else q.runs.push({ ...style, text });
      return;
    }
    if (!(node instanceof HTMLElement) || /^(STYLE|SCRIPT|META|TITLE)$/.test(node.nodeName)) return;
    if (node.nodeName === "BR") {
      // bloğun sonundaki satır sonu yer tutucudur
      if (!p) open();
      else if (node.nextSibling || !BLOCKS.test(node.parentNode?.nodeName ?? "")) open(node.parentElement === from ? undefined : (node.closest("div") ?? undefined));
      return;
    }
    const block = BLOCKS.test(node.nodeName);
    if (block) open(node);
    const css = node.style;
    const tag = node.nodeName;
    const line = `${css.textDecoration} ${css.textDecorationLine}`;
    const weight = css.fontWeight;
    const next: Style = {
      b: weight ? weight === "bold" || Number(weight) >= 600 : style.b || tag === "B" || tag === "STRONG",
      i: css.fontStyle ? css.fontStyle === "italic" : style.i || tag === "I" || tag === "EM",
      u: style.u || tag === "U" || line.includes("underline"),
      s: style.s || /^(S|STRIKE|DEL)$/.test(tag) || line.includes("line-through"),
      color: hexOf(css.color || node.getAttribute("color") || "") || style.color,
    };
    node.childNodes.forEach((n) => walk(n, next));
    if (block) p = null;
  };
  from.childNodes.forEach((n) => walk(n, PLAIN));
  return list.length ? list : [{ runs: [], indent: 0, list: false, align: "" }];
}
