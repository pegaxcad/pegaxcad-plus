package com.pega.sahacad

import java.util.Locale

/**
 * Arayüz dili. Kaynak metinler Türkçe yazılır ve anahtar olarak kullanılır; telefon (ya da uygulama) dili
 * Türkçe değilse İngilizce sözlükten (I18nEn) karşılığı verilir. Sözlükte olmayan metin olduğu gibi kalır,
 * bu yüzden katman adı, dosya biçimi kodu gibi veri metinleri bilerek sözlüğe konmaz.
 * Android 13+ kullanıcı uygulama dilini telefon ayarlarından ayrıca seçebilir (locales_config).
 */
object I18n {
    @Volatile var en: Boolean = detect()
    /** Pusula harfleri: Türkçede K/D/G/B, İngilizcede N/E/S/W. */
    fun north() = if (en) "N" else "K"
    fun east() = if (en) "E" else "D"
    fun south() = if (en) "S" else "G"
    fun west() = if (en) "W" else "B"

    private val TR = Locale("tr")

    /** Sayı / tarih biçimi ve büyük-küçük harf dönüşümü için arayüz yerel ayarı (Türkçe: 1.234,56 · İngilizce: 1,234.56). */
    val loc: Locale get() = if (en) Locale.US else TR

    fun detect(): Boolean = !Locale.getDefault().language.equals("tr", true)

    /** Yer tutucular: {0}, {1} … (sözlükteki çeviri sırayı değiştirebilir). */
    fun fill(s: String, a: Array<out Any?>): String {
        if (a.isEmpty()) return s
        val sb = StringBuilder(s.length + 16)
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c == '{') {
                val j = s.indexOf('}', i + 1)
                val k = if (j > i) s.substring(i + 1, j).toIntOrNull() else null
                if (k != null && k in a.indices) { sb.append(a[k].toString()); i = j + 1; continue }
            }
            sb.append(c); i++
        }
        return sb.toString()
    }
}

/** XML ekranlardaki (layout) yazı, ipucu ve erişilebilirlik metinlerini etkin dile çevirir. */
fun translateTree(v: android.view.View) {
    if (!I18n.en) return
    v.contentDescription?.let { v.contentDescription = Tr(it.toString()) }
    if (v is android.widget.TextView) {
        if (v.text.isNotEmpty()) v.text = Tr(v.text.toString())
        v.hint?.let { v.hint = Tr(it.toString()) }
    }
    if (v is android.view.ViewGroup) for (i in 0 until v.childCount) translateTree(v.getChildAt(i))
}

/** Arayüz metni (Türkçe kaynak → etkin dil). */
fun Tr(s: String): String = if (I18n.en) I18nEn.get(s) ?: s else s

/** Değişkenli arayüz metni: Tr("{0} nokta silindi", n). */
fun Tr(s: String, vararg a: Any?): String = I18n.fill(if (I18n.en) I18nEn.get(s) ?: s else s, a)
