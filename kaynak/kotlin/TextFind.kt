package com.pega.sahacad

import java.util.Locale

/**
 * Yazı bul / değiştir (Android'den bağımsız): TEXT, MTEXT (biçim kodları atılarak) ve öznitelikler.
 * Büyük / küçük harf duyarsız aramada Türkçe küçültme yapılır ve i / ı ayrımı gözetilmez (IZMIR = İZMİR = izmir); "tam sözcük" seçeneği harf ve rakam
 * sınırlarına bakar.
 */
object TextFind {
    private val tr get() = I18n.loc

    class Opts(val matchCase: Boolean = false, val wholeWord: Boolean = false)

    /** Ekranda görünen düz metin (MTEXT biçim kodları ve satır sonları sadeleştirilmiş). */
    fun plain(s: String, mtext: Boolean): String =
        (if (mtext) CadModel.cleanMtext(s) else s).replace('\n', ' ').replace('\r', ' ').trim()

    /** Duyarsız aramada noktalı / noktasız i ayrımı da yok (çizimlerde İ yerine çoğu zaman I yazılır). */
    private fun fold(s: String, o: Opts) = if (o.matchCase) s else s.lowercase(tr).replace('ı', 'i')

    private fun isWordChar(c: Char) = c.isLetterOrDigit() || c == '_'

    /** [s] içinde [q]'nun eşleşme başlangıçları (çakışmayan). Uzunluk değişirse (nadir harfler) düz arama yapılır. */
    fun indices(s: String, q: String, o: Opts): List<Int> {
        if (q.isEmpty() || s.isEmpty()) return emptyList()
        val a = fold(s, o); val b = fold(q, o)
        val src = if (a.length == s.length) a else s
        val pat = if (a.length == s.length) b else q
        val out = ArrayList<Int>()
        var i = src.indexOf(pat)
        while (i >= 0) {
            val end = i + pat.length
            val ok = !o.wholeWord || ((i == 0 || !isWordChar(src[i - 1])) && (end >= src.length || !isWordChar(src[end])))
            if (ok) { out.add(i); i = src.indexOf(pat, end) } else i = src.indexOf(pat, i + 1)
        }
        return out
    }

    fun matches(s: String, q: String, o: Opts) = indices(s, q, o).isNotEmpty()

    /** Bütün eşleşmeleri [r] ile değiştirir; değişen yoksa aynı metni döndürür. */
    fun replace(s: String, q: String, r: String, o: Opts): String {
        val idx = indices(s, q, o)
        if (idx.isEmpty()) return s
        val sb = StringBuilder(s.length + idx.size * (r.length - q.length).coerceAtLeast(0))
        var last = 0
        for (i in idx) { sb.append(s, last, i).append(r); last = i + q.length }
        sb.append(s, last, s.length)
        return sb.toString()
    }

    fun count(s: String, q: String, o: Opts) = indices(s, q, o).size
}
