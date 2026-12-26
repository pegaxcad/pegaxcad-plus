package com.pega.sahacad

import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sqrt

/**
 * Hat üzerinde serbest seçim ("kaydırma cetveli"): bir çizgi ya da yay boyunca kaydırılabilen hedef.
 * pts: dünya koordinatında köşeler (x0,y0,x1,y1…), cum: A ucundan birikimli uzunluk.
 */
class Slide(val pts: DoubleArray, val layer: String?) {
    val n = pts.size / 2
    val cum = DoubleArray(n).also { c -> for (i in 1 until n) c[i] = c[i - 1] + hypot(pts[2 * i] - pts[2 * i - 2], pts[2 * i + 1] - pts[2 * i - 1]) }
    val length get() = cum[n - 1]
    var t = 0.0
    val closed get() = n > 2 && hypot(pts[0] - pts[2 * n - 2], pts[1] - pts[2 * n - 1]) < 1e-6
    fun at(tt: Double): DoubleArray {
        val v = tt.coerceIn(0.0, length)
        var i = 1
        while (i < n - 1 && cum[i] < v) i++
        val seg = cum[i] - cum[i - 1]
        val f = if (seg > 0) (v - cum[i - 1]) / seg else 0.0
        return doubleArrayOf(pts[2 * i - 2] + (pts[2 * i] - pts[2 * i - 2]) * f, pts[2 * i - 1] + (pts[2 * i + 1] - pts[2 * i - 1]) * f)
    }
    /** Dik öteleme (m): hattın A→B yönüne göre sağ artı, sol eksi. */
    var offset = 0.0
    /** A ucunun kilometresi (m); ekranda km = km0 + t. */
    var km0 = 0.0
    /** Km aralıklı aplikasyon adımı (m); 0 = yok (±1 m / ±10 cm düğmeleri). */
    var step = 0.0
    /** Konumu izle: hedef, konumun hat üzerindeki dik izdüşümü (+ öteleme) olur. */
    var follow = false

    /** Noktanın hatta göre konumu: (A'dan uzaklık, işaretli dik uzaklık: sağ +, sol −). */
    fun stationOffset(x: Double, y: Double): DoubleArray {
        val t = project(x, y)
        val p = at(t); val d = dir(t)
        return doubleArrayOf(t, (x - p[0]) * d[1] - (y - p[1]) * d[0])
    }

    /** tt konumundaki birim yön (A→B). */
    fun dir(tt: Double): DoubleArray {
        val v = tt.coerceIn(0.0, length)
        var i = 1
        while (i < n - 1 && cum[i] < v) i++
        val dx = pts[2 * i] - pts[2 * i - 2]; val dy = pts[2 * i + 1] - pts[2 * i - 1]
        val l = hypot(dx, dy)
        return if (l > 0) doubleArrayOf(dx / l, dy / l) else doubleArrayOf(1.0, 0.0)
    }

    /** Aplikasyon hedefi: hat üzerindeki nokta + dik öteleme. */
    fun target(): DoubleArray {
        val p = at(t)
        if (offset == 0.0) return p
        val d = dir(t)
        return doubleArrayOf(p[0] + d[1] * offset, p[1] - d[0] * offset)   // sağ normal = (dy, -dx)
    }

    /** Bir noktanın hat üzerindeki en yakın izdüşümünün A'dan uzaklığı. */
    fun project(x: Double, y: Double): Double {
        var best = Double.MAX_VALUE; var bt = 0.0
        for (i in 1 until n) {
            val ax = pts[2 * i - 2]; val ay = pts[2 * i - 1]; val bx = pts[2 * i]; val by = pts[2 * i + 1]
            val dx = bx - ax; val dy = by - ay; val l2 = dx * dx + dy * dy
            val u = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
            val px = ax + dx * u; val py = ay + dy * u
            val d = hypot(x - px, y - py)
            if (d < best) { best = d; bt = cum[i - 1] + u * sqrt(l2) }
        }
        return bt
    }
}


/** Dokunulan çizgiyi bulup bağlı olduğu hattı (polyline, yay, daire, uç uca çizgiler) kavşağa kadar birleştirir (Android'den bağımsız). */
object SlideChain {
    fun build(d: DxfDrawing, qx: Double, qy: Double, r: Double): Slide? {
        val cand = ArrayList<Int>()
        val oX = d.originX; val oY = d.originY
        d.index.query(qx - oX - r, qy - oY - r, qx - oX + r, qy - oY + r, cand)
        val sg = DoubleArray(4)
        var best = -1; var bestD = r
        for (k in cand) {
            if (!d.layers[d.layerOfSeg(k)].visible) continue
            d.seg(k, sg)
            val dx = sg[2] - sg[0]; val dy = sg[3] - sg[1]; val l2 = dx * dx + dy * dy
            val u = if (l2 > 0) (((qx - sg[0]) * dx + (qy - sg[1]) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
            val dd = hypot(qx - (sg[0] + dx * u), qy - (sg[1] + dy * u))
            if (dd < bestD) { bestD = dd; best = k }
        }
        if (best < 0) return null
        val bucket = d.bucketOf(best)
        // float yerel koordinat: çakışma toleransı çizim büyüklüğüne göre
        val ext = max(max(d.maxX - d.minX, d.maxY - d.minY), 1.0)
        val eps = max(1e-6, ext * 2e-7)
        /**
         * (x,y) ucunu paylaşan, aynı katman+renkteki komşu parçalar: (parça, ortak nokta parçanın başı mı).
         * Yay/daire iç noktalarında tek komşu olur; polyline köşesinde tek komşu varsa hat sürer,
         * birden çok çizgi buluşuyorsa (kavşak) belirsizlik olduğundan durulur.
         */
        fun neighbors(x: Double, y: Double, exclude: Set<Int>): List<Pair<Int, Boolean>> {
            val c = ArrayList<Int>()
            d.index.query(x - oX - eps, y - oY - eps, x - oX + eps, y - oY + eps, c)
            val t = DoubleArray(4)
            val out = ArrayList<Pair<Int, Boolean>>()
            for (k in c) {
                if (k in exclude || d.bucketOf(k) !== bucket) continue
                d.seg(k, t)
                if (hypot(t[0] - x, t[1] - y) <= eps) out.add(k to true)
                else if (hypot(t[2] - x, t[3] - y) <= eps) out.add(k to false)
            }
            return out
        }
        val f0 = d.seg(best, sg)
        val a0x = sg[0]; val a0y = sg[1]; val b0x = sg[2]; val b0y = sg[3]
        val used = hashSetOf(best)
        fun walk(sx: Double, sy: Double, stopX: Double, stopY: Double): ArrayList<Double> {
            val out = ArrayList<Double>()
            var x = sx; var y = sy; var guard = 0
            val t = DoubleArray(4)
            while (guard++ < 200000) {
                if (out.isNotEmpty() && hypot(x - stopX, y - stopY) <= eps) break   // döngü kapandı (daire, kapalı polyline)
                val nb = neighbors(x, y, used)
                if (nb.size != 1) break                                            // uç ya da kavşak
                val (k, head) = nb[0]
                used.add(k)
                d.seg(k, t)
                if (head) { x = t[2]; y = t[3] } else { x = t[0]; y = t[1] }
                out.add(x); out.add(y)
            }
            return out
        }
        val fwd = walk(b0x, b0y, a0x, a0y)
        val closedLoop = fwd.size >= 2 && hypot(fwd[fwd.size - 2] - a0x, fwd[fwd.size - 1] - a0y) <= eps
        val back = if (closedLoop) ArrayList() else walk(a0x, a0y, b0x, b0y)
        val pts = ArrayList<Double>(back.size + fwd.size + 4)
        var i = back.size - 2
        while (i >= 0) { pts.add(back[i]); pts.add(back[i + 1]); i -= 2 }
        pts.add(a0x); pts.add(a0y); pts.add(b0x); pts.add(b0y)
        pts.addAll(fwd)
        val sl = Slide(pts.toDoubleArray(), d.layers[bucket.layer].name)
        sl.t = sl.project(qx, qy)
        return sl
    }
}
