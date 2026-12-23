package com.pega.sahacad

import java.io.File
import java.util.Locale

/**
 * Depolama bakımı. Açılan her çizimin çözümlenmiş ikili önbelleği (.pxc, yeniden açılışı hızlandırır) işin
 * "onbellek" klasöründe tutulur. Çizim değiştikçe (CAD'de düzenleme, yüzey ekleme) yeni anahtarla yeni dosya
 * yazılıyor, eskileri silinmiyordu: büyük çizimlerde yüzlerce MB birikiyordu.
 *  - Aynı çizimin yeni önbelleği yazılınca eskileri silinir.
 *  - Başlangıçta: 30 günden eski ve eski adlandırmalı önbellekler silinir; toplam üst sınır (LRU).
 * Android'den bağımsız.
 */
object StorageCare {
    const val MAX_CACHE = 400L shl 20          // bütün işlerde çizim önbelleği toplamı
    private const val MAX_AGE = 30L * 86_400_000L

    /** Önbelleğe değer mi: ~16 bayt/parça; 150 MB üstü yazılmaz. */
    fun worthCaching(segCount: Int) = segCount.toLong() * 17 < (150L shl 20)

    private fun hx(s: String) = Integer.toHexString(s.hashCode())

    /** Çizim önbelleği dosya adı: c_<çizim>_<sürüm>_<uzunluk>.pxc (aynı çizimin sürümleri aynı önekle). */
    fun cacheName(drawingId: String, key: String) = "c_" + hx(drawingId) + "_" + hx(key) + "_" + key.length + ".pxc"

    /** Yeni önbellek yazıldı: aynı çizimin eski sürümlerini siler. */
    fun afterWrite(f: File) {
        val p = f.name.split('_'); if (p.size != 4) return
        val prefix = p[0] + "_" + p[1] + "_"
        f.parentFile?.listFiles()?.forEach { o -> if (o != f && o.name.startsWith(prefix) && o.name.endsWith(".pxc")) o.delete() }
    }

    /** Önbellekten okundu: LRU için son kullanım zamanı. */
    fun touch(f: File) { runCatching { f.setLastModified(System.currentTimeMillis()) } }

    private fun cacheFiles(dirs: List<File>) = dirs.flatMap { d -> d.listFiles()?.filter { it.isFile && it.name.startsWith("c_") && it.name.endsWith(".pxc") }.orEmpty() }

    /** Eski / fazla önbellekleri siler. @return silinen bayt */
    fun trim(dirs: List<File>, max: Long = MAX_CACHE, now: Long = System.currentTimeMillis()): Long {
        var freed = 0L
        val files = cacheFiles(dirs).toMutableList()
        val it = files.iterator()
        while (it.hasNext()) {
            val f = it.next()
            // eski adlandırma (c_<anahtar>_<uzunluk>.pxc): hangi çizime ait olduğu bilinmez, yeniden kurulur
            if (f.name.split('_').size != 4 || now - f.lastModified() > MAX_AGE) { freed += f.length(); f.delete(); it.remove() }
        }
        var total = files.sumOf { it.length() }
        for (f in files.sortedBy { it.lastModified() }) {
            if (total <= max) break
            total -= f.length(); freed += f.length(); f.delete()
        }
        // yarım kalmış geçici dosyalar
        dirs.forEach { d -> d.parentFile?.let { File(it, "cizimler") }?.listFiles()?.forEach { f -> if (f.name.endsWith(".tmp") && now - f.lastModified() > 3_600_000L) { freed += f.length(); f.delete() } } }
        return freed
    }

    fun dirSize(f: File?): Long = if (f == null || !f.exists()) 0L else if (f.isFile) f.length() else f.listFiles()?.sumOf { dirSize(it) } ?: 0L

    class Usage(val drawings: Long, val drawingCache: Long, val photos: Long, val points: Long, val recovery: Long, val tiles: Long, val other: Long) {
        val total get() = drawings + drawingCache + photos + points + recovery + tiles + other
    }

    fun usage(filesDir: File, cacheDir: File): Usage {
        var dw = 0L; var dc = 0L; var ph = 0L; var pt = 0L
        for (j in File(filesDir, "isler").listFiles().orEmpty()) {
            dw += dirSize(File(j, "cizimler")); dc += dirSize(File(j, "onbellek")); ph += dirSize(File(j, "tespit")); pt += dirSize(File(j, "noktalar.json"))
        }
        dc += cacheFiles(listOf(cacheDir)).sumOf { it.length() }
        val rec = dirSize(File(filesDir, "kurtarma"))
        val tiles = dirSize(File(cacheDir, "tiles"))
        val all = dirSize(filesDir) + dirSize(cacheDir)
        return Usage(dw, dc, ph, pt, rec, tiles, (all - dw - dc - ph - pt - rec - tiles).coerceAtLeast(0))
    }

    fun mb(b: Long) = String.format(I18n.loc, if (b >= 1L shl 30) Tr("%.2f GB") else Tr("%.1f MB"), if (b >= 1L shl 30) b / 1073741824.0 else b / 1048576.0)
}
