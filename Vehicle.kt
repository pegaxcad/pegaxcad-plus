package com.pega.sahacad

import java.util.Locale
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sign
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

/**
 * Araç benzetimi (yüzey üzerinde sürüş) — Android'den bağımsız.
 *
 * Boyuna dinamik: çekiş kuvveti motor gücüyle sınırlı (F = P / v) ve tutunmayla (μ · N · çekişteki yük payı);
 * eğim direnci m·g·sinθ, yuvarlanma direnci Crr·N, hava direnci ½ρ·CdA·v², fren μ·N. Yokuşta güç yetmezse araç
 * yavaşlar, tutunma yetmezse çıkamaz; inişte fren tutulmazsa hızlanır. Yön: bisiklet modeli (dingil arası, direksiyon
 * açısı). Uyarılar: dik yokuş, iniş hızı, yan eğim (devrilme), çıkılamayan eğim, model sınırı.
 */
object Vehicle {
    class Spec(val name: String, val mass: Double, val powerW: Double, val maxKmh: Double, val mu: Double, val driveShare: Double,
               val crr: Double, val cda: Double, val length: Double, val width: Double, val height: Double, val wheelbase: Double,
               /** uyarı eşikleri: yokuş (dz/dx), yan eğim */
               val warnGrade: Double, val warnCross: Double, val dangerCross: Double, val color: Int, val truck: Boolean)

    val CAR = Spec(Tr("Binek araç"), 1400.0, 85_000.0, 120.0, 0.8, 0.55, 0.013, 0.68, 4.4, 1.8, 1.45, 2.65, 0.15, 0.20, 0.32, 0x2563EB, false)
    val PICKUP = Spec(Tr("Arazi aracı (4×4)"), 2100.0, 120_000.0, 100.0, 0.8, 1.0, 0.02, 1.0, 5.2, 1.9, 1.8, 3.1, 0.25, 0.25, 0.38, 0x16A34A, false)
    val TRUCK = Spec(Tr("Kamyon (dolu)"), 26_000.0, 280_000.0, 80.0, 0.65, 0.65, 0.009, 7.0, 8.4, 2.5, 3.3, 4.6, 0.08, 0.12, 0.22, 0xF59E0B, true)
    val ALL = listOf(CAR, PICKUP, TRUCK)

    private const val G = 9.81
    private const val RHO = 1.2

    class State(var x: Double, var y: Double) {
        var z = Double.NaN
        var hx = 0.0; var hy = 1.0          // yön (birim)
        var v = 0.0                          // m/s (+ ileri, − geri)
        var grade = 0.0                      // gidiş yönünde eğim (dz/dx)
        var cross = 0.0                      // yan eğim (sağa dz/dx)
        var odo = 0.0
        var warn: String? = null
        var level = 0                        // 0 yok, 1 dikkat, 2 tehlike
        var advisedKmh = 0.0                 // eğime göre önerilen en yüksek hız
        var phase = 0.0                      // tekerlek dönüşü (görsel)
        var stopT = 0.0                      // geri tutulurken durma süresi (geri vites için)
    }

    /** Eğime göre güvenli hız önerisi (km/sa): dik yokuş / iniş ve yan eğimde düşer. */
    fun advised(spec: Spec, grade: Double, cross: Double): Double {
        val g = abs(grade); val c = abs(cross)
        var k = 1.0 - g / (spec.warnGrade * 2.2) - c / (spec.dangerCross * 1.6)
        if (grade < 0) k -= g * 2.0          // inişte daha da yavaş
        return (spec.maxKmh * k).coerceIn(5.0, spec.maxKmh)
    }

    /**
     * Bir zaman adımı. [throttle] −1…1 (+ gaz, − fren / geri), [steer] −1…1 (+ sağa), [dt] saniye.
     */
    fun step(t: TinModel, s: State, spec: Spec, throttle: Double, steer: Double, dt: Double) {
        s.warn = null; s.level = 0
        val gr = Walker.gradientAt(t, s.x, s.y) ?: doubleArrayOf(0.0, 0.0)
        val rx = s.hy; val ry = -s.hx
        s.grade = gr[0] * s.hx + gr[1] * s.hy
        s.cross = gr[0] * rx + gr[1] * ry
        val th = atan(s.grade)
        val n = spec.mass * G * cos(th)
        val fGrade = spec.mass * G * sin(th)
        val vMax = spec.maxKmh / 3.6
        val traction = spec.mu * n * spec.driveShare
        var fDrive = 0.0; var fBrake = 0.0
        val v = s.v
        if (throttle > 0.02) {
            if (v < -0.3) fBrake = throttle * spec.mu * n                       // geri giderken ileri: önce fren
            else if (v < vMax) fDrive = min(throttle * spec.powerW / max(abs(v), 1.5), traction)
        } else if (throttle < -0.02) {
            if (v > 0.3) { fBrake = -throttle * spec.mu * n; s.stopT = 0.0 }
            else if (s.stopT < 0.6 && v > -0.3) { s.stopT += dt }                          // durdu: bir an bekler
            else if (v > -8 / 3.6) fDrive = -min(-throttle * spec.powerW * 0.4 / max(abs(v), 1.5), traction)   // geri vites
        } else s.stopT = 0.0
        val dir = if (abs(v) > 1e-3) sign(v) else 0.0
        val fRoll = spec.crr * n * dir
        val fAero = 0.5 * RHO * spec.cda * v * v * dir
        val fEngine = if (abs(throttle) <= 0.02) 0.012 * spec.mass * G * dir else 0.0   // motor freni
        var a = (fDrive - fGrade - fRoll - fAero - fEngine - fBrake * dir) / spec.mass
        // duran araç: eğim tutunmayı aşmıyorsa ve gaz yoksa el freni tutar
        if (abs(v) < 0.05 && abs(throttle) <= 0.02 && abs(fGrade) < spec.mu * n) a = 0.0
        // geri tutulup durmuşken (geri vitese geçmeden) fren tutar
        if (throttle < -0.02 && fDrive == 0.0 && fBrake == 0.0 && abs(v) < 0.3 && abs(fGrade) < spec.mu * n) { a = 0.0; s.v = 0.0 }
        var nv = s.v + a * dt
        // frenle sıfırı geçme (yön değiştirmesin)
        if (fBrake > 0 && v != 0.0 && sign(nv) != sign(v)) nv = 0.0
        if (fDrive == 0.0 && v != 0.0 && sign(nv) != sign(v) && abs(fGrade) < spec.mu * n) nv = 0.0
        s.v = nv.coerceIn(-8 / 3.6, vMax)
        // yön (bisiklet modeli)
        val delta = steer.coerceIn(-1.0, 1.0) * Math.toRadians(if (spec.truck) 30.0 else 35.0)
        val yawRate = s.v / spec.wheelbase * tan(delta)
        val ang = -yawRate * dt                      // + direksiyon sağa: saat yönünde
        val nhx = s.hx * cos(ang) - s.hy * sin(ang); val nhy = s.hx * sin(ang) + s.hy * cos(ang)
        val hl = hypot(nhx, nhy); s.hx = nhx / hl; s.hy = nhy / hl
        // konum
        val nx = s.x + s.hx * s.v * dt; val ny = s.y + s.hy * s.v * dt
        val nz = t.zAt(nx, ny)
        if (nz.isNaN()) { s.v = 0.0; s.warn = Tr("Arazi modelinin sınırı"); s.level = 1 }
        else { s.odo += abs(s.v) * dt; s.x = nx; s.y = ny; s.z = nz }
        s.phase += s.v * dt / 0.45
        // uyarılar (en önemlisi kalır)
        s.advisedKmh = advised(spec, s.grade, s.cross)
        val tr = I18n.loc
        val dirTravel = if (abs(s.v) > 0.3) sign(s.v) else if (throttle < -0.02) -1.0 else 1.0
        val up = s.grade * dirTravel                                // gidiş yönünde yükselen +
        fun warn(l: Int, m: String) { if (l >= s.level) { s.level = l; s.warn = m } }
        if (abs(fGrade) > traction && up > 0 && abs(throttle) > 0.02) warn(2, String.format(tr, Tr("Bu yokuşu çıkamaz (%%%.0f) · tutunma yetmiyor"), up * 100))
        else if (up > spec.warnGrade) warn(1, String.format(tr, Tr("Dik yokuş %%%.0f · araç yavaşlıyor"), up * 100))
        if (up < -spec.warnGrade && abs(s.v) * 3.6 > s.advisedKmh) warn(if (abs(s.v) * 3.6 > s.advisedKmh * 1.4) 2 else 1, String.format(tr, Tr("İniş %%%.0f · fren yapın, hız artıyor"), -up * 100))
        val c = abs(s.cross)
        if (c > spec.dangerCross) warn(2, String.format(tr, Tr("Yan eğim %%%.0f · DEVRİLME TEHLİKESİ"), c * 100))
        else if (c > spec.warnCross) warn(1, String.format(tr, Tr("Yan eğim %%%.0f · devrilme riski"), c * 100))
        if (s.warn == null && abs(s.v) * 3.6 > s.advisedKmh + 3) warn(1, String.format(tr, Tr("Eğime göre önerilen hız %.0f km/sa"), s.advisedKmh))
    }

    // ---------------------------------------------------------------- görünüm

    private fun rgb(c: Int) = floatArrayOf((c shr 16 and 0xFF) / 255f, (c shr 8 and 0xFF) / 255f, (c and 0xFF) / 255f)
    private val TIRE = rgb(0x1B1F23); private val GLASS = rgb(0x93C5FD); private val DARK = rgb(0x374151); private val LIGHT = rgb(0xFDE68A)
    private val RED = rgb(0xDC2626); private val BED = rgb(0x6B7280)

    /**
     * Araç gövdesi araziye oturur: ileri ve sağ eksenler eğimle eğilir (görüntüdeki abartı [ex] hesaba katılır).
     * Kutular: gövde, kabin / camlar, (kamyonda) damper, dört tekerlek, farlar, stop lambaları; yerde gölge.
     */
    fun figure(spec: Spec, s: State, ex: Double): List<TinGlView.Overlay> {
        val px = ArrayList<Double>(900); val col = ArrayList<Float>(1200)
        val g = s.z
        // görüntü uzayında eksenler
        var fx = s.hx; var fy = s.hy; var fz = s.grade * ex
        var l = sqrt(fx * fx + fy * fy + fz * fz); fx /= l; fy /= l; fz /= l
        var rx = s.hy; var ry = -s.hx; var rz = s.cross * ex
        l = sqrt(rx * rx + ry * ry + rz * rz); rx /= l; ry /= l; rz /= l
        // yukarı = sağ × ileri
        var ux = ry * fz - rz * fy; var uy = rz * fx - rx * fz; var uz = rx * fy - ry * fx
        if (uz < 0) { ux = -ux; uy = -uy; uz = -uz }
        val light = doubleArrayOf(-0.4, -0.5, 0.77)
        fun box(a0: Double, b0: Double, u0: Double, w: Double, d: Double, h: Double, c: FloatArray) {
            val corners = Array(8) { i ->
                val a = a0 + (if (i and 1 == 0) -w / 2 else w / 2)
                val b = b0 + (if (i and 2 == 0) -d / 2 else d / 2)
                val u = u0 + (if (i and 4 == 0) -h / 2 else h / 2)
                doubleArrayOf(s.x + rx * a + fx * b + ux * u, s.y + ry * a + fy * b + uy * u, (rz * a + fz * b + uz * u))
            }
            val faces = arrayOf(intArrayOf(0, 2, 3, 1), intArrayOf(4, 5, 7, 6), intArrayOf(0, 1, 5, 4), intArrayOf(2, 6, 7, 3), intArrayOf(0, 4, 6, 2), intArrayOf(1, 3, 7, 5))
            val mc = DoubleArray(3) { k -> corners.sumOf { it[k] } / 8 }
            for (f in faces) {
                val p0 = corners[f[0]]; val p1 = corners[f[1]]; val p2 = corners[f[2]]
                val ax = p1[0] - p0[0]; val ay = p1[1] - p0[1]; val az = p1[2] - p0[2]
                val bx = p2[0] - p0[0]; val by = p2[1] - p0[1]; val bz = p2[2] - p0[2]
                var nx = ay * bz - az * by; var ny = az * bx - ax * bz; var nz = ax * by - ay * bx
                val nl = sqrt(nx * nx + ny * ny + nz * nz).takeIf { it > 1e-12 } ?: 1.0
                nx /= nl; ny /= nl; nz /= nl
                val fc = DoubleArray(3) { k -> (p0[k] + p1[k] + p2[k] + corners[f[3]][k]) / 4 }
                if ((fc[0] - mc[0]) * nx + (fc[1] - mc[1]) * ny + (fc[2] - mc[2]) * nz < 0) { nx = -nx; ny = -ny; nz = -nz }
                val ll = sqrt(light[0] * light[0] + light[1] * light[1] + light[2] * light[2])
                val sh = (0.42 + 0.62 * max(0.0, (nx * light[0] + ny * light[1] + nz * light[2]) / ll)).toFloat()
                for (tri in arrayOf(intArrayOf(f[0], f[1], f[2]), intArrayOf(f[0], f[2], f[3]))) for (vi in tri) {
                    val p = corners[vi]
                    px.add(p[0]); px.add(p[1]); px.add(g + p[2] / ex)
                    col.add(min(1f, c[0] * sh)); col.add(min(1f, c[1] * sh)); col.add(min(1f, c[2] * sh)); col.add(1f)
                }
            }
        }
        val L = spec.length; val W = spec.width; val H = spec.height
        val body = rgb(spec.color)
        val wr = if (spec.truck) 0.55 else 0.34                 // tekerlek yarıçapı
        val wb = spec.wheelbase
        // tekerlekler
        for (sd in intArrayOf(-1, 1)) for (ax in doubleArrayOf(-wb / 2, wb / 2)) box(sd * (W / 2 - 0.12), ax, wr, 0.3, wr * 2, wr * 2, TIRE)
        if (spec.truck) {
            // kabin önde, damper arkada
            val cabL = 2.2
            box(0.0, L / 2 - cabL / 2, wr + 1.15, W, cabL, 1.9, body)
            box(0.0, L / 2 - 0.05, wr + 1.55, W * 0.9, 0.1, 0.8, GLASS)
            box(0.0, -cabL / 2 + 0.2, wr + 0.45, W * 0.95, L - cabL, 0.5, DARK)             // şasi
            box(0.0, -cabL / 2 + 0.2, wr + 1.35, W, L - cabL - 0.3, 1.3, BED)               // damper
            box(0.0, -cabL / 2 + 0.2, wr + 2.02, W * 0.9, L - cabL - 0.6, 0.06, rgb(0x8B6F47)) // yük
        } else {
            box(0.0, 0.0, wr + 0.38, W, L, 0.62, body)                                          // alt gövde
            box(0.0, -0.25, wr + 0.92, W * 0.86, L * 0.5, 0.5, body)                            // kabin
            box(0.0, L * 0.25 - 0.25 + 0.02, wr + 0.92, W * 0.8, 0.06, 0.42, GLASS)            // ön cam
            box(0.0, -0.25 - L * 0.25 - 0.02, wr + 0.92, W * 0.8, 0.06, 0.4, GLASS)            // arka cam
            for (sd in intArrayOf(-1, 1)) box(sd * (W * 0.43 + 0.02), -0.25, wr + 0.94, 0.04, L * 0.44, 0.36, GLASS)
        }
        for (sd in intArrayOf(-1, 1)) {
            box(sd * (W / 2 - 0.25), L / 2 + 0.02, wr + 0.5, 0.3, 0.05, 0.14, LIGHT)
            box(sd * (W / 2 - 0.2), -L / 2 - 0.02, wr + 0.5, 0.25, 0.05, 0.14, RED)
        }
        val fig = TinGlView.Overlay(px.toDoubleArray(), col.toFloatArray(), lines = false, triangles = true, lift = false)
        // gölge
        val sp = ArrayList<Double>(); val sc = ArrayList<Float>()
        val n = 24
        for (i in 0 until n) {
            val a0 = 2 * PI * i / n; val a1 = 2 * PI * (i + 1) / n
            for ((a, r) in listOf(0.0 to 0.0, a0 to 1.0, a1 to 1.0)) {
                val lx = W * 0.62 * r * cos(a); val ly = L * 0.58 * r * sin(a)
                sp.add(s.x + s.hy * lx + s.hx * ly); sp.add(s.y - s.hx * lx + s.hy * ly); sp.add(g + 0.04 / ex)
                sc.add(0f); sc.add(0f); sc.add(0f); sc.add(if (r == 0.0) 0.45f else 0.08f)
            }
        }
        return listOf(TinGlView.Overlay(sp.toDoubleArray(), sc.toFloatArray(), lines = false, triangles = true, lift = true), fig)
    }
}
