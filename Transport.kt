package com.pega.sahacad

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Rüzgâr türbini parçası taşıma analizi (Android'den bağımsız, test edilebilir).
 *
 * Yöntem (dönüş izi programlarındaki kinematik yaklaşım):
 *  - Çekicinin ön dingil ortası güzergâh eksenini izler; arka dingil "takip eğrisi" (traktris) ile gelir.
 *  - Dorse, beşinci teker (king pin) noktasından çekilir; arka dingil grubu sabit ya da güzergâhı izleyen
 *    arka dümenli (en büyük dümen açısıyla sınırlı) olabilir.
 *  - Her 0,5 m'de bir konum kaydedilir; teker, gövde, yük ve güvenlik payı izleri ızgaraya işlenir,
 *    dış çizgileri çıkarılır (yol dışı genişletme ve taşma alanları m² olarak).
 *  - Arazi modeli varsa: boyuna eğim, düşey kurb K, dingil altı yan eğim, dorse altı sürtme,
 *    kanat ucunun yere yaklaşması; çizimden seçilen katmanlardaki engeller.
 *
 * Şablon değerleri kamuya açık güzergâh raporlarından alınmıştır; raporda yazmayan ölçüler
 * (dingil aralığı vb.) türetilmiş ya da varsayılmıştır ve [Spec.assumed] içinde açıkça belirtilir.
 */
object Transport {

    enum class RearSteer { NONE, TRACKING }

    class Spec(
        var name: String,
        /** değerlerin kaynağı */
        var source: String,
        /** varsayılan / türetilen değerler (raporda olmayanlar) */
        var assumed: String,
        // çekici
        var tFrontOH: Double, var tWheelbase: Double, var tRearOH: Double, var tWidth: Double,
        var maxSteerDeg: Double,
        /** beşinci teker: arka dingil ortasının önünde (+) */
        var kingpin: Double,
        // dorse
        /** king pin → arka dingil grubu ortası */
        var trWheelbase: Double, var trWidth: Double,
        /** dorse kasasının arka dingil ortasından geriye uzunluğu */
        var trRearOH: Double,
        /** arka dingil grubu boyu (ilk–son dingil) */
        var trAxleSpread: Double,
        var maxArticDeg: Double, var rearSteer: RearSteer, var maxRearSteerDeg: Double,
        /** en küçük gövde yerden yüksekliği (m) */
        var clearance: Double,
        // yük
        var loadName: String, var loadLen: Double,
        /** en geniş kesit (kanatta kök/kiriş) */
        var loadW: Double,
        /** yükün arka dingil ortasından geriye taşması */
        var loadRearOH: Double,
        /** taşan kısmın alt yüzü yerden yüksekliği (düz zeminde) */
        var loadUnderH: Double,
        /** yüklü toplam yükseklik */
        var loadTopH: Double,
        /** güvenlik payı (zarf) */
        var envelope: Double,
        /** yük kanat mı (sivrilen biçim) */
        var blade: Boolean = true,
        /** arka dümen dönüş hızı (°/m): uçtan uca 120° / (6 s × 5 km/sa) ≈ 14 */
        var rearSteerRate: Double = 14.0
    ) {
        fun copy(name: String = this.name) = Spec(name, source, assumed, tFrontOH, tWheelbase, tRearOH, tWidth, maxSteerDeg, kingpin,
            trWheelbase, trWidth, trRearOH, trAxleSpread, maxArticDeg, rearSteer, maxRearSteerDeg, clearance,
            loadName, loadLen, loadW, loadRearOH, loadUnderH, loadTopH, envelope, blade, rearSteerRate)
        /** çekici önünden king pine */
        val frontToKingpin get() = tFrontOH + tWheelbase - kingpin
        /** toplam uzunluk (çekici önü → en arka nokta) */
        val overall get() = max(frontToKingpin + trWheelbase + max(trRearOH, loadRearOH), frontToKingpin - (loadLen - loadRearOH - trWheelbase))
    }

    class Rules(
        var name: String, var source: String,
        /** yol genişliği (m); eksenin iki yanına yarısı */
        var roadWidth: Double,
        /** en büyük boyuna eğim (%), NaN: denetlenmez */
        var maxGrade: Double = Double.NaN,
        /** en büyük yan eğim (%) */
        var maxCross: Double = Double.NaN,
        /** en küçük düşey kurb K (m/%) */
        var minK: Double = Double.NaN,
        /** en küçük eksen yarıçapı (m) */
        var minRadius: Double = Double.NaN,
        /** üst engel serbest yüksekliği (m) */
        var overheadH: Double = Double.NaN
    ) {
        fun copy(name: String = this.name) = Rules(name, source, roadWidth, maxGrade, maxCross, minK, minRadius, overheadH)
    }

    // ------------------------------------------------------------------ şablonlar
    private val SRC_MARRI get() = Tr("Marri Wind Farm, Route Assessment and Site Access Review (Appendix G, EPA WA): Goldwind GWH182-8.0, 91 m kanat")
    private val SRC_ACKRON get() = Tr("Ackron Wind Farm, Abnormal Load Route Assessment (Statkraft, Vol.3 A11.1): Vestas V136, 66,66 m kanat, Superwing dorse")
    private const val SRC_REDINGTON = "Redington Wind, Narrow Road Specification (Maine LUPC): Vestas V80/V90"

    /** Kanat uzunluğu L için genel şablon: kaynaktaki kural "kanadın üçte biri arka dingilden taşar". */
    fun generic(L: Double): Spec = Spec(
        String.format(I18n.loc, Tr("Kanat %.0f m · genel"), L),
        Tr("{0} · \"kanadın üçte biri arka dingillerin arkasına taşar\" kuralı ve aynı rapordaki çekici/dorse değerleri", SRC_MARRI),
        Tr("Kanat boyuna göre ölçeklendi: arka taşma L/3, kök king pin üzerinde. Çekici ön çıkıntı 1,4 m, dingil aralığı 4,0 m, ") +
            Tr("beşinci teker 0,5 m; dorse arka dingil grubu 5,4 m (4 dingil × 1,8 m aralık), arka dümen ±60° (teleskopik kanat dorselerinde yaygın), dümen hızı 14°/m (Marri: uçtan uca 6 s, 5 km/sa), ") +
            Tr("en büyük kiriş L/18, yerden yükseklik 0,35 m varsayılmıştır."),
        tFrontOH = 1.4, tWheelbase = 4.0, tRearOH = 1.3, tWidth = 2.5, maxSteerDeg = 40.0, kingpin = 0.5,
        trWheelbase = L * 2 / 3, trWidth = 3.0, trRearOH = 1.5, trAxleSpread = 5.4,
        maxArticDeg = 40.0, rearSteer = RearSteer.TRACKING, maxRearSteerDeg = 60.0, clearance = 0.35,
        loadName = Tr("Kanat"), loadLen = L, loadW = max(3.0, L / 18), loadRearOH = L / 3, loadUnderH = 1.8, loadTopH = 5.0, envelope = 0.5)

    val SPECS: List<Spec> by lazy { listOf(
        Spec(Tr("Kanat 91 m · GW182 (Marri)"), SRC_MARRI,
            Tr("Raporda: toplam 103,1 m, çekici 6,7 m × 2,5 m, dorse genişliği 3,4 m, kanat genişliği 5 m, dümen ve kırma açısı 40°, ") +
                Tr("arka taşma 31,8 m, taşma yüksekliği ≈1,8 m, yüklü yükseklik ≤5 m, zarf 0,5 m. Türetilen/varsayılan: çekici ön çıkıntı 1,4 m, ") +
                Tr("dingil aralığı 4,0 m, beşinci teker 0,5 m → dorse dingil mesafesi 66,4 m (103,1 − 31,8 − 4,9); arka dingil grubu 5,4 m ") +
                Tr("(raporda dingil aralığı 1,8 m), arka dümen ±60° · 14°/m (raporda uçtan uca 6 s, dönüş hızı 5 km/sa), yerden yükseklik 0,35 m."),
            tFrontOH = 1.4, tWheelbase = 4.0, tRearOH = 1.3, tWidth = 2.5, maxSteerDeg = 40.0, kingpin = 0.5,
            trWheelbase = 66.4, trWidth = 3.4, trRearOH = 1.5, trAxleSpread = 5.4,
            maxArticDeg = 40.0, rearSteer = RearSteer.TRACKING, maxRearSteerDeg = 60.0, clearance = 0.35,
            loadName = Tr("Kanat"), loadLen = 91.0, loadW = 5.0, loadRearOH = 31.8, loadUnderH = 1.8, loadTopH = 5.0, envelope = 0.5),
        Spec(Tr("Kanat 66,7 m · V136 (Ackron)"), SRC_ACKRON,
            Tr("Raporda: toplam 71,38 m, araç boyu 62,62 m, kanat 66,66 m, araç arkasından taşma 8,8 m, genişlik 4,12 m, yükseklik 4,28 m, ") +
                Tr("gövde yerden yüksekliği 0,36 m, iz genişliği 2,74 m, güvenlik payı 0,75 m. Türetilen/varsayılan: çekici ön çıkıntı 1,4 m, ") +
                Tr("dingil aralığı 4,0 m, beşinci teker 0,5 m, araç sonu arka dingil ortasının 2,0 m gerisinde → dorse dingil mesafesi 55,7 m, ") +
                Tr("dingilden taşma 10,8 m; dümen 40°, kırma 40°, arka dümen ±60°, taşma yüksekliği 1,8 m (Marri raporundan)."),
            tFrontOH = 1.4, tWheelbase = 4.0, tRearOH = 1.3, tWidth = 2.5, maxSteerDeg = 40.0, kingpin = 0.5,
            trWheelbase = 55.72, trWidth = 2.74, trRearOH = 2.0, trAxleSpread = 5.4,
            maxArticDeg = 40.0, rearSteer = RearSteer.TRACKING, maxRearSteerDeg = 60.0, clearance = 0.36,
            loadName = Tr("Kanat"), loadLen = 66.66, loadW = 4.12, loadRearOH = 10.76, loadUnderH = 1.8, loadTopH = 4.28, envelope = 0.75),
        generic(70.0), generic(80.0), generic(85.0)
    ) }

    val RULES: List<Rules> by lazy { listOf(
        Rules(Tr("GW182 · Marri"), Tr("{0} · Tablo 2 ve üst geçit bölümü", SRC_MARRI), roadWidth = 5.5, maxGrade = 9.0, minK = 9.0, minRadius = Double.NaN, overheadH = 6.8),
        Rules(Tr("Vestas V80/V90 · dar yol"), Tr("{0}: 12 ft yol + 2 × 2 ft omuz, en büyük eğim %14, yan eğim %5, dış yarıçap ≥ 115 ft", SRC_REDINGTON),
            roadWidth = 4.88, maxGrade = 14.0, maxCross = 5.0, minRadius = 35.05 - 2.44),
        Rules(Tr("Mevcut yol · yalnız geometri"), Tr("Kural denetimi yok; yalnızca dönüş izi ve araç sınırları"), roadWidth = 7.0)
    ) }

    // ------------------------------------------------------------------ güzergâh
    class Route(xyIn: DoubleArray) {
        val x: DoubleArray; val y: DoubleArray; val s: DoubleArray
        init {
            val xs = ArrayList<Double>(); val ys = ArrayList<Double>()
            var i = 0
            while (i + 1 < xyIn.size) {
                val px = xyIn[i]; val py = xyIn[i + 1]
                if (px.isNaN() || py.isNaN()) { i += 2; continue }
                if (xs.isEmpty() || hypot(px - xs.last(), py - ys.last()) > 1e-6) { xs.add(px); ys.add(py) }
                i += 2
            }
            x = xs.toDoubleArray(); y = ys.toDoubleArray()
            s = DoubleArray(x.size)
            for (k in 1 until x.size) s[k] = s[k - 1] + hypot(x[k] - x[k - 1], y[k] - y[k - 1])
        }
        val length get() = if (s.isEmpty()) 0.0 else s.last()
        val n get() = x.size

        private fun seg(t: Double): Int {
            if (t <= 0) return 0
            if (t >= length) return n - 2
            var lo = 0; var hi = n - 1
            while (hi - lo > 1) { val m = (lo + hi) / 2; if (s[m] <= t) lo = m else hi = m }
            return lo
        }
        /** konum ve birim teğet: [x, y, tx, ty]; uçlardan dışarıda doğrusal uzatılır */
        fun at(t: Double, out: DoubleArray = DoubleArray(4)): DoubleArray {
            val k = seg(t); val l = max(s[k + 1] - s[k], 1e-12)
            val tx = (x[k + 1] - x[k]) / l; val ty = (y[k + 1] - y[k]) / l
            val d = t - s[k]
            out[0] = x[k] + tx * d; out[1] = y[k] + ty * d; out[2] = tx; out[3] = ty
            return out
        }
        /** (x,y)'ye en yakın nokta: [s, işaretli uzaklık (sol +)]; [s0,s1] aralığında aranır */
        fun nearest(px: Double, py: Double, s0: Double = 0.0, s1: Double = length): DoubleArray {
            var best = Double.MAX_VALUE; var bs = 0.0; var bd = 0.0
            val k0 = seg(s0); val k1 = seg(s1)
            for (k in k0..k1) {
                val ax = x[k]; val ay = y[k]; val dx = x[k + 1] - ax; val dy = y[k + 1] - ay
                val l2 = dx * dx + dy * dy; if (l2 < 1e-18) continue
                val u = (((px - ax) * dx + (py - ay) * dy) / l2).coerceIn(0.0, 1.0)
                val qx = ax + dx * u; val qy = ay + dy * u
                val d = hypot(px - qx, py - qy)
                if (d < best) { best = d; bs = s[k] + u * sqrt(l2); bd = if (dx * (py - ay) - dy * (px - ax) >= 0) d else -d }
            }
            return doubleArrayOf(bs, bd)
        }
        /** üç noktalı çember yarıçapı (±c m), en küçüğü ve yeri */
        fun minRadius(c: Double = 10.0): DoubleArray {
            var best = Double.MAX_VALUE; var at = 0.0
            val a = DoubleArray(4); val b = DoubleArray(4); val d = DoubleArray(4)
            var t = c
            while (t <= length - c) {
                at(t - c, a); at(t, b); at(t + c, d)
                val r = circumR(a[0], a[1], b[0], b[1], d[0], d[1])
                if (r < best) { best = r; at = t }
                t += 1.0
            }
            return doubleArrayOf(best, at)
        }
    }

    private fun circumR(ax: Double, ay: Double, bx: Double, by: Double, cx: Double, cy: Double): Double {
        val a = hypot(bx - cx, by - cy); val b = hypot(ax - cx, ay - cy); val c = hypot(ax - bx, ay - by)
        val area2 = abs((bx - ax) * (cy - ay) - (by - ay) * (cx - ax))
        return if (area2 < 1e-9) Double.MAX_VALUE else a * b * c / (2 * area2)
    }

    // ------------------------------------------------------------------ kinematik
    /** Kaydedilen bir konum (dünya koordinatı). u: çekici ekseni (ileri), v: dorse ekseni (ileri). */
    class Pose(val s: Double,
               val fx: Double, val fy: Double, val rx: Double, val ry: Double,
               val hx: Double, val hy: Double, val tx: Double, val ty: Double,
               val ux: Double, val uy: Double, val vx: Double, val vy: Double,
               /** derece: çekici dümeni, kırma, arka dümen (uygulanan), arka dümen (istenen) */
               val steer: Double, val artic: Double, val rear: Double, val rearWanted: Double)

    private fun ang(ax: Double, ay: Double, bx: Double, by: Double) = Math.toDegrees(atan2(ax * by - ay * bx, ax * bx + ay * by))

    /**
     * Güzergâh boyunca araç kinematiği. Başlangıçta araç ilk doğrultu üzerinde düz durur (yaklaşım yolu),
     * ön dingil güzergâhın sonuna varınca biter. [rec] aralıkla konum kaydeder.
     */
    fun simulate(spec: Spec, route: Route, step: Double = 0.05, rec: Double = 0.5): List<Pose> {
        val out = ArrayList<Pose>()
        if (route.n < 2 || route.length < 1.0) return out
        val Lt = spec.tWheelbase; val Lw = spec.trWheelbase; val k = spec.kingpin
        val p = DoubleArray(4)
        route.at(0.0, p)
        val t0x = p[2]; val t0y = p[3]
        // başlangıç: tümü ilk doğrultuda
        var fx = p[0]; var fy = p[1]
        var rx = fx - t0x * Lt; var ry = fy - t0y * Lt
        var ux = t0x; var uy = t0y
        var hx = rx + ux * k; var hy = ry + uy * k
        var tx = hx - t0x * Lw; var ty = hy - t0y * Lw
        var vx = t0x; var vy = t0y
        var sT = -Lw   // arka dingilin güzergâh üzerindeki yaklaşık yeri (arama ipucu)
        var lastRec = -1e9
        var phiPrev = 0.0
        var s = 0.0
        val maxR = Math.toRadians(spec.maxRearSteerDeg)
        while (true) {
            route.at(s, p)
            val nfx = p[0]; val nfy = p[1]; val ptx = p[2]; val pty = p[3]
            // çekici arka dingili: kendi ekseni doğrultusunda kayar (|F−R| = Lt)
            run {
                val ax = nfx - rx; val ay = nfy - ry
                val aw = ax * ux + ay * uy; val disc = aw * aw - (ax * ax + ay * ay) + Lt * Lt
                val lam = aw - sqrt(max(0.0, disc))
                rx += ux * lam; ry += uy * lam
                val l = max(hypot(nfx - rx, nfy - ry), 1e-9); ux = (nfx - rx) / l; uy = (nfy - ry) / l
            }
            fx = nfx; fy = nfy
            hx = rx + ux * k; hy = ry + uy * k
            // dorse arka dümeni
            var phi = 0.0; var phiWanted = 0.0
            if (spec.rearSteer == RearSteer.TRACKING) {
                val near = if (sT < 0) doubleArrayOf(sT, 0.0) else route.nearest(tx, ty, max(0.0, sT - 5), min(route.length, sT + 5))
                val q = DoubleArray(4); route.at(near[0], q)
                // hedef: güzergâh teğeti + eksene geri dönüş düzeltmesi (sol + uzaklıkta sağa yönel)
                val e = (near[1] / 3.0).coerceIn(-1.0, 1.0)
                var dx = q[2] + q[3] * e; var dy = q[3] - q[2] * e
                val dl = hypot(dx, dy); dx /= dl; dy /= dl
                phiWanted = Math.toRadians(ang(vx, vy, dx, dy))
                // hidrolik dümen hızı sınırlı: uçtan uca 6 s, 5 km/sa (Marri raporu) → ≈ 14°/m
                val rate = Math.toRadians(spec.rearSteerRate) * step
                phi = (phiPrev + (phiWanted - phiPrev).coerceIn(-rate, rate)).coerceIn(-maxR, maxR)
                phiPrev = phi
            }
            val wx = vx * cos(phi) - vy * sin(phi); val wy = vx * sin(phi) + vy * cos(phi)
            run {
                val ax = hx - tx; val ay = hy - ty
                val aw = ax * wx + ay * wy; val disc = aw * aw - (ax * ax + ay * ay) + Lw * Lw
                val lam = aw - sqrt(max(0.0, disc))
                tx += wx * lam; ty += wy * lam
                val l = max(hypot(hx - tx, hy - ty), 1e-9); vx = (hx - tx) / l; vy = (hy - ty) / l
            }
            sT = if (sT < 0) sT + step else route.nearest(tx, ty, max(0.0, sT - 5), min(route.length, sT + 5))[0]
            if (s - lastRec >= rec - 1e-9 || s >= route.length) {
                out.add(Pose(s, fx, fy, rx, ry, hx, hy, tx, ty, ux, uy, vx, vy,
                    ang(ux, uy, ptx, pty), ang(ux, uy, vx, vy), Math.toDegrees(phi), Math.toDegrees(phiWanted)))
                lastRec = s
            }
            if (s >= route.length) break
            s = min(route.length, s + step)
        }
        return out
    }

    // ------------------------------------------------------------------ ayak izi çokgenleri
    /** Eksen boyunca dikdörtgen: a noktası, d yönü, [b0,b1] boyuna, ±hw enine (+pay). */
    private fun rect(ax: Double, ay: Double, dx: Double, dy: Double, b0: Double, b1: Double, hw: Double, m: Double = 0.0): DoubleArray {
        val nx = -dy; val ny = dx
        val p0 = b0 - m; val p1 = b1 + m; val w = hw + m
        return doubleArrayOf(
            ax + dx * p0 + nx * w, ay + dy * p0 + ny * w,
            ax + dx * p1 + nx * w, ay + dy * p1 + ny * w,
            ax + dx * p1 - nx * w, ay + dy * p1 - ny * w,
            ax + dx * p0 - nx * w, ay + dy * p0 - ny * w)
    }

    /** Yük (kanat) ayak izi: kökte tam genişlik, boyun %25'inden sonra uca doğru %35'e incelir. */
    private fun loadPoly(spec: Spec, p: Pose, m: Double = 0.0): DoubleArray {
        val tipB = -spec.loadRearOH; val rootB = spec.loadLen - spec.loadRearOH
        if (!spec.blade) return rect(p.tx, p.ty, p.vx, p.vy, tipB, rootB, spec.loadW / 2, m)
        val nx = -p.vy; val ny = p.vx
        val w0 = spec.loadW / 2 + m; val w1 = spec.loadW * 0.175 + m
        val mid = rootB - spec.loadLen * 0.25
        val bs = doubleArrayOf(rootB + m, mid, tipB - m)
        val ws = doubleArrayOf(w0, w0, w1)
        val out = DoubleArray(12)
        for (i in 0..2) { out[2 * i] = p.tx + p.vx * bs[i] + nx * ws[i]; out[2 * i + 1] = p.ty + p.vy * bs[i] + ny * ws[i] }
        for (i in 0..2) { val j = 2 - i; out[6 + 2 * i] = p.tx + p.vx * bs[j] - nx * ws[j]; out[6 + 2 * i + 1] = p.ty + p.vy * bs[j] - ny * ws[j] }
        return out
    }

    const val TYRE_W = 0.6
    const val TYRE_D = 1.1

    /** Teker grupları: çekici ön, çekici arka (tandem), dorse arka grup; her biri sol/sağ. */
    fun wheelPolys(spec: Spec, p: Pose): List<DoubleArray> {
        val out = ArrayList<DoubleArray>()
        val tOff = spec.tWidth / 2 - TYRE_W / 2; val trOff = spec.trWidth / 2 - TYRE_W / 2
        for (sd in intArrayOf(-1, 1)) {
            out += rect(p.fx + -p.uy * tOff * sd, p.fy + p.ux * tOff * sd, p.ux, p.uy, -TYRE_D / 2, TYRE_D / 2, TYRE_W / 2)
            out += rect(p.rx + -p.uy * tOff * sd, p.ry + p.ux * tOff * sd, p.ux, p.uy, -0.7 - TYRE_D / 2, 0.7 + TYRE_D / 2, TYRE_W / 2)
            out += rect(p.tx + -p.vy * trOff * sd, p.ty + p.vx * trOff * sd, p.vx, p.vy, -spec.trAxleSpread / 2 - TYRE_D / 2, spec.trAxleSpread / 2 + TYRE_D / 2, TYRE_W / 2)
        }
        return out
    }

    fun bodyPolys(spec: Spec, p: Pose, m: Double = 0.0): List<DoubleArray> = listOf(
        rect(p.rx, p.ry, p.ux, p.uy, -spec.tRearOH, spec.tWheelbase + spec.tFrontOH, spec.tWidth / 2, m),
        rect(p.tx, p.ty, p.vx, p.vy, -spec.trRearOH, spec.trWheelbase + 1.0, spec.trWidth / 2, m))

    fun loadOutline(spec: Spec, p: Pose) = loadPoly(spec, p)

    // ------------------------------------------------------------------ ızgara
    /** Seyrek hücre kümesi (açık adresleme, Long anahtar). */
    class CellSet(val cell: Double) {
        private var keys = LongArray(1 shl 14); private var used = BooleanArray(1 shl 14)
        var size = 0; private set
        private fun key(ix: Int, iy: Int) = (ix.toLong() shl 32) or (iy.toLong() and 0xFFFFFFFFL)
        private fun h(k: Long): Int { var z = k * -0x61c8864680b583ebL; z = z xor (z ushr 29); return z.toInt() }
        fun add(ix: Int, iy: Int): Boolean {
            if (size * 2 >= keys.size) grow()
            val k = key(ix, iy); var i = h(k) and (keys.size - 1)
            while (used[i]) { if (keys[i] == k) return false; i = (i + 1) and (keys.size - 1) }
            used[i] = true; keys[i] = k; size++; return true
        }
        fun has(ix: Int, iy: Int): Boolean {
            val k = key(ix, iy); var i = h(k) and (keys.size - 1)
            while (used[i]) { if (keys[i] == k) return true; i = (i + 1) and (keys.size - 1) }
            return false
        }
        fun hasXY(x: Double, y: Double) = has(floor(x / cell).toInt(), floor(y / cell).toInt())
        private fun grow() {
            val ok = keys; val ou = used
            keys = LongArray(ok.size * 2); used = BooleanArray(ok.size * 2); size = 0
            for (i in ok.indices) if (ou[i]) add((ok[i] shr 32).toInt(), ok[i].toInt())
        }
        fun forEach(f: (Int, Int) -> Unit) { for (i in keys.indices) if (used[i]) f((keys[i] shr 32).toInt(), keys[i].toInt()) }
        val area get() = size * cell * cell

        /** Çokgeni (x,y çiftleri) tarama satırıyla doldurur: hücre merkezi içerideyse. */
        fun fill(poly: DoubleArray) {
            val n = poly.size / 2
            var y0 = Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
            for (i in 0 until n) { y0 = min(y0, poly[2 * i + 1]); y1 = max(y1, poly[2 * i + 1]) }
            val iy0 = floor(y0 / cell - 0.5).toInt() + 1; val iy1 = floor(y1 / cell - 0.5).toInt()
            val xs = DoubleArray(n)
            for (iy in iy0..iy1) {
                val yc = (iy + 0.5) * cell; var m = 0
                for (i in 0 until n) {
                    val ax = poly[2 * i]; val ay = poly[2 * i + 1]; val j = (i + 1) % n; val bx = poly[2 * j]; val by = poly[2 * j + 1]
                    if ((ay <= yc && by > yc) || (by <= yc && ay > yc)) xs[m++] = ax + (yc - ay) / (by - ay) * (bx - ax)
                }
                java.util.Arrays.sort(xs, 0, m)
                var q = 0
                while (q + 1 < m) {
                    val ix0 = floor(xs[q] / cell - 0.5).toInt() + 1; val ix1 = floor(xs[q + 1] / cell - 0.5).toInt()
                    for (ix in ix0..ix1) add(ix, iy)
                    q += 2
                }
            }
        }

        /** Dış/iç sınır halkaları (dünya koordinatı, x,y çiftleri), basitleştirilmiş. */
        fun outlines(tol: Double = cell * 0.75): List<DoubleArray> {
            // yönlü kenarlar: hücre saat yönü tersine; komşu doluysa kenar yok
            val next = HashMap<Long, MutableList<Long>>()
            fun vk(ix: Int, iy: Int) = (ix.toLong() shl 32) or (iy.toLong() and 0xFFFFFFFFL)
            fun edge(a: Long, b: Long) { next.getOrPut(a) { ArrayList(1) }.add(b) }
            forEach { ix, iy ->
                if (!has(ix, iy - 1)) edge(vk(ix, iy), vk(ix + 1, iy))
                if (!has(ix + 1, iy)) edge(vk(ix + 1, iy), vk(ix + 1, iy + 1))
                if (!has(ix, iy + 1)) edge(vk(ix + 1, iy + 1), vk(ix, iy + 1))
                if (!has(ix - 1, iy)) edge(vk(ix, iy + 1), vk(ix, iy))
            }
            val rings = ArrayList<DoubleArray>()
            while (next.isNotEmpty()) {
                val start = next.keys.first()
                val pts = ArrayList<Double>()
                var cur = start
                var guard = 0
                while (guard++ < 10_000_000) {
                    pts.add((cur shr 32).toInt() * cell); pts.add(cur.toInt() * cell)
                    val lst = next[cur] ?: break
                    val nx = lst.removeAt(lst.size - 1)
                    if (lst.isEmpty()) next.remove(cur)
                    cur = nx
                    if (cur == start) break
                }
                if (pts.size >= 6) rings += simplifyRing(pts.toDoubleArray(), tol)
            }
            return rings
        }
    }

    /** Kapalı halka Douglas–Peucker. */
    fun simplifyRing(p: DoubleArray, tol: Double): DoubleArray {
        val n = p.size / 2
        if (n < 4) return p
        // en uzak iki noktadan böl
        var far = 0; var fd = -1.0
        for (i in 0 until n) { val d = hypot(p[2 * i] - p[0], p[2 * i + 1] - p[1]); if (d > fd) { fd = d; far = i } }
        val keep = BooleanArray(n); keep[0] = true; keep[far] = true
        fun dp(a: Int, b: Int) {
            val stack = ArrayDeque<IntArray>(); stack.add(intArrayOf(a, b))
            while (stack.isNotEmpty()) {
                val (i0, i1) = stack.removeLast().let { it[0] to it[1] }
                val ax = p[2 * i0]; val ay = p[2 * i0 + 1]; val bx = p[2 * (i1 % n)]; val by = p[2 * (i1 % n) + 1]
                val dx = bx - ax; val dy = by - ay; val l = max(hypot(dx, dy), 1e-12)
                var md = -1.0; var mi = -1
                for (k in i0 + 1 until i1) { val q = k % n; val d = abs((p[2 * q] - ax) * dy - (p[2 * q + 1] - ay) * dx) / l; if (d > md) { md = d; mi = k } }
                if (mi >= 0 && md > tol) { keep[mi % n] = true; stack.add(intArrayOf(i0, mi)); stack.add(intArrayOf(mi, i1)) }
            }
        }
        dp(0, far); dp(far, n)
        val out = ArrayList<Double>()
        for (i in 0 until n) if (keep[i]) { out.add(p[2 * i]); out.add(p[2 * i + 1]) }
        return out.toDoubleArray()
    }

    fun ringArea(r: DoubleArray): Double {
        var a = 0.0; val n = r.size / 2
        for (i in 0 until n) { val j = (i + 1) % n; a += r[2 * i] * r[2 * j + 1] - r[2 * j] * r[2 * i + 1] }
        return a / 2
    }

    // ------------------------------------------------------------------ sonuç
    /** Sorun türleri */
    object K {
        val STEER get() = Tr("Dümen açısı yetmiyor")
        val ARTIC get() = Tr("Kırma açısı aşılıyor")
        val REAR get() = Tr("Arka dümen sınırda (dorse izi kayıyor)")
        val WIDEN get() = Tr("Yol genişletmesi gerekli")
        val GRADE get() = Tr("Boyuna eğim sınırı aşılıyor")
        val KVAL get() = Tr("Düşey kurb dar (K küçük)")
        val CROSS get() = Tr("Yan eğim sınırı aşılıyor")
        val BELLY get() = Tr("Dorse altı yere sürtüyor")
        val TIP get() = Tr("Kanat ucu yere yaklaşıyor")
        val RADIUS get() = Tr("Eksen yarıçapı küçük")
        val OBST_W get() = Tr("Teker izinde engel")
        val OBST_B get() = Tr("Araç gövdesi / yük izinde engel")
        val OBST_L get() = Tr("Kanat taşma alanında engel")
        val OBST_M get() = Tr("Güvenlik payı içinde engel")
        val EDGE get() = Tr("Teker yol kenarını aşıyor")
        val OVER get() = Tr("Üst engel (yükseklik ölçülmeli)")
        val OUT get() = Tr("Arazi modeli dışında")
    }

    class Issue(val kind: String, val sev: Int, val s0: Double, val s1: Double, val x: Double, val y: Double, val value: Double, val text: String)

    class Profile(val s: DoubleArray, val z: DoubleArray, val grade: DoubleArray, val k: DoubleArray)

    class Result(
        val spec: Spec, val rules: Rules, val route: Route, val poses: List<Pose>,
        val wheelRings: List<DoubleArray>, val bodyRings: List<DoubleArray>, val loadRings: List<DoubleArray>, val marginRings: List<DoubleArray>,
        val widenRings: List<DoubleArray>, val oversailRings: List<DoubleArray>,
        val widenArea: Double, val oversailArea: Double, val sweptArea: Double,
        val issues: List<Issue>, val profile: Profile?,
        val maxSteer: Double, val maxArtic: Double, val maxRear: Double,
        val maxGrade: Double, val minK: Double, val maxCross: Double, val minBelly: Double, val minTip: Double,
        val minRadius: Double, val minRadiusAt: Double,
        /** her konumda kanat ucu ve dorse altı en küçük açıklık (NaN: model yok) */
        val tipClear: DoubleArray, val bellyClear: DoubleArray
    ) {
        val errors get() = issues.count { it.sev >= 2 }
        val warnings get() = issues.count { it.sev == 1 }
        /** yol koridoru (gerçek kenarlar ya da varsayılan genişlik) */
        var corridor: TransportCorridor.C? = null
        /** referans eksen (kullanıcının verdiği); [route] sürüş çizgisidir */
        var axis: DoubleArray? = null
        /** sürüş çizgisi koridor içinde kendiliğinden bulundu mu */
        var autoLine = false
        /** karşılaştırma: aynı araç eksenden sürülseydi (genişletme ve taşma m², hata sayısı) */
        var axisWiden = Double.NaN; var axisOver = Double.NaN; var axisErrors = -1
    }

    /**
     * Koridorlu tam analiz: kenarlar verildiyse gerçek koridor, yoksa kural setindeki genişlik. Önce araç eksenden
     * sürülür (karşılaştırma), sonra koridor içinde en iyi sürüş çizgisi bulunup asıl analiz onunla yapılır.
     */
    fun analyzeAuto(spec: Spec, rules: Rules, axisXY: DoubleArray, tin: TinModel?, obstacles: List<Obstacles>, edgeSegs: DoubleArray?,
                    auto: Boolean = true, progress: (Double) -> Unit = {}): Result {
        val half = rules.roadWidth / 2
        val c = if (edgeSegs != null && edgeSegs.size >= 4) TransportCorridor.fromEdges(axisXY, edgeSegs, half) else TransportCorridor.constant(axisXY, half)
        progress(0.02)
        val base = analyze(spec, rules, axisXY, if (auto) null else tin, obstacles, progress = { progress(0.02 + it * (if (auto) 0.18 else 0.96)) }, corridor = c)
        base.corridor = c; base.axis = axisXY
        if (!auto) return base
        val drive = TransportCorridor.optimize(spec, c) { progress(0.2 + it * 0.35) }
        val r = analyze(spec, rules, drive.xy, tin, obstacles, progress = { progress(0.55 + it * 0.45) }, corridor = c)
        r.corridor = c; r.axis = axisXY; r.autoLine = true
        r.axisWiden = base.widenArea; r.axisOver = base.oversailArea; r.axisErrors = base.errors
        return r
    }

    /** Çizimden engel: segmentler (x0,y0,x1,y1 dörtlüleri) ve noktalar; katman adı raporda görünür. */
    class Obstacles(val name: String, val segs: DoubleArray, val pts: DoubleArray, val overhead: Boolean = false, val roadEdge: Boolean = false)

    /**
     * Tam analiz. [tin] null ise yalnızca düzlem kontrolleri yapılır.
     * [progress] 0..1 ilerleme bildirir.
     */
    fun analyze(spec: Spec, rules: Rules, routeXY: DoubleArray, tin: TinModel?, obstacles: List<Obstacles> = emptyList(),
                cell: Double = 0.2, progress: (Double) -> Unit = {}, corridor: TransportCorridor.C? = null): Result {
        val route = Route(routeXY)
        val poses = simulate(spec, route)
        val issues = ArrayList<Issue>()
        // --- ızgaralar
        val W = CellSet(cell); val B = CellSet(cell); val L = CellSet(cell); val M = CellSet(cell)
        // süpürme: ilk ve son konum tam doldurulur, arada her kenarın iki konum arasında taradığı dörtgen
        var pw: List<DoubleArray>? = null; var pb: List<DoubleArray>? = null; var pl: List<DoubleArray>? = null; var pm: List<DoubleArray>? = null
        for ((i, p) in poses.withIndex()) {
            val w = wheelPolys(spec, p); val b = bodyPolys(spec, p); val l = listOf(loadPoly(spec, p))
            val m = if (spec.envelope > 0) bodyPolys(spec, p, spec.envelope) + listOf(loadPoly(spec, p, spec.envelope)) else emptyList()
            val last = i == poses.size - 1
            sweep(W, pw, w, last); sweep(B, pb, b, last); sweep(L, pl, l, last); sweep(M, pm, m, last)
            pw = w; pb = b; pl = l; pm = m
            if (i % 50 == 0) progress(0.6 * i / poses.size)
        }
        // --- yol dışı: eksenden uzaklık > yarı genişlik
        val half = rules.roadWidth / 2
        // yaklaşım: araç başlangıçta ilk doğrultuda düz durur → o kesim de yol sayılır
        val segIdx = SegGrid(run {
            val q = route.at(0.0); val back = spec.overall + 5
            Route(doubleArrayOf(q[0] - q[2] * back, q[1] - q[3] * back) + DoubleArray(route.n * 2) { if (it % 2 == 0) route.x[it / 2] else route.y[it / 2] })
        }, 10.0)
        val widen = CellSet(cell); val over = CellSet(cell); val swept = CellSet(cell)
        // koridor verildiyse (yolun gerçek kenarları ya da varsayılan genişlik) yol içi = koridor çokgenleri
        val corr: CellSet? = corridor?.let { c -> CellSet(cell).also { cs -> for (pg in c.polygons(spec.overall + 5)) cs.fill(pg) } }
        fun offRoad(ix: Int, iy: Int) = if (corr != null) !corr.has(ix, iy) else segIdx.dist((ix + 0.5) * cell, (iy + 0.5) * cell) > half
        W.forEach { ix, iy -> swept.add(ix, iy); if (offRoad(ix, iy)) widen.add(ix, iy) }
        progress(0.68)
        fun outside(ix: Int, iy: Int) = !W.has(ix, iy) && offRoad(ix, iy)
        B.forEach { ix, iy -> swept.add(ix, iy); if (outside(ix, iy)) over.add(ix, iy) }
        L.forEach { ix, iy -> swept.add(ix, iy); if (outside(ix, iy)) over.add(ix, iy) }
        M.forEach { ix, iy -> swept.add(ix, iy); if (!widen.has(ix, iy) && outside(ix, iy)) over.add(ix, iy) }
        progress(0.75)
        val widenRings = widen.outlines().filter { abs(ringArea(it)) > 0.05 }
        for (r in widenRings) {
            val a = ringArea(r); if (a < 0.5) continue      // dış halkalar pozitif (saat yönü tersi)
            var cx = 0.0; var cy = 0.0; val n = r.size / 2; for (i in 0 until n) { cx += r[2 * i]; cy += r[2 * i + 1] }; cx /= n; cy /= n
            val ns = route.nearest(cx, cy)
            issues += Issue(K.WIDEN, 2, ns[0], ns[0], cx, cy, a, String.format(TR, Tr("%.1f m² · eksenin %s yanı"), a, if (ns[1] > 0) "sol" else Tr("sağ")))
        }
        // --- açı sınırları (ardışık konumlar tek sorun)
        angleRuns(poses, issues, K.STEER, 2, { it.steer }, spec.maxSteerDeg) { String.format(TR, Tr("gereken %.0f° · sınır %.0f°"), abs(it), spec.maxSteerDeg) }
        angleRuns(poses, issues, K.ARTIC, 2, { it.artic }, spec.maxArticDeg) { String.format(TR, Tr("%.0f° · sınır %.0f°"), abs(it), spec.maxArticDeg) }
        if (spec.rearSteer == RearSteer.TRACKING)
            angleRuns(poses, issues, K.REAR, 1, { it.rearWanted }, spec.maxRearSteerDeg) { String.format(TR, Tr("istenen %.0f° · sınır %.0f°"), abs(it), spec.maxRearSteerDeg) }
        val mr = route.minRadius()
        if (!rules.minRadius.isNaN() && mr[0] < rules.minRadius) { val q = route.at(mr[1]); issues += Issue(K.RADIUS, 1, mr[1], mr[1], q[0], q[1], mr[0], String.format(TR, Tr("R ≈ %.1f m · kural ≥ %.1f m"), mr[0], rules.minRadius)) }
        progress(0.8)
        // --- engeller
        for (ob in obstacles) obstacleIssues(ob, W, B, L, M, route, spec, rules, issues)
        progress(0.85)
        // --- arazi
        val tipC = DoubleArray(poses.size) { Double.NaN }; val bellyC = DoubleArray(poses.size) { Double.NaN }
        val tm = DoubleArray(5) { Double.NaN }   // en büyük eğim, en küçük K, en büyük yan eğim, en küçük dorse altı, en küçük kanat ucu
        val profile = if (tin != null) terrainChecks(spec, rules, route, poses, tin, issues, tipC, bellyC, tm, progress) else null
        progress(0.98)
        val merged = mergeRuns(issues)
        issues.clear(); issues.addAll(merged)
        issues.sortWith(compareBy({ it.s0 }, { -it.sev }))
        return Result(spec, rules, route, poses,
            W.outlines(), B.outlines(), L.outlines(), if (spec.envelope > 0) M.outlines() else emptyList(),
            widenRings, over.outlines().filter { abs(ringArea(it)) > 0.05 },
            widen.area, over.area, swept.area, issues, profile,
            poses.maxOfOrNull { abs(it.steer) } ?: 0.0, poses.maxOfOrNull { abs(it.artic) } ?: 0.0, poses.maxOfOrNull { abs(it.rear) } ?: 0.0,
            if (tin == null) Double.NaN else tm[0].let { if (it.isNaN()) 0.0 else it }, tm[1], if (tin == null) Double.NaN else tm[2].let { if (it.isNaN()) 0.0 else it }, tm[3], tm[4],
            mr[0], mr[1], tipC, bellyC).also { progress(1.0) }
    }

    private fun nmin(a: Double, b: Double) = if (a.isNaN()) b else if (b.isNaN()) a else min(a, b)
    private fun nmax(a: Double, b: Double) = if (a.isNaN()) b else if (b.isNaN()) a else max(a, b)

    private fun angleRuns(poses: List<Pose>, issues: MutableList<Issue>, kind: String, sev: Int, value: (Pose) -> Double, limit: Double, fmt: (Double) -> String) {
        if (limit.isNaN()) return
        var st = -1; var worst = 0.0; var wi = -1
        for (i in poses.indices) {
            val v = value(poses[i])
            if (abs(v) > limit) { if (st < 0) { st = i; worst = 0.0 }; if (abs(v) > abs(worst)) { worst = v; wi = i } }
            if ((abs(v) <= limit || i == poses.size - 1) && st >= 0) {
                val e = if (abs(v) <= limit) i - 1 else i; val p = poses[wi]
                issues += Issue(kind, sev, poses[st].s, poses[e].s, p.fx, p.fy, worst, fmt(worst)); st = -1
            }
        }
    }

    private fun profRuns(route: Route, pr: Profile, issues: MutableList<Issue>, kind: String, arr: DoubleArray, bad: (Double) -> Boolean, fmt: (Double) -> String, worse: (Double, Double) -> Boolean) {
        var st = -1; var w = Double.NaN; var wi = 0
        for (i in arr.indices) {
            val v = arr[i]; val b = !v.isNaN() && bad(v)
            if (b) { if (st < 0) { st = i; w = v; wi = i } else if (worse(v, w)) { w = v; wi = i } }
            if ((!b || i == arr.size - 1) && st >= 0) {
                val e = if (!b) i - 1 else i; val q = route.at(pr.s[wi])
                issues += Issue(kind, 2, pr.s[st], pr.s[e], q[0], q[1], w, fmt(w)); st = -1
            }
        }
    }

    private fun poseRuns(poses: List<Pose>, issues: MutableList<Issue>, kind: String, arr: DoubleArray, sevOf: (Double) -> Int, fmt: (Double) -> String, worse: (Double, Double) -> Boolean) {
        var st = -1; var w = Double.NaN; var wi = 0; var sev = 0
        for (i in arr.indices) {
            val v = arr[i]; val sv = if (v.isNaN()) 0 else sevOf(v)
            if (sv > 0) { if (st < 0) { st = i; w = v; wi = i; sev = sv } else { sev = max(sev, sv); if (worse(v, w)) { w = v; wi = i } } }
            if ((sv == 0 || i == arr.size - 1) && st >= 0) {
                val e = if (sv == 0) i - 1 else i
                issues += Issue(kind, sev, poses[st].s, poses[e].s, poses[wi].tx, poses[wi].ty, w, fmt(w)); st = -1
            }
        }
    }

    /** Yükseklik denetimleri; [tm] = en büyük eğim, en küçük K, en büyük yan eğim, en küçük dorse altı, en küçük kanat ucu. */
    private fun terrainChecks(spec: Spec, rules: Rules, route: Route, poses: List<Pose>, tin: TinModel, issues: MutableList<Issue>,
                              tipC: DoubleArray, bellyC: DoubleArray, tm: DoubleArray, progress: (Double) -> Unit): Profile {
        val pr = profileOf(tin, route)
        for (i in pr.s.indices) { if (!pr.grade[i].isNaN()) tm[0] = nmax(tm[0], abs(pr.grade[i])); tm[1] = nmin(tm[1], pr.k[i]) }
        if (!rules.maxGrade.isNaN()) profRuns(route, pr, issues, K.GRADE, pr.grade, { abs(it) > rules.maxGrade }, { String.format(TR, Tr("%%%.1f · sınır %%%.0f"), abs(it), rules.maxGrade) }) { a, b -> abs(a) > abs(b) }
        if (!rules.minK.isNaN()) profRuns(route, pr, issues, K.KVAL, pr.k, { it < rules.minK }, { String.format(TR, Tr("K = %.1f · sınır %.0f"), it, rules.minK) }) { a, b -> a < b }
        val crossArr = DoubleArray(poses.size) { Double.NaN }
        var outSt = -1
        for ((i, p) in poses.withIndex()) {
            val c1 = crossSlope(tin, p.rx, p.ry, p.ux, p.uy, spec.tWidth - TYRE_W)
            val c2 = crossSlope(tin, p.tx, p.ty, p.vx, p.vy, spec.trWidth - TYRE_W)
            val c = if (c1.isNaN()) c2 else if (c2.isNaN()) c1 else if (abs(c1) > abs(c2)) c1 else c2
            crossArr[i] = c; if (!c.isNaN()) tm[2] = nmax(tm[2], abs(c))
            val gH = tin.zAt(p.rx, p.ry); val gT = tin.zAt(p.tx, p.ty)
            if (gH.isNaN() || gT.isNaN()) { if (outSt < 0) outSt = i; continue }
            if (outSt >= 0) { issues += Issue(K.OUT, 1, poses[outSt].s, p.s, poses[outSt].fx, poses[outSt].fy, 0.0, Tr("Bu kesimde yükseklik denetimi yapılamadı")); outSt = -1 }
            bellyC[i] = bellyClearance(spec, p, tin, gH, gT); tm[3] = nmin(tm[3], bellyC[i])
            if (spec.loadRearOH > 0.5) { tipC[i] = tipClearance(spec, p, tin, gH, gT); tm[4] = nmin(tm[4], tipC[i]) }
            if (i % 50 == 0) progress(0.85 + 0.12 * i / poses.size)
        }
        if (outSt >= 0) issues += Issue(K.OUT, 1, poses[outSt].s, poses.last().s, poses[outSt].fx, poses[outSt].fy, 0.0, Tr("Bu kesimde yükseklik denetimi yapılamadı"))
        if (!rules.maxCross.isNaN()) poseRuns(poses, issues, K.CROSS, crossArr, { if (abs(it) > rules.maxCross) 2 else 0 }, { String.format(TR, Tr("%%%.1f · sınır %%%.0f"), abs(it), rules.maxCross) }) { a, b -> abs(a) > abs(b) }
        poseRuns(poses, issues, K.BELLY, bellyC, { if (it < 0) 2 else if (it < 0.10) 1 else 0 }, { String.format(TR, Tr("açıklık %.2f m (düzde %.2f m)"), it, spec.clearance) }) { a, b -> a < b }
        poseRuns(poses, issues, K.TIP, tipC, { if (it < 0) 2 else if (it < 0.5) 1 else 0 }, { String.format(TR, Tr("uç açıklığı %.2f m (düzde %.2f m)"), it, spec.loadUnderH) }) { a, b -> a < b }
        return pr
    }

    /** Dorse altı: beşinci teker ve arka dingilde yerden 'clearance'; arada zemin yükselirse açıklık azalır. */
    private fun bellyClearance(spec: Spec, p: Pose, tin: TinModel, gH: Double, gT: Double): Double {
        val Lw = spec.trWheelbase; var mb = Double.NaN; var d = 1.0; var n = 0; var miss = 0
        while (d < Lw - 0.5) {
            val g = tin.zAt(p.tx + p.vx * d, p.ty + p.vy * d); n++
            if (!g.isNaN()) mb = nmin(mb, gT + spec.clearance + (gH - gT) * d / Lw - g) else miss++
            d += 1.0
        }
        return if (miss * 4 > n) Double.NaN else mb      // çoğu model dışındaysa ölçülemedi
    }

    /** Kanat ucu: dorse ekseninin uzantısındaki alt yüz (arka dingilde loadUnderH) ile zemin arası en küçük açıklık. */
    private fun tipClearance(spec: Spec, p: Pose, tin: TinModel, gH: Double, gT: Double): Double {
        val Lw = spec.trWheelbase; var mt = Double.NaN; var d = 0.5; var n = 0; var miss = 0
        while (d <= spec.loadRearOH + 1e-9) {
            val g = tin.zAt(p.tx - p.vx * d, p.ty - p.vy * d); n++
            if (!g.isNaN()) mt = nmin(mt, gT + spec.loadUnderH + (gT - gH) / Lw * d - g) else miss++
            d += 0.5
        }
        return if (miss * 4 > n) Double.NaN else mt
    }

    private val TR get() = I18n.loc

    private fun sweep(set: CellSet, prev: List<DoubleArray>?, cur: List<DoubleArray>, last: Boolean) {
        if (prev == null || prev.size != cur.size) { for (c in cur) set.fill(c); return }
        val t = DoubleArray(6)
        for (k in cur.indices) {
            val a = prev[k]; val b = cur[k]; val n = b.size / 2
            for (j in 0 until n) {
                val j1 = (j + 1) % n
                t[0] = a[2 * j]; t[1] = a[2 * j + 1]; t[2] = a[2 * j1]; t[3] = a[2 * j1 + 1]; t[4] = b[2 * j1]; t[5] = b[2 * j1 + 1]; set.fill(t)
                t[0] = a[2 * j]; t[1] = a[2 * j + 1]; t[2] = b[2 * j1]; t[3] = b[2 * j1 + 1]; t[4] = b[2 * j]; t[5] = b[2 * j + 1]; set.fill(t)
            }
            if (last) set.fill(b)
        }
    }

    /** Dingil ekseni boyunca yan eğim (%), sol yüksekse +. */
    private fun crossSlope(tin: TinModel, x: Double, y: Double, dx: Double, dy: Double, track: Double): Double {
        val nx = -dy; val ny = dx; val h = track / 2
        val zl = tin.zAt(x + nx * h, y + ny * h); val zr = tin.zAt(x - nx * h, y - ny * h)
        if (zl.isNaN() || zr.isNaN()) return Double.NaN
        return (zl - zr) / track * 100
    }

    /** Güzergâh boyuna profili: 1 m aralık; eğim ±5 m'den, K 20 m tabanlı (K = L / |Δg|). */
    fun profileOf(tin: TinModel, route: Route): Profile {
        val n = max(2, route.length.toInt() + 1)
        val s = DoubleArray(n) { min(it.toDouble(), route.length) }
        val q = DoubleArray(4)
        val z = DoubleArray(n) { route.at(s[it], q); tin.zAt(q[0], q[1]) }
        val g = DoubleArray(n) { i ->
            val a = max(0, i - 5); val b = min(n - 1, i + 5)
            if (b - a < 4 || z[a].isNaN() || z[b].isNaN()) Double.NaN else (z[b] - z[a]) / (s[b] - s[a]) * 100
        }
        val k = DoubleArray(n) { i ->
            val a = i - 10; val b = i + 10
            if (a < 0 || b >= n || g[a].isNaN() || g[b].isNaN()) Double.NaN
            else { val dg = abs(g[b] - g[a]); if (dg < 0.05) Double.NaN else 20.0 / dg }
        }
        return Profile(s, z, g, k)
    }

    private fun obstacleIssues(ob: Obstacles, W: CellSet, B: CellSet, L: CellSet, M: CellSet, route: Route, spec: Spec, rules: Rules, issues: ArrayList<Issue>) {
        val c = W.cell
        // her engel parçası (segment ya da nokta) bir kez, en ağır bölgesiyle raporlanır; 3 m içindekiler birleşir
        class Hit(val x: Double, val y: Double, val kind: String, val sev: Int)
        val hits = ArrayList<Hit>()
        fun test(x: Double, y: Double): Hit? = when {
            ob.overhead -> if (B.hasXY(x, y) || L.hasXY(x, y) || M.hasXY(x, y)) Hit(x, y, K.OVER, 1) else null
            ob.roadEdge -> if (W.hasXY(x, y)) Hit(x, y, K.EDGE, 2) else null
            W.hasXY(x, y) -> Hit(x, y, K.OBST_W, 2)
            B.hasXY(x, y) -> Hit(x, y, K.OBST_B, 2)
            L.hasXY(x, y) -> Hit(x, y, K.OBST_L, 1)
            M.hasXY(x, y) -> Hit(x, y, K.OBST_M, 1)
            else -> null
        }
        var i = 0
        while (i + 3 < ob.segs.size) {
            val x0 = ob.segs[i]; val y0 = ob.segs[i + 1]; val x1 = ob.segs[i + 2]; val y1 = ob.segs[i + 3]
            val l = hypot(x1 - x0, y1 - y0); val n = max(1, (l / (c * 0.5)).toInt())
            var best: Hit? = null
            for (k in 0..n) { val t = k.toDouble() / n; val h = test(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t) ?: continue; if (best == null || h.sev > best.sev || (h.sev == best.sev && rank(h.kind) < rank(best.kind))) best = h }
            best?.let { hits += it }
            i += 4
        }
        i = 0
        while (i + 1 < ob.pts.size) { test(ob.pts[i], ob.pts[i + 1])?.let { hits += it }; i += 2 }
        // başlangıcın gerisindeki (yaklaşım varsayımı) temaslar sayılmaz; aynı türdekiler 8 m içinde birleşir
        val q0 = route.at(0.0)
        class Run(var s0: Double, var s1: Double, var h: Hit, var n: Int)
        val runs = ArrayList<Run>()
        val withS = hits.mapNotNull { h ->
            if ((h.x - q0[0]) * q0[2] + (h.y - q0[1]) * q0[3] < -0.5) null else route.nearest(h.x, h.y)[0] to h
        }.sortedBy { it.first }
        for ((sh, h) in withS) {
            val r = runs.lastOrNull { it.h.kind == h.kind && sh - it.s1 < 8.0 }
            if (r != null) { r.s1 = sh; r.n++; if (h.sev > r.h.sev) r.h = h } else runs += Run(sh, sh, h, 1)
        }
        for (r in runs) {
            val h = r.h
            val txt = when (h.kind) {
                K.OBST_L -> String.format(TR, Tr("%s · yüksekliği %.1f m'den azsa kalabilir"), ob.name, spec.loadUnderH)
                K.OVER -> String.format(TR, Tr("%s · yüklü yükseklik %.2f m%s"), ob.name, spec.loadTopH, if (rules.overheadH.isNaN()) "" else String.format(TR, Tr(" · kural ≥ %.1f m"), rules.overheadH))
                else -> ob.name
            } + if (r.s1 - r.s0 > 0.5) String.format(TR, Tr(" · %.0f m boyunca"), r.s1 - r.s0) else ""
            issues += Issue(h.kind, h.sev, r.s0, r.s1, h.x, h.y, 0.0, txt)
        }
    }

    /** Aynı türden, aralarında 5 m'den az boşluk olan aralık sorunlarını tek sorunda toplar (kötü olan değer kalır). */
    private fun mergeRuns(all: List<Issue>): List<Issue> {
        val lowerWorse = setOf(K.KVAL, K.BELLY, K.TIP)
        val rangeKinds = setOf(K.STEER, K.ARTIC, K.REAR, K.GRADE, K.KVAL, K.CROSS, K.BELLY, K.TIP, K.OUT)
        val out = ArrayList<Issue>()
        for ((kind, list) in all.groupBy { it.kind }) {
            if (kind !in rangeKinds) { out += list; continue }
            var cur: Issue? = null
            for (i in list.sortedBy { it.s0 }) {
                val c = cur
                if (c != null && i.s0 - c.s1 < 5.0) {
                    val worse = if (kind in lowerWorse) i.value < c.value else abs(i.value) > abs(c.value)
                    val w = if (worse) i else c
                    cur = Issue(kind, max(c.sev, i.sev), c.s0, max(c.s1, i.s1), w.x, w.y, w.value, w.text)
                } else { if (c != null) out += c; cur = i }
            }
            cur?.let { out += it }
        }
        return out
    }

    private fun rank(k: String) = when (k) { K.OBST_W -> 0; K.EDGE -> 0; K.OBST_B -> 1; K.OBST_L -> 2; K.OVER -> 2; else -> 3 }

    /** Güzergâh segmentleri için ızgara (en yakın uzaklık sorgusu). */
    private class SegGrid(val r: Route, val cell: Double) {
        val map = HashMap<Long, MutableList<Int>>()
        fun key(ix: Int, iy: Int) = (ix.toLong() shl 32) or (iy.toLong() and 0xFFFFFFFFL)
        init {
            for (k in 0 until r.n - 1) {
                val x0 = min(r.x[k], r.x[k + 1]); val x1 = max(r.x[k], r.x[k + 1]); val y0 = min(r.y[k], r.y[k + 1]); val y1 = max(r.y[k], r.y[k + 1])
                for (ix in floor(x0 / cell).toInt()..floor(x1 / cell).toInt()) for (iy in floor(y0 / cell).toInt()..floor(y1 / cell).toInt())
                    map.getOrPut(key(ix, iy)) { ArrayList(2) }.add(k)
            }
        }
        /** en yakın segment uzaklığı; 3 hücre içinde yoksa büyük değer */
        fun dist(px: Double, py: Double): Double {
            val cx = floor(px / cell).toInt(); val cy = floor(py / cell).toInt()
            var best = Double.MAX_VALUE
            for (ring in 0..3) {
                for (ix in cx - ring..cx + ring) for (iy in cy - ring..cy + ring) {
                    if (ring > 0 && abs(ix - cx) != ring && abs(iy - cy) != ring) continue
                    val l = map[key(ix, iy)] ?: continue
                    for (k in l) {
                        val ax = r.x[k]; val ay = r.y[k]; val dx = r.x[k + 1] - ax; val dy = r.y[k + 1] - ay
                        val l2 = dx * dx + dy * dy; val u = if (l2 < 1e-18) 0.0 else (((px - ax) * dx + (py - ay) * dy) / l2).coerceIn(0.0, 1.0)
                        best = min(best, hypot(px - ax - dx * u, py - ay - dy * u))
                    }
                }
                if (best <= ring * cell) break
            }
            return best
        }
    }

    // ------------------------------------------------------------------ DXF çıktısı
    /** Sonucu R12 DXF olarak yazar (katmanlar: güzergâh, teker, gövde, yük, pay, genişletme, taşma, sorunlar). */
    fun toDxf(r: Result): String {
        val sb = StringBuilder()
        fun g(c: Int, v: Any) { sb.append(c).append('\n').append(v).append('\n') }
        val layers = listOf("TASIMA_GUZERGAH" to 7, "TASIMA_TEKER" to 2, "TASIMA_GOVDE" to 4, "TASIMA_YUK" to 5, "TASIMA_PAY" to 8,
            "TASIMA_GENISLETME" to 1, "TASIMA_TASMA" to 30, "TASIMA_SORUN" to 1)
        g(0, "SECTION"); g(2, "TABLES"); g(0, "TABLE"); g(2, "LAYER"); g(70, layers.size)
        for ((n, c) in layers) { g(0, "LAYER"); g(2, n); g(70, 0); g(62, c); g(6, "CONTINUOUS") }
        g(0, "ENDTAB"); g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "ENTITIES")
        fun pl(layer: String, xy: DoubleArray, closed: Boolean) {
            if (xy.size < 4) return
            g(0, "POLYLINE"); g(8, layer); g(66, 1); g(70, if (closed) 1 else 0)
            var i = 0; while (i + 1 < xy.size) { g(0, "VERTEX"); g(8, layer); g(10, f3(xy[i])); g(20, f3(xy[i + 1])); i += 2 }
            g(0, "SEQEND"); g(8, layer)
        }
        pl("TASIMA_GUZERGAH", DoubleArray(r.route.n * 2) { if (it % 2 == 0) r.route.x[it / 2] else r.route.y[it / 2] }, false)
        for (x in r.wheelRings) pl("TASIMA_TEKER", x, true)
        for (x in r.bodyRings) pl("TASIMA_GOVDE", x, true)
        for (x in r.loadRings) pl("TASIMA_YUK", x, true)
        for (x in r.marginRings) pl("TASIMA_PAY", x, true)
        for (x in r.widenRings) pl("TASIMA_GENISLETME", x, true)
        for (x in r.oversailRings) pl("TASIMA_TASMA", x, true)
        for ((i, s) in r.issues.withIndex()) {
            g(0, "CIRCLE"); g(8, "TASIMA_SORUN"); g(10, f3(s.x)); g(20, f3(s.y)); g(40, 2.0)
            g(0, "TEXT"); g(8, "TASIMA_SORUN"); g(10, f3(s.x + 2.5)); g(20, f3(s.y + 2.5)); g(40, 1.5); g(1, "${i + 1}. ${s.kind}: ${s.text}")
        }
        g(0, "ENDSEC"); g(0, "EOF")
        return sb.toString()
    }
    private fun f3(v: Double) = String.format(java.util.Locale.US, "%.3f", v)

    fun km(s: Double) = String.format(TR, "%d+%06.2f", (s / 1000).toInt(), s % 1000)
}
