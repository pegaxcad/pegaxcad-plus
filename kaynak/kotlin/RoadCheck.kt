package com.pega.sahacad

import java.util.Locale
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Yol geometri denetimi (KGM Karayolu Tasarım El Kitabı, 2022). Android'den bağımsız; testlerle doğrulanır.
 *
 * Girdi bir eksen (x,y çiftleri; isteğe bağlı köşe kotları) ve arazi modelidir. Eksen eğrilik çözümlemesiyle aliyman,
 * kurp ve geçiş eğrisi (klotoid) olarak ayrıştırılır; boy kesit kotlardan ya da arazi modelinden alınıp eğim ve düşey
 * kurplara ayrılır. Ardından El Kitabı kuralları sınanır, görüş mesafesi 3 boyutlu hesaplanır (göz 1,08 m).
 */
object RoadCheck {
    private val tr get() = I18n.loc

    enum class Sev(val label: String) { INFO(Tr("Bilgi")), WARN(Tr("Uyarı")), ERR(Tr("Hata")) }

    class Issue(val s0: Double, val s1: Double, val sev: Sev, val title: String, val detail: String, val ref: String, val global: Boolean = false) {
        /** yalnız ilgili kısım (km aralığı / nokta) */
        val point get() = s1 - s0 < 0.5
    }

    enum class HType(val label: String) { TANGENT(Tr("Aliyman")), CURVE(Tr("Kurp")), BREAK(Tr("Kurpsuz kırılma")) }

    /** Yatay eleman. Kurpta: [r] yarıçap, [ls1]/[ls2] giriş/çıkış geçiş eğrisi, [delta] sapma açısı (°), [dir] +1 sol, −1 sağ. */
    class HElem(val type: HType, val s0: Double, val s1: Double) {
        var r = Double.NaN; var ls1 = 0.0; var ls2 = 0.0; var delta = 0.0; var dir = 0
        var e = Double.NaN; var eState = 2; var lr = Double.NaN; var widen = Double.NaN; var lateral = Double.NaN; var vSafe = Double.NaN
        val length get() = s1 - s0
        val a1 get() = if (ls1 > 0) sqrt(r * ls1) else 0.0
        val a2 get() = if (ls2 > 0) sqrt(r * ls2) else 0.0
        val lc get() = max(0.0, length - ls1 - ls2)
    }

    enum class VType(val label: String) { GRADE(Tr("Eğim")), CREST(Tr("Tepe kurbu")), SAG(Tr("Dere kurbu")) }
    class VElem(val type: VType, val s0: Double, val s1: Double, val g1: Double, val g2: Double) {
        val length get() = s1 - s0
        /** eğimlerin cebrik farkı (%) */
        val a get() = abs(g2 - g1) * 100
        val k get() = if (a > 1e-9) length / a else Double.POSITIVE_INFINITY
    }

    class Input(
        val xy: DoubleArray,
        /** köşe kotları (xy ile aynı sırada; NaN = yok); null = kot yok */
        val z: DoubleArray?,
        val tin: TinModel?,
        val cls: RoadStd.RoadClass, val topo: RoadStd.Topo, val v: Double,
        val emax: Double = cls.emax,
        val vehicle: String = "WB-12",
        val startKm: Double = 0.0,
        /** boy kesit kaynağı: 0 = yok, 1 = köşe kotları, 2 = arazi modeli */
        val profile: Int = if (z != null) 1 else if (tin != null) 2 else 0,
        val eye: Double = 1.08, val target: Double = 0.20,
        val progress: ((Float) -> Unit)? = null
    )

    class Result(val input: Input, val route: Transport.Route) {
        val h = ArrayList<HElem>()
        val v = ArrayList<VElem>()
        val issues = ArrayList<Issue>()
        /** eğrilik çözümleme penceresi (m) ve örnek aralığı */
        var window = 0.0; var spacing = 0.0
        /** eğrilikteki gürültü düzeyi (1/m); sıfıra yakınsa eksen tasarım (CAD) eksenidir */
        var noiseK = 0.0
        val noisy get() = window > 3.5 * spacing + 0.01 && window > 4.01
        /** eğrilik diyagramı: s, k (1/m) */
        var curvS = DoubleArray(0); var curvK = DoubleArray(0)
        /** boy kesit: s, kot (yumuşatılmış), eğim */
        var profS = DoubleArray(0); var profZ = DoubleArray(0); var profG = DoubleArray(0)
        /** görüş: istasyon, ileri / geri mevcut DGM, gereken DGM (ileri / geri) */
        var sightS = DoubleArray(0); var sightF = DoubleArray(0); var sightB = DoubleArray(0); var reqF = DoubleArray(0); var reqB = DoubleArray(0)
        var sightTerrain = false
        /** geçiş görüş mesafesinin sağlandığı oran (iki yönlü yol) */
        var passingPct = Double.NaN
        val length get() = route.length
        fun km(s: Double) = fmtKm(input.startKm + s)
        val errors get() = issues.count { it.sev == Sev.ERR }
        val warnings get() = issues.count { it.sev == Sev.WARN }
        val laneW get() = input.cls.laneW(input.topo)
        val lanes get() = if (input.cls.divided) 4 else 2
        val maxGrade get() = input.cls.grade(input.topo)
        val rmin get() = RoadStd.rmin(input.v, input.emax)
    }

    fun fmtKm(m: Double): String {
        val neg = m < 0; val a = abs(m); val k = (a / 1000).toInt(); val r = a - k * 1000
        return (if (neg) "-" else "") + String.format(tr, "%d+%06.2f", k, r).replace(',', '.')
    }

    // ---------------------------------------------------------------- ana akış

    fun run(inp: Input): Result {
        val route = Transport.Route(inp.xy)
        val res = Result(inp, route)
        if (route.n < 2 || route.length < 20) { res.issues.add(Issue(0.0, route.length, Sev.ERR, Tr("Eksen çok kısa"), Tr("En az 20 m uzunlukta bir eksen gerekir."), "", true)); return res }
        horizontal(res)
        inp.progress?.invoke(0.2f)
        profile(res)
        inp.progress?.invoke(0.35f)
        checkHorizontal(res)
        checkVertical(res)
        coordination(res)
        if (res.profS.isNotEmpty()) sight(res)
        inp.progress?.invoke(1f)
        res.issues.sortWith(compareBy({ it.s0 }, { -it.sev.ordinal }))
        return res
    }

    // ---------------------------------------------------------------- yatay çözümleme

    /** Birikimli (açılmış) yön açısı; i. kenar için. */
    private fun headings(r: Transport.Route): DoubleArray {
        val h = DoubleArray(r.n - 1)
        var prev = 0.0
        for (i in 0 until r.n - 1) {
            var a = atan2(r.y[i + 1] - r.y[i], r.x[i + 1] - r.x[i])
            if (i > 0) { while (a - prev > PI) a -= 2 * PI; while (a - prev < -PI) a += 2 * PI }
            h[i] = a; prev = a
        }
        return h
    }

    private fun edgeAt(r: Transport.Route, s: Double): Int {
        if (s <= 0) return 0
        if (s >= r.length) return r.n - 2
        var lo = 0; var hi = r.n - 1
        while (hi - lo > 1) { val m = (lo + hi) / 2; if (r.s[m] <= s) lo = m else hi = m }
        return lo
    }

    /** Kutu ortalaması (genişlik w) alınmış doğrusal rampanın %25–%75 genişliğinden rampa boyu (ters çözüm). */
    private fun rampLen(width: Double, w: Double): Double {
        fun big(t: Double, ls: Double) = when { t <= 0 -> 0.0; t < ls -> t * t / (2 * ls); else -> t - ls / 2 }
        fun f(x: Double, ls: Double) = if (ls < 1e-9) ((x + w / 2).coerceIn(0.0, w)) / w else (big(x + w / 2, ls) - big(x - w / 2, ls)) / w
        fun xAt(v: Double, ls: Double): Double { var lo = -w; var hi = ls + w; repeat(50) { val m = (lo + hi) / 2; if (f(m, ls) < v) lo = m else hi = m }; return (lo + hi) / 2 }
        fun wid(ls: Double) = xAt(0.75, ls) - xAt(0.25, ls)
        if (width <= wid(0.0) * 1.03) return 0.0
        var lo = 0.0; var hi = max(4 * width, 10.0)
        repeat(40) { val m = (lo + hi) / 2; if (wid(m) < width) lo = m else hi = m }
        return (lo + hi) / 2
    }

    private fun horizontal(res: Result) {
        val r = res.route
        val hd = headings(r)
        // pencere: köşe aralığının ~3 katı (sık sayısallaştırılmış CAD ekseninde birkaç metre, seyrek ölçülmüş eksende onlarca)
        val segL = DoubleArray(r.n - 1) { r.s[it + 1] - r.s[it] }.sorted()
        val med = segL[segL.size / 2]
        res.spacing = med
        val pa = DoubleArray(4); val pb = DoubleArray(4)
        /** s'deki yön: ±h kirişi (ölçüm gürültüsünü bastırır), birikimli açıya göre açılmış */
        fun theta(s: Double, h: Double): Double {
            val ref = hd[edgeAt(r, s)]
            if (h <= 0) return ref
            r.at(max(0.0, s - h), pa); r.at(min(r.length, s + h), pb)
            var a = atan2(pb[1] - pa[1], pb[0] - pa[0])
            while (a - ref > PI) a -= 2 * PI; while (a - ref < -PI) a += 2 * PI
            return a
        }
        fun curv(w: Double, ds: Double, ss: DoubleArray): DoubleArray {
            val h = if (w > 3.5 * med) w / 6 else 0.0
            return DoubleArray(ss.size) { i ->
                val a = max(0.0, ss[i] - w / 2); val b = min(r.length, ss[i] + w / 2)
                if (b - a < 1e-6) 0.0 else (theta(b, h) - theta(a, h)) / (b - a)
            }
        }
        /** yüksek frekanslı artığın sağlam ölçüsü (MAD): ölçüm gürültüsünün eğriliğe yansıması */
        fun noise(ks: DoubleArray, w: Double, ds: Double): Double {
            val m = max(1, (w / ds).toInt())
            val res0 = DoubleArray(ks.size) { i -> var acc = 0.0; var c = 0; for (q in max(0, i - m)..min(ks.size - 1, i + m)) { acc += ks[q]; c++ }; abs(ks[i] - acc / c) }
            res0.sort(); return 1.4826 * res0[res0.size / 2]
        }
        // pencere: köşe aralığının ~3 katı; ölçülmüş (gürültülü) eksende, gürültü eşiği tasarım hızının geçiş eğrisi
        // sınırının (Tablo 3-9) üçte birine inene kadar büyütülür
        val kNeed = 1.0 / (3.0 * RoadStd.at(RoadStd.RMAX_SPIRAL, res.input.v))
        var w = (3.0 * med).coerceIn(4.0, 60.0)
        var ds: Double; var ss: DoubleArray; var ks: DoubleArray; var kn: Double
        while (true) {
            ds = max(0.5, min(2.0, w / 8))
            val nn = ceil(r.length / ds).toInt() + 1
            ss = DoubleArray(nn) { min(it * ds, r.length) }
            ks = curv(w, ds, ss); kn = noise(ks, w, ds)
            if (2.5 * kn <= kNeed || w >= 60.0 || w * 3 > r.length) break
            w = min(60.0, w * 1.4)
        }
        res.window = w; res.noiseK = kn
        val n = ss.size
        res.curvS = ss; res.curvK = ks
        // kurp grupları: |k| eşik üstü, işaret değişince bölünür
        val kTh = max(1.0 / 6000.0, 2.5 * kn)
        var i = 0
        val groups = ArrayList<IntArray>()
        while (i < n) {
            if (abs(ks[i]) < kTh) { i++; continue }
            val sg = if (ks[i] > 0) 1 else -1
            var j = i
            while (j + 1 < n && abs(ks[j + 1]) >= kTh && (if (ks[j + 1] > 0) 1 else -1) == sg) j++
            // aynı yönlü, araları pencerenin yarısından kısa parçalar tek kurptur (ölçülmüş eksende gürültü bölmesi)
            val lastG = groups.lastOrNull()
            if (lastG != null && (if (ks[lastG[0]] > 0) 1 else -1) == sg && ss[i] - ss[lastG[1]] < w / 2) lastG[1] = j
            else groups.add(intArrayOf(i, j))
            i = j + 1
        }
        val hh = if (w > 3.5 * med) w / 6 else 0.0
        val dMin = max(0.3, Math.toDegrees(3.0 * kn * w))
        val curves = ArrayList<HElem>()
        for ((a, b) in groups) {
            val sa = ss[a]; val sb = ss[b]
            val delta = theta(min(r.length, sb + w / 2), hh) - theta(max(0.0, sa - w / 2), hh)
            if (abs(Math.toDegrees(delta)) < dMin) continue           // ölçüm gürültüsü
            var kmax = 0.0
            for (q in a..b) kmax = max(kmax, abs(ks[q]))
            // çekirdek (dairesel kısım): |k| ≥ 0,9·kmax
            var c0 = a; while (c0 < b && abs(ks[c0]) < 0.9 * kmax) c0++
            var c1 = b; while (c1 > a && abs(ks[c1]) < 0.9 * kmax) c1--
            var sumK = 0.0; var cnt = 0
            for (q in c0..c1) { sumK += abs(ks[q]); cnt++ }
            val kCore = sumK / max(cnt, 1)
            val rad = 1.0 / kCore
            // yanlar: ½·kmax geçişi rampanın tam ortasıdır (kutu ortalaması simetrik); %25–%75 genişliği rampa boyunu verir
            fun cross(fr: Double, left: Boolean): Double {
                val lv = fr * kmax
                if (left) { var q = c0; while (q > a && abs(ks[q - 1]) >= lv) q--
                    if (q == a) return ss[a] - ds / 2
                    val k0 = abs(ks[q - 1]); val k1 = abs(ks[q]); return ss[q - 1] + (ss[q] - ss[q - 1]) * ((lv - k0) / max(k1 - k0, 1e-12)).coerceIn(0.0, 1.0) }
                var q = c1; while (q < b && abs(ks[q + 1]) >= lv) q++
                if (q == b) return ss[b] + ds / 2
                val k0 = abs(ks[q]); val k1 = abs(ks[q + 1]); return ss[q] + (ss[q + 1] - ss[q]) * ((k0 - lv) / max(k0 - k1, 1e-12)).coerceIn(0.0, 1.0)
            }
            val h1 = cross(0.5, true); val h2 = cross(0.5, false)
            val span = sb - sa + ds
            // kırılma: tahmini gerçek kurp boyu (yayılmış genişlik − pencere) yok denecek kadar kısa
            val isBreak = span - w < max(2.0, 0.6 * med) && span <= 1.25 * w + 2 * ds
            val e: HElem
            if (isBreak) {
                val sv = r.s[(1 until r.n - 1).minByOrNull { abs(r.s[it] - (sa + sb) / 2) } ?: 1]
                e = HElem(HType.BREAK, sv, sv)
            } else {
                val ls1 = rampLen(cross(0.75, true) - cross(0.25, true), w)
                val ls2 = rampLen(cross(0.25, false) - cross(0.75, false), w)
                val t0 = max(0.0, h1 - ls1 / 2); val t1 = min(r.length, max(h2 + ls2 / 2, t0 + 0.5))
                e = HElem(HType.CURVE, t0, t1)
                // pencere boyunun altındaki rampa ayırt edilemez (çözünürlük sınırı)
                e.ls1 = if (ls1 < 0.5 * w) 0.0 else ls1
                e.ls2 = if (ls2 < 0.5 * w) 0.0 else ls2
            }
            e.r = rad; e.delta = Math.toDegrees(abs(delta)); e.dir = if (delta > 0) 1 else -1
            curves.add(e)
        }
        // aliymanlar araya
        var cur = 0.0
        for (c in curves) {
            if (c.s0 - cur > 0.5) res.h.add(HElem(HType.TANGENT, cur, c.s0))
            res.h.add(c)
            cur = max(cur, c.s1)
        }
        if (r.length - cur > 0.5) res.h.add(HElem(HType.TANGENT, cur, r.length))
    }

    // ---------------------------------------------------------------- boy kesit

    private fun profile(res: Result) {
        val inp = res.input; val r = res.route
        if (inp.profile == 0) return
        // eşit aralıklı (~1 m) örnekler; son aralık kısa kalmasın diye aralık eksen boyuna uydurulur
        val n = max(3, Math.round(r.length).toInt() + 1)
        val ds = r.length / (n - 1)
        val s = DoubleArray(n) { it * ds }
        val z = DoubleArray(n) { Double.NaN }
        val pt = DoubleArray(4)
        if (inp.profile == 1 && inp.z != null) {
            // köşe kotları: geçerli köşeler arasında doğrusal
            val zs = inp.z; val vs = ArrayList<Double>(); val vz = ArrayList<Double>()
            var k = 0
            // köşe istasyonları girdiden (yinelenen köşe atlansa da kotlar hizalı kalır)
            val xy = inp.xy; var acc = 0.0
            for (i in 0 until min(zs.size, xy.size / 2)) {
                if (i > 0) acc += hypot(xy[2 * i] - xy[2 * i - 2], xy[2 * i + 1] - xy[2 * i - 1])
                if (!zs[i].isNaN() && (vs.isEmpty() || acc > vs.last() + 1e-6)) { vs.add(acc); vz.add(zs[i]) }
            }
            if (vs.size < 2) return
            for (i in 0 until n) {
                while (k + 2 < vs.size && vs[k + 1] < s[i]) k++
                val a = vs[k]; val b = vs[k + 1]; val t = ((s[i] - a) / max(b - a, 1e-9)).coerceIn(0.0, 1.0)
                z[i] = vz[k] + (vz[k + 1] - vz[k]) * t
            }
        } else {
            val tin = inp.tin ?: return
            for (i in 0 until n) { r.at(s[i], pt); z[i] = tin.zAt(pt[0], pt[1]) }
        }
        // model dışı boşlukları doğrusal doldur (uçlarda en yakın değer)
        val okIdx = (0 until n).filter { !z[it].isNaN() }
        if (okIdx.size < max(5, n / 5)) { res.issues.add(Issue(0.0, r.length, Sev.WARN, Tr("Boy kesit alınamadı"), Tr("Eksenin büyük kısmı arazi modelinin dışında; düşey denetim ve görüş mesafesi yapılmadı."), "", true)); return }
        run {
            var last = -1
            for (i in 0 until n) {
                if (!z[i].isNaN()) {
                    if (last >= 0 && i - last > 1) for (q in last + 1 until i) z[q] = z[last] + (z[i] - z[last]) * (q - last).toDouble() / (i - last)
                    else if (last < 0) for (q in 0 until i) z[q] = z[i]
                    last = i
                }
            }
            for (q in last + 1 until n) z[q] = z[last]
        }
        // yumuşatma (arazi modeli üçgen kırıklıkları ve ölçüm gürültüsü): 10 m kayan ortalama; uçlarda pencere simetrik daralır
        fun symAvg(src: DoubleArray, half: Int) = DoubleArray(n) { i -> val h = minOf(half, i, n - 1 - i); var acc = 0.0; for (q in i - h..i + h) acc += src[q]; acc / (2 * h + 1) }
        fun symDiff(src: DoubleArray, half: Int) = DoubleArray(n) { i -> var h = minOf(half, i, n - 1 - i)
            if (h == 0) { val a = max(0, i - 1); val b = min(n - 1, i + 1); if (b > a) (src[b] - src[a]) / (s[b] - s[a]) else 0.0 } else (src[i + h] - src[i - h]) / (s[i + h] - s[i - h]) }
        val zs = symAvg(z, 5)
        val wg = 20
        val g = symDiff(zs, wg / 2)
        res.profS = s; res.profZ = zs; res.profG = g
        // düşey kurplar: eğim değişimi c = dg/ds; |c| eşik üstü bölgeler (K ≈ 1/(100c) < 3000)
        val wc = 20
        val c = symDiff(g, wc / 2)
        val cTh = 1.0 / (100.0 * 3000.0)
        val vc = ArrayList<VElem>()
        var i = 0
        while (i < n) {
            if (abs(c[i]) < cTh) { i++; continue }
            val sg = if (c[i] > 0) 1 else -1
            var j = i
            while (j + 1 < n && abs(c[j + 1]) >= cTh && (if (c[j + 1] > 0) 1 else -1) == sg) j++
            // cebrik fark pencereden bağımsızdır: kurbun dışındaki eğimler
            val g1 = g[max(0, i - wc / 2)]; val g2 = g[min(n - 1, j + wc / 2)]
            // uçlardaki pencere bölgesinde kalan değişim güvenilir değil
            val inEnd = s[j] < (wg + wc) / 2.0 || s[i] > r.length - (wg + wc) / 2.0
            if (abs(g2 - g1) >= 0.005 && !inEnd) {
                // parabolde c sabit = A/L: çekirdek (|c| ≥ 0,9·cmax) ortalaması K'yı, ağırlık merkezi kurbun ortasını verir
                var cmax = 0.0; for (q in i..j) cmax = max(cmax, abs(c[q]))
                var acc = 0.0; var cnt = 0; var wsum = 0.0; var ws = 0.0
                for (q in i..j) { val cc = abs(c[q]); if (cc >= 0.9 * cmax) { acc += cc; cnt++ }; wsum += cc; ws += cc * s[q] }
                val cCore = acc / max(cnt, 1)
                val len = (abs(g2 - g1) / max(cCore, 1e-9)).coerceAtMost(s[j] - s[i] + ds)
                val mid = ws / max(wsum, 1e-12)
                vc.add(VElem(if (g2 < g1) VType.CREST else VType.SAG, max(0.0, mid - len / 2), min(r.length, mid + len / 2), g1, g2))
            }
            i = j + 1
        }
        var cur = 0.0
        fun gradeOf(a: Double, b: Double): Double { val ia = (a / ds).toInt().coerceIn(0, n - 1); val ib = (b / ds).toInt().coerceIn(0, n - 1); return if (ib > ia) (zs[ib] - zs[ia]) / (s[ib] - s[ia]) else g[ia] }
        for (e in vc) {
            if (e.s0 - cur > 1) { val gg = gradeOf(cur, e.s0); res.v.add(VElem(VType.GRADE, cur, e.s0, gg, gg)) }
            res.v.add(e); cur = e.s1
        }
        if (r.length - cur > 1) { val gg = gradeOf(cur, r.length); res.v.add(VElem(VType.GRADE, cur, r.length, gg, gg)) }
    }

    /** Yumuşatılmış yol kotu (boy kesit); boy kesit yoksa NaN. */
    fun zRoad(res: Result, s: Double): Double {
        val p = res.profS; if (p.isEmpty()) return Double.NaN
        val x = (s / (p[1] - p[0])).coerceIn(0.0, (p.size - 1).toDouble())
        val i = x.toInt().coerceAtMost(p.size - 2); val f = x - i
        return res.profZ[i] + (res.profZ[i + 1] - res.profZ[i]) * f
    }
    fun gradeAt(res: Result, s: Double): Double {
        val p = res.profS; if (p.isEmpty()) return 0.0
        val i = (s / (p[1] - p[0])).toInt().coerceIn(0, p.size - 1)
        return res.profG[i]
    }

    // ---------------------------------------------------------------- yatay kurallar

    private fun checkHorizontal(res: Result) {
        val inp = res.input; val v = inp.v
        val rmin = res.rmin
        val iss = res.issues
        val vs = RoadStd.roundSpeed(v)
        val pav = res.laneW * 2
        val lanesRot = if (inp.cls.divided) 2.0 else 1.0
        val coarse = res.window > 25 || res.noisy
        val dgm = RoadStd.dgm(v)
        for ((idx, e) in res.h.withIndex()) {
            when (e.type) {
                HType.BREAK -> iss.add(Issue(e.s0, e.s1, Sev.ERR, String.format(tr, Tr("Kurpsuz kırılma %.1f°"), e.delta),
                    Tr("Eksen yön değiştiriyor ama arada kurp yok. Kırılma noktasına El Kitabı'na uygun bir kurp konmalı."), Tr("Bölüm 3.2.2")))
                HType.CURVE -> {
                    val sup = RoadStd.superelevation(v, e.r, inp.emax)
                    e.e = sup[0]; e.eState = sup[1].toInt()
                    e.lr = RoadStd.lr(v, e.e, lanesRot, 3.5)
                    e.widen = RoadStd.widening(e.r, v, pav, inp.vehicle, res.lanes)
                    e.lateral = RoadStd.lateralClearance(e.r, dgm)
                    e.vSafe = sqrt(127.0 * e.r * (inp.emax / 100.0 + RoadStd.at(RoadStd.FMAX, v)))
                    if (e.r < rmin - 0.5) iss.add(Issue(e.s0, e.s1, Sev.ERR, String.format(tr, Tr("R = %.0f m < asgari %.0f m"), e.r, rmin),
                        String.format(tr, Tr("Vt %d km/sa ve azami dever %%%.0f için asgari kurp yarıçapı %.0f m. Bu kurpta güvenli hız yaklaşık %.0f km/sa."), v.toInt(), inp.emax, rmin, e.vSafe), Tr("Tablo 3-5, Denklem 3-4")))
                    val lmin = RoadStd.at(RoadStd.LMIN_CURVE, v)
                    if (e.length < lmin) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Kurp kısa: %.0f m < %.0f m"), e.length, lmin),
                        Tr("Asgari kurp uzunluğu sağlanmıyor (görüş, konfor ve estetik)."), Tr("Tablo 3-6")))
                    if (e.delta < 5.0) {
                        val need = 150.0 + 30.0 * (5.0 - e.delta)
                        if (e.length < need) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Küçük sapma açısı %.1f°: kurp %.0f m < %.0f m"), e.delta, e.length, need),
                            Tr("Sapma açısı 5° olan kurp en az 150 m olmalı, her 1° azalmada 30 m artmalı (kırık görünüm)."), Tr("Bölüm 3.2.5 madde 5")))
                    }
                    if (!coarse) {
                        val rmaxS = RoadStd.at(RoadStd.RMAX_SPIRAL, v)
                        val lsMin = RoadStd.lsMin(v, e.r); val lsMax = RoadStd.lsMax(e.r)
                        val noSpiral = e.ls1 < 0.3 * lsMin && e.ls2 < 0.3 * lsMin
                        if (e.r <= rmaxS && noSpiral) iss.add(Issue(e.s0, e.s0, Sev.WARN, Tr("Geçiş eğrisi (klotoid) yok"),
                            String.format(tr, Tr("R = %.0f m ≤ %.0f m: bu yarıçapta geçiş eğrisi kullanılmalı (asgari Ls %.0f m)."), e.r, rmaxS, lsMin), Tr("Tablo 3-9, Denklem 3-18/3-19")))
                        for ((ls, a, side) in listOf(Triple(e.ls1, e.a1, Tr("giriş")), Triple(e.ls2, e.a2, Tr("çıkış")))) {
                            if (ls <= 0) continue
                            if (ls < lsMin * 0.9) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Klotoid kısa (%s): Ls %.0f m < %.0f m"), side, ls, lsMin),
                                Tr("Dinamik konfor şartı (yanal ivme değişimi 1,2 m/sn³, ötelenme ≥ 0,2 m) sağlanmıyor."), Tr("Denklem 3-18, 3-19")))
                            if (ls > lsMax * 1.1) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Klotoid uzun (%s): Ls %.0f m > %.0f m"), side, ls, lsMax),
                                Tr("Azami ötelenme 1,0 m aşılıyor (güvenlik)."), Tr("Denklem 3-20")))
                            if (a < e.r / 3 * 0.95 || a > e.r * 1.05) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Klotoid parametresi (%s) A = %.0f, önerilen %.0f–%.0f"), side, a, e.r / 3, e.r),
                                Tr("Optik konfor şartı R/3 ≤ A ≤ R."), Tr("Denklem 3-21")))
                        }
                    }
                    if (!e.widen.isNaN() && e.widen >= 0.6) iss.add(Issue(e.s0, e.s1, Sev.INFO, String.format(tr, Tr("Kurp genişletmesi %.1f m (%s)"), e.widen, inp.vehicle),
                        String.format(tr, Tr("%.1f m kaplama, R %.0f m, Vt %d."), pav, e.r, v.toInt()), Tr("Tablo 3-7, 3-8")))
                    if (e.widen.isNaN()) iss.add(Issue(e.s0, e.s1, Sev.INFO, Tr("R < 70 m: genişletme kavşak dönüş tablosundan"),
                        Tr("70 m'den küçük yarıçaplarda genişletme Bölüm 5.2.7.1'e göre belirlenir."), Tr("Bölüm 5.2.7.1")))
                    // önceki kurpla ilişki (aliyman üzerinden)
                    val prev = res.h.subList(0, idx).lastOrNull { it.type == HType.CURVE }
                    if (prev != null) {
                        val gap = e.s0 - prev.s1
                        if (prev.dir == e.dir && gap < 6 * v) iss.add(Issue(prev.s1, e.s0, Sev.WARN, String.format(tr, Tr("Aynı yönlü kurplar arası aliyman %.0f m < %.0f m"), gap, 6 * v),
                            Tr("Aynı yönde art arda kurplardan kaçınılmalı; gerekirse aradaki aliyman tasarım hızının 6 katı olmalı ya da tek büyük kurp kullanılmalı."), Tr("Bölüm 3.2.1, 3.2.5 madde 10")))
                        if (prev.dir != e.dir) {
                            val p = RoadStd.lrOnTangent(v, lanesRot)
                            val need = (if (prev.ls2 > 0) 0.0 else p * prev.lr) + (if (e.ls1 > 0) 0.0 else p * e.lr)
                            if (gap + 0.5 < need) iss.add(Issue(prev.s1, e.s0, Sev.WARN, String.format(tr, Tr("Ters kurplar arası aliyman %.0f m < dever geçişi %.0f m"), gap, need),
                                Tr("Geçiş eğrisiz ters kurplar arasında dever rakortmanlarının aliymanda kalan kısmı sığmıyor."), Tr("Tablo 3-15, Denklem 3-22")))
                        }
                        val big = max(prev.r, e.r); val small = min(prev.r, e.r)
                        if (e.r < prev.r && big / small > 1.5 && e.r < 1.5 * rmin && gap < 6 * v) iss.add(Issue(prev.s0, e.s1, Sev.WARN, String.format(tr, Tr("Büyük yarıçaptan küçüğe ani geçiş: %.0f m → %.0f m"), prev.r, e.r),
                            Tr("Küçük yarıçaplı kurba yaklaşırken yarıçaplar aşamalı azaltılmalı (bileşik kurpta R1 ≤ 1,5 R2)."), Tr("Bölüm 3.2.5 madde 8, 12")))
                    }
                    // uzun aliyman sonunda keskin kurp
                    val prevT = res.h.subList(0, idx).lastOrNull()
                    if (prevT != null && prevT.type == HType.TANGENT && prevT.length > 20 * v && e.r < 1.5 * rmin) iss.add(Issue(prevT.s0, e.s1, Sev.WARN,
                        String.format(tr, Tr("Uzun aliyman (%.0f m) sonunda keskin kurp R %.0f m"), prevT.length, e.r),
                        Tr("Uzun aliymanın sonunda küçük yarıçaplı kurptan kesinlikle kaçınılmalı (yoldan çıkma ve devrilme riski)."), Tr("Bölüm 3.2.5 madde 3")))
                }
                HType.TANGENT -> {
                    if (e.length > 20 * v) iss.add(Issue(e.s0, e.s1, Sev.INFO, String.format(tr, Tr("Uzun aliyman %.0f m (> 20·Vt = %.0f m)"), e.length, 20 * v),
                        Tr("Uzun aliymanlar aşırı hız, far kamaşması ve monotonluğa yol açar."), Tr("Bölüm 3.2.1, 3.2.5 madde 7")))
                }
            }
        }
        if (res.noisy) iss.add(Issue(0.0, 0.0, Sev.INFO, String.format(tr, Tr("Ölçülmüş eksen: %.0f m pencereyle yumuşatıldı"), res.window),
            String.format(tr, Tr("Eksen ölçüm gürültüsü içeriyor (köşe aralığı ~%.1f m). Yarıçaplar %.0f m'lik ortalamadır; bundan kısa kurpların yarıçapı olduğundan büyük çıkabilir, %.0f m üzeri yarıçaplar aliyman sayıldı. Klotoid denetimi yapılmadı."),
                res.spacing, res.window, 1.0 / max(2.5 * res.noiseK, 1.0 / 6000.0)), "", true))
        else if (coarse) iss.add(Issue(0.0, 0.0, Sev.INFO, String.format(tr, Tr("Eksen seyrek (köşe aralığı ~%.0f m)"), res.spacing),
            Tr("Geçiş eğrileri bu sıklıkta ayırt edilemez; klotoid denetimi yapılmadı. Yarıçaplar ortalama değerdir."), "", true))
    }

    // ---------------------------------------------------------------- düşey kurallar

    private fun checkVertical(res: Result) {
        if (res.v.isEmpty()) return
        val inp = res.input; val v = inp.v; val iss = res.issues
        val gmax = res.maxGrade
        for (e in res.v) {
            when (e.type) {
                VType.GRADE -> {
                    val gp = abs(e.g1) * 100
                    if (gp > gmax + 0.05) iss.add(Issue(e.s0, e.s1, Sev.ERR, String.format(tr, Tr("Eğim %%%.1f > azami %%%.0f"), gp, gmax),
                        String.format(tr, Tr("%s, %s arazi için azami boyuna eğim %%%.0f (%.0f m boyunca)."), inp.cls.label, inp.topo.label.lowercase(tr), gmax, e.length), Tr("Tablo 3-16")))
                    if (gp < 0.5 && e.length >= 60) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("Eğim %%%.2f < %%0,5 (drenaj)"), gp),
                        String.format(tr, Tr("%.0f m boyunca boyuna eğim drenaj için yetersiz."), e.length), Tr("Bölüm 3.3.2.1, 3.3.6 madde 9")))
                }
                VType.CREST, VType.SAG -> {
                    val kmin = RoadStd.at(if (e.type == VType.CREST) RoadStd.K_CREST else RoadStd.K_SAG, v)
                    if (e.k < kmin * 0.95) iss.add(Issue(e.s0, e.s1, Sev.ERR, String.format(tr, Tr("%s K = %.1f < %.0f"), e.type.label, e.k, kmin),
                        if (e.type == VType.CREST) Tr("Tepe kurbu duruş görüş mesafesini sağlamıyor.") else Tr("Dere kurbu far görüş mesafesini sağlamıyor (gece)."),
                        Tr("Tablo 3-18, Denklem ") + if (e.type == VType.CREST) "3-30/3-31" else "3-35/3-36"))
                    val lmin = 0.6 * v
                    if (e.length < lmin) iss.add(Issue(e.s0, e.s1, Sev.WARN, String.format(tr, Tr("%s kısa: L %.0f m < 0,6·Vt = %.0f m"), e.type.label, e.length, lmin),
                        Tr("Küçük cebrik farklarda bile düşey kurp boyu bu değerin altına inmemeli."), Tr("Denklem 3-32")))
                    if (e.type == VType.CREST && !inp.cls.divided) {
                        val kg = RoadStd.at(RoadStd.K_CREST_GGM, v)
                        if (!kg.isNaN() && e.k < kg && e.k >= kmin * 0.95) iss.add(Issue(e.s0, e.s1, Sev.INFO, String.format(tr, Tr("Tepe kurbunda sollama görüşü yok (K %.0f < %.0f)"), e.k, kg),
                            Tr("Geçiş görüş mesafesi bu tepe kurbunda sağlanmıyor; mümkünse büyütülmeli."), Tr("Tablo 3-18, Denklem 3-33")))
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- yatay–düşey uyum

    private fun coordination(res: Result) {
        if (res.v.isEmpty()) return
        val v = res.input.v; val rmin = res.rmin; val iss = res.issues
        for (c in res.h) {
            if (c.type != HType.CURVE || c.r > 1.5 * rmin) continue
            for (q in res.v) {
                if (q.type == VType.GRADE) continue
                // kurp başlangıcı tepe/dere kurbunun başında ya da en üst / en alt noktasında
                val mid = (q.s0 + q.s1) / 2
                val nearStart = abs(c.s0 - q.s0) < max(30.0, 0.25 * q.length)
                val nearTop = c.s0 >= q.s0 - 10 && c.s0 <= mid + 0.25 * q.length
                if (nearStart || nearTop) {
                    iss.add(Issue(min(c.s0, q.s0), max(c.s0, mid), Sev.WARN,
                        String.format(tr, Tr("Keskin kurp (R %.0f m) %s kurbunun %s"), c.r, if (q.type == VType.CREST) Tr("tepe") else Tr("dere"), if (nearTop) Tr("en ") + (if (q.type == VType.CREST) Tr("üst") else Tr("alt")) + Tr(" noktasında") else Tr("başında")),
                        if (q.type == VType.CREST) Tr("Tepe düşey kurbunun başında ya da tepesinde keskin yatay kurp kullanılmamalı (gece algılama zor).")
                        else Tr("Dere düşey kurbunun başında ya da en alt noktasında keskin yatay kurp kullanılmamalı."), Tr("Bölüm 3.4 madde 2")))
                    break
                }
            }
            // dik inişin sonunda keskin kurp (her iki yön)
            val back = 300.0
            val zA = zRoad(res, max(0.0, c.s0 - back)); val zB = zRoad(res, c.s0)
            val gIn = (zB - zA) / min(back, max(c.s0, 1.0))
            val zC = zRoad(res, c.s1); val zD = zRoad(res, min(res.length, c.s1 + back))
            val gOut = (zD - zC) / min(back, max(res.length - c.s1, 1.0))
            val steep = (res.maxGrade - 1.0) / 100.0
            if (gIn <= -steep || gOut >= steep) iss.add(Issue(if (gIn <= -steep) max(0.0, c.s0 - back) else c.s0, if (gIn <= -steep) c.s1 else min(res.length, c.s1 + back), Sev.WARN,
                String.format(tr, Tr("Dik iniş sonunda keskin kurp (R %.0f m, eğim %%%.1f%s)"), c.r, 100 * max(-gIn, gOut), if (gIn <= -steep) "" else Tr(", ters yönde")),
                Tr("Çok dik eğimli düşey eksenin sonuna keskin yatay kurp konulmamalı (ağır taşıtlarda yoldan çıkma riski)."), Tr("Bölüm 3.4 madde 2, 3.3.6 madde 6")))
        }
    }

    // ---------------------------------------------------------------- 3B görüş mesafesi

    /**
     * Her istasyonda sürücünün (şerit ortası, göz [Input.eye]) önündeki yolda [Input.target] yüksekliğindeki nesneyi
     * ne kadar uzaktan gördüğü. Görüşü yol yüzeyi (boy kesit) ve arazi modeli (yarma şevi, tepe, kurp içi) keser.
     * İki yön ayrı hesaplanır. Gereken mesafe: Denklem 3-1 (yerel eğimle).
     */
    private fun sight(res: Result) {
        val inp = res.input; val r = res.route; val v = inp.v
        val L = r.length
        val step = if (L < 3000) 10.0 else if (L < 10000) 20.0 else 40.0
        val n = (L / step).toInt() + 1
        val st = DoubleArray(n) { min(it * step, L) }
        val fw = DoubleArray(n); val bw = DoubleArray(n); val rf = DoubleArray(n); val rb = DoubleArray(n)
        val half = res.laneW * (if (inp.cls.divided) 2.0 else 1.0) + inp.cls.shoulderW(inp.topo)
        val tin = inp.tin; res.sightTerrain = tin != null
        val p = DoubleArray(4); val q = DoubleArray(4); val m = DoubleArray(4)
        val dReq = RoadStd.dgm(v, -0.08)
        val dMax = max(dReq * 1.25, 60.0)
        val passing = !inp.cls.divided && !RoadStd.at(RoadStd.GGM, v).isNaN()
        val ggm = RoadStd.at(RoadStd.GGM, v)
        var passOk = 0.0; var passTot = 0.0
        /** [s] istasyonundan [dir] yönünde; yanal ötelenme sürüş yönünün sağı. h1/h2 göz / nesne */
        fun avail(s0: Double, dir: Int, off: Double, h1: Double, h2: Double, limit: Double): Double {
            r.at(s0, p)
            val nx0 = p[3] * dir; val ny0 = -p[2] * dir           // sürüş yönünün sağı
            val ex = p[0] + nx0 * off; val ey = p[1] + ny0 * off
            val ez = zRoad(res, s0) + h1
            var d = 5.0; var last = 0.0
            while (d <= limit + 1e-6) {
                val s1 = s0 + dir * d
                if (s1 < 0 || s1 > L) return limit                                  // eksen sonuna dek açık: kısıt yok
                r.at(s1, q)
                val nx1 = q[3] * dir; val ny1 = -q[2] * dir
                val tx = q[0] + nx1 * off; val ty = q[1] + ny1 * off
                val tz = zRoad(res, s1) + h2
                // görüş hattı boyunca 2,5 m'de bir: altındaki yüzey (yol ya da arazi) hattı kesiyor mu
                val cnt = max(2, (d / 2.5).toInt())
                var blocked = false
                for (k in 1 until cnt) {
                    val t = k.toDouble() / cnt
                    val x = ex + (tx - ex) * t; val y = ey + (ty - ey) * t; val hz = ez + (tz - ez) * t
                    val sm = s0 + dir * d * t
                    r.at(sm, m)
                    val lat = hypot(x - m[0], y - m[1])
                    val ground = if (lat <= half) zRoad(res, sm) + 0.0 else tin?.zAt(x, y) ?: Double.NaN
                    if (!ground.isNaN() && ground > hz) { blocked = true; break }
                }
                if (blocked) return last
                last = d; d += 5.0
            }
            return last
        }
        for (i in 0 until n) {
            val s = st[i]
            val off = res.laneW / 2
            fw[i] = avail(s, 1, off, inp.eye, inp.target, dMax)
            bw[i] = avail(s, -1, off, inp.eye, inp.target, dMax)
            // gereken: önündeki yolun eğimine göre (iniş uzatır)
            val gF = (zRoad(res, min(L, s + 100)) - zRoad(res, s)) / max(1.0, min(100.0, L - s))
            val gB = (zRoad(res, max(0.0, s - 100)) - zRoad(res, s)) / max(1.0, min(100.0, s))
            rf[i] = RoadStd.dgm(v, gF); rb[i] = RoadStd.dgm(v, gB)
            if (passing && s + ggm <= L) { passTot++; if (avail(s, 1, 0.0, 1.08, 1.08, ggm) >= ggm - 5) passOk++ }
            if (i % 8 == 0) inp.progress?.invoke(0.35f + 0.6f * i / n)
        }
        res.sightS = st; res.sightF = fw; res.sightB = bw; res.reqF = rf; res.reqB = rb
        if (passing && passTot > 0) res.passingPct = 100.0 * passOk / passTot
        // yetersiz kesimler (ardışık istasyonlar birleştirilir); eksen uçlarındaki kısıtsız bölge hariç
        for (dir in listOf(1, -1)) {
            val av = if (dir == 1) fw else bw; val rq = if (dir == 1) rf else rb
            var i = 0
            while (i < n) {
                val atEnd = if (dir == 1) st[i] + rq[i] > L else st[i] - rq[i] < 0
                if (atEnd || av[i] >= rq[i] - 2.5) { i++; continue }
                var j = i; var worst = av[i]; var req = rq[i]
                while (j + 1 < n && av[j + 1] < rq[j + 1] - 2.5 && !(if (dir == 1) st[j + 1] + rq[j + 1] > L else st[j + 1] - rq[j + 1] < 0)) { j++; if (av[j] < worst) { worst = av[j]; req = rq[j] } }
                iss(res, st[i], st[j], dir, worst, req)
                i = j + 1
            }
        }
    }

    private fun iss(res: Result, a: Double, b: Double, dir: Int, worst: Double, req: Double) {
        val why = if (res.sightTerrain) Tr("yol yüzeyi ve arazi (yarma şevi, tepe, kurp içi) görüşü kesiyor") else Tr("yol boy kesiti görüşü kesiyor (arazi modeli yok, yan engeller hesaba katılmadı)")
        res.issues.add(Issue(a, b, Sev.ERR, String.format(tr, Tr("Duruş görüş mesafesi yetersiz (%s): %.0f m < %.0f m"), if (dir == 1) Tr("ileri") else Tr("geri"), worst, req),
            String.format(tr, Tr("Sürücü gözü %.2f m, nesne %.2f m; %s."), res.input.eye, res.input.target, why), Tr("Tablo 3-1, Denklem 3-1, Bölüm 3.2.2.4")))
    }

    // ---------------------------------------------------------------- DXF çıktısı

    /** Denetim sonucu çizim olarak: eksen elemanları ayrı katmanlarda, km, yarıçap etiketleri, sorun işaretleri. */
    fun toDxf(res: Result): String {
        val sb = StringBuilder()
        fun g(c: Int, v: Any) { sb.append(c).append('\n').append(v).append('\n') }
        fun f3(v: Double) = String.format(Locale.US, "%.3f", v)
        val layers = listOf("YOL_ALIYMAN" to 7, "YOL_KURP" to 3, "YOL_KLOTOID" to 4, "YOL_KIRILMA" to 1, "YOL_KM" to 8, "YOL_ETIKET" to 3,
            "YOL_HATA" to 1, "YOL_UYARI" to 2, "YOL_BILGI" to 5)
        g(0, "SECTION"); g(2, "TABLES"); g(0, "TABLE"); g(2, "LAYER"); g(70, layers.size)
        for ((n, c) in layers) { g(0, "LAYER"); g(2, n); g(70, 0); g(62, c); g(6, "CONTINUOUS") }
        g(0, "ENDTAB"); g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "ENTITIES")
        val r = res.route; val q = DoubleArray(4)
        fun pl(layer: String, a: Double, b: Double) {
            if (b - a < 0.01) return
            g(0, "LWPOLYLINE"); g(8, layer)
            val pts = ArrayList<Double>()
            var s = a
            while (true) {
                r.at(s, q); pts.add(q[0]); pts.add(q[1])
                if (s >= b) break
                var nx = min(b, s + 0.5)
                var lo = 0; var hi = r.n - 1
                while (hi - lo > 1) { val m = (lo + hi) / 2; if (r.s[m] <= s) lo = m else hi = m }
                if (r.s[hi] > s + 1e-9 && r.s[hi] < nx) nx = r.s[hi]
                s = nx
            }
            g(90, pts.size / 2); g(70, 0)
            var i = 0; while (i + 1 < pts.size) { g(10, f3(pts[i])); g(20, f3(pts[i + 1])); i += 2 }
        }
        fun text(layer: String, x: Double, y: Double, h: Double, rot: Double, t: String) { g(0, "TEXT"); g(8, layer); g(10, f3(x)); g(20, f3(y)); g(40, f3(h)); g(50, f3(rot)); g(1, t) }
        val th = (res.length / 400).coerceIn(1.0, 5.0)
        for (e in res.h) when (e.type) {
            HType.TANGENT -> pl("YOL_ALIYMAN", e.s0, e.s1)
            HType.CURVE -> {
                val c0 = e.s0 + e.ls1; val c1 = e.s1 - e.ls2
                pl("YOL_KLOTOID", e.s0, c0); pl("YOL_KURP", c0, c1); pl("YOL_KLOTOID", c1, e.s1)
                r.at((e.s0 + e.s1) / 2, q)
                val side = -e.dir
                val x = q[0] - q[3] * side * th * 2.5; val y = q[1] + q[2] * side * th * 2.5
                text("YOL_ETIKET", x, y, th, 0.0, String.format(tr, Tr("R=%.0f Δ=%.1f°"), e.r, e.delta) + (if (e.ls1 > 0 || e.ls2 > 0) String.format(tr, Tr(" Ls=%.0f/%.0f"), e.ls1, e.ls2) else ""))
            }
            HType.BREAK -> { r.at(e.s0, q); g(0, "CIRCLE"); g(8, "YOL_KIRILMA"); g(10, f3(q[0])); g(20, f3(q[1])); g(40, f3(th * 1.5)) }
        }
        // km
        val step = if (res.length > 3000) 100.0 else if (res.length > 600) 50.0 else 20.0
        var s = 0.0
        while (s <= res.length + 1e-6) {
            r.at(s, q); val nx = -q[3]; val ny = q[2]
            g(0, "LINE"); g(8, "YOL_KM"); g(10, f3(q[0] - nx * th)); g(20, f3(q[1] - ny * th)); g(11, f3(q[0] + nx * th)); g(21, f3(q[1] + ny * th))
            text("YOL_KM", q[0] + nx * th * 1.4, q[1] + ny * th * 1.4, th * 0.8, Math.toDegrees(atan2(ny, nx)), res.km(s).substringBefore('.'))
            s += step
        }
        for ((i, it) in res.issues.filter { !it.global }.withIndex()) {
            r.at((it.s0 + it.s1) / 2, q)
            val lay = when (it.sev) { Sev.ERR -> "YOL_HATA"; Sev.WARN -> "YOL_UYARI"; else -> "YOL_BILGI" }
            val x = q[0] - q[3] * th * 3; val y = q[1] + q[2] * th * 3
            g(0, "CIRCLE"); g(8, lay); g(10, f3(x)); g(20, f3(y)); g(40, f3(th))
            text(lay, x + th * 1.4, y - th * 0.4, th * 0.8, 0.0, "${i + 1}. ${it.title}")
        }
        g(0, "ENDSEC"); g(0, "EOF")
        return sb.toString()
    }
}
