package com.pega.sahacad

/** DWG dosya imzası ve sürüm adı (yalnızca tanıma; okuma [DwgReader]'da). */
object DwgFormat {
    /** DWG imzası: "AC1015", "AC1032", eski sürümlerde "AC1.2", "AC2.10", "MC0.0" */
    fun isDwg(b: ByteArray): Boolean {
        if (b.size < 6) return false
        val head = String(b, 0, 6, Charsets.ISO_8859_1)
        return (head.startsWith("AC") && (head[2].isDigit())) || head.startsWith("MC0.0")
    }

    /** İmzadan okunur sürüm adı (bilinmiyorsa imzanın kendisi). */
    fun versionName(b: ByteArray): String {
        val h = String(b, 0, minOf(6, b.size), Charsets.ISO_8859_1)
        return when (h) {
            "AC1006" -> "R10"; "AC1009" -> "R11/R12"; "AC1012" -> "R13"; "AC1014" -> "R14"; "AC1015" -> "2000"
            "AC1018" -> "2004"; "AC1021" -> "2007"; "AC1024" -> "2010"; "AC1027" -> "2013"; "AC1032" -> "2018"
            else -> if (h.startsWith("AC1.") || h.startsWith("AC2.") || h.startsWith("MC0")) "R2.x" else h
        }
    }
}
