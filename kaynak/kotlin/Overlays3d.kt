package com.pega.sahacad

import kotlin.math.max

/** 3B görüntüleyici üst katmanları: analiz sonuçlarını renkli çizgi / nokta listelerine çevirir. */
object Overlays3d {
    private fun rgba(c: Int, a: Float = 1f) = floatArrayOf((c shr 16 and 0xFF) / 255f, (c shr 8 and 0xFF) / 255f, (c and 0xFF) / 255f, a)

    private class Acc { val p = ArrayList<Double>(); val c = ArrayList<Float>()
        fun v(x: Double, y: Double, z: Double, col: FloatArray) { p.add(x); p.add(y); p.add(z); col.forEach { c.add(it) } }
        fun lines(w: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), true, w)
        fun points(s: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), false, pointSize = s) }

    /** Eşyükselti: ince eğriler yarı saydam koyu, ana eğriler kalın. */
    fun contours(t: TinModel, c: TinAnalysis.Contours, light: Boolean = false): List<TinGlView.Overlay> {
        val minor = Acc(); val major = Acc()
        val cMin = if (light) rgba(0x1B1F23, 0.35f) else rgba(0x15181B, 0.55f)
        val cMaj = if (light) rgba(0x1B1F23, 0.8f) else rgba(0x101214, 0.9f)
        for ((i, l) in c.lines.withIndex()) {
            val a = if (c.major[i]) major else minor; val col = if (c.major[i]) cMaj else cMin
            val z = c.levels[i]
            for (k in 0 until l.size / 2 - 1) { a.v(l[2 * k], l[2 * k + 1], z, col); a.v(l[2 * k + 2], l[2 * k + 3], z, col) }
        }
        return listOf(minor.lines(1.5f), major.lines(3f))
    }

    /** Su akışı: yüzeye oturan oklar (açık mavi), çukurlar (koyu mavi nokta). */
    fun flow(t: TinModel, f: TinAnalysis.Flow): List<TinGlView.Overlay> {
        val ar = Acc(); val col = rgba(0x7CC4F8, 0.95f)
        val ext = max(t.maxX - t.minX, t.maxY - t.minY)
        val len = ext / 70
        for (i in f.x.indices) {
            val x0 = f.x[i] - f.ux[i] * len / 2; val y0 = f.y[i] - f.uy[i] * len / 2
            val x1 = f.x[i] + f.ux[i] * len / 2; val y1 = f.y[i] + f.uy[i] * len / 2
            val z0 = t.zAt(x0, y0).takeIf { !it.isNaN() } ?: f.z[i]; val z1 = t.zAt(x1, y1).takeIf { !it.isNaN() } ?: f.z[i]
            ar.v(x0, y0, z0, col); ar.v(x1, y1, z1, col)
            // ok başı
            val hx = -f.ux[i] * len * 0.35; val hy = -f.uy[i] * len * 0.35
            for (s in intArrayOf(1, -1)) {
                val rx = hx * 0.82 - s * hy * 0.57; val ry = hy * 0.82 + s * hx * 0.57
                ar.v(x1, y1, z1, col); ar.v(x1 + rx, y1 + ry, z1, col)
            }
        }
        val sk = Acc(); val sc = rgba(0x1E5AA8)
        for (k in 0 until f.sinks.size / 3) sk.v(f.sinks[3 * k], f.sinks[3 * k + 1], f.sinks[3 * k + 2], sc)
        return listOf(ar.lines(2.5f), sk.points(22f))
    }

    /** Oturtulmuş çizim: katman rengiyle (koyu zeminde okunurluk için biraz açılır). */
    fun drape(lines: List<Pair<DoubleArray, Int>>): List<TinGlView.Overlay> {
        val a = Acc()
        for ((l, color) in lines) {
            val col = rgba(color, 0.95f)
            for (k in 0 until l.size / 3 - 1) {
                a.v(l[3 * k], l[3 * k + 1], l[3 * k + 2], col); a.v(l[3 * k + 3], l[3 * k + 4], l[3 * k + 5], col)
            }
        }
        return listOf(a.lines(2f))
    }

    /** Ölçüm–model karşılaştırması: modeldeki noktadan ölçülen kota çizgi; renk farka göre. */
    fun checks(c: List<TinAnalysis.Check>, tol: Double = 0.03, exaggerate: Double = 1.0): List<TinGlView.Overlay> {
        val ln = Acc(); val pt = Acc()
        for (k in c) {
            val col = when { kotlin.math.abs(k.dz) <= tol -> rgba(0x3DDB85); k.dz > 0 -> rgba(0xF5A623); else -> rgba(0x7CC4F8) }
            ln.v(k.x, k.y, k.model, col); ln.v(k.x, k.y, k.h, col)
            pt.v(k.x, k.y, k.h, col)
        }
        return listOf(ln.lines(3f), pt.points(16f))
    }

    /** Kesit hattı ve enkesitler (pembe), yüzeye oturtulmuş. */
    fun section(t: TinModel, path: DoubleArray, crossHalf: Double, crossStep: Double): List<TinGlView.Overlay> {
        val a = Acc(); val col = rgba(0xF472B6)
        val pr = TinAnalysis.profile(t, path)
        for (k in 0 until pr.d.size - 1) {
            if (pr.z[k].isNaN() || pr.z[k + 1].isNaN()) continue
            a.v(pr.x[k], pr.y[k], pr.z[k], col); a.v(pr.x[k + 1], pr.y[k + 1], pr.z[k + 1], col)
        }
        val b = Acc(); val c2 = rgba(0xF472B6, 0.6f)
        if (crossStep > 0 && crossHalf > 0) {
            var s = 0.0
            while (s <= pr.length + 1e-6) {
                val cs = TinAnalysis.crossSection(t, path, s, crossHalf)
                for (k in 0 until cs.d.size - 1) {
                    if (cs.z[k].isNaN() || cs.z[k + 1].isNaN()) continue
                    b.v(cs.x[k], cs.y[k], cs.z[k], c2); b.v(cs.x[k + 1], cs.y[k + 1], cs.z[k + 1], c2)
                }
                s += crossStep
            }
        }
        return listOf(a.lines(4f), b.lines(2f))
    }
}
