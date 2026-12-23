package com.pega.sahacad

import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** Taşıma analizinin 3B görünümü: araziye giydirilmiş izler, sorun işaretleri ve hareketli araç. */
object Transport3d {
    private fun rgba(c: Int, a: Float = 1f) = floatArrayOf((c shr 16 and 0xFF) / 255f, (c shr 8 and 0xFF) / 255f, (c and 0xFF) / 255f, a)

    private class Acc { val p = ArrayList<Double>(); val c = ArrayList<Float>()
        fun v(x: Double, y: Double, z: Double, col: FloatArray) { p.add(x); p.add(y); p.add(z); col.forEach { c.add(it) } }
        fun lines(w: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), true, w)
        fun points(s: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), false, pointSize = s) }

    const val C_ROUTE = 0xF2F4F6; const val C_WHEEL = 0xF5B83D; const val C_BODY = 0x38BDF8; const val C_LOAD = 0xE5E7EB
    const val C_MARGIN = 0x64748B; const val C_WIDEN = 0xF87171; const val C_OVER = 0xFB923C
    const val C_EDGE = 0x22D3EE; const val C_AXIS = 0x9CA3AF

    /** Halkayı araziye giydirir (kenarlar ≤ 2 m'ye bölünür; model dışı parçalar atlanır). */
    private fun drape(a: Acc, tin: TinModel, xy: DoubleArray, closed: Boolean, col: FloatArray) {
        val n = xy.size / 2; val m = if (closed) n else n - 1
        for (i in 0 until m) {
            val j = (i + 1) % n
            val x0 = xy[2 * i]; val y0 = xy[2 * i + 1]; val x1 = xy[2 * j]; val y1 = xy[2 * j + 1]
            val k = max(1, (hypot(x1 - x0, y1 - y0) / 2.0).toInt())
            var px = x0; var py = y0; var pz = tin.zAt(x0, y0)
            for (s in 1..k) {
                val t = s.toDouble() / k; val qx = x0 + (x1 - x0) * t; val qy = y0 + (y1 - y0) * t; val qz = tin.zAt(qx, qy)
                if (!pz.isNaN() && !qz.isNaN()) { a.v(px, py, pz, col); a.v(qx, qy, qz, col) }
                px = qx; py = qy; pz = qz
            }
        }
    }

    /** Sabit katmanlar: güzergâh, teker / gövde / yük / pay izleri, genişletme ve taşma alanları, sorun direkleri. */
    fun statics(r: Transport.Result, tin: TinModel, ex: Double): List<TinGlView.Overlay> {
        val out = ArrayList<TinGlView.Overlay>()
        fun layer(rings: List<DoubleArray>, c: Int, alpha: Float, w: Float, closed: Boolean = true) {
            val a = Acc(); val col = rgba(c, alpha); for (x in rings) drape(a, tin, x, closed, col); if (a.p.isNotEmpty()) out += a.lines(w)
        }
        layer(r.marginRings, C_MARGIN, 0.8f, 1.5f)
        layer(r.oversailRings, C_OVER, 0.9f, 2.5f)
        layer(r.loadRings, C_LOAD, 0.85f, 2f)
        layer(r.bodyRings, C_BODY, 0.95f, 2f)
        layer(r.wheelRings, C_WHEEL, 1f, 2f)
        layer(r.widenRings, C_WIDEN, 1f, 4f)
        // koridor kenarları ve (otomatik çizgide) kullanıcının ekseni
        r.corridor?.let { c -> val (l, rr) = c.edges(); layer(listOf(l, rr), C_EDGE, 0.95f, 3f, closed = false) }
        if (r.autoLine) r.axis?.let { layer(listOf(it), C_AXIS, 0.7f, 1.5f, closed = false) }
        layer(listOf(DoubleArray(r.route.n * 2) { if (it % 2 == 0) r.route.x[it / 2] else r.route.y[it / 2] }), C_ROUTE, 0.9f, 3f, closed = false)
        // sorun direkleri
        val pin = Acc(); val head = Acc()
        for (s in r.issues) {
            val g = tin.zAt(s.x, s.y); if (g.isNaN()) continue
            val col = if (s.sev >= 2) rgba(0xF87171) else rgba(0xFBBF24)
            pin.v(s.x, s.y, g, col); pin.v(s.x, s.y, g + 6.0 / ex, col); head.v(s.x, s.y, g + 6.0 / ex, col)
        }
        if (pin.p.isNotEmpty()) { out += pin.lines(3f); out += head.points(16f) }
        return out
    }

    // ------------------------------------------------------------------ araç
    private val CAB = rgba(0xF5B83D); private val DARK = rgba(0x2B3036); private val STEEL = rgba(0x6B7280)
    private val TIRE = rgba(0x15181B); private val BLADE = rgba(0xF3F4F6); private val GLASS = rgba(0x7DD3FC)

    private class Mesh(val ex: Double) { val p = ArrayList<Double>(); val c = ArrayList<Float>()
        fun tri(a: DoubleArray, b: DoubleArray, d: DoubleArray, col: FloatArray, sh: Float) {
            for (q in arrayOf(a, b, d)) { p.add(q[0]); p.add(q[1]); p.add(q[2]); c.add(min(1f, col[0] * sh)); c.add(min(1f, col[1] * sh)); c.add(min(1f, col[2] * sh)); c.add(1f) }
        }
        fun quad(a: DoubleArray, b: DoubleArray, d: DoubleArray, e: DoubleArray, col: FloatArray, sh: Float) { tri(a, b, d, col, sh); tri(a, d, e, col, sh) }
        /**
         * Eksen boyunca prizma: A'dan B'ye (yatay konumlar), alt kotlar za/zb (gerçek), yükseklik h ve
         * yarı genişlikler wa/wb (A ve B ucunda). Düşey ölçüler abartıya bölünür (araç gerçek boyda görünsün).
         */
        fun prism(ax: Double, ay: Double, za: Double, bx: Double, by: Double, zb: Double, wa: Double, wb: Double, ha: Double, hb: Double, col: FloatArray) {
            val dx = bx - ax; val dy = by - ay; val l = max(hypot(dx, dy), 1e-9); val nx = -dy / l; val ny = dx / l
            fun pt(x: Double, y: Double, z: Double, s: Double, w: Double, up: Double) = doubleArrayOf(x + nx * w * s, y + ny * w * s, z + up / ex)
            val a0 = pt(ax, ay, za, -1.0, wa, 0.0); val a1 = pt(ax, ay, za, 1.0, wa, 0.0); val a2 = pt(ax, ay, za, 1.0, wa, ha); val a3 = pt(ax, ay, za, -1.0, wa, ha)
            val b0 = pt(bx, by, zb, -1.0, wb, 0.0); val b1 = pt(bx, by, zb, 1.0, wb, 0.0); val b2 = pt(bx, by, zb, 1.0, wb, hb); val b3 = pt(bx, by, zb, -1.0, wb, hb)
            quad(a3, a2, b2, b3, col, 1.05f)          // üst
            quad(a1, b1, b2, a2, col, 0.82f)          // sol
            quad(a0, a3, b3, b0, col, 0.62f)          // sağ
            quad(a0, a1, a2, a3, col, 0.7f)           // A ucu
            quad(b0, b3, b2, b1, col, 0.74f)          // B ucu
            quad(a0, b0, b1, a1, col, 0.4f)           // alt
        }
        fun overlay() = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), lines = false, triangles = true, lift = false)
    }

    /** Konumdaki araç (çekici, dorse, tekerler, kanat) ve gölgesi. */
    fun figure(spec: Transport.Spec, p: Transport.Pose, tin: TinModel, ex: Double): List<TinGlView.Overlay> {
        val m = Mesh(ex)
        fun g(x: Double, y: Double): Double { val z = tin.zAt(x, y); return if (z.isNaN()) tin.zAt(p.fx, p.fy).let { if (it.isNaN()) (tin.minZ + tin.maxZ) / 2 else it } else z }
        val gF = g(p.fx, p.fy); val gR = g(p.rx, p.ry); val gT = g(p.tx, p.ty); val gH = gR
        // çekici
        val bx0 = p.rx - p.ux * spec.tRearOH; val by0 = p.ry - p.uy * spec.tRearOH
        val bx1 = p.fx + p.ux * spec.tFrontOH; val by1 = p.fy + p.uy * spec.tFrontOH
        m.prism(bx0, by0, gR + 0.55, bx1, by1, gF + 0.55, spec.tWidth * 0.42, spec.tWidth * 0.42, 0.55, 0.55, DARK)       // şasi
        val cabL = 2.3
        val cx0 = bx1 - p.ux * cabL; val cy0 = by1 - p.uy * cabL
        m.prism(cx0, cy0, gF + 1.05, bx1, by1, gF + 1.05, spec.tWidth / 2, spec.tWidth / 2, 2.6, 2.6, CAB)                 // kabin
        m.prism(bx1 - p.ux * 0.05, by1 - p.uy * 0.05, gF + 2.4, bx1 + p.ux * 0.04, by1 + p.uy * 0.04, gF + 2.4, spec.tWidth * 0.44, spec.tWidth * 0.44, 1.0, 1.0, GLASS)
        // tekerler (çekici ön, tandem, dorse grubu)
        fun wheel(cx: Double, cy: Double, dx: Double, dy: Double, side: Double, off: Double) {
            val nx = -dy * side * off; val ny = dx * side * off; val r = Transport.TYRE_D / 2
            val z = g(cx + nx, cy + ny)
            m.prism(cx + nx - dx * r, cy + ny - dy * r, z, cx + nx + dx * r, cy + ny + dy * r, z, Transport.TYRE_W / 2, Transport.TYRE_W / 2, Transport.TYRE_D, Transport.TYRE_D, TIRE)
        }
        val tOff = spec.tWidth / 2 - Transport.TYRE_W / 2; val trOff = spec.trWidth / 2 - Transport.TYRE_W / 2
        for (sd in doubleArrayOf(-1.0, 1.0)) {
            wheel(p.fx, p.fy, p.ux, p.uy, sd, tOff)
            for (o in doubleArrayOf(-0.7, 0.7)) wheel(p.rx + p.ux * o, p.ry + p.uy * o, p.ux, p.uy, sd, tOff)
            val n = max(2, (spec.trAxleSpread / 1.8).toInt() + 1)
            for (k in 0 until n) { val o = -spec.trAxleSpread / 2 + spec.trAxleSpread * k / (n - 1); wheel(p.tx + p.vx * o, p.ty + p.vy * o, p.vx, p.vy, sd, trOff) }
        }
        // dorse: king pin önünde boyun, arka grup üstünde kasa; aradaki kiriş (teleskopik)
        val Lw = spec.trWheelbase
        fun bedZ(d: Double) = gT + (gH - gT) * d / Lw          // dorse ekseni boyunca zemin doğrusu (T'den H'ye)
        val hx = p.hx + p.vx * 1.0; val hy = p.hy + p.vy * 1.0
        m.prism(p.hx - p.vx * 1.5, p.hy - p.vy * 1.5, gH + 1.25, hx, hy, gH + 1.25, spec.trWidth * 0.4, spec.trWidth * 0.4, 0.45, 0.45, STEEL)   // boyun
        val rx0 = p.tx - p.vx * spec.trRearOH; val ry0 = p.ty - p.vy * spec.trRearOH
        val rx1 = p.tx + p.vx * (spec.trAxleSpread / 2 + 1.2); val ry1 = p.ty + p.vy * (spec.trAxleSpread / 2 + 1.2)
        m.prism(rx0, ry0, bedZ(-spec.trRearOH) + 1.05, rx1, ry1, bedZ(spec.trAxleSpread / 2 + 1.2) + 1.05, spec.trWidth / 2, spec.trWidth / 2, 0.4, 0.4, STEEL)  // arka kasa
        m.prism(rx1, ry1, bedZ(spec.trAxleSpread / 2 + 1.2) + max(spec.clearance, 0.2) + 0.35, p.hx - p.vx * 1.5, p.hy - p.vy * 1.5, gH + 1.25, 0.35, 0.35, 0.35, 0.35, STEEL) // kiriş
        // kanat: kökte silindir (kirişin ~%55'i), %20'de en geniş kiriş, uca doğru incelir; kalınlık da uca doğru azalır.
        // alt yüz dorse eğimiyle; arka dingilde loadUnderH yükseklikte.
        val tipB = -spec.loadRearOH; val rootB = spec.loadLen - spec.loadRearOH
        val rootTh = if (spec.blade) min(max(0.6, spec.loadTopH - spec.loadUnderH), spec.loadW * 0.55) else max(0.6, spec.loadTopH - spec.loadUnderH)
        val N = 18
        fun lerp(a0: Double, a1: Double, t: Double) = a0 + (a1 - a0) * t.coerceIn(0.0, 1.0)
        fun sec(f: Double): DoubleArray {     // f: 0 kök → 1 uç; [x, y, alt kot, yarı genişlik, kalınlık]
            val b = rootB + (tipB - rootB) * f
            val hw = spec.loadW / 2
            val w = if (!spec.blade) hw else when {
                f < 0.05 -> hw * 0.55
                f < 0.22 -> lerp(hw * 0.55, hw, (f - 0.05) / 0.17)
                else -> lerp(hw, hw * 0.1, (f - 0.22) / 0.78) }
            val th = if (!spec.blade) rootTh else when {
                f < 0.05 -> rootTh
                f < 0.22 -> lerp(rootTh, rootTh * 0.5, (f - 0.05) / 0.17)
                else -> lerp(rootTh * 0.5, rootTh * 0.06, (f - 0.22) / 0.78) }
            val x = p.tx + p.vx * b; val y = p.ty + p.vy * b
            return doubleArrayOf(x, y, bedZ(b) + spec.loadUnderH + (rootTh - th) * 0.35, w, th)
        }
        var s0 = sec(0.0)
        for (i in 1..N) { val s1 = sec(i.toDouble() / N); m.prism(s0[0], s0[1], s0[2], s1[0], s1[1], s1[2], s0[3], s1[3], s0[4], s1[4], BLADE); s0 = s1 }
        // gölge: araç boyunca yarı saydam şerit
        val sh = Acc(); val sc = rgba(0x000000, 0.28f)
        fun shadow(ax: Double, ay: Double, bx: Double, by: Double, w: Double) {
            val dx = bx - ax; val dy = by - ay; val l = max(hypot(dx, dy), 1e-9); val nx = -dy / l * w; val ny = dx / l * w
            val k = max(1, (l / 2).toInt())
            for (i in 0 until k) {
                val t0 = i.toDouble() / k; val t1 = (i + 1).toDouble() / k
                val p0x = ax + dx * t0; val p0y = ay + dy * t0; val p1x = ax + dx * t1; val p1y = ay + dy * t1
                val q = arrayOf(doubleArrayOf(p0x + nx, p0y + ny), doubleArrayOf(p1x + nx, p1y + ny), doubleArrayOf(p1x - nx, p1y - ny), doubleArrayOf(p0x - nx, p0y - ny))
                val z = q.map { g(it[0], it[1]) + 0.03 / ex }
                for (ix in intArrayOf(0, 1, 2, 0, 2, 3)) sh.v(q[ix][0], q[ix][1], z[ix], sc)
            }
        }
        shadow(bx0, by0, bx1, by1, spec.tWidth / 2)
        shadow(p.tx + p.vx * tipB, p.ty + p.vy * tipB, p.hx, p.hy, spec.trWidth / 2)
        val shadowOv = TinGlView.Overlay(sh.p.toDoubleArray(), sh.c.toFloatArray(), lines = false, triangles = true, lift = true)
        return listOf(shadowOv, m.overlay())
    }

    /** Kamera için aracın orta noktası ve yönü. */
    fun center(spec: Transport.Spec, p: Transport.Pose): DoubleArray {
        val mx = (p.fx + p.tx) / 2; val my = (p.fy + p.ty) / 2
        val dx = p.fx - p.tx; val dy = p.fy - p.ty; val l = max(sqrt(dx * dx + dy * dy), 1e-9)
        return doubleArrayOf(mx, my, dx / l, dy / l)
    }
}
