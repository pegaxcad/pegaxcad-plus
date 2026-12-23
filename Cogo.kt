package com.pega.sahacad

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * COGO hesapları (Android'den bağımsız, test edilebilir). Koordinatlar: e = Y (sağa, doğu), n = X (yukarı, kuzey),
 * z kot (yoksa NaN). Açıklık grad, kuzeyden saat yönünde 0–400.
 */
object Cogo {
    class P(val e: Double, val n: Double, val z: Double = Double.NaN)

    fun azimuth(a: P, b: P): Double { var g = atan2(b.e - a.e, b.n - a.n) * 200 / PI; if (g < 0) g += 400; return g }

    class Inverse(val dist: Double, val slope: Double, val az: Double, val de: Double, val dn: Double, val dz: Double, val gradePct: Double)
    /** Ters hesap: yatay mesafe, eğik mesafe (kotlar varsa), açıklık, farklar, eğim %. */
    fun inverse(a: P, b: P): Inverse {
        val de = b.e - a.e; val dn = b.n - a.n; val d = hypot(de, dn)
        val dz = if (a.z.isNaN() || b.z.isNaN()) Double.NaN else b.z - a.z
        return Inverse(d, if (dz.isNaN()) Double.NaN else hypot(d, dz), azimuth(a, b), de, dn, dz, if (dz.isNaN() || d < 1e-9) Double.NaN else dz / d * 100)
    }

    /** Kutupsal nokta: [a]'dan [azGrad] açıklığında [dist] mesafede. */
    fun polar(a: P, azGrad: Double, dist: Double): P {
        val r = azGrad * PI / 200
        return P(a.e + dist * sin(r), a.n + dist * cos(r), a.z)
    }

    /** İki doğru (a–b, c–d) kesişimi; paralelse null. */
    fun lineLine(a: P, b: P, c: P, d: P): P? {
        val r1e = b.e - a.e; val r1n = b.n - a.n; val r2e = d.e - c.e; val r2n = d.n - c.n
        val den = r1e * r2n - r1n * r2e
        if (abs(den) < 1e-12 * (hypot(r1e, r1n) * hypot(r2e, r2n)).coerceAtLeast(1e-30)) return null
        val t = ((c.e - a.e) * r2n - (c.n - a.n) * r2e) / den
        return P(a.e + t * r1e, a.n + t * r1n)
    }

    /** İki çember (mesafe–mesafe) kesişimi: 0, 1 ya da 2 nokta. [0] a→b yönüne göre SAĞDAKİ, [1] soldaki. */
    fun circleCircle(a: P, ra: Double, b: P, rb: Double): List<P> {
        val d = hypot(b.e - a.e, b.n - a.n)
        if (d < 1e-9 || d > ra + rb + 1e-9 || d < abs(ra - rb) - 1e-9) return emptyList()
        val x = (d * d + ra * ra - rb * rb) / (2 * d)
        val h = sqrt((ra * ra - x * x).coerceAtLeast(0.0))
        val ue = (b.e - a.e) / d; val un = (b.n - a.n) / d
        val me = a.e + x * ue; val mn = a.n + x * un
        // sağ dik: (un, -ue)
        val right = P(me + h * un, mn - h * ue); val left = P(me - h * un, mn + h * ue)
        return if (h < 1e-9) listOf(right) else listOf(right, left)
    }

    class Foot(val p: P, val chainage: Double, val offset: Double, val length: Double)
    /** Dik inme: [p]'den a–b doğrusuna ayak noktası, a'dan doğru boyunca mesafe, dik uzaklık (sağ +, sol −). */
    fun perpendicular(a: P, b: P, p: P): Foot? {
        val le = b.e - a.e; val ln = b.n - a.n; val L = hypot(le, ln); if (L < 1e-9) return null
        val ue = le / L; val un = ln / L
        val t = (p.e - a.e) * ue + (p.n - a.n) * un
        val off = (p.e - a.e) * un - (p.n - a.n) * ue          // sağ +
        val z = if (a.z.isNaN() || b.z.isNaN()) Double.NaN else a.z + (b.z - a.z) * t / L
        return Foot(P(a.e + t * ue, a.n + t * un, z), t, off, L)
    }

    /** Doğru üzerinde nokta: a'dan b yönünde [dist] (eksi: geriye), dik [offset] (sağ +). Kot doğrusal. */
    fun along(a: P, b: P, dist: Double, offset: Double): P? {
        val le = b.e - a.e; val ln = b.n - a.n; val L = hypot(le, ln); if (L < 1e-9) return null
        val ue = le / L; val un = ln / L
        val z = if (a.z.isNaN() || b.z.isNaN()) Double.NaN else a.z + (b.z - a.z) * dist / L
        return P(a.e + dist * ue + offset * un, a.n + dist * un - offset * ue, z)
    }
}
