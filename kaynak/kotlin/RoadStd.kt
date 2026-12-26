package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * KGM Karayolu Tasarım El Kitabı (2022) tasarım değerleri. Her değerin yanında kaynağı (tablo / denklem) yazılıdır;
 * denetim raporu bu kaynakları gösterir. Hız bağımlı tablolar 20…120 km/sa (10'ar) için verilir, aradaki hızlarda
 * doğrusal ara değer alınır.
 *
 * Not: Özet Tablo-I/II (Ek 9.1) 2016 onaylıdır; görüş mesafeleri ve K değerleri için kitabın 2022 metnindeki tablolar
 * (3-1, 3-2, 3-18) esas alınmıştır.
 */
object RoadStd {
    val SPEEDS = intArrayOf(20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120)

    /** Tablo 3-1: asgari duruş görüş mesafesi, tasarım değeri (m) */
    val DGM = doubleArrayOf(20.0, 30.0, 45.0, 60.0, 75.0, 95.0, 120.0, 145.0, 170.0, 200.0, 235.0)
    /** Tablo 3-2: iki yönlü yollarda asgari geçiş görüş mesafesi (m); 20 km/sa için tanımsız */
    val GGM = doubleArrayOf(Double.NaN, 120.0, 140.0, 160.0, 180.0, 210.0, 245.0, 280.0, 320.0, 355.0, Double.NaN)
    /** Tablo 3-5: azami yanal sürtünme faktörü */
    val FMAX = doubleArrayOf(0.35, 0.28, 0.23, 0.19, 0.17, 0.15, 0.14, 0.13, 0.12, 0.11, 0.09)
    /** Tablo 3-5: yuvarlatılmış asgari kurp yarıçapı (m), emax %4 / %6 / %8 (%4'te 110–120 tanımsız) */
    val RMIN4 = doubleArrayOf(10.0, 25.0, 50.0, 90.0, 135.0, 205.0, 280.0, 380.0, 495.0, Double.NaN, Double.NaN)
    val RMIN6 = doubleArrayOf(10.0, 25.0, 45.0, 80.0, 125.0, 185.0, 255.0, 340.0, 440.0, 565.0, 760.0)
    val RMIN8 = doubleArrayOf(10.0, 20.0, 45.0, 75.0, 115.0, 170.0, 230.0, 305.0, 395.0, 505.0, 670.0)
    /** Tablo 3-6: asgari kurp uzunluğu (m) */
    val LMIN_CURVE = doubleArrayOf(15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0, 65.0)
    /** Tablo 3-9: geçiş eğrisi kullanımı için azami kurp yarıçapı (m) */
    val RMAX_SPIRAL = doubleArrayOf(24.0, 54.0, 95.0, 148.0, 213.0, 290.0, 379.0, 480.0, 592.0, 716.0, 852.0)
    /** Tablo 3-10: azami göreceli eğim ΔG (%) */
    val DELTA_G = doubleArrayOf(0.80, 0.75, 0.70, 0.65, 0.60, 0.55, 0.50, 0.47, 0.44, 0.41, 0.38)
    /** Tablo 3-18: düşey kurp katsayısı K — tepe (DGM), dere (DGM), tepe (GGM) */
    val K_CREST = doubleArrayOf(1.0, 2.0, 5.0, 9.0, 13.0, 21.0, 33.0, 48.0, 66.0, 91.0, 125.0)
    val K_SAG = doubleArrayOf(3.0, 4.0, 8.0, 11.0, 15.0, 20.0, 27.0, 34.0, 41.0, 49.0, 59.0)
    val K_CREST_GGM = doubleArrayOf(Double.NaN, 17.0, 23.0, 30.0, 38.0, 52.0, 70.0, 91.0, 119.0, 146.0, Double.NaN)
    /** AASHTO ortalama seyir hızı (dever dağılımı, Yöntem 5): Tablo 3-12…3-14 bu yöntemle hesaplanmıştır */
    val V_RUN = doubleArrayOf(20.0, 30.0, 40.0, 47.0, 55.0, 63.0, 70.0, 77.0, 85.0, 91.0, 98.0)

    /** Hız tablosundan değer (ara hızlarda doğrusal). */
    fun at(table: DoubleArray, v: Double): Double {
        val x = (v - 20.0) / 10.0
        if (x <= 0) return table[0]
        if (x >= table.size - 1) return table[table.size - 1]
        val i = x.toInt(); val f = x - i
        val a = table[i]; val b = table[i + 1]
        if (a.isNaN()) return b; if (b.isNaN()) return a
        return a + (b - a) * f
    }

    /** Denklem 3-4: asgari kurp yarıçapı (hesaplanmış, m). */
    fun rminCalc(v: Double, emaxPct: Double) = v * v / (127.0 * (emaxPct / 100.0 + at(FMAX, v)))
    /** Tablo 3-5: yuvarlatılmış asgari yarıçap; tablo dışı ise denklem. */
    fun rmin(v: Double, emaxPct: Double): Double {
        val t = when { emaxPct <= 4.5 -> RMIN4; emaxPct <= 7.0 -> RMIN6; else -> RMIN8 }
        val r = at(t, v)
        return if (r.isNaN()) rminCalc(v, emaxPct) else r
    }

    /** Denklem 3-1: duruş görüş mesafesi; [g] boyuna eğim (ondalık, + çıkış). Eğimsizde Tablo 3-1 tasarım değeri. */
    fun dgm(v: Double, g: Double = 0.0): Double {
        @Suppress("NAME_SHADOWING") val g = g.coerceIn(-0.15, 0.15)   // tablo aralığının ötesinde denklem anlamsızlaşır
        val calc = 0.278 * v * 2.0 + v * v / (254.0 * (3.4 / 9.81 + g))
        val design = at(DGM, v)
        // iniş eğimlerinde uzar (tablo sütunları); çıkışta kısalsa da tasarım değeri altına inilmez
        return if (g < -0.03) max(design, calc) else design
    }

    /** Asgari geçiş eğrisi boyu: Denklem 3-18 (p = 0,2 m) ve 3-19 (C = 1,2 m/sn³), büyük olanı. */
    fun lsMin(v: Double, r: Double) = max(sqrt(24.0 * 0.2 * r), 0.0214 * v * v * v / (r * 1.2))
    /** Denklem 3-20: azami geçiş eğrisi boyu (p = 1,0 m). */
    fun lsMax(r: Double) = sqrt(24.0 * 1.0 * r)

    /** Denklem 3-5: yatay kurpta yanal görüş açıklığı (m). */
    fun lateralClearance(r: Double, s: Double) = r * (1 - kotlin.math.cos(Math.toRadians(28.65 * s / r)))

    /**
     * Dever (%) — Tablo 3-12…3-14'ün dayandığı AASHTO Yöntem 5 dağılımı (sürtünme parabolü). Normal çatı
     * eğiminin altında kalırsa çatı eğimi korunur (ÇE), çatı eğimine yakınsa ters eğim kaldırılır (TE, = en).
     * Doğrulama: Vt 60, R 200 → %6,8 (tablo 6,82); Vt 100, R 1000 → %4,8 (tablo 4,80).
     * Dönüş: [e (%), durum: 0 = ÇE, 1 = TE, 2 = hesaplanan]
     */
    fun superelevation(v: Double, r: Double, emaxPct: Double, enPct: Double = 2.0): DoubleArray {
        val emax = emaxPct / 100.0
        val fmax = at(FMAX, v)
        val rmin = v * v / (127.0 * (emax + fmax))
        if (r <= rmin) return doubleArrayOf(emaxPct, 2.0)
        val vr = at(V_RUN, v)
        val rpi = vr * vr / (127.0 * emax)
        val h = emax * v * v / (vr * vr) - emax
        val ta1 = h * rpi
        val iRmin = 1.0 / rmin; val iRpi = 1.0 / rpi; val iR = 1.0 / r
        val ta2 = (fmax - h) / (iRmin - iRpi)
        val m0 = iRpi * (iRmin - iRpi) * (ta2 - ta1) / (2.0 * iRmin)
        val f = if (iR <= iRpi) m0 * (iR / iRpi) * (iR / iRpi) + iR * ta1
                else m0 * ((iRmin - iR) / (iRmin - iRpi)).let { it * it } + h + (iR - iRpi) * ta2
        val e = (v * v / (127.0 * r) - f) * 100.0
        return when {
            e < enPct * 0.7 -> doubleArrayOf(enPct, 0.0)
            e < enPct -> doubleArrayOf(enPct, 1.0)
            else -> doubleArrayOf(min(e, emaxPct), 2.0)
        }
    }

    /** Tablo 3-11: rotasyon yapılan şerit sayısı düzeltme faktörü. */
    fun bw(n1: Double) = when { n1 <= 1.0 -> 1.0; n1 <= 1.5 -> 0.83; n1 <= 2.0 -> 0.75; n1 <= 2.5 -> 0.70; n1 <= 3.0 -> 0.67; else -> 0.64 }
    /** Denklem 3-22: dever rakortmanı Lr (m); [lanes] döndürülen şerit sayısı (3,5 m eşdeğeri). */
    fun lr(v: Double, ePct: Double, lanes: Double, laneW: Double = 3.5) = laneW * lanes * ePct * bw(lanes) / at(DELTA_G, v)
    /** Denklem 3-23: çatı eğiminden %0'a geçiş Lt (m). */
    fun lt(lr: Double, ePct: Double, enPct: Double = 2.0) = if (ePct <= 0) 0.0 else enPct / ePct * lr
    /** Tablo 3-15: Lr'nin aliymandaki oranı. */
    fun lrOnTangent(v: Double, lanes: Double): Double {
        val lo = v <= 70
        return when { lanes <= 1.0 -> if (lo) 0.80 else 0.70; lanes <= 1.5 -> if (lo) 0.85 else 0.75; lanes <= 2.5 -> if (lo) 0.90 else 0.80; else -> if (lo) 0.90 else 0.85 }
    }

    // ---------------------------------------------------------------- kurp genişletmesi

    private val WR = doubleArrayOf(3000.0, 2500.0, 2000.0, 1500.0, 1000.0, 900.0, 800.0, 700.0, 600.0, 500.0, 400.0, 300.0, 250.0, 200.0, 150.0, 140.0, 130.0, 120.0, 110.0, 100.0, 90.0, 80.0, 70.0)
    /** Tablo 3-7 (WB-19), kaplama 7,2 / 6,6 / 6,0 m; satır: R, sütun: 50…100 km/sa (NaN = tanımsız) */
    private val W72 = arrayOf(
        doubleArrayOf(0.0, 0.0, 0.0, 0.0, 0.0, 0.0), doubleArrayOf(0.0, 0.0, 0.0, 0.0, 0.0, 0.1), doubleArrayOf(0.0, 0.0, 0.0, 0.1, 0.1, 0.1),
        doubleArrayOf(0.0, 0.1, 0.1, 0.1, 0.1, 0.2), doubleArrayOf(0.1, 0.2, 0.2, 0.2, 0.3, 0.3), doubleArrayOf(0.2, 0.2, 0.2, 0.3, 0.3, 0.3),
        doubleArrayOf(0.2, 0.2, 0.3, 0.3, 0.3, 0.4), doubleArrayOf(0.3, 0.3, 0.3, 0.4, 0.4, 0.4), doubleArrayOf(0.3, 0.4, 0.4, 0.4, 0.5, 0.5),
        doubleArrayOf(0.4, 0.4, 0.5, 0.5, 0.6, 0.6), doubleArrayOf(0.5, 0.6, 0.6, 0.7, 0.7, 0.8), doubleArrayOf(0.7, 0.8, 0.8, 0.9, 1.0, 1.0),
        doubleArrayOf(0.9, 1.0, 1.0, 1.1, 1.1, Double.NaN), doubleArrayOf(1.1, 1.2, 1.3, 1.3, Double.NaN, Double.NaN), doubleArrayOf(1.5, 1.6, 1.7, 1.8, Double.NaN, Double.NaN),
        doubleArrayOf(1.6, 1.7, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(1.8, 1.8, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(1.9, 2.0, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.1, 2.2, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.3, 2.4, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.5, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.8, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(3.2, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN))
    private val W66 = arrayOf(
        doubleArrayOf(0.2, 0.3, 0.3, 0.3, 0.3, 0.3), doubleArrayOf(0.3, 0.3, 0.3, 0.3, 0.3, 0.4), doubleArrayOf(0.3, 0.3, 0.3, 0.4, 0.4, 0.4),
        doubleArrayOf(0.3, 0.4, 0.4, 0.4, 0.4, 0.5), doubleArrayOf(0.4, 0.5, 0.5, 0.5, 0.6, 0.6), doubleArrayOf(0.5, 0.5, 0.5, 0.6, 0.6, 0.6),
        doubleArrayOf(0.5, 0.5, 0.6, 0.6, 0.6, 0.7), doubleArrayOf(0.6, 0.6, 0.6, 0.7, 0.7, 0.7), doubleArrayOf(0.6, 0.7, 0.7, 0.7, 0.8, 0.8),
        doubleArrayOf(0.7, 0.7, 0.8, 0.8, 0.9, 0.9), doubleArrayOf(0.8, 0.9, 0.9, 1.0, 1.0, 1.1), doubleArrayOf(1.0, 1.1, 1.1, 1.2, 1.3, 1.3),
        doubleArrayOf(1.2, 1.3, 1.3, 1.4, 1.4, Double.NaN), doubleArrayOf(1.4, 1.5, 1.6, 1.6, Double.NaN, Double.NaN), doubleArrayOf(1.8, 1.9, 2.0, 2.1, Double.NaN, Double.NaN),
        doubleArrayOf(1.9, 2.0, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.1, 2.1, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.2, 2.3, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.4, 2.5, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.6, 2.7, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.8, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(3.1, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(3.5, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN))
    private val W60 = arrayOf(
        doubleArrayOf(0.5, 0.6, 0.6, 0.6, 0.6, 0.6), doubleArrayOf(0.6, 0.6, 0.6, 0.6, 0.6, 0.7), doubleArrayOf(0.6, 0.6, 0.6, 0.7, 0.7, 0.7),
        doubleArrayOf(0.6, 0.7, 0.7, 0.7, 0.7, 0.8), doubleArrayOf(0.7, 0.8, 0.8, 0.8, 0.9, 0.9), doubleArrayOf(0.8, 0.8, 0.8, 0.9, 0.9, 0.9),
        doubleArrayOf(0.8, 0.8, 0.9, 0.9, 0.9, 1.0), doubleArrayOf(0.9, 0.9, 0.9, 1.0, 1.0, 1.0), doubleArrayOf(0.9, 1.0, 1.0, 1.0, 1.1, 1.1),
        doubleArrayOf(1.0, 1.0, 1.1, 1.1, 1.2, 1.2), doubleArrayOf(1.1, 1.2, 1.2, 1.3, 1.3, 1.4), doubleArrayOf(1.3, 1.4, 1.4, 1.5, 1.6, 1.6),
        doubleArrayOf(1.5, 1.6, 1.6, 1.7, 1.7, Double.NaN), doubleArrayOf(1.7, 1.8, 1.9, 1.9, Double.NaN, Double.NaN), doubleArrayOf(2.1, 2.2, 2.3, 2.4, Double.NaN, Double.NaN),
        doubleArrayOf(2.2, 2.3, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.4, 2.4, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.5, 2.6, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(2.7, 2.8, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(2.9, 3.0, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(3.1, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN),
        doubleArrayOf(3.4, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN), doubleArrayOf(3.8, Double.NaN, Double.NaN, Double.NaN, Double.NaN, Double.NaN))
    /** Tablo 3-8: düzeltme faktörleri SU-9, WB-12, WB-20D, WB-33D (aynı R satırları) */
    private val WCORR = arrayOf(
        doubleArrayOf(-0.4, -0.3, 0.0, 0.0), doubleArrayOf(-0.4, -0.3, 0.0, 0.1), doubleArrayOf(-0.4, -0.4, 0.0, 0.1), doubleArrayOf(-0.4, -0.4, -0.1, 0.1),
        doubleArrayOf(-0.5, -0.4, -0.1, 0.1), doubleArrayOf(-0.5, -0.4, -0.1, 0.1), doubleArrayOf(-0.5, -0.4, -0.1, 0.2), doubleArrayOf(-0.5, -0.5, -0.1, 0.2),
        doubleArrayOf(-0.6, -0.5, -0.1, 0.2), doubleArrayOf(-0.6, -0.5, -0.2, 0.3), doubleArrayOf(-0.7, -0.6, -0.2, 0.3), doubleArrayOf(-0.8, -0.7, -0.3, 0.4),
        doubleArrayOf(-0.9, -0.8, -0.3, 0.5), doubleArrayOf(-1.1, -0.9, -0.4, 0.6), doubleArrayOf(-1.3, -1.1, -0.6, 0.8), doubleArrayOf(-1.4, -1.2, -0.6, 0.9),
        doubleArrayOf(-1.5, -1.2, -0.6, 1.0), doubleArrayOf(-1.6, -1.3, -0.7, 1.1), doubleArrayOf(-1.7, -1.4, -0.8, 1.2), doubleArrayOf(-1.8, -1.5, -0.8, 1.3),
        doubleArrayOf(-2.0, -1.6, -0.9, 1.4), doubleArrayOf(-2.2, -1.8, -1.0, 1.6), doubleArrayOf(-2.5, -2.0, -1.2, 1.9))

    /** Tasarım taşıtları (Tablo 2-4) — kurp genişletmesinde kullanılanlar. */
    val VEHICLES = listOf("WB-12", "WB-19", "SU-9", "WB-20D", "WB-33D")

    /**
     * Kurp genişletmesi (m), iki şeritli kaplama (Tablo 3-7 + 3-8). [pav] kaplama genişliği, [veh] tasarım taşıtı.
     * R < 70 m için NaN (Bölüm 5.2.7.1). 3 şeritte ×1,5, 4 şeritte ×2,0.
     */
    fun widening(r: Double, v: Double, pav: Double, veh: String, lanes: Int = 2): Double {
        if (r < 70) return Double.NaN
        if (r > 3000) return 0.0
        fun rowVal(tab: Array<DoubleArray>, i: Int): Double {
            val x = ((v.coerceIn(50.0, 100.0)) - 50.0) / 10.0
            val a = tab[i]; val j = x.toInt().coerceAtMost(4); val f = x - j
            var p = a[j]; var q = a[j + 1]
            if (p.isNaN()) { var k = j; while (k > 0 && a[k].isNaN()) k--; p = a[k] }
            if (q.isNaN()) q = p
            return p + (q - p) * f
        }
        fun tabVal(tab: Array<DoubleArray>): Double {
            var i = 0; while (i + 1 < WR.size && WR[i + 1] >= r) i++
            if (i + 1 >= WR.size) return rowVal(tab, WR.size - 1)
            val r0 = WR[i]; val r1 = WR[i + 1]; val t = (r0 - r) / (r0 - r1)
            return rowVal(tab, i) + (rowVal(tab, i + 1) - rowVal(tab, i)) * t
        }
        val w = when {
            pav >= 7.2 -> tabVal(W72)
            pav >= 6.6 -> tabVal(W66) + (tabVal(W72) - tabVal(W66)) * (pav - 6.6) / 0.6
            pav >= 6.0 -> tabVal(W60) + (tabVal(W66) - tabVal(W60)) * (pav - 6.0) / 0.6
            else -> tabVal(W60) + (6.0 - pav) / 2.0
        }
        val ci = when (veh) { "SU-9" -> 0; "WB-12" -> 1; "WB-20D" -> 2; "WB-33D" -> 3; else -> -1 }
        var corr = 0.0
        if (ci >= 0) {
            var i = 0; while (i + 1 < WR.size && WR[i + 1] >= r) i++
            corr = if (i + 1 >= WR.size) WCORR[WR.size - 1][ci] else WCORR[i][ci] + (WCORR[i + 1][ci] - WCORR[i][ci]) * (WR[i] - r) / (WR[i] - WR[i + 1])
        }
        val k = when { lanes >= 4 -> 2.0; lanes == 3 -> 1.5; else -> 1.0 }
        return max(0.0, (w + corr) * k)
    }

    // ---------------------------------------------------------------- yol sınıfları (Tablo 2-3, 3-16, 4-1, Özet Tablo I/II)

    enum class Topo(val label: String) { FLAT(Tr("Düz")), ROLLING(Tr("Dalgalı")), MOUNTAIN(Tr("Dağlık")) }

    /**
     * Yol sınıfı: tasarım hızları (yüksek, düşük), azami boyuna eğim (%), şerit ve banket genişlikleri, azami dever,
     * bölünmüş mü. Her biri topoğrafyaya göre [düz, dalgalı, dağlık].
     */
    class RoadClass(val id: String, val label: String, val group: String, val divided: Boolean, val emax: Double,
                    val speeds: Array<IntArray>, val maxGrade: DoubleArray, val lane: DoubleArray, val shoulder: DoubleArray,
                    val platform: DoubleArray) {
        fun speedOptions(t: Topo) = speeds[t.ordinal]
        fun grade(t: Topo) = maxGrade[t.ordinal]
        fun laneW(t: Topo) = lane[t.ordinal]
        fun shoulderW(t: Topo) = shoulder[t.ordinal]
    }

    val CLASSES = listOf(
        RoadClass("B", Tr("Bölünmüş yol"), Tr("Kent dışı"), true, 8.0,
            arrayOf(intArrayOf(110, 90), intArrayOf(100, 80), intArrayOf(80, 60)), doubleArrayOf(4.0, 5.0, 6.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(2.5, 2.5, 2.5), doubleArrayOf(25.0, 25.0, 25.0)),
        RoadClass("1", Tr("1. sınıf iki yönlü"), Tr("Kent dışı"), false, 8.0,
            arrayOf(intArrayOf(100, 80), intArrayOf(80, 70), intArrayOf(70, 60)), doubleArrayOf(4.0, 6.0, 7.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(2.5, 2.5, 2.5), doubleArrayOf(12.0, 12.0, 12.0)),
        RoadClass("2", Tr("2. sınıf iki yönlü"), Tr("Kent dışı"), false, 8.0,
            arrayOf(intArrayOf(80, 70), intArrayOf(70, 60), intArrayOf(60, 40)), doubleArrayOf(5.0, 7.0, 8.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(1.5, 1.5, 1.5), doubleArrayOf(10.0, 10.0, 10.0)),
        RoadClass("3", Tr("3. sınıf iki yönlü"), Tr("Kent dışı"), false, 8.0,
            arrayOf(intArrayOf(70, 60), intArrayOf(60, 50), intArrayOf(50, 30)), doubleArrayOf(6.0, 8.0, 12.0),
            doubleArrayOf(3.0, 3.0, 3.0), doubleArrayOf(1.0, 1.0, 1.0), doubleArrayOf(8.0, 8.0, 8.0)),
        RoadClass("4", Tr("4. sınıf iki yönlü"), Tr("Kent dışı"), false, 8.0,
            arrayOf(intArrayOf(50, 40), intArrayOf(40, 30), intArrayOf(30, 20)), doubleArrayOf(6.0, 12.0, 16.0),
            doubleArrayOf(3.0, 2.75, 2.5), doubleArrayOf(0.5, 0.5, 0.5), doubleArrayOf(7.0, 6.5, 6.0)),
        RoadClass("CB", Tr("Çevre yolu · bölünmüş"), Tr("Kentsel"), true, 8.0,
            arrayOf(intArrayOf(110, 80), intArrayOf(90, 70), intArrayOf(80, 60)), doubleArrayOf(4.0, 5.0, 6.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(2.5, 2.5, 2.5), doubleArrayOf(25.0, 25.0, 25.0)),
        RoadClass("CI", Tr("Çevre yolu · iki yönlü"), Tr("Kentsel"), false, 8.0,
            arrayOf(intArrayOf(90, 60), intArrayOf(80, 60), intArrayOf(60, 50)), doubleArrayOf(4.0, 6.0, 7.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(2.5, 2.5, 2.5), doubleArrayOf(12.0, 12.0, 12.0)),
        RoadClass("KB", Tr("Kent içi · bölünmüş"), Tr("Kentsel"), true, 4.0,
            arrayOf(intArrayOf(80, 60), intArrayOf(70, 50), intArrayOf(60, 40)), doubleArrayOf(4.0, 5.0, 6.0),
            doubleArrayOf(3.25, 3.25, 3.25), doubleArrayOf(1.0, 1.0, 1.0), doubleArrayOf(Double.NaN, Double.NaN, Double.NaN)),
        RoadClass("KI", Tr("Kent içi · iki yönlü"), Tr("Kentsel"), false, 4.0,
            arrayOf(intArrayOf(70, 50), intArrayOf(60, 30), intArrayOf(60, 30)), doubleArrayOf(4.0, 6.0, 7.0),
            doubleArrayOf(3.5, 3.5, 3.5), doubleArrayOf(1.0, 1.0, 1.0), doubleArrayOf(Double.NaN, Double.NaN, Double.NaN)))

    fun cls(id: String) = CLASSES.firstOrNull { it.id == id } ?: CLASSES[1]

    /** Tablo 3-1 / 3-18 gösterimi için hızın tablo değerine yuvarlanmış hâli. */
    fun roundSpeed(v: Double) = (Math.round(v / 10.0) * 10).toInt().coerceIn(20, 120)
    fun absMin(a: Double, b: Double) = if (abs(a) < abs(b)) a else b
}
