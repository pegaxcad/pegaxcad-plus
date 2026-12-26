package com.pega.sahacad

import java.io.File

/**
 * LandXML hakemi: `ReferansKt --landxml <çıktı> <dosya>…`. LandXML dosyasını okur; yüzeyli çizimin üçgenlerini `<ad>.xml` olarak
 * yazar. Rust (`pegax-diff --landxml`) aynı dosyaları okur, aynı yüzeyi yazar. Alanlar sekmeyle ayrılır.
 */
internal fun landxml(a: List<String>) {
    I18n.en = false
    val cikti = File(a[0])
    fun yazi(s: String) = s.replace('\t', ' ').replace('\n', ' ').replace('\r', ' ')
    cikti.bufferedWriter(bufferSize = 1 shl 20).use { w ->
        fun yaz(vararg v: Any) { w.write(v.joinToString("\t")); w.write("\n") }
        for (p in a.drop(1)) {
            val f = File(p); val b = f.readBytes()
            if (!LandXml.isLandXml(String(b, 0, minOf(4096, b.size)))) {
                val t = DxfParser.parse(b).tin ?: continue
                val ad = f.name + ".xml"
                yaz("yaz", p, ad)
                File(cikti.parentFile, ad).writeText(LandXml.write(listOf(Surf.fromTin(t, "Yüzey \"1\" <a&b>", null, emptyList())), "1"))
                continue
            }
            val d = LandXml.read(String(b, Charsets.UTF_8))
            yaz("dosya", p, d.surfaces.size, d.points.size)
            for (s in d.surfaces) {
                yaz("yuzey", yazi(s.name), s.vertexCount, s.triangleCount)
                for (i in 0 until s.vertexCount) yaz("kose", s.x[i], s.y[i], s.z[i])
                for (t in 0 until s.triangleCount) yaz("ucgen", s.tri[3 * t], s.tri[3 * t + 1], s.tri[3 * t + 2])
            }
            for (n in d.points) yaz("nokta", yazi(n.name), yazi(n.code), n.y, n.x, n.h)
            for (u in d.warnings) yaz("uyari", yazi(u))
        }
    }
}
