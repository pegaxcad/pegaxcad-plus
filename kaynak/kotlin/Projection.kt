package com.pega.sahacad

import kotlin.math.*

/**
 * Koordinat sistemi tanımı: Türkiye TUREF (ITRF96, GRS80) 3° dilimli TM ve dünya geneli WGS84 UTM (6°, k0 0,9996,
 * güneyde 10 000 000 m yukarı değer). WGS84 ile GRS80 elipsoidi farkı mm'nin çok altındadır.
 */
data class CrsDef(val name: String, val centralMeridian: Double, val epsg: Int, val k0: Double = 1.0, val falseNorthing: Double = 0.0,
                  /** dünya kütüphanesinden (EPSG) gelen sistem; [centralMeridian] o zaman anahtardır (CrsLib.KEY0 + EPSG) */
                  val lib: CrsLib.Def? = null) {
    val world get() = k0 != 1.0 || lib != null
}

/** Etkin projeksiyonun ölçek ve yukarı ötelemesi (bütün dönüşümlerin varsayılanı). */
object ProjParams {
    @Volatile var k0 = 1.0
    @Volatile var fn = 0.0
    fun use(c: CrsDef) { k0 = c.k0; fn = c.falseNorthing }
}

object Crs {
    val list = listOf(
        CrsDef("ITRF96 TM27", 27.0, 5253),
        CrsDef("ITRF96 TM30", 30.0, 5254),
        CrsDef("ITRF96 TM33", 33.0, 5255),
        CrsDef("ITRF96 TM36", 36.0, 5256),
        CrsDef("ITRF96 TM39", 39.0, 5257),
        CrsDef("ITRF96 TM42", 42.0, 5258),
        CrsDef("ITRF96 TM45", 45.0, 5259),
    ) + (1..60).map { z -> CrsDef(Tr("WGS84 UTM {0}N", z), -183.0 + 6 * z, 32600 + z, 0.9996, 0.0) } +
        (1..60).map { z -> CrsDef(Tr("WGS84 UTM {0}S", z), -183.0 + 6 * z, 32700 + z, 0.9996, 10_000_000.0) }

    /** Kütüphane sistemlerinin indisi: [LIB0] + EPSG (sıra değişse de kalıcı). */
    const val LIB0 = 1_000_000
    fun libDef(d: CrsLib.Def) = CrsDef(d.name, d.key, d.epsg, 1.0, 0.0, d)
    /** İndisten sistem: 0..list-1 yerleşik (TUREF, WGS84 UTM), LIB0+EPSG kütüphane; geçersizse TM30. */
    fun at(i: Int): CrsDef = atOrNull(i) ?: list[1]
    fun atOrNull(i: Int): CrsDef? = when {
        i in list.indices -> list[i]
        i >= LIB0 -> CrsLib.byEpsg(i - LIB0)?.let { libDef(it) }
        else -> null
    }
    fun valid(i: Int): Int = if (atOrNull(i) != null) i else 1
    /** Orta meridyen / anahtardan sistem (kayıtlı çizimlerin dilimini göstermek için). */
    fun byKey(cm: Double): CrsDef? = if (CrsLib.isKey(cm)) CrsLib.byKey(cm)?.let { libDef(it) } else list.firstOrNull { !it.world && it.centralMeridian == cm }
    fun indexOf(c: CrsDef): Int = c.lib?.let { LIB0 + it.epsg } ?: list.indexOf(c)

    /** Boylam / enlem için UTM dilimi (listede indis). */
    fun utmIndex(lonDeg: Double, latDeg: Double): Int {
        val z = (((lonDeg + 180) / 6).toInt() + 1).coerceIn(1, 60)
        return 7 + (z - 1) + if (latDeg < 0) 60 else 0
    }

    /** Boylama göre en uygun 3° dilimin orta meridyeni. */
    fun suggestedMeridian(lonDeg: Double): Int = (Math.round(lonDeg / 3.0) * 3).toInt()
}

/**
 * GRS80 elipsoidi üzerinde Transverse Mercator (Krüger serisi, n^3).
 * 3° dilim içinde pyproj/PROJ ile mm altı uyumlu (EPSG:5253–5259 ile test edildi).
 * k0 = 1, sağa değer 500000, yukarı değer 0.
 */
object TransverseMercator {
    private const val A = 6378137.0
    private const val F = 1.0 / 298.257222101
    private val n = F / (2 - F)
    private val aHat = A / (1 + n) * (1 + n * n / 4 + n.pow(4) / 64)
    private val alpha = doubleArrayOf(
        n / 2 - 2.0 / 3 * n * n + 5.0 / 16 * n * n * n,
        13.0 / 48 * n * n - 3.0 / 5 * n * n * n,
        61.0 / 240 * n * n * n
    )
    private val beta = doubleArrayOf(
        n / 2 - 2.0 / 3 * n * n + 37.0 / 96 * n * n * n,
        1.0 / 48 * n * n + 1.0 / 15 * n * n * n,
        17.0 / 480 * n * n * n
    )
    private val delta = doubleArrayOf(
        2 * n - 2.0 / 3 * n * n - 2 * n * n * n,
        7.0 / 3 * n * n - 8.0 / 5 * n * n * n,
        56.0 / 15 * n * n * n
    )
    private val e = sqrt(F * (2 - F))

    /** @return [sağa değer (Y / Easting), yukarı değer (X / Northing)] */
    fun forward(
        latDeg: Double, lonDeg: Double, cmDeg: Double,
        k0: Double = ProjParams.k0, falseEasting: Double = 500000.0, falseNorthing: Double = ProjParams.fn
    ): DoubleArray {
        if (CrsLib.isKey(cmDeg)) return CrsLib.byKey(cmDeg)?.forward(latDeg, lonDeg) ?: doubleArrayOf(Double.NaN, Double.NaN)
        val phi = Math.toRadians(latDeg)
        val dl = Math.toRadians(lonDeg - cmDeg)
        val t = sinh(atanh(sin(phi)) - e * atanh(e * sin(phi)))
        val xiP = atan2(t, cos(dl))
        val etaP = atanh(sin(dl) / sqrt(1 + t * t))
        var xi = xiP
        var eta = etaP
        for (j in 1..3) {
            xi += alpha[j - 1] * sin(2 * j * xiP) * cosh(2 * j * etaP)
            eta += alpha[j - 1] * cos(2 * j * xiP) * sinh(2 * j * etaP)
        }
        return doubleArrayOf(falseEasting + k0 * aHat * eta, falseNorthing + k0 * aHat * xi)
    }

    /** Ters dönüşüm. @return [enlem, boylam] derece. pyproj'a göre hata < 1 mm. */
    fun inverse(
        easting: Double, northing: Double, cmDeg: Double,
        k0: Double = ProjParams.k0, falseEasting: Double = 500000.0, falseNorthing: Double = ProjParams.fn
    ): DoubleArray {
        if (CrsLib.isKey(cmDeg)) return CrsLib.byKey(cmDeg)?.inverse(easting, northing) ?: doubleArrayOf(Double.NaN, Double.NaN)
        val xi = (northing - falseNorthing) / (k0 * aHat)
        val eta = (easting - falseEasting) / (k0 * aHat)
        var xiP = xi
        var etaP = eta
        for (j in 1..3) {
            xiP -= beta[j - 1] * sin(2 * j * xi) * cosh(2 * j * eta)
            etaP -= beta[j - 1] * cos(2 * j * xi) * sinh(2 * j * eta)
        }
        val chi = asin(sin(xiP) / cosh(etaP))
        var phi = chi
        for (j in 1..3) phi += delta[j - 1] * sin(2 * j * chi)
        val lon = cmDeg + Math.toDegrees(atan2(sinh(etaP), cos(xiP)))
        return doubleArrayOf(Math.toDegrees(phi), lon)
    }
}

object Geo {
    /** Açıklık (semt), grad, kuzeyden saat yönünde 0–400. */
    fun gradValue(e1: Double, n1: Double, e2: Double, n2: Double): Double {
        var g = atan2(e2 - e1, n2 - n1) * 200 / PI
        if (g < 0) g += 400
        return g
    }
    fun grad(e1: Double, n1: Double, e2: Double, n2: Double): String =
        String.format(java.util.Locale.US, Tr("%.4f g"), gradValue(e1, n1, e2, n2))
}
