package com.pega.sahacad

import java.io.ByteArrayOutputStream
import java.util.Locale
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.math.abs
import kotlin.math.hypot

/**
 * CAD modelinden KML / KMZ (Google Earth, Google Haritalar, QGIS): koordinatlar seçili TM / UTM sisteminden
 * enlem / boylama çevrilir. Her katman bir klasör; çizgiler LineString, kapalı alanlar ve taramalar yarı saydam
 * Polygon (alan ve çevre açıklamada), noktalar adıyla, yazılar etiket olarak. Bloklar patlatılarak yazılır
 * (iç içe en çok 6 düzey). Android'den bağımsız.
 */
object KmlExport {
    class Stats(var lines: Int = 0, var polys: Int = 0, var points: Int = 0, var labels: Int = 0, var layers: Int = 0)

    /**
     * @param ids yalnız bu nesneler (null: bütün görünen nesneler)
     * @param texts yazılar etiket olarak eklensin mi
     */
    fun build(m: CadModel, centralMeridian: Double, title: String, ids: Collection<Int>? = null, texts: Boolean = true, stats: Stats = Stats()): String {
        val tr = Locale.US
        fun esc(t: String) = t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")
        // KML rengi: aabbggrr
        fun kc(argb: Int, alpha: Int) = String.format(tr, "%02x%02x%02x%02x", alpha, argb and 0xFF, (argb shr 8) and 0xFF, (argb shr 16) and 0xFF)
        fun ll(x: Double, y: Double): String { val g = TransverseMercator.inverse(x, y, centralMeridian); return String.format(tr, "%.8f,%.8f,0", g[1], g[0]) }

        val styles = LinkedHashMap<Int, String>()
        fun style(argb0: Int): String {
            // çok açık (beyaz) renkler uydu görüntüsünde de görünür kalsın; siyah çizgiler sarıya döner (koyu zeminde kaybolmasın)
            var argb = argb0 or 0xFF000000.toInt()
            val r = (argb shr 16) and 0xFF; val g = (argb shr 8) and 0xFF; val b = argb and 0xFF
            if (r + g + b < 60) argb = 0xFFF5B83D.toInt()
            return styles.getOrPut(argb) { "s" + Integer.toHexString(argb and 0xFFFFFF) }
        }

        // nesneleri katmanlara topla (bloklar patlatılır)
        val perLayer = LinkedHashMap<Int, StringBuilder>()
        fun out(layer: Int) = perLayer.getOrPut(layer) { StringBuilder() }
        // çizgiler ve blok içi alanlar katman + renk başına tek yer imine (MultiGeometry) toplanır:
        // yüz binlerce küçük yer imi Google Earth'ü (özellikle telefonda) kilitler
        val merged = LinkedHashMap<Int, LinkedHashMap<String, StringBuilder>>()
        fun geo(layer: Int, st: String) = merged.getOrPut(layer) { LinkedHashMap() }.getOrPut(st) { StringBuilder() }

        fun ring(e: CadEnt): List<DoubleArray> {
            val pts = ArrayList<DoubleArray>()
            m.segments(e) { x0, y0, x1, y1 ->
                if (pts.isEmpty()) pts.add(doubleArrayOf(x0, y0))
                pts.add(doubleArrayOf(x1, y1))
            }
            return pts
        }

        /** Parçaları ardışık zincirlere böler (blok içi kopuk parçalar, yaylar). */
        fun chains(e: CadEnt): List<List<DoubleArray>> {
            val res = ArrayList<ArrayList<DoubleArray>>()
            var cur: ArrayList<DoubleArray>? = null
            m.segments(e) { x0, y0, x1, y1 ->
                val c = cur
                if (c != null && hypot(c.last()[0] - x0, c.last()[1] - y0) < 1e-7) c.add(doubleArrayOf(x1, y1))
                else { val n = arrayListOf(doubleArrayOf(x0, y0), doubleArrayOf(x1, y1)); res.add(n); cur = n }
            }
            return res
        }

        var curLayer = 0
        fun lineString(@Suppress("UNUSED_PARAMETER") sb0: StringBuilder, pts: List<DoubleArray>, st: String, @Suppress("UNUSED_PARAMETER") name: String) {
            if (pts.size < 2) return
            val sb = geo(curLayer, st)
            sb.append("<LineString><tessellate>1</tessellate><coordinates>")
            for (p in pts) sb.append(ll(p[0], p[1])).append(' ')
            sb.append("</coordinates></LineString>\n"); stats.lines++
        }

        fun area(p: List<DoubleArray>): Double { var s = 0.0; for (i in p.indices) { val a = p[i]; val b = p[(i + 1) % p.size]; s += a[0] * b[1] - b[0] * a[1] }; return abs(s) / 2 }
        fun perim(p: List<DoubleArray>): Double { var s = 0.0; for (i in 1 until p.size) s += hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]); return s }

        /** [own]: ayrı yer imi (alan / çevre açıklamalı, çizimdeki parsel vb.); değilse katmanın toplu geometrisine. */
        fun polygon(sb0: StringBuilder, rings: List<List<DoubleArray>>, st: String, name: String, own: Boolean = true) {
            val outer = rings.firstOrNull()?.takeIf { it.size >= 3 } ?: return
            val a = area(outer) - rings.drop(1).sumOf { area(it) }
            val sb = if (own) sb0 else geo(curLayer, st + "p")
            if (own) sb.append("<Placemark><name>").append(esc(name)).append("</name><description>")
                .append(esc(String.format(I18n.loc, Tr("Alan %,.2f m² · çevre %,.2f m"), a, perim(outer + listOf(outer.first())))))
                .append("</description><styleUrl>#").append(st).append("p</styleUrl>")
            sb.append("<Polygon><tessellate>1</tessellate>")
            for ((k, r) in rings.withIndex()) {
                if (r.size < 3) continue
                sb.append(if (k == 0) "<outerBoundaryIs>" else "<innerBoundaryIs>").append("<LinearRing><coordinates>")
                for (p in r) sb.append(ll(p[0], p[1])).append(' ')
                if (hypot(r.first()[0] - r.last()[0], r.first()[1] - r.last()[1]) > 1e-7) sb.append(ll(r.first()[0], r.first()[1]))
                sb.append("</coordinates></LinearRing>").append(if (k == 0) "</outerBoundaryIs>" else "</innerBoundaryIs>")
            }
            sb.append("</Polygon>"); if (own) sb.append("</Placemark>"); sb.append('\n'); stats.polys++
        }

        fun emit(e: CadEnt, depth: Int, layerOverride: Int, colorOverride: Int) {
            val layer = if (layerOverride >= 0) layerOverride else e.layer
            val col0 = m.colorOf(e)
            val col = if ((e.color == 0 || e.color == CadEnt.BYBLOCK) && colorOverride != 0) colorOverride else col0
            val st = style(col)
            val lname = m.layers.getOrNull(layer)?.name ?: "0"
            val sb = out(layer)
            curLayer = layer
            val top = depth == 0
            when (e.type) {
                CadEnt.T_POINT -> {
                    // blok içi noktalar (ölçü tanım noktaları vb.) ve DEFPOINTS yazılmaz
                    if (!top || lname.equals("DEFPOINTS", true)) return
                    val nm = e.name ?: ""
                    sb.append("<Placemark><name>").append(esc(nm)).append("</name>")
                    if (!e.z(0).isNaN() && e.z(0) != 0.0) sb.append("<description>").append(esc(String.format(I18n.loc, Tr("Kot %.3f m%s"), e.z(0), e.code?.let { Tr(" · kod {0}", it) } ?: ""))).append("</description>")
                    sb.append("<styleUrl>#pt</styleUrl><Point><coordinates>").append(ll(e.x(0), e.y(0))).append("</coordinates></Point></Placemark>\n"); stats.points++
                }
                CadEnt.T_TEXT -> if (texts && depth <= 1) {
                    val t = e.text?.trim().orEmpty(); if (t.isEmpty()) return
                    sb.append("<Placemark><name>").append(esc(t.take(120))).append("</name><styleUrl>#lb</styleUrl><Point><coordinates>")
                        .append(ll(e.x(0), e.y(0))).append("</coordinates></Point></Placemark>\n"); stats.labels++
                }
                CadEnt.T_INSERT -> {
                    if (depth >= 6 || e.clip != null) { for (c in chains(e)) lineString(sb, c, st, lname); return }
                    val parts = m.explode(e)
                    if (parts.size == 1 && parts[0] === e) { for (c in chains(e)) lineString(sb, c, st, lname); return }
                    // blok içi "0" katmanı zaten yerleşimin katmanını alır (patlatma kuralı)
                    for (p in parts) emit(p, depth + 1, -1, if (col0 != -1) col0 else 0)
                }
                CadEnt.T_PLINE, CadEnt.T_FACE -> if (e.closed && e.n >= 3) polygon(sb, listOf(ring(e)), st, lname, top) else for (c in chains(e)) lineString(sb, c, st, lname)
                CadEnt.T_CIRCLE -> for (c in chains(e)) lineString(sb, c, st, lname)
                CadEnt.T_RAW -> {
                    val l = e.rawLines
                    if (e.hatch != null && l != null) {
                        // tarama: sınır döngüleri (NaN ile ayrılmış) → dış + iç halkalar
                        val rings = ArrayList<List<DoubleArray>>(); var cur = ArrayList<DoubleArray>()
                        var k = 0
                        while (k + 1 < l.size) { if (l[k].isNaN()) { if (cur.size >= 3) rings.add(cur); cur = ArrayList() } else cur.add(doubleArrayOf(l[k], l[k + 1])); k += 2 }
                        if (cur.size >= 3) rings.add(cur)
                        if (rings.isNotEmpty()) { val sorted = rings.sortedByDescending { area(it) }; polygon(sb, sorted, st, lname, false) }
                    } else for (c in chains(e)) lineString(sb, c, st, lname)
                }
                else -> for (c in chains(e)) lineString(sb, c, st, lname)
            }
        }

        val sel = ids?.toHashSet()
        for (i in m.ents.indices) {
            val e = m.ents[i] ?: continue
            if (sel != null && i !in sel) continue
            if (sel == null && !m.visible(e)) continue
            emit(e, 0, -1, 0)
        }

        val sb = StringBuilder(perLayer.values.sumOf { it.length } + 4096)
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n")
        sb.append("<name>").append(esc(title)).append("</name>\n")
        sb.append("<description>").append(esc(Tr("PegaXCAD · koordinatlar ITRF96 / WGS84 enlem-boylam"))).append("</description>\n")
        for ((col, id) in styles) {
            sb.append("<Style id=\"").append(id).append("\"><LineStyle><color>").append(kc(col, 0xFF)).append("</color><width>2</width></LineStyle></Style>\n")
            sb.append("<Style id=\"").append(id).append("p\"><LineStyle><color>").append(kc(col, 0xFF)).append("</color><width>2</width></LineStyle><PolyStyle><color>")
                .append(kc(col, 0x40)).append("</color></PolyStyle></Style>\n")
        }
        sb.append("<Style id=\"pt\"><IconStyle><color>ff3dbbf5</color><scale>0.7</scale><Icon><href>http://maps.google.com/mapfiles/kml/shapes/placemark_circle.png</href></Icon></IconStyle><LabelStyle><scale>0.8</scale></LabelStyle></Style>\n")
        sb.append("<Style id=\"lb\"><IconStyle><scale>0</scale></IconStyle><LabelStyle><scale>0.7</scale></LabelStyle></Style>\n")
        for (li in (perLayer.keys + merged.keys).distinct()) {
            val body = perLayer[li]; val mg = merged[li]
            if ((body == null || body.isEmpty()) && mg.isNullOrEmpty()) continue
            stats.layers++
            val ln = esc(m.layers.getOrNull(li)?.name ?: "0")
            sb.append("<Folder><name>").append(ln).append("</name>\n")
            mg?.forEach { (st, g) -> sb.append("<Placemark><name>").append(ln).append("</name><styleUrl>#").append(st).append("</styleUrl><MultiGeometry>\n").append(g).append("</MultiGeometry></Placemark>\n") }
            if (body != null) sb.append(body)
            sb.append("</Folder>\n")
        }
        sb.append("</Document>\n</kml>\n")
        return sb.toString()
    }

    /** KMZ: içinde doc.kml olan ZIP. */
    fun kmz(kml: String): ByteArray {
        val bo = ByteArrayOutputStream()
        ZipOutputStream(bo).use { z -> z.putNextEntry(ZipEntry("doc.kml")); z.write(kml.toByteArray(Charsets.UTF_8)); z.closeEntry() }
        return bo.toByteArray()
    }
}
