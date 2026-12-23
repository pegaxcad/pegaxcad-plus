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

export interface Line { text: string; x: number; y: number; em: number; /** ARGB; 0 = yazının rengi */ color: number }

export interface Layout { lines: Line[]; scaleX: number }

export function layout(texts: Texts, i: number, m: Measurer): Layout {
  const [, , h, , widthFactor, , wrapW, spacing, fitW] = texts.geometry.subarray(i * TEXT_GEOMETRY, (i + 1) * TEXT_GEOMETRY);
  const [, , hAlign, vAlign, flags, str, para, paraCount] = texts.attributes.subarray(i * TEXT_ATTRIBUTES, (i + 1) * TEXT_ATTRIBUTES);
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
    return { lines: [{ text: s, x, y, em, color: 0 }], scaleX: sx };
  }

  const rows: { text: string; x: number; align: number; h: number; color: number }[] = [];
  text.split("\n").forEach((p, k) => {
    const [first, left, align, hk, color] =
      k < paraCount ? texts.paragraphs.subarray((para + k) * PARAGRAPH, (para + k + 1) * PARAGRAPH) : [0, 0, -1, 1, 0];
    const avail = wrapW > 0 ? Math.max(wrapW - Math.max(left + first, left), wrapW * 0.2) / (em * hk * sx) : 0;
    wrap(p, avail, m, serif).forEach((line, j) =>
      rows.push({ text: line, x: j === 0 ? left + first : left, align: align >= 0 ? align : hAlign, h: h * hk, color }),
    );
  });
  // satır aralığı: bir sonraki satırın yüksekliğinin 5/3'ü (AutoCAD "en az" kuralı)
  const base = [0];
  for (let k = 1; k < rows.length; k++) base[k] = base[k - 1] - ((rows[k].h * 5) / 3) * spacing;
  const top = -rows[0].h;
  const bottom = base[rows.length - 1];
  const shift = vAlign === 3 ? top : vAlign === 2 ? top - (bottom + top) / 2 : -bottom;
  const box = Math.max(wrapW, 0);
  const lines = rows.map((r, k) => {
    const lineEm = r.h / m.capRatio;
    const w = m.width(r.text, serif) * lineEm * sx;
    const inBox = box > 0 && hAlign === 0;
    let x: number;
    if (r.align === 1) x = inBox ? (box + r.x - w) / 2 : r.x / 2 - w / 2;
    else if (r.align === 2) x = inBox ? box - w : -w;
    else x = r.x + (hAlign === 1 ? -box / 2 : hAlign === 2 ? -box : 0);
    return { text: r.text, x, y: base[k] + shift, em: lineEm, color: r.color };
  });
  return { lines, scaleX: sx };
}

/** Boşluklar korunur (harf aralıklı yazılar bozulmaz); sığmayan tek sözcük tek başına kalır. */
function wrap(para: string, maxW: number, m: Measurer, serif: boolean): string[] {
  if (maxW <= 0 || m.width(para, serif) <= maxW * 1.001) return [para.trimEnd()];
  const out: string[] = [];
  let line = "";
  for (const token of para.match(/\S+\s*|\s+/g) ?? []) {
    if (line && m.width(line + token.trimEnd(), serif) > maxW) {
      out.push(line.trimEnd());
      line = "";
      if (!token.trim()) continue;
    }
    line += token;
  }
  if (line || !out.length) out.push(line.trimEnd());
  return out;
}
