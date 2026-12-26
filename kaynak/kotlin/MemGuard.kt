package com.pega.sahacad

/**
 * Büyük çizim açılırken bellek bekçisi. Uygulamanın Java yığını (largeHeap ile bile, telefona göre 256–512 MB) dolmadan
 * okuma durdurulur: yoksa arka plandaki okuma bütün belleği alır ve ana iş parçacığı (ekran) bellek bulamayıp uygulama
 * kapanır (ör. 181 MB'lık, 2,9 milyon nesneli DWG: okuma ~3 GB ister).
 */
object MemGuard {
    class TooLarge(val usedMb: Long, val maxMb: Long) : RuntimeException("memory")
    private val rt = Runtime.getRuntime()
    @Volatile private var lastGc = 0L
    /** Okuma bu oranı aşarsa (bir çöp toplamadan sonra da) durur; ekrana ve bırakmaya pay kalır. */
    var limit = 0.84

    fun used() = rt.totalMemory() - rt.freeMemory()
    fun maxMb() = rt.maxMemory() shr 20

    /** Sık çağrılabilir: eşiğin altındayken yalnız iki sayı okur. */
    fun check() {
        val max = rt.maxMemory()
        if (used() < max * (limit - 0.06)) return
        if (used() < max * limit) return
        // eşik aşıldı: önce çöp toplanır (ölü nesneler sayılmasın); toplama sonrası hâlâ doluysa dur
        val now = System.currentTimeMillis()
        if (now - lastGc < 250) return
        lastGc = now; System.gc()
        val u = used()
        if (u > max * limit) throw TooLarge(u shr 20, max shr 20)
    }
}
