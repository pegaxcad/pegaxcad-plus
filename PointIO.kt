package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs

/** İçe aktarılan ham satır: grid koordinatları (Y = sağa, X = yukarı). */
class ParsedPoint(val name: String, val code: String, val y: Double, val x: Double, val h: Double)

class ImportResult(val points: List<ParsedPoint>, val skipped: Int, val swapped: Int, val skippedLines: List<Int>)

/** Dışa aktarma satırı (Android bağımsız, test edilebilir). */
class ExportRow(val name: String, val code: String, val y: Double, val x: Double, val h: Double,
                val source: String = "", val time: String = "", val acc: Float = Float.NaN, val note: String = "",
                val solution: String = "", val sigmaV: Float = Float.NaN, val sats: Int = -1,
                val pole: Double = Double.NaN, val epochs: Int = 0)

/**
 * Nokta dosyası okuma/yazma. Android sınıfı kullanmaz; masaüstünde test edilebilir.
 *  Okuma: NCN (.ncn) (boşluk), CSV (; , sekme), TXT. Başlık satırı ve virgüllü ondalık tanınır,
 *         Y/X sırası ters verilmişse (X > 1.000.000) düzeltilir.
 *  Yazma: CSV (; ve virgüllü ondalık, Excel TR uyumlu), NCN, DXF R12.
 */
object PointIO {

    private val QUOTED = Regex("\"([^\"]*)\"|(\\S+)")

    fun parse(textIn: String): ImportResult {
        val text = textIn.removePrefix("\uFEFF")
        val lines = text.lines()
        val sample = lines.filter { it.isNotBlank() }.take(20)
        val half = (sample.size + 1) / 2
        val delim: Char? = when {
            sample.isEmpty() -> null
            sample.count { ';' in it } >= half -> ';'
            sample.count { '\t' in it } >= half -> '\t'
            sample.count { commaDelimited(it) } >= half -> ','
            else -> null   // boşluk
        }
        val out = ArrayList<ParsedPoint>()
        var skipped = 0; var swapped = 0
        val bad = ArrayList<Int>()
        var firstData = true
        lines.forEachIndexed { idx, raw ->
            val line = raw.trim()
            if (line.isEmpty() || line.startsWith("#") || line.startsWith("//")) return@forEachIndexed
            // boşlukla ayrılmışsa (NCN (.ncn)) tırnaklı alanlar tek parça: B30 465157.122 4204520.118 946.62 0 "SINIR TAŞI" "" ""
            val tokens = if (delim == null) QUOTED.findAll(line).map { m -> m.groupValues[1].ifEmpty { m.groupValues[2] } }.toList()
                .filter { it.isNotEmpty() }
                else line.split(delim).map { it.trim().trim('"') }
            val p = parseTokens(tokens, delim)
            if (p == null) {
                if (!firstData || !looksLikeHeader(tokens)) { skipped++; if (bad.size < 20) bad.add(idx + 1) }
                firstData = false
                return@forEachIndexed
            }
            firstData = false
            if (p.second) swapped++
            out.add(p.first)
        }
        return ImportResult(out, skipped, swapped, bad)
    }

    private fun commaDelimited(line: String): Boolean {
        val t = line.split(',').map { it.trim() }
        return t.size >= 3 && t.count { it.toDoubleOrNull() != null } >= 2
    }

    private fun looksLikeHeader(tokens: List<String>) = tokens.none { num(it, ';') != null && abs(num(it, ';')!!) > 1000 }

    private fun num(s: String, delim: Char?): Double? {
        if (s.isEmpty()) return null
        val t = if (delim == ',') s else s.replace(',', '.')
        return t.toDoubleOrNull()
    }

    /** @return (nokta, sıra düzeltildi mi) */
    private fun parseTokens(tokens: List<String>, delim: Char?): Pair<ParsedPoint, Boolean>? {
        if (tokens.size < 3) return null
        val name = tokens[0]
        if (name.isEmpty()) return null
        val rest = tokens.drop(1)
        var i = -1
        for (k in 0 until rest.size - 1) {
            if (num(rest[k], delim) != null && num(rest[k + 1], delim) != null) { i = k; break }
        }
        if (i < 0) return null
        var y = num(rest[i], delim)!!
        var x = num(rest[i + 1], delim)!!
        val h = if (i + 2 < rest.size) num(rest[i + 2], delim) ?: Double.NaN else Double.NaN
        val used = setOf(i, i + 1, if (h.isNaN()) -1 else i + 2)
        val code = rest.withIndex().firstOrNull { (k, v) -> k !in used && v.isNotEmpty() && num(v, delim) == null }?.value ?: ""
        var sw = false
        if (abs(y) > 1_000_000 && abs(x) < 1_000_000) { val t = y; y = x; x = t; sw = true }
        if (abs(y) < 1e-9 && abs(x) < 1e-9) return null
        return ParsedPoint(name, code, y, x, h) to sw
    }

    // ------------------------------------------------------------------ yazma

    private fun tr(v: Double, d: Int) = if (v.isNaN()) "" else String.format(Locale.US, "%.${d}f", v).replace('.', ',')
    private fun clean(s: String, bad: String) = s.map { if (it in bad) ',' else it }.joinToString("")

    fun csv(rows: List<ExportRow>, crsName: String, heightLabel: String = "h"): String {
        val sb = StringBuilder("\uFEFFNokta;Kod;Y;X;$heightLabel;Çözüm;σH (m);σV (m);Uydu;Jalon (m);Epok;Kaynak;Tarih;Açıklama;Sistem\r\n")
        for (r in rows) {
            sb.append(clean(r.name, ";\r\n")).append(';')
                .append(clean(r.code, ";\r\n")).append(';')
                .append(tr(r.y, 3)).append(';').append(tr(r.x, 3)).append(';').append(tr(r.h, 3)).append(';')
                .append(r.solution).append(';')
                .append(if (r.acc.isNaN()) "" else tr(r.acc.toDouble(), 3)).append(';')
                .append(if (r.sigmaV.isNaN()) "" else tr(r.sigmaV.toDouble(), 3)).append(';')
                .append(if (r.sats < 0) "" else r.sats.toString()).append(';')
                .append(tr(r.pole, 3)).append(';')
                .append(if (r.epochs <= 0) "" else r.epochs.toString()).append(';')
                .append(r.source).append(';').append(r.time).append(';')
                .append(clean(r.note, ";\r\n")).append(';').append(crsName).append("\r\n")
        }
        return sb.toString()
    }

    /** NCN koordinat dosyası: Ad Y X Z (boşlukla). */
    /** KML (Google Earth): noktalar seçili TM sisteminden enlem/boylama çevrilir; ad, kod, kot taşınır. */
    fun kml(rows: List<ExportRow>, centralMeridian: Double, title: String): String {
        fun esc(t: String) = t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        val sb = StringBuilder()
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n")
        sb.append("<name>").append(esc(title)).append("</name>\n")
        sb.append("<Style id=\"n\"><IconStyle><color>ff3dbbf5</color><scale>0.8</scale><Icon><href>http://maps.google.com/mapfiles/kml/shapes/placemark_circle.png</href></Icon></IconStyle><LabelStyle><scale>0.8</scale></LabelStyle></Style>\n")
        for (r in rows) {
            val ll = TransverseMercator.inverse(r.y, r.x, centralMeridian)
            sb.append("<Placemark><name>").append(esc(r.name)).append("</name><styleUrl>#n</styleUrl>")
            val desc = listOfNotNull(r.code.takeIf { it.isNotBlank() }?.let { Tr("Kod: {0}", it) },
                if (r.h.isNaN()) null else String.format(Locale.US, Tr("Kot: %.3f m"), r.h),
                String.format(Locale.US, Tr("Y %.3f · X %.3f"), r.y, r.x))
            sb.append("<description>").append(esc(desc.joinToString("\n"))).append("</description>")
            sb.append(String.format(Locale.US, "<Point><coordinates>%.9f,%.9f,%.3f</coordinates></Point></Placemark>\n",
                ll[1], ll[0], if (r.h.isNaN()) 0.0 else r.h))
        }
        sb.append("</Document>\n</kml>\n")
        return sb.toString()
    }

    /** NCN (.ncn): AD Y X KOT 0 "KOD" "" "" (boşlukla ayrılmış, Windows-1254, CRLF). Y/X 3, kot 2 ondalık (örnek dosyadaki gibi). */
    fun ncn(rows: List<ExportRow>): String {
        val sb = StringBuilder()
        for (r in rows) {
            val n = r.name.trim().replace(Regex("\\s+"), "_").ifEmpty { "P" }
            val code = r.code.replace('"', '\'').trim()
            sb.append(String.format(Locale.US, Tr("%s %.3f %.3f %.2f 0 \"%s\" \"\" \"\""), n, r.y, r.x, if (r.h.isNaN()) 0.0 else r.h, code))
              .append("\r\n")
        }
        return sb.toString()
    }

    private fun layerName(code: String): String {
        val c = code.trim().ifEmpty { "NOKTA" }
        return c.map { if (it in "<>/\\\":;?*|=,`' ") '_' else it }.joinToString("")
    }

    /** DXF R12 (AC1009): her kod ayrı katman, POINT + nokta adı + kot yazısı. */
    fun dxf(rows: List<ExportRow>, textHeight: Double = 1.0): String {
        val layers = LinkedHashMap<String, Int>()
        for (r in rows) layers.getOrPut(layerName(r.code)) { (layers.size % 6) + 1 }
        val sb = StringBuilder()
        fun g(code: Int, v: Any) {
            sb.append(code).append("\r\n")
            sb.append(if (v is Double) String.format(Locale.US, "%.4f", v) else v.toString()).append("\r\n")
        }
        g(0, "SECTION"); g(2, "HEADER")
        g(9, "\$ACADVER"); g(1, "AC1009")
        g(9, "\$DWGCODEPAGE"); g(3, "ANSI_1254")
        g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "TABLES")
        g(0, "TABLE"); g(2, "LAYER"); g(70, layers.size + 2)
        fun layer(name: String, color: Int) { g(0, "LAYER"); g(2, name); g(70, 0); g(62, color); g(6, "CONTINUOUS") }
        for ((n, c) in layers) layer(n, c)
        layer("NOKTA_ADI", 7); layer("KOT", 8)
        g(0, "ENDTAB"); g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "ENTITIES")
        for (r in rows) {
            val h = if (r.h.isNaN()) 0.0 else r.h
            g(0, "POINT"); g(8, layerName(r.code)); g(10, r.y); g(20, r.x); g(30, h)
            g(0, "TEXT"); g(8, "NOKTA_ADI"); g(10, r.y + textHeight * 0.4); g(20, r.x + textHeight * 0.4); g(30, 0.0)
            g(40, textHeight); g(1, r.name)
            if (!r.h.isNaN()) {
                g(0, "TEXT"); g(8, "KOT"); g(10, r.y + textHeight * 0.4); g(20, r.x - textHeight * 1.2); g(30, 0.0)
                g(40, textHeight * 0.8); g(1, String.format(Locale.US, "%.2f", r.h))
            }
        }
        g(0, "ENDSEC"); g(0, "EOF")
        return sb.toString()
    }

    /** "Pt9" -> "Pt10", "P009" -> "P010" (adım kadar). Rakamla bitmiyorsa sonuna 1 ekler. */
    fun nextName(name: String, step: Int = 1): String {
        val m = Regex("^(.*?)(\\d+)$").find(name) ?: return name + "1"
        val (prefix, num) = m.destructured
        return prefix + (num.toLong() + step).toString().padStart(num.length, '0')
    }
}
