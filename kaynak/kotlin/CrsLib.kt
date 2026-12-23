package com.pega.sahacad

import java.io.InputStream
import kotlin.math.*

/**
 * Dünya koordinat sistemleri kütüphanesi (v1.99): EPSG veri tabanından (PROJ proj.db, EPSG kullanım koşulları)
 * üretilmiş, metre birimli ~4000 projeksiyonlu sistem. res/raw/crslib.bin: "CRS1" + zlib(UTF-8 satırlar):
 * epsg|ad|yöntem|a|1/f|parametreler (EPSG kodu=değer; açı derece, uzunluk metre)|WGS84 Helmert (tür,tx,ty,tz,rx,ry,rz,ds,doğruluk)|
 * güney,kuzey,batı,doğu|ülke / alan|jeodezik sistem adı
 *
 * Desteklenen yöntemler: Transverse Mercator (ve güneye yönelik), Lambert konik 1SP / 2SP, eğik stereografik,
 * Hotine eğik Mercator A / B, kutup stereografik A / B, Cassini-Soldner, Mercator A / B, Pseudo-Mercator.
 * Datum: GNSS konumu WGS84 kabul edilir; Helmert'i olan eski datumlara (ED50, OSGB36, Amersfoort…) çevrilir. Modern
 * ITRF tabanlı datumlarda (ETRS89, GDA2020, NAD83(2011), NZGD2000, SIRGAS…) RTK düzeltmesi zaten o datumda verildiği
 * için dönüşüm uygulanmaz.
 *
 * Uygulamanın geri kalanı koordinat sistemini orta meridyen değeriyle tanır ([TransverseMercator.forward]'a verilen
 * cm). Kütüphane sistemleri için bu değer [KEY0] + EPSG koddur (gerçek boylam olamaz); dönüşümler buraya yönlenir.
 */
object CrsLib {
    const val KEY0 = 100_000.0
    fun isKey(cm: Double) = cm >= KEY0
    fun epsgOfKey(cm: Double) = (cm - KEY0).roundToInt()

    class Helmert(val type: String, val tx: Double, val ty: Double, val tz: Double, val rx: Double, val ry: Double, val rz: Double, val ds: Double, val acc: Double) {
        val identity get() = tx == 0.0 && ty == 0.0 && tz == 0.0 && rx == 0.0 && ry == 0.0 && rz == 0.0 && ds == 0.0
    }

    class Def(val epsg: Int, val name: String, val method: String, val a: Double, val rf: Double, val p: Map<Int, Double>,
              val helmert: Helmert?, val south: Double, val north: Double, val west: Double, val east: Double, val area: String, val datum: String) {
        val key get() = KEY0 + epsg
        val proj: Proj by lazy { Proj.make(this) }
        fun contains(lat: Double, lon: Double): Boolean {
            if (lat < south - 0.05 || lat > north + 0.05) return false
            return if (west <= east) lon >= west - 0.05 && lon <= east + 0.05 else lon >= west - 0.05 || lon <= east + 0.05
        }
        /** Ülke süzgeci için kısa ad. */
        val country get() = area.substringBefore(" - ").substringBefore(" between").substringBefore(":").substringBefore(" north of").substringBefore(" south of").substringBefore(" east of").substringBefore(" west of").trim()
        val methodLabel get() = when (method) {
            "TM" -> "Transverse Mercator"; "TMSO" -> "Transverse Mercator (South Orientated)"; "LCC1" -> "Lambert Conformal Conic (1SP)"
            "LCC2" -> "Lambert Conformal Conic (2SP)"; "OSTE" -> "Oblique Stereographic"; "HOMA", "HOMB" -> "Hotine Oblique Mercator"
            "PSA", "PSB" -> "Polar Stereographic"; "CASS" -> "Cassini-Soldner"; "MERCPV" -> "Pseudo-Mercator"; else -> "Mercator"
        }

        // ---- WGS84 enlem/boylam (derece) ↔ ızgara (doğu, kuzey)
        fun forward(latDeg: Double, lonDeg: Double): DoubleArray {
            val ll = fromWgs(latDeg, lonDeg)
            return proj.forward(Math.toRadians(ll[0]), Math.toRadians(ll[1]))
        }
        fun inverse(e: Double, n: Double): DoubleArray {
            val r = proj.inverse(e, n)
            return toWgs(Math.toDegrees(r[0]), Math.toDegrees(r[1]))
        }
        private fun fromWgs(lat: Double, lon: Double): DoubleArray {
            val h = helmert ?: return doubleArrayOf(lat, lon)
            if (h.identity) return doubleArrayOf(lat, lon)
            val x = Geod.toXyz(lat, lon, 6378137.0, 298.257223563)
            val y = apply(h, x, inverse = true)
            return Geod.fromXyz(y, a, rf)
        }
        private fun toWgs(lat: Double, lon: Double): DoubleArray {
            val h = helmert ?: return doubleArrayOf(lat, lon)
            if (h.identity) return doubleArrayOf(lat, lon)
            val x = Geod.toXyz(lat, lon, a, rf)
            val y = apply(h, x, inverse = false)
            return Geod.fromXyz(y, 6378137.0, 298.257223563)
        }
        private fun apply(h: Helmert, x: DoubleArray, inverse: Boolean): DoubleArray {
            val s = PI / 648000.0
            var rx = h.rx * s; var ry = h.ry * s; var rz = h.rz * s
            if (h.type == "CF") { rx = -rx; ry = -ry; rz = -rz }
            val m = 1 + h.ds * 1e-6
            return if (!inverse) doubleArrayOf(
                h.tx + m * (x[0] - rz * x[1] + ry * x[2]),
                h.ty + m * (rz * x[0] + x[1] - rx * x[2]),
                h.tz + m * (-ry * x[0] + rx * x[1] + x[2]))
            else {
                val u = (x[0] - h.tx) / m; val v = (x[1] - h.ty) / m; val w = (x[2] - h.tz) / m
                doubleArrayOf(u + rz * v - ry * w, -rz * u + v + rx * w, ry * u - rx * v + w)
            }
        }
    }

    @Volatile private var defs: List<Def>? = null
    private var byEpsg: Map<Int, Def> = emptyMap()
    private var opener: (() -> InputStream)? = null

    fun init(open: () -> InputStream) { if (opener == null) opener = open }

    fun all(): List<Def> {
        defs?.let { return it }
        synchronized(this) {
            defs?.let { return it }
            val list = runCatching { opener?.invoke()?.use { parse(it.readBytes()) } }.getOrNull() ?: emptyList()
            byEpsg = list.associateBy { it.epsg }
            defs = list
            return list
        }
    }
    fun byEpsg(code: Int): Def? { all(); return byEpsg[code] }
    fun byKey(cm: Double): Def? = byEpsg(epsgOfKey(cm))

    fun parse(bin: ByteArray): List<Def> {
        require(String(bin, 0, 4, Charsets.US_ASCII) == "CRS1")
        val inf = java.util.zip.Inflater(); inf.setInput(bin, 4, bin.size - 4)
        val out = java.io.ByteArrayOutputStream(bin.size * 8); val buf = ByteArray(65536)
        while (!inf.finished()) { val n = inf.inflate(buf); if (n == 0 && inf.needsInput()) break; out.write(buf, 0, n) }
        inf.end()
        val res = ArrayList<Def>(4200)
        for (line in out.toString("UTF-8").split('\n')) {
            val f = line.split('|'); if (f.size < 10) continue
            val p = HashMap<Int, Double>()
            for (kv in f[5].split(';')) if (kv.contains('=')) p[kv.substringBefore('=').toInt()] = kv.substringAfter('=').toDouble()
            val h = f[6].takeIf { it.isNotEmpty() }?.split(',')?.let { q -> Helmert(q[0], q[1].toDouble(), q[2].toDouble(), q[3].toDouble(), q[4].toDouble(), q[5].toDouble(), q[6].toDouble(), q[7].toDouble(), q.getOrNull(8)?.toDoubleOrNull() ?: -1.0) }
            val b = f[7].split(',').map { it.toDouble() }
            res.add(Def(f[0].toInt(), f[1], f[2], f[3].toDouble(), f[4].toDouble(), p, h, b[0], b[1], b[2], b[3], f[8], f[9]))
        }
        return res
    }
}

/** Jeodezik ↔ yer merkezli dik koordinat (yükseklik 0 alınır; datum kaymasında etkisi ihmal edilebilir). */
object Geod {
    fun toXyz(latDeg: Double, lonDeg: Double, a: Double, rf: Double): DoubleArray {
        val f = 1 / rf; val e2 = f * (2 - f)
        val la = Math.toRadians(latDeg); val lo = Math.toRadians(lonDeg)
        val n = a / sqrt(1 - e2 * sin(la) * sin(la))
        return doubleArrayOf(n * cos(la) * cos(lo), n * cos(la) * sin(lo), n * (1 - e2) * sin(la))
    }
    fun fromXyz(x: DoubleArray, a: Double, rf: Double): DoubleArray {
        val f = 1 / rf; val e2 = f * (2 - f)
        val p = hypot(x[0], x[1]); val lon = atan2(x[1], x[0])
        var lat = atan2(x[2], p * (1 - e2))
        repeat(6) { val n = a / sqrt(1 - e2 * sin(lat) * sin(lat)); val h = p / cos(lat) - n; lat = atan2(x[2], p * (1 - e2 * n / (n + h))) }
        return doubleArrayOf(Math.toDegrees(lat), Math.toDegrees(lon))
    }
}

/** Projeksiyon (radyan ↔ metre), EPSG Guidance Note 7-2 formülleri. */
abstract class Proj(a0: Double, rf: Double) {
    val a = a0
    val f = 1 / rf
    val e2 = f * (2 - f)
    val e = sqrt(e2)
    abstract fun forward(phi: Double, lam: Double): DoubleArray
    abstract fun inverse(x: Double, y: Double): DoubleArray

    protected fun tfun(phi: Double): Double { val s = sin(phi); return tan(PI / 4 - phi / 2) / ((1 - e * s) / (1 + e * s)).pow(e / 2) }
    protected fun mfun(phi: Double): Double { val s = sin(phi); return cos(phi) / sqrt(1 - e2 * s * s) }
    /** t'den enlem (izometrik ters, yineleme). */
    protected fun phiFromT(t: Double): Double {
        var phi = PI / 2 - 2 * atan(t)
        repeat(15) { val s = sin(phi); val nx = PI / 2 - 2 * atan(t * ((1 - e * s) / (1 + e * s)).pow(e / 2)); if (abs(nx - phi) < 1e-14) return nx; phi = nx }
        return phi
    }
    protected fun wrap(l: Double): Double { var x = l; while (x > PI) x -= 2 * PI; while (x < -PI) x += 2 * PI; return x }

    companion object {
        private fun r(d: Double?) = Math.toRadians(d ?: 0.0)
        fun make(d: CrsLib.Def): Proj {
            val p = d.p
            return when (d.method) {
                "TM" -> TmProj(d.a, d.rf, r(p[8801]), r(p[8802]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, false)
                "TMSO" -> TmProj(d.a, d.rf, r(p[8801]), r(p[8802]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, true)
                "LCC1" -> LccProj(d.a, d.rf, r(p[8801]), r(p[8802]), r(p[8801]), r(p[8801]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, true)
                "LCC2" -> LccProj(d.a, d.rf, r(p[8821]), r(p[8822]), r(p[8823]), r(p[8824]), 1.0, p[8826] ?: 0.0, p[8827] ?: 0.0, false)
                "OSTE" -> OsteProj(d.a, d.rf, r(p[8801]), r(p[8802]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0)
                "HOMA" -> HomProj(d.a, d.rf, r(p[8811]), r(p[8812]), r(p[8813]), r(p[8814]), p[8815] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, false)
                "HOMB" -> HomProj(d.a, d.rf, r(p[8811]), r(p[8812]), r(p[8813]), r(p[8814]), p[8815] ?: 1.0, p[8816] ?: 0.0, p[8817] ?: 0.0, true)
                "PSA" -> PolarProj(d.a, d.rf, r(p[8801]), r(p[8802]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, Double.NaN)
                "PSB" -> PolarProj(d.a, d.rf, if ((p[8832] ?: 0.0) >= 0) PI / 2 else -PI / 2, r(p[8833]), 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, r(p[8832]))
                "CASS" -> CassProj(d.a, d.rf, r(p[8801]), r(p[8802]), p[8806] ?: 0.0, p[8807] ?: 0.0)
                "MERCA" -> MercProj(d.a, d.rf, r(p[8802]), p[8805] ?: 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, false)
                "MERCB" -> MercProj(d.a, d.rf, r(p[8802]), MercProj.k0B(d.a, d.rf, r(p[8823])), p[8806] ?: 0.0, p[8807] ?: 0.0, false)
                "MERCPV" -> MercProj(d.a, d.rf, r(p[8802]), 1.0, p[8806] ?: 0.0, p[8807] ?: 0.0, true)
                else -> error("method")
            }
        }
    }
}

/** Transverse Mercator, Krüger n⁶ serisi (Karney 2011). [so]: güneye yönelik (Lo): iç koordinat = −batı, −güney. */
class TmProj(a0: Double, rf: Double, val phi0: Double, val lam0: Double, val k0: Double, val fe: Double, val fn: Double, val so: Boolean) : Proj(a0, rf) {
    private val n = f / (2 - f)
    private val A = a / (1 + n) * (1 + n * n / 4 + n.pow(4) / 64 + n.pow(6) / 256)
    private val al = doubleArrayOf(
        n / 2 - 2.0 / 3 * n * n + 5.0 / 16 * n.pow(3) + 41.0 / 180 * n.pow(4) - 127.0 / 288 * n.pow(5) + 7891.0 / 37800 * n.pow(6),
        13.0 / 48 * n * n - 3.0 / 5 * n.pow(3) + 557.0 / 1440 * n.pow(4) + 281.0 / 630 * n.pow(5) - 1983433.0 / 1935360 * n.pow(6),
        61.0 / 240 * n.pow(3) - 103.0 / 140 * n.pow(4) + 15061.0 / 26880 * n.pow(5) + 167603.0 / 181440 * n.pow(6),
        49561.0 / 161280 * n.pow(4) - 179.0 / 168 * n.pow(5) + 6601661.0 / 7257600 * n.pow(6),
        34729.0 / 80640 * n.pow(5) - 3418889.0 / 1995840 * n.pow(6),
        212378941.0 / 319334400 * n.pow(6))
    private val be = doubleArrayOf(
        n / 2 - 2.0 / 3 * n * n + 37.0 / 96 * n.pow(3) - 1.0 / 360 * n.pow(4) - 81.0 / 512 * n.pow(5) + 96199.0 / 604800 * n.pow(6),
        1.0 / 48 * n * n + 1.0 / 15 * n.pow(3) - 437.0 / 1440 * n.pow(4) + 46.0 / 105 * n.pow(5) - 1118711.0 / 3870720 * n.pow(6),
        17.0 / 480 * n.pow(3) - 37.0 / 840 * n.pow(4) - 209.0 / 4480 * n.pow(5) + 5569.0 / 90720 * n.pow(6),
        4397.0 / 161280 * n.pow(4) - 11.0 / 504 * n.pow(5) - 830251.0 / 7257600 * n.pow(6),
        4583.0 / 161280 * n.pow(5) - 108847.0 / 3991680 * n.pow(6),
        20648693.0 / 638668800 * n.pow(6))
    private fun conf(phi: Double): Double = atan(sinh(atanh(sin(phi)) - e * atanh(e * sin(phi))))
    private val xi0: Double = run { val c = conf(phi0); var x = c; for (j in 1..6) x += al[j - 1] * sin(2 * j * c); x }

    override fun forward(phi: Double, lam: Double): DoubleArray {
        val dl = wrap(lam - lam0)
        val t = sinh(atanh(sin(phi)) - e * atanh(e * sin(phi)))
        val xiP = atan2(t, cos(dl)); val etaP = atanh(sin(dl) / sqrt(1 + t * t))
        var xi = xiP; var eta = etaP
        for (j in 1..6) { xi += al[j - 1] * sin(2 * j * xiP) * cosh(2 * j * etaP); eta += al[j - 1] * cos(2 * j * xiP) * sinh(2 * j * etaP) }
        val ex = k0 * A * eta; val ny = k0 * A * (xi - xi0)
        return if (so) doubleArrayOf(ex - fe, ny - fn) else doubleArrayOf(fe + ex, fn + ny)
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val ex = if (so) x + fe else x - fe; val ny = if (so) y + fn else y - fn
        val xi = ny / (k0 * A) + xi0; val eta = ex / (k0 * A)
        var xiP = xi; var etaP = eta
        for (j in 1..6) { xiP -= be[j - 1] * sin(2 * j * xi) * cosh(2 * j * eta); etaP -= be[j - 1] * cos(2 * j * xi) * sinh(2 * j * eta) }
        val tauP = sin(xiP) / sqrt(sinh(etaP) * sinh(etaP) + cos(xiP) * cos(xiP))
        var tau = tauP
        repeat(8) {
            val s = sinh(e * atanh(e * tau / sqrt(1 + tau * tau)))
            val ti = tau * sqrt(1 + s * s) - s * sqrt(1 + tau * tau)
            val d = (tauP - ti) / sqrt(1 + ti * ti) * (1 + (1 - e2) * tau * tau) / ((1 - e2) * sqrt(1 + tau * tau))
            tau += d; if (abs(d) < 1e-15) return@repeat
        }
        return doubleArrayOf(atan(tau), lam0 + atan2(sinh(etaP), cos(xiP)))
    }
}

/** Lambert konik konform 1SP / 2SP. */
class LccProj(a0: Double, rf: Double, phiF: Double, val lamF: Double, phi1: Double, phi2: Double, k0: Double, val fe: Double, val fn: Double, one: Boolean) : Proj(a0, rf) {
    private val nn: Double; private val F: Double; private val rF: Double
    private var kk = 1.0
    init {
        val m1 = mfun(phi1); val m2 = mfun(phi2); val t1 = tfun(phi1); val t2 = tfun(phi2)
        nn = if (one || abs(phi1 - phi2) < 1e-12) sin(phi1) else (ln(m1) - ln(m2)) / (ln(t1) - ln(t2))
        F = m1 / (nn * t1.pow(nn))
        rF = a * F * tfun(phiF).pow(nn) * k0
        kk = k0
    }
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val r = a * F * tfun(phi).pow(nn) * kk; val th = nn * wrap(lam - lamF)
        return doubleArrayOf(fe + r * sin(th), fn + rF - r * cos(th))
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val dx = x - fe; val dy = rF - (y - fn); val sg = sign(nn)
        val r = sg * sqrt(dx * dx + dy * dy)
        val t = (r / (a * F * kk)).pow(1 / nn)
        val th = atan2(sg * dx, sg * dy)
        return doubleArrayOf(phiFromT(t), th / nn + lamF)
    }
}

/** Eğik stereografik (EPSG 9809). */
class OsteProj(a0: Double, rf: Double, val phi0: Double, val lam0: Double, val k0: Double, val fe: Double, val fn: Double) : Proj(a0, rf) {
    private val R: Double; private val n: Double; private val c: Double; private val chi0: Double
    init {
        val s0 = sin(phi0)
        val rho0 = a * (1 - e2) / (1 - e2 * s0 * s0).pow(1.5); val nu0 = a / sqrt(1 - e2 * s0 * s0)
        R = sqrt(rho0 * nu0)
        n = sqrt(1 + e2 * cos(phi0).pow(4) / (1 - e2))
        val S1 = (1 + s0) / (1 - s0); val S2 = (1 - e * s0) / (1 + e * s0)
        val w1 = (S1 * S2.pow(e)).pow(n)
        val sinChi00 = (w1 - 1) / (w1 + 1)
        c = (n + s0) * (1 - sinChi00) / ((n - s0) * (1 + sinChi00))
        val w2 = c * w1
        chi0 = asin((w2 - 1) / (w2 + 1))
    }
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val L = n * wrap(lam - lam0) + lam0
        val s = sin(phi); val Sa = (1 + s) / (1 - s); val Sb = (1 - e * s) / (1 + e * s)
        val w = c * (Sa * Sb.pow(e)).pow(n); val chi = asin((w - 1) / (w + 1))
        val B = 1 + sin(chi) * sin(chi0) + cos(chi) * cos(chi0) * cos(L - lam0)
        return doubleArrayOf(fe + 2 * R * k0 * cos(chi) * sin(L - lam0) / B, fn + 2 * R * k0 * (sin(chi) * cos(chi0) - cos(chi) * sin(chi0) * cos(L - lam0)) / B)
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val g = 2 * R * k0 * tan(PI / 4 - chi0 / 2); val h = 4 * R * k0 * tan(chi0) + g
        val i = atan((x - fe) / (h + (y - fn))); val j = atan((x - fe) / (g - (y - fn))) - i
        val chi = chi0 + 2 * atan(((y - fn) - (x - fe) * tan(j / 2)) / (2 * R * k0))
        val L = j + 2 * i + lam0
        val lam = (L - lam0) / n + lam0
        val psi = 0.5 * ln((1 + sin(chi)) / (c * (1 - sin(chi)))) / n
        var phi = 2 * atan(exp(psi)) - PI / 2
        repeat(15) {
            val s = sin(phi)
            val psiI = ln(tan(phi / 2 + PI / 4) * ((1 - e * s) / (1 + e * s)).pow(e / 2))
            val nx = phi - (psiI - psi) * cos(phi) * (1 - e2 * s * s) / (1 - e2)
            if (abs(nx - phi) < 1e-14) { phi = nx; return@repeat }
            phi = nx
        }
        return doubleArrayOf(phi, lam)
    }
}

/** Hotine eğik Mercator, A (9812) ve B (9815). */
class HomProj(a0: Double, rf: Double, val phic: Double, val lamc: Double, val alc: Double, val gac: Double, val kc: Double, val fe: Double, val fn: Double, val varB: Boolean) : Proj(a0, rf) {
    private val B: Double; private val A: Double; private val H: Double; private val g0: Double; private val lam0: Double; private val uc: Double
    init {
        val s = sin(phic)
        B = sqrt(1 + e2 * cos(phic).pow(4) / (1 - e2))
        A = a * B * kc * sqrt(1 - e2) / (1 - e2 * s * s)
        val t0 = tfun(phic)
        var D = B * sqrt(1 - e2) / (cos(phic) * sqrt(1 - e2 * s * s)); if (D < 1) D = 1.0
        val F = D + sign(phic).let { if (it == 0.0) 1.0 else it } * sqrt(D * D - 1)
        H = F * t0.pow(B)
        val G = (F - 1 / F) / 2
        g0 = asin((sin(alc) / D).coerceIn(-1.0, 1.0))
        lam0 = lamc - asin((G * tan(g0)).coerceIn(-1.0, 1.0)) / B
        uc = if (abs(alc - PI / 2) < 1e-12) A * (lamc - lam0) else (A / B) * atan(sqrt(D * D - 1) / cos(alc)) * sign(phic)
    }
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val t = tfun(phi); val Q = H / t.pow(B); val S = (Q - 1 / Q) / 2; val T = (Q + 1 / Q) / 2
        val dl = wrap(lam - lam0)
        val V = sin(B * dl); val U = (-V * cos(g0) + S * sin(g0)) / T
        val v = A * ln((1 - U) / (1 + U)) / (2 * B)
        var u = A * atan2(S * cos(g0) + V * sin(g0), cos(B * dl)) / B
        if (varB) u -= abs(uc) * sign(phic)
        return doubleArrayOf(v * cos(gac) + u * sin(gac) + fe, u * cos(gac) - v * sin(gac) + fn)
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val v = (x - fe) * cos(gac) - (y - fn) * sin(gac)
        var u = (y - fn) * cos(gac) + (x - fe) * sin(gac)
        if (varB) u += abs(uc) * sign(phic)
        val Q = exp(-B * v / A); val S = (Q - 1 / Q) / 2; val T = (Q + 1 / Q) / 2
        val V = sin(B * u / A); val U = ((V * cos(g0) + S * sin(g0)) / T).coerceIn(-1 + 1e-15, 1 - 1e-15)
        val t = (H / sqrt((1 + U) / (1 - U))).pow(1 / B)
        val lam = lam0 - atan2(S * cos(g0) - V * sin(g0), cos(B * u / A)) / B
        return doubleArrayOf(phiFromT(t), lam)
    }
}

/** Kutup stereografik A (9810) / B (9829). */
class PolarProj(a0: Double, rf: Double, phi0: Double, val lam0: Double, k0In: Double, val fe: Double, val fn: Double, phic: Double) : Proj(a0, rf) {
    private val north = phi0 > 0
    private val k0: Double
    private val cst = sqrt((1 + e).pow(1 + e) * (1 - e).pow(1 - e))
    init {
        k0 = if (phic.isNaN()) k0In else {
            val pc = abs(phic); val tc = tfun(pc); val mc = mfun(pc)
            if (abs(pc - PI / 2) < 1e-12) 1.0 else mc * cst / (2 * tc)
        }
    }
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val p = if (north) phi else -phi
        val t = tfun(p); val rho = 2 * a * k0 * t / cst; val dl = lam - lam0
        return if (north) doubleArrayOf(fe + rho * sin(dl), fn - rho * cos(dl)) else doubleArrayOf(fe + rho * sin(dl), fn + rho * cos(dl))
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val dx = x - fe; val dy = y - fn
        val rho = hypot(dx, dy); val t = rho * cst / (2 * a * k0)
        val p = phiFromT(t)
        return if (north) doubleArrayOf(p, lam0 + atan2(dx, -dy)) else doubleArrayOf(-p, lam0 + atan2(dx, dy))
    }
}

/** Cassini-Soldner (9806). */
class CassProj(a0: Double, rf: Double, val phi0: Double, val lam0: Double, val fe: Double, val fn: Double) : Proj(a0, rf) {
    private fun M(p: Double) = a * ((1 - e2 / 4 - 3 * e2 * e2 / 64 - 5 * e2.pow(3) / 256) * p - (3 * e2 / 8 + 3 * e2 * e2 / 32 + 45 * e2.pow(3) / 1024) * sin(2 * p) +
            (15 * e2 * e2 / 256 + 45 * e2.pow(3) / 1024) * sin(4 * p) - (35 * e2.pow(3) / 3072) * sin(6 * p))
    private val M0 = M(phi0)
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val A = wrap(lam - lam0) * cos(phi); val T = tan(phi).pow(2); val C = e2 * cos(phi).pow(2) / (1 - e2)
        val nu = a / sqrt(1 - e2 * sin(phi).pow(2))
        val x = fe + nu * (A - T * A.pow(3) / 6 - (8 - T + 8 * C) * T * A.pow(5) / 120)
        val y = fn + M(phi) - M0 + nu * tan(phi) * (A * A / 2 + (5 - T + 6 * C) * A.pow(4) / 24)
        return doubleArrayOf(x, y)
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val M1 = M0 + (y - fn)
        val mu = M1 / (a * (1 - e2 / 4 - 3 * e2 * e2 / 64 - 5 * e2.pow(3) / 256))
        val e1 = (1 - sqrt(1 - e2)) / (1 + sqrt(1 - e2))
        val p1 = mu + (3 * e1 / 2 - 27 * e1.pow(3) / 32) * sin(2 * mu) + (21 * e1 * e1 / 16 - 55 * e1.pow(4) / 32) * sin(4 * mu) +
                (151 * e1.pow(3) / 96) * sin(6 * mu) + (1097 * e1.pow(4) / 512) * sin(8 * mu)
        val T1 = tan(p1).pow(2); val nu1 = a / sqrt(1 - e2 * sin(p1).pow(2)); val rho1 = a * (1 - e2) / (1 - e2 * sin(p1).pow(2)).pow(1.5)
        val D = (x - fe) / nu1
        val phi = p1 - (nu1 * tan(p1) / rho1) * (D * D / 2 - (1 + 3 * T1) * D.pow(4) / 24)
        val lam = lam0 + (D - T1 * D.pow(3) / 3 + (1 + 3 * T1) * T1 * D.pow(5) / 15) / cos(p1)
        return doubleArrayOf(phi, lam)
    }
}

/** Mercator A / B ve Pseudo-Mercator (küresel). */
class MercProj(a0: Double, rf: Double, val lam0: Double, val k0: Double, val fe: Double, val fn: Double, val sph: Boolean) : Proj(a0, rf) {
    companion object { fun k0B(a: Double, rf: Double, p1: Double): Double { val f = 1 / rf; val e2 = f * (2 - f); return cos(p1) / sqrt(1 - e2 * sin(p1).pow(2)) } }
    override fun forward(phi: Double, lam: Double): DoubleArray {
        val x = fe + a * k0 * wrap(lam - lam0)
        val y = if (sph) fn + a * ln(tan(PI / 4 + phi / 2)) else { val s = sin(phi); fn + a * k0 * ln(tan(PI / 4 + phi / 2) * ((1 - e * s) / (1 + e * s)).pow(e / 2)) }
        return doubleArrayOf(x, y)
    }
    override fun inverse(x: Double, y: Double): DoubleArray {
        val lam = (x - fe) / (a * k0) + lam0
        val t = exp((fn - y) / (a * k0))
        return doubleArrayOf(if (sph) PI / 2 - 2 * atan(t) else phiFromT(t), lam)
    }
}
