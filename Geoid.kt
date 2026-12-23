package com.pega.sahacad

import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.floor

/**
 * Türkiye Jeoit Modeli 2020 (TG-20), 5'×5' hibrit model.
 * Kaynak: Yıldız H. ve diğ. (2020) The Turkish hybrid geoid: TG-20, V.1.0, GFZ Data Services,
 * DOI 10.5880/isg.2020.011 – Harita Genel Müdürlüğü / ISG, lisans CC BY 4.0.
 *
 * Dosya (res/raw/tg20.bin): "TG20" + lat0, lon0, dlat, dlon (double) + nlat, nlon (int), ardından
 * güneyden kuzeye satırlar, batıdan doğuya int16 (cm) jeoit ondülasyonu N. Enterpolasyon çift doğrusal.
 * Ortometrik yükseklik: H = h − N
 */
class GeoidGrid(val lat0: Double, val lon0: Double, val dlat: Double, val dlon: Double,
                val nlat: Int, val nlon: Int, private val cm: ShortArray) {

    /** Jeoit ondülasyonu N (m); model kapsamı dışında NaN. */
    fun undulation(lat: Double, lon: Double): Double {
        val fy = (lat - lat0) / dlat
        val fx = (lon - lon0) / dlon
        if (fy < -0.5 || fx < -0.5 || fy > nlat - 0.5 || fx > nlon - 0.5) return Double.NaN
        val y = fy.coerceIn(0.0, (nlat - 1).toDouble())
        val x = fx.coerceIn(0.0, (nlon - 1).toDouble())
        val i = floor(y).toInt().coerceAtMost(nlat - 2)
        val j = floor(x).toInt().coerceAtMost(nlon - 2)
        val ty = y - i; val tx = x - j
        fun v(r: Int, c: Int) = cm[r * nlon + c] / 100.0
        return (v(i, j) * (1 - tx) + v(i, j + 1) * tx) * (1 - ty) +
               (v(i + 1, j) * (1 - tx) + v(i + 1, j + 1) * tx) * ty
    }

    companion object {
        fun read(input: InputStream): GeoidGrid {
            val b = ByteBuffer.wrap(input.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
            val magic = ByteArray(4).also { b.get(it) }
            require(String(magic, Charsets.US_ASCII) == "TG20") { Tr("Geçersiz jeoit dosyası") }
            val lat0 = b.double; val lon0 = b.double; val dlat = b.double; val dlon = b.double
            val nlat = b.int; val nlon = b.int
            val cm = ShortArray(nlat * nlon) { b.short }
            return GeoidGrid(lat0, lon0, dlat, dlon, nlat, nlon, cm)
        }
    }
}

/**
 * EGM2008 küresel jeoit (NGA), 5'×5' (2,5' modelden seyreltildi; çift doğrusal enterpolasyon hatası
 * ortalama ~1 cm, en çok ~0,3 m dağlık bölgelerde). Kaynak: PROJ-data us_nga_egm08_25 (kamu malı).
 * Dosya (res/raw/egm08.bin): "EGM8" + lat0, lon0, dlat, dlon (double) + nlat, nlon (int) + zlib(int16 cm, satır
 * içinde ve satırlar arasında farklar). Satırlar güneyden kuzeye, sütunlar −180°'den doğuya (sarmal).
 */
class GlobalGrid(val lat0: Double, val lon0: Double, val dlat: Double, val dlon: Double, val nlat: Int, val nlon: Int, private val cm: ShortArray) {
    fun undulation(lat: Double, lon: Double): Double {
        if (lat.isNaN() || lon.isNaN()) return Double.NaN
        val y = ((lat - lat0) / dlat).coerceIn(0.0, (nlat - 1).toDouble())
        var x = (lon - lon0) / dlon; x = ((x % nlon) + nlon) % nlon
        val i = floor(y).toInt().coerceAtMost(nlat - 2); val j = floor(x).toInt() % nlon; val j1 = (j + 1) % nlon
        val ty = y - i; val tx = x - floor(x)
        fun v(r: Int, c: Int) = cm[r * nlon + c] / 100.0
        return (v(i, j) * (1 - tx) + v(i, j1) * tx) * (1 - ty) + (v(i + 1, j) * (1 - tx) + v(i + 1, j1) * tx) * ty
    }
    companion object {
        fun read(input: InputStream): GlobalGrid {
            val all = input.readBytes()
            val b = ByteBuffer.wrap(all).order(ByteOrder.LITTLE_ENDIAN)
            val magic = ByteArray(4).also { b.get(it) }
            require(String(magic, Charsets.US_ASCII) == "EGM8") { "EGM2008" }
            val lat0 = b.double; val lon0 = b.double; val dlat = b.double; val dlon = b.double; val nlat = b.int; val nlon = b.int
            val inf = java.util.zip.Inflater(); inf.setInput(all, b.position(), all.size - b.position())
            val raw = ByteArray(nlat * nlon * 2); var off = 0
            while (off < raw.size) { val n = inf.inflate(raw, off, raw.size - off); if (n == 0 && (inf.finished() || inf.needsInput())) break; off += n }
            inf.end()
            val d = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()
            val out = ShortArray(nlat * nlon)
            // çift farkı geri aç: önce satırlar arası, sonra satır içi
            val col = IntArray(nlon)
            for (r in 0 until nlat) {
                var acc = 0
                for (c in 0 until nlon) { col[c] += d.get(r * nlon + c).toInt(); acc += col[c]; out[r * nlon + c] = acc.toShort() }
            }
            return GlobalGrid(lat0, lon0, dlat, dlon, nlat, nlon, out)
        }
    }
}

object Geoid {
    const val NAME = "TG-20"
    const val CITATION = "TG-20 Türkiye Jeoit Modeli 2020 (5'), Harita Genel Müdürlüğü; " +
        "Yıldız H. ve diğ. (2020), GFZ Data Services, DOI 10.5880/isg.2020.011, lisans CC BY 4.0. " +
        "Türkiye dışında EGM2008 (NGA, 5')."
    @Volatile var grid: GeoidGrid? = null
        private set
    @Volatile var global: GlobalGrid? = null
        private set
    private var openGlobal: (() -> InputStream)? = null
    @Volatile private var loadingGlobal = false
    /** Son kullanılan model adı (etiketler için): TG-20 ya da EGM2008. */
    @Volatile var label = NAME
        private set

    fun load(open: () -> InputStream) {
        if (grid != null) return
        grid = try { open().use { GeoidGrid.read(it) } } catch (_: Exception) { null }
    }
    /** EGM2008 dosyası; ilk gerektiğinde arka planda açılır. */
    fun loadGlobal(open: () -> InputStream) { if (openGlobal == null) openGlobal = open }
    fun loadGlobalNow(): GlobalGrid? {
        global?.let { return it }
        val o = openGlobal ?: return null
        synchronized(this) { if (global == null) global = try { o().use { GlobalGrid.read(it) } } catch (_: Throwable) { null } }
        return global
    }

    /** Jeoit ondülasyonu N (m): Türkiye'de TG-20, dışında EGM2008. EGM2008 henüz yüklenmediyse arka planda yüklenir, o an NaN. */
    fun undulation(lat: Double, lon: Double): Double {
        val t = grid?.undulation(lat, lon) ?: Double.NaN
        if (!t.isNaN()) { label = NAME; return t }
        val g = global
        if (g == null) {
            if (openGlobal != null && !loadingGlobal) { loadingGlobal = true; Thread { loadGlobalNow(); loadingGlobal = false }.start() }
            return Double.NaN
        }
        label = "EGM2008"
        return g.undulation(lat, lon)
    }
    /** Bu konumda kullanılacak modelin adı. */
    fun modelAt(lat: Double, lon: Double): String = if (!(grid?.undulation(lat, lon) ?: Double.NaN).isNaN()) NAME else "EGM2008"
}
