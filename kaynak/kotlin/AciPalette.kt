package com.pega.sahacad

import kotlin.math.roundToInt

/**
 * AutoCAD renk dizini (ACI 1–255) — AutoCAD'in kendi tablosuyla aynı değerler: 1–9 temel renkler,
 * 10–249 her 10'luk grup 15° ton adımı (çift = doygun, tek = pastel; parlaklık 255/189/129/104/79),
 * 250–255 griler.
 */
object AciPalette {
    private val base = intArrayOf(0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0xFFFFFF, 0x414141, 0x808080)
    private val grays = intArrayOf(0x333333, 0x505050, 0x696969, 0x828282, 0xBEBEBE, 0xFFFFFF)
    private val levels = doubleArrayOf(255.0, 189.0, 129.0, 104.0, 79.0)
    private val table = IntArray(256) { compute(it) }

    private fun compute(i: Int): Int {
        if (i in 1..9) return base[i - 1]
        if (i in 250..255) return grays[i - 250]
        if (i !in 10..249) return 0xFFFFFF
        val hue = (i / 10 - 1) * 15.0
        // tam doygun ton: bileşenler 0, 63, 127, 191, 255 (parça parça doğrusal)
        fun ch(h0: Double): Double {
            val h = ((h0 % 360) + 360) % 360
            return when {
                h < 60 -> 255.0
                h < 120 -> 255.0 * (120 - h) / 60
                h < 240 -> 0.0
                h < 300 -> 255.0 * (h - 240) / 60
                else -> 255.0
            }
        }
        var r = ch(hue); var g = ch(hue - 120); var b = ch(hue + 120)
        val d = i % 10
        if (d % 2 == 1) { r = 170 + r * 85 / 255; g = 170 + g * 85 / 255; b = 170 + b * 85 / 255 }
        val v = levels[d / 2] / 255
        r *= v; g *= v; b *= v
        return (r.roundToInt().coerceIn(0, 255) shl 16) or (g.roundToInt().coerceIn(0, 255) shl 8) or b.roundToInt().coerceIn(0, 255)
    }

    /** RGB (alfasız). */
    fun rgb(i: Int): Int = table[i.coerceIn(0, 255)]
    /** ARGB (opak). */
    fun argb(i: Int): Int = (0xFF shl 24) or table[i.coerceIn(0, 255)]
}
