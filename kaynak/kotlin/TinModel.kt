package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Üçgen arazi modeli (TIN). Android'den bağımsız.
 *
 * Köşeler milimetre hassasiyetinde birleştirilir (ortak köşeli bağlantılı yüzey). Koordinatlar çizimin
 * başlangıç noktasına göre (float hassasiyeti için) saklanır; kot gerçek değerdir.
 * Nokta bulma: düzenli ızgara indeksi (hücre başına üçgen listesi) → [zAt] ve [triangleAt] anında yanıt verir.
 */
class TinModel private constructor(
    val originX: Double, val originY: Double,
    /** köşe x, y (başlangıca göre) */
    val vx: DoubleArray, val vy: DoubleArray,
    /** köşe kotu */
    val vz: DoubleArray,
    /** üçgen köşe indisleri (3'er) */
    val tri: IntArray,
    /** üçgenin kaynak katmanı (çizimdeki katman indisi) */
    val triLayer: IntArray
) {
    val vertexCount get() = vx.size
    val triangleCount get() = tri.size / 3
    val minZ: Double; val maxZ: Double
    val minX: Double; val maxX: Double; val minY: Double; val maxY: Double

    // ızgara indeksi
    private val gx0: Double; private val gy0: Double; private val cell: Double
    private val gw: Int; private val gh: Int
    private val cellStart: IntArray; private val cellTris: IntArray

    init {
        var z0 = Double.MAX_VALUE; var z1 = -Double.MAX_VALUE
        var x0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (i in vx.indices) {
            z0 = min(z0, vz[i]); z1 = max(z1, vz[i])
            x0 = min(x0, vx[i]); x1 = max(x1, vx[i]); y0 = min(y0, vy[i]); y1 = max(y1, vy[i])
        }
        minZ = z0; maxZ = z1; minX = x0 + originX; maxX = x1 + originX; minY = y0 + originY; maxY = y1 + originY
        // hücre boyu: ortalama hücrede ~2 üçgen
        val area = max((x1 - x0) * (y1 - y0), 1e-6)
        cell = max(sqrt(area / max(triangleCount / 2, 1)), 1e-3)
        gx0 = x0; gy0 = y0
        gw = ((x1 - x0) / cell).toInt().coerceIn(0, 4095) + 1
        gh = ((y1 - y0) / cell).toInt().coerceIn(0, 4095) + 1
        val count = IntArray(gw * gh + 1)
        fun span(t: Int, f: (Int) -> Unit) {
            val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
            val cx0 = ((min(vx[a], min(vx[b], vx[c])) - gx0) / cell).toInt().coerceIn(0, gw - 1)
            val cx1 = ((max(vx[a], max(vx[b], vx[c])) - gx0) / cell).toInt().coerceIn(0, gw - 1)
            val cy0 = ((min(vy[a], min(vy[b], vy[c])) - gy0) / cell).toInt().coerceIn(0, gh - 1)
            val cy1 = ((max(vy[a], max(vy[b], vy[c])) - gy0) / cell).toInt().coerceIn(0, gh - 1)
            for (cy in cy0..cy1) for (cx in cx0..cx1) f(cy * gw + cx)
        }
        for (t in 0 until triangleCount) span(t) { count[it + 1]++ }
        for (i in 1..gw * gh) count[i] += count[i - 1]
        cellStart = count.copyOf()
        val fill = count.copyOf()
        cellTris = IntArray(count[gw * gh])
        for (t in 0 until triangleCount) span(t) { cellTris[fill[it]++] = t }
    }

    /** (x, y) noktasını içeren üçgen; yoksa −1. Koordinatlar gerçek (dünya) değerlerdir. */
    fun triangleAt(x: Double, y: Double): Int {
        val lx = x - originX; val ly = y - originY
        val cx = floor((lx - gx0) / cell).toInt(); val cy = floor((ly - gy0) / cell).toInt()
        if (cx < 0 || cy < 0 || cx >= gw || cy >= gh) return -1
        val c = cy * gw + cx
        for (k in cellStart[c] until cellStart[c + 1]) {
            val t = cellTris[k]
            if (bary(t, lx, ly) != null) return t
        }
        return -1
    }

    /** (x, y) noktasındaki model kotu (üçgen içinde düzlemsel enterpolasyon); model dışındaysa NaN. */
    fun zAt(x: Double, y: Double): Double {
        val t = triangleAt(x, y)
        if (t < 0) return Double.NaN
        val w = bary(t, x - originX, y - originY) ?: return Double.NaN
        return w[0] * vz[tri[3 * t]] + w[1] * vz[tri[3 * t + 1]] + w[2] * vz[tri[3 * t + 2]]
    }

    /** Üçgenin eğimi (yüzde) ve bakı yönü (grad, kuzeyden saat yönünde). */
    fun slopeAt(t: Int): DoubleArray {
        val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
        val ux = vx[b] - vx[a]; val uy = vy[b] - vy[a]; val uz = vz[b] - vz[a]
        val wx = vx[c] - vx[a]; val wy = vy[c] - vy[a]; val wz = vz[c] - vz[a]
        var nx = uy * wz - uz * wy; var ny = uz * wx - ux * wz; var nz = ux * wy - uy * wx
        if (nz < 0) { nx = -nx; ny = -ny; nz = -nz }
        if (nz < 1e-12) return doubleArrayOf(Double.NaN, Double.NaN)
        val gx = -nx / nz; val gy = -ny / nz                     // dz/dx, dz/dy
        val slope = sqrt(gx * gx + gy * gy) * 100
        // bakı: yüzeyin aşağı baktığı yön
        var az = Math.toDegrees(kotlin.math.atan2(-gx, -gy)) * 400 / 360
        if (az < 0) az += 400.0
        return doubleArrayOf(slope, az)
    }

    private fun bary(t: Int, x: Double, y: Double): DoubleArray? {
        val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
        val x1 = vx[a]; val y1 = vy[a]; val x2 = vx[b]; val y2 = vy[b]; val x3 = vx[c]; val y3 = vy[c]
        val det = (y2 - y3) * (x1 - x3) + (x3 - x2) * (y1 - y3)
        if (abs(det) < 1e-12) return null
        val l1 = ((y2 - y3) * (x - x3) + (x3 - x2) * (y - y3)) / det
        val l2 = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det
        val l3 = 1 - l1 - l2
        val e = -1e-9
        return if (l1 >= e && l2 >= e && l3 >= e) doubleArrayOf(l1, l2, l3) else null
    }

    /** Köşe normalleri (alanla ağırlıklı ortalama; pürüzsüz gölgelendirme). zScale: yükseklik abartısı. */
    fun vertexNormals(zScale: Double, tris: IntArray = tri): FloatArray {
        val n = FloatArray(vertexCount * 3)
        for (t in 0 until tris.size / 3) {
            val a = tris[3 * t]; val b = tris[3 * t + 1]; val c = tris[3 * t + 2]
            val ux = vx[b] - vx[a]; val uy = vy[b] - vy[a]; val uz = (vz[b] - vz[a]) * zScale
            val wx = vx[c] - vx[a]; val wy = vy[c] - vy[a]; val wz = (vz[c] - vz[a]) * zScale
            var nx = uy * wz - uz * wy; var ny = uz * wx - ux * wz; var nz = ux * wy - uy * wx
            if (nz < 0) { nx = -nx; ny = -ny; nz = -nz }
            for (v in intArrayOf(a, b, c)) { n[3 * v] += nx.toFloat(); n[3 * v + 1] += ny.toFloat(); n[3 * v + 2] += nz.toFloat() }
        }
        for (v in 0 until vertexCount) {
            val l = sqrt(n[3 * v] * n[3 * v] + n[3 * v + 1] * n[3 * v + 1] + n[3 * v + 2] * n[3 * v + 2]).takeIf { it > 1e-12f } ?: 1f
            n[3 * v] /= l; n[3 * v + 1] /= l; n[3 * v + 2] /= l
        }
        return n
    }

    /** Benzersiz kenarlar (tel kafes için): köşe indisi çiftleri. */
    fun edges(tris: IntArray = tri): IntArray {
        val nt = tris.size / 3
        val seen = HashSet<Long>(nt * 2)
        val out = ArrayList<Int>(nt * 3)
        for (t in 0 until nt) for (k in 0 until 3) {
            val a = tris[3 * t + k]; val b = tris[3 * t + (k + 1) % 3]
            val key = if (a < b) (a.toLong() shl 32) or b.toLong() else (b.toLong() shl 32) or a.toLong()
            if (seen.add(key)) { out.add(a); out.add(b) }
        }
        return out.toIntArray()
    }

    /** Seçilen katmanlardaki üçgenler (köşe indisleri); vis null ise hepsi. */
    fun trianglesOf(vis: BooleanArray?): IntArray {
        if (vis == null) return tri
        val out = IntArray(tri.size); var k = 0
        for (t in 0 until triangleCount) {
            val l = triLayer[t]
            if (l < 0 || l >= vis.size || vis[l]) { out[k++] = tri[3 * t]; out[k++] = tri[3 * t + 1]; out[k++] = tri[3 * t + 2] }
        }
        return out.copyOf(k)
    }

    /** Katman başına üçgen sayısı (katman indisi → sayı). */
    fun layerCounts(): Map<Int, Int> {
        val m = HashMap<Int, Int>()
        for (l in triLayer) m[l] = (m[l] ?: 0) + 1
        return m
    }

    /** Yüzey alanı (2B izdüşüm) — bilgi için. */
    fun planArea(): Double {
        var s = 0.0
        for (t in 0 until triangleCount) {
            val a = tri[3 * t]; val b = tri[3 * t + 1]; val c = tri[3 * t + 2]
            s += abs((vx[b] - vx[a]) * (vy[c] - vy[a]) - (vx[c] - vx[a]) * (vy[b] - vy[a])) / 2
        }
        return s
    }

    /** Okuma sırasında üçgenleri toplayan yardımcı. */
    class Builder {
        private var ox = Double.NaN; private var oy = Double.NaN
        private val xs = DoubleList(); private val ys = DoubleList(); private val zs = DoubleList()
        private val idx = HashMap<Long, Int>()
        private val tris = IntList(); private val lays = IntList()
        val size get() = tris.size / 3

        private fun vertex(x: Double, y: Double, z: Double): Int {
            if (ox.isNaN()) { ox = floor(x); oy = floor(y) }
            val lx = x - ox; val ly = y - oy
            // anahtar kotu da içerir: aynı X/Y'de farklı kotlu iki yüzey (mevcut zemin + proje) birbirini ezmesin
            val key = ((Math.round(lx * 1000) shl 32) xor (Math.round(ly * 1000) and 0xffffffffL)) * 31 + Math.round(z * 1000)
            idx[key]?.let { return it }
            val i = xs.size
            xs.add(lx); ys.add(ly); zs.add(z)
            idx[key] = i
            return i
        }

        /** Üçgen ekler (dünya koordinatı + kot). Dejenere (sıfır alanlı) üçgenler atlanır. */
        fun add(x1: Double, y1: Double, z1: Double, x2: Double, y2: Double, z2: Double, x3: Double, y3: Double, z3: Double, layer: Int) {
            if (!(x1.isFinite() && y1.isFinite() && z1.isFinite() && x2.isFinite() && y2.isFinite() && z2.isFinite() &&
                    x3.isFinite() && y3.isFinite() && z3.isFinite())) return
            val a = vertex(x1, y1, z1); val b = vertex(x2, y2, z2); val c = vertex(x3, y3, z3)
            if (a == b || b == c || a == c) return
            val ar = (xs[b] - xs[a]) * (ys[c] - ys[a]) - (xs[c] - xs[a]) * (ys[b] - ys[a])
            if (abs(ar) < 1e-9) return
            tris.add(a); tris.add(b); tris.add(c); lays.add(layer)
            if (size > MAX_TRIANGLES) throw IllegalStateException(Tr("üçgen sınırı"))
        }

        /** Model; üçgen yoksa ya da bütün kotlar sıfırsa (düz yüzey, arazi değil) null. */
        fun build(): TinModel? {
            if (size == 0) return null
            var allZero = true
            for (i in 0 until zs.size) if (abs(zs[i]) > 1e-9) { allZero = false; break }
            if (allZero) return null
            return TinModel(ox, oy, xs.toArray(), ys.toArray(), zs.toArray(), tris.toArray(), lays.toArray())
        }
    }

    private class DoubleList { var data = DoubleArray(1024); var size = 0
        fun add(v: Double) { if (size == data.size) data = data.copyOf(size * 2); data[size++] = v }
        operator fun get(i: Int) = data[i]
        fun toArray() = data.copyOf(size) }
    private class IntList { var data = IntArray(1024); var size = 0
        fun add(v: Int) { if (size == data.size) data = data.copyOf(size * 2); data[size++] = v }
        fun toArray() = data.copyOf(size) }

    companion object {
        /** Önbellekten yeniden kurma. */
        fun restore(ox: Double, oy: Double, vx: DoubleArray, vy: DoubleArray, vz: DoubleArray, tri: IntArray, lay: IntArray) = TinModel(ox, oy, vx, vy, vz, tri, lay)
        /** Bellek sınırı: 2 milyon üçgen (≈ 100 MB'ın altında). */
        const val MAX_TRIANGLES = 2_000_000
    }
}
