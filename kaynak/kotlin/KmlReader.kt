package com.pega.sahacad

import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import java.util.Locale
import java.util.zip.ZipInputStream
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.abs
import kotlin.math.max

/**
 * KML / KMZ (Google Earth) okuyucu: enlem/boylam (WGS84) → seçili TM sistemine dönüştürülür ve uygulamanın
 * çizim motorunun anladığı DXF metnine çevrilir. Android'den bağımsız (standart DOM ayrıştırıcı).
 *
 * Desteklenen: Placemark › Point, LineString, LinearRing, Polygon (dış + iç sınırlar), MultiGeometry;
 * Folder/Document ağacı → katman; Style, StyleMap, satır içi stil (çizgi rengi, alan rengi ve dolgusu).
 * Nokta adı ekranda etiket olarak; çizgi/alan adı "KML · Adlar" katmanında.
 */
class KmlReader(private val bytes: ByteArray, private val centralMeridian: Double) {

    var placemarkCount = 0; private set

    private class Sty(var line: Int = 0xFFFFFF, var poly: Int = 0xFFFFFF, var fill: Boolean = true, var polyAlpha: Int = 255)

    private val styles = HashMap<String, Sty>()
    private val styleMaps = HashMap<String, String>()
    private val sb = StringBuilder(1 shl 14)
    private val layers = LinkedHashSet<String>()
    private var minE = Double.MAX_VALUE; private var maxE = -Double.MAX_VALUE
    private var minN = Double.MAX_VALUE; private var maxN = -Double.MAX_VALUE
    private val labels = ArrayList<Triple<Double, Double, String>>()

    private fun g(c: Int, v: Any) { sb.append(c).append('\n').append(if (v is Double) java.lang.Double.toString(v) else v.toString()).append('\n') }

    fun toDxf(): String {
        val xml = kmlBytes()
        val f = DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = false; isValidating = false
            runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }   // XXE koruması
            runCatching { isExpandEntityReferences = false }
        }
        val doc = f.newDocumentBuilder().parse(ByteArrayInputStream(xml))
        val root = doc.documentElement
        // stiller
        for (el in all(root, "Style")) el.getAttribute("id").takeIf { it.isNotEmpty() }?.let { styles[it] = readStyle(el) }
        for (el in all(root, "StyleMap")) {
            val id = el.getAttribute("id").takeIf { it.isNotEmpty() } ?: continue
            for (p in all(el, "Pair")) if (text(child(p, "key")) == "normal") text(child(p, "styleUrl"))?.let { styleMaps[id] = it.removePrefix("#") }
        }
        val ents = StringBuilder()
        val save = sb.toString(); sb.setLength(0)
        walk(root, "")
        ents.append(sb); sb.setLength(0); sb.append(save)
        if (placemarkCount == 0) throw IllegalStateException(Tr("KML dosyasında çizilecek nesne bulunamadı"))
        // ad etiketleri (çizgi / alan): çizim boyutuna göre yükseklik
        val ext = max(maxE - minE, maxN - minN)
        val lh = (if (ext.isFinite() && ext > 0) ext / 600.0 else 1.0).coerceIn(0.3, 20.0)
        val lab = StringBuilder()
        for ((e, n, t) in labels) {
            lab.append("0\nTEXT\n8\n").append(L_NAMES).append("\n10\n").append(e).append("\n20\n").append(n)
               .append("\n40\n").append(lh).append("\n72\n1\n73\n2\n11\n").append(e).append("\n21\n").append(n).append("\n1\n").append(t).append('\n')
        }
        // çıktı
        val out = StringBuilder(ents.length + lab.length + 4096)
        fun o(c: Int, v: Any) { out.append(c).append('\n').append(v).append('\n') }
        o(0, "SECTION"); o(2, "TABLES"); o(0, "TABLE"); o(2, "LAYER")
        for (l in layers) { o(0, "LAYER"); o(2, l); o(70, 0); o(62, 7) }
        o(0, "LAYER"); o(2, L_NAMES); o(70, 0); o(62, 7)
        o(0, "ENDTAB"); o(0, "ENDSEC")
        o(0, "SECTION"); o(2, "ENTITIES")
        out.append(ents).append(lab)
        o(0, "ENDSEC"); o(0, "EOF")
        return out.toString()
    }

    /** KMZ ise içindeki KML (doc.kml öncelikli), değilse dosyanın kendisi. */
    private fun kmlBytes(): ByteArray {
        if (bytes.size < 4 || bytes[0] != 'P'.code.toByte() || bytes[1] != 'K'.code.toByte()) return bytes
        var first: ByteArray? = null
        ZipInputStream(ByteArrayInputStream(bytes)).use { z ->
            while (true) {
                val e = z.nextEntry ?: break
                val nm = e.name.lowercase(Locale.ROOT)
                if (!e.isDirectory && nm.endsWith(".kml")) {
                    val data = z.readBytes()
                    if (nm.substringAfterLast('/') == "doc.kml") return data
                    if (first == null) first = data
                }
            }
        }
        return first ?: throw IllegalStateException(Tr("KMZ içinde KML bulunamadı"))
    }

    // ---------------------------------------------------------------- ağaç
    private fun walk(el: Element, path: String) {
        var kids = el.firstChild
        while (kids != null) {
            if (kids is Element) {
                when (local(kids)) {
                    "Folder", "Document" -> {
                        val nm = text(child(kids, "name"))?.trim().orEmpty()
                        walk(kids, if (nm.isEmpty()) path else if (path.isEmpty()) nm else "$path / $nm")
                    }
                    "Placemark" -> placemark(kids, path)
                }
            }
            kids = kids.nextSibling
        }
    }

    private fun layerName(path: String) = path.ifEmpty { "KML" }.replace('\n', ' ').take(120)

    private fun placemark(pm: Element, path: String) {
        val name = text(child(pm, "name"))?.trim().orEmpty()
        val st = child(pm, "Style")?.let { readStyle(it) } ?: resolve(text(child(pm, "styleUrl")))
        val layer = layerName(path); layers.add(layer)
        val before = sb.length
        geometry(pm, layer, name, st)
        if (sb.length > before) placemarkCount++
    }

    private fun geometry(parent: Element, layer: String, name: String, st: Sty) {
        var k = parent.firstChild
        while (k != null) {
            if (k is Element) when (local(k)) {
                "Point" -> coords(k).firstOrNull()?.let { p ->
                    g(0, "POINT"); g(8, layer); g(420, st.line); g(10, p[0]); g(20, p[1]); if (p[2] != 0.0) g(30, p[2])
                    if (name.isNotEmpty()) g(1, name)
                }
                "LineString", "LinearRing" -> {
                    val c = coords(k)
                    if (c.size >= 2) { poly(layer, c, local(k) == "LinearRing", st.line); if (name.isNotEmpty()) labels.add(Triple(c[c.size / 2][0], c[c.size / 2][1], name)) }
                }
                "Polygon" -> {
                    val outer = child(k, "outerBoundaryIs")?.let { b -> child(b, "LinearRing")?.let { coords(it) } }.orEmpty()
                    if (outer.size >= 3) {
                        poly(layer, outer, true, st.line)
                        val inners = all(k, "innerBoundaryIs").mapNotNull { b -> child(b, "LinearRing")?.let { coords(it) } }.filter { it.size >= 3 }
                        for (r in inners) poly(layer, r, true, st.line)
                        // dolgu dış sınırdan (iç boşlukların sınır çizgileri çizilir)
                        if (st.fill && st.polyAlpha > 8) {
                            g(0, "HATCH"); g(8, layer); g(420, st.poly); g(70, 1); g(91, 1)
                            g(92, 2); g(72, 0); g(73, 1); g(93, outer.size); for (p in outer) { g(10, p[0]); g(20, p[1]) }
                        }
                        if (name.isNotEmpty()) centroid(outer)?.let { labels.add(Triple(it[0], it[1], name)) }
                    }
                }
                "MultiGeometry" -> geometry(k, layer, name, st)
            }
            k = k.nextSibling
        }
    }

    private fun poly(layer: String, c: List<DoubleArray>, closed: Boolean, color: Int) {
        g(0, "LWPOLYLINE"); g(8, layer); g(420, color); g(70, if (closed) 1 else 0)
        for (p in c) { g(10, p[0]); g(20, p[1]) }
    }

    private fun centroid(c: List<DoubleArray>): DoubleArray? {
        var a = 0.0; var x = 0.0; var y = 0.0
        val n = c.size
        for (i in 0 until n) {
            val p = c[i]; val q = c[(i + 1) % n]
            val cr = p[0] * q[1] - q[0] * p[1]
            a += cr; x += (p[0] + q[0]) * cr; y += (p[1] + q[1]) * cr
        }
        if (abs(a) < 1e-12) return null
        return doubleArrayOf(x / (3 * a), y / (3 * a))
    }

    /** "boylam,enlem[,yükseklik]" listesi → [doğu, kuzey, kot] (seçili TM sisteminde). */
    private fun coords(el: Element): List<DoubleArray> {
        val t = text(child(el, "coordinates")) ?: return emptyList()
        val out = ArrayList<DoubleArray>()
        for (tok in t.trim().split(Regex("\\s+"))) {
            val p = tok.split(',')
            if (p.size < 2) continue
            val lon = p[0].toDoubleOrNull() ?: continue; val lat = p[1].toDoubleOrNull() ?: continue
            if (abs(lat) > 90 || abs(lon) > 180) continue
            val z = p.getOrNull(2)?.toDoubleOrNull() ?: 0.0
            val en = TransverseMercator.forward(lat, lon, centralMeridian)
            minE = minOf(minE, en[0]); maxE = maxOf(maxE, en[0]); minN = minOf(minN, en[1]); maxN = maxOf(maxN, en[1])
            out.add(doubleArrayOf(en[0], en[1], z))
        }
        return out
    }

    // ---------------------------------------------------------------- stil
    private fun readStyle(el: Element): Sty {
        val s = Sty()
        child(el, "LineStyle")?.let { ls -> text(child(ls, "color"))?.let { s.line = kmlColor(it) } }
        child(el, "PolyStyle")?.let { ps ->
            text(child(ps, "color"))?.let { s.poly = kmlColor(it); s.polyAlpha = kmlAlpha(it) }
            text(child(ps, "fill"))?.trim()?.let { s.fill = it != "0" }
        }
        child(el, "IconStyle")?.let { ic -> text(child(ic, "color"))?.let { if (child(el, "LineStyle") == null) s.line = kmlColor(it) } }
        return s
    }

    private fun resolve(url: String?): Sty {
        val id = url?.trim()?.removePrefix("#") ?: return Sty()
        styles[id]?.let { return it }
        styleMaps[id]?.let { styles[it]?.let { s -> return s } }
        return Sty()
    }

    /** KML rengi aabbggrr → 0xRRGGBB. */
    private fun kmlColor(s: String): Int {
        val h = s.trim().removePrefix("#")
        if (h.length < 8) return 0xFFFFFF
        val v = h.toLongOrNull(16) ?: return 0xFFFFFF
        val r = (v and 0xFF).toInt(); val gg = (v shr 8 and 0xFF).toInt(); val b = (v shr 16 and 0xFF).toInt()
        return (r shl 16) or (gg shl 8) or b
    }

    private fun kmlAlpha(s: String): Int = s.trim().removePrefix("#").takeIf { it.length >= 8 }?.substring(0, 2)?.toIntOrNull(16) ?: 255

    // ---------------------------------------------------------------- DOM yardımcıları (önekleri yok sayar: kml:Placemark)
    private fun local(n: Node) = n.nodeName.substringAfter(':')
    private fun child(el: Element, name: String): Element? {
        var k = el.firstChild
        while (k != null) { if (k is Element && local(k) == name) return k; k = k.nextSibling }
        return null
    }
    private fun all(el: Element, name: String): List<Element> {
        val out = ArrayList<Element>()
        fun rec(e: Element) { var k = e.firstChild; while (k != null) { if (k is Element) { if (local(k) == name) out.add(k); rec(k) }; k = k.nextSibling } }
        rec(el); return out
    }
    private fun text(el: Element?): String? = el?.textContent

    companion object {
        const val L_NAMES = "KML · Adlar"

        /** Dosya KML / KMZ mi (içeriğe göre). */
        fun isKml(b: ByteArray): Boolean {
            if (b.size >= 4 && b[0] == 'P'.code.toByte() && b[1] == 'K'.code.toByte()) {
                return runCatching {
                    ZipInputStream(ByteArrayInputStream(b)).use { z ->
                        while (true) { val e = z.nextEntry ?: break; if (e.name.lowercase(Locale.ROOT).endsWith(".kml")) return true }
                        false
                    }
                }.getOrDefault(false)
            }
            val head = String(b, 0, minOf(b.size, 2048), Charsets.UTF_8)
            return head.contains("<kml", ignoreCase = true)
        }
    }
}
