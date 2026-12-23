package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow

/**
 * Yol denetimi çizimleri (plan, eğrilik diyagramı, boy kesit + eğim, görüş mesafesi). Android'den bağımsızdır:
 * ekranda, PDF raporunda ve testlerde aynı kod [Gfx] üzerinden çizer.
 */
object RoadDraw {
    private val tr get() = I18n.loc

    class Theme(
        val u: Float,                 // birim (ekranda dp, PDF'de pt)
        val bg: Int, val panel: Int, val ink: Int, val sub: Int, val grid: Int, val frame: Int,
        val tangent: Int, val curve: Int, val spiral: Int, val brk: Int,
        val err: Int, val warn: Int, val info: Int, val hi: Int,
        val ground: Int, val crest: Int, val sag: Int,
        val fw: Int, val bw: Int, val req: Int, val deficit: Int,
        val axisW: Float, val font: Float
    )

    fun dark(dp: Float) = Theme(dp, 0xFF111417.toInt(), 0xFF171A1E.toInt(), 0xFFE8EAED.toInt(), 0xFF9AA3AD.toInt(), 0xFF262B31.toInt(), 0xFF2F353C.toInt(),
        0xFFE8EAED.toInt(), 0xFF4ADE80.toInt(), 0xFF38BDF8.toInt(), 0xFFF87171.toInt(),
        0xFFF87171.toInt(), 0xFFFBBF24.toInt(), 0xFF60A5FA.toInt(), 0x66FDE047,
        0xFFF5B83D.toInt(), 0xFFFB923C.toInt(), 0xFF38BDF8.toInt(),
        0xFF4ADE80.toInt(), 0xFF60A5FA.toInt(), 0xFFE8EAED.toInt(), 0x44F87171,
        3f, 11f)

    val PAPER = Theme(1f, 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFF1B1F23.toInt(), 0xFF6E7781.toInt(), 0xFFEDEFF1.toInt(), 0xFFD0D3D6.toInt(),
        0xFF374151.toInt(), 0xFF15803D.toInt(), 0xFF0284C7.toInt(), 0xFFDC2626.toInt(),
        0xFFDC2626.toInt(), 0xFFD97706.toInt(), 0xFF2563EB.toInt(), 0x55FACC15,
        0xFF92400E.toInt(), 0xFFEA580C.toInt(), 0xFF0284C7.toInt(),
        0xFF15803D.toInt(), 0xFF2563EB.toInt(), 0xFF1B1F23.toInt(), 0x33DC2626,
        1.4f, 7f)

    fun sevColor(th: Theme, s: RoadCheck.Sev) = when (s) { RoadCheck.Sev.ERR -> th.err; RoadCheck.Sev.WARN -> th.warn; else -> th.info }

    fun nice(span: Double): Double { val e = 10.0.pow(floor(log10(max(span, 1e-9)))); val f = span / e; return e * when { f < 1.5 -> 1.0; f < 3.5 -> 2.0; f < 7.5 -> 5.0; else -> 10.0 } }

    // ---------------------------------------------------------------- plan

    /** Plan dönüşümü: dünya (x, y) → yüzey (sol üst kökenli, y aşağı). */
    class Frame(val sc: Double, val cx: Double, val cy: Double, val mx: Float, val my: Float) {
        fun X(x: Double) = (mx + (x - cx) * sc).toFloat()
        fun Y(y: Double) = (my - (y - cy) * sc).toFloat()
        fun wx(px: Float) = cx + (px - mx) / sc
        fun wy(py: Float) = cy - (py - my) / sc
    }

    fun fit(res: RoadCheck.Result, l: Float, t: Float, r: Float, b: Float, pad: Float): Frame {
        val ro = res.route
        var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (i in 0 until ro.n) { x0 = min(x0, ro.x[i]); x1 = max(x1, ro.x[i]); y0 = min(y0, ro.y[i]); y1 = max(y1, ro.y[i]) }
        val sc = min((r - l - 2 * pad) / max(x1 - x0, 1e-6), (b - t - 2 * pad) / max(y1 - y0, 1e-6))
        return Frame(sc, (x0 + x1) / 2, (y0 + y1) / 2, (l + r) / 2, (t + b) / 2)
    }

    /** Eksenin [s0, s1] kısmı yüzey koordinatlarında (≈ 1,5 px aralıkla). */
    private fun part(res: RoadCheck.Result, fr: Frame, s0: Double, s1: Double): FloatArray {
        val ro = res.route
        val step = max(0.25, 1.5 / fr.sc)
        val pts = ArrayList<Float>()
        val q = DoubleArray(4)
        // köşeleri koru (kırılmalar), aralarda örnekle
        var s = s0
        while (true) {
            ro.at(s, q); pts.add(fr.X(q[0])); pts.add(fr.Y(q[1]))
            if (s >= s1) break
            var nx = min(s1, s + step)
            // arada köşe varsa ona dur
            var lo = 0; var hi = ro.n - 1
            while (hi - lo > 1) { val m = (lo + hi) / 2; if (ro.s[m] <= s) lo = m else hi = m }
            if (hi < ro.n && ro.s[hi] > s + 1e-9 && ro.s[hi] < nx) nx = ro.s[hi]
            s = nx
        }
        return pts.toFloatArray()
    }

    fun plan(g: Gfx, l: Float, t: Float, r: Float, b: Float, res: RoadCheck.Result, th: Theme, fr: Frame,
             hi: DoubleArray? = null, labels: Boolean = true, numbers: Boolean = true) {
        val u = th.u
        g.save(); g.clip(l, t, r, b)
        g.rect(l, t, r, b, th.bg, true)
        // vurgulanan kısım
        if (hi != null) {
            val a = max(0.0, hi[0] - 3); val e = min(res.length, max(hi[1], hi[0]) + 3)
            val p = part(res, fr, a, e); g.polyline(p, p.size / 2, th.hi, 14 * u)
        }
        // elemanlar
        for (e in res.h) {
            when (e.type) {
                RoadCheck.HType.TANGENT -> { val p = part(res, fr, e.s0, e.s1); g.polyline(p, p.size / 2, th.tangent, th.axisW * u * 0.8f) }
                RoadCheck.HType.CURVE -> {
                    val c0 = e.s0 + e.ls1; val c1 = e.s1 - e.ls2
                    if (e.ls1 > 0) { val p = part(res, fr, e.s0, c0); g.polyline(p, p.size / 2, th.spiral, th.axisW * u) }
                    if (c1 > c0) { val p = part(res, fr, c0, c1); g.polyline(p, p.size / 2, th.curve, th.axisW * u) }
                    if (e.ls2 > 0) { val p = part(res, fr, c1, e.s1); g.polyline(p, p.size / 2, th.spiral, th.axisW * u) }
                }
                RoadCheck.HType.BREAK -> {}
            }
        }
        val q = DoubleArray(4)
        // km işaretleri
        val L = res.length
        val px = max(1e-9, fr.sc)
        var step = nice(70 * u / px).coerceAtLeast(10.0)
        if (L / step > 40) step = nice(L / 40)
        var s = 0.0
        val tick = 5 * u
        while (s <= L + 1e-6) {
            res.route.at(s, q); val x = fr.X(q[0]); val y = fr.Y(q[1])
            val nx = -q[3].toFloat(); val ny = -q[2].toFloat()        // yüzeyde sol normal (y aşağı)
            g.line(x - nx * tick, y - ny * tick, x + nx * tick, y + ny * tick, th.sub, 1f * u)
            if (labels) g.text(RoadCheck.fmtKm(res.input.startKm + s).substringBefore('.'), x + nx * (tick + 3 * u), y + ny * (tick + 3 * u) + th.font * u * 0.35f, th.font * u * 0.85f, th.sub, false, 1)
            s += step
        }
        // kurp etiketleri (dış tarafta)
        if (labels) for (e in res.h) {
            if (e.type != RoadCheck.HType.CURVE) continue
            if (e.length * fr.sc < 28 * u) continue
            res.route.at((e.s0 + e.s1) / 2, q)
            val nx = -q[3].toFloat(); val ny = -q[2].toFloat()
            val side = -e.dir.toFloat()                                 // dış: dönüşün tersi
            val off = 14 * u
            val x = fr.X(q[0]) + nx * off * side; val y = fr.Y(q[1]) + ny * off * side
            val tx = String.format(tr, Tr("R %.0f"), e.r)
            val bad = e.r < res.rmin - 0.5
            val w = g.textWidth(tx, th.font * u, true) + 8 * u
            g.rect(x - w / 2, y - th.font * u * 0.9f, x + w / 2, y + th.font * u * 0.45f, (th.panel and 0x00FFFFFF) or (0xDD shl 24), true, 1f, 4 * u)
            g.text(tx, x, y + th.font * u * 0.15f, th.font * u, if (bad) th.err else th.curve, true, 1)
        }
        // kırılmalar
        for (e in res.h) if (e.type == RoadCheck.HType.BREAK) {
            res.route.at(e.s0, q); val x = fr.X(q[0]); val y = fr.Y(q[1])
            g.circle(x, y, 6 * u, th.brk, false, 2f * u)
        }
        // sorun numaraları (bilgi notları hariç; üst üste binenler atlanır, numara listede durur)
        if (numbers) {
            val loc = res.issues.filter { !it.global }
            val rr = 7 * u
            val drawn = ArrayList<Float>()
            for (pass in 0..1) for ((i, it) in loc.withIndex()) {
                if (it.sev == RoadCheck.Sev.INFO) continue
                if ((pass == 0) != (it.sev == RoadCheck.Sev.ERR)) continue     // önce hatalar
                res.route.at((it.s0 + it.s1) / 2, q)
                val nx = -q[3].toFloat(); val ny = -q[2].toFloat()
                val x = fr.X(q[0]) + nx * 13 * u; val y = fr.Y(q[1]) + ny * 13 * u
                var near = false; var k = 0
                while (k < drawn.size) { if (abs(drawn[k] - x) < 1.7f * rr && abs(drawn[k + 1] - y) < 1.7f * rr) { near = true; break }; k += 2 }
                if (near) continue
                drawn.add(x); drawn.add(y)
                g.circle(x, y, rr, sevColor(th, it.sev), true)
                g.text("${i + 1}", x, y + rr * 0.42f, rr * 1.15f, 0xFFFFFFFF.toInt(), true, 1)
            }
        }
        // baş / son
        res.route.at(0.0, q); g.circle(fr.X(q[0]), fr.Y(q[1]), 4.5f * u, th.ink, true)
        // "Başlangıç" yazısı eksenin gerisine (yola binmesin)
        if (labels) { val back = q[2] < 0; g.text(Tr("Başlangıç"), fr.X(q[0]) + (if (back) 8 else -8) * u, fr.Y(q[1]) + 4 * u, th.font * u * 0.9f, th.ink, true, if (back) 0 else 2) }
        res.route.at(L, q); g.rect(fr.X(q[0]) - 4 * u, fr.Y(q[1]) - 4 * u, fr.X(q[0]) + 4 * u, fr.Y(q[1]) + 4 * u, th.ink, true)
        g.restore()
        // ölçek ve kuzey
        val sb = nice(80 * u / px); val w = (sb * px).toFloat()
        val bx = l + 10 * u; val by = b - 10 * u
        g.rect(bx, by - 3 * u, bx + w, by, th.ink, true)
        g.text(if (sb >= 1000) String.format(tr, Tr("%.0f km"), sb / 1000) else String.format(tr, Tr("%.0f m"), sb), bx + w + 5 * u, by, th.font * u * 0.9f, th.ink, true)
        val nx = r - 16 * u; val ny = t + 16 * u
        g.polygon(floatArrayOf(nx, ny - 9 * u, nx + 6 * u, ny + 7 * u, nx, ny + 3.5f * u, nx - 6 * u, ny + 7 * u), 4, th.ink)
        g.text("K", nx, ny + 19 * u, th.font * u * 0.9f, th.ink, true, 1)
        g.rect(l, t, r, b, th.frame, false, 1f)
    }

    // ---------------------------------------------------------------- grafik iskeleti

    class Axis(val l: Float, val t: Float, val r: Float, val b: Float, val x0: Double, val x1: Double, val y0: Double, val y1: Double) {
        fun X(x: Double) = (l + (x - x0) / (x1 - x0) * (r - l)).toFloat()
        fun Y(y: Double) = (b - (y - y0) / (y1 - y0) * (b - t)).toFloat()
        fun sAt(px: Float) = x0 + (px - l) / (r - l) * (x1 - x0)
    }

    /** Eksenli çerçeve; y değer aralığı yuvarlanır. [yFmt] etiket biçimi. Dönüş: çizim ekseni. */
    private fun frame(g: Gfx, th: Theme, l: Float, t: Float, r: Float, b: Float, x0: Double, x1: Double, lo0: Double, hi0: Double,
                      title: String, yUnit: String, startKm: Double, xLabels: Boolean = true): Axis {
        val u = th.u
        var lo = lo0; var hi = hi0
        if (hi - lo < 1e-6) { hi += 1; lo -= 1 }
        val stp = nice((hi - lo) / 4); lo = floor(lo / stp) * stp; hi = ceil(hi / stp) * stp
        val f = th.font * u * 0.85f
        val a = Axis(l + 40 * u, t + 16 * u, r - 8 * u, b - (if (xLabels) 16 * u else 4 * u), x0, x1, lo, hi)
        g.rect(l, t, r, b, th.panel, true)
        g.text(title.uppercase(tr), l + 6 * u, t + 11 * u, f, th.sub, true)
        if (yUnit.isNotEmpty()) g.text(yUnit, r - 8 * u, t + 11 * u, f, th.sub, false, 2)
        var v = lo
        while (v <= hi + stp * 1e-6) {
            val y = a.Y(v); g.line(a.l, y, a.r, y, th.grid, 1f)
            g.text(String.format(tr, if (stp < 1) "%.1f" else "%.0f", v), a.l - 4 * u, y + f * 0.35f, f, th.sub, false, 2); v += stp
        }
        if (xLabels) {
            val xs = nice((x1 - x0) / max(2.0, ((a.r - a.l) / (70 * u)).toDouble()))
            var x = ceil(x0 / xs) * xs
            while (x <= x1 + 1e-6) { val px = a.X(x); g.line(px, a.t, px, a.b, th.grid, 1f)
                g.text(RoadCheck.fmtKm(startKm + x).substringBefore('.'), px, a.b + 12 * u, f, th.sub, false, 1); x += xs }
        }
        g.rect(a.l, a.t, a.r, a.b, th.frame, false, 1f)
        return a
    }

    private fun band(g: Gfx, a: Axis, s0: Double, s1: Double, color: Int) {
        val x0 = max(a.l, a.X(s0)); val x1 = min(a.r, max(a.X(s1), a.X(s0) + 1.5f))
        if (x1 > x0) g.rect(x0, a.t, x1, a.b, color, true)
    }

    private fun series(g: Gfx, a: Axis, xs: DoubleArray, ys: DoubleArray, color: Int, w: Float, dash: FloatArray? = null, scale: Double = 1.0) {
        if (xs.isEmpty()) return
        // yoğun seride ekran pikseli başına bir nokta
        val n = xs.size
        val stride = max(1, (n / max(1f, (a.r - a.l))).toInt())
        val pts = FloatArray(2 * (n / stride + 2)); var k = 0
        var i = 0
        fun flush() { if (k >= 4) g.polyline(pts, k / 2, color, w, false, dash); k = 0 }
        while (i < n) {
            val y = ys[i]
            if (y.isNaN()) { flush() } else { pts[k++] = a.X(xs[i]); pts[k++] = a.Y((y * scale).coerceIn(a.y0, a.y1)) }
            i += stride
        }
        if (n > 0 && (n - 1) % stride != 0 && !ys[n - 1].isNaN()) { pts[k++] = a.X(xs[n - 1]); pts[k++] = a.Y((ys[n - 1] * scale).coerceIn(a.y0, a.y1)) }
        flush()
    }

    private fun cursor(g: Gfx, th: Theme, a: Axis, s: Double?) {
        if (s == null || s < a.x0 || s > a.x1) return
        val x = a.X(s); g.line(x, a.t, x, a.b, th.ink, 1.2f * th.u, floatArrayOf(4 * th.u, 3 * th.u))
    }

    // ---------------------------------------------------------------- eğrilik diyagramı

    fun curvature(g: Gfx, l: Float, t: Float, r: Float, b: Float, res: RoadCheck.Result, th: Theme, hi: DoubleArray? = null, cur: Double? = null): Axis {
        var m = 1.0 / max(res.rmin, 1.0) * 1000
        for (k in res.curvK) m = max(m, abs(k) * 1000)
        m = min(m * 1.1, 1000.0 / 5)
        val a = frame(g, th, l, t, r, b, 0.0, res.length, -m, m, Tr("Eğrilik diyagramı · 1000/R (sol +)"), "1/km", res.input.startKm)
        if (hi != null) band(g, a, hi[0], hi[1], th.hi)
        for (e in res.h) if (e.type == RoadCheck.HType.CURVE) band(g, a, e.s0, e.s1, (th.curve and 0x00FFFFFF) or 0x22000000)
        // asgari yarıçap sınırı
        val km = 1000.0 / res.rmin
        if (km < m) for (sg in intArrayOf(1, -1)) g.line(a.l, a.Y(sg * km), a.r, a.Y(sg * km), th.err, 1f * th.u, floatArrayOf(5 * th.u, 3 * th.u))
        g.line(a.l, a.Y(0.0), a.r, a.Y(0.0), th.sub, 1f)
        series(g, a, res.curvS, res.curvK, th.curve, 1.6f * th.u, null, 1000.0)
        for (e in res.h) if (e.type == RoadCheck.HType.BREAK) { val x = a.X(e.s0); g.line(x, a.t, x, a.b, th.brk, 2f * th.u) }
        cursor(g, th, a, cur)
        return a
    }

    // ---------------------------------------------------------------- boy kesit

    fun profile(g: Gfx, l: Float, t: Float, r: Float, b: Float, res: RoadCheck.Result, th: Theme, hi: DoubleArray? = null, cur: Double? = null): Axis? {
        if (res.profS.isEmpty()) { g.rect(l, t, r, b, th.panel, true); g.text(Tr("Boy kesit yok (arazi modeli ya da eksen kotu gerekir)"), (l + r) / 2, (t + b) / 2, th.font * th.u, th.sub, false, 1); return null }
        val u = th.u
        val split = t + (b - t) * 0.64f
        var lo = Double.MAX_VALUE; var hi0 = -Double.MAX_VALUE
        for (z in res.profZ) { lo = min(lo, z); hi0 = max(hi0, z) }
        val pad = max(1.0, (hi0 - lo) * 0.12)
        val src = if (res.input.profile == 1) Tr("eksen kotları") else Tr("arazi modeli")
        val a = frame(g, th, l, t, r, split - 4 * u, 0.0, res.length, lo - pad, hi0 + pad, Tr("Boy kesit · {0}", src), "m", res.input.startKm, false)
        if (hi != null) band(g, a, hi[0], hi[1], th.hi)
        for (e in res.v) if (e.type != RoadCheck.VType.GRADE) band(g, a, e.s0, e.s1, ((if (e.type == RoadCheck.VType.CREST) th.crest else th.sag) and 0x00FFFFFF) or 0x2A000000)
        // zemin altı dolgu
        run {
            val n = res.profS.size; val stride = max(1, (n / max(1f, a.r - a.l)).toInt())
            val pts = ArrayList<Float>()
            pts.add(a.X(0.0)); pts.add(a.b)
            var i = 0; while (i < n) { pts.add(a.X(res.profS[i])); pts.add(a.Y(res.profZ[i])); i += stride }
            pts.add(a.X(res.profS[n - 1])); pts.add(a.Y(res.profZ[n - 1]))
            pts.add(a.X(res.length)); pts.add(a.b)
            g.polygon(pts.toFloatArray(), pts.size / 2, (th.ground and 0x00FFFFFF) or 0x22000000)
        }
        series(g, a, res.profS, res.profZ, th.ground, 1.8f * u)
        // eğim ve K etiketleri
        val f = th.font * u * 0.85f
        for (e in res.v) {
            val wpx = a.X(e.s1) - a.X(e.s0)
            val mid = (e.s0 + e.s1) / 2
            val y = a.Y(RoadCheck.zRoad(res, mid))
            if (e.type == RoadCheck.VType.GRADE) {
                if (wpx < 34 * u) continue
                val gp = e.g1 * 100
                val bad = abs(gp) > res.maxGrade + 0.05
                g.text(String.format(tr, "%%%.1f", gp), a.X(mid), y - 6 * u, f, if (bad) th.err else th.ink, true, 1)
            } else {
                if (wpx < 22 * u) continue
                val kmin = RoadStd.at(if (e.type == RoadCheck.VType.CREST) RoadStd.K_CREST else RoadStd.K_SAG, res.input.v)
                val bad = e.k < kmin * 0.95
                val col = if (bad) th.err else if (e.type == RoadCheck.VType.CREST) th.crest else th.sag
                g.text(String.format(tr, Tr("K %.0f"), e.k), a.X(mid), if (e.type == RoadCheck.VType.CREST) y - 6 * u else y + 13 * u, f, col, true, 1)
            }
        }
        cursor(g, th, a, cur)
        // eğim paneli
        val gm = res.maxGrade
        var gmax = gm * 1.25
        for (v in res.profG) gmax = max(gmax, abs(v) * 100)
        gmax = min(gmax, 60.0)
        val a2 = frame(g, th, l, split, r, b, 0.0, res.length, -gmax, gmax, Tr("Boyuna eğim"), "%", res.input.startKm)
        if (hi != null) band(g, a2, hi[0], hi[1], th.hi)
        for (sg in intArrayOf(1, -1)) g.line(a2.l, a2.Y(sg * gm), a2.r, a2.Y(sg * gm), th.err, 1f * u, floatArrayOf(5 * u, 3 * u))
        g.line(a2.l, a2.Y(0.0), a2.r, a2.Y(0.0), th.sub, 1f)
        // sınırı aşan kısım
        run {
            val n = res.profS.size; var i = 0
            while (i < n) {
                if (abs(res.profG[i]) * 100 <= gm + 0.05) { i++; continue }
                var j = i; while (j + 1 < n && abs(res.profG[j + 1]) * 100 > gm + 0.05) j++
                band(g, a2, res.profS[i], res.profS[j], th.deficit); i = j + 1
            }
        }
        series(g, a2, res.profS, res.profG, th.ground, 1.4f * u, null, 100.0)
        cursor(g, th, a2, cur)
        return a
    }

    // ---------------------------------------------------------------- görüş

    fun sight(g: Gfx, l: Float, t: Float, r: Float, b: Float, res: RoadCheck.Result, th: Theme, hi: DoubleArray? = null, cur: Double? = null): Axis? {
        if (res.sightS.isEmpty()) { g.rect(l, t, r, b, th.panel, true); g.text(Tr("Görüş hesabı için boy kesit gerekir"), (l + r) / 2, (t + b) / 2, th.font * th.u, th.sub, false, 1); return null }
        val u = th.u
        var m = 0.0
        for (i in res.sightS.indices) m = max(m, max(max(res.sightF[i], res.sightB[i]), max(res.reqF[i], res.reqB[i])))
        val a = frame(g, th, l, t, r, b, 0.0, res.length, 0.0, m * 1.08, Tr("Duruş görüş mesafesi (göz ") + String.format(tr, "%.2f", res.input.eye) + Tr(" m, nesne ") + String.format(tr, "%.2f", res.input.target) + " m)", "m", res.input.startKm)
        if (hi != null) band(g, a, hi[0], hi[1], th.hi)
        val st = res.sightS
        for (i in st.indices) {
            val L = res.length
            val bad = (res.sightF[i] < res.reqF[i] - 2.5 && st[i] + res.reqF[i] <= L) || (res.sightB[i] < res.reqB[i] - 2.5 && st[i] - res.reqB[i] >= 0)
            if (!bad) continue
            val s0 = if (i > 0) (st[i - 1] + st[i]) / 2 else st[i]; val s1 = if (i + 1 < st.size) (st[i] + st[i + 1]) / 2 else st[i]
            band(g, a, s0, s1, th.deficit)
        }
        series(g, a, st, res.reqF, th.req, 1.2f * u, floatArrayOf(6 * u, 4 * u))
        series(g, a, st, res.reqB, th.sub, 1.2f * u, floatArrayOf(2 * u, 3 * u))
        series(g, a, st, res.sightF, th.fw, 1.8f * u)
        series(g, a, st, res.sightB, th.bw, 1.8f * u)
        cursor(g, th, a, cur)
        // lejant
        var lx = a.l + 6 * u; val ly = a.t + 12 * u; val f = th.font * u * 0.85f
        for ((n, c) in listOf(Tr("İleri") to th.fw, Tr("Geri") to th.bw, Tr("Gereken ileri") to th.req, Tr("Gereken geri") to th.sub)) {
            g.rect(lx, ly - 4 * u, lx + 12 * u, ly - 1.5f * u, c, true)
            g.text(n, lx + 15 * u, ly, f, th.ink); lx += 15 * u + g.textWidth(n, f) + 12 * u
        }
        return a
    }
}
