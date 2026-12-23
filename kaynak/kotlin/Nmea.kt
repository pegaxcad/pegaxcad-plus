package com.pega.sahacad

import kotlin.math.sqrt

/**
 * GNSS çözümü (harici alıcıdan, NMEA GGA [+GST]).
 * hEll = GGA yüksekliği (MSL) + jeoit ayrımı = anten referans noktasının elipsoidal yüksekliği.
 */
class GnssFix(
    val lat: Double, val lon: Double,
    val altMsl: Double, val geoidSep: Double,
    val quality: Int, val sats: Int, val hdop: Double,
    val age: Double, val station: String,
    val utc: String,
    val sigLat: Double = Double.NaN, val sigLon: Double = Double.NaN, val sigAlt: Double = Double.NaN,
    val satsInView: Int = -1
) {
    val received: Long = System.currentTimeMillis()
    val hEll: Double get() = if (geoidSep.isNaN()) altMsl else altMsl + geoidSep
    val hasGst: Boolean get() = !sigLat.isNaN() && !sigLon.isNaN()

    /** Yatay hassasiyet (m): GST varsa ondan, yoksa çözüm türüne göre kaba tahmin. */
    val sigmaH: Double get() = if (hasGst) sqrt(sigLat * sigLat + sigLon * sigLon) else when (quality) {
        4 -> 0.02; 5 -> 0.3; 2, 9 -> 0.8; 3 -> 1.0
        else -> if (hdop.isNaN()) 5.0 else hdop * 2.5
    }
    val sigmaV: Double get() = if (!sigAlt.isNaN()) sigAlt else sigmaH * 1.8
}

object FixType {
    /** GGA kalite göstergesi → Türkçe etiket. */
    fun label(q: Int) = when (q) {
        0 -> Tr("ÇÖZÜM YOK"); 1 -> Tr("TEKİL"); 2 -> "DGPS"; 3 -> "PPS"; 4 -> "FIX"; 5 -> "FLOAT"
        6 -> Tr("TAHMİN"); 7 -> "ELLE"; 8 -> Tr("SİMÜLASYON"); 9 -> "SBAS"
        else -> "?"
    }
    fun color(q: Int) = when (q) {
        4 -> Theme.OK; 5 -> Theme.WARN; 2, 9 -> 0xFFFB923C.toInt()
        else -> Theme.BAD
    }
}

/**
 * Akış halindeki bayt verisinden NMEA cümlelerini çıkarır. Arada ikili veri (RTCM yankısı,
 * üretici mesajları) olsa da '$' ile başlayan ve sağlaması tutan satırları ayıklar.
 */
class NmeaParser(private val onFix: (GnssFix, String) -> Unit, private val onLine: (String) -> Unit = {}) {
    private val buf = StringBuilder(128)
    private var inSentence = false
    var lines = 0L; private set
    var badChecksum = 0L; private set
    private var gst: DoubleArray? = null      // lat, lon, alt sigma
    private var gstTime = ""
    private var gstAt = 0L
    private var inView = -1

    fun feed(b: ByteArray, off: Int, len: Int) {
        for (i in off until off + len) {
            val c = (b[i].toInt() and 0xFF)
            if (c == '$'.code) { buf.setLength(0); buf.append('$'); inSentence = true; continue }
            if (!inSentence) continue
            if (c == '\n'.code || c == '\r'.code) {
                if (buf.length > 6) handle(buf.toString())
                inSentence = false; buf.setLength(0); continue
            }
            if (c < 32 || c > 126 || buf.length > 400) { inSentence = false; buf.setLength(0); continue }
            buf.append(c.toChar())
        }
    }

    fun feedLine(s: String) { val b = (s + "\r\n").toByteArray(Charsets.US_ASCII); feed(b, 0, b.size) }

    private fun handle(s: String) {
        val star = s.lastIndexOf('*')
        if (star > 0 && star + 3 <= s.length) {
            var cs = 0
            for (k in 1 until star) cs = cs xor s[k].code
            val given = s.substring(star + 1, star + 3).toIntOrNull(16)
            if (given == null || given != cs) { badChecksum++; return }
        }
        lines++
        onLine(s)
        val body = if (star > 0) s.substring(1, star) else s.substring(1)
        val f = body.split(',')
        if (f[0] == "INS.NAVI") { runCatching { ReceiverTilt.fromNmea(f) }; return }
        if (f[0] == "PASHR") { if (f.getOrNull(1) == "POS") parsePashrPos(f); return }
        if (f[0].length < 5) return
        when (f[0].substring(f[0].length - 3)) {
            "GGA" -> { runCatching { SatStore.epoch() }; parseGga(f, s) }
            "GST" -> parseGst(f)
            "GSV" -> { if (f.size > 3) f[3].toIntOrNull()?.let { if (f[0].startsWith("GP") || f[0].startsWith("GN")) inView = maxOf(inView, it) }
                runCatching { SatStore.gsv(f) } }
            "GSA" -> runCatching { SatStore.gsa(f) }
            "RMC" -> runCatching { TrustedClock.rmc(f) }
            "ZDA" -> runCatching { TrustedClock.zda(f) }
        }
        runCatching { ReceiverBattery.fromNmea(f, s) }
    }

    private var ggaAt = 0L

    /**
     * Spectra / Ashtech (SP60, SP80, SP85, SP90m, ProMark…) özel konum cümlesi:
     * $PASHR,POS,mod,uydu,zaman,enlem,N,boylam,E,elipsoid_yük,düz_yaşı,rota,hız,dikey_hız,PDOP,HDOP,VDOP,TDOP,sürüm
     * mod: 0 tekil · 1 DGPS · 2 RTK float · 3 RTK fix · 9 SBAS. Yükseklik WGS84 elipsoidi üzerindendir.
     * Alıcı aynı anda GGA da veriyorsa GGA esas alınır. NTRIP (VRS) için eşdeğer bir GGA üretilir.
     */
    private fun parsePashrPos(f: List<String>) {
        if (f.size < 16) return
        if (System.currentTimeMillis() - ggaAt < 3000) return
        runCatching { SatStore.epoch() }
        val q = when (f[2].trim().toIntOrNull()) { 0 -> 1; 1 -> 2; 2 -> 5; 3 -> 4; 9 -> 9; null -> 0; else -> 1 }
        val lat = latLon(f[5], f[6], 2); val lon = latLon(f[7], f[8], 3)
        val sats = f[3].trim().toIntOrNull() ?: 0
        val hdop = f[15].toDoubleOrNull() ?: Double.NaN
        val alt = f[9].toDoubleOrNull() ?: Double.NaN
        val age = f[10].toDoubleOrNull() ?: Double.NaN
        val gga = withChecksum("GPGGA," + f[4] + "," + f[5] + "," + f[6] + "," + f[7] + "," + f[8] + "," +
            (if (lat.isNaN()) 0 else q) + "," + String.format(java.util.Locale.US, "%02d", sats) + "," + f[15] + "," +
            f[9] + ",M,0.0,M," + (if (q == 1 || age.isNaN()) "" else f[10]) + ",")
        if (lat.isNaN() || lon.isNaN()) {
            onFix(GnssFix(Double.NaN, Double.NaN, Double.NaN, Double.NaN, 0, sats, Double.NaN, Double.NaN, "", f[4]), gga)
            return
        }
        val g = gst?.takeIf { gstTime == f[4] || System.currentTimeMillis() - gstAt < 1500 }
        onFix(GnssFix(lat, lon, alt, Double.NaN, q, sats, hdop, if (q == 1) Double.NaN else age, "", f[4],
            g?.get(0) ?: Double.NaN, g?.get(1) ?: Double.NaN, g?.get(2) ?: Double.NaN, inView), gga)
    }

    private fun parseGga(f: List<String>, raw: String) {
        if (f.size < 10) return
        ggaAt = System.currentTimeMillis()
        val q = f[6].toIntOrNull() ?: 0
        val lat = latLon(f[2], f[3], 2) ; val lon = latLon(f[4], f[5], 3)
        if (lat.isNaN() || lon.isNaN()) {
            onFix(GnssFix(Double.NaN, Double.NaN, Double.NaN, Double.NaN, 0, f[7].toIntOrNull() ?: 0,
                Double.NaN, Double.NaN, "", f[1]), raw)
            return
        }
        val g = gst?.takeIf { gstTime == f[1] || System.currentTimeMillis() - gstAt < 1500 }
        val fix = GnssFix(
            lat, lon,
            f[9].toDoubleOrNull() ?: Double.NaN,
            f.getOrNull(11)?.toDoubleOrNull() ?: Double.NaN,
            q, f[7].toIntOrNull() ?: 0, f[8].toDoubleOrNull() ?: Double.NaN,
            f.getOrNull(13)?.toDoubleOrNull() ?: Double.NaN, f.getOrNull(14) ?: "",
            f[1], g?.get(0) ?: Double.NaN, g?.get(1) ?: Double.NaN, g?.get(2) ?: Double.NaN,
            inView
        )
        onFix(fix, raw)
    }

    private fun parseGst(f: List<String>) {
        if (f.size < 9) return
        val la = f[6].toDoubleOrNull(); val lo = f[7].toDoubleOrNull(); val al = f[8].toDoubleOrNull()
        if (la == null || lo == null) return
        gst = doubleArrayOf(la, lo, al ?: Double.NaN); gstTime = f[1]; gstAt = System.currentTimeMillis()
    }

    private fun latLon(v: String, hemi: String, degDigits: Int): Double {
        if (v.length < degDigits + 2) return Double.NaN
        val d = v.substring(0, degDigits).toDoubleOrNull() ?: return Double.NaN
        val m = v.substring(degDigits).toDoubleOrNull() ?: return Double.NaN
        val x = d + m / 60.0
        return if (hemi == "S" || hemi == "W") -x else x
    }

    companion object {
        /** Sağlamalı NMEA cümlesi üretir (test ve GGA gönderimi için). */
        fun withChecksum(body: String): String {
            var cs = 0
            for (ch in body) cs = cs xor ch.code
            return "$" + body + "*" + String.format("%02X", cs)
        }
    }
}
