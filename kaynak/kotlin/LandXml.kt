package com.pega.sahacad

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * LandXML 1.2 (Civil 3D, 12d, Trimble… ortak biçimi) — Android'den bağımsız.
 * Okuma: Surfaces › Surface › Definition (Pnts/Faces) ve CgPoints. Yazma: TIN yüzeyi.
 * LandXML'de nokta sırası "kuzey doğu kot"tur (N E Z = X Y Z, Türkiye düzeninde X yukarı, Y sağa).
 */
object LandXml {
    class Data(val surfaces: List<Surf>, val points: List<ParsedPoint>, val warnings: List<String>)

    fun isLandXml(head: String) = head.contains("<LandXML", ignoreCase = true)

    fun read(text: String): Data {
        val surfs = ArrayList<Surf>(); val pts = ArrayList<ParsedPoint>(); val warn = ArrayList<String>()
        var pos = 0
        while (true) {
            val s = text.indexOf("<Surface", pos); if (s < 0) break
            // <Surfaces> etiketini atla
            if (text.startsWith("<Surfaces", s)) { pos = s + 9; continue }
            val headEnd = text.indexOf('>', s); if (headEnd < 0) break
            val name = attr(text.substring(s, headEnd), "name") ?: Tr("Yüzey {0}", (surfs.size + 1))
            val e = text.indexOf("</Surface>", headEnd).let { if (it < 0) text.length else it }
            val body = text.substring(headEnd + 1, e)
            parseSurface(name, body, warn)?.let { surfs.add(it) }
            pos = e + 10
        }
        // CgPoints
        var p = 0
        while (true) {
            val s = text.indexOf("<CgPoint", p); if (s < 0) break
            if (text.startsWith("<CgPoints", s)) { p = s + 9; continue }
            val he = text.indexOf('>', s); if (he < 0) break
            val head = text.substring(s, he)
            if (head.endsWith("/")) { p = he + 1; continue }
            val ee = text.indexOf("</CgPoint>", he); if (ee < 0) break
            val v = text.substring(he + 1, ee).trim().split(Regex("\\s+")).mapNotNull { it.toDoubleOrNull() }
            if (v.size >= 2) pts.add(ParsedPoint(attr(head, "name") ?: "P${pts.size + 1}", attr(head, "code") ?: attr(head, "desc") ?: "", v[1], v[0], v.getOrElse(2) { Double.NaN }))
            p = ee + 10
        }
        return Data(surfs, pts, warn)
    }

    private fun parseSurface(name: String, body: String, warn: MutableList<String>): Surf? {
        val ids = HashMap<String, Int>()
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>()
        var p = 0
        while (true) {
            val s = body.indexOf("<P", p); if (s < 0) break
            val c = body.getOrNull(s + 2)
            if (c != ' ' && c != '>' && c != '\t' && c != '\n') { p = s + 2; continue }     // <Pnts> değil
            val he = body.indexOf('>', s); if (he < 0) break
            val ee = body.indexOf("</P>", he); if (ee < 0) break
            val id = attr(body.substring(s, he), "id") ?: (xs.size + 1).toString()
            val v = body.substring(he + 1, ee).trim().split(Regex("\\s+")).mapNotNull { it.toDoubleOrNull() }
            if (v.size >= 3) { ids[id] = xs.size; ys.add(v[0]); xs.add(v[1]); zs.add(v[2]) }
            p = ee + 4
        }
        val tri = ArrayList<Int>(); var bad = 0
        p = 0
        while (true) {
            val s = body.indexOf("<F", p); if (s < 0) break
            val c = body.getOrNull(s + 2)
            if (c != ' ' && c != '>' && c != '\t' && c != '\n') { p = s + 2; continue }   // <Faces> değil
            val he = body.indexOf('>', s); if (he < 0) break
            val ee = body.indexOf("</F>", he); if (ee < 0) break
            val head = body.substring(s, he)
            if (attr(head, "i") == "1") { p = ee + 4; continue }        // görünmez üçgen
            val v = body.substring(he + 1, ee).trim().split(Regex("\\s+"))
            if (v.size >= 3) {
                val a = ids[v[0]]; val b = ids[v[1]]; val d = ids[v[2]]
                if (a != null && b != null && d != null) { tri.add(a); tri.add(b); tri.add(d) } else bad++
            }
            p = ee + 4
        }
        if (bad > 0) warn += Tr("{0}: {1} üçgenin noktası bulunamadı", name, bad)
        if (tri.isEmpty()) { if (xs.isNotEmpty()) warn += Tr("{0}: üçgen yok ({1} nokta)", name, xs.size); return null }
        return Surf(name, xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), tri.toIntArray(), IntArray(tri.size / 3), listOf("ARAZİ"))
    }

    private fun attr(head: String, n: String): String? {
        val m = Regex("\\b$n\\s*=\\s*\"([^\"]*)\"").find(head) ?: return null
        return m.groupValues[1].replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
    }

    private fun esc(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

    fun write(surfs: List<Surf>, appVersion: String): String {
        val sb = StringBuilder()
        val now = Date()
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
        sb.append("<LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\" version=\"1.2\" date=\"")
            .append(SimpleDateFormat("yyyy-MM-dd", Locale.US).format(now)).append("\" time=\"").append(SimpleDateFormat("HH:mm:ss", Locale.US).format(now)).append("\">\n")
        sb.append("  <Units><Metric areaUnit=\"squareMeter\" linearUnit=\"meter\" volumeUnit=\"cubicMeter\" temperatureUnit=\"celsius\" pressureUnit=\"milliBars\" angularUnit=\"decimal degrees\" directionUnit=\"decimal degrees\"/></Units>\n")
        sb.append("  <Application name=\"PegaXCAD\" manufacturer=\"PEGAX G.E\" version=\"").append(esc(appVersion)).append("\"/>\n")
        sb.append("  <Surfaces>\n")
        for (s in surfs) {
            val z = s.zRange()
            sb.append("    <Surface name=\"").append(esc(s.name)).append("\">\n")
            sb.append(String.format(Locale.US, "      <Definition surfType=\"TIN\" area2DSurf=\"%.3f\" elevMax=\"%.3f\" elevMin=\"%.3f\">\n", s.planArea(), z[1], z[0]))
            sb.append("        <Pnts>\n")
            for (i in 0 until s.vertexCount) sb.append(String.format(Locale.US, "          <P id=\"%d\">%.4f %.4f %.4f</P>\n", i + 1, s.y[i], s.x[i], s.z[i]))
            sb.append("        </Pnts>\n        <Faces>\n")
            // LandXML üçgenleri saat yönünde (Civil 3D düzeni)
            for (t in 0 until s.triangleCount) {
                val a = s.tri[3 * t]; var b = s.tri[3 * t + 1]; var c = s.tri[3 * t + 2]
                if (s.area2(t) > 0) { val tmp = b; b = c; c = tmp }
                sb.append("          <F>").append(a + 1).append(' ').append(b + 1).append(' ').append(c + 1).append("</F>\n")
            }
            sb.append("        </Faces>\n      </Definition>\n    </Surface>\n")
        }
        sb.append("  </Surfaces>\n</LandXML>\n")
        return sb.toString()
    }
}
