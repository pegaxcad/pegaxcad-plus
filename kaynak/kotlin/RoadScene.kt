package com.pega.sahacad

import java.util.Locale
import kotlin.math.max
import kotlin.math.min

/**
 * Yol denetimi 3B sahnesi (Android'den bağımsız geometri): renkli eksen, yetersiz görüş bandı, bulgu direkleri,
 * km işaretleri; konumdaki araç, sürücü görüş hattı ve gereken mesafe direği. Kotlar gerçek; düşey ölçüler
 * abartıya ([ex]) bölünür (görünümde gerçek boyda kalsın).
 */
object RoadScene {
    private val tr get() = I18n.loc
    private fun rgba(c: Int, al: Float = 1f) = floatArrayOf((c shr 16 and 0xFF) / 255f, (c shr 8 and 0xFF) / 255f, (c and 0xFF) / 255f, al)
    private class Acc { val p = ArrayList<Double>(); val c = ArrayList<Float>()
        fun v(x: Double, y: Double, z: Double, col: FloatArray) { p.add(x); p.add(y); p.add(z); col.forEach { c.add(it) } }
        fun lines(w: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), true, w)
        fun points(sz: Float) = TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), false, pointSize = sz) }

    fun zAt(r: RoadCheck.Result, tin: TinModel?, s: Double, x: Double, y: Double): Double {
        val z = RoadCheck.zRoad(r, s)
        return if (!z.isNaN()) z else tin?.zAt(x, y) ?: Double.NaN
    }

    fun statics(r: RoadCheck.Result, tin: TinModel?, ex: Double): List<TinGlView.Overlay> {
        val out = ArrayList<TinGlView.Overlay>()
        val q = DoubleArray(4)
        fun seg(acc: Acc, s0: Double, s1: Double, col: FloatArray, lift: Double = 0.15) {
            var t = s0
            r.route.at(t, q); var px0 = q[0]; var py0 = q[1]; var pz0 = zAt(r, tin, t, px0, py0) + lift / ex
            while (t < s1 - 1e-9) {
                val tn = min(s1, t + 2.0); r.route.at(tn, q); val z = zAt(r, tin, tn, q[0], q[1]) + lift / ex
                if (!pz0.isNaN() && !z.isNaN()) { acc.v(px0, py0, pz0, col); acc.v(q[0], q[1], z, col) }
                px0 = q[0]; py0 = q[1]; pz0 = z; t = tn
            }
        }
        val tan = Acc(); val cur = Acc(); val spi = Acc()
        for (e in r.h) when (e.type) {
            RoadCheck.HType.TANGENT -> seg(tan, e.s0, e.s1, rgba(0xF2F4F6, 0.95f))
            RoadCheck.HType.CURVE -> { val c0 = e.s0 + e.ls1; val c1 = e.s1 - e.ls2
                if (e.ls1 > 0) seg(spi, e.s0, c0, rgba(0x38BDF8)); if (c1 > c0) seg(cur, c0, c1, rgba(if (e.r < r.rmin - 0.5) 0xF87171 else 0x4ADE80)); if (e.ls2 > 0) seg(spi, c1, e.s1, rgba(0x38BDF8)) }
            RoadCheck.HType.BREAK -> {}
        }
        for (acc in listOf(tan, cur, spi)) if (acc.p.isNotEmpty()) out += acc.lines(5f)
        if (r.sightS.size > 1) {
            val bad = Acc(); val st = r.sightS; val L = r.length
            for (i in st.indices) {
                val f = r.sightF[i] < r.reqF[i] - 2.5 && st[i] + r.reqF[i] <= L; val b = r.sightB[i] < r.reqB[i] - 2.5 && st[i] - r.reqB[i] >= 0
                if (!f && !b) continue
                val s0 = if (i > 0) (st[i - 1] + st[i]) / 2 else st[i]; val s1 = if (i + 1 < st.size) (st[i] + st[i + 1]) / 2 else st[i]
                seg(bad, s0, s1, rgba(0xF87171, 0.9f), 0.6)
            }
            if (bad.p.isNotEmpty()) out += bad.lines(10f)
        }
        val pin = Acc(); val head = Acc(); val km = Acc()
        for (it in r.issues) { if (it.global || it.sev == RoadCheck.Sev.INFO) continue
            val sm = (it.s0 + it.s1) / 2; r.route.at(sm, q); val g = zAt(r, tin, sm, q[0], q[1]); if (g.isNaN()) continue
            val col = rgba(if (it.sev == RoadCheck.Sev.ERR) 0xF87171 else 0xFBBF24)
            pin.v(q[0], q[1], g, col); pin.v(q[0], q[1], g + 7.0 / ex, col); head.v(q[0], q[1], g + 7.0 / ex, col) }
        var k = 0.0
        while (k <= r.length) { r.route.at(k, q); val g = zAt(r, tin, k, q[0], q[1]); if (!g.isNaN()) { val col = rgba(0x9CA3AF); km.v(q[0], q[1], g, col); km.v(q[0], q[1], g + 2.5 / ex, col) }; k += 100.0 }
        if (km.p.isNotEmpty()) out += km.lines(2f)
        if (pin.p.isNotEmpty()) { out += pin.lines(3f); out += head.points(16f) }
        return out
    }

    class Frame(val overlays: List<TinGlView.Overlay>, val cx: Double, val cy: Double, val cz: Double, val hx: Double, val hy: Double,
                val ok: Boolean, val avail: Double, val req: Double, val hud: String)

    fun frame(r: RoadCheck.Result, tin: TinModel?, s: Double, dir: Int, ex: Double): Frame? {
        val q = DoubleArray(4)
        r.route.at(s, q)
        val off = r.laneW / 2 * dir
        val hx = q[2] * dir; val hy = q[3] * dir
        val cx = q[0] + q[3] * off; val cy = q[1] - q[2] * off           // sürüş yönünün sağı (şerit ortası)
        val z0 = zAt(r, tin, s, q[0], q[1]); if (z0.isNaN()) return null
        val list = ArrayList<TinGlView.Overlay>()
        list += box(cx, cy, z0, hx, hy, 4.6, 1.8, 1.45, rgba(0x2563EB), ex)
        val st = r.sightS
        var avail = Double.NaN; var req = Double.NaN; var ok = true
        if (st.size > 1) {
            val i = ((s / (st[1] - st[0])).toInt()).coerceIn(0, st.size - 1)
            avail = if (dir > 0) r.sightF[i] else r.sightB[i]; req = if (dir > 0) r.reqF[i] else r.reqB[i]
            ok = avail >= req - 2.5 || (if (dir > 0) s + req > r.length else s - req < 0)
            val sT = (s + dir * avail).coerceIn(0.0, r.length); r.route.at(sT, q)
            val tx = q[0] + q[3] * off; val ty = q[1] - q[2] * off; val zT = zAt(r, tin, sT, q[0], q[1])
            val col = rgba(if (ok) 0x4ADE80 else 0xF87171)
            if (!zT.isNaN()) { val ln = Acc(); ln.v(cx + hx * 0.5, cy + hy * 0.5, z0 + 1.08 / ex, col); ln.v(tx, ty, zT + 0.20 / ex, col); list += ln.lines(4f)
                val t = Acc(); t.v(tx, ty, zT + 0.20 / ex, col); list += t.points(14f) }
            val sR = (s + dir * req).coerceIn(0.0, r.length); r.route.at(sR, q)
            val rx = q[0] + q[3] * off; val ry = q[1] - q[2] * off; val zR = zAt(r, tin, sR, q[0], q[1])
            if (!zR.isNaN()) { val pole = Acc(); val yc = rgba(0xFBBF24); pole.v(rx, ry, zR, yc); pole.v(rx, ry, zR + 3.0 / ex, yc); list += pole.lines(4f) }
        }
        val e = r.h.firstOrNull { s >= it.s0 - 1e-6 && s <= it.s1 + 1e-6 && it.type != RoadCheck.HType.BREAK }
        val el = when (e?.type) { RoadCheck.HType.CURVE -> String.format(tr, Tr("kurp R %.0f m%s"), e.r, if (s < e.s0 + e.ls1 || s > e.s1 - e.ls2) Tr(" (klotoid)") else ""); RoadCheck.HType.TANGENT -> Tr("aliyman"); else -> "—" }
        val hud = String.format(tr, Tr("km %s · %s · Vt %.0f km/sa\nEğim %%%.1f · görüş %s m / gereken %s m%s"),
            r.km(s), el, r.input.v, RoadCheck.gradeAt(r, s) * 100 * dir,
            if (avail.isNaN()) "—" else String.format(tr, "%.0f", avail), if (req.isNaN()) "—" else String.format(tr, "%.0f", req), if (ok) "" else Tr(" · YETERSİZ"))
        return Frame(list, cx, cy, z0, hx, hy, ok, avail, req, hud)
    }

    private fun box(cx: Double, cy: Double, z: Double, hx: Double, hy: Double, len: Double, w: Double, h: Double, col: FloatArray, ex: Double): TinGlView.Overlay {
        val p = ArrayList<Double>(); val c = ArrayList<Float>()
        val nx = -hy; val ny = hx
        fun pt(b: Double, l: Double, up: Double) = doubleArrayOf(cx + hx * b + nx * l, cy + hy * b + ny * l, z + up / ex)
        fun tri(a: DoubleArray, b: DoubleArray, d: DoubleArray, sh: Float) { for (q in arrayOf(a, b, d)) { p.add(q[0]); p.add(q[1]); p.add(q[2]); c.add(min(1f, col[0] * sh)); c.add(min(1f, col[1] * sh)); c.add(min(1f, col[2] * sh)); c.add(1f) } }
        fun quad(a: DoubleArray, b: DoubleArray, d: DoubleArray, e: DoubleArray, sh: Float) { tri(a, b, d, sh); tri(a, d, e, sh) }
        val L = len / 2; val W = w / 2
        val a0 = pt(-L, -W, 0.3); val a1 = pt(-L, W, 0.3); val a2 = pt(-L, W, h); val a3 = pt(-L, -W, h)
        val b0 = pt(L, -W, 0.3); val b1 = pt(L, W, 0.3); val b2 = pt(L * 0.55, W, h); val b3 = pt(L * 0.55, -W, h)
        quad(a3, a2, b2, b3, 1.1f); quad(a1, b1, b2, a2, 0.85f); quad(a0, a3, b3, b0, 0.65f); quad(a0, a1, a2, a3, 0.7f); quad(b0, b3, b2, b1, 0.95f); quad(a0, b0, b1, a1, 0.4f)
        return TinGlView.Overlay(p.toDoubleArray(), c.toFloatArray(), lines = false, triangles = true, lift = false)
    }

    @Suppress("unused") private fun m(a: Double, b: Double) = max(a, b)
}
