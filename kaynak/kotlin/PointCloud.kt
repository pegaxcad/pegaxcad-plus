package com.pega.sahacad

import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Nokta bulutu için düzenli ızgara indeksi (Android'den bağımsız).
 * Ekranda görünen dikdörtgene düşen hücreler dışındaki noktalar hiç dolaşılmaz; böylece kare başına maliyet
 * toplam nokta sayısından değil, ekrandaki nokta sayısından belirlenir.
 *
 * @param xy x, y çiftleri (dünya koordinatı)
 */
class PointCloud(private val xy: DoubleArray) {
    val size = xy.size / 2
    private val x0: Double; private val y0: Double; private val cell: Double
    private val gw: Int; private val gh: Int
    private val start: IntArray
    /** hücreye göre sıralı nokta indisleri */
    val order: IntArray

    init {
        var ax = Double.MAX_VALUE; var bx = -Double.MAX_VALUE; var ay = Double.MAX_VALUE; var by = -Double.MAX_VALUE
        for (i in 0 until size) {
            val x = xy[2 * i]; val y = xy[2 * i + 1]
            if (x.isNaN() || y.isNaN()) continue
            ax = min(ax, x); bx = max(bx, x); ay = min(ay, y); by = max(by, y)
        }
        if (ax > bx) { ax = 0.0; bx = 1.0; ay = 0.0; by = 1.0 }
        x0 = ax; y0 = ay
        // hücre başına ortalama ~8 nokta, ızgara en çok 1024 × 1024
        val area = max((bx - ax) * (by - ay), 1e-6)
        cell = max(sqrt(area * 8 / max(size, 1)), max(bx - ax, by - ay) / 1024).coerceAtLeast(1e-6)
        gw = ((bx - ax) / cell).toInt() + 1; gh = ((by - ay) / cell).toInt() + 1
        val cnt = IntArray(gw * gh + 1)
        val cellOf = IntArray(size)
        for (i in 0 until size) {
            val x = xy[2 * i]; val y = xy[2 * i + 1]
            if (x.isNaN() || y.isNaN()) { cellOf[i] = -1; continue }
            val c = ((y - y0) / cell).toInt().coerceIn(0, gh - 1) * gw + ((x - x0) / cell).toInt().coerceIn(0, gw - 1)
            cellOf[i] = c; cnt[c + 1]++
        }
        for (i in 1..gw * gh) cnt[i] += cnt[i - 1]
        start = cnt.copyOf()
        val fill = cnt.copyOf()
        order = IntArray(cnt[gw * gh])
        for (i in 0 until size) { val c = cellOf[i]; if (c >= 0) order[fill[c]++] = i }
    }

    /** Dikdörtgene düşen hücrelerdeki noktaları verir (hücre sınırındaki birkaç nokta dışarıda olabilir). */
    inline fun forEachIn(minX: Double, minY: Double, maxX: Double, maxY: Double, f: (Int) -> Unit) {
        val r = cells(minX, minY, maxX, maxY) ?: return
        for (cy in r[1]..r[3]) {
            val a = cellStart(cy * gwPublic + r[0]); val b = cellStart(cy * gwPublic + r[2] + 1)
            for (k in a until b) f(order[k])
        }
    }

    val gwPublic get() = gw
    fun cellStart(c: Int) = start[c]

    /** Görünen hücre aralığı [cx0, cy0, cx1, cy1]; kesişme yoksa null. */
    fun cells(minX: Double, minY: Double, maxX: Double, maxY: Double): IntArray? {
        if (size == 0) return null
        val cx0 = ((minX - x0) / cell).toInt(); val cx1 = ((maxX - x0) / cell).toInt()
        val cy0 = ((minY - y0) / cell).toInt(); val cy1 = ((maxY - y0) / cell).toInt()
        if (cx1 < 0 || cy1 < 0 || cx0 >= gw || cy0 >= gh) return null
        return intArrayOf(cx0.coerceIn(0, gw - 1), cy0.coerceIn(0, gh - 1), cx1.coerceIn(0, gw - 1), cy1.coerceIn(0, gh - 1))
    }
}


/** İlkel long kümesi (açık adresleme): kutulanmış HashSet<Long>'dan kat kat hızlı; hücre işaretlemede kullanılır. */
class LongSet(expected: Int) {
    private var cap = Integer.highestOneBit(maxOf(16, expected * 2) - 1) shl 1
    private var keys = LongArray(cap); private var used = BooleanArray(cap); var size = 0; private set
    private fun mix(k: Long): Int { var h = k * -0x61c8864680b583ebL; h = h xor (h ushr 29); return h.toInt() }
    /** Ekler; zaten varsa false. */
    fun add(k: Long): Boolean {
        if (size * 2 >= cap) grow()
        var i = mix(k) and (cap - 1)
        while (used[i]) { if (keys[i] == k) return false; i = (i + 1) and (cap - 1) }
        used[i] = true; keys[i] = k; size++; return true
    }
    operator fun contains(k: Long): Boolean {
        var i = mix(k) and (cap - 1)
        while (used[i]) { if (keys[i] == k) return true; i = (i + 1) and (cap - 1) }
        return false
    }
    private fun grow() {
        val ok = keys; val ou = used; cap *= 2; keys = LongArray(cap); used = BooleanArray(cap); size = 0
        for (j in ok.indices) if (ou[j]) add(ok[j])
    }
}
