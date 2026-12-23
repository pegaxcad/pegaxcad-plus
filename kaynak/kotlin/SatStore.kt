package com.pega.sahacad

/**
 * Görülen uydular: harici alıcıda NMEA GSV (görülen, yükseklik, azimut, sinyal) + GSA (çözümde kullanılan),
 * telefonda GnssStatus. Android'den bağımsız (NMEA tarafı).
 */
object SatStore {
    /** [sys]: G GPS, R GLONASS, E Galileo, C BeiDou, J QZSS, S SBAS, I NavIC */
    class Sat(val sys: Char, val prn: Int, val elev: Int, val az: Int, val snr: Int, var used: Boolean) {
        val key get() = "$sys$prn"
        val label get() = sys.toString() + (if (sys == 'G' || sys == 'S') String.format("%02d", prn) else prn.toString())
    }

    val SYSTEMS = listOf('G' to "GPS", 'R' to "GLONASS", 'C' to "BeiDou", 'E' to "Galileo", 'J' to "QZSS", 'S' to "SBAS", 'I' to "NavIC")
    fun sysName(c: Char) = SYSTEMS.firstOrNull { it.first == c }?.second ?: c.toString()

    @Volatile var sats: List<Sat> = emptyList(); private set
    @Volatile var updated = 0L; private set
    /** "alıcı" ya da "telefon" */
    @Volatile var source = ""; private set
    /** GSA görüldü mü (kullanılan uydu bilgisi var) */
    @Volatile var usedKnown = false; private set
    @Volatile var pdop = Double.NaN; private set
    @Volatile var vdop = Double.NaN; private set

    // GSV: konuşmacı (+ sinyal) başına mesaj dizisi toplanır, son mesajla yayımlanır
    private val gsvTmp = HashMap<String, ArrayList<Sat>>()
    private val gsvDone = HashMap<String, Pair<Long, List<Sat>>>()
    private val gsvNum = HashMap<String, Int>()
    private val pendingUsed = HashSet<String>()
    private var usedSet: Set<String> = emptySet()
    private var lastGsa = 0L

    private fun sysOf(talker: String, prn: Int): Pair<Char, Int> = when (talker) {
        "GL" -> 'R' to if (prn > 64) prn - 64 else prn
        "GA" -> 'E' to if (prn > 300) prn - 300 else prn
        "GB", "BD" -> 'C' to if (prn > 400) prn - 400 else if (prn > 200) prn - 200 else prn
        "GQ" -> 'J' to if (prn > 192) prn - 192 else prn
        "GI" -> 'I' to prn
        else -> byPrn(prn)
    }

    /** NMEA 4.0 öncesi tek numara aralıkları. */
    private fun byPrn(prn: Int): Pair<Char, Int> = when (prn) {
        in 1..32 -> 'G' to prn
        in 33..64 -> 'S' to prn + 87          // SBAS: PRN = NMEA + 87
        in 65..96 -> 'R' to prn - 64
        in 120..158 -> 'S' to prn
        in 193..200 -> 'J' to prn - 192
        in 201..263 -> 'C' to prn - 200
        in 301..336 -> 'E' to prn - 300
        in 401..463 -> 'C' to prn - 400
        else -> 'G' to prn
    }

    @Synchronized fun gsv(f: List<String>) {
        if (f.size < 4) return
        val talker = f[0].take(2)
        val total = f[1].toIntOrNull() ?: return; val num = f[2].toIntOrNull() ?: return
        val hasSig = (f.size - 4) % 4 == 1
        val sig = if (hasSig) f.last() else ""
        val k = talker + sig
        // bazı alıcılar (Trimble / Stonex) mesaj numarasını sistemler boyunca sürdürür (GP 1-4, GL 5-6, GB 7):
        // dizi, numara gerilediğinde ya da epok bittiğinde kapanır
        val prev = gsvNum[k] ?: Int.MAX_VALUE
        if (num == 1 || num <= prev || gsvTmp[k] == null) { gsvTmp[k]?.let { if (it.isNotEmpty()) gsvDone[k] = System.currentTimeMillis() to it }; gsvTmp[k] = ArrayList() }
        gsvNum[k] = num
        val list = gsvTmp[k] ?: return
        var i = 4
        val end = if (hasSig) f.size - 1 else f.size
        while (i < end) {
            val prn = f[i].toIntOrNull()
            if (prn != null && prn > 0) {
                val (sy, p) = sysOf(talker, prn)
                list.add(Sat(sy, p, f.getOrNull(i + 1)?.toIntOrNull() ?: -1, f.getOrNull(i + 2)?.toIntOrNull() ?: -1, f.getOrNull(i + 3)?.toIntOrNull() ?: 0, false))
            }
            i += 4
        }
        if (num == total) { gsvDone[k] = System.currentTimeMillis() to list; gsvTmp.remove(k); gsvNum.remove(k); publish(Tr("alıcı")) }
    }

    @Synchronized fun gsa(f: List<String>) {
        if (f.size < 17) return
        val talker = f[0].take(2)
        val sysId = f.getOrNull(18)?.toIntOrNull()
        for (k in 3..14) {
            val prn = f.getOrNull(k)?.toIntOrNull() ?: continue
            val (sy, p) = when (sysId) { 1 -> 'G' to prn; 2 -> 'R' to (if (prn > 64) prn - 64 else prn); 3 -> 'E' to (if (prn > 300) prn - 300 else prn)
                4 -> 'C' to (if (prn > 200) prn - 200 else prn); 5 -> 'J' to (if (prn > 192) prn - 192 else prn); 6 -> 'I' to prn
                else -> if (talker == "GN") byPrn(prn) else sysOf(talker, prn) }
            pendingUsed.add("$sy$p")
        }
        pdop = f.getOrNull(15)?.toDoubleOrNull() ?: pdop; vdop = f.getOrNull(17)?.toDoubleOrNull() ?: vdop
        usedKnown = true; lastGsa = System.currentTimeMillis()
    }

    /** GGA ile epok biter: toplanan kullanılan uydular geçerli olur. */
    @Synchronized fun epoch() {
        var any = false
        for ((k, l) in gsvTmp) if (l.isNotEmpty()) { gsvDone[k] = System.currentTimeMillis() to ArrayList(l); any = true }
        gsvTmp.clear(); gsvNum.clear()
        if (pendingUsed.isNotEmpty()) { usedSet = HashSet(pendingUsed); pendingUsed.clear(); any = true }
        if (any) publish(Tr("alıcı"))
        if (usedKnown && System.currentTimeMillis() - lastGsa > 15000) usedKnown = false
    }

    private fun publish(src: String) {
        val now = System.currentTimeMillis()
        val m = LinkedHashMap<String, Sat>()
        for ((_, v) in gsvDone) { if (now - v.first > 12000) continue
            for (s in v.second) { val o = m[s.key]; if (o == null || s.snr > o.snr) m[s.key] = Sat(s.sys, s.prn, if (s.elev >= 0) s.elev else o?.elev ?: -1, if (s.az >= 0) s.az else o?.az ?: -1, maxOf(s.snr, o?.snr ?: 0), false) } }
        for (s in m.values) s.used = if (usedKnown) s.key in usedSet else s.snr > 0
        sats = m.values.sortedWith(compareBy({ SYSTEMS.indexOfFirst { p -> p.first == it.sys } }, { it.prn }))
        updated = now; source = src
    }

    /** Telefonun kendi GNSS'i (GnssStatus): [list] hazır uydular. */
    @Synchronized fun phone(list: List<Sat>) {
        if (source == Tr("alıcı") && System.currentTimeMillis() - updated < 5000) return
        sats = list.sortedWith(compareBy({ SYSTEMS.indexOfFirst { p -> p.first == it.sys } }, { it.prn })); usedKnown = true
        updated = System.currentTimeMillis(); source = Tr("telefon")
    }

    @Synchronized fun reset() { gsvTmp.clear(); gsvDone.clear(); gsvNum.clear(); pendingUsed.clear(); usedSet = emptySet(); sats = emptyList(); usedKnown = false; source = "" }
}
