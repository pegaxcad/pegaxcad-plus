package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.atan
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.tan

/**
 * Taşıma analizinde yol koridoru ve otomatik sürüş çizgisi.
 *
 * Ticari programlarda (AutoTURN, Vehicle Tracking) sürüş çizgisini mühendis dener; burada koridor (yolun gerçek
 * kenarları) içinde kendiliğinden bulunur: çekicinin izlediği çizgi, eksenden yanal kaydırma d(s) ile tanımlanır;
 * teker noktalarının koridor dışına çıkan kısmı (teker taşması) en aza indirilir, ön tekerler koridor içinde,
 * çizginin eğriliği direksiyon sınırında ve eğrilik değişimi direksiyon hızında kalır. Android'den bağımsız.
 */
object TransportCorridor {

    /**
     * Koridor: referans eksen ve her [step] m'de sol / sağ kenar uzaklığı. [foundL]/[foundR]: kenar çizimden mi
     * bulundu (false: komşudan ara değer ya da varsayılan yarı genişlik).
     */
    class C(val axis: Transport.Route, val step: Double, val bl: DoubleArray, val br: DoubleArray,
            val foundL: BooleanArray, val foundR: BooleanArray, val defaultHalf: Double, val fromEdges: Boolean) {
        val n get() = bl.size
        fun at(s: Double, out: DoubleArray) {
            val x = (s / step).coerceIn(0.0, (n - 1).toDouble()); val i = x.toInt().coerceAtMost(n - 2).coerceAtLeast(0); val f = x - i
            if (n < 2) { out[0] = bl[0]; out[1] = br[0]; return }
            out[0] = bl[i] + (bl[i + 1] - bl[i]) * f; out[1] = br[i] + (br[i + 1] - br[i]) * f
        }
        /** kenarın çizimden bulunduğu oran (0..1) */
        val coverage: Double get() { var k = 0; for (i in 0 until n) if (foundL[i] && foundR[i]) k++; return if (n == 0) 0.0 else k.toDouble() / n }
        val minWidth: Double get() { var m = Double.MAX_VALUE; for (i in 0 until n) m = min(m, bl[i] + br[i]); return m }
        val maxWidth: Double get() { var m = 0.0; for (i in 0 until n) m = max(m, bl[i] + br[i]); return m }

        /** Kenar çizgileri (sol, sağ), dünya koordinatı. */
        fun edges(): Pair<DoubleArray, DoubleArray> {
            val q = DoubleArray(4); val l = DoubleArray(2 * n); val r = DoubleArray(2 * n)
            for (i in 0 until n) { axis.at(min(i * step, axis.length), q); val nx = -q[3]; val ny = q[2]
                l[2 * i] = q[0] + nx * bl[i]; l[2 * i + 1] = q[1] + ny * bl[i]; r[2 * i] = q[0] - nx * br[i]; r[2 * i + 1] = q[1] - ny * br[i] }
            return l to r
        }

        /**
         * Koridor çokgen(ler)i (ızgaraya işlemek için): kısa parçalar halinde (keskin virajda iç kenarın kendini
         * kesmesi tüm alanı bozmasın); başta yaklaşım yolu ([approach] m geriye düz).
         */
        fun polygons(approach: Double): List<DoubleArray> {
            val out = ArrayList<DoubleArray>()
            val (l, r) = edges()
            val chunk = 6
            var i = 0
            while (i < n - 1) {
                val j = min(n - 1, i + chunk)
                val p = ArrayList<Double>()
                for (k in i..j) { p.add(l[2 * k]); p.add(l[2 * k + 1]) }
                for (k in j downTo i) { p.add(r[2 * k]); p.add(r[2 * k + 1]) }
                out.add(p.toDoubleArray()); i = j
            }
            // yaklaşım: başlangıçtaki genişlikle geriye düz şerit
            val q = DoubleArray(4); axis.at(0.0, q); val tx = q[2]; val ty = q[3]; val nx = -ty; val ny = tx
            val a = approach
            out.add(doubleArrayOf(q[0] + nx * bl[0], q[1] + ny * bl[0], q[0] - tx * a + nx * bl[0], q[1] - ty * a + ny * bl[0],
                q[0] - tx * a - nx * br[0], q[1] - ty * a - ny * br[0], q[0] - nx * br[0], q[1] - ny * br[0]))
            return out
        }
    }

    /** Sabit yarı genişlikli koridor (kenar verilmedi: kural setindeki yol genişliği varsayımı). */
    fun constant(axisXY: DoubleArray, half: Double, step: Double = 1.0): C {
        val ax = Transport.Route(axisXY); val n = max(2, ceil(ax.length / step).toInt() + 1)
        return C(ax, step, DoubleArray(n) { half }, DoubleArray(n) { half }, BooleanArray(n), BooleanArray(n), half, false)
    }

    /**
     * Kenar çizgilerinden koridor: eksenin her noktasından sola ve sağa dik ışın, kenar katmanının parçalarıyla ilk
     * kesişim ([maxHalf] içinde). Bulunamayan yerler komşulardan (≤ 40 m boşluk) ya da [defaultHalf] ile doldurulur.
     * [edgeSegs]: x0,y0,x1,y1 dörtlüleri (dünya).
     */
    fun fromEdges(axisXY: DoubleArray, edgeSegs: DoubleArray, defaultHalf: Double, maxHalf: Double = 15.0, step: Double = 1.0): C {
        val ax = Transport.Route(axisXY)
        val n = max(2, ceil(ax.length / step).toInt() + 1)
        // parça ızgarası
        val cell = 8.0
        val grid = HashMap<Long, IntArray>()
        run {
            val tmp = HashMap<Long, IntList>()
            var k = 0
            while (k + 3 < edgeSegs.size) {
                val x0 = min(edgeSegs[k], edgeSegs[k + 2]); val x1 = max(edgeSegs[k], edgeSegs[k + 2]); val y0 = min(edgeSegs[k + 1], edgeSegs[k + 3]); val y1 = max(edgeSegs[k + 1], edgeSegs[k + 3])
                if (x1 - x0 < 2000 && y1 - y0 < 2000)
                    for (ix in floor(x0 / cell).toInt()..floor(x1 / cell).toInt()) for (iy in floor(y0 / cell).toInt()..floor(y1 / cell).toInt())
                        tmp.getOrPut((ix.toLong() shl 32) or (iy.toLong() and 0xFFFFFFFFL)) { IntList(4) }.add(k)
                k += 4
            }
            for ((key, l) in tmp) grid[key] = l.toArray()
        }
        /** (px,py)'den (dx,dy) yönünde ilk kesişim uzaklığı (≥ 0,3 m), yoksa NaN */
        fun ray(px: Double, py: Double, dx: Double, dy: Double): Double {
            var best = Double.NaN
            val seen = HashSet<Int>()
            var t = 0.0
            while (t <= maxHalf) {
                val cx = floor((px + dx * t) / cell).toInt(); val cy = floor((py + dy * t) / cell).toInt()
                for (ix in cx - 1..cx + 1) for (iy in cy - 1..cy + 1) {
                    val l = grid[(ix.toLong() shl 32) or (iy.toLong() and 0xFFFFFFFFL)] ?: continue
                    for (k in l) {
                        if (!seen.add(k)) continue
                        val ax0 = edgeSegs[k]; val ay0 = edgeSegs[k + 1]; val bx = edgeSegs[k + 2] - ax0; val by = edgeSegs[k + 3] - ay0
                        val den = dx * by - dy * bx; if (abs(den) < 1e-12) continue
                        val wx = ax0 - px; val wy = ay0 - py
                        val tt = (wx * by - wy * bx) / den; val u = (wx * dy - wy * dx) / den
                        if (u < -1e-9 || u > 1 + 1e-9 || tt < 0.3 || tt > maxHalf) continue
                        if (best.isNaN() || tt < best) best = tt
                    }
                }
                if (!best.isNaN() && best < t + cell * 0.5) break
                t += cell
            }
            return best
        }
        val bl = DoubleArray(n) { Double.NaN }; val br = DoubleArray(n) { Double.NaN }
        val q = DoubleArray(4)
        for (i in 0 until n) {
            ax.at(min(i * step, ax.length), q); val nx = -q[3]; val ny = q[2]
            bl[i] = ray(q[0], q[1], nx, ny); br[i] = ray(q[0], q[1], -nx, -ny)
        }
        val fl = BooleanArray(n) { !bl[it].isNaN() }; val fr = BooleanArray(n) { !br[it].isNaN() }
        // tek tük aykırı (kavşak ağzı, sürgü çizgisi): komşuların ortancasından çok büyükse at
        for (arr in listOf(bl, br)) for (i in 0 until n) {
            if (arr[i].isNaN()) continue
            val nb = (max(0, i - 6)..min(n - 1, i + 6)).filter { it != i && !arr[it].isNaN() }.map { arr[it] }.sorted()
            if (nb.size >= 4) { val med = nb[nb.size / 2]; if (arr[i] > med * 1.8 + 1.5) arr[i] = Double.NaN }
        }
        fun fill(arr: DoubleArray) {
            var last = -1
            for (i in 0 until n) {
                if (arr[i].isNaN()) continue
                if (last >= 0 && i - last > 1 && (i - last) * step <= 40) for (k in last + 1 until i) arr[k] = arr[last] + (arr[i] - arr[last]) * (k - last).toDouble() / (i - last)
                last = i
            }
            for (i in 0 until n) if (arr[i].isNaN()) arr[i] = defaultHalf
        }
        fill(bl); fill(br)
        return C(ax, step, bl, br, fl, fr, defaultHalf, true)
    }

    // ---------------------------------------------------------------- otomatik sürüş çizgisi

    class Drive(val xy: DoubleArray, val offsets: DoubleArray, val ctlStep: Double,
                /** teker taşması ölçüsü (m·m, ağırlıklı) eksenden ve en iyi çizgide */
                val costAxis: Double, val cost: Double, val iterations: Int)

    private class Pt(val x: Double, val y: Double, val w: Double, val kind: Int)

    /** Konumdaki denetim noktaları: teker grupları dış köşeleri (ağırlık 1), gövde köşeleri (0,15). */
    private fun points(spec: Transport.Spec, p: Transport.Pose, out: ArrayList<Pt>) {
        out.clear()
        val tOff = spec.tWidth / 2; val trOff = spec.trWidth / 2
        val tw = Transport.TYRE_D / 2
        for (sd in intArrayOf(-1, 1)) {
            val nx = -p.uy * sd; val ny = p.ux * sd
            for (b in doubleArrayOf(-tw, tw)) out += Pt(p.fx + p.ux * b + nx * tOff, p.fy + p.uy * b + ny * tOff, 1.0, 0)
            for (b in doubleArrayOf(-0.7 - tw, 0.7 + tw)) out += Pt(p.rx + p.ux * b + nx * tOff, p.ry + p.uy * b + ny * tOff, 1.0, 1)
            val vnx = -p.vy * sd; val vny = p.vx * sd
            val g = spec.trAxleSpread / 2 + tw
            for (b in doubleArrayOf(-g, 0.0, g)) out += Pt(p.tx + p.vx * b + vnx * trOff, p.ty + p.vy * b + vny * trOff, 1.0, 2)
            // gövde köşeleri: dorse önü ve arkası
            out += Pt(p.tx + p.vx * (spec.trWheelbase + 1.0) + vnx * trOff, p.ty + p.vy * (spec.trWheelbase + 1.0) + vny * trOff, 0.15, 3)
            out += Pt(p.tx - p.vx * spec.trRearOH + vnx * trOff, p.ty - p.vy * spec.trRearOH + vny * trOff, 0.15, 3)
        }
    }

    // ---------------------------------------------------------------- yerel benzetim (pencereli)

    /** [Transport.simulate] ile aynı kinematik; durum kopyalanıp bir noktadan sürdürülebilir. */
    private class St(var s: Double, var fx: Double, var fy: Double, var rx: Double, var ry: Double, var ux: Double, var uy: Double,
                     var hx: Double, var hy: Double, var tx: Double, var ty: Double, var vx: Double, var vy: Double, var phi: Double, var sT: Double) {
        fun copy() = St(s, fx, fy, rx, ry, ux, uy, hx, hy, tx, ty, vx, vy, phi, sT)
    }

    private fun start(spec: Transport.Spec, path: Transport.Route): St {
        val p = path.at(0.0); val Lt = spec.tWheelbase; val Lw = spec.trWheelbase
        val rx = p[0] - p[2] * Lt; val ry = p[1] - p[3] * Lt; val hx = rx + p[2] * spec.kingpin; val hy = ry + p[3] * spec.kingpin
        return St(0.0, p[0], p[1], rx, ry, p[2], p[3], hx, hy, hx - p[2] * Lw, hy - p[3] * Lw, p[2], p[3], 0.0, -Lw)
    }

    /**
     * [st]'den ön dingil [sEnd]'e varana dek sürer; her 0,5 m'de denetim noktalarının koridor taşmasını toplar.
     * [saveAt] verilirse bu yol konumlarında durum kopyaları kaydedilir.
     */
    private fun run(spec: Transport.Spec, c: C, path: Transport.Route, st: St, sEnd: Double, step: Double = 0.2,
                    saveAt: DoubleArray? = null, saved: Array<St?>? = null, rec: Double = 1.0): Double {
        val Lt = spec.tWheelbase; val Lw = spec.trWheelbase; val k = spec.kingpin
        val maxR = Math.toRadians(spec.maxRearSteerDeg)
        val p = DoubleArray(4); val q = DoubleArray(4); val b = DoubleArray(2)
        val pts = ArrayList<Pt>(24)
        var cost = 0.0
        var nextRec = Math.ceil(st.s / rec) * rec
        var si = 0
        if (saveAt != null) while (si < saveAt.size && saveAt[si] < st.s) si++
        var hint = c.axis.nearest(st.fx, st.fy)[0]
        val end = min(sEnd, path.length)
        while (st.s < end - 1e-9) {
            st.s = min(end, st.s + step)
            path.at(st.s, p)
            val nfx = p[0]; val nfy = p[1]
            run {
                val ax = nfx - st.rx; val ay = nfy - st.ry
                val aw = ax * st.ux + ay * st.uy; val disc = aw * aw - (ax * ax + ay * ay) + Lt * Lt
                val lam = aw - Math.sqrt(max(0.0, disc))
                st.rx += st.ux * lam; st.ry += st.uy * lam
                val l = max(hypot(nfx - st.rx, nfy - st.ry), 1e-9); st.ux = (nfx - st.rx) / l; st.uy = (nfy - st.ry) / l
            }
            st.fx = nfx; st.fy = nfy
            st.hx = st.rx + st.ux * k; st.hy = st.ry + st.uy * k
            var phi = 0.0
            if (spec.rearSteer == Transport.RearSteer.TRACKING) {
                val near = if (st.sT < 0) doubleArrayOf(st.sT, 0.0) else path.nearest(st.tx, st.ty, max(0.0, st.sT - 5), min(path.length, st.sT + 5))
                path.at(near[0], q)
                val e = (near[1] / 3.0).coerceIn(-1.0, 1.0)
                var dx = q[2] + q[3] * e; var dy = q[3] - q[2] * e
                val dl = hypot(dx, dy); dx /= dl; dy /= dl
                val want = Math.atan2(st.vx * dy - st.vy * dx, st.vx * dx + st.vy * dy)
                val rate = Math.toRadians(spec.rearSteerRate) * step
                phi = (st.phi + (want - st.phi).coerceIn(-rate, rate)).coerceIn(-maxR, maxR)
                st.phi = phi
            }
            val cs = Math.cos(phi); val sn = Math.sin(phi)
            val wx = st.vx * cs - st.vy * sn; val wy = st.vx * sn + st.vy * cs
            run {
                val ax = st.hx - st.tx; val ay = st.hy - st.ty
                val aw = ax * wx + ay * wy; val disc = aw * aw - (ax * ax + ay * ay) + Lw * Lw
                val lam = aw - Math.sqrt(max(0.0, disc))
                st.tx += wx * lam; st.ty += wy * lam
                val l = max(hypot(st.hx - st.tx, st.hy - st.ty), 1e-9); st.vx = (st.hx - st.tx) / l; st.vy = (st.hy - st.ty) / l
            }
            st.sT = if (st.sT < 0) st.sT + step else path.nearest(st.tx, st.ty, max(0.0, st.sT - 5), min(path.length, st.sT + 5))[0]
            if (saveAt != null && saved != null) while (si < saveAt.size && saveAt[si] <= st.s) { saved[si] = st.copy(); si++ }
            if (st.s >= nextRec - 1e-9) {
                nextRec += rec
                val pose = Transport.Pose(st.s, st.fx, st.fy, st.rx, st.ry, st.hx, st.hy, st.tx, st.ty, st.ux, st.uy, st.vx, st.vy, 0.0, 0.0, 0.0, 0.0)
                // kırma açısı sınırı aşılırsa ceza (çizgi aracı katlanmaya zorlamasın)
                val art = Math.toDegrees(abs(Math.atan2(st.ux * st.vy - st.uy * st.vx, st.ux * st.vx + st.uy * st.vy)))
                if (art > spec.maxArticDeg) cost += (art - spec.maxArticDeg) * 0.3 * rec
                points(spec, pose, pts)
                hint = c.axis.nearest(st.fx, st.fy, max(0.0, hint - 10), min(c.axis.length, hint + 10))[0]
                for (pt in pts) {
                    val nr = c.axis.nearest(pt.x, pt.y, max(0.0, hint - spec.overall - 15), min(c.axis.length, hint + 15))
                    if (nr[0] <= 0.0 || nr[0] >= c.axis.length) continue
                    c.at(nr[0], b)
                    val v = if (nr[1] > b[0]) nr[1] - b[0] else if (-nr[1] > b[1]) -nr[1] - b[1] else 0.0
                    if (v > 0) cost += (v + v * v) * pt.w * rec
                }
            }
        }
        return cost
    }

    private const val LAMBDA = 6.0
    /** [j] çevresindeki ikinci farkların kareleri toplamı (m²). */
    private fun smooth(d: DoubleArray, j: Int): Double {
        var a = 0.0
        for (k in max(1, j - 1)..min(d.size - 2, j + 1)) { val dd = d[k - 1] - 2 * d[k] + d[k + 1]; a += dd * dd }
        return a
    }

    /** Catmull-Rom (C1) kaydırma: kontrol değerlerinden [s]'deki ofset. */
    private fun offAt(d: DoubleArray, h: Double, s: Double): Double {
        val x = s / h; val i = x.toInt().coerceIn(0, d.size - 2); val t = (x - i).coerceIn(0.0, 1.0)
        val p0 = d[max(0, i - 1)]; val p1 = d[i]; val p2 = d[i + 1]; val p3 = d[min(d.size - 1, i + 2)]
        val t2 = t * t; val t3 = t2 * t
        return 0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3)
    }

    private fun buildPath(c: C, d: DoubleArray, h: Double, step: Double = 1.0): DoubleArray {
        val ax = c.axis; val n = ceil(ax.length / step).toInt() + 1
        val out = DoubleArray(2 * n); val q = DoubleArray(4)
        for (i in 0 until n) {
            val s = min(i * step, ax.length)
            val off = if (d.size == 1) d[0] else offAt(d, h, s)
            ax.at(s, q); out[2 * i] = q[0] - q[3] * off; out[2 * i + 1] = q[1] + q[2] * off
        }
        return out
    }

    /** Çizginin [i0, i1] köşe aralığındaki en büyük eğriliği (3 noktalı, ±4 m). */
    private fun maxCurv(xy: DoubleArray, i0: Int = 0, i1: Int = Int.MAX_VALUE): Double {
        val n = xy.size / 2; var best = 0.0
        for (i in max(4, i0) until min(n - 4, i1)) {
            val ax = xy[2 * (i - 4)]; val ay = xy[2 * (i - 4) + 1]; val bx = xy[2 * i]; val by = xy[2 * i + 1]; val cx = xy[2 * (i + 4)]; val cy = xy[2 * (i + 4) + 1]
            val a = hypot(bx - ax, by - ay); val b = hypot(cx - bx, cy - by); val cc = hypot(cx - ax, cy - ay)
            val cr = abs((bx - ax) * (cy - ay) - (by - ay) * (cx - ax))
            val k = if (a * b * cc < 1e-9) 0.0 else 2 * cr / (a * b * cc)
            if (k > best) best = k
        }
        return best
    }

    /**
     * Koridor içinde en iyi sürüş çizgisi: eksenden yanal kaydırma her [h] m'de bir kontrol noktası (Catmull-Rom).
     * Her kontrol noktası için ±adım denenir; yalnız etkilediği pencere (önceki kayıtlı durumdan, çekici dört
     * aralık ötesine ve dorse oradan geçene dek) yeniden simüle edilir. Ön tekerler koridorda kalır, eğrilik
     * direksiyon sınırını aşamaz. Adım 1,0 → 0,5 → 0,25 m küçülür.
     */
    fun optimize(spec: Transport.Spec, c: C, h: Double = 4.0, progress: (Double) -> Unit = {}): Drive {
        val ax = c.axis
        val nCtl = max(2, ceil(ax.length / h).toInt() + 1)
        val d = DoubleArray(nCtl)
        val b = DoubleArray(2)
        val half = spec.tWidth / 2 + 0.15
        val lo = DoubleArray(nCtl); val hi = DoubleArray(nCtl)
        for (j in 0 until nCtl) { c.at(min(j * h, ax.length), b); hi[j] = b[0] - half; lo[j] = -(b[1] - half); if (lo[j] > hi[j]) { val m = (lo[j] + hi[j]) / 2; lo[j] = m; hi[j] = m } }
        for (j in 0 until nCtl) d[j] = 0.0.coerceIn(lo[j], hi[j])
        val kMax = tan(Math.toRadians(spec.maxSteerDeg)) / spec.tWheelbase * 0.92
        val axisXY = buildPath(c, DoubleArray(nCtl), h)
        val axisCost = run(spec, c, Transport.Route(axisXY), start(spec, Transport.Route(axisXY)), Double.MAX_VALUE)
        val tail = spec.overall + 12
        var total = 0.0; var it = 0
        val steps = doubleArrayOf(1.0, 0.5, 0.25)
        val sweeps = steps.size * 2
        for (sw in 0 until sweeps) {
            val delta = steps[sw / 2]
            // tam benzetim: kontrol noktalarının penceresi başındaki durumlar
            val xy = buildPath(c, d, h); val path = Transport.Route(xy)
            val starts = DoubleArray(nCtl) { j -> path.s[min(path.n - 1, max(0, (j - 3) * h.toInt()))] }
            val saved = arrayOfNulls<St>(nCtl)
            total = run(spec, c, path, start(spec, path), Double.MAX_VALUE, saveAt = starts, saved = saved)
            if (total < 1e-4) break
            var improved = false
            // ilk iki kontrol noktası sabit: araç başlangıçta eksen doğrultusunda durur (yaklaşım yolu varsayımı)
            for (j in 2 until nCtl) {
                val s0 = saved[j] ?: start(spec, path)
                val sEnd = path.s[min(path.n - 1, (j + 3) * h.toInt())] + tail
                val i0 = max(0, (j - 3) * h.toInt()); val i1 = (j + 3) * h.toInt()
                val baseXY = buildPath(c, d, h); val baseP = Transport.Route(baseXY)
                val baseK = maxCurv(baseXY, i0, i1)
                val raw = run(spec, c, baseP, s0.copy(), sEnd)
                if (raw <= 0.0 && smooth(d, j) < 1e-6) continue
                // düzgünlük: ikinci farkların karesi (zikzak çizgi gerçekçi değil); kazanç küçükse değiştirme
                val baseC = raw + LAMBDA * smooth(d, j)
                var bestC = baseC - (0.02 + 0.01 * baseC); var bestV = d[j]
                for (sg in doubleArrayOf(1.0, -1.0)) {
                    val v = (d[j] + sg * delta).coerceIn(lo[j], hi[j]); if (abs(v - d[j]) < 1e-6) continue
                    val old = d[j]; d[j] = v
                    val tXY = buildPath(c, d, h)
                    val k = maxCurv(tXY, i0, i1)
                    if (k > max(kMax, baseK) + 1e-6) { d[j] = old; continue }
                    val tc = run(spec, c, Transport.Route(tXY), s0.copy(), sEnd) + LAMBDA * smooth(d, j)
                    d[j] = old
                    if (tc < bestC - 1e-6) { bestC = tc; bestV = v }
                }
                if (bestV != d[j]) { d[j] = bestV; improved = true }
                progress((sw + j.toDouble() / nCtl) / sweeps)
            }
            it = sw + 1
            if (!improved && delta <= steps.last()) break
        }
        val xy = buildPath(c, d, h)
        val fin = run(spec, c, Transport.Route(xy), start(spec, Transport.Route(xy)), Double.MAX_VALUE)
        // iyileşme yoksa eksen (sıfır kaydırma) kullanılır
        return if (fin <= axisCost) Drive(xy, d, h, axisCost, fin, it) else Drive(axisXY, DoubleArray(nCtl), h, axisCost, axisCost, it)
    }

    private class IntList(cap: Int) { var a = IntArray(cap); var n = 0
        fun add(v: Int) { if (n == a.size) a = a.copyOf(n * 2); a[n++] = v }
        fun toArray() = a.copyOf(n) }

    @Suppress("unused") private fun deg(r: Double) = Math.toDegrees(atan(r))
}
