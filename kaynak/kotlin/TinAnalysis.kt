package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Arazi modeli üzerinde mühendislik hesapları (Android'den bağımsız):
 * kesit / boy kesit, enkesit, hacim (kazı-dolgu), eşyükselti, eğim sınıfları, su akışı ve çukurlar,
 * ölçülen noktaların modelle karşılaştırması, çizimin araziye oturtulması.
 * Bütün koordinatlar dünya (proje) koordinatıdır.
 */
object TinAnalysis {

    // ---------------------------------------------------------------- yüzey seçimi
    /** Yalnızca seçilen katmanlardaki üçgenlerden yeni model (ör. "mevcut zemin", "proje"); boşsa null. */
    fun subset(t: TinModel, layers: Set<Int>): TinModel? {
        val b = TinModel.Builder()
        for (k in 0 until t.triangleCount) {
            if (t.triLayer[k] !in layers) continue
            val a = t.tri[3 * k]; val c = t.tri[3 * k + 1]; val d = t.tri[3 * k + 2]
            b.add(t.vx[a] + t.originX, t.vy[a] + t.originY, t.vz[a], t.vx[c] + t.originX, t.vy[c] + t.originY, t.vz[c],
                t.vx[d] + t.originX, t.vy[d] + t.originY, t.vz[d], t.triLayer[k])
        }
        return b.build()
    }

    // ---------------------------------------------------------------- kesit
    /**
     * Profil: hat boyunca örnekler. [d] hattın başından yatay uzaklık, [z] model kotu (model dışında NaN).
     * [breaks] hat köşelerinin uzaklıkları.
     */
    class Profile(val d: DoubleArray, val x: DoubleArray, val y: DoubleArray, val z: DoubleArray, val breaks: DoubleArray) {
        val length get() = if (d.isEmpty()) 0.0 else d.last()
        val zMin get() = z.filter { !it.isNaN() }.minOrNull() ?: Double.NaN
        val zMax get() = z.filter { !it.isNaN() }.maxOrNull() ?: Double.NaN
        /** Uzaklıktaki kot (doğrusal; model dışında NaN). */
        fun zAtD(s: Double): Double {
            if (d.isEmpty() || s < d[0] || s > d.last()) return Double.NaN
            var lo = 0; var hi = d.size - 1
            while (hi - lo > 1) { val m = (lo + hi) / 2; if (d[m] <= s) lo = m else hi = m }
            val span = d[hi] - d[lo]
            return if (span <= 0) z[lo] else z[lo] + (z[hi] - z[lo]) * (s - d[lo]) / span
        }
    }

    /** Hattın toplam uzunluğu. */
    fun pathLength(path: DoubleArray): Double {
        var s = 0.0
        for (i in 1 until path.size / 2) s += hypot(path[2 * i] - path[2 * i - 2], path[2 * i + 1] - path[2 * i - 1])
        return s
    }

    /** Hat üzerinde s uzaklığındaki nokta ve doğrultu (birim vektör): [x, y, ux, uy]. */
    fun pointAt(path: DoubleArray, s: Double): DoubleArray {
        var acc = 0.0
        val n = path.size / 2
        for (i in 1 until n) {
            val dx = path[2 * i] - path[2 * i - 2]; val dy = path[2 * i + 1] - path[2 * i - 1]
            val l = hypot(dx, dy)
            if (l <= 0) continue
            if (acc + l >= s || i == n - 1) {
                val f = ((s - acc) / l).coerceIn(0.0, 1.0)
                return doubleArrayOf(path[2 * i - 2] + dx * f, path[2 * i - 1] + dy * f, dx / l, dy / l)
            }
            acc += l
        }
        return doubleArrayOf(path[0], path[1], 1.0, 0.0)
    }

    /** Profil; adım verilmezse hat uzunluğuna göre (en çok ~4000 örnek, en az 2 cm aralık). */
    fun profile(t: TinModel, path: DoubleArray, step: Double = 0.0): Profile {
        val len = pathLength(path)
        val st = if (step > 0) step else (len / 4000).coerceIn(0.02, 5.0)
        val ds = ArrayList<Double>(); val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>()
        val br = ArrayList<Double>()
        var acc = 0.0
        val n = path.size / 2
        br.add(0.0)
        for (i in 1 until n) {
            val x0 = path[2 * i - 2]; val y0 = path[2 * i - 1]; val x1 = path[2 * i]; val y1 = path[2 * i + 1]
            val l = hypot(x1 - x0, y1 - y0)
            val m = max(1, ceil(l / st).toInt())
            for (k in (if (i == 1) 0 else 1)..m) {
                val f = k.toDouble() / m
                val x = x0 + (x1 - x0) * f; val y = y0 + (y1 - y0) * f
                ds.add(acc + l * f); xs.add(x); ys.add(y); zs.add(t.zAt(x, y))
            }
            acc += l
            br.add(acc)
        }
        return Profile(ds.toDoubleArray(), xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), br.toDoubleArray())
    }

    /** Enkesit: hat üzerinde s noktasında, hatta dik, sola ve sağa [half] metre. Sol = −, sağ = +. */
    fun crossSection(t: TinModel, path: DoubleArray, s: Double, half: Double): Profile {
        val p = pointAt(path, s)
        val nx = p[3]; val ny = -p[2]                   // sağ taraf (ilerleme yönüne göre)
        val seg = doubleArrayOf(p[0] - nx * half, p[1] - ny * half, p[0] + nx * half, p[1] + ny * half)
        val pr = profile(t, seg, (half / 400).coerceIn(0.01, 1.0))
        val d = DoubleArray(pr.d.size) { pr.d[it] - half }
        return Profile(d, pr.x, pr.y, pr.z, doubleArrayOf(-half, 0.0, half))
    }

    /** Kilometre yazımı: 1234.5 → "1+234.50". */
    fun km(s: Double): String {
        val k = floor(s / 1000).toInt(); val r = s - k * 1000.0
        return String.format(java.util.Locale.US, "%d+%06.2f", k, r)
    }

    // ---------------------------------------------------------------- hacim
    class Volume(val cut: Double, val fill: Double, val cutArea: Double, val fillArea: Double, val area: Double, val cell: Double) {
        val net get() = cut - fill
    }

    /**
     * Kazı-dolgu hacmi: zemin [ground] ile proje ([design], dünya x,y → kot; NaN ise o hücre sayılmaz) arasında.
     * Zemin projenin üstündeyse kazı, altındaysa dolgu. [polygon] verilirse yalnızca içi (x,y çiftleri).
     * Hesap düzenli ızgarayla (hücre merkezi); hücre boyu alana göre (en çok ~[maxCells] hücre).
     */
    fun volume(ground: TinModel, design: (Double, Double) -> Double, polygon: DoubleArray?, maxCells: Int = 800_000,
               progress: ((Float) -> Unit)? = null): Volume {
        val bx0: Double; val bx1: Double; val by0: Double; val by1: Double
        if (polygon != null && polygon.size >= 6) {
            var a = Double.MAX_VALUE; var b = -Double.MAX_VALUE; var c = Double.MAX_VALUE; var d = -Double.MAX_VALUE
            for (i in 0 until polygon.size / 2) { a = min(a, polygon[2 * i]); b = max(b, polygon[2 * i]); c = min(c, polygon[2 * i + 1]); d = max(d, polygon[2 * i + 1]) }
            bx0 = max(a, ground.minX); bx1 = min(b, ground.maxX); by0 = max(c, ground.minY); by1 = min(d, ground.maxY)
        } else { bx0 = ground.minX; bx1 = ground.maxX; by0 = ground.minY; by1 = ground.maxY }
        if (bx1 <= bx0 || by1 <= by0) return Volume(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        val c0 = max(sqrt((bx1 - bx0) * (by1 - by0) / maxCells), 0.02)
        // hücreler alanı tam böler (kenarda model dışına taşan şerit kalmaz)
        val nx = max(1, ceil((bx1 - bx0) / c0).toInt()); val ny = max(1, ceil((by1 - by0) / c0).toInt())
        val cwx = (bx1 - bx0) / nx; val cwy = (by1 - by0) / ny
        val cell = sqrt(cwx * cwy)
        val ca = cwx * cwy
        var cut = 0.0; var fill = 0.0; var cutA = 0.0; var fillA = 0.0; var area = 0.0
        val xs = DoubleArray(64)
        for (j in 0 until ny) {
            val y = by0 + (j + 0.5) * cwy
            // poligon: bu satırın kesişimleri (çift-tek kuralı)
            var nInt = 0
            if (polygon != null) {
                val n = polygon.size / 2
                for (i in 0 until n) {
                    val ax = polygon[2 * i]; val ay = polygon[2 * i + 1]
                    val bx = polygon[2 * ((i + 1) % n)]; val by = polygon[2 * ((i + 1) % n) + 1]
                    if ((ay > y) != (by > y) && nInt < xs.size) xs[nInt++] = ax + (y - ay) / (by - ay) * (bx - ax)
                }
                java.util.Arrays.sort(xs, 0, nInt)
            }
            for (i in 0 until nx) {
                val x = bx0 + (i + 0.5) * cwx
                if (polygon != null) {
                    var inside = false; var q = 0
                    while (q < nInt && xs[q] < x) { inside = !inside; q++ }
                    if (!inside) continue
                }
                val g = ground.zAt(x, y); if (g.isNaN()) continue
                val p = design(x, y); if (p.isNaN()) continue
                area += ca
                val dz = g - p
                if (dz > 0) { cut += dz * ca; cutA += ca } else if (dz < 0) { fill += -dz * ca; fillA += ca }
            }
            if (progress != null && j % 32 == 0) progress(j.toFloat() / ny)
        }
        return Volume(cut, fill, cutA, fillA, area, cell)
    }

    // ---------------------------------------------------------------- eşyükselti
    /** Eşyükselti çizgileri: [lines] her biri x,y dizisi; [levels] kotu; [major] ana eğri mi. */
    class Contours(val lines: List<DoubleArray>, val levels: DoubleArray, val major: BooleanArray, val interval: Double)

    /** Önerilen aralık: kot farkına göre ~10–25 eğri (0.1, 0.25, 0.5, 1, 2, 5, 10…). */
    fun suggestInterval(zr: Double): Double {
        val c = doubleArrayOf(0.1, 0.25, 0.5, 1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0)
        return c.firstOrNull { zr / it <= 25 } ?: 100.0
    }

    /**
     * Üçgenlerde düz kesişim (her üçgen bir düzlem) → parçalar; parçalar uç noktalarından zincirlenir.
     * [tris] görünen üçgenler (köşe indisleri); her 5. eğri ana eğridir (aralığın 5 katı).
     */
    fun contours(t: TinModel, interval: Double, tris: IntArray = t.tri, maxSegments: Int = 600_000): Contours {
        if (interval <= 0) return Contours(emptyList(), DoubleArray(0), BooleanArray(0), interval)
        // seviye başına parçalar
        val segX = ArrayList<Double>(); val segL = ArrayList<Int>()
        val nt = tris.size / 3
        for (k in 0 until nt) {
            val i0 = tris[3 * k]; val i1 = tris[3 * k + 1]; val i2 = tris[3 * k + 2]
            val z0 = t.vz[i0]; val z1 = t.vz[i1]; val z2 = t.vz[i2]
            val lo = min(z0, min(z1, z2)); val hi = max(z0, max(z1, z2))
            var lv = ceil(lo / interval).toLong()
            while (lv * interval <= hi) {
                // köşe "seviyede ya da üstünde" sayılır; seviyedeki köşeden geçen eğri tek parça olarak devam eder
                val L = lv * interval
                val p = DoubleArray(4); var c = 0
                fun edge(a: Int, b: Int, za: Double, zb: Double) {
                    if ((za >= L) != (zb >= L) && c < 4) {
                        val f = (L - za) / (zb - za)
                        p[c++] = t.vx[a] + (t.vx[b] - t.vx[a]) * f; p[c++] = t.vy[a] + (t.vy[b] - t.vy[a]) * f
                    }
                }
                edge(i0, i1, z0, z1); edge(i1, i2, z1, z2); edge(i2, i0, z2, z0)
                if (c == 4 && (abs(p[0] - p[2]) > 1e-9 || abs(p[1] - p[3]) > 1e-9)) { for (v in p) segX.add(v); segL.add(lv.toInt()) }
                lv++
                if (segL.size > maxSegments) break
            }
            if (segL.size > maxSegments) break
        }
        // zincirleme: aynı seviyedeki parçalar uç noktalarından (mm)
        val byLevel = HashMap<Int, ArrayList<Int>>()
        for (s in segL.indices) byLevel.getOrPut(segL[s]) { ArrayList() }.add(s)
        val lines = ArrayList<DoubleArray>(); val levels = ArrayList<Double>(); val major = ArrayList<Boolean>()
        fun key(x: Double, y: Double) = (Math.round(x * 1000) shl 32) xor (Math.round(y * 1000) and 0xffffffffL)
        for ((lv, segs) in byLevel) {
            val ends = HashMap<Long, MutableList<Int>>()        // uç noktası → parça uçları (2*s + 0/1)
            for (s in segs) {
                ends.getOrPut(key(segX[4 * s], segX[4 * s + 1])) { ArrayList(2) }.add(2 * s)
                ends.getOrPut(key(segX[4 * s + 2], segX[4 * s + 3])) { ArrayList(2) }.add(2 * s + 1)
            }
            val used = HashSet<Int>()
            fun other(endId: Int): Int? {
                val s = endId / 2; val o = endId % 2
                val x = segX[4 * s + 2 * (1 - o)]; val y = segX[4 * s + 2 * (1 - o) + 1]
                return ends[key(x, y)]?.firstOrNull { it / 2 != s && it / 2 !in used }
            }
            for (s0 in segs) {
                if (s0 in used) continue
                used.add(s0)
                val pts = ArrayDeque<Double>()
                pts.addLast(segX[4 * s0]); pts.addLast(segX[4 * s0 + 1]); pts.addLast(segX[4 * s0 + 2]); pts.addLast(segX[4 * s0 + 3])
                // ileri (uç 1'den)
                var cur = 2 * s0
                while (true) {
                    val nx = other(cur) ?: break
                    val s = nx / 2; used.add(s)
                    val o = nx % 2           // birleşen uç; diğer ucu ekle
                    pts.addLast(segX[4 * s + 2 * (1 - o)]); pts.addLast(segX[4 * s + 2 * (1 - o) + 1])
                    cur = 2 * s + o
                }
                // geri (uç 0'dan)
                cur = 2 * s0 + 1
                while (true) {
                    val nx = other(cur) ?: break
                    val s = nx / 2; used.add(s)
                    val o = nx % 2
                    pts.addFirst(segX[4 * s + 2 * (1 - o) + 1]); pts.addFirst(segX[4 * s + 2 * (1 - o)])
                    cur = 2 * s + o
                }
                val arr = DoubleArray(pts.size)
                for ((q, v) in pts.withIndex()) arr[q] = v + if (q % 2 == 0) t.originX else t.originY
                lines.add(arr); levels.add(lv * interval); major.add(lv % 5 == 0)
            }
        }
        return Contours(lines, levels.toDoubleArray(), major.toBooleanArray(), interval)
    }

    // ---------------------------------------------------------------- eğim
    /** Eğim sınıfı sınırları (%): 0–5 düz, 5–15 hafif, 15–30 dik, 30+ çok dik. */
    val SLOPE_CLASSES = doubleArrayOf(5.0, 15.0, 30.0)

    fun slopeClass(pct: Double): Int = when {
        pct.isNaN() -> 0
        pct < SLOPE_CLASSES[0] -> 0
        pct < SLOPE_CLASSES[1] -> 1
        pct < SLOPE_CLASSES[2] -> 2
        else -> 3
    }

    /** Eğim sınıflarına göre plan alanları (m²). */
    fun slopeAreas(t: TinModel, tris: IntArray = t.tri): DoubleArray {
        val out = DoubleArray(4)
        val tSet = triIndices(t, tris)
        for (k in tSet) {
            val a = t.tri[3 * k]; val b = t.tri[3 * k + 1]; val c = t.tri[3 * k + 2]
            val ar = abs((t.vx[b] - t.vx[a]) * (t.vy[c] - t.vy[a]) - (t.vx[c] - t.vx[a]) * (t.vy[b] - t.vy[a])) / 2
            out[slopeClass(t.slopeAt(k)[0])] += ar
        }
        return out
    }

    /** Köşe indisli üçgen listesinden üçgen numaraları (aynı dizi ise hepsi). */
    fun triIndices(t: TinModel, tris: IntArray): IntArray {
        if (tris === t.tri) return IntArray(t.triangleCount) { it }
        val m = HashMap<Long, Int>(t.triangleCount * 2)
        for (k in 0 until t.triangleCount) m[tkey(t.tri[3 * k], t.tri[3 * k + 1], t.tri[3 * k + 2])] = k
        return IntArray(tris.size / 3) { m[tkey(tris[3 * it], tris[3 * it + 1], tris[3 * it + 2])] ?: 0 }
    }

    private fun tkey(a: Int, b: Int, c: Int): Long = (a.toLong() shl 42) xor (b.toLong() shl 21) xor c.toLong()

    // ---------------------------------------------------------------- su akışı
    /** Akış okları: başlangıç (x,y,z) ve yön (birim, plan); [sinks] çukur noktaları (x,y,z). */
    class Flow(val x: DoubleArray, val y: DoubleArray, val z: DoubleArray, val ux: DoubleArray, val uy: DoubleArray,
               val slope: DoubleArray, val sinks: DoubleArray)

    /**
     * Her üçgende suyun aktığı yön (yüzeyin en dik iniş yönü). Ok sayısı ızgarayla inceltilir (~[maxArrows]).
     * Çukur: komşularının hepsinden alçak, sınırda olmayan köşe (su birikir).
     */
    fun flow(t: TinModel, tris: IntArray = t.tri, maxArrows: Int = 1500): Flow {
        val ids = triIndices(t, tris)
        val ext = max(t.maxX - t.minX, t.maxY - t.minY)
        val cell = max(ext / sqrt(maxArrows.toDouble()), 0.5)
        val taken = HashSet<Long>()
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>()
        val ux = ArrayList<Double>(); val uy = ArrayList<Double>(); val sl = ArrayList<Double>()
        for (k in ids) {
            val a = t.tri[3 * k]; val b = t.tri[3 * k + 1]; val c = t.tri[3 * k + 2]
            val cx = (t.vx[a] + t.vx[b] + t.vx[c]) / 3; val cy = (t.vy[a] + t.vy[b] + t.vy[c]) / 3
            val g = gradient(t, k) ?: continue
            val s = hypot(g[0], g[1]) * 100
            if (s < 0.3) continue
            val key = (floor(cx / cell).toLong() shl 32) xor (floor(cy / cell).toLong() and 0xffffffffL)
            if (!taken.add(key)) continue
            xs.add(cx + t.originX); ys.add(cy + t.originY); zs.add((t.vz[a] + t.vz[b] + t.vz[c]) / 3)
            val l = hypot(g[0], g[1]); ux.add(-g[0] / l); uy.add(-g[1] / l); sl.add(s)
        }
        // çukurlar
        val nb = HashMap<Int, HashSet<Int>>()
        val edgeUse = HashMap<Long, Int>()
        for (k in ids) for (e in 0 until 3) {
            val p = t.tri[3 * k + e]; val q = t.tri[3 * k + (e + 1) % 3]
            nb.getOrPut(p) { HashSet() }.add(q); nb.getOrPut(q) { HashSet() }.add(p)
            val key = if (p < q) (p.toLong() shl 32) or q.toLong() else (q.toLong() shl 32) or p.toLong()
            edgeUse[key] = (edgeUse[key] ?: 0) + 1
        }
        val boundary = HashSet<Int>()
        for ((k, n) in edgeUse) if (n == 1) { boundary.add((k shr 32).toInt()); boundary.add((k and 0xffffffffL).toInt()) }
        val sinks = ArrayList<Double>()
        for ((v, ns) in nb) {
            if (v in boundary || ns.size < 3) continue
            if (ns.all { t.vz[it] > t.vz[v] + 1e-6 }) { sinks.add(t.vx[v] + t.originX); sinks.add(t.vy[v] + t.originY); sinks.add(t.vz[v]) }
        }
        return Flow(xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), ux.toDoubleArray(), uy.toDoubleArray(),
            sl.toDoubleArray(), sinks.toDoubleArray())
    }

    /** Üçgen düzleminin eğimi (dz/dx, dz/dy); dikey üçgende null. */
    fun gradient(t: TinModel, k: Int): DoubleArray? {
        val a = t.tri[3 * k]; val b = t.tri[3 * k + 1]; val c = t.tri[3 * k + 2]
        val ux = t.vx[b] - t.vx[a]; val uy = t.vy[b] - t.vy[a]; val uz = t.vz[b] - t.vz[a]
        val wx = t.vx[c] - t.vx[a]; val wy = t.vy[c] - t.vy[a]; val wz = t.vz[c] - t.vz[a]
        val nx = uy * wz - uz * wy; val ny = uz * wx - ux * wz; val nz = ux * wy - uy * wx
        if (abs(nz) < 1e-12) return null
        return doubleArrayOf(-nx / nz, -ny / nz)
    }

    /** Yön açısı (grad, kuzeyden saat yönünde). */
    fun azimuthGrad(ux: Double, uy: Double): Double { var a = Math.toDegrees(atan2(ux, uy)) * 400 / 360; if (a < 0) a += 400.0; return a }

    // ---------------------------------------------------------------- ölçüm – model karşılaştırması
    class Check(val name: String, val x: Double, val y: Double, val h: Double, val model: Double) {
        val dz get() = h - model          // + : nokta modelin üstünde (kazı gerekir)
    }

    fun compare(t: TinModel, pts: List<Triple<String, DoubleArray, Double>>): List<Check> =
        pts.mapNotNull { (n, xy, h) -> if (h.isNaN()) null else t.zAt(xy[0], xy[1]).takeIf { !it.isNaN() }?.let { Check(n, xy[0], xy[1], h, it) } }

    // ---------------------------------------------------------------- çizimi araziye oturtma
    /**
     * Çizim parçalarını (x1,y1,x2,y2 dünya) yüzeye oturtur: her parça [step] aralıkla örneklenir, kotu modelden.
     * Sonuç parçalı çizgiler (x,y,z üçlüleri); model dışındaki kısımlar atlanır. En çok [maxVerts] köşe.
     */
    fun drape(t: TinModel, segs: DoubleArray, step: Double, maxVerts: Int = 300_000): List<DoubleArray> {
        val out = ArrayList<DoubleArray>(); var total = 0
        val cur = ArrayList<Double>()
        fun flush() { if (cur.size >= 6) { out.add(cur.toDoubleArray()); total += cur.size / 3 }; cur.clear() }
        var i = 0
        while (i + 3 < segs.size && total < maxVerts) {
            val x0 = segs[i]; val y0 = segs[i + 1]; val x1 = segs[i + 2]; val y1 = segs[i + 3]; i += 4
            if (max(x0, x1) < t.minX || min(x0, x1) > t.maxX || max(y0, y1) < t.minY || min(y0, y1) > t.maxY) continue
            val m = max(1, ceil(hypot(x1 - x0, y1 - y0) / step).toInt()).coerceAtMost(2000)
            for (k in 0..m) {
                val f = k.toDouble() / m
                val x = x0 + (x1 - x0) * f; val y = y0 + (y1 - y0) * f
                val z = t.zAt(x, y)
                if (z.isNaN()) { flush(); continue }
                cur.add(x); cur.add(y); cur.add(z)
            }
            flush()
        }
        return out
    }
}
