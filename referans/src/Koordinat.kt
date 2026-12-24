package com.pega.sahacad

import java.io.BufferedWriter
import java.io.File

/**
 * Koordinat ve geoit hakemi: `ReferansKt --koordinat <çıktı> <crslib.bin> <tg20.bin> <egm08.bin>`.
 * Her satır girdisini de taşır; Rust (`pegax-diff --koordinat`) aynı girdiyle hesaplar. Alanlar `|` ile ayrılır.
 */
internal fun koordinat(a: List<String>) {
    CrsLib.init { File(a[1]).inputStream() }
    Geoid.load { File(a[2]).inputStream() }
    Geoid.loadGlobal { File(a[3]).inputStream() }
    checkNotNull(Geoid.loadGlobalNow())
    val rnd = java.util.Random(6)
    File(a[0]).bufferedWriter(bufferSize = 1 shl 20).use { w ->
        for (d in CrsLib.all()) {
            w.satir("sistem", d.epsg, d.name, d.method, d.country, d.datum, d.helmert?.acc ?: -2.0)
            val dogu = if (d.east < d.west) d.east + 360 else d.east
            // geçerlilik alanı 5×5, biraz ve epey dışı
            for (i in 0..4) for (j in 0..4) w.nokta(d, d.south + (d.north - d.south) * i / 4, sar(d.west + (dogu - d.west) * j / 4))
            w.nokta(d, (d.south - 2).coerceAtLeast(-89.0), sar(d.west - 3))
            w.nokta(d, (d.north + 3).coerceAtMost(89.0), sar(dogu + 4))
        }
        for (c in Crs.list) for (k in 0 until 40) {
            val guney = c.falseNorthing != 0.0
            val lat = rnd.nextDouble() * 84 * (if (guney) -1 else 1); val lon = c.centralMeridian + (rnd.nextDouble() - 0.5) * 8
            val en = TransverseMercator.forward(lat, lon, c.centralMeridian, c.k0, 500000.0, c.falseNorthing)
            val g = TransverseMercator.inverse(en[0], en[1], c.centralMeridian, c.k0, 500000.0, c.falseNorthing)
            w.satir("yerlesik", c.epsg, c.name, lat, lon, en[0], en[1], g[0], g[1])
        }
        for (k in 0 until 60_000) {
            val tr = k % 3 != 0
            val lat = if (tr) 34.5 + rnd.nextDouble() * 9.5 else -91 + rnd.nextDouble() * 182
            val lon = if (tr) 24.5 + rnd.nextDouble() * 21.5 else -200 + rnd.nextDouble() * 400
            w.satir("geoit", lat, lon, Geoid.undulation(lat, lon), Geoid.modelAt(lat, lon))
        }
        for (k in 0 until 2000) {
            val lat = -90 + rnd.nextDouble() * 180; val lon = if (k < 200) (-180 + 2 * k).toDouble() / 1 else -185 + rnd.nextDouble() * 370
            w.satir("dilim", lat, lon, Crs.list[Crs.utmIndex(lon, lat)].epsg, Crs.suggestedMeridian(lon))
            val q = DoubleArray(4) { rnd.nextInt(7) - 3.0 + if (k < 500) 0.0 else rnd.nextDouble() }
            w.satir("semt", q[0], q[1], q[2], q[3], Geo.gradValue(q[0], q[1], q[2], q[3]))
        }
    }
}

private fun sar(l: Double) = if (l > 180) l - 360 else if (l < -180) l + 360 else l
private fun BufferedWriter.satir(vararg v: Any) { write(v.joinToString("|")); write("\n") }
private fun BufferedWriter.nokta(d: CrsLib.Def, lat: Double, lon: Double) {
    val en = d.forward(lat, lon); val g = d.inverse(en[0], en[1])
    satir("nokta", d.epsg, lat, lon, en[0], en[1], g[0], g[1], d.contains(lat, lon))
}
