/**
 * AutoCAD yazı yerleşimi. Şartname: `kaynak/kotlin/TextLayout.kt`.
 *  - Yükseklik BÜYÜK HARF yüksekliğidir; em = yükseklik / büyük harf oranı.
 *  - MTEXT satır aralığı 5/3 × yükseklik × çarpan; kutu genişliğine göre sözcük kaydırma; 9 bağlantı noktası.
 * Sonuç, yazının kendi eksen takımında (x sağa, y yukarı) satır tabanlarının başlangıcıdır.
 */
import { PARAGRAPH, TEXT_ATTRIBUTES, TEXT_GEOMETRY, type Texts } from "./wire";

export interface Measurer {
  /** em = 1 için genişlik */
  width(s: string, serif: boolean): number;
  /** büyük harf yüksekliği / em */
  capRatio: number;
}

export interface Line { text: string; /** yazının kaçıncı karakterinden başlar */ at: number; x: number; y: number; em: number; /** ARGB; 0 = yazının rengi */ color: number }

export interface Layout { lines: Line[]; scaleX: number }

export function layout(texts: Texts, i: number, m: Measurer): Layout {
  const [, , h, , widthFactor, , wrapW, spacing, fitW, gap] = texts.geometry.subarray(i * TEXT_GEOMETRY, (i + 1) * TEXT_GEOMETRY);
  const [, , hAlign, vAlign, flags, str, para, paraCount, , , , , columns] = texts.attributes.subarray(i * TEXT_ATTRIBUTES, (i + 1) * TEXT_ATTRIBUTES);
  const text = texts.string(str);
  const serif = (flags & 2) !== 0;
  let em = h / m.capRatio;
  let sx = widthFactor;

  if (!(flags & 1)) {
    const s = text.replaceAll("\n", " ");
    const w = m.width(s, serif) * em * sx;
    let x = hAlign === 1 || hAlign === 4 ? -w / 2 : hAlign === 2 ? -w : 0;
    if (fitW > 0 && w > 0 && (hAlign === 3 || hAlign === 5)) {
      if (hAlign === 3) em *= fitW / w;
      else sx *= fitW / w;
      x = 0;
    }
    const cap = em * m.capRatio;
    const y = vAlign === 1 ? em * 0.21 : vAlign === 2 ? -cap / 2 : vAlign === 3 ? -cap : 0;
    return { lines: [{ text: s, at: 0, x, y, em, color: 0 }], scaleX: sx };
  }

  // sütunlu yazıda her sütun kendi kutusudur
  const split = columns > 1 && wrapW > 0;
  const box = split ? Math.max((wrapW - gap * (columns - 1)) / columns, wrapW * 0.05) : Math.max(wrapW, 0);
  const hBox = split ? 0 : hAlign;
  const rows: { text: string; at: number; x: number; align: number; h: number; color: number }[] = [];
  let start = 0;
  text.split("\n").forEach((p, k) => {
    const [first, left, align, hk, color] =
      k < paraCount ? texts.paragraphs.subarray((para + k) * PARAGRAPH, (para + k + 1) * PARAGRAPH) : [0, 0, -1, 1, 0];
    const avail = box > 0 ? Math.max(box - Math.max(left + first, left), box * 0.2) / (em * hk * sx) : 0;
    wrap(p, avail, m, serif).forEach((line, j) =>
      rows.push({ text: line.text, at: start + line.at, x: j === 0 ? left + first : left, align: align >= 0 ? align : hAlign, h: h * hk, color }),
    );
    start += p.length + 1;
  });
  // satır aralığı: bir sonraki satırın yüksekliğinin 5/3'ü (AutoCAD "en az" kuralı)
  const base = [0];
  const each = split ? Math.ceil(rows.length / columns) : rows.length;
  for (let k = 1; k < rows.length; k++) base[k] = k % each ? base[k - 1] - ((rows[k].h * 5) / 3) * spacing : 0;
  const top = -rows[0].h;
  const bottom = Math.min(...base);
  const shift = vAlign === 3 ? top : vAlign === 2 ? top - (bottom + top) / 2 : -bottom;
  const lines = rows.map((r, k) => {
    const lineEm = r.h / m.capRatio;
    const w = m.width(r.text, serif) * lineEm * sx;
    const inBox = box > 0 && hBox === 0;
    let x: number;
    if (r.align === 1) x = inBox ? (box + r.x - w) / 2 : r.x / 2 - w / 2;
    else if (r.align === 2) x = inBox ? box - w : -w;
    else x = r.x + (hBox === 1 ? -box / 2 : hBox === 2 ? -box : 0);
    if (split) x += Math.floor(k / each) * (box + gap) - (hAlign === 1 ? wrapW / 2 : hAlign === 2 ? wrapW : 0);
    return { text: r.text, at: r.at, x, y: base[k] + shift, em: lineEm, color: r.color };
  });
  return { lines, scaleX: sx };
}

/** Boşluklar korunur (harf aralıklı yazılar bozulmaz); sığmayan tek sözcük tek başına kalır. */
function wrap(para: string, maxW: number, m: Measurer, serif: boolean): { text: string; at: number }[] {
  if (maxW <= 0 || m.width(para, serif) <= maxW * 1.001) return [{ text: para.trimEnd(), at: 0 }];
  const out: { text: string; at: number }[] = [];
  let line = "";
  let [at, end] = [0, 0];
  for (const token of para.match(/\S+\s*|\s+/g) ?? []) {
    end += token.length;
    if (line && m.width(line + token.trimEnd(), serif) > maxW) {
      out.push({ text: line.trimEnd(), at });
      line = "";
      at = end - token.length;
      if (!token.trim()) {
        at = end;
        continue;
      }
    }
    line += token;
  }
  if (line || !out.length) out.push({ text: line.trimEnd(), at });
  return out;
}
