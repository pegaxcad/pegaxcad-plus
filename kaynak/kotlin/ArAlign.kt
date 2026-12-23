package com.pega.sahacad

import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * AR yerel çerçevesi ↔ grid (Y sağa = E, X yukarı = N, elipsoidal h) dönüşümü. Android'den bağımsız (test edilebilir).
 *
 * ARCore çerçevesinde Y yukarıdır (yerçekimi), X/Z yatay ama kuzeye göre yönü rastgeledir. Yatay düzlemde
 * (u, v) = (x, −z) alınır ve grid'e bir dönme + öteleme ile geçilir (ölçek 1: ARCore metre birimindedir):
 *     E = cosθ·u − sinθ·v + tE,   N = sinθ·u + cosθ·v + tN,   h = y + h0
 *
 * İki kaynak:
 *  • RTK izi: yürürken her konumda (telefonun AR konumu, alıcının grid konumu) çifti toplanır, en küçük kareler
 *    ile θ, t bulunur (Procrustes). İz ≥ [MIN_SPAN] m yayıldığında güvenilir; artık hatası (RMS) raporlanır.
 *  • Pusula (kaba, başlangıç): kameranın baktığı yönün pusula açıklığı ile AR'daki yönü karşılaştırılır (±5–10°).
 */
class ArAlign {
    class Pair(var u: Double, var v: Double, var y: Double, var e: Double, var n: Double, var hPhone: Double, val w: Double, var k: Int = 1)

    private val pairs = ArrayList<Pair>()
    var theta = Double.NaN; private set
    /** AR → grid ölçeği (ARCore metre birimindedir: 1'e yakın olmalı; 3+ noktada hesaplanır, uzaklaşması telefonun AR kalibrasyonunu gösterir). */
    var scale = 1.0; private set
    var tE = 0.0; private set
    var tN = 0.0; private set
    var h0 = Double.NaN; private set
    /** Yatay artık hatası (m), RTK izinden; pusula hizalamasında NaN. */
    var rms = Double.NaN; private set
    /** İzin yayılımı (en uzak iki durak arası, m). */
    var span = 0.0; private set
    /** Hizalama kaynağı: 0 yok, 1 pusula, 2 RTK izi. */
    var source = 0; private set
    /** Yön belirsizliği (radyan): pusulada ~6°, RTK izinde rms / yayılım. */
    val thetaSigma: Double get() = when (source) { 2 -> (2 * rms / span.coerceAtLeast(1.0)).coerceAtLeast(0.002); 1 -> Math.toRadians(6.0); else -> Double.NaN }
    val ready get() = source > 0

    companion object {
        const val MIN_SPAN = 6.0
        /** Kurulumda iki nokta arası en az (m); yön doğruluğu ≈ hata / aralık. */
        const val CTL_MIN_SPAN = 4.0
        const val MAX_PAIRS = 150
        /** Art arda iki çift arasında en az bu kadar AR hareketi (m): durunca aynı yere yığılmasın. */
        const val MIN_STEP = 0.4
    }

    fun clear() { pairs.clear(); theta = Double.NaN; scale = 1.0; h0 = Double.NaN; rms = Double.NaN; span = 0.0; source = 0; dE = 0.0; dN = 0.0; dH = 0.0; dTheta = 0.0 }
    val count get() = pairs.size
    /** Durak sayısı (çift) ve toplam epok. */
    val epochs get() = pairs.sumOf { it.k }

    /**
     * Yeni eşleşme: AR'da telefon (x, y, z), grid'de telefonun altındaki zemin noktası (e, n) ve telefonun elipsoidal
     * yüksekliği [hPhone]. [sigma] konumun yatay hassasiyeti (m).
     */
    fun add(x: Double, y: Double, z: Double, e: Double, n: Double, hPhone: Double, sigma: Double): Boolean {
        val u = x; val v = -z
        // aynı durakta gelen epoklar son çiftin ortalamasına katılır (durak başına tek, daha sağlam çift)
        pairs.lastOrNull()?.let { l -> if (hypot(l.u - u, l.v - v) < MIN_STEP) {
            val k = l.k.toDouble(); fun m(a: Double, b: Double) = if (a.isNaN()) b else if (b.isNaN()) a else (a * k + b) / (k + 1)
            l.u = m(l.u, u); l.v = m(l.v, v); l.y = m(l.y, y); l.e = m(l.e, e); l.n = m(l.n, n); l.hPhone = m(l.hPhone, hPhone); l.k++
            solve(); return false } }
        val s = sigma.coerceIn(0.01, 10.0)
        pairs.add(Pair(u, v, y, e, n, hPhone, 1.0 / (s * s)))
        while (pairs.size > MAX_PAIRS) pairs.removeAt(0)
        solve()
        return true
    }

    /** Pusula ile kaba hizalama: AR'daki ileri yön açısı [alphaAr] (rad, +v'den saat yönüne) ve grid açıklığı [beta]. */
    fun compass(alphaAr: Double, beta: Double, x: Double, y: Double, z: Double, e: Double, n: Double, hPhone: Double) {
        if (source == 2) return
        theta = alphaAr - beta
        val u = x; val v = -z
        tE = e - (cos(theta) * u - sin(theta) * v)
        tN = n - (sin(theta) * u + cos(theta) * v)
        if (!hPhone.isNaN()) h0 = hPhone - y
        source = 1
    }

    private fun solve(minPairs: Int = 3, minSpan: Double = MIN_SPAN, withScale: Boolean = false) {
        if (pairs.size < minPairs) return
        var sw = 0.0; var cu = 0.0; var cv = 0.0; var ce = 0.0; var cn = 0.0
        for (p in pairs) { sw += p.w; cu += p.w * p.u; cv += p.w * p.v; ce += p.w * p.e; cn += p.w * p.n }
        cu /= sw; cv /= sw; ce /= sw; cn /= sw
        var a = 0.0; var b = 0.0; var sp = 0.0; var q = 0.0
        for (p in pairs) {
            val du = p.u - cu; val dv = p.v - cv; val de = p.e - ce; val dn = p.n - cn
            a += p.w * (du * de + dv * dn)
            b += p.w * (du * dn - dv * de)
            q += p.w * (du * du + dv * dv)
        }
        // yayılım: en uzak iki durak arası (iz uzunluğu); yön doğruluğu buna bağlı
        for (i in pairs.indices) for (j in i + 1 until pairs.size) sp = maxOf(sp, hypot(pairs[i].u - pairs[j].u, pairs[i].v - pairs[j].v))
        span = sp
        if (sp < minSpan) return
        val th = atan2(b, a)
        val k = if (withScale && q > 0) sqrt(a * a + b * b) / q else 1.0
        val c = k * cos(th); val s = k * sin(th)
        val te = ce - (c * cu - s * cv); val tn = cn - (s * cu + c * cv)
        var ss = 0.0
        for (p in pairs) { val ee = c * p.u - s * p.v + te - p.e; val nn = s * p.u + c * p.v + tn - p.n; ss += ee * ee + nn * nn }
        theta = th; scale = k; tE = te; tN = tn; rms = sqrt(ss / pairs.size); source = 2
        val hs = pairs.filter { !it.hPhone.isNaN() }
        if (hs.isNotEmpty()) h0 = hs.map { it.hPhone - it.y }.average()
    }

    /** Elle ince ayar (sahada görünen bir nesneye göre): doğu / kuzey / yükseklik kaydırma (m), dönme (rad). */
    var dE = 0.0; var dN = 0.0; var dH = 0.0; var dTheta = 0.0
    private val th get() = theta + dTheta
    private val e0 get() = tE + dE
    private val n0 get() = tN + dN
    private val hz get() = if (h0.isNaN()) Double.NaN else h0 + dH

    // ------------------------------------------------ kontrol noktalı kurulum (köşelerle oturtma)
    /** Kurulum noktası: AR'da jalon ucu (x, y, z) ve RTK ile ölçülen grid konumu (E, N, elipsoidal h). */
    class Ctl(val name: String, val x: Double, val y: Double, val z: Double, val e: Double, val n: Double, val h: Double) {
        /** Kurulumdan sonra bu noktada kalan yatay / düşey hata (m). */
        var res = Double.NaN; var resH = Double.NaN
    }

    /**
     * Dönüşümü yalnızca kurulum noktalarından bulur (en az 2, aralarında en az [CTL_MIN_SPAN] m). Her noktanın kalan hatası
     * [Ctl.res]'e yazılır. Elle ince ayar ve yerinde düzeltmeler sıfırlanır. Başarılıysa true.
     */
    fun fitControls(cs: List<Ctl>): Boolean {
        pairs.clear(); theta = Double.NaN; h0 = Double.NaN; rms = Double.NaN; span = 0.0; source = 0
        dE = 0.0; dN = 0.0; dH = 0.0; dTheta = 0.0
        // yalnızca X / Y: çizim zemine (ARCore yüzeyi) oturur, kot kullanılmaz
        for (c in cs) pairs.add(Pair(c.x, -c.z, c.y, c.e, c.n, Double.NaN, 1.0))
        solve(2, CTL_MIN_SPAN, withScale = cs.size >= 3)
        for (c in cs) {
            if (source != 2) { c.res = Double.NaN; c.resH = Double.NaN; continue }
            val g = toGrid(c.x, c.y, c.z)
            c.res = hypot(g[0] - c.e, g[1] - c.n)
            c.resH = Double.NaN
        }
        return source == 2
    }

    /** Yerinde düzeltme: bulunulan noktada AR ile RTK'yı çakıştıracak kadar kaydırır (dönme korunur; kaymayı giderir). */
    fun shiftTo(x: Double, y: Double, z: Double, e: Double, n: Double, h: Double) {
        if (source != 2) return
        val g = toGrid(x, y, z)
        dE += e - g[0]; dN += n - g[1]
        if (!h.isNaN() && !g[2].isNaN()) dH += h - g[2]
    }

    /** AR (x, y, z) → grid (E, N, h). */
    fun toGrid(x: Double, y: Double, z: Double): DoubleArray {
        val u = x; val v = -z; val c = scale * cos(th); val s = scale * sin(th)
        return doubleArrayOf(c * u - s * v + e0, s * u + c * v + n0, if (hz.isNaN()) Double.NaN else y + hz)
    }

    /** Grid (E, N, h) → AR (x, y, z). [h] NaN ise [yFallback] kullanılır. */
    fun toAr(e: Double, n: Double, h: Double, yFallback: Double): DoubleArray {
        val de = (e - e0) / scale; val dn = (n - n0) / scale; val c = cos(th); val s = sin(th)
        val u = c * de + s * dn; val v = -s * de + c * dn
        val y = if (h.isNaN() || hz.isNaN()) yFallback else h - hz
        return doubleArrayOf(u, y, -v)
    }

    /** Uzaktaki AR noktası için yatay hassasiyet tahmini (m): hizalama + yön hatası × mesafe + derinlik hatası (%2). */
    fun sigmaAt(dist: Double): Double {
        val base = if (source == 2) rms else 0.5
        val dir = thetaSigma * dist
        val depth = 0.02 * dist + 0.01
        return sqrt(base * base + dir * dir + depth * depth)
    }
}
