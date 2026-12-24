package com.pega.sahacad

import java.io.BufferedWriter
import java.io.File

/**
 * Yüzey hakemi: `ReferansKt --yuzey <çıktı> <dosya>…`. Çizimlerdeki üçgen modeller ve noktalardan kurulan yüzeyler üzerinde
 * bütün TIN işlemlerini çalıştırır. Rust (`pegax-diff --yuzey`) aynı satırları aynı sırayla üretir; sıra ve rastgele
 * sayılar (java.util.Random) iki tarafta aynıdır. Gezinme sırası anlam taşımayan listeler sıralanarak yazılır.
 */
internal fun yuzey(a: List<String>) = File(a[0]).bufferedWriter(bufferSize = 1 shl 20).use { w ->
    val y = Yuzey(w)
    for (p in a.drop(1)) {
        val f = File(p)
        val d = DxfParser.parse(f.readBytes())
        d.tin?.let { y.model(f.name, it) }
        val pt = (0 until d.points.size / 2).filter { !d.pointZ[it].isNaN() }
            .map { doubleArrayOf(d.points[2 * it], d.points[2 * it + 1], d.pointZ[it].toDouble()) }
        if (pt.size >= 100) y.kur("nokta " + f.name, pt, y.rastgeleKirik(pt.size, 40), null, 60.0)
    }
    y.sentetik()
}

private class Yuzey(val w: BufferedWriter) {
    val rnd = java.util.Random(7)
    fun yaz(ad: String, v: Iterable<Any>) { w.write(ad); for (x in v) { w.write("|"); w.write(x.toString()) }; w.write("\n") }
    fun yaz(ad: String, vararg v: Any) = yaz(ad, v.asIterable())

    fun rastgeleKirik(n: Int, k: Int) = IntArray(2 * k) { rnd.nextInt(n) }

    fun model(ad: String, t: TinModel) {
        yaz("model", ad, t.vertexCount, t.triangleCount, t.minX, t.minY, t.minZ, t.maxX, t.maxY, t.maxZ, t.planArea())
        yaz("kenar", t.edges().asIterable())
        for (k in 0 until t.triangleCount) { val e = t.slopeAt(k); yaz("egim", e[0], e[1]) }
        val gx = t.maxX - t.minX; val gy = t.maxY - t.minY
        fun rx() = t.minX - gx * .05 + rnd.nextDouble() * gx * 1.1
        fun ry() = t.minY - gy * .05 + rnd.nextDouble() * gy * 1.1
        for (i in 0 until 3000) { val x = rx(); val y = ry(); yaz("kot", t.triangleAt(x, y), t.zAt(x, y)) }
        for (v in 0 until minOf(t.vertexCount, 500)) yaz("kose", t.zAt(t.vx[v] + t.originX, t.vy[v] + t.originY))
        for (i in 0 until 4) {
            val hat = DoubleArray(8); for (k in 0 until 4) { hat[2 * k] = rx(); hat[2 * k + 1] = ry() }
            val p = TinAnalysis.profile(t, hat, if (i % 2 == 0 && maxOf(gx, gy) < 20_000) 0.0 else maxOf(gx, gy) / 700)
            yaz("kesit", p.d.asIterable()); yaz("kesit z", p.z.asIterable()); yaz("kesit k", p.breaks.asIterable())
            for (s in listOf(-1.0, 0.0, p.length * .37, p.length, p.length + 1)) yaz("kesit kot", p.zAtD(s))
            val e = TinAnalysis.crossSection(t, hat, p.length * rnd.nextDouble(), 25.0)
            yaz("enkesit", e.d.asIterable()); yaz("enkesit z", e.z.asIterable())
            val parca = DoubleArray(80) { if (it % 2 == 0) rx() else ry() }
            for (o in TinAnalysis.drape(t, parca, 3.0, 4000)) yaz("oturt", o.asIterable())
            val c = DoubleArray(12) { if (it % 2 == 0) rx() else ry() }     // kendini kesebilir
            hacim(TinAnalysis.volume(t, { _, _ -> (t.minZ + t.maxZ) / 2 }, c, 5000))
        }
        val z0 = t.minZ + (t.maxZ - t.minZ) * .3
        hacim(TinAnalysis.volume(t, { x, y -> if (x < t.minX + gx * .1) Double.NaN else z0 + (y - t.minY) * .02 }, null, 40_000))
        val aralik = TinAnalysis.suggestInterval(t.maxZ - t.minZ)
        yaz("aralik", aralik)
        for ((ar, sinir) in listOf(aralik to 600_000, aralik / 3 to 600_000, 1.0 to 500)) {
            val c = TinAnalysis.contours(t, ar, maxSegments = sinir)
            for (i in c.lines.indices.sortedBy { c.levels[it] }) yaz("egri", listOf<Any>(c.levels[i], c.major[i]) + c.lines[i].toList())
        }
        yaz("egim alani", TinAnalysis.slopeAreas(t).asIterable())
        val f = TinAnalysis.flow(t, maxArrows = 300)
        for (i in f.x.indices) yaz("akis", f.x[i], f.y[i], f.z[i], f.ux[i], f.uy[i], f.slope[i])
        for (c in f.sinks.toList().chunked(3).sortedWith(compareBy({ it[0] }, { it[1] }, { it[2] }))) yaz("cukur", c)
        val ilk = t.triLayer[0]
        val alt = TinAnalysis.subset(t, setOf(ilk))
        yaz("katman", ilk, alt?.vertexCount ?: 0, alt?.triangleCount ?: 0, alt?.planArea() ?: 0.0)
        yuzeyIslem(Surf.fromTin(t, "a", null, emptyList()))
    }

    fun hacim(v: TinAnalysis.Volume) = yaz("hacim", v.cut, v.fill, v.cutArea, v.fillArea, v.area, v.cell)

    fun yuzey(ad: String, s: Surf?) {
        if (s == null) return yaz(ad, "yok")
        yaz(ad, s.vertexCount, s.triangleCount, s.planArea())
        // düzeltme işlemleri çok sayıda tam yüzey üretir: onlarda dizilerin yerine sağlama toplamı yazılır
        if (ad != "yuzey") {
            var h = 17L
            for (v in s.tri) h = h * 31 + v; for (v in s.lay) h = h * 31 + v
            for (d in listOf(s.x, s.y, s.z)) for (v in d) h = h * 31 + v.toRawBits()
            return yaz("ozet", h)
        }
        yaz("ucgen", s.tri.asIterable()); yaz("ucgen k", s.lay.asIterable()); yaz("z", s.z.asIterable())
    }

    fun yuzeyIslem(s: Surf) {
        yuzey("yuzey", s)
        if (s.triangleCount == 0) return
        for ((l, m) in listOf(6.0 to 3.0, 2.0 to 20.0)) for (i in SurfaceOps.inspect(s, l, m)) yaz("kalite", listOf<Any>(i.kind) + i.tris.sorted() + i.verts.sorted())
        val b = s.bbox(); val kose = hypotKutu(b)
        yuzey("buda", SurfaceOps.trimBoundary(s, kose / 20))
        yuzey("sil", SurfaceOps.deleteTris(s, (0 until s.triangleCount step 3).toSet()))
        for (i in 0 until 25) {
            val x = b[0] + rnd.nextDouble() * (b[2] - b[0]); val y = b[1] + rnd.nextDouble() * (b[3] - b[1])
            yaz("bul", SurfaceOps.triAt(s, x, y), SurfaceOps.nearestEdge(s, x, y, kose / 30), SurfaceOps.nearestVertex(s, x, y, kose / 30))
            val e = rnd.nextInt(s.triangleCount * 3); val v = rnd.nextInt(s.vertexCount)
            yuzey("cevir", SurfaceOps.flipEdge(s, e)); yuzey("cikar", SurfaceOps.removeVertex(s, v))
        }
        val t = s.toTin()
        yaz("tin", t?.vertexCount ?: 0, t?.triangleCount ?: 0, t?.planArea() ?: 0.0)
        val o = Surf("b", s.x, s.y, s.z, s.tri, s.lay, s.layers.map { "$it 2" })
        yuzey("birles", SurfaceOps.merge("c", listOf(s, o, s)))
    }

    fun hypotKutu(b: DoubleArray) = Math.hypot(b[2] - b[0], b[3] - b[1])

    fun kur(ad: String, p: List<DoubleArray>, kirik: IntArray, sinir: DoubleArray?, enUzun: Double, islem: Boolean = true) {
        val r = SurfaceOps.build(ad, DoubleArray(p.size) { p[it][0] }, DoubleArray(p.size) { p[it][1] }, DoubleArray(p.size) { p[it][2] }, kirik, sinir, enUzun)
        yaz("kur", ad, r.used, r.duplicates, r.failedBreaklines, r.removedOutside)
        if (islem && r.surf != null) yuzeyIslem(r.surf!!) else yuzey("yuzey", r.surf)
    }

    fun sentetik() {
        val ox = 434_000.0; val oy = 4_188_000.0
        fun nokta(n: Int, boy: Double) = List(n) { doubleArrayOf(ox + rnd.nextDouble() * boy, oy + rnd.nextDouble() * boy, rnd.nextDouble() * 9) }
        for (n in 0..60) kur("az $n", nokta(n, 100.0), IntArray(0), null, 0.0, false)
        for (n in listOf(300, 5000)) kur("rastgele $n", nokta(n, 500.0), IntArray(0), null, 0.0, n < 1000)
        for (i in 0 until 30) kur("kirik $i", nokta(200, 100.0), rastgeleKirik(210, 1 + 2 * i), null, if (i % 3 == 0) 15.0 else 0.0, false)
        // düzgün ızgara: her dört nokta aynı çember üzerinde, satırlar tam doğrusal
        val izgara = List(900) { doubleArrayOf(ox + it % 30 * 10.0, oy + it / 30 * 10.0, (it * 37 % 11).toDouble()) }
        kur("izgara", izgara, intArrayOf(0, 899, 29, 870, 5, 305, 40, 51), null, 0.0)
        kur("izgara karisik", izgara.shuffled(rnd), rastgeleKirik(900, 25), null, 0.0, false)
        kur("sinir", izgara, IntArray(0), doubleArrayOf(ox + 21, oy + 13, ox + 255, oy + 40, ox + 180, oy + 140, ox + 240, oy + 260, ox + 33, oy + 201), 0.0)
        kur("tekrar", nokta(150, 0.3) + nokta(150, 0.3), rastgeleKirik(300, 10), null, 0.0, false)
        kur("dogru", List(40) { doubleArrayOf(ox + it, oy + 2.0 * it, 1.0) }, intArrayOf(0, 39), null, 0.0, false)
        kur("dogru + 1", List(41) { if (it == 40) doubleArrayOf(ox, oy + 50, 3.0) else doubleArrayOf(ox + it, oy + 2.0 * it, 1.0) }, intArrayOf(0, 39), null, 0.0)
        kur("sonsuz", nokta(20, 10.0) + listOf(doubleArrayOf(Double.NaN, 0.0, 1.0), doubleArrayOf(ox, oy, Double.POSITIVE_INFINITY)), intArrayOf(20, 3, 1, 2, 99, 4, 5, 5), null, 0.0, false)
        // sıklaştırılmış çokgen sınırı + içeride noktalar
        val daire = List(240) { val t = it * Math.PI / 120; doubleArrayOf(ox + 50 * Math.cos(t), oy + 50 * Math.sin(t), 2.0) }
        kur("daire", daire + nokta(60, 30.0), IntArray(480) { (it + 1) / 2 % 240 }, null, 0.0)
    }
}
