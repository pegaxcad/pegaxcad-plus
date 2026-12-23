package com.pega.sahacad

import kotlin.math.abs

/**
 * Basit çokgen üçgenleme (kulak kırpma). Android'den bağımsız.
 * Girdi: x,y çiftleri (kapanış noktası tekrarlanmış olabilir). Çıktı: üçgen köşe indisleri.
 * Kendisini kesen ya da çok büyük çokgenlerde yelpaze (fan) üçgenlemesine düşer.
 */
object Triangulate {
    fun earClip(xy: DoubleArray, maxVerts: Int = 6000): IntArray {
        var n = xy.size / 2
        if (n >= 2 && xy[0] == xy[2 * n - 2] && xy[1] == xy[2 * n - 1]) n--      // kapanışı at
        if (n < 3) return IntArray(0)
        // ardışık çakışık noktaları ayıkla
        val idx = ArrayList<Int>(n)
        for (i in 0 until n) {
            if (idx.isNotEmpty()) { val p = idx.last(); if (abs(xy[2 * p] - xy[2 * i]) < 1e-9 && abs(xy[2 * p + 1] - xy[2 * i + 1]) < 1e-9) continue }
            idx.add(i)
        }
        if (idx.size >= 2 && abs(xy[2 * idx.first()] - xy[2 * idx.last()]) < 1e-9 && abs(xy[2 * idx.first() + 1] - xy[2 * idx.last() + 1]) < 1e-9) idx.removeAt(idx.size - 1)
        n = idx.size
        if (n < 3) return IntArray(0)
        if (n > maxVerts) return fan(idx)
        // yön: saat tersi olsun
        var area = 0.0
        for (k in 0 until n) { val a = idx[k]; val b = idx[(k + 1) % n]; area += xy[2 * a] * xy[2 * b + 1] - xy[2 * b] * xy[2 * a + 1] }
        if (area < 0) idx.reverse()
        val out = ArrayList<Int>((n - 2) * 3)
        val v = ArrayList(idx)
        var i = 0
        var sinceEar = 0
        while (v.size > 3) {
            val m = v.size
            val ia = v[(i + m - 1) % m]; val ib = v[i % m]; val ic = v[(i + 1) % m]
            val ax = xy[2 * ia]; val ay = xy[2 * ia + 1]; val bx = xy[2 * ib]; val by = xy[2 * ib + 1]; val cx = xy[2 * ic]; val cy = xy[2 * ic + 1]
            val cr = cross(ax, ay, bx, by, cx, cy)
            if (abs(cr) < 1e-12 * (1 + abs(ax) + abs(ay))) {
                // doğrusal / sıfır alanlı köşe (köprü uçları): üçgen üretmeden çıkar
                v.removeAt(i % m); if (i >= v.size) i = 0; sinceEar = 0; continue
            }
            if (isEar(xy, v, ia, ib, ic)) {
                out.add(ia); out.add(ib); out.add(ic)
                v.removeAt(i % m)
                if (i >= v.size) i = 0
                sinceEar = 0
            } else {
                i = (i + 1) % m
                if (++sinceEar > m) break          // kulak kalmadı (kendini kesen çokgen): taşma yapmadan bırak
            }
        }
        if (v.size == 3) {
            val a = v[0]; val b = v[1]; val c = v[2]
            if (cross(xy[2 * a], xy[2 * a + 1], xy[2 * b], xy[2 * b + 1], xy[2 * c], xy[2 * c + 1]) > 0) { out.add(a); out.add(b); out.add(c) }
        }
        return out.toIntArray()
    }

    private fun fan(v: List<Int>): IntArray {
        val out = IntArray((v.size - 2) * 3)
        for (k in 1 until v.size - 1) { out[3 * (k - 1)] = v[0]; out[3 * (k - 1) + 1] = v[k]; out[3 * (k - 1) + 2] = v[k + 1] }
        return out
    }

    private fun cross(ax: Double, ay: Double, bx: Double, by: Double, cx: Double, cy: Double) = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)

    private fun isEar(xy: DoubleArray, v: List<Int>, a: Int, b: Int, c: Int): Boolean {
        val ax = xy[2 * a]; val ay = xy[2 * a + 1]; val bx = xy[2 * b]; val by = xy[2 * b + 1]; val cx = xy[2 * c]; val cy = xy[2 * c + 1]
        if (cross(ax, ay, bx, by, cx, cy) <= 1e-12) return false             // içbükey köşe
        val eps = 1e-9 * (1 + abs(ax) + abs(ay))
        for (p in v) {
            if (p == a || p == b || p == c) continue
            val px = xy[2 * p]; val py = xy[2 * p + 1]
            // köşelerle çakışan noktalar (köprülü delik) kulağı engellemez
            if ((abs(px - ax) < eps && abs(py - ay) < eps) || (abs(px - bx) < eps && abs(py - by) < eps) || (abs(px - cx) < eps && abs(py - cy) < eps)) continue
            if (cross(ax, ay, bx, by, px, py) > eps && cross(bx, by, cx, cy, px, py) > eps && cross(cx, cy, ax, ay, px, py) > eps) return false
        }
        return true
    }
}
