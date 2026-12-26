package com.pega.sahacad

import kotlin.math.max

/**
 * AutoCAD yazı yerleşimi (Android'den bağımsız; ölçüm [Measurer] ile yapılır).
 *  - Yazı yüksekliği AutoCAD'de BÜYÜK HARF yüksekliğidir; yazı tipinin em boyu = yükseklik / büyük harf oranı.
 *  - TEXT: yatay (sol, orta, sağ, iki nokta arası, ortala, sığdır) ve düşey (taban, alt, orta, üst) hizalama,
 *    genişlik faktörü.
 *  - MTEXT: paragraflar, kutu genişliğine göre sözcük kaydırma, satır aralığı (5/3 × yükseklik × çarpan),
 *    9 bağlantı noktası.
 * Sonuç, yazının kendi eksen takımında (x sağa, y yukarı, dünya birimi) her satırın taban çizgisi başlangıcıdır.
 */
object TextLayout {

    interface Measurer {
        /** em = 1 için yazı genişliği (serif = Times benzeri yazı tipi). */
        fun width(s: String, serif: Boolean = false): Float
        /** büyük harf yüksekliği / em. */
        val capRatio: Float
    }

    class L(
        val lines: Array<String>,
        val dx: FloatArray, val dy: FloatArray,   // satır taban başlangıçları (dünya birimi, yazı eksenlerinde)
        val em: Float,                            // yazı tipi em boyu (dünya birimi)
        val scaleX: Float,                        // yatay ölçek (genişlik faktörü × sığdırma)
        val lineEm: FloatArray? = null,           // MTEXT: satır başına em (paragraf yüksekliği farklıysa)
        val lineColor: IntArray? = null           // MTEXT: satır rengi (0 = yazının rengi)
    ) {
        fun emOf(i: Int) = lineEm?.get(i) ?: em
    }

    fun layout(t: DxfText, m: Measurer): L {
        val h = t.height.toFloat()
        var em = h / m.capRatio
        var sx = t.widthFactor.toFloat()
        if (!t.mtext) {
            val s = t.text.replace('\n', ' ')
            var w = m.width(s, t.serif) * em * sx
            var x0: Float
            if (t.fitWidth > 0 && w > 0 && (t.hAlign == 3 || t.hAlign == 5)) {
                val k = (t.fitWidth / w).toFloat()
                if (t.hAlign == 3) em *= k else sx *= k
                w = t.fitWidth.toFloat()
                x0 = 0f
            } else x0 = when (t.hAlign) { 1, 4 -> -w / 2; 2 -> -w; else -> 0f }
            val cap = em * m.capRatio
            val y0 = when (t.vAlign) { 1 -> em * 0.21f; 2 -> -cap / 2; 3 -> -cap; else -> 0f }
            return L(arrayOf(s), floatArrayOf(x0), floatArrayOf(y0), em, sx)
        }
        // MTEXT: paragraf paragraf, girinti, hiza ve paragraf yüksekliğiyle
        val wrapW = t.wrapWidth.toFloat()
        val lines = ArrayList<String>(); val lx = ArrayList<Float>(); val lal = ArrayList<Int>(); val lh = ArrayList<Float>()
        val lc = ArrayList<Int>()
        for ((pi, para) in t.text.split('\n').withIndex()) {
            val f = (t.paraFirst?.getOrNull(pi) ?: 0.0).toFloat()
            val l = (t.paraLeft?.getOrNull(pi) ?: 0.0).toFloat()
            val al = t.paraAlign?.getOrNull(pi)?.takeIf { it >= 0 } ?: t.hAlign
            val hk = (t.paraHeight?.getOrNull(pi) ?: 1.0).toFloat()
            val pem = em * hk
            val before = lines.size
            val avail = if (wrapW > 0) max(wrapW - max(l + f, l), wrapW * 0.2f) / (pem * sx) else 0f
            wrap(para, avail, m, t.serif, lines)
            val pc = t.paraColor?.getOrNull(pi) ?: 0
            for (k in before until lines.size) { lx.add(if (k == before) l + f else l); lal.add(al); lh.add(h * hk); lc.add(pc) }
        }
        val n = lines.size
        val ls = t.lineSpacing.toFloat()
        // satır aralığı: bir sonraki satırın yüksekliğinin 5/3'ü (AutoCAD "en az" kuralı)
        val base = FloatArray(n)
        base[0] = 0f
        for (i in 1 until n) base[i] = base[i - 1] - lh[i] * 5f / 3f * ls
        val top = -lh[0]                                  // ilk satırın büyük harf üstü = 0 olacak şekilde
        val bottom = base[n - 1]
        val total = -(bottom + top)                       // blok yüksekliği (üstten son tabana)
        val shift = when (t.vAlign) { 3 -> top; 2 -> top + total / 2; else -> -bottom }
        val dx = FloatArray(n); val dy = FloatArray(n); val lem = FloatArray(n)
        val box = if (wrapW > 0) wrapW else 0f
        for (i in 0 until n) {
            lem[i] = lh[i] / m.capRatio
            val w = m.width(lines[i], t.serif) * lem[i] * sx
            dx[i] = when (lal[i]) {
                1 -> if (box > 0 && t.hAlign == 0) (box + lx[i] - w) / 2 else lx[i] / 2 - w / 2
                2 -> if (box > 0 && t.hAlign == 0) box - w else -w
                else -> lx[i] + when (t.hAlign) { 1 -> -box / 2; 2 -> -box; else -> 0f }
            }
            dy[i] = base[i] + shift
        }
        return L(lines.toTypedArray(), dx, dy, em, sx, lem, if (t.paraColor != null) lc.toIntArray() else null)
    }

    /** Sözcük kaydırma: boşluklar korunur (harf aralıklı yazılar bozulmaz); sığmayan tek sözcük tek başına kalır. */
    private fun wrap(para: String, maxW: Float, m: Measurer, serif: Boolean, out: MutableList<String>) {
        if (maxW <= 0f || m.width(para, serif) <= maxW * 1.001f) { out.add(para.trimEnd()); return }
        val tokens = Regex("\\S+\\s*|\\s+").findAll(para).map { it.value }.toList()
        val sb = StringBuilder()
        for (tk in tokens) {
            if (sb.isNotEmpty() && m.width(sb.toString() + tk.trimEnd(), serif) > maxW) {
                out.add(sb.toString().trimEnd()); sb.setLength(0)
                if (tk.isBlank()) continue
            }
            sb.append(tk)
        }
        if (sb.isNotEmpty() || out.isEmpty()) out.add(sb.toString().trimEnd())
    }

    fun maxWidth(l: L, m: Measurer): Float {
        var w = 0f
        for ((i, s) in l.lines.withIndex()) w = max(w, m.width(s) * l.emOf(i) * l.scaleX)
        return w
    }
}
