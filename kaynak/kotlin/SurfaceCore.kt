package com.pega.sahacad

import java.io.File
import java.util.Locale
import kotlin.math.abs
import kotlin.math.acos
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Yüzey (üçgen model, TIN) çekirdeği — Android'den bağımsız:
 *  - Delaunay üçgenleme (tarama-kabuk / sweep-hull, O(n log n)) ve kırıklık hatları (kısıtlı kenarlar, Sloan)
 *  - yüzey modeli ([Surf]): köşeler, üçgenler, üçgen katmanları
 *  - kalite denetimi: uzun kenarlı dış üçgenler, ince (şerit) üçgenler, sivri noktalar, aşırı dik üçgenler
 *  - düzeltme: üçgen silme, kenar çevirme, nokta çıkarma (çevresi yeniden üçgenlenir), kot düzeltme,
 *    dış sınırı uzun kenarlardan budama, sınır çokgeniyle kırpma
 *  - saklama (.pxs metin) ve DXF 3DFACE çıktısı
 * Koordinatlar dünya (proje) koordinatıdır: x = sağa (Y), y = yukarı (X).
 */
class Surf(
    var name: String,
    val x: DoubleArray, val y: DoubleArray, val z: DoubleArray,
    val tri: IntArray,
    /** Üçgen başına katman indisi ([layers] içinde). */
    val lay: IntArray,
    val layers: List<String>
) {
    val vertexCount get() = x.size
    val triangleCount get() = tri.size / 3

    // bütün üçgenler saat yönünün tersine (NCZ/DXF/LandXML'den karışık gelebilir; düzeltme işlemleri buna dayanır)
    init { for (t in 0 until tri.size / 3) if (area2(t) < 0) { val k = tri[3 * t + 1]; tri[3 * t + 1] = tri[3 * t + 2]; tri[3 * t + 2] = k } }

    fun copy(name: String = this.name, z: DoubleArray = this.z.copyOf()) = Surf(name, x.copyOf(), y.copyOf(), z, tri.copyOf(), lay.copyOf(), layers.toList())

    /** Analiz için TinModel (zAt, hacim, kontur…). Katman indisleri korunur. */
    fun toTin(): TinModel? {
        val b = TinModel.Builder()
        for (t in 0 until triangleCount) {
            val a = tri[3 * t]; val c = tri[3 * t + 1]; val d = tri[3 * t + 2]
            b.add(x[a], y[a], z[a], x[c], y[c], z[c], x[d], y[d], z[d], lay[t])
        }
        return runCatching { b.build() }.getOrNull()
    }

    fun bbox(): DoubleArray {
        var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (i in x.indices) { x0 = min(x0, x[i]); x1 = max(x1, x[i]); y0 = min(y0, y[i]); y1 = max(y1, y[i]) }
        return doubleArrayOf(x0, y0, x1, y1)
    }

    fun zRange(): DoubleArray { var a = Double.MAX_VALUE; var b = -Double.MAX_VALUE; for (v in z) { a = min(a, v); b = max(b, v) }; return doubleArrayOf(a, b) }

    fun planArea(): Double { var s = 0.0; for (t in 0 until triangleCount) s += abs(area2(t)) / 2; return s }

    fun area2(t: Int): Double {
        val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
        return (x[b] - x[a]) * (y[c] - y[a]) - (x[c] - x[a]) * (y[b] - y[a])
    }

    /** Yalnızca seçilen üçgenlerle yeni yüzey (kullanılmayan köşeler atılır). */
    fun keep(mask: BooleanArray, name: String = this.name): Surf {
        val map = IntArray(vertexCount) { -1 }; var nv = 0
        val nt = mask.count { it }
        val tri2 = IntArray(nt * 3); val lay2 = IntArray(nt); var k = 0
        for (t in 0 until triangleCount) {
            if (!mask[t]) continue
            for (j in 0..2) { val v = tri[3 * t + j]; if (map[v] < 0) map[v] = nv++; tri2[3 * k + j] = map[v] }
            lay2[k++] = lay[t]
        }
        val x2 = DoubleArray(nv); val y2 = DoubleArray(nv); val z2 = DoubleArray(nv)
        for (v in 0 until vertexCount) if (map[v] >= 0) { x2[map[v]] = x[v]; y2[map[v]] = y[v]; z2[map[v]] = z[v] }
        return Surf(name, x2, y2, z2, tri2, lay2, layers)
    }

    /** Kenar → üçgen eşlemesi (anahtar: küçük·2^32 + büyük köşe; değer: üçgen·3 + kenar sırası; ikinci üçgen ayrı). */
    fun edgeMap(): HashMap<Long, IntArray> {
        val m = HashMap<Long, IntArray>(triangleCount * 2)
        for (t in 0 until triangleCount) for (j in 0..2) {
            val a = tri[3 * t + j]; val b = tri[3 * t + (j + 1) % 3]
            val key = if (a < b) (a.toLong() shl 32) or b.toLong() else (b.toLong() shl 32) or a.toLong()
            val e = m[key]
            if (e == null) m[key] = intArrayOf(3 * t + j, -1) else if (e[1] < 0) e[1] = 3 * t + j
        }
        return m
    }

    companion object {
        /** TinModel'in seçili katmanlarından yüzey (null: hepsi). [names]: çizim katman adları. */
        fun fromTin(t: TinModel, name: String, layers: Set<Int>?, names: List<String>): Surf {
            val used = LinkedHashMap<Int, Int>()
            val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>()
            val map = IntArray(t.vertexCount) { -1 }
            val tri = ArrayList<Int>(); val lay = ArrayList<Int>()
            for (k in 0 until t.triangleCount) {
                if (layers != null && t.triLayer[k] !in layers) continue
                for (j in 0..2) {
                    val v = t.tri[3 * k + j]
                    if (map[v] < 0) { map[v] = xs.size; xs.add(t.vx[v] + t.originX); ys.add(t.vy[v] + t.originY); zs.add(t.vz[v]) }
                    tri.add(map[v])
                }
                lay.add(used.getOrPut(t.triLayer[k]) { used.size })
            }
            val ln = used.keys.map { names.getOrNull(it) ?: Tr("Katman {0}", it) }
            return Surf(name, xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), tri.toIntArray(), lay.toIntArray(), ln.ifEmpty { listOf("ARAZİ") })
        }
    }
}

// =====================================================================================================================
// Delaunay + kırıklık hatları
// =====================================================================================================================

/**
 * Delaunay üçgenlemesi (tarama-kabuk yöntemi). Üçgenler saat yönünün tersine; [tri] köşe indisleri,
 * [he] her yarım kenarın karşı yarım kenarı (kabukta −1). Ardından [constrain] ile kırıklık hatları eklenir.
 * Aynı noktaya düşen (1 mm) köşeler çağırandan önce ayıklanmalıdır.
 */
class Delaunay(xs: DoubleArray, ys: DoubleArray) {
    private val n = xs.size
    // sayısal kararlılık: merkeze taşınmış koordinatlar
    private val ox: Double; private val oy: Double
    val px: DoubleArray; val py: DoubleArray
    var tri = IntArray(max(2 * n - 5, 0) * 3); private set
    var he = IntArray(max(2 * n - 5, 0) * 3); private set
    var tCount = 0; private set
    /** Kısıtlı (kırıklık) kenarlar: yarım kenar bayrağı. */
    var fixed = BooleanArray(0); private set

    private val hullPrev = IntArray(n); private val hullNext = IntArray(n); private val hullTri = IntArray(n)
    private val hashSize = max(1, ceil(sqrt(n.toDouble())).toInt())
    private val hullHash = IntArray(hashSize) { -1 }
    private var hullStart = 0
    private var cx = 0.0; private var cy = 0.0
    private val stack = IntArray(1024)

    init {
        var a = Double.MAX_VALUE; var b = -Double.MAX_VALUE; var c = Double.MAX_VALUE; var d = -Double.MAX_VALUE
        for (i in 0 until n) { a = min(a, xs[i]); b = max(b, xs[i]); c = min(c, ys[i]); d = max(d, ys[i]) }
        ox = if (n > 0) (a + b) / 2 else 0.0; oy = if (n > 0) (c + d) / 2 else 0.0
        // tam doğrusal noktalar (sıklaştırılmış sınır, düz hat üzerindeki ölçümler) tarama yönteminde belirsizlik
        // yaratır: topoloji için noktalar ±1 µm sabit (tekrarlanabilir) sarsıntıyla kaydırılır; gerçek koordinatlar değişmez
        fun jit(i: Int, s: Int): Double { var h = (i.toLong() * 2654435761L + s * 40503L) and 0xffffffffL; h = (h xor (h ushr 15)) * 2246822519L and 0xffffffffL; return ((h % 2001) - 1000) * 1e-9 }
        px = DoubleArray(n) { xs[it] - ox + jit(it, 1) }; py = DoubleArray(n) { ys[it] - oy + jit(it, 7) }
        if (n >= 3) build()
        fixed = BooleanArray(tCount * 3)
    }

    private fun orient(ax: Double, ay: Double, bx: Double, by: Double, cx: Double, cy: Double) = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    private fun orientI(a: Int, b: Int, c: Int) = orient(px[a], py[a], px[b], py[b], px[c], py[c])

    private fun circumR2(ax: Double, ay: Double, bx: Double, by: Double, cx: Double, cy: Double): Double {
        val dx = bx - ax; val dy = by - ay; val ex = cx - ax; val ey = cy - ay
        val bl = dx * dx + dy * dy; val cl = ex * ex + ey * ey; val dd = 0.5 / (dx * ey - dy * ex)
        val x = (ey * bl - dy * cl) * dd; val y = (dx * cl - ex * bl) * dd
        return x * x + y * y
    }

    /** p, saat tersi (a,b,c) üçgeninin çevrel çemberinin içinde mi. */
    private fun inCircle(a: Int, b: Int, c: Int, p: Int): Boolean {
        val dx = px[a] - px[p]; val dy = py[a] - py[p]; val ex = px[b] - px[p]; val ey = py[b] - py[p]; val fx = px[c] - px[p]; val fy = py[c] - py[p]
        val ap = dx * dx + dy * dy; val bp = ex * ex + ey * ey; val cp = fx * fx + fy * fy
        return dx * (ey * cp - bp * fy) - dy * (ex * cp - bp * fx) + ap * (ex * fy - ey * fx) > 0
    }

    private fun pseudoAngle(dx: Double, dy: Double): Double { val p = dx / (abs(dx) + abs(dy)); return (if (dy > 0) 3 - p else 1 + p) / 4 }
    private fun hashKey(x: Double, y: Double) = (floor(pseudoAngle(x - cx, y - cy) * hashSize).toInt() % hashSize + hashSize) % hashSize

    private fun build() {
        var bx0 = Double.MAX_VALUE; var bx1 = -Double.MAX_VALUE; var by0 = Double.MAX_VALUE; var by1 = -Double.MAX_VALUE
        for (i in 0 until n) { bx0 = min(bx0, px[i]); bx1 = max(bx1, px[i]); by0 = min(by0, py[i]); by1 = max(by1, py[i]) }
        val mx = (bx0 + bx1) / 2; val my = (by0 + by1) / 2
        var i0 = 0; var best = Double.MAX_VALUE
        for (i in 0 until n) { val d = (px[i] - mx) * (px[i] - mx) + (py[i] - my) * (py[i] - my); if (d < best) { best = d; i0 = i } }
        var i1 = -1; best = Double.MAX_VALUE
        for (i in 0 until n) { if (i == i0) continue; val d = (px[i] - px[i0]) * (px[i] - px[i0]) + (py[i] - py[i0]) * (py[i] - py[i0]); if (d < best && d > 0) { best = d; i1 = i } }
        if (i1 < 0) return
        var i2 = -1; var minR = Double.MAX_VALUE
        for (i in 0 until n) {
            if (i == i0 || i == i1) continue
            val r = circumR2(px[i0], py[i0], px[i1], py[i1], px[i], py[i])
            if (r < minR) { minR = r; i2 = i }
        }
        if (i2 < 0 || minR == Double.MAX_VALUE || minR.isNaN()) return      // hepsi doğrusal
        if (orientI(i0, i1, i2) < 0) { val t = i1; i1 = i2; i2 = t }
        // çevrel merkez
        run {
            val ax = px[i0]; val ay = py[i0]; val dx = px[i1] - ax; val dy = py[i1] - ay; val ex = px[i2] - ax; val ey = py[i2] - ay
            val bl = dx * dx + dy * dy; val cl = ex * ex + ey * ey; val dd = 0.5 / (dx * ey - dy * ex)
            cx = ax + (ey * bl - dy * cl) * dd; cy = ay + (dx * cl - ex * bl) * dd
        }
        val ids = (0 until n).toMutableList()
        val dist = DoubleArray(n) { (px[it] - cx) * (px[it] - cx) + (py[it] - cy) * (py[it] - cy) }
        ids.sortWith { p, q -> dist[p].compareTo(dist[q]) }

        hullStart = i0
        hullNext[i0] = i1; hullPrev[i2] = i1
        hullNext[i1] = i2; hullPrev[i0] = i2
        hullNext[i2] = i0; hullPrev[i1] = i0
        hullTri[i0] = 0; hullTri[i1] = 1; hullTri[i2] = 2
        hullHash.fill(-1)
        hullHash[hashKey(px[i0], py[i0])] = i0; hullHash[hashKey(px[i1], py[i1])] = i1; hullHash[hashKey(px[i2], py[i2])] = i2
        tCount = 0
        addTriangle(i0, i1, i2, -1, -1, -1)

        var xp = 0.0; var yp = 0.0
        for ((k, i) in ids.withIndex()) {
            val x = px[i]; val y = py[i]
            if (k > 0 && abs(x - xp) <= 1e-9 && abs(y - yp) <= 1e-9) continue
            xp = x; yp = y
            if (i == i0 || i == i1 || i == i2) continue
            var start = 0
            val key = hashKey(x, y)
            for (j in 0 until hashSize) { start = hullHash[(key + j) % hashSize]; if (start != -1 && start != hullNext[start]) break }
            start = hullPrev[start]
            var e = start
            var q = hullNext[e]
            // görünür kabuk kenarı: nokta kenarın dışında (sağında)
            while (orient(px[e], py[e], px[q], py[q], x, y) >= -1e-12 * (1 + abs(x) + abs(y))) {
                e = q; q = hullNext[e]
                if (e == start) { e = -1; break }
            }
            if (e == -1) continue
            var t = addTriangle(e, i, hullNext[e], -1, -1, hullTri[e])
            hullTri[i] = legalize(t + 2)
            hullTri[e] = t
            var nn = hullNext[e]
            q = hullNext[nn]
            while (orient(px[nn], py[nn], px[q], py[q], x, y) < -1e-12 * (1 + abs(x) + abs(y))) {
                t = addTriangle(nn, i, q, hullTri[i], -1, hullTri[nn])
                hullTri[i] = legalize(t + 2)
                hullNext[nn] = nn
                nn = q; q = hullNext[nn]
            }
            if (e == start) {
                q = hullPrev[e]
                while (orient(px[q], py[q], px[e], py[e], x, y) < -1e-12 * (1 + abs(x) + abs(y))) {
                    t = addTriangle(q, i, e, -1, hullTri[e], hullTri[q])
                    legalize(t + 2)
                    hullTri[q] = t
                    hullNext[e] = e
                    e = q; q = hullPrev[e]
                }
            }
            hullStart = e; hullPrev[i] = e
            hullNext[e] = i; hullPrev[nn] = i; hullNext[i] = nn
            hullHash[hashKey(x, y)] = i
            hullHash[hashKey(px[e], py[e])] = e
        }
        insertMissing()
        tri = tri.copyOf(tCount * 3); he = he.copyOf(tCount * 3)
    }

    /**
     * Tarama sırasında kabuk kenarıyla tam doğrusal düşen noktalar (ör. sıklaştırılmış sınırın ara noktaları)
     * atlanabilir; bunlar sonradan klasik yöntemle eklenir: içine düştüğü üçgen 3'e, üstünde olduğu kenar 2/4'e
     * bölünür ve Delaunay koşulu çevirmelerle sağlanır.
     */
    private fun insertMissing() {
        val used = BooleanArray(n)
        for (e in 0 until tCount * 3) used[tri[e]] = true
        for (p in 0 until n) if (!used[p]) insertPoint(p)
    }

    private fun insertPoint(p: Int) {
        val x = px[p]; val y = py[p]
        for (t in 0 until tCount) {
            val t0 = 3 * t
            var onEdge = -1; var inside = true
            for (j in 0..2) {
                val a = tri[t0 + j]; val b = tri[t0 + (j + 1) % 3]
                val o = orient(px[a], py[a], px[b], py[b], x, y)
                val l2 = (px[b] - px[a]) * (px[b] - px[a]) + (py[b] - py[a]) * (py[b] - py[a])
                if (abs(o) <= 1e-10 * l2) onEdge = t0 + j
                else if (o < 0) { inside = false; break }
            }
            if (!inside) continue
            if ((px[tri[t0]] - x).let { it * it } + (py[tri[t0]] - y).let { it * it } < 1e-18) return     // aynı nokta
            if (onEdge >= 0) splitEdge(onEdge, p) else splitTri(t, p)
            return
        }
    }

    private fun splitTri(t: Int, p: Int) {
        val t0 = 3 * t
        val a = tri[t0]; val b = tri[t0 + 1]; val c = tri[t0 + 2]
        val hab = he[t0]; val hbc = he[t0 + 1]; val hca = he[t0 + 2]
        tri[t0] = a; tri[t0 + 1] = b; tri[t0 + 2] = p
        val t2 = addTriangle(b, c, p, hbc, -1, -1)
        val t3 = addTriangle(c, a, p, hca, -1, -1)
        link(t0, hab); link(t0 + 1, t2 + 2); link(t0 + 2, t3 + 1); link(t2 + 1, t3 + 2)
        legalize(t0); legalize(t2); legalize(t3)
    }

    private fun splitEdge(e: Int, p: Int) {
        val t0 = e - e % 3
        val a = tri[e]; val b = tri[t0 + (e + 1) % 3]; val c = tri[t0 + (e + 2) % 3]
        val hbc = he[t0 + (e + 1) % 3]; val hca = he[t0 + (e + 2) % 3]
        val f = he[e]
        var u0 = -1; var d = -1; var had = -1; var hdb = -1
        if (f >= 0) {
            u0 = f - f % 3
            d = tri[u0 + (f + 2) % 3]
            had = he[u0 + (f + 1) % 3]; hdb = he[u0 + (f + 2) % 3]
        }
        tri[t0] = a; tri[t0 + 1] = p; tri[t0 + 2] = c
        val t2 = addTriangle(p, b, c, -1, hbc, -1)
        link(t0 + 1, t2 + 2); link(t0 + 2, hca)
        if (f >= 0) {
            tri[u0] = b; tri[u0 + 1] = p; tri[u0 + 2] = d
            val u2 = addTriangle(p, a, d, -1, had, -1)
            link(t0, u2); link(t2, u0); link(u0 + 1, u2 + 2); link(u0 + 2, hdb)
            legalize(t0 + 2); legalize(t2 + 1); legalize(u0 + 2); legalize(u2 + 1)
        } else {
            link(t0, -1); link(t2, -1)
            legalize(t0 + 2); legalize(t2 + 1)
        }
    }

    private fun link(a: Int, b: Int) { he[a] = b; if (b != -1) he[b] = a }

    private fun addTriangle(i0: Int, i1: Int, i2: Int, a: Int, b: Int, c: Int): Int {
        val t = tCount * 3
        if (t + 3 > tri.size) { tri = tri.copyOf(max(tri.size * 2, t + 3)); he = he.copyOf(tri.size) }
        tri[t] = i0; tri[t + 1] = i1; tri[t + 2] = i2
        link(t, a); link(t + 1, b); link(t + 2, c)
        tCount++
        return t
    }

    private fun legalize(a0: Int): Int {
        var a = a0; var i = 0; var ar: Int
        while (true) {
            val b = he[a]
            val t0 = a - a % 3
            ar = t0 + (a + 2) % 3
            if (b == -1) { if (i == 0) break; a = stack[--i]; continue }
            val b0 = b - b % 3
            val al = t0 + (a + 1) % 3
            val bl = b0 + (b + 2) % 3
            val p0 = tri[ar]; val pr = tri[a]; val pl = tri[al]; val p1 = tri[bl]
            if (inCircle(p0, pr, pl, p1)) {
                tri[a] = p1; tri[b] = p0
                val hbl = he[bl]
                if (hbl == -1) {
                    var e = hullStart
                    do { if (hullTri[e] == bl) { hullTri[e] = a; break }; e = hullPrev[e] } while (e != hullStart)
                }
                link(a, hbl); link(b, he[ar]); link(ar, bl)
                val br = b0 + (b + 1) % 3
                if (i < stack.size) stack[i++] = br
            } else { if (i == 0) break; a = stack[--i] }
        }
        return ar
    }

    // ---------------------------------------------------------------- kısıtlı kenarlar (Sloan)

    private fun nxt(e: Int) = if (e % 3 == 2) e - 2 else e + 1
    private fun prv(e: Int) = if (e % 3 == 0) e + 2 else e - 1

    /** Köşeden çıkan bir yarım kenar (köşe → ...). */
    private var vEdge = IntArray(0)
    private fun buildVEdge() { vEdge = IntArray(n) { -1 }; for (e in 0 until tCount * 3) vEdge[tri[e]] = e }

    /** Köşe çevresindeki yarım kenarlar (köşeden çıkan). Kabukta iki yöne de gezilir. */
    private fun around(v: Int, f: (Int) -> Boolean) {
        val s = vEdge[v]; if (s < 0) return
        var e = s
        // saat tersi: prv(e) gelen kenar; karşısı yine v'den çıkar
        do { if (f(e)) return; val t = he[prv(e)]; if (t == -1) break; e = t } while (e != s)
        if (e != s || he[prv(e)] == -1) {
            // kabuk: öbür yöne
            e = s
            while (true) { val t = he[e]; if (t == -1) break; e = nxt(t); if (e == s) break; if (f(e)) return }
        }
    }

    private fun findEdge(u: Int, v: Int): Int {
        var r = -1
        around(u) { e -> if (tri[nxt(e)] == v) { r = e; true } else false }
        if (r >= 0) return r
        around(v) { e -> if (tri[nxt(e)] == u) { r = e; true } else false }
        return r
    }

    private fun flip(a: Int) {
        val b = he[a]
        val t0 = a - a % 3; val b0 = b - b % 3
        val al = t0 + (a + 1) % 3; val ar = t0 + (a + 2) % 3
        val bl = b0 + (b + 2) % 3; val br = b0 + (b + 1) % 3
        val p0 = tri[ar]; val pr = tri[a]; val pl = tri[al]; val p1 = tri[bl]
        tri[a] = p1; tri[b] = p0
        val hbl = he[bl]; val har = he[ar]
        val fbl = fixed[bl]; val far = fixed[ar]
        link(a, hbl); link(b, har); link(ar, bl)
        fixed[a] = fbl; fixed[b] = far; fixed[ar] = false; fixed[bl] = false
        vEdge[pr] = br; vEdge[pl] = al; vEdge[p0] = ar; vEdge[p1] = a
    }

    private fun segCross(a: Int, b: Int, c: Int, d: Int): Boolean {
        // ab ile cd kesişiyor mu (uçlar hariç, kesin)
        val o1 = orientI(a, b, c); val o2 = orientI(a, b, d); val o3 = orientI(c, d, a); val o4 = orientI(c, d, b)
        return o1 * o2 < 0 && o3 * o4 < 0
    }

    /**
     * Kırıklık hatları: (u, v) köşe çiftleri. Kenar zaten varsa yalnızca işaretlenir; yoksa kesen kenarlar
     * çevrilerek oluşturulur (Sloan). Yol üstünde başka bir köşe varsa hat o köşeden bölünür.
     * Son olarak kısıtsız kenarlarda Delaunay koşulu yeniden sağlanır. Eklenemeyen hat sayısını döndürür.
     */
    fun constrain(edges: IntArray): Int {
        if (tCount == 0) return edges.size / 2
        buildVEdge()
        var failed = 0
        val work = ArrayDeque<Pair<Int, Int>>()
        for (k in 0 until edges.size / 2) work.add(edges[2 * k] to edges[2 * k + 1])
        val touched = ArrayList<Int>()
        var guardAll = 0
        while (work.isNotEmpty()) {
            if (guardAll++ > edges.size * 4 + 1000) break
            val (u, v) = work.removeFirst()
            if (u == v || u < 0 || v < 0 || u >= n || v >= n) continue
            val ex = findEdge(u, v)
            if (ex >= 0) { fixed[ex] = true; if (he[ex] >= 0) fixed[he[ex]] = true; continue }
            // u'dan başlayarak hattın kestiği kenarlar
            val crossing = ArrayList<Int>()
            var splitAt = -1
            var start = -1
            // doğrusallık toleransı: |uv|² ile ölçekli (sıklaştırılmış sınır noktaları tam doğru üzerindedir)
            val l2 = (px[v] - px[u]) * (px[v] - px[u]) + (py[v] - py[u]) * (py[v] - py[u])
            val eps = 1e-9 * l2
            fun side(w: Int): Int { val o = orientI(u, v, w); return if (abs(o) <= eps * sqrt(((px[w] - px[u]) * (px[w] - px[u]) + (py[w] - py[u]) * (py[w] - py[u])) / l2).coerceAtLeast(1.0)) 0 else if (o < 0) -1 else 1 }
            fun between(w: Int): Boolean { val t = dot(u, v, w); return t > 0 && t < l2 }
            around(u) { e ->
                val a = tri[nxt(e)]; val b = tri[prv(e)]
                val sa = side(a); val sb = side(b)
                // v yönünde: a sağda, b solda (saat tersi üçgen u,a,b) ve karşı kenar ileride
                if (sa == 0 && between(a)) { splitAt = a; true }
                else if (sb == 0 && between(b)) { splitAt = b; true }
                else if (sa < 0 && sb > 0) { start = nxt(e); true } else false
            }
            if (splitAt >= 0) { work.addFirst(splitAt to v); work.addFirst(u to splitAt); continue }
            if (start < 0) { failed++; continue }
            var e = start
            var ok = true
            var guard = 0
            while (true) {
                if (fixed[e]) { ok = false; break }      // iki kırıklık kesişiyor
                crossing.add(e)
                val t = he[e]; if (t < 0) { ok = false; break }
                val w = tri[prv(t)]
                if (w == v) break
                val sw = side(w)
                if (sw == 0) { if (between(w)) splitAt = w else ok = false; break }
                val ow = sw.toDouble()
                // t üçgeni: kenar t (a→b), sonra b→w, w→a; hattın hangi kenarı kestiği
                e = if (ow < 0) prv(t) else nxt(t)
                if (++guard > n * 4) { ok = false; break }
            }
            if (splitAt >= 0) { work.addFirst(splitAt to v); work.addFirst(u to splitAt); continue }
            if (!ok) { failed++; continue }
            // Sloan: kesen kenarları çevir. Kenarlar köşe çiftiyle tutulur (çevirmeler yarım kenar yerlerini değiştirir).
            val queue = ArrayDeque<Long>()
            for (c in crossing) queue.add((tri[c].toLong() shl 32) or tri[nxt(c)].toLong())
            val newEdges = ArrayList<Int>()
            var iter = 0
            while (queue.isNotEmpty() && iter++ < crossing.size * 50 + 100) {
                val key = queue.removeFirst()
                val a = findEdge((key ushr 32).toInt(), (key and 0xffffffffL).toInt()); if (a < 0) continue
                val b = he[a]; if (b < 0) continue
                val t0 = a - a % 3; val b0 = b - b % 3
                val p0 = tri[t0 + (a + 2) % 3]; val pr = tri[a]; val pl = tri[t0 + (a + 1) % 3]; val p1 = tri[b0 + (b + 2) % 3]
                // dörtgen dışbükey mi: pr ve pl, p0–p1'in iki yanında
                val c1 = orientI(p0, p1, pr); val c2 = orientI(p0, p1, pl)
                if (c1 * c2 >= 0) { queue.addLast(key); continue }
                flip(a)
                // a artık p1→pl, ar: p0→p1 (yeni kenar)
                val ar = t0 + (a + 2) % 3
                val q0 = tri[ar]; val q1 = tri[nxt(ar)]
                if ((q0 == u && q1 == v) || (q0 == v && q1 == u)) { fixed[ar] = true; fixed[he[ar]] = true }
                else if (segCross(u, v, q0, q1)) queue.addLast((q0.toLong() shl 32) or q1.toLong())
                else newEdges.add(ar)
            }
            val fin = findEdge(u, v)
            if (fin >= 0) { fixed[fin] = true; if (he[fin] >= 0) fixed[he[fin]] = true } else failed++
            touched.addAll(newEdges)
        }
        // Delaunay onarımı (kısıtsız kenarlar)
        var changed = true; var rounds = 0
        val cand = ArrayDeque(touched)
        while (changed && rounds++ < 20) {
            changed = false
            val list = if (rounds == 1) cand.toList() else (0 until tCount * 3).toList()
            for (a in list) {
                val b = he[a]; if (b < 0 || fixed[a]) continue
                val t0 = a - a % 3; val b0 = b - b % 3
                val p0 = tri[t0 + (a + 2) % 3]; val pr = tri[a]; val pl = tri[t0 + (a + 1) % 3]; val p1 = tri[b0 + (b + 2) % 3]
                if (inCircle(p0, pr, pl, p1)) {
                    val c1 = orientI(p0, p1, pr); val c2 = orientI(p0, p1, pl)
                    if (c1 * c2 < 0) { flip(a); changed = true }
                }
            }
            if (rounds > 1 && !changed) break
            if (rounds == 1) changed = true
        }
        return failed
    }

    private fun dot(u: Int, v: Int, w: Int) = (px[v] - px[u]) * (px[w] - px[u]) + (py[v] - py[u]) * (py[w] - py[u])

    /** Üçgen ağırlık merkezi (dünya). */
    fun centroid(t: Int, out: DoubleArray) {
        val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
        out[0] = (px[a] + px[b] + px[c]) / 3 + ox; out[1] = (py[a] + py[b] + py[c]) / 3 + oy
    }
}

// =====================================================================================================================
// Yüzey oluşturma, kalite, düzeltme
// =====================================================================================================================

object SurfaceOps {
    /** Oluşturma sonucu. [duplicates]: aynı Y/X'te farklı kotlu, ayıklanan nokta sayısı. */
    class Built(val surf: Surf?, val used: Int, val duplicates: Int, val failedBreaklines: Int, val removedOutside: Int)

    /**
     * Noktalardan yüzey: aynı Y/X (1 mm) noktalar tekleştirilir (ilk kot kalır), Delaunay, kırıklık hatları
     * ([breaks]: nokta indisi çiftleri, girdi sırasına göre), isteğe bağlı sınır çokgeni ([boundary], x,y…) ve
     * en uzun kenar ([maxEdge] > 0: dıştaki uzun kenarlı üçgenler budanır).
     */
    fun build(name: String, xs: DoubleArray, ys: DoubleArray, zs: DoubleArray, breaks: IntArray, boundary: DoubleArray?,
              maxEdge: Double, layerName: String = "ARAZİ"): Built {
        val n = xs.size
        val key = HashMap<Long, Int>(n * 2)
        val map = IntArray(n); val ux = ArrayList<Double>(); val uy = ArrayList<Double>(); val uz = ArrayList<Double>()
        var dup = 0
        for (i in 0 until n) {
            if (!(xs[i].isFinite() && ys[i].isFinite() && zs[i].isFinite())) { map[i] = -1; continue }
            val k = (Math.round(xs[i] * 1000) * 1_000_003L) xor Math.round(ys[i] * 1000)
            val e = key[k]
            if (e != null) { map[i] = e; if (abs(uz[e] - zs[i]) > 0.0005) dup++; continue }
            key[k] = ux.size; map[i] = ux.size; ux.add(xs[i]); uy.add(ys[i]); uz.add(zs[i])
        }
        val m = ux.size
        if (m < 3) return Built(null, m, dup, 0, 0)
        val X = ux.toDoubleArray(); val Y = uy.toDoubleArray(); val Z = uz.toDoubleArray()
        val d = Delaunay(X, Y)
        if (d.tCount == 0) return Built(null, m, dup, 0, 0)
        val br = ArrayList<Int>()
        for (k in 0 until breaks.size / 2) { val a = map.getOrElse(breaks[2 * k]) { -1 }; val b = map.getOrElse(breaks[2 * k + 1]) { -1 }; if (a >= 0 && b >= 0 && a != b) { br.add(a); br.add(b) } }
        val failed = if (br.isNotEmpty()) d.constrain(br.toIntArray()) else 0
        var s = Surf(name, X, Y, Z, d.tri.copyOf(d.tCount * 3), IntArray(d.tCount), listOf(layerName))
        // gerçek koordinatta sıfır alanlı (doğrusal üç nokta) üçgenler atılır
        run {
            val m = BooleanArray(s.triangleCount) { t -> abs(s.area2(t)) > 1e-9 }
            if (m.any { !it }) s = s.keep(m)
        }
        var removed = 0
        if (boundary != null && boundary.size >= 6) {
            val mask = BooleanArray(s.triangleCount); val c = DoubleArray(2)
            for (t in 0 until s.triangleCount) { centroid(s, t, c); mask[t] = Geom.inPoly(boundary, c[0], c[1]) }
            removed += mask.count { !it }
            s = s.keep(mask)
        }
        if (maxEdge > 0) { val before = s.triangleCount; s = trimBoundary(s, maxEdge); removed += before - s.triangleCount }
        return Built(s, m, dup, failed, removed)
    }

    fun centroid(s: Surf, t: Int, out: DoubleArray) {
        val a = s.tri[3 * t]; val b = s.tri[3 * t + 1]; val c = s.tri[3 * t + 2]
        out[0] = (s.x[a] + s.x[b] + s.x[c]) / 3; out[1] = (s.y[a] + s.y[b] + s.y[c]) / 3
    }

    /** Dış sınırdan içeri: dışa bakan kenarı [maxEdge]'den uzun üçgenler, yenileri açığa çıktıkça budanır. */
    fun trimBoundary(s: Surf, maxEdge: Double): Surf {
        val em = s.edgeMap()
        val alive = BooleanArray(s.triangleCount) { true }
        fun len(e: Int): Double { val t = e / 3; val j = e % 3; val a = s.tri[3 * t + j]; val b = s.tri[3 * t + (j + 1) % 3]; return hypot(s.x[b] - s.x[a], s.y[b] - s.y[a]) }
        fun keyOf(e: Int): Long { val t = e / 3; val j = e % 3; val a = s.tri[3 * t + j]; val b = s.tri[3 * t + (j + 1) % 3]; return if (a < b) (a.toLong() shl 32) or b.toLong() else (b.toLong() shl 32) or a.toLong() }
        fun other(e: Int): Int { val p = em[keyOf(e)] ?: return -1; return if (p[0] == e) p[1] else p[0] }
        val q = ArrayDeque<Int>()
        for (t in 0 until s.triangleCount) for (j in 0..2) if (other(3 * t + j) < 0) q.add(3 * t + j)
        while (q.isNotEmpty()) {
            val e = q.removeFirst(); val t = e / 3
            if (!alive[t]) continue
            if (len(e) <= maxEdge) continue
            alive[t] = false
            for (j in 0..2) { val o = other(3 * t + j); if (o >= 0 && alive[o / 3]) q.add(o) }
        }
        return s.keep(alive)
    }

    // ---------------------------------------------------------------- kalite denetimi

    class Issue(val kind: Int, val tris: IntArray, val verts: IntArray) {
        companion object {
            const val LONG_EDGE = 0; const val THIN = 1; const val SPIKE = 2; const val STEEP = 3; const val FLAT = 4
            val NAMES = arrayOf(Tr("Uzun kenarlı dış üçgen"), Tr("İnce (şerit) üçgen"), Tr("Sivri nokta (komşularından çok farklı kot)"), Tr("Aşırı dik üçgen (> %300)"), Tr("Düz üçgen (3 köşe aynı kot)"))
        }
    }

    /**
     * Kalite raporu. Uzun kenar: dış sınırdaki kenarı, kenar uzunluklarının medyanının [longFactor] katından uzun.
     * İnce: en küçük açı < [minAngleDeg]. Sivri nokta: kotu komşu ortalamasından sapması hem 0,3 m'den hem
     * genel sapma ölçeğinin 6 katından büyük ve komşularının hepsinden yüksek/alçak.
     */
    fun inspect(s: Surf, longFactor: Double = 6.0, minAngleDeg: Double = 3.0): List<Issue> {
        val nt = s.triangleCount
        val em = s.edgeMap()
        val lens = DoubleArray(em.size); var k = 0
        for ((key, _) in em) { val a = (key ushr 32).toInt(); val b = (key and 0xffffffffL).toInt(); lens[k++] = hypot(s.x[b] - s.x[a], s.y[b] - s.y[a]) }
        lens.sort()
        val med = if (lens.isNotEmpty()) lens[lens.size / 2] else 0.0
        val longT = ArrayList<Int>(); val thinT = ArrayList<Int>(); val steepT = ArrayList<Int>(); val flatT = ArrayList<Int>()
        for ((key, p) in em) {
            if (p[1] >= 0) continue
            val a = (key ushr 32).toInt(); val b = (key and 0xffffffffL).toInt()
            if (hypot(s.x[b] - s.x[a], s.y[b] - s.y[a]) > med * longFactor) longT.add(p[0] / 3)
        }
        val minA = Math.toRadians(minAngleDeg)
        for (t in 0 until nt) {
            val i = s.tri[3 * t]; val j = s.tri[3 * t + 1]; val l = s.tri[3 * t + 2]
            val a = hypot(s.x[j] - s.x[l], s.y[j] - s.y[l]); val b = hypot(s.x[i] - s.x[l], s.y[i] - s.y[l]); val c = hypot(s.x[i] - s.x[j], s.y[i] - s.y[j])
            if (a > 0 && b > 0 && c > 0) {
                val angA = acos(((b * b + c * c - a * a) / (2 * b * c)).coerceIn(-1.0, 1.0))
                val angB = acos(((a * a + c * c - b * b) / (2 * a * c)).coerceIn(-1.0, 1.0))
                val angC = Math.PI - angA - angB
                if (min(angA, min(angB, angC)) < minA) thinT.add(t)
            }
            val g = gradient(s, t)
            if (g != null && hypot(g[0], g[1]) > 3.0) steepT.add(t)
            if (abs(s.z[i] - s.z[j]) < 1e-6 && abs(s.z[i] - s.z[l]) < 1e-6) flatT.add(t)
        }
        // sivri noktalar
        val nb = neighbors(s)
        val r = DoubleArray(s.vertexCount); val ext = BooleanArray(s.vertexCount)
        for (v in 0 until s.vertexCount) {
            val nv = nb[v]; if (nv.isEmpty()) continue
            var sum = 0.0; var hi = true; var lo = true
            for (w in nv) { sum += s.z[w]; if (s.z[w] >= s.z[v]) hi = false; if (s.z[w] <= s.z[v]) lo = false }
            r[v] = s.z[v] - sum / nv.size; ext[v] = hi || lo
        }
        val absr = r.map { abs(it) }.sorted()
        val scale = 1.4826 * (absr.getOrNull(absr.size / 2) ?: 0.0)
        val spikes = (0 until s.vertexCount).filter { ext[it] && abs(r[it]) > max(0.3, 6 * scale) }
        val out = ArrayList<Issue>()
        out.add(Issue(Issue.LONG_EDGE, longT.distinct().toIntArray(), IntArray(0)))
        out.add(Issue(Issue.THIN, thinT.toIntArray(), IntArray(0)))
        out.add(Issue(Issue.SPIKE, IntArray(0), spikes.toIntArray()))
        out.add(Issue(Issue.STEEP, steepT.toIntArray(), IntArray(0)))
        out.add(Issue(Issue.FLAT, flatT.toIntArray(), IntArray(0)))
        return out
    }

    fun gradient(s: Surf, t: Int): DoubleArray? {
        val a = s.tri[3 * t]; val b = s.tri[3 * t + 1]; val c = s.tri[3 * t + 2]
        val ux = s.x[b] - s.x[a]; val uy = s.y[b] - s.y[a]; val uz = s.z[b] - s.z[a]
        val wx = s.x[c] - s.x[a]; val wy = s.y[c] - s.y[a]; val wz = s.z[c] - s.z[a]
        val nz = ux * wy - uy * wx
        if (abs(nz) < 1e-12) return null
        val nx = uy * wz - uz * wy; val ny = uz * wx - ux * wz
        return doubleArrayOf(-nx / nz, -ny / nz)
    }

    fun neighbors(s: Surf): Array<IntArray> {
        val sets = Array(s.vertexCount) { HashSet<Int>(8) }
        for (t in 0 until s.triangleCount) for (j in 0..2) {
            val a = s.tri[3 * t + j]; val b = s.tri[3 * t + (j + 1) % 3]
            sets[a].add(b); sets[b].add(a)
        }
        return Array(s.vertexCount) { sets[it].toIntArray() }
    }

    // ---------------------------------------------------------------- düzeltme

    fun deleteTris(s: Surf, set: Set<Int>): Surf { val m = BooleanArray(s.triangleCount) { it !in set }; return s.keep(m) }

    /** (x, y) noktasını içeren üçgen; yoksa −1. */
    fun triAt(s: Surf, x: Double, y: Double): Int {
        for (t in 0 until s.triangleCount) {
            val a = s.tri[3 * t]; val b = s.tri[3 * t + 1]; val c = s.tri[3 * t + 2]
            val d1 = (s.x[b] - s.x[a]) * (y - s.y[a]) - (s.y[b] - s.y[a]) * (x - s.x[a])
            val d2 = (s.x[c] - s.x[b]) * (y - s.y[b]) - (s.y[c] - s.y[b]) * (x - s.x[b])
            val d3 = (s.x[a] - s.x[c]) * (y - s.y[c]) - (s.y[a] - s.y[c]) * (x - s.x[c])
            if ((d1 >= 0 && d2 >= 0 && d3 >= 0) || (d1 <= 0 && d2 <= 0 && d3 <= 0)) return t
        }
        return -1
    }

    /** En yakın iç kenar (iki üçgen arasında): üçgen·3 + kenar; [maxDist] içinde yoksa −1. */
    fun nearestEdge(s: Surf, x: Double, y: Double, maxDist: Double): Int {
        var best = -1; var bd = maxDist
        for (t in 0 until s.triangleCount) for (j in 0..2) {
            val a = s.tri[3 * t + j]; val b = s.tri[3 * t + (j + 1) % 3]
            val d = Geom.segDist(x, y, s.x[a], s.y[a], s.x[b], s.y[b])
            if (d < bd) { bd = d; best = 3 * t + j }
        }
        return best
    }

    fun nearestVertex(s: Surf, x: Double, y: Double, maxDist: Double): Int {
        var best = -1; var bd = maxDist
        for (v in 0 until s.vertexCount) { val d = hypot(s.x[v] - x, s.y[v] - y); if (d < bd) { bd = d; best = v } }
        return best
    }

    /** Kenar çevirme: iki üçgenin ortak kenarı öbür köşegene alınır (dörtgen dışbükey değilse null). */
    fun flipEdge(s: Surf, e: Int): Surf? {
        val t = e / 3; val j = e % 3
        val a = s.tri[3 * t + j]; val b = s.tri[3 * t + (j + 1) % 3]; val c = s.tri[3 * t + (j + 2) % 3]
        var t2 = -1; var d = -1
        for (u in 0 until s.triangleCount) {
            if (u == t) continue
            for (k in 0..2) if (s.tri[3 * u + k] == b && s.tri[3 * u + (k + 1) % 3] == a) { t2 = u; d = s.tri[3 * u + (k + 2) % 3] }
            if (t2 < 0) for (k in 0..2) if (s.tri[3 * u + k] == a && s.tri[3 * u + (k + 1) % 3] == b) { t2 = u; d = s.tri[3 * u + (k + 2) % 3] }
            if (t2 >= 0) break
        }
        if (t2 < 0) return null
        fun or(p: Int, q: Int, r: Int) = (s.x[q] - s.x[p]) * (s.y[r] - s.y[p]) - (s.y[q] - s.y[p]) * (s.x[r] - s.x[p])
        if (or(c, d, a) * or(c, d, b) >= 0) return null
        val out = s.copy()
        out.tri[3 * t] = c; out.tri[3 * t + 1] = a; out.tri[3 * t + 2] = d
        out.tri[3 * t2] = d; out.tri[3 * t2 + 1] = b; out.tri[3 * t2 + 2] = c
        return out
    }

    /**
     * Nokta çıkarma: köşenin üçgenleri silinir, oluşan boşluk (komşu halka) kulak kırpmayla üçgenlenir.
     * Sınırdaki köşede halka kapalı değildir; o durumda yalnızca üçgenler silinir.
     */
    fun removeVertex(s: Surf, v: Int): Surf {
        val star = (0 until s.triangleCount).filter { t -> (0..2).any { s.tri[3 * t + it] == v } }
        if (star.isEmpty()) return s
        // halka: her üçgenin v'nin karşısındaki kenarı (b→c), zincirlenir
        val next = HashMap<Int, Int>()
        val layOf = HashMap<Int, Int>()
        for (t in star) {
            val k = (0..2).first { s.tri[3 * t + it] == v }
            val b = s.tri[3 * t + (k + 1) % 3]; val c = s.tri[3 * t + (k + 2) % 3]
            next[b] = c; layOf[b] = s.lay[t]
        }
        val ring = ArrayList<Int>()
        var cur = next.keys.first(); var guard = 0
        while (guard++ <= next.size) { ring.add(cur); cur = next[cur] ?: break; if (cur == ring[0]) break }
        val closed = cur == ring[0] && ring.size == next.size
        val keepMask = BooleanArray(s.triangleCount) { it !in star.toSet() }
        if (!closed || ring.size < 3) return s.keep(keepMask)
        val xy = DoubleArray(ring.size * 2) { i -> if (i % 2 == 0) s.x[ring[i / 2]] else s.y[ring[i / 2]] }
        val ears = Triangulate.earClip(xy)
        val lay = layOf.values.groupingBy { it }.eachCount().maxByOrNull { it.value }?.key ?: 0
        val base = s.keep(BooleanArray(s.triangleCount) { true })   // aynı köşe sırası
        val nt = keepMask.count { it } + ears.size / 3
        val tri = IntArray(nt * 3); val lays = IntArray(nt); var k = 0
        for (t in 0 until s.triangleCount) if (keepMask[t]) { tri[3 * k] = s.tri[3 * t]; tri[3 * k + 1] = s.tri[3 * t + 1]; tri[3 * k + 2] = s.tri[3 * t + 2]; lays[k++] = s.lay[t] }
        for (q in 0 until ears.size / 3) {
            var a = ring[ears[3 * q]]; var b = ring[ears[3 * q + 1]]; val c = ring[ears[3 * q + 2]]
            val o = (s.x[b] - s.x[a]) * (s.y[c] - s.y[a]) - (s.y[b] - s.y[a]) * (s.x[c] - s.x[a])
            if (o < 0) { val tmp = a; a = b; b = tmp }
            tri[3 * k] = a; tri[3 * k + 1] = b; tri[3 * k + 2] = c; lays[k++] = lay
        }
        val r = Surf(s.name, s.x, s.y, s.z, tri.copyOf(3 * k), lays.copyOf(k), s.layers)
        return r.keep(BooleanArray(r.triangleCount) { true }).also { base.hashCode() }
    }

    /** Kot düzeltme (tek köşe). */
    fun setZ(s: Surf, v: Int, z: Double): Surf { val o = s.copy(); o.z[v] = z; return o }

    // ---------------------------------------------------------------- birleştirme ve saklama

    /** Birden çok yüzeyi tek yüzeyde toplar (katmanlar korunur). */
    fun merge(name: String, parts: List<Surf>): Surf {
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>()
        val tri = ArrayList<Int>(); val lay = ArrayList<Int>(); val names = ArrayList<String>()
        for (p in parts) {
            val off = xs.size
            for (i in 0 until p.vertexCount) { xs.add(p.x[i]); ys.add(p.y[i]); zs.add(p.z[i]) }
            val lmap = p.layers.map { ln -> names.indexOf(ln).let { if (it >= 0) it else { names.add(ln); names.size - 1 } } }
            for (t in 0 until p.triangleCount) { for (j in 0..2) tri.add(p.tri[3 * t + j] + off); lay.add(lmap[p.lay[t]]) }
        }
        return Surf(name, xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), tri.toIntArray(), lay.toIntArray(), names.ifEmpty { listOf("ARAZİ") })
    }

    /** .pxs metin biçimi: "PXS 1", ad, katmanlar, köşe ve üçgen satırları. */
    fun write(s: Surf, f: File) {
        f.parentFile?.mkdirs()
        f.bufferedWriter(Charsets.UTF_8).use { w ->
            w.write(Tr("PXS 1\n")); w.write(Tr("ad\t{0}\n", (s.name.replace('\n', ' '))))
            w.write(Tr("katman\t{0}\n", (s.layers.joinToString("\t"))))
            w.write(Tr("kose\t{0}\n", s.vertexCount))
            for (i in 0 until s.vertexCount) w.write(String.format(Locale.US, Tr("%.4f %.4f %.4f\n"), s.x[i], s.y[i], s.z[i]))
            w.write(Tr("ucgen\t{0}\n", s.triangleCount))
            for (t in 0 until s.triangleCount) w.write("${s.tri[3 * t]} ${s.tri[3 * t + 1]} ${s.tri[3 * t + 2]} ${s.lay[t]}\n")
        }
    }

    fun read(f: File): Surf? = runCatching {
        f.bufferedReader(Charsets.UTF_8).use { r ->
            if (r.readLine()?.startsWith("PXS") != true) return null
            val name = r.readLine().substringAfter('\t')
            val layers = r.readLine().substringAfter('\t').split('\t')
            val nv = r.readLine().substringAfter('\t').trim().toInt()
            val x = DoubleArray(nv); val y = DoubleArray(nv); val z = DoubleArray(nv)
            for (i in 0 until nv) { val p = r.readLine().split(' '); x[i] = p[0].toDouble(); y[i] = p[1].toDouble(); z[i] = p[2].toDouble() }
            val nt = r.readLine().substringAfter('\t').trim().toInt()
            val tri = IntArray(nt * 3); val lay = IntArray(nt)
            for (t in 0 until nt) { val p = r.readLine().split(' '); tri[3 * t] = p[0].toInt(); tri[3 * t + 1] = p[1].toInt(); tri[3 * t + 2] = p[2].toInt(); lay[t] = p.getOrNull(3)?.toInt() ?: 0 }
            Surf(name, x, y, z, tri, lay, layers)
        }
    }.getOrNull()

    /**
     * DXF varlıkları (3DFACE): katman adı "[prefix][yüzey] [katman]"; renk katmana göre. Ekranda çizgi ve 3B'de
     * arazi modeli olarak görünür. Çıktı yalnızca "0 3DFACE …" kayıtlarıdır (ENTITIES bölümü çağırana ait).
     */
    fun dxfFaces(s: Surf, prefix: String, sb: StringBuilder) {
        val colors = intArrayOf(8, 3, 2, 5, 1, 4, 6, 30, 140, 210)
        for (t in 0 until s.triangleCount) {
            val ln = (prefix + s.name + if (s.layers.size > 1) " " + s.layers[s.lay[t]] else "").replace('\n', ' ')
            val col = when (s.layers[s.lay[t]].uppercase(Locale("tr"))) {
                "PLATFORM", "YOL" -> 4; "ŞEV_KAZI" -> 30; "ŞEV_DOLGU" -> 5; "ARAZİ" -> 8; else -> colors[s.lay[t] % colors.size]
            }
            sb.append("0\n3DFACE\n8\n").append(ln).append("\n62\n").append(col).append('\n')
            val a = s.tri[3 * t]; val b = s.tri[3 * t + 1]; val c = s.tri[3 * t + 2]
            for ((k, v) in intArrayOf(a, b, c, c).withIndex()) {
                sb.append(10 + k).append('\n').append(fmt(s.x[v])).append('\n')
                sb.append(20 + k).append('\n').append(fmt(s.y[v])).append('\n')
                sb.append(30 + k).append('\n').append(fmt(s.z[v])).append('\n')
            }
        }
    }

    private fun fmt(v: Double) = String.format(Locale.US, "%.4f", v)

    /** Tam DXF dosyası (paylaşım için). */
    fun dxf(s: Surf): String {
        val sb = StringBuilder("0\nSECTION\n2\nENTITIES\n")
        dxfFaces(s, "", sb)
        sb.append("0\nENDSEC\n0\nEOF\n")
        return sb.toString()
    }
}

/** Geometri yardımcıları. */
object Geom {
    fun inPoly(p: DoubleArray, x: Double, y: Double): Boolean {
        var c = false; val n = p.size / 2; var j = n - 1
        for (i in 0 until n) {
            val xi = p[2 * i]; val yi = p[2 * i + 1]; val xj = p[2 * j]; val yj = p[2 * j + 1]
            if ((yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) c = !c
            j = i
        }
        return c
    }

    fun segDist(x: Double, y: Double, ax: Double, ay: Double, bx: Double, by: Double): Double {
        val dx = bx - ax; val dy = by - ay; val l2 = dx * dx + dy * dy
        val t = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
        return hypot(x - ax - t * dx, y - ay - t * dy)
    }

    /** Çokgen sınırına uzaklık. */
    fun polyDist(p: DoubleArray, x: Double, y: Double): Double {
        val n = p.size / 2; var d = Double.MAX_VALUE
        for (i in 0 until n) { val j = (i + 1) % n; d = min(d, segDist(x, y, p[2 * i], p[2 * i + 1], p[2 * j], p[2 * j + 1])) }
        return d
    }

    fun area(p: DoubleArray): Double {
        var s = 0.0; val n = p.size / 2
        for (i in 0 until n) { val j = (i + 1) % n; s += p[2 * i] * p[2 * j + 1] - p[2 * j] * p[2 * i + 1] }
        return s / 2
    }

    /** Kapalı çokgeni [step] aralıkla sıklaştırır (köşeler korunur). */
    fun densify(p: DoubleArray, step: Double, closed: Boolean): DoubleArray {
        val out = ArrayList<Double>(); val n = p.size / 2
        val segs = if (closed) n else n - 1
        for (i in 0 until segs) {
            val j = (i + 1) % n
            val ax = p[2 * i]; val ay = p[2 * i + 1]; val bx = p[2 * j]; val by = p[2 * j + 1]
            val k = max(1, ceil(hypot(bx - ax, by - ay) / step).toInt())
            for (q in 0 until k) { out.add(ax + (bx - ax) * q / k); out.add(ay + (by - ay) * q / k) }
        }
        if (!closed) { out.add(p[2 * n - 2]); out.add(p[2 * n - 1]) }
        return out.toDoubleArray()
    }
}
