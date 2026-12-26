package com.pega.sahacad

import android.graphics.Color
import kotlin.math.*

class DxfLayer(val name: String, val color: Int, var visible: Boolean) {
    var count = 0
    /** çizgi kalınlığı (1/100 mm; −3 varsayılan) */
    var lw = -3
}

/**
 * Yazı. [x],[y] bağlantı noktasıdır (dünya koordinatı), [height] AutoCAD'deki gibi büyük harf yüksekliği.
 * [hAlign]: 0 sol, 1 orta, 2 sağ, 3 iki noktaya hizalı (aligned), 5 sığdır (fit)
 * [vAlign]: 0 taban çizgisi, 1 alt, 2 orta, 3 üst
 * MTEXT'te [text] paragrafları '\n' ile ayrılır; [wrapWidth] > 0 ise o genişliğe sözcük sözcük sarılır.
 */
class DxfText(val x: Double, val y: Double, val height: Double, val rotDeg: Double,
              val text: String, val color: Int, val layer: Int,
              val hAlign: Int = 0, val vAlign: Int = 0,
              val widthFactor: Double = 1.0, val obliqueDeg: Double = 0.0,
              val mtext: Boolean = false, val wrapWidth: Double = 0.0, val lineSpacing: Double = 1.0,
              /** aligned/fit: iki nokta arası genişlik (dünya birimi) */
              val fitWidth: Double = 0.0,
              /** MTEXT paragraf biçimi (paragraf başına): ilk satır girintisi, sol girinti, hiza (-1 = bağlantıya göre). */
              val paraFirst: DoubleArray? = null, val paraLeft: DoubleArray? = null, val paraAlign: IntArray? = null,
              /** MTEXT paragraf yükseklik çarpanları (\\H…x) ve serif yazı tipi (ör. Times New Roman). */
              val paraHeight: DoubleArray? = null, val serif: Boolean = false,
              /** MTEXT paragraf rengi (ARGB; 0 = yazının kendi rengi). */
              val paraColor: IntArray? = null) {
    /** Yerleşim önbelleği (ilk çizimde hesaplanır). */
    @JvmField var layout: TextLayout.L? = null
    /** Çizim sırasında hesaplanıp saklanan satırlar. */
    @Volatile var lines: Array<String>? = null
    /** Kaynak nesne: ENTITIES bölümündeki kayıt sırası (CAD düzenleme eşlemesi; −1 = yok). */
    @JvmField var ent = -1
}

/**
 * Çizimdeki (model alanı) blok yerleşimi: tek nesne olarak seçilir. [clipped]: XCLIP ile kırpılmış.
 * Kutu ([x0]..[y1]) bloğun çizilen (kırpılmış) parçalarının sınırıdır.
 */
class DxfBlockRef(val name: String, val layer: Int, val x: Double, val y: Double, val rotDeg: Double,
                  val sx: Double, val sy: Double, val clipped: Boolean) {
    var x0 = Double.POSITIVE_INFINITY; var y0 = Double.POSITIVE_INFINITY
    var x1 = Double.NEGATIVE_INFINITY; var y1 = Double.NEGATIVE_INFINITY
    var segs = 0
    internal fun grow(x: Double, y: Double) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y }
}

/** Dolgu (tarama/alan): aynı katman + renk; [tris] yerel koordinatta üçgen köşeleri (x,y,x,y,x,y…). */
class DxfFill(val layer: Int, val color: Int, val solid: Boolean, val tris: Segs,
              /** üçgen başına kaynak nesne (ENTITIES kayıt sırası) */
              val ent: GroupRuns = GroupRuns(intArrayOf(0), intArrayOf(-1), tris.size / 6)) {
    /** "Alan taramaları" kapalıyken de çizilir (SOLID dolu dörtgen: Excel tablosu hücreleri, dolu oklar) */
    var keep = false
}

/**
 * Parça → blok yerleşimi eşlemesi, ardışık aynı değerler tek kayıt (bellek: parça başına 4 bayt yerine birkaç bayt).
 * [start] artan; i. koşu [start][i]..[start][i+1]−1 parçalarını kapsar, değeri [value][i] (−1 = blok değil).
 */
class GroupRuns(val start: IntArray, val value: IntArray, val size: Int) {
    operator fun get(j: Int): Int {
        var lo = 0; var hi = start.size - 1
        if (hi < 0) return -1
        while (lo < hi) { val m = (lo + hi + 1) ushr 1; if (start[m] <= j) lo = m else hi = m - 1 }
        return value[lo]
    }
    /** Değeri [v] olan parça aralıkları: f(ilk, son hariç). */
    inline fun rangesOf(v: Int, f: (Int, Int) -> Unit) {
        for (i in start.indices) if (value[i] == v) f(start[i], if (i + 1 < start.size) start[i + 1] else size)
    }
    fun map(m: (Int) -> Int) = GroupRuns(start, IntArray(value.size) { m(value[it]) }, size)

    companion object {
        fun of(a: IntArray, n: Int = a.size): GroupRuns {
            val st = IntList(16); val vl = IntList(16)
            for (j in 0 until n) if (vl.size == 0 || vl.data[vl.size - 1] != a[j]) { st.add(j); vl.add(a[j]) }
            return GroupRuns(st.data.copyOf(st.size), vl.data.copyOf(vl.size), n)
        }
    }
}

/** Aynı katman + renkteki çizgiler: yerel koordinatta x1,y1,x2,y2… ([segs]) ve köşe bayrakları ([flags]). */
class DxfBucket(
    val layer: Int, val color: Int, val segs: Segs, val flags: ByteArray, val first: Int,
    /** Parçanın ait olduğu blok yerleşimi ([DxfDrawing.blockRefs] indisi; −1 = blok değil). */
    val grp: GroupRuns,
    /** Mekânsal parçalar: kova içindeki parça başlangıcı, sayısı ve yerel sınır kutusu (x0,y0,x1,y1). */
    val chunkStart: IntArray, val chunkCount: IntArray, val chunkBox: FloatArray,
    /**
     * Parçanın kaynak nesnesi: ENTITIES bölümündeki kayıt sırası (blok yerleşiminde yerleşimin kaydı; −1 = yok).
     * CAD düzenleme aynı sırayla okur: düzenlenen nesnenin parçaları bu eşlemeyle gizlenir (tek çizim verisi).
     */
    val ent: GroupRuns = GroupRuns(intArrayOf(0), intArrayOf(-1), flags.size),
    /** çizgi kalınlığı (1/100 mm, 0 = ince) */
    val lw: Int = 0
) {
    val segCount get() = flags.size

    /**
     * Görüş kutusuyla (yerel koordinat) kesişen parçaları, bitişik olanları birleştirerek bildirir:
     * f(ilk parça, parça sayısı). Parçalar satır satır sıralı olduğundan uzaktan bakışta tek çağrı olur.
     */
    inline fun visibleRuns(x0: Float, y0: Float, x1: Float, y1: Float, f: (Int, Int) -> Unit) {
        var runStart = -1; var runEnd = -1
        for (c in chunkStart.indices) {
            val b = 4 * c
            if (chunkBox[b] > x1 || chunkBox[b + 2] < x0 || chunkBox[b + 1] > y1 || chunkBox[b + 3] < y0) continue
            val s = chunkStart[c]; val e = s + chunkCount[c]
            if (s == runEnd) runEnd = e
            else { if (runStart >= 0) f(runStart, runEnd - runStart); runStart = s; runEnd = e }
        }
        if (runStart >= 0) f(runStart, runEnd - runStart)
    }
}

/**
 * Okunmuş çizim. Bellek için çizgi parçaları katman+renk kovalarında float olarak, çizimin başlangıç noktasına
 * ([originX], [originY]) göre yerel koordinatta tutulur; çizim ve yakalama aynı dizileri kullanır.
 * Genel parça numarası k: kovaların [DxfBucket.first] değerleriyle bulunur.
 * flags bit0 = başlangıç gerçek köşe, bit1 = bitiş gerçek köşe (yay parçası değil).
 */
class DxfDrawing(
    val originX: Double, val originY: Double,
    val minX: Double, val minY: Double, val maxX: Double, val maxY: Double,
    val layers: List<DxfLayer>,
    val buckets: List<DxfBucket>,
    val texts: List<DxfText>,
    val points: DoubleArray, val pointLayers: IntArray,
    val centers: DoubleArray, val centerLayers: IntArray,
    val entityCount: Int,
    val fills: List<DxfFill> = emptyList(),
    /** Nokta etiketleri ([points] ile aynı sıra): ad, kod (NCZ), kot (yoksa NaN). Ekranda sabit boyutta çizilir. */
    val pointNames: Array<String?> = emptyArray(),
    val pointCodes: Array<String?> = emptyArray(),
    val pointZ: FloatArray = FloatArray(0),
    /** Üçgen arazi modeli (3DFACE / NCZ üçgenleri); yoksa null. */
    val tin: TinModel? = null,
    /** Model alanındaki blok yerleşimleri (seçimde tek nesne). */
    val blockRefs: List<DxfBlockRef> = emptyList()
) {
    /** Kaynak nesne eşlemesi var mı (CAD düzenleme bu çizimi taban olarak kullanabilir). */
    var hasEnt = false

    /**
     * Kaynak nesne → kova aralıkları (kova, ilk parça, sayı üçlüleri) ve dolgu aralıkları (dolgu, ilk üçgen, sayı).
     * İlk istekte bir kez kurulur.
     */
    val entRanges: Map<Int, IntArray> by lazy {
        val m = HashMap<Int, IntList>()
        for ((bi, b) in buckets.withIndex()) { val g = b.ent; for (i in g.start.indices) { val v = g.value[i]; if (v < 0) continue
            val e = if (i + 1 < g.start.size) g.start[i + 1] else g.size
            m.getOrPut(v) { IntList(6) }.let { it.add(bi); it.add(g.start[i]); it.add(e - g.start[i]) } } }
        m.mapValues { it.value.data.copyOf(it.value.size) }
    }
    /** Yazısı olan kaynak kayıtlar. */
    val textEnts: Set<Int> by lazy { texts.mapTo(HashSet()) { it.ent } }
    val entFillRanges: Map<Int, IntArray> by lazy {
        val m = HashMap<Int, IntList>()
        for ((fi, f) in fills.withIndex()) { val g = f.ent; for (i in g.start.indices) { val v = g.value[i]; if (v < 0) continue
            val e = if (i + 1 < g.start.size) g.start[i + 1] else g.size
            m.getOrPut(v) { IntList(6) }.let { it.add(fi); it.add(g.start[i]); it.add(e - g.start[i]) } } }
        m.mapValues { it.value.data.copyOf(it.value.size) }
    }

    /** Kullanıcının patlattığı bloklar: parçaları ayrı ayrı yakalanır. */
    val exploded: MutableSet<Int> = java.util.Collections.synchronizedSet(HashSet())

    /** k. parçanın bloğu (patlatılmışsa ya da blok değilse −1). */
    fun blockOfSeg(k: Int): Int { val b = bucketOf(k); val g = b.grp[k - b.first]; return if (g < 0 || g in exploded) -1 else g }

    val isEmpty: Boolean get() = minX > maxX
    val segCount: Int = buckets.sumOf { it.segCount }
    val index: SegIndex by lazy { SegIndex(buckets) }

    /**
     * Görünüm kutusu: çizimin asıl bölümü. Çok uzakta tek tük duran nesneler (ör. 0,0'da unutulmuş bir nokta)
     * "tümünü göster"i anlamsız küçültmesin diye, koordinatların %0,5–%99,5 dilimine göre bulunan kutunun
     * dışında kalanlar hesaba katılmaz; bu kutu tüm kutunun dörtte birinden büyükse tüm kutu kullanılır.
     */
    val viewBox: DoubleArray by lazy {
        val full = doubleArrayOf(minX, minY, maxX, maxY)
        if (isEmpty) return@lazy full
        val xs = DoubleList(); val ys = DoubleList()
        val step = maxOf(1, segCount / 150_000)
        for (b in buckets) { var j = 0; while (j < b.segCount) { xs.add(b.segs[4 * j] + originX); ys.add(b.segs[4 * j + 1] + originY); j += step } }
        var k = 0; while (k < points.size) { xs.add(points[k]); ys.add(points[k + 1]); k += 2 * maxOf(1, points.size / 40_000) }
        for (t in texts) { xs.add(t.x); ys.add(t.y) }
        val n = xs.size
        if (n < 20) return@lazy full
        val sx = xs.data.copyOf(n); val sy = ys.data.copyOf(n); sx.sort(); sy.sort()
        val lo = (n * 0.005).toInt(); val hi = n - 1 - lo
        val w = sx[hi] - sx[lo]; val h = sy[hi] - sy[lo]
        val ex0 = sx[lo] - w * 0.25 - 1; val ex1 = sx[hi] + w * 0.25 + 1; val ey0 = sy[lo] - h * 0.25 - 1; val ey1 = sy[hi] + h * 0.25 + 1
        var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (i in 0 until n) { val x = xs[i]; val y = ys[i]; if (x < ex0 || x > ex1 || y < ey0 || y > ey1) continue
            if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y }
        if (x0 > x1) return@lazy full
        val fa = maxOf(maxX - minX, 1e-9) * maxOf(maxY - minY, 1e-9); val va = maxOf(x1 - x0, 1e-9) * maxOf(y1 - y0, 1e-9)
        if (va > fa * 0.25) full else doubleArrayOf(x0, y0, x1, y1)
    }

    fun bucketOf(k: Int): DxfBucket {
        var lo = 0; var hi = buckets.size - 1
        while (lo < hi) { val m = (lo + hi + 1) ushr 1; if (buckets[m].first <= k) lo = m else hi = m - 1 }
        return buckets[lo]
    }

    /** k. parçanın dünya koordinatları (x1,y1,x2,y2) ve bayrağı. */
    fun seg(k: Int, out: DoubleArray): Int {
        val b = bucketOf(k); val j = k - b.first
        out[0] = b.segs[4 * j] + originX; out[1] = b.segs[4 * j + 1] + originY
        out[2] = b.segs[4 * j + 2] + originX; out[3] = b.segs[4 * j + 3] + originY
        return b.flags[j].toInt()
    }

    fun layerOfSeg(k: Int): Int = bucketOf(k).layer

    /** Tüm parçalar (dünya koordinatı) – testler ve dışa aktarma için. */
    fun forEachSeg(f: (Double, Double, Double, Double) -> Unit) {
        for (b in buckets) for (j in 0 until b.segCount)
            f(b.segs[4 * j] + originX, b.segs[4 * j + 1] + originY, b.segs[4 * j + 2] + originX, b.segs[4 * j + 3] + originY)
    }
}

/**
 * Parça sorgusu: kovaların mekânsal parçaları (hücre kutuları) üzerinden; ayrı bir ızgara dizisi tutulmaz
 * (eski CSR ızgarası 10 milyon parçalı çizimde ~90 MB tutuyordu). Her parça tek hücrededir: tekrar olmaz.
 */
class SegIndex(private val buckets: List<DxfBucket>) {
    /** kova kutuları (x0,y0,x1,y1) */
    private val bbox = FloatArray(4 * buckets.size).also { bb ->
        for ((i, b) in buckets.withIndex()) {
            var x0 = Float.MAX_VALUE; var y0 = Float.MAX_VALUE; var x1 = -Float.MAX_VALUE; var y1 = -Float.MAX_VALUE
            val cb = b.chunkBox; var k = 0
            while (k < cb.size) { x0 = min(x0, cb[k]); y0 = min(y0, cb[k + 1]); x1 = max(x1, cb[k + 2]); y1 = max(y1, cb[k + 3]); k += 4 }
            bb[4 * i] = x0; bb[4 * i + 1] = y0; bb[4 * i + 2] = x1; bb[4 * i + 3] = y1
        }
    }

    /** Kutuyla (yerel koordinat) kesişen parça indeksleri (tekrarsız). */
    fun query(qx0: Double, qy0: Double, qx1: Double, qy1: Double, out: MutableList<Int>) {
        val x0 = qx0.toFloat(); val y0 = qy0.toFloat(); val x1 = qx1.toFloat(); val y1 = qy1.toFloat()
        for ((i, b) in buckets.withIndex()) {
            if (bbox[4 * i] > x1 || bbox[4 * i + 2] < x0 || bbox[4 * i + 1] > y1 || bbox[4 * i + 3] < y0) continue
            val cb = b.chunkBox; val s = b.segs
            for (c in b.chunkStart.indices) {
                if (cb[4 * c] > x1 || cb[4 * c + 2] < x0 || cb[4 * c + 1] > y1 || cb[4 * c + 3] < y0) continue
                val j0 = b.chunkStart[c]; val j1 = j0 + b.chunkCount[c]
                for (j in j0 until j1) {
                    val ax = s[4 * j]; val ay = s[4 * j + 1]; val bx = s[4 * j + 2]; val by = s[4 * j + 3]
                    if ((ax > x1 && bx > x1) || (ax < x0 && bx < x0) || (ay > y1 && by > y1) || (ay < y0 && by < y0)) continue
                    out.add(b.first + j)
                }
            }
        }
    }
}

/** DXF kayıt çıkışı: metin ya da doğrudan ayrıştırıcıya giden kayıtlar. g(0, tür) yeni kayıt başlatır. */
abstract class DxfOut {
    abstract fun g(code: Int, v: String)
    /** Ondalık sayı: metin çıktısında biçimlenir; kayıt toplayıcı sayı olarak saklar. */
    open fun gd(code: Int, v: Double) = g(code, DwgReader.fmt(v))
    class Text : DxfOut() {
        private val sb = StringBuilder(1 shl 16)
        override fun g(code: Int, v: String) { sb.append(code).append('\n').append(v).append('\n') }
        override fun toString() = sb.toString()
    }
}

object DxfParser {
    /** Görünüm › Çizgi tipleri: kapalıysa bütün çizgiler düz okunur (önbellek anahtarına da girer). */
    @Volatile var lineTypes = true

    /**
     * Kayıtları doğrudan alarak çözümler (DWG okuyucu metin üretmez; ~%40 daha hızlı). [prefix]: önce
     * çözümlenecek DXF metni (işin yüzeyleri).
     */
    /** Dosyadan DXF kayıtları (düzenleme için): DWG, NCZ, KML ya da DXF. */
    /** Son [records] okumasında atlanan (kullanılmayan) blok tanımı sayısı. */
    @Volatile var lastSkippedBlocks = 0
    /** Son [records] çağrısının kayıt deposu (büyük dosya); CAD tembel blokları için. */
    @Volatile internal var lastArena: RecArena? = null
    /** CAD kayıtları bu boyuttan büyük dosyada depoya (test için değiştirilebilir). */
    @Volatile var recArenaMin = 16 shl 20

    /** Büyük R13–R2000 DWG için: dosya belleğe eşlenerek (yığına kopyalanmadan) kayıtlar; uygun değilse null. */
    internal fun recordsMapped(f: java.io.File, skipUnused: Boolean = false): List<Rec>? {
        if (!useArena || f.length() <= recArenaMin) return null
        val rd = runCatching { DwgReader.mapped(f) }.getOrNull() ?: return null
        val arena = RecArena(); val rb = RecBuilder(); rb.sink = { arena.add(it) }
        lastSkippedBlocks = 0; lastArena = arena
        rd.apply { hatchOutlines = false; attribs = true; skipUnusedBlocks = skipUnused; lazy = true }.also { it.write(rb); lastSkippedBlocks = it.skippedBlocks }
        rb.flush()
        return arena.view(0) { arena.size }
    }

    internal fun records(bytes: ByteArray, centralMeridian: Double = 33.0, skipUnused: Boolean = false): List<Rec> {
        val rb = RecBuilder()
        lastSkippedBlocks = 0
        // büyük dosya (CAD düzenleme): kayıtlar sıkıştırılmış depoda (yığın dışı), liste okundukça açar
        val arena = if (useArena && bytes.size > recArenaMin) RecArena() else null
        if (arena != null) rb.sink = { arena.add(it) }
        lastArena = arena
        when {
            NczReader.isNcz(bytes) -> Parser.tokenizeInto(NczReader(bytes).toDxf(), rb)
            KmlReader.isKml(bytes) -> Parser.tokenizeInto(KmlReader(bytes, centralMeridian).toDxf(), rb)
            bytes.size > 6 && String(bytes, 0, 4, Charsets.ISO_8859_1).startsWith("AC10") && DwgReader.supports(bytes) -> DwgReader(bytes).apply { hatchOutlines = false; attribs = true; skipUnusedBlocks = skipUnused; lazy = true }.also { it.write(rb); lastSkippedBlocks = it.skippedBlocks }
            else -> Parser.tokenizeInto(decode(bytes), rb)
        }
        rb.flush()
        return arena?.let { a -> a.view(0) { a.size } } ?: rb.records
    }

    /** Akışlı ayrıştırma (v2.00): kayıtlar biriktirilmez, model alanı geldikçe çizilir. Kapatmak için false. */
    @Volatile var streaming = true
    /** Blok tanımları sıkıştırılmış depoda (3b). Kapatmak için false. */
    @Volatile var useArena = true
    /** Çok büyük çizimde çizgi parçaları yığın dışında (3a). Kapatmak için false. */
    @Volatile var offHeapSegs = true
    /** Depo sayfaları için geçici klasör (uygulamada cacheDir); null ise sayfalar yığında. */
    @Volatile var tempDir: java.io.File? = null

    fun parseFrom(prefix: String, progress: ((Float) -> Unit)? = null, writer: (DxfOut) -> Unit): DxfDrawing {
        val rb = RecBuilder()
        if (!streaming) {
            if (prefix.isNotEmpty()) Parser.tokenizeInto(prefix, rb)
            writer(rb)
            rb.flush()
            return Parser(rb.records, progress).run()
        }
        val p = Parser(ArrayList(), null, stream = true)
        rb.sink = { p.feed(it) }
        if (prefix.isNotEmpty()) Parser.tokenizeInto(prefix, rb)
        writer(rb)
        rb.flush()
        return p.finishStream()
    }

    /** progress: 0..1 ilerleme; iptal için bir istisna fırlatabilir. */
    fun parse(bytes: ByteArray, progress: ((Float) -> Unit)? = null, prefix: String = ""): DxfDrawing {
        val head = String(bytes, 0, min(bytes.size, 22), Charsets.ISO_8859_1)
        if (head.startsWith("AutoCAD Binary DXF")) {
            throw IllegalArgumentException(Tr("Binary DXF desteklenmiyor, ASCII DXF olarak kaydedin"))
        }
        return parseText(prefix + decode(bytes), progress)
    }

    /** Bellekteki DXF metnini (ör. DWG okuyucunun çıktısı) çözümler. */
    fun parseText(text: String, progress: ((Float) -> Unit)? = null): DxfDrawing {
        if (!streaming) return Parser(text, progress).run()
        val p = Parser(ArrayList(), null, stream = true)
        val rb = RecBuilder(); rb.sink = { p.feed(it) }
        Parser.tokenizeInto(text, rb, progress)
        rb.flush()
        return p.finishStream()
    }

    /** R2007+ DXF UTF-8'dir; eski Türkçe dosyalar genelde ANSI_1254. */
    private fun decode(bytes: ByteArray): String {
        val utf = String(bytes, Charsets.UTF_8)
        val t = if (!utf.contains('\uFFFD')) utf else String(bytes, charset("windows-1254"))
        // PegaXCAD (ve AutoCAD) ASCII dışı harfleri \U+XXXX olarak yazabilir: kod sayfasından bağımsız
        return if (t.contains("\\U+")) uniEsc.replace(t) { m -> m.groupValues[1].toInt(16).toChar().toString() } else t
    }
    private val uniEsc = Regex("\\\\U\\+([0-9A-Fa-f]{4})")
}

/** Hızlı tam sayı (boşluklar atlanır); değilse null. */
private const val DASH_LIMIT = 6_000_000L
/** yalnız masaüstü karşılaştırma testleri için (Android'de hep false) */
private val NO_LT = System.getProperty("pxnolt") != null

internal fun fastInt(s: String): Int? {
    var i = 0; var e = s.length
    while (i < e && s[i] <= ' ') i++
    while (e > i && s[e - 1] <= ' ') e--
    if (i == e) return null
    var neg = false
    if (s[i] == '-') { neg = true; i++ } else if (s[i] == '+') i++
    if (i == e || e - i > 9) return null
    var v = 0
    while (i < e) { val c = s[i]; if (c < '0' || c > '9') return null; v = v * 10 + (c - '0'); i++ }
    return if (neg) -v else v
}

/**
 * Hızlı ondalık sayı: "[-]123.456[e±7]" biçimi elle çözülür (Kotlin toDoubleOrNull düzenli ifade kullanır ve
 * DXF okumada en çok zamanı o alıyordu); olağan dışı biçimde Java'nın çözücüsüne düşer. Geçersizse NaN.
 */
internal fun fastD(s: String): Double {
    var i = 0; var e = s.length
    while (i < e && s[i] <= ' ') i++
    while (e > i && s[e - 1] <= ' ') e--
    if (i == e) return Double.NaN
    val st = i
    var neg = false
    if (s[i] == '-') { neg = true; i++ } else if (s[i] == '+') i++
    var m = 0L; var digits = 0; var scale = 0; var seenDot = false; var any = false
    while (i < e) {
        val c = s[i]
        if (c in '0'..'9') { any = true; if (digits < 18) { m = m * 10 + (c - '0'); digits++; if (seenDot) scale++ } else if (!seenDot) scale--; i++ }
        else if (c == '.' && !seenDot) { seenDot = true; i++ }
        else break
    }
    if (!any) return Double.NaN
    if (i < e) {
        if (s[i] != 'e' && s[i] != 'E') return slowD(s.substring(st, e))
        return slowD(s.substring(st, e))
    }
    if (digits == 0) return if (neg) -0.0 else 0.0
    val v = if (scale in 0..22 && m < (1L shl 53)) m.toDouble() / POW10[scale] else if (scale < 0 && -scale <= 22 && m < (1L shl 53)) m.toDouble() * POW10[-scale] else return slowD(s.substring(st, e))
    return if (neg) -v else v
}
private val POW10 = DoubleArray(23) { Math.pow(10.0, it.toDouble()) }
private fun slowD(s: String): Double = try { java.lang.Double.parseDouble(s) } catch (_: NumberFormatException) { Double.NaN }
internal fun fastDOrNull(s: String): Double? = fastD(s).let { if (it.isNaN()) null else it }

/**
 * DXF kaydı: grup kodları ve değerleri. DWG okuyucudan gelen ondalık sayılar metne çevrilmeden [nv]'de tutulur
 * (metin + yeniden ayrıştırma yok: büyük çizimde onlarca MB ve saniyeler kazanç); [vals] gerektiğinde metin verir.
 */
internal class Rec(val type: String, val codes: IntArray, sv: Array<String?>, internal val nv: DoubleArray?) {
    @Suppress("UNCHECKED_CAST")
    constructor(type: String, codes: IntArray, vals: Array<String>) : this(type, codes, vals as Array<String?>, null)
    val vals = Vals(sv, nv)
    fun idx(code: Int): Int {
        for (k in codes.indices) if (codes[k] == code) return k
        return -1
    }
    fun has(code: Int) = idx(code) >= 0
    fun s(code: Int): String? { val k = idx(code); return if (k >= 0) vals[k] else null }
    /** k. değer sayı olarak (metinse ayrıştırılır; olmazsa null). */
    fun numOrNull(k: Int): Double? = if (nv != null && vals.isNum(k)) nv[k] else fastDOrNull(vals.raw(k)!!)
    fun d(code: Int, def: Double = 0.0): Double {
        val k = idx(code); return if (k >= 0) numOrNull(k) ?: def else def
    }
    fun int(code: Int, def: Int = 0): Int {
        val k = idx(code)
        if (k < 0) return def
        if (nv != null && vals.isNum(k)) return nv[k].toInt()
        val v = vals.raw(k)!!
        return fastInt(v) ?: (fastDOrNull(v)?.toInt() ?: def)
    }
}

internal class Vals(private val s: Array<String?>, private val n: DoubleArray?) {
    val size get() = s.size
    fun isNum(k: Int) = s[k] == null
    fun raw(k: Int): String? = s[k]
    operator fun get(k: Int): String = s[k] ?: DwgReader.fmt(n!![k])
}

/** 2B afin dönüşüm: x' = a*x + c*y + e ; y' = b*x + d*y + f */
private class Tf(val a: Double, val b: Double, val c: Double, val d: Double, val e: Double, val f: Double) {
    fun x(px: Double, py: Double) = a * px + c * py + e
    fun y(px: Double, py: Double) = b * px + d * py + f
    /** Önce [o], sonra bu dönüşüm uygulanır. */
    fun then(o: Tf) = Tf(
        a * o.a + c * o.b, b * o.a + d * o.b,
        a * o.c + c * o.d, b * o.c + d * o.d,
        a * o.e + c * o.f + e, b * o.e + d * o.f + f
    )
    val scale: Double get() = sqrt(abs(a * d - b * c))
    val rotDeg: Double get() = Math.toDegrees(atan2(b, a))

    companion object {
        val I = Tf(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
        fun translate(x: Double, y: Double) = Tf(1.0, 0.0, 0.0, 1.0, x, y)
        fun scale(sx: Double, sy: Double) = Tf(sx, 0.0, 0.0, sy, 0.0, 0.0)

        /**
         * Nesne koordinat sistemi (OCS) → dünya, AutoCAD'in keyfi eksen algoritmasıyla; z = nesnenin kotu.
         * Normal (0,0,−1) için x aynalanır; hafif eğik normallerde (kopyalanmış bloklar) doğru konum.
         */
        fun ocs(nx0: Double, ny0: Double, nz0: Double, z: Double): Tf {
            val l = sqrt(nx0 * nx0 + ny0 * ny0 + nz0 * nz0).takeIf { it > 1e-12 } ?: return I
            val nx = nx0 / l; val ny = ny0 / l; val nz = nz0 / l
            // Ax = (|nx|,|ny| < 1/64 ise Wy, değilse Wz) × N
            var ax: Double; var ay: Double; var az: Double
            if (abs(nx) < 1.0 / 64 && abs(ny) < 1.0 / 64) { ax = nz; ay = 0.0; az = -nx }      // (0,1,0) × N
            else { ax = -ny; ay = nx; az = 0.0 }                                               // (0,0,1) × N
            val la = sqrt(ax * ax + ay * ay + az * az); ax /= la; ay /= la; az /= la
            // Ay = N × Ax
            val bx = ny * az - nz * ay; val by = nz * ax - nx * az
            return Tf(ax, ay, bx, by, nx * z, ny * z)
        }
        fun rotate(deg: Double): Tf {
            val r = Math.toRadians(deg); val cs = cos(r); val sn = sin(r)
            return Tf(cs, sn, -sn, cs, 0.0, 0.0)
        }
    }
}

private class DoubleArrayList { var data = DoubleArray(16); var size = 0
    fun add(v: Double) { if (size == data.size) data = data.copyOf(size * 2); data[size++] = v }
    fun clear() { size = 0 }
    fun sort() { java.util.Arrays.sort(data, 0, size) }
    operator fun get(i: Int) = data[i] }

private class DoubleList(cap: Int = 64) {
    var data = DoubleArray(cap); var size = 0
    fun add(v: Double) {
        if (size == data.size) data = data.copyOf(size * 2)
        data[size++] = v
    }
    fun add(x: Double, y: Double) { add(x); add(y) }
    operator fun get(i: Int) = data[i]
}

private class Block(val bx: Double, val by: Double, private val arena: RecArena?) {
    private val list = if (arena == null) ArrayList<Rec>() else null
    private val first = arena?.size ?: 0
    private var cnt = 0
    /** Blok içeriği: depo varsa ondan okunan görünüm (3b), yoksa liste. */
    val ents: List<Rec> = list ?: arena!!.view(first) { cnt }
    fun add(r: Rec) {
        if (list != null) { list.add(r); return }
        check(arena!!.size == first + cnt) { "blok kayıtları ardışık değil" }
        arena.add(r); cnt++
    }
}

private class FloatList(cap: Int = 64) {
    var data = FloatArray(cap); var size = 0
    fun add(a: Float, b: Float, c: Float, d: Float) {
        if (size + 4 > data.size) data = data.copyOf(maxOf(data.size * 2, size + 4))
        data[size] = a; data[size + 1] = b; data[size + 2] = c; data[size + 3] = d; size += 4
    }
}

private class ByteList(cap: Int = 64) {
    var data = ByteArray(cap); var size = 0
    fun add(v: Byte) { if (size == data.size) data = data.copyOf(data.size * 2); data[size++] = v }
}

internal class IntList(cap: Int = 64) {
    var data = IntArray(cap); var size = 0
    fun add(v: Int) { if (size == data.size) data = data.copyOf(data.size * 2); data[size++] = v }
}

/**
 * Sayfalı float listesi: büyüyünce kopyalanmaz (dizi ikiye katlamanın geçici 2–3 kat bellek tepesini önler).
 * Sayfa boyu 4'ün katı: bir parçanın 4 değeri hep aynı sayfadadır.
 */
private val EMPTY_F = FloatArray(0)

/** Ayrıştırma sırasında parça sayfaları: biriken bayt [OffHeap.threshold]'u aşınca yeni sayfalar yığın dışından. */
private class PageAlloc {
    var bytes = 0L; private set
    /** Çizim büyük: sayfalar ve son kovalar yığın dışına. */
    var offHeap = false; private set
    private var pool: OffHeap.Pool? = null
    fun page(n: Int): java.nio.FloatBuffer? {
        bytes += 4L * n
        if (!offHeap && DxfParser.offHeapSegs && bytes > OffHeap.threshold()) { offHeap = true; pool = OffHeap.Pool() }
        return pool?.floats(n)
    }
}

private class PagedFloats(private val alloc: PageAlloc? = null) {
    private val pages = ArrayList<FloatArray?>(); private val bufs = ArrayList<java.nio.FloatBuffer?>(); var size = 0
    /** İki değer (dolgu üçgen köşesi). Sayfa boyu 2'nin katı: köşe bölünmez. */
    fun add2(a: Float, b: Float) {
        val o = size and MASK
        if (o == 0) newPage()
        else if (pages.size == 1 && o + 2 > pages[0]!!.size) pages[0] = pages[0]!!.copyOf(minOf(PAGE, pages[0]!!.size * 4))
        val last = pages.size - 1
        val p = pages[last]
        if (p != null) { p[o] = a; p[o + 1] = b } else { val f = bufs[last]!!; f.put(o, a); f.put(o + 1, b) }
        size += 2
    }
    private fun newPage() {
        if (pages.isEmpty()) { pages.add(FloatArray(256)); bufs.add(null); return }
        MemGuard.check()
        val fb = alloc?.page(PAGE)
        if (fb != null) { pages.add(null); bufs.add(fb) } else { pages.add(FloatArray(PAGE)); bufs.add(null) }
    }
    fun add(a: Float, b: Float, c: Float, d: Float) {
        val o = size and MASK
        if (o == 0) {
            if (pages.isEmpty()) { pages.add(FloatArray(256)); bufs.add(null) }
            else {
                MemGuard.check()
                val fb = alloc?.page(PAGE)
                if (fb != null) { pages.add(null); bufs.add(fb) } else { pages.add(FloatArray(PAGE)); bufs.add(null) }
            }
        }
        else if (pages.size == 1 && o + 4 > pages[0]!!.size) pages[0] = pages[0]!!.copyOf(minOf(PAGE, pages[0]!!.size * 4))
        val last = pages.size - 1
        val p = pages[last]
        if (p != null) { p[o] = a; p[o + 1] = b; p[o + 2] = c; p[o + 3] = d }
        else { val f = bufs[last]!!; f.put(o, a); f.put(o + 1, b); f.put(o + 2, c); f.put(o + 3, d) }
        size += 4
    }
    operator fun get(i: Int): Float { val k = i ushr SH; val p = pages[k]; return if (p != null) p[i and MASK] else bufs[k]!!.get(i and MASK) }
    /** [i] değerinin bulunduğu (bitmiş) sayfayı bırakır. */
    fun release(i: Int) { val k = i ushr SH; pages[k] = EMPTY_F; bufs[k] = null }
    fun clear() { pages.clear(); bufs.clear() }
    companion object { const val SH = 16; const val PAGE = 1 shl SH; const val MASK = PAGE - 1 }
}

private class PagedBytes {
    val pages = ArrayList<ByteArray>(); var size = 0
    fun add(v: Byte) {
        val o = size and MASK
        if (o == 0) pages.add(ByteArray(if (pages.isEmpty()) 64 else PAGE))
        else if (pages.size == 1 && o >= pages[0].size) pages[0] = pages[0].copyOf(minOf(PAGE, pages[0].size * 4))
        pages[pages.size - 1][o] = v; size++
    }
    operator fun get(i: Int) = pages[i ushr SH][i and MASK]
    companion object { const val SH = 14; const val PAGE = 1 shl SH; const val MASK = PAGE - 1 }
}

/** Kovayı son biçimine getirir: ızgara hücresine göre sıralı kesin boyutlu diziler + hücre kutuları. */
private class Finisher(val lx0: Double, val ly0: Double, val lw: Double, val lh: Double, val out: ArrayList<DxfBucket>, val offHeap: Boolean = false) {
    var first = 0

    fun cellOf(xy: PagedFloats, j: Int, g: Int): Int {
        if (g == 1) return 0
        val q = 4 * j
        val mx = (xy[q] + xy[q + 2]) * 0.5 - lx0; val my = (xy[q + 1] + xy[q + 3]) * 0.5 - ly0
        val cx = (mx / lw * g).toInt().coerceIn(0, g - 1); val cy = (my / lh * g).toInt().coerceIn(0, g - 1)
        return cy * g + cx
    }

    fun finish(b: Bucket) {
        val n = b.flags.size
        if (n == 0) return
        // hücre başına ~250 parça (en çok 64×64): görüş ayıklama ve yakalama sorgusu bu hücrelerle yapılır
        val g = sqrt(n / 250.0).toInt().coerceIn(1, 64)
        val src = b.xy
        // ızgara kovanın kendi kutusuna göre (bölünmüş kovada hücreler yine dolu ve küçük olur)
        val bx0 = b.mx0; val by0 = b.my0; val bx1 = b.mx1; val by1 = b.my1
        val gw = max((bx1 - bx0).toDouble(), 1e-6); val gh = max((by1 - by0).toDouble(), 1e-6)
        val cell = ShortArray(n)     // g ≤ 64 → hücre < 4096
        val counts = IntArray(g * g + 1)
        for (j in 0 until n) {
            var c = 0
            if (g > 1) {
                val q = 4 * j
                val mx = (src[q] + src[q + 2]) * 0.5 - bx0; val my = (src[q + 1] + src[q + 3]) * 0.5 - by0
                c = (my / gh * g).toInt().coerceIn(0, g - 1) * g + (mx / gw * g).toInt().coerceIn(0, g - 1)
            }
            cell[j] = c.toShort(); counts[c + 1]++
        }
        for (k in 1 until counts.size) counts[k] += counts[k - 1]
        val gs = b.gStart; val gv = b.gVal
        // tek koşulu (tümü aynı yerleşim / blok dışı) kovada sıralı grup dizisi gerekmez
        val single = gs.size <= 1
        val segs = Segs.alloc(4 * n, offHeap); val fl = ByteArray(n); val grT = if (single) IntArray(0) else IntArray(n)
        val es = b.eStart; val ev = b.eVal; val eSingle = es.size <= 1
        val enT = if (eSingle) IntArray(0) else IntArray(n)
        var erun = 0
        val pos = counts.copyOf()
        var run = 0
        val cbx = FloatArray(4 * g * g).also { for (k in 0 until g * g) { it[4 * k] = Float.MAX_VALUE; it[4 * k + 1] = Float.MAX_VALUE; it[4 * k + 2] = -Float.MAX_VALUE; it[4 * k + 3] = -Float.MAX_VALUE } }
        for (j in 0 until n) {
            while (run + 1 < gs.size && gs.data[run + 1] <= j) run++
            while (erun + 1 < es.size && es.data[erun + 1] <= j) erun++
            val c = cell[j].toInt()
            val t = pos[c]++
            val o = 4 * j
            val ax = src[o]; val ay = src[o + 1]; val bx = src[o + 2]; val by = src[o + 3]
            segs[4 * t] = ax; segs[4 * t + 1] = ay; segs[4 * t + 2] = bx; segs[4 * t + 3] = by
            val q = 4 * c
            if (ax < cbx[q]) cbx[q] = ax; if (bx < cbx[q]) cbx[q] = bx; if (ax > cbx[q + 2]) cbx[q + 2] = ax; if (bx > cbx[q + 2]) cbx[q + 2] = bx
            if (ay < cbx[q + 1]) cbx[q + 1] = ay; if (by < cbx[q + 1]) cbx[q + 1] = by; if (ay > cbx[q + 3]) cbx[q + 3] = ay; if (by > cbx[q + 3]) cbx[q + 3] = by
            fl[t] = b.flags[j]; if (!single) grT[t] = gv.data[run]; if (!eSingle) enT[t] = ev.data[erun]
            if (((4 * j + 4) and PagedFloats.MASK) == 0) src.release(4 * j)   // bitmiş kaynak sayfayı bırak
        }
        src.clear(); b.flags.pages.clear()
        val gr = if (single) GroupRuns(intArrayOf(0), intArrayOf(if (gs.size == 1) gv.data[0] else -1), n) else GroupRuns.of(grT)
        val en = if (eSingle) GroupRuns(intArrayOf(0), intArrayOf(if (es.size == 1) ev.data[0] else -1), n) else GroupRuns.of(enT)
        val cs = IntList(16); val cc = IntList(16); val box = ArrayList<Float>()
        for (c in 0 until g * g) {
            val s0 = counts[c]; val s1 = counts[c + 1]
            if (s1 <= s0) continue
            cs.add(s0); cc.add(s1 - s0); box.add(cbx[4 * c]); box.add(cbx[4 * c + 1]); box.add(cbx[4 * c + 2]); box.add(cbx[4 * c + 3])
        }
        out.add(DxfBucket(b.layer, b.color, segs, fl, first, gr, cs.data.copyOf(cs.size), cc.data.copyOf(cc.size), box.toFloatArray(), en, b.lw))
        first += n
    }
}

private class Bucket(val layer: Int, val color: Int, val lw: Int = 0, alloc: PageAlloc? = null) {
    val xy = PagedFloats(alloc); val flags = PagedBytes()
    /** blok yerleşimi koşuları: başlangıç parça, değer */
    val gStart = IntList(4); val gVal = IntList(4)
    private var lastG = Int.MIN_VALUE
    val eStart = IntList(4); val eVal = IntList(4)
    private var lastE = Int.MIN_VALUE
    /** orta noktaların kutusu (hücre ızgarası için) */
    var mx0 = Float.MAX_VALUE; var my0 = Float.MAX_VALUE; var mx1 = -Float.MAX_VALUE; var my1 = -Float.MAX_VALUE
    fun add(x1: Float, y1: Float, x2: Float, y2: Float, f: Byte, g: Int, e: Int) {
        if (g != lastG) { gStart.add(flags.size); gVal.add(g); lastG = g }
        if (e != lastE) { eStart.add(flags.size); eVal.add(e); lastE = e }
        xy.add(x1, y1, x2, y2); flags.add(f)
        val mx = (x1 + x2) * 0.5f; val my = (y1 + y2) * 0.5f
        if (mx < mx0) mx0 = mx; if (mx > mx1) mx1 = mx; if (my < my0) my0 = my; if (my > my1) my1 = my
    }
}

/** Kayıt toplayıcı (metin olmadan). */
internal class RecBuilder : DxfOut() {
    val records = ArrayList<Rec>(1 shl 16)
    /** Akışlı okuma: kayıt listeye değil doğrudan buraya (bellekte birikmez). */
    var sink: ((Rec) -> Unit)? = null
    private var type: String? = null
    private val codes = IntList(16); private val vals = ArrayList<String?>(16)
    private var nums = DoubleArray(16); private var anyNum = false
    override fun g(code: Int, v: String) {
        if (code == 0) { flush(); type = v.trim() } else if (type != null) { codes.add(code); vals.add(v) }
    }
    override fun gd(code: Int, v: Double) {
        if (type == null) return
        val k = codes.size
        if (k >= nums.size) nums = nums.copyOf(maxOf(16, nums.size * 2))
        nums[k] = if (v.isNaN() || v.isInfinite()) 0.0 else v
        codes.add(code); vals.add(null); anyNum = true
    }
    fun flush() {
        if (records.size and 4095 == 4095) MemGuard.check()
        type?.let { val r = Rec(it, codes.data.copyOf(codes.size), vals.toTypedArray(), if (anyNum) nums.copyOf(codes.size) else null)
            val sk = sink; if (sk != null) sk(r) else records.add(r) }
        codes.size = 0; vals.clear(); type = null; anyNum = false
    }
}

internal class Parser(private val records: ArrayList<Rec>, private val progress: ((Float) -> Unit)? = null, private val stream: Boolean = false) {
    constructor(text: String, progress: ((Float) -> Unit)? = null) : this(RecBuilder().also { tokenizeInto(text, it); it.flush() }.records, progress)

    companion object {
        /** Satır satır ayrıştırma (lineSequence'tan ~5 kat hızlı): kod satırı tam sayı, değer satırı olduğu gibi. */
        fun tokenizeInto(text: String, out: DxfOut, progress: ((Float) -> Unit)? = null) {
            val n = text.length
            var i = 0
            var lines = 0
            fun line(): String? {
                if (i >= n) return null
                var e = text.indexOf('\n', i); if (e < 0) e = n
                var end = e; if (end > i && text[end - 1] == '\r') end--
                val r = text.substring(i, end); i = e + 1; return r
            }
            while (true) {
                val cl = line() ?: break
                val code = fastInt(cl) ?: continue
                val v = line() ?: break
                out.g(code, v)
                if (progress != null && (++lines and 0xFFFF) == 0) progress(i.toFloat() / n)
            }
        }
    }
    private val layers = ArrayList<DxfLayer>()
    private val layerIdx = HashMap<String, Int>()
    // ---- çizgi tipleri (LTYPE): kesikli / noktalı / yazılı (GRO, TML…) desenler çizgi parçalarına açılır
    private class LtEl(val len: Double, val flags: Int, val scale: Double, val rot: Double, val dx: Double, val dy: Double, val text: String?)
    private class LtDef(val total: Double, val els: Array<LtEl>)
    private val ltDefs = HashMap<String, LtDef>()
    private val layerLt = HashMap<Int, LtDef>()
    private var ltScaleGlobal = 1.0
    private var plineGenGlobal = false
    /** Blok yerleşiminden gelen çizgi tipi (ByBlock / 0 katmanı) */
    private var inhLt: LtDef? = null
    /** addPath'e giden geçerli desen (yalnız çizgi türü nesnelerde ayarlanır) ve ölçeği */
    private var curLt: LtDef? = null; private var curLts = 1.0; private var curPlineGen = false
    private var dashSegs = 0L
    /** Çizgi tipi yazıları: sonda çizim boyutuna göre süzülür (milimetrik, hiç okunamayacak olanlar atılır). */
    private val ltTexts = ArrayList<DxfText>()
    private val blocks = HashMap<String, Block>()
    /** Blok kayıt deposu (akışlı okumada; [DxfParser.useArena]). */
    private val arena: RecArena? = if (stream && DxfParser.useArena) RecArena() else null
    private val entities = ArrayList<Rec>()

    private val buckets = LinkedHashMap<Long, Bucket>()
    private val pageAlloc = PageAlloc()
    /** Dondurulmuş katmanlar: bu katmandaki blok yerleşimi içeriğiyle birlikte gizlenir (AutoCAD gibi). */
    private val frozenLayers = HashSet<String>()
    private val fillB = LinkedHashMap<String, Triple<Int, Int, Boolean>>()
    /** "Alan taramaları" kapalıyken de çizilecek dolgu grupları (SOLID: Excel tablosu hücreleri, dolu oklar) */
    private val fillKeep = HashSet<String>()
    /** dolgu üçgenlerinin kaynak nesne koşuları (anahtar başına: başlangıç üçgeni, değer) */
    private val fillEnt = HashMap<String, Pair<IntList, IntList>>()
    private val fillData = HashMap<String, PagedFloats>()
    private var ox = Double.NaN
    private var oy = Double.NaN
    private val texts = ArrayList<DxfText>()
    private val pts = DoubleList(); private val ptLayers = ArrayList<Int>()
    private val ptNames = ArrayList<String?>(); private val ptCodes = ArrayList<String?>(); private val ptZ = ArrayList<Float>()
    private val tinB = TinModel.Builder()
    // blok yerleşimleri ve XCLIP
    private val refs = ArrayList<DxfBlockRef>()
    private var curGroup = -1
    /** Üst düzey kaynak kayıt sırası (ENTITIES); blok içinde de yerleşiminki. */
    private var curEnt = -1
    private val dicts = HashMap<String, Rec>()
    private val spFilters = HashMap<String, Rec>()
    /** Etkin kırpma sınırları (dünya koordinatı, x,y,x,y…); iç içe XCLIP'te hepsinin içi. */
    private val clips = ArrayList<DoubleArray>()
    private var tinFull = false
    private val centers = DoubleList(); private val centerLayers = ArrayList<Int>()
    private var minX = Double.POSITIVE_INFINITY; private var minY = Double.POSITIVE_INFINITY
    private var maxX = Double.NEGATIVE_INFINITY; private var maxY = Double.NEGATIVE_INFINITY
    private var entCount = 0

    private var section = ""
    private var cur: Block? = null
    private val layerLtName = HashMap<Int, String>()
    init { organize(); records.clear(); if (!stream) layer("0") }

    private fun dbg(m: String) { if (System.getProperty("pxdbg") != null) { System.gc(); val r = Runtime.getRuntime(); System.err.println("$m: ${(r.totalMemory() - r.freeMemory()) shr 20} MB") } }

    private fun layer(nameUpper: String, color: Int = Color.WHITE, visible: Boolean = true, display: String = nameUpper): Int =
        layerIdx.getOrPut(nameUpper) { layers.add(DxfLayer(display, color, visible)); layers.size - 1 }

    private fun applyLt() { for ((li, nm) in layerLtName) ltDefs[nm]?.let { layerLt[li] = it } }

    private fun organize() {
        for (r in records) if (!organizeOne(r)) break
        applyLt()
    }

    /** Tek kayıt: bölüm, tablolar, bloklar, nesneler; ENTITIES kaydı listeye. false: dosya sonu. */
    private fun organizeOne(r: Rec): Boolean {
            when (r.type) {
                "SECTION" -> {
                    section = r.s(2)?.trim()?.uppercase() ?: ""
                    if (section == "HEADER") for (j in r.codes.indices) if (r.codes[j] == 9) {
                        val nm = r.vals[j].trim().uppercase(); if (j + 1 >= r.codes.size) continue; val v = r.vals[j + 1].trim()
                        when (nm) {
                            "\$LTSCALE" -> fastDOrNull(v)?.let { if (it > 1e-9 && it < 1e7) ltScaleGlobal = it }
                            "\$PLINEGEN" -> plineGenGlobal = v == "1"
                        }
                    }
                    return true
                }
                "ENDSEC" -> { section = ""; return true }
                "EOF" -> return false
            }
            when (section) {
                "TABLES" -> if (r.type == "LTYPE") {
                    val nm = r.s(2)?.trim()?.uppercase()
                    if (nm != null && nm != "CONTINUOUS" && nm != "BYLAYER" && nm != "BYBLOCK") {
                        val els = ArrayList<LtEl>()
                        var len = Double.NaN; var fl = 0; var sc = 1.0; var ro = 0.0; var dx = 0.0; var dy = 0.0; var tx: String? = null
                        fun push() { if (!len.isNaN()) els.add(LtEl(len, fl, sc, ro, dx, dy, tx)); len = Double.NaN; fl = 0; sc = 1.0; ro = 0.0; dx = 0.0; dy = 0.0; tx = null }
                        for (j in r.codes.indices) when (r.codes[j]) {
                            49 -> { push(); len = r.numOrNull(j) ?: 0.0 }
                            74 -> fl = fastInt(r.vals[j].trim()) ?: 0
                            46 -> sc = r.numOrNull(j) ?: 1.0
                            50 -> ro = r.numOrNull(j) ?: 0.0
                            44 -> dx = r.numOrNull(j) ?: 0.0
                            45 -> dy = r.numOrNull(j) ?: 0.0
                            9 -> tx = r.vals[j]
                        }
                        push()
                        val total = els.sumOf { abs(it.len) }
                        if (els.size >= 2 && total > 1e-12 && els.any { it.len < 0 }) ltDefs[nm] = LtDef(total, els.toTypedArray())
                    }
                } else if (r.type == "LAYER") {
                    val raw = r.s(2)?.trim() ?: return true
                    val c = r.int(62, 7)
                    val frozen = (r.int(70) and 1) != 0
                    val visible = c >= 0 && !frozen
                    if (frozen) frozenLayers.add(raw.uppercase())
                    val li = layer(raw.uppercase(), trueColor(r) ?: aci(abs(c)), visible, raw)
                    lwOf(r)?.let { layers[li].lw = it }
                    r.s(6)?.trim()?.uppercase()?.let { layerLtName[li] = it }
                }
                "BLOCKS" -> when (r.type) {
                    "BLOCK" -> {
                        val b = Block(r.d(10), r.d(20), arena)
                        (r.s(2) ?: r.s(3))?.trim()?.uppercase()?.let { blocks[it] = b }
                        cur = b
                    }
                    "ENDBLK" -> cur = null
                    else -> cur?.add(r)
                }
                "ENTITIES" -> entities.add(r)
                "OBJECTS" -> when (r.type) {
                    "DICTIONARY", "ACDBDICTIONARYWDFLT" -> r.s(5)?.trim()?.uppercase()?.let { dicts[it] = r }
                    "SPATIAL_FILTER" -> r.s(5)?.trim()?.uppercase()?.let { spFilters[it] = r }
                }
            }
        return true
    }

    fun run(): DxfDrawing {
        dbg(Tr("emit öncesi"))
        emit(entities, Tf.I, null, -1, 0)
        return finish()
    }

    // ---------------------------------------------------------------- akışlı ayrıştırma (büyük çizim motoru)
    // Model alanı nesneleri geldikçe çizilir; yalnız blok tanımları (yerleşimler için) bellekte kalır.
    // Bölüm sırası standart değilse (bloklardan önce ENTITIES) eski yola (listede biriktirme) düşer.
    private var blocksSeen = false
    private var streamFallback = false
    private var entIdx = 0
    private val pend = ArrayList<Rec>(); private var pendIdx = 0
    /** Kırpılmış yerleşim (süzgeci OBJECTS'te, sonda) görülünce kalan nesneler sırayla bekletilir: çıktı eski yolla aynı. */
    private val held = ArrayList<Rec>(); private var holdStart = -1
    private val clipMemo = HashMap<String, Boolean>()
    private fun needsObjects(r: Rec, depth: Int = 0): Boolean {
        if (r.type != "INSERT" || depth > 12) return false
        if (r.has(360)) return true
        val nm = r.s(2)?.trim()?.uppercase() ?: return false
        clipMemo[nm]?.let { return it }
        clipMemo[nm] = false
        val v = blocks[nm]?.ents?.any { needsObjects(it, depth + 1) } ?: false
        clipMemo[nm] = v; return v
    }
    private fun flushPend() { if (pend.isEmpty()) return; emit(ArrayList(pend), Tf.I, null, -1, 0, 0, pendIdx); pend.clear() }

    fun feed(r: Rec) {
        if (section == "ENTITIES" && r.type != "SECTION" && r.type != "ENDSEC" && r.type != "EOF") {
            if (streamFallback) { entities.add(r); return }
            val idx = entIdx++
            if (holdStart >= 0) { held.add(r); return }
            if (pend.isNotEmpty()) { if (r.type == "VERTEX" || r.type == "SEQEND") { pend.add(r); return } else flushPend() }
            when {
                r.type == "POLYLINE" -> { pendIdx = idx; pend.add(r) }
                // kırpılmış yerleşim (kendisi ya da içindeki): süzgeç sözlükleri OBJECTS bölümünde (sonda) gelir
                needsObjects(r) -> { holdStart = idx; held.add(r) }
                else -> { sOne[0] = r; emit(sOneList, Tf.I, null, -1, 0, 0, idx) }
            }
            return
        }
        if (r.type == "SECTION" || r.type == "EOF") {
            flushPend(); applyLt()
            val nx = r.s(2)?.trim()?.uppercase() ?: ""
            // "0" katmanı tablo katmanlarından sonra (eski yolla aynı sıra)
            if (nx == "BLOCKS" || nx == "ENTITIES" || nx == "OBJECTS" || r.type == "EOF") layer("0")
            if (nx == "BLOCKS") blocksSeen = true
            if (nx == "ENTITIES" && !blocksSeen) streamFallback = true
        }
        organizeOne(r)
    }
    private val sOne = arrayOfNulls<Rec>(1)
    @Suppress("UNCHECKED_CAST") private val sOneList: List<Rec> = object : AbstractList<Rec>() { override val size = 1; override fun get(index: Int) = sOne[0]!! }

    fun finishStream(): DxfDrawing {
        flushPend(); applyLt(); layer("0")
        if (held.isNotEmpty()) { emit(held, Tf.I, null, -1, 0, 0, holdStart); held.clear() }
        if (entities.isNotEmpty()) emit(entities, Tf.I, null, -1, 0)
        return finish()
    }

    private fun finish(): DxfDrawing {
        entities.clear(); blocks.clear(); arena?.close()
        if (ltTexts.isNotEmpty() && minX <= maxX) {
            // ölçüt: çizimdeki olağan yazıların ortanca yüksekliğinin %2'si (yoksa çizim köşegeninin milyonda ikisi)
            val minH = if (texts.size >= 5) { val hs = DoubleArray(texts.size) { texts[it].height }; hs.sort(); hs[hs.size / 2] * 0.02 }
                else hypot(maxX - minX, maxY - minY) * 2e-6
            for (t in ltTexts) if (t.height >= minH) texts.add(t)
            ltTexts.clear()
        }
        dbg(Tr("emit sonrası"))
        val empty = minX > maxX
        val oX = if (ox.isNaN()) 0.0 else ox
        val oY = if (oy.isNaN()) 0.0 else oy
        val bl = ArrayList<DxfBucket>(buckets.size)
        val lx0 = if (empty) 0.0 else minX - oX; val ly0 = if (empty) 0.0 else minY - oY
        val lw = if (empty) 1.0 else max(maxX - minX, 1e-6); val lh = if (empty) 1.0 else max(maxY - minY, 1e-6)
        val fin = Finisher(lx0, ly0, lw, lh, bl, pageAlloc.offHeap)
        for (b in buckets.values) {
            val n = b.flags.size
            // büyük kovaları 32x32 ızgara hücrelerine göre sırala (satır satır), küçükleri tek parça
            val g = if (n > 20000) 32 else 1     // bölme ızgarası (çizim kutusu); son hücre ızgarası kovanın kendi kutusuna göre
            val partMax = max(1_000_000, n / 12)
            if (n <= partMax) { fin.finish(b); continue }
            // Çok büyük kova: önce ardışık hücre aralıklarına (parçalara) dağıtılır, kaynak sayfalar bu sırada bırakılır;
            // sonra her parça ayrı kova olarak sıralanır. Tepe bellek: kaynak + tam ikinci kopya yerine ≈ bir parça.
            val counts = IntArray(g * g)
            for (j in 0 until n) counts[fin.cellOf(b.xy, j, g)]++
            val partOf = IntArray(g * g); var np = 0; var acc = 0
            for (c in 0 until g * g) { if (acc > 0 && acc + counts[c] > partMax) { np++; acc = 0 }; partOf[c] = np; acc += counts[c] }
            // parça başına kova listesi: tek hücre bile çok doluysa (yoğun tarama) sınırda yeni kova açılır
            val parts = Array(np + 1) { arrayListOf(Bucket(b.layer, b.color, b.lw, pageAlloc)) }
            val gs = b.gStart; val gv = b.gVal; var run = 0
            val es = b.eStart; val ev = b.eVal; var erun = 0
            for (j in 0 until n) {
                while (run + 1 < gs.size && gs.data[run + 1] <= j) run++
                while (erun + 1 < es.size && es.data[erun + 1] <= j) erun++
                val o = 4 * j; val xy = b.xy
                val pl = parts[partOf[fin.cellOf(b.xy, j, g)]]
                var q = pl[pl.size - 1]
                if (q.flags.size >= partMax) { q = Bucket(b.layer, b.color, b.lw, pageAlloc); pl.add(q) }
                q.add(xy[o], xy[o + 1], xy[o + 2], xy[o + 3], b.flags[j], if (gs.size > 0) gv.data[run] else -1, if (es.size > 0) ev.data[erun] else -1)
                if (((4 * j + 4) and PagedFloats.MASK) == 0) b.xy.release(4 * j)   // bitmiş kaynak sayfayı bırak
            }
            b.xy.clear(); b.flags.pages.clear()
            var nb = 0
            for (pl in parts) { for (k in pl.indices) { fin.finish(pl[k]); pl[k] = Bucket(b.layer, b.color, b.lw, pageAlloc); nb++ } }
            dbg(Tr("kova {0} · {1} parça", n, nb))
        }
        buckets.clear()
        return DxfDrawing(oX, oY, minX, minY, maxX, maxY, layers, bl, texts,
            pts.data.copyOf(pts.size), ptLayers.toIntArray(),
            centers.data.copyOf(centers.size), centerLayers.toIntArray(),
            entCount,
            fillB.map { (k, v) ->
                // FloatList 4'lü ekler: üçgen başına 8 değer (son 2 dolgu); sıkıştır → üçgen başına 6
                // üçgen başına 6 değer; büyük çizimde yığın dışında
                val fl = fillData[k]!!; val nt = fl.size / 6; val out = Segs.alloc(nt * 6, pageAlloc.offHeap)
                for (q in 0 until nt * 6) { out[q] = fl[q]; if (((q + 1) and PagedFloats.MASK) == 0) fl.release(q) }
                fl.clear()
                val er = fillEnt[k]
                DxfFill(v.first, v.second, v.third, out, if (er == null || er.first.size == 0) GroupRuns(intArrayOf(0), intArrayOf(-1), nt)
                    else GroupRuns(er.first.data.copyOf(er.first.size), er.second.data.copyOf(er.second.size), nt)).also { it.keep = k in fillKeep }
            },
            ptNames.toTypedArray(), ptCodes.toTypedArray(), ptZ.toFloatArray(),
            tinB.build(), refs.toList()).also { it.hasEnt = true }
    }

    // ---------------------------------------------------------------- varlıklar

    /** [lw]: çözülmüş çizgi kalınlığı (1/100 mm, 0 = ince) */
    private class Style(val color: Int, val layer: Int, val lw: Int = 0, val lt: LtDef? = null, val lts: Double = 1.0)

    private fun emit(list: List<Rec>, tf: Tf, inhColor: Int?, inhLayer: Int, depth: Int, inhLw: Int = 0, entBase: Int = 0) {
        var k = 0
        var nextReport = 0
        while (k < list.size) {
            if (depth == 0 && k >= nextReport && progress != null) { progress.invoke(k.toFloat() / list.size); nextReport = k + 256 }
            val r = list[k]; k++
            curLt = null
            if (depth == 0) curEnt = entBase + k - 1
            if (r.type == "POLYLINE") {
                val verts = ArrayList<Rec>()
                while (k < list.size && list[k].type == "VERTEX") { verts.add(list[k]); k++ }
                if (k < list.size && list[k].type == "SEQEND") k++
                if (r.int(67) == 1) continue
                val st = style(r, inhColor, inhLayer, inhLw) ?: continue
                curLt = st.lt; curLts = st.lts; curPlineGen = plineGenGlobal || r.int(70) and 128 != 0
                oldPolyline(r, verts, tf, st)
                curLt = null
                continue
            }
            if (r.int(67) == 1) continue          // kağıt alanı
            val st = style(r, inhColor, inhLayer, inhLw) ?: continue
            // normal (210/220/230): (0,0,−1) → ayna; eğikse tam OCS dönüşümü (çizgi, nokta, 3B yüzey dünya koordinatlıdır)
            val nX = r.d(210); val nY = r.d(220); val nZ = r.d(230, 1.0)
            val tilted = (abs(nX) > 1e-9 || abs(nY) > 1e-9) && r.type != "LINE" && r.type != "POINT" && r.type != "3DFACE"
            val flip = !tilted && nZ < 0
            val tfO = if (tilted) tf.then(Tf.ocs(nX, nY, nZ, if (r.type == "LWPOLYLINE") r.d(38) else r.d(30))) else tf
            when (r.type) { "LINE", "LWPOLYLINE", "CIRCLE", "ARC", "ELLIPSE", "SPLINE" -> {
                curLt = st.lt; curLts = st.lts; curPlineGen = r.type == "LWPOLYLINE" && (plineGenGlobal || r.int(70) and 128 != 0) }
                else -> curLt = null }
            when (r.type) {
                "LINE" -> { addPath(doubleArrayOf(r.d(10), r.d(20), r.d(11), r.d(21)), false, false, tf, st, null); count(st) }
                "LWPOLYLINE" -> lwPolyline(r, flip, tfO, st)
                "HATCH" -> hatch(r, flip, tfO, st)
                "CIRCLE" -> {
                    addPath(arcPoints(r.d(10), r.d(20), r.d(40), 0.0, 360.0), true, flip, tfO, st, BooleanArray(0))
                    center(r.d(10), r.d(20), flip, tfO, st); count(st)
                }
                "ARC" -> {
                    var e = r.d(51); val s = r.d(50)
                    if (e <= s) e += 360.0
                    val p = arcPoints(r.d(10), r.d(20), r.d(40), s, e)
                    val real = BooleanArray(p.size / 2).also { it[0] = true; it[it.size - 1] = true }
                    addPath(p, false, flip, tfO, st, real)
                    center(r.d(10), r.d(20), flip, tfO, st); count(st)
                }
                "3DFACE" -> {
                    val q = doubleArrayOf(r.d(10), r.d(20), r.d(11), r.d(21), r.d(12), r.d(22), r.d(13), r.d(23))
                    addPath(q, true, false, tfO, st, null); count(st)
                    // arazi modeli: 1-2-3 (+ dört köşeliyse 1-3-4); kot 30..33
                    if (!tinFull) try {
                        val z = doubleArrayOf(r.d(30), r.d(31), r.d(32), r.d(33))
                        val wx = DoubleArray(4) { tfO.x(q[2 * it], q[2 * it + 1]) }; val wy = DoubleArray(4) { tfO.y(q[2 * it], q[2 * it + 1]) }
                        if (clips.isNotEmpty() && !insideClips((wx[0] + wx[1] + wx[2]) / 3, (wy[0] + wy[1] + wy[2]) / 3)) continue
                        tinB.add(wx[0], wy[0], z[0], wx[1], wy[1], z[1], wx[2], wy[2], z[2], st.layer)
                        if (abs(q[6] - q[4]) > 1e-9 || abs(q[7] - q[5]) > 1e-9)
                            tinB.add(wx[0], wy[0], z[0], wx[2], wy[2], z[2], wx[3], wy[3], z[3], st.layer)
                    } catch (_: IllegalStateException) { tinFull = true }
                }
                "SOLID", "TRACE" -> {   // köşe sırası 1-2-4-3
                    val q = doubleArrayOf(r.d(10), r.d(20), r.d(11), r.d(21), r.d(13), r.d(23), r.d(12), r.d(22))
                    addFill(q, flip, tfO, st, true, keep = true)   // AutoCAD'deki gibi dolu; tarama değil, içerik
                    addPath(q, true, flip, tfO, st, null); count(st)
                }
                "LEADER" -> {
                    val v = DoubleList()
                    for (j in r.codes.indices) {
                        val x = r.numOrNull(j) ?: continue
                        when (r.codes[j]) { 10, 20 -> v.add(x) }
                    }
                    if (v.size >= 4) { addPath(v.data.copyOf(v.size - v.size % 2), false, false, tfO, st, null); count(st) }
                }
                "ELLIPSE" -> ellipse(r, tfO, st)
                "SPLINE" -> spline(r, tfO, st)
                "POINT" -> {
                    val x = r.d(10); val y = r.d(20)
                    val wx = tf.x(x, y); val wy = tf.y(x, y)
                    if (clips.isNotEmpty() && !insideClips(wx, wy)) continue
                    pts.add(wx, wy); ptLayers.add(st.layer); grow(wx, wy); count(st)
                    // ad / kod: NCZ okuyucusunun eklediği alanlar (1, 3); kot: 30
                    ptNames.add(r.s(1)?.trim()?.takeIf { it.isNotEmpty() }); ptCodes.add(r.s(3)?.trim()?.takeIf { it.isNotEmpty() })
                    val z = r.idx(30).let { if (it >= 0) r.d(30) else Double.NaN }
                    ptZ.add(if (z.isFinite() && z != 0.0) z.toFloat() else Float.NaN)
                }
                "TEXT", "ATTRIB" -> text(r, tfO, st, false)
                "MTEXT" -> text(r, tfO, st, true)
                "INSERT" -> if (r.s(8)?.trim()?.uppercase() !in frozenLayers) insert(r, flip, tfO, st, depth)
                "OLE2FRAME" -> {
                    // gömülü OLE nesnesi (çoğunlukla Excel tablosu): içerik çizilemez; çerçeve ve etiket
                    val x1 = r.d(10); val y1 = r.d(20); val x2 = r.d(11); val y2 = r.d(21)
                    if (abs(x2 - x1) > 1e-6 && abs(y2 - y1) > 1e-6) {
                        addPath(doubleArrayOf(x1, y1, x2, y1, x2, y2, x1, y2), true, false, tf, st, null)
                        addPath(doubleArrayOf(x1, y1, x2, y2), false, false, tf, st, null)
                        val h = minOf(abs(x2 - x1), abs(y2 - y1)) * 0.07
                        val cx = (x1 + x2) / 2; val cy = (y1 + y2) / 2
                        text(Rec("TEXT", intArrayOf(8, 10, 20, 11, 21, 40, 72, 73, 1),
                            arrayOf(r.s(8) ?: "0", "$cx", "$cy", "$cx", "$cy", "$h", "1", "2", Tr("Gömülü tablo (OLE / Excel)"))), tf, st, false)
                        count(st)
                    }
                }
                "DIMENSION" -> {
                    val b = r.s(2)?.trim()?.uppercase()?.let { blocks[it] }
                    if (b != null && depth < 10) emit(b.ents, tf, st.color, st.layer, depth + 1, st.lw)
                }
            }
        }
    }

    private fun count(st: Style) { entCount++; layers[st.layer].count++ }

    private fun center(x: Double, y: Double, flip: Boolean, tf: Tf, st: Style) {
        val px = if (flip) -x else x
        if (clips.isNotEmpty() && !insideClips(tf.x(px, y), tf.y(px, y))) return
        centers.add(tf.x(px, y), tf.y(px, y)); centerLayers.add(st.layer)
    }

    private fun lwPolyline(r: Rec, flip: Boolean, tf: Tf, st: Style) {
        val xs = DoubleList(); val ys = DoubleList(); val bs = DoubleList()
        for (j in r.codes.indices) {
            val v = r.numOrNull(j) ?: continue
            when (r.codes[j]) {
                10 -> { xs.add(v); ys.add(0.0); bs.add(0.0) }
                20 -> if (ys.size > 0) ys.data[ys.size - 1] = v
                42 -> if (bs.size > 0) bs.data[bs.size - 1] = v
            }
        }
        bulgePath(xs, ys, bs, (r.int(70) and 1) != 0, flip, tf, st)
    }

    private fun oldPolyline(r: Rec, verts: List<Rec>, tf: Tf, st: Style) {
        val flags = r.int(70)
        if (flags and 64 != 0) { polyface(verts, tf, st); return }
        if (flags and 16 != 0) { polygonMesh(r, verts, tf, st); return }
        val flip = (flags and 8) == 0 && r.d(230, 1.0) < 0
        val xs = DoubleList(); val ys = DoubleList(); val bs = DoubleList()
        for (v in verts) {
            if (v.int(70) and 16 != 0) continue
            xs.add(v.d(10)); ys.add(v.d(20)); bs.add(v.d(42))
        }
        bulgePath(xs, ys, bs, (flags and 1) != 0, flip, tf, st)
    }

    /** Çok yüzlü ağ (polyface mesh, 70 = 64): köşeler (70 & 64) + yüzler (71–74; 1'den, eksi: görünmez kenar). */
    private fun polyface(verts: List<Rec>, tf: Tf, st: Style) {
        val px = DoubleList(); val py = DoubleList(); val pz = DoubleList()
        val fc = IntList(); val fv = ArrayList<Boolean>()
        for (v in verts) {
            val fl = v.int(70)
            if (fl and 64 != 0) { px.add(v.d(10)); py.add(v.d(20)); pz.add(v.d(30)) }
            else if (fl and 128 != 0) for (k in 0 until 4) { val i = v.int(71 + k); fc.add(abs(i) - 1); fv.add(i > 0) }
        }
        meshFaces(px, py, pz, fc.data.copyOf(fc.size), fv.toBooleanArray(), tf, st)
    }

    /** Izgara ağ (polygon mesh, 70 = 16): M × N köşe; 70 & 1 M yönünde, 70 & 32 N yönünde kapalı. */
    private fun polygonMesh(r: Rec, verts: List<Rec>, tf: Tf, st: Style) {
        val m = r.int(71); val n = r.int(72); val fl = r.int(70)
        if (m < 2 || n < 2 || verts.size < m * n) return
        val px = DoubleList(); val py = DoubleList(); val pz = DoubleList()
        for (k in 0 until m * n) { val v = verts[k]; px.add(v.d(10)); py.add(v.d(20)); pz.add(v.d(30)) }
        val fc = IntList(); val mi = if (fl and 1 != 0) m else m - 1; val nj = if (fl and 32 != 0) n else n - 1
        for (i in 0 until mi) for (j in 0 until nj) {
            val i2 = (i + 1) % m; val j2 = (j + 1) % n
            fc.add(i * n + j); fc.add(i * n + j2); fc.add(i2 * n + j2); fc.add(i2 * n + j)
        }
        meshFaces(px, py, pz, fc.data.copyOf(fc.size), BooleanArray(fc.size) { true }, tf, st)
    }

    /**
     * Ağ yüzleri (yüz başına 4 köşe no'su, 0'dan; −1 yok): görünen kenarlar bir kez çizgi, yüzler üçgen arazi modeline
     * (3DFACE gibi: 1-2-3, dörtgense 1-3-4).
     */
    private fun meshFaces(px: DoubleList, py: DoubleList, pz: DoubleList, fc: IntArray, vis: BooleanArray, tf: Tf, st: Style) {
        val nv = px.size
        if (nv == 0) return
        val seen = HashSet<Long>()
        var any = false
        val c = IntArray(4); val cv = BooleanArray(4)
        var f = 0
        while (f + 3 < fc.size) {
            var k = 0
            for (q in 0 until 4) {
                val i = fc[f + q]
                if (i < 0 || i >= nv || (k > 0 && i == c[k - 1]) || (q == 3 && k > 0 && i == c[0])) continue
                c[k] = i; cv[k] = vis[f + q]; k++
            }
            f += 4
            if (k < 3) continue
            any = true
            for (e in 0 until k) {
                if (!cv[e]) continue
                val a = c[e]; val b = c[(e + 1) % k]
                if (!seen.add(minOf(a, b).toLong() * nv + maxOf(a, b))) continue
                addPath(doubleArrayOf(px[a], py[a], px[b], py[b]), false, false, tf, st, null)
            }
            if (!tinFull) try {
                fun wx(i: Int) = tf.x(px[i], py[i])
                fun wy(i: Int) = tf.y(px[i], py[i])
                if (clips.isEmpty() || insideClips((wx(c[0]) + wx(c[1]) + wx(c[2])) / 3, (wy(c[0]) + wy(c[1]) + wy(c[2])) / 3)) {
                    tinB.add(wx(c[0]), wy(c[0]), pz[c[0]], wx(c[1]), wy(c[1]), pz[c[1]], wx(c[2]), wy(c[2]), pz[c[2]], st.layer)
                    if (k == 4) tinB.add(wx(c[0]), wy(c[0]), pz[c[0]], wx(c[2]), wy(c[2]), pz[c[2]], wx(c[3]), wy(c[3]), pz[c[3]], st.layer)
                }
            } catch (_: IllegalStateException) { tinFull = true }
        }
        if (any) count(st)
    }

    private fun bulgePath(xs: DoubleList, ys: DoubleList, bs: DoubleList, closed: Boolean, flip: Boolean, tf: Tf, st: Style) {
        val n = xs.size
        if (n < 2) return
        val out = DoubleList(n * 2)
        val real = ArrayList<Boolean>(n)
        out.add(xs[0], ys[0]); real.add(true)
        val segCount = if (closed) n else n - 1
        for (s in 0 until segCount) {
            val j = (s + 1) % n
            val b = bs[s]
            if (abs(b) > 1e-9) {
                val before = out.size
                bulgeArc(xs[s], ys[s], xs[j], ys[j], b, out)
                repeat((out.size - before) / 2) { real.add(false) }
            }
            if (j != 0) { out.add(xs[j], ys[j]); real.add(true) }
        }
        addPath(out.data.copyOf(out.size), closed, flip, tf, st, real.toBooleanArray())
        count(st)
    }

    private fun bulgeArc(x1: Double, y1: Double, x2: Double, y2: Double, b: Double, out: DoubleList) {
        val k = (1 - b * b) / (4 * b)
        val cx = (x1 + x2) / 2 - (y2 - y1) * k
        val cy = (y1 + y2) / 2 + (x2 - x1) * k
        val r = hypot(x1 - cx, y1 - cy)
        val a0 = atan2(y1 - cy, x1 - cx)
        val sweep = 4 * atan(b)
        val steps = max(2, ceil(abs(sweep) / (2 * PI) * 72).toInt())
        for (i in 1 until steps) {
            val a = a0 + sweep * i / steps
            out.add(cx + r * cos(a), cy + r * sin(a))
        }
    }

    private fun arcPoints(cx: Double, cy: Double, r: Double, startDeg: Double, endDeg: Double): DoubleArray = HatchGeo.arcPoints(cx, cy, r, startDeg, endDeg)

    private fun ellipse(r: Rec, tf: Tf, st: Style) {
        val cx = r.d(10); val cy = r.d(20); val mx = r.d(11); val my = r.d(21)
        val ratio = r.d(40, 1.0)
        val t0 = r.d(41, 0.0); var t1 = r.d(42, 2 * PI)
        if (t1 <= t0) t1 += 2 * PI
        val full = abs(t1 - t0 - 2 * PI) < 1e-9
        val steps = max(8, ceil((t1 - t0) / (2 * PI) * 72).toInt())
        val count = if (full) steps else steps + 1
        val arr = DoubleArray(count * 2)
        for (i in 0 until count) {
            val t = t0 + (t1 - t0) * i / steps
            arr[2 * i] = cx + mx * cos(t) - ratio * my * sin(t)
            arr[2 * i + 1] = cy + my * cos(t) + ratio * mx * sin(t)
        }
        val real = BooleanArray(count).also { if (!full) { it[0] = true; it[count - 1] = true } }
        addPath(arr, full, false, tf, st, real)
        center(cx, cy, false, tf, st); count(st)
    }

    private fun spline(r: Rec, tf: Tf, st: Style) {
        val fit = DoubleList(); val ctl = DoubleList()
        for (j in r.codes.indices) {
            val v = r.numOrNull(j) ?: continue
            when (r.codes[j]) { 10, 20 -> ctl.add(v); 11, 21 -> fit.add(v) }
        }
        val src = if (fit.size >= 4) fit else ctl
        if (src.size < 4) return
        val arr = src.data.copyOf(src.size - src.size % 2)
        val real = BooleanArray(arr.size / 2).also { it[0] = true; it[it.size - 1] = true }
        addPath(arr, (r.int(70) and 1) != 0, false, tf, st, real); count(st)
    }

    private fun text(r: Rec, tf: Tf, st: Style, mtext: Boolean) {
        var raw: String
        var x = r.d(10); var y = r.d(20)
        val h = r.d(40, 1.0)
        var rot: Double
        var ha = 0; var va = 0
        var wf = 1.0; var obl = 0.0
        var wrap = 0.0; var ls = 1.0; var fit = 0.0
        var mtW = 1.0; var mtH = 1.0
        var pFirst: DoubleArray? = null; var pLeft: DoubleArray? = null; var pAlign: IntArray? = null
        var pHeight: DoubleArray? = null; var pSerif = false; var pColor: IntArray? = null
        if (mtext) {
            val sb = StringBuilder()
            for (j in r.codes.indices) if (r.codes[j] == 3) sb.append(r.vals[j])
            sb.append(r.s(1) ?: "")
            val mt = parseMtext(sb.toString())
            raw = mt.text
            mtW = mt.widthFactor; mtH = mt.heightScale; pFirst = mt.first; pLeft = mt.left; pAlign = mt.align
            pHeight = mt.heights; pSerif = mt.serif; pColor = mt.colors
            rot = if (r.has(11)) Math.toDegrees(atan2(r.d(21), r.d(11))) else r.d(50)
            val at = r.int(71, 1).coerceIn(1, 9)
            ha = (at - 1) % 3
            va = when ((at - 1) / 3) { 0 -> 3; 1 -> 2; else -> 1 }
            wrap = r.d(41) * abs(tf.scale)
            ls = r.d(44, 1.0).coerceIn(0.25, 4.0)
        } else {
            raw = r.s(1) ?: ""
            rot = r.d(50)
            ha = r.int(72)
            va = if (r.type == "ATTRIB" || r.type == "ATTDEF") r.int(74) else r.int(73)
            wf = r.d(41, 1.0).let { if (it < 0.05 || it > 20) 1.0 else it }
            obl = r.d(51).let { if (it > 180) it - 360 else it }.coerceIn(-80.0, 80.0)
            if ((ha == 3 || ha == 5) && r.has(11)) {
                // iki nokta arasına: bağlantı ilk nokta, yön ve genişlik iki noktadan
                val x2 = r.d(11); val y2 = r.d(21)
                val ax = tf.x(x, y); val ay = tf.y(x, y); val bx = tf.x(x2, y2); val by = tf.y(x2, y2)
                fit = hypot(bx - ax, by - ay)
                if (fit > 1e-9) rot = Math.toDegrees(atan2(by - ay, bx - ax)) - tf.rotDeg
                va = 0
            } else if (ha == 4) {
                if (r.has(11)) { x = r.d(11); y = r.d(21) }
                ha = 1; va = 2
            } else if ((ha != 0 || va != 0) && r.has(11)) { x = r.d(11); y = r.d(21) }
            if (ha !in 0..5) ha = 0
            if (va !in 0..3) va = 0
        }
        raw = cleanCommon(raw)
        raw = if (mtext) raw.trimEnd('\n', ' ') else raw.trim('\n', ' ')
        if (raw.isBlank()) return
        if (mtext) wf = mtW
        val wx = tf.x(x, y); val wy = tf.y(x, y)
        if (clips.isNotEmpty() && !insideClips(wx, wy)) return
        if (curGroup >= 0) refs[curGroup].grow(wx, wy)
        val k = abs(tf.scale)
        texts.add(DxfText(wx, wy, h * mtH * k, rot + tf.rotDeg, raw, st.color, st.layer,
            ha, va, wf, obl, mtext, wrap, ls, fit,
            pFirst?.let { a -> DoubleArray(a.size) { a[it] * k } }, pLeft?.let { a -> DoubleArray(a.size) { a[it] * k } }, pAlign,
            pHeight, pSerif, pColor).also { it.ent = curEnt })
        grow(wx, wy); count(st)
    }

    private fun insert(r: Rec, flip: Boolean, tf: Tf, st: Style, depth: Int) {
        if (depth > 10) return
        val bname = r.s(2)?.trim() ?: return
        val blk = bname.uppercase().let { blocks[it] } ?: return
        val sx = r.d(41, 1.0); val sy = r.d(42, 1.0); val rot = r.d(50)
        val cols = r.int(70, 1).coerceIn(1, 50); val rows = r.int(71, 1).coerceIn(1, 50)
        val cs = r.d(44); val rs = r.d(45)
        val base = Tf.translate(r.d(10), r.d(20)).then(Tf.rotate(rot))
        val tail = Tf.scale(sx, sy).then(Tf.translate(-blk.bx, -blk.by))
        val clipB = xclipOf(r)
        val prevGroup = curGroup
        if (depth == 0) {
            // model alanındaki yerleşim: seçimde tek nesne (iç içe bloklar dahil)
            refs.add(DxfBlockRef(bname, st.layer, tf.x(r.d(10), r.d(20)), tf.y(r.d(10), r.d(20)), rot + tf.rotDeg, sx, sy, clipB != null))
            curGroup = refs.size - 1
        }
        for (ci in 0 until cols) for (ri in 0 until rows) {
            var m = base.then(Tf.translate(ci * cs, ri * rs)).then(tail)
            if (flip) m = Tf.scale(-1.0, 1.0).then(m)
            val t = tf.then(m)
            if (clipB != null) clips.add(DoubleArray(clipB.size) { i -> if (i % 2 == 0) t.x(clipB[i], clipB[i + 1]) else t.y(clipB[i - 1], clipB[i]) })
            val pl = inhLt; inhLt = st.lt
            emit(blk.ents, t, st.color, st.layer, depth + 1, st.lw)
            inhLt = pl
            if (clipB != null) clips.removeAt(clips.size - 1)
        }
        curGroup = prevGroup
    }

    // ---------------------------------------------------------------- XCLIP (SPATIAL_FILTER)

    /**
     * INSERT'in XCLIP sınırı, blok tanımı koordinatında (x,y,x,y…); yoksa null.
     * Zincir: INSERT 102 {ACAD_XDICTIONARY 360 → sözlük "ACAD_FILTER" → sözlük "SPATIAL" → SPATIAL_FILTER.
     * Sınır noktaları kırpma anındaki koordinattadır; "ters blok dönüşümü" (12 değer, 3×4 satır sıralı) onları
     * blok tanımına taşır. Böylece kırpılmış blok sonradan taşınsa / kopyalansa da sınır blokla gider (AutoCAD gibi).
     */
    private fun xclipOf(r: Rec): DoubleArray? = XClip.of(r, dicts, spFilters) ?: XClip.fromXdata(r)

    private fun inPoly(p: DoubleArray, x: Double, y: Double) = XClip.inPoly(p, x, y)

    private fun insideClips(x: Double, y: Double): Boolean = XClip.inside(clips, x, y)

    /** Parçanın kırpma sınırları içindeki aralıkları (t0,t1,t0,t1…). */
    private fun clipSeg(ax: Double, ay: Double, bx: Double, by: Double): DoubleArray = XClip.clipSeg(clips, ax, ay, bx, by)

    // ---------------------------------------------------------------- yardımcılar

    /** real == null: tüm köşeler gerçek; boş dizi: hiçbiri (daire). */
    /** HATCH: sınır yolları (polyline yolları, çizgi / yay kenarları) üçgenlenip dolgu olarak saklanır. */
    private fun hatch(r: Rec, flip: Boolean, tf: Tf, st0: Style) {
        val h = HatchGeo.parse(r) ?: return
        // gradyan dolgu: ilk rengiyle düz dolgu
        val st = h.gradColor?.let { Style(it, st0.layer, st0.lw) } ?: st0
        // yalnızca düz dolgu doldurulur; desenli taramada desen çizgileri çizilir
        if (h.solid) { for (p in h.loops) addFill(p, flip, tf, st, true); return }
        val seg = DoubleArray(4); val noReal = BooleanArray(0)
        HatchGeo.pattern(h) { x1, y1, x2, y2 -> seg[0] = x1; seg[1] = y1; seg[2] = x2; seg[3] = y2; addPath(seg, false, flip, tf, st, noReal) }
    }

    private fun addFill(p: DoubleArray, flip: Boolean, tf: Tf, st: Style, solid: Boolean, keep: Boolean = false) {
        val n = p.size / 2
        val w = DoubleArray(p.size)
        for (i in 0 until n) {
            val x = if (flip) -p[2 * i] else p[2 * i]; val y = p[2 * i + 1]
            w[2 * i] = tf.x(x, y); w[2 * i + 1] = tf.y(x, y); grow(w[2 * i], w[2 * i + 1])
        }
        if (ox.isNaN()) { ox = floor(w[0]); oy = floor(w[1]) }
        val t = Triangulate.earClip(w)
        if (t.isEmpty()) return
        val key = "${st.layer}|${st.color}|$solid|$keep"
        fillB.getOrPut(key) { Triple(st.layer, st.color, solid) }
        if (keep) fillKeep.add(key)
        val fl = fillData.getOrPut(key) { PagedFloats(pageAlloc) }
        var j = 0
        while (j + 2 < t.size) {
            val a = t[j]; val b = t[j + 1]; val c = t[j + 2]
            if (clips.isNotEmpty() && !insideClips((w[2 * a] + w[2 * b] + w[2 * c]) / 3, (w[2 * a + 1] + w[2 * b + 1] + w[2 * c + 1]) / 3)) { j += 3; continue }
            fl.add2((w[2 * a] - ox).toFloat(), (w[2 * a + 1] - oy).toFloat()); fl.add2((w[2 * b] - ox).toFloat(), (w[2 * b + 1] - oy).toFloat())
            fl.add2((w[2 * c] - ox).toFloat(), (w[2 * c + 1] - oy).toFloat())
            val er = fillEnt.getOrPut(key) { IntList(4) to IntList(4) }
            if (er.second.size == 0 || er.second.data[er.second.size - 1] != curEnt) { er.first.add(fl.size / 6 - 1); er.second.add(curEnt) }
            j += 3
        }
    }

    private fun addPath(p: DoubleArray, closed: Boolean, flip: Boolean, tf: Tf, st: Style, real: BooleanArray?) {
        val n = p.size / 2
        if (n < 2) return
        val w = DoubleArray(p.size)
        for (i in 0 until n) {
            val x = if (flip) -p[2 * i] else p[2 * i]; val y = p[2 * i + 1]
            w[2 * i] = tf.x(x, y); w[2 * i + 1] = tf.y(x, y)
        }
        fun isReal(i: Int) = real == null || (i < real.size && real[i])
        if (ox.isNaN()) { ox = floor(w[0]); oy = floor(w[1]) }
        val key = (st.layer.toLong() shl 40) or ((st.lw.toLong() and 0xFF) shl 32) or (st.color.toLong() and 0xFFFFFFFFL)
        val b = buckets.getOrPut(key) { Bucket(st.layer, st.color, st.lw, pageAlloc) }
        val ref = if (curGroup >= 0) refs[curGroup] else null
        fun put(x1: Double, y1: Double, x2: Double, y2: Double, f: Int) {
            b.add((x1 - ox).toFloat(), (y1 - oy).toFloat(), (x2 - ox).toFloat(), (y2 - oy).toFloat(), f.toByte(), curGroup, curEnt)
            grow(x1, y1); grow(x2, y2)
            if (ref != null) { ref.grow(x1, y1); ref.grow(x2, y2); ref.segs++ }
        }
        fun seg(i: Int, j: Int) {
            var f = 0
            if (isReal(i)) f = f or 1
            if (isReal(j)) f = f or 2
            val ax = w[2 * i]; val ay = w[2 * i + 1]; val bx = w[2 * j]; val by = w[2 * j + 1]
            if (clips.isEmpty()) { put(ax, ay, bx, by, f); return }
            // XCLIP: yalnızca sınır içindeki kısımlar; kesim noktası gerçek köşe sayılmaz
            val iv = clipSeg(ax, ay, bx, by)
            var k = 0
            while (k < iv.size) {
                val t0 = iv[k]; val t1 = iv[k + 1]; k += 2
                var ff = 0
                if (t0 == 0.0 && f and 1 != 0) ff = ff or 1
                if (t1 == 1.0 && f and 2 != 0) ff = ff or 2
                put(ax + (bx - ax) * t0, ay + (by - ay) * t0, ax + (bx - ax) * t1, ay + (by - ay) * t1, ff)
            }
        }
        val lt = curLt
        if (lt != null && dashSegs < DASH_LIMIT && !NO_LT && DxfParser.lineTypes) {
            val sc = ltScaleGlobal * curLts * abs(tf.scale)
            if (lt.total * sc > 1e-9) { dashPath(w, n, closed, real, lt, sc, st, ::put); return }
        }
        for (i in 0 until n - 1) seg(i, i + 1)
        if (closed && n > 2) seg(n - 1, 0)
    }

    /**
     * Çizgi tipi deseni: yol gerçek köşelerden koşulara bölünür (PLINEGEN açıksa / daire-yay ise tek koşu); her koşuda
     * desen baştan uygulanır. Koşu bir desen boyundan kısaysa ya da çok fazla kesik çıkacaksa (çok küçük ölçek)
     * AutoCAD gibi düz çizilir. Yazılı öğeler (GRO, TML…) koşu doğrultusunda yazı olarak eklenir.
     * Kesikler gerçek köşe sayılmaz (yakalama yalnız asıl köşelerde).
     */
    private fun dashPath(w: DoubleArray, n: Int, closed: Boolean, real: BooleanArray?, lt: LtDef, sc: Double, st: Style,
                         put: (Double, Double, Double, Double, Int) -> Unit) {
        val pts = if (closed && n > 2) w.copyOf(w.size + 2).also { it[w.size] = w[0]; it[w.size + 1] = w[1] } else w
        val m = pts.size / 2
        fun isReal(i: Int) = real == null || (i < real.size && real[i % maxOf(1, n)])
        val cuts = ArrayList<Int>(); cuts.add(0)
        if (!curPlineGen) for (i in 1 until m - 1) if (isReal(i)) cuts.add(i)
        cuts.add(m - 1)
        val pat = lt.total * sc
        for (c in 0 until cuts.size - 1) {
            val a = cuts[c]; val b = cuts[c + 1]
            var len = 0.0
            for (i in a until b) len += hypot(pts[2 * i + 2] - pts[2 * i], pts[2 * i + 3] - pts[2 * i + 1])
            // desen çizgiye göre çok küçükse (ör. 0,01 ölçekli blokta) kesikler ekranda zaten birleşir: düz çizilir
            val solid = len < pat || len / pat > 300 || clips.isNotEmpty()
            if (solid) {
                for (i in a until b) put(pts[2 * i], pts[2 * i + 1], pts[2 * i + 2], pts[2 * i + 3], (if (isReal(i)) 1 else 0) or (if (isReal(i + 1)) 2 else 0))
                continue
            }
            // koşu boyunca uzaklık → nokta / doğrultu
            var si = a; var sAcc = 0.0
            fun locate(d: Double, out: DoubleArray) {
                while (si > a && d < sAcc) { si--; sAcc -= hypot(pts[2 * si + 2] - pts[2 * si], pts[2 * si + 3] - pts[2 * si + 1]) }
                while (si < b - 1) {
                    val l = hypot(pts[2 * si + 2] - pts[2 * si], pts[2 * si + 3] - pts[2 * si + 1])
                    if (sAcc + l >= d) break
                    sAcc += l; si++
                }
                val x0 = pts[2 * si]; val y0 = pts[2 * si + 1]; val x1 = pts[2 * si + 2]; val y1 = pts[2 * si + 3]
                val l = hypot(x1 - x0, y1 - y0); val t = if (l > 0) ((d - sAcc) / l).coerceIn(0.0, 1.0) else 0.0
                out[0] = x0 + (x1 - x0) * t; out[1] = y0 + (y1 - y0) * t; out[2] = atan2(y1 - y0, x1 - x0)
            }
            val p = DoubleArray(3); val q = DoubleArray(3)
            fun dash(d0: Double, d1: Double) {
                var d = d0
                while (d < d1 - 1e-12) {
                    locate(d, p)
                    val segEnd = sAcc + hypot(pts[2 * si + 2] - pts[2 * si], pts[2 * si + 3] - pts[2 * si + 1])
                    val e = if (si < b - 1) minOf(d1, segEnd) else d1
                    locate(e, q)
                    put(p[0], p[1], q[0], q[1], 0); dashSegs++
                    if (e <= d + 1e-12) break
                    d = e
                }
            }
            var d = 0.0
            var guard = 0
            while (d < len && guard++ < 200000) {
                for (el in lt.els) {
                    if (d >= len) break
                    val l = abs(el.len) * sc
                    when {
                        el.len > 0 -> dash(d, minOf(len, d + l))
                        el.len == 0.0 -> { val e = minOf(len, d + pat * 0.004 + 1e-9); dash(d, e) }
                    }
                    if (el.flags and 2 != 0 && !el.text.isNullOrBlank()) {
                        locate(d, p)
                        val ang = if (el.flags and 1 != 0) el.rot else p[2] + el.rot
                        val ca = cos(p[2]); val sa = sin(p[2])
                        val ox = el.dx * sc; val oy = el.dy * sc
                        val tx = p[0] + ox * ca - oy * sa; val ty = p[1] + ox * sa + oy * ca
                        val h = (if (el.scale > 1e-9) el.scale else 1.0) * sc
                        // okunur yön: yazı sola bakıyorsa 180° çevrilir; sağa hizalı + normal yönde h kaydırma aynı yeri kaplar
                        val flipT = cos(ang) < -1e-6
                        val rx = if (flipT) tx - sin(ang) * h else tx; val ry = if (flipT) ty + cos(ang) * h else ty
                        if (ltTexts.size < 200_000) ltTexts.add(DxfText(rx, ry, h, Math.toDegrees(if (flipT) ang + PI else ang), el.text.trim(), st.color, st.layer,
                            hAlign = if (flipT) 2 else 0).also { it.ent = curEnt })
                    }
                    d += l
                }
            }
        }
    }

    private fun grow(x: Double, y: Double) {
        if (x.isNaN() || y.isNaN()) return
        if (x < minX) minX = x
        if (x > maxX) maxX = x
        if (y < minY) minY = y
        if (y > maxY) maxY = y
    }

    /** Kayıttan çizgi kalınlığı: PEGAXCAD genişletilmiş verisi ya da DXF 370; yoksa null. */
    private fun lwOf(r: Rec): Int? {
        for (j in r.codes.indices) if (r.codes[j] == 1001 && r.vals[j].trim() == "PEGAXCAD") {
            for (k in j + 1 until r.codes.size) { if (r.codes[k] == 1001) break; if (r.codes[k] == 1070) return fastInt(r.vals[k].trim()) }
        }
        return if (r.has(370)) r.int(370, -1) else null
    }

    private fun style(r: Rec, inhColor: Int?, inhLayer: Int, inhLw: Int = 0): Style? {
        if (r.int(60) == 1) return null
        val raw = r.s(8)?.trim() ?: "0"
        val upper = raw.uppercase()
        val own = layer(upper, display = raw)
        val eff = if (upper == "0" && inhLayer >= 0) inhLayer else own
        val tc = trueColor(r)
        val color = tc ?: when (val c = r.int(62, 256)) {
            0 -> inhColor ?: Color.WHITE
            256 -> if (upper == "0" && inhColor != null) inhColor else layers[own].color
            else -> if (c < 0) return null else aci(c)
        }
        // kalınlık: kendi değeri, "bloktan" (yerleşiminki), "katmandan" ("0" katmanı blok içinde yerleşiminki)
        val lwRaw = lwOf(r) ?: -1
        val lw = when {
            lwRaw >= 0 -> lwRaw
            lwRaw == -2 -> inhLw
            lwRaw == -1 -> if (upper == "0" && inhLayer >= 0) inhLw else layers[own].lw.coerceAtLeast(0)
            else -> 0
        }
        // çizgi tipi: kendi adı, "katmandan" (0 katmanı blok içinde yerleşiminki), "bloktan", sürekli
        val lt = if (ltDefs.isEmpty()) null else when (val n = r.s(6)?.trim()?.uppercase()) {
            null, "BYLAYER" -> if (upper == "0" && inhLayer >= 0) inhLt else layerLt[own]
            "BYBLOCK" -> inhLt
            "CONTINUOUS" -> null
            else -> ltDefs[n]
        }
        return Style(color, eff, lw, lt, r.d(48, 1.0).let { if (it > 1e-9) it else 1.0 })
    }

    private fun trueColor(r: Rec): Int? =
        r.s(420)?.trim()?.toIntOrNull()?.let { (0xFF000000.toInt()) or (it and 0xFFFFFF) }

    /** AutoCAD renk dizini → ARGB (AutoCAD'in tablosu). */
    private fun aci(c: Int): Int = if (c in 1..255) AciPalette.argb(c) else Color.WHITE

    private val unicodeRe = Regex("\\\\U\\+([0-9A-Fa-f]{4})")
    private fun cleanCommon(s: String): String =
        if (s.indexOf('%') < 0 && s.indexOf('\\') < 0) s else unicodeRe.replace(s) { m -> m.groupValues[1].toInt(16).toChar().toString() }
            .replace("%%c", "Ø", true).replace("%%d", "°", true).replace("%%p", "±", true)
            .replace("%%u", "", true).replace("%%o", "", true)

    private val mtStack = Regex("\\\\S([^;]*?)[\\^/#]([^;]*?);")
    private val mtFormat = Regex("\\\\[fFHWQTACcp][^;]*;")
    private val mtToggle = Regex("\\\\[LlOoKkNn]")
    /**
     * MTEXT biçim kodlarını temizler: \P paragraf -> satır sonu, \S kesir -> a/b,
     * yazı tipi/boyut/renk/girinti kodları (\f \H \W \C \p … ;) ve açma/kapama kodları silinir.
     */
    private class Mt(val text: String, val widthFactor: Double, val heightScale: Double,
                     val first: DoubleArray?, val left: DoubleArray?, val align: IntArray?,
                     val heights: DoubleArray?, val serif: Boolean, val colors: IntArray?)
    private val mtColor = Regex("\\\\C(\\d+);")
    private val mtFont = Regex("\\\\[fF]([^|;]*)")

    private val mtPara = Regex("\\\\p([^;]*);")
    private val mtW = Regex("\\\\W([0-9.]+)x?;")
    private val mtH = Regex("\\\\H([0-9.]+)(x?);")

    /**
     * MTEXT'i paragraflara ayırıp biçimi çözer: \p (girinti, hiza), \W (genişlik), \H (yükseklik, ilk değer);
     * geri kalan biçim kodları temizlenir. Paragraf özellikleri sonraki paragraflara taşınır (AutoCAD gibi).
     */
    private fun parseMtext(src: String): Mt {
        val prot = src.replace("\\\\", "\u0001").replace("\\{", "\u0002").replace("\\}", "\u0003")
        val w = mtW.find(prot)?.groupValues?.get(1)?.toDoubleOrNull()?.takeIf { it in 0.1..10.0 } ?: 1.0
        val serif = mtFont.find(prot)?.groupValues?.get(1)?.lowercase()?.let {
            "times" in it || "serif" in it && "sans" !in it || "roman" in it && "simplex" !in it || "garamond" in it || "georgia" in it
        } ?: false
        val paras = prot.split("\\P")
        val ps = scanParaStates(prot, paras.size)
        val heights = DoubleArray(paras.size)
        var ch = 1.0; var anyH = false
        val colors = IntArray(paras.size); var cc = 0; var anyC = false
        val first = DoubleArray(paras.size); val left = DoubleArray(paras.size); val align = IntArray(paras.size) { -1 }
        var cf = 0.0; var cl = 0.0; var ca = -1; var any = false
        val out = StringBuilder()
        for ((i, p) in paras.withIndex()) {
            for (m in mtPara.findAll(p)) {
                any = true
                for (part in m.groupValues[1].split(',')) {
                    val q = part.trim()
                    when {
                        q.startsWith("xq") -> ca = when (q.getOrNull(2)) { 'c' -> 1; 'r' -> 2; 'l' -> 0; else -> ca }
                        q.startsWith("q") -> ca = when (q.getOrNull(1)) { 'c' -> 1; 'r' -> 2; 'l' -> 0; else -> ca }
                        q.startsWith("x") && q.length > 1 && q[1] in "ilr" -> { val v = q.substring(2).toDoubleOrNull(); if (v != null) { if (q[1] == 'i') cf = v else if (q[1] == 'l') cl = v } }
                        q.startsWith("i") -> q.substring(1).toDoubleOrNull()?.let { cf = it }
                        q.startsWith("l") -> q.substring(1).toDoubleOrNull()?.let { cl = it }
                    }
                }
            }
            first[i] = cf; left[i] = cl; align[i] = ca
            heights[i] = ps.h[i]; colors[i] = ps.c[i]
            if (ps.anyH) anyH = true
            if (ps.anyC) anyC = true
            if (i > 0) out.append('\n')
            out.append(cleanMtext(p.replace("\u0001", "\\\\").replace("\u0002", "\\{").replace("\u0003", "\\}")))
        }
        return Mt(out.toString(), w, 1.0, if (any) first else null, if (any) left else null, if (any) align else null,
            if (anyH) heights else null, serif, if (anyC) colors else null)
    }

    private class ParaStates(val h: DoubleArray, val c: IntArray, var anyH: Boolean = false, var anyC: Boolean = false)

    /**
     * Her paragrafın ilk görünür karakterindeki yükseklik çarpanı ve rengi. { } grupları AutoCAD'deki gibi
     * kapsam açar: grup içinde değişen \H / \C grup kapanınca eski değerine döner.
     */
    private fun scanParaStates(t: String, n: Int): ParaStates {
        val r = ParaStates(DoubleArray(n) { 1.0 }, IntArray(n))
        var h = 1.0; var c = 0
        val stack = ArrayList<Pair<Double, Int>>()
        var para = 0; var seen = false
        var i = 0
        fun record() { if (!seen && para < n) { r.h[para] = h; r.c[para] = c; seen = true } }
        while (i < t.length) {
            val ch = t[i]
            when {
                ch == '{' -> { stack.add(h to c); i++ }
                ch == '}' -> { if (stack.isNotEmpty()) { val (ph, pc) = stack.removeAt(stack.size - 1); h = ph; c = pc }; i++ }
                ch == '\\' && i + 1 < t.length -> {
                    val k = t[i + 1]
                    when (k) {
                        'P' -> { if (!seen && para < n) { r.h[para] = h; r.c[para] = c }; para++; seen = false; i += 2 }
                        'H', 'C' -> {
                            val e = t.indexOf(';', i + 2).let { if (it < 0) t.length else it }
                            val v = t.substring(i + 2, e)
                            if (k == 'H') {
                                if (v.endsWith("x")) v.dropLast(1).toDoubleOrNull()?.takeIf { it in 0.05..20.0 }?.let { h = it; r.anyH = true }
                            } else {
                                v.toIntOrNull()?.let { nn -> c = if (nn in 1..255) aci(nn) else 0; r.anyC = true }
                            }
                            i = e + 1
                        }
                        'f', 'F', 'p', 'Q', 'T', 'A', 'W', 'c' -> { val e = t.indexOf(';', i + 2); i = if (e < 0) t.length else e + 1 }
                        'L', 'l', 'O', 'o', 'K', 'k', 'N', '~' -> i += 2
                        'S' -> { record(); val e = t.indexOf(';', i + 2); i = if (e < 0) t.length else e + 1 }
                        else -> { record(); i += 2 }
                    }
                }
                ch.isWhitespace() -> i++
                else -> { record(); i++ }
            }
        }
        if (!seen && para < n) { r.h[para] = h; r.c[para] = c }
        return r
    }

    private fun cleanMtext(s: String): String {
        var t = s.replace("\\\\", "\u0001").replace("\\{", "\u0002").replace("\\}", "\u0003")
        t = unicodeRe.replace(t) { m -> m.groupValues[1].toInt(16).toChar().toString() }
        t = mtStack.replace(t) { m -> m.groupValues[1] + "/" + m.groupValues[2] }
        t = t.replace("\\P", "\n")
        t = mtFormat.replace(t, "")
        t = mtToggle.replace(t, "")
        t = t.replace("\\~", " ").replace("\t", "  ").replace("{", "").replace("}", "")
        return t.replace("\u0001", "\\").replace("\u0002", "{").replace("\u0003", "}")
    }
}

/**
 * XCLIP (blok kırpma): sınırın bulunması ve parçaların kırpılması. GNSS ekranı ([Parser]) ve CAD düzenleme
 * ([CadModel]) aynı kodu kullanır: iki ekranda kırpılmış blok aynı görünür.
 */
internal object XClip {
    /**
     * INSERT'in XCLIP sınırı, blok tanımı koordinatında (x,y,x,y…); yoksa null.
     * Zincir: INSERT 102 {ACAD_XDICTIONARY 360 → sözlük "ACAD_FILTER" → sözlük "SPATIAL" → SPATIAL_FILTER.
     * Sınır noktaları kırpma anındaki koordinattadır; "ters blok dönüşümü" (12 değer, 3×4 satır sıralı) onları
     * blok tanımına taşır. Böylece kırpılmış blok sonradan taşınsa / kopyalansa da sınır blokla gider (AutoCAD gibi).
     */
    fun of(r: Rec, dicts: Map<String, Rec>, filters: Map<String, Rec>): DoubleArray? {
        if (filters.isEmpty()) return null
        var xd: String? = null
        for (k in r.codes.indices) if (r.codes[k] == 102 && r.vals[k].trim().equals("{ACAD_XDICTIONARY", true)) {
            for (j in k + 1 until r.codes.size) if (r.codes[j] == 360) { xd = r.vals[j].trim().uppercase(); break }
            break
        }
        fun lookup(d: Rec?, name: String): String? {
            d ?: return null
            for (k in d.codes.indices) if (d.codes[k] == 3 && d.vals[k].trim().equals(name, true)) {
                for (j in k + 1 until d.codes.size) if (d.codes[j] == 350 || d.codes[j] == 360) return d.vals[j].trim().uppercase()
            }
            return null
        }
        val f = filters[lookup(dicts[lookup(dicts[xd ?: return null], "ACAD_FILTER") ?: return null], "SPATIAL") ?: return null] ?: return null
        return polygon(f)
    }

    private fun polygon(f: Rec): DoubleArray? {
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val m = ArrayList<Double>()
        var front = false; var after73 = false; var frontTaken = false
        for (k in f.codes.indices) {
            val v = f.vals[k].trim()
            when (f.codes[k]) {
                10 -> xs.add(v.toDoubleOrNull() ?: 0.0)
                20 -> ys.add(v.toDoubleOrNull() ?: 0.0)
                72 -> front = v.toIntOrNull() == 1
                73 -> after73 = true
                40 -> if (!after73) { if (front && !frontTaken) frontTaken = true } else m.add(v.toDoubleOrNull() ?: 0.0)
            }
        }
        val n = minOf(xs.size, ys.size)
        if (n < 2) return null
        var pts = if (n == 2) {
            val x0 = minOf(xs[0], xs[1]); val x1 = maxOf(xs[0], xs[1]); val y0 = minOf(ys[0], ys[1]); val y1 = maxOf(ys[0], ys[1])
            doubleArrayOf(x0, y0, x1, y0, x1, y1, x0, y1)
        } else DoubleArray(2 * n) { i -> if (i % 2 == 0) xs[i / 2] else ys[i / 2] }
        fun apply(a: List<Double>) {
            val q = pts.copyOf()
            for (i in 0 until pts.size / 2) {
                val x = pts[2 * i]; val y = pts[2 * i + 1]
                q[2 * i] = a[0] * x + a[1] * y + a[3]; q[2 * i + 1] = a[4] * x + a[5] * y + a[7]
            }
            pts = q
        }
        fun identity(a: List<Double>) = abs(a[0] - 1) < 1e-12 && abs(a[5] - 1) < 1e-12 && abs(a[1]) < 1e-12 && abs(a[4]) < 1e-12 && abs(a[3]) < 1e-12 && abs(a[7]) < 1e-12
        if (m.size >= 24 && !identity(m.subList(12, 24))) apply(m.subList(12, 24))   // sınır dönüşümü (genelde birim)
        if (m.size >= 12) apply(m.subList(0, 12))                                       // ters blok dönüşümü
        return pts
    }

    /** PegaXCAD'in kaydettiği sınır: 1001 PEGAXCAD … 1000 XCLIP, sonra 1010/1020 çiftleri (blok tanımı koordinatı). */
    fun fromXdata(r: Rec): DoubleArray? {
        val c = r.codes
        var k = -1
        for (j in c.indices) if (c[j] == 1001 && r.vals[j].trim() == "PEGAXCAD") { k = j; break }
        if (k < 0) return null
        var j = k + 1
        while (j < c.size && c[j] != 1001 && !(c[j] == 1000 && r.vals[j].trim() == "XCLIP")) j++
        if (j >= c.size || c[j] != 1000) return null
        val out = ArrayList<Double>(); j++
        while (j + 1 < c.size && c[j] == 1010 && c[j + 1] == 1020) { out.add(r.numOrNull(j) ?: 0.0); out.add(r.numOrNull(j + 1) ?: 0.0); j += 2 }
        return if (out.size >= 6) out.toDoubleArray() else null
    }

    fun inPoly(p: DoubleArray, x: Double, y: Double): Boolean {
        var c = false; val n = p.size / 2; var j = n - 1
        for (i in 0 until n) {
            val xi = p[2 * i]; val yi = p[2 * i + 1]; val xj = p[2 * j]; val yj = p[2 * j + 1]
            if ((yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) c = !c
            j = i
        }
        return c
    }

    fun inside(clips: List<DoubleArray>, x: Double, y: Double): Boolean { for (c in clips) if (!inPoly(c, x, y)) return false; return true }

    /** Parçanın sınırların hepsinin içinde kalan aralıkları (t0,t1,t0,t1…). */
    fun clipSeg(clips: List<DoubleArray>, ax: Double, ay: Double, bx: Double, by: Double): DoubleArray {
        val ts = ArrayList<Double>(); ts.add(0.0); ts.add(1.0)
        val dx = bx - ax; val dy = by - ay
        for (c in clips) {
            val n = c.size / 2
            for (i in 0 until n) {
                val px = c[2 * i]; val py = c[2 * i + 1]; val qx = c[(2 * i + 2) % c.size]; val qy = c[(2 * i + 3) % c.size]
                val ex = qx - px; val ey = qy - py
                val den = dx * ey - dy * ex
                if (abs(den) < 1e-15) continue
                val t = ((px - ax) * ey - (py - ay) * ex) / den
                val u = ((px - ax) * dy - (py - ay) * dx) / den
                if (t > 0 && t < 1 && u >= 0 && u <= 1) ts.add(t)
            }
        }
        ts.sort()
        val out = ArrayList<Double>()
        for (i in 0 until ts.size - 1) {
            val t0 = ts[i]; val t1 = ts[i + 1]; if (t1 - t0 < 1e-12) continue
            val tm = (t0 + t1) / 2
            if (!inside(clips, ax + dx * tm, ay + dy * tm)) continue
            if (out.isNotEmpty() && abs(out[out.size - 1] - t0) < 1e-12) out[out.size - 1] = t1 else { out.add(t0); out.add(t1) }
        }
        return out.toDoubleArray()
    }
}

/**
 * Tarama (HATCH) geometrisi: GNSS ekranı ([Parser]) ve CAD düzenleme ([CadModel] / [ModelRenderer]) ortak kullanır.
 * [loops]: sınır döngüleri (nesne koordinatı, x,y…), [solid]: düz dolgu (gradyan dahil), [lines]: desen aileleri
 * (açı, taban x/y, öteleme x/y, kesikler…).
 */
class HatchDef(val loops: List<DoubleArray>, val solid: Boolean, val lines: List<DoubleArray>, val gradColor: Int?, val loopFlags: IntArray? = null)

internal object HatchGeo {
    fun arcPoints(cx: Double, cy: Double, r: Double, startDeg: Double, endDeg: Double): DoubleArray {
        val sweep = endDeg - startDeg
        val steps = max(4, ceil(abs(sweep) / 360.0 * 72).toInt())
        val full = abs(sweep - 360.0) < 1e-9
        val count = if (full) steps else steps + 1
        return DoubleArray(count * 2).also { arr ->
            for (i in 0 until count) {
                val a = Math.toRadians(startDeg + sweep * i / steps)
                arr[2 * i] = cx + r * cos(a); arr[2 * i + 1] = cy + r * sin(a)
            }
        }
    }

    fun parse(r: Rec): HatchDef? {
        val grad = r.int(450) == 1
        val gradColor = if (grad) r.s(421)?.let { fastInt(it) }?.let { (0xFF000000.toInt()) or (it and 0xFFFFFF) } else null
        val solid = r.int(70) == 1 || grad
        val loopList = ArrayList<DoubleArray>()
        val flagList = ArrayList<Int>()
        val c = r.codes; val v = r.vals
        var k = r.idx(91); if (k < 0) return null
        val loops = fastInt(v[k]) ?: return null
        k++
        fun dv(i: Int) = r.numOrNull(i) ?: 0.0
        fun next(code: Int): Int { while (k < c.size && c[k] != code) k++; return k }
        repeat(loops.coerceAtMost(500)) {
            if (next(92) >= c.size) return@repeat
            val flags = fastInt(v[k]) ?: 0; k++
            val pts = ArrayList<Double>()
            if (flags and 2 != 0) {
                if (next(93) >= c.size) return@repeat
                val nv = fastInt(v[k]) ?: 0; k++
                repeat(nv.coerceAtMost(100000)) {
                    if (next(10) >= c.size) return@repeat
                    pts.add(dv(k)); k++
                    if (next(20) >= c.size) return@repeat
                    pts.add(dv(k)); k++
                }
            } else {
                if (next(93) >= c.size) return@repeat
                val ne = fastInt(v[k]) ?: 0; k++
                repeat(ne.coerceAtMost(100000)) {
                    if (next(72) >= c.size) return@repeat
                    val et = fastInt(v[k]) ?: 1; k++
                    when (et) {
                        1 -> { next(10); val x1 = dv(k); next(20); val y1 = dv(k); next(11); val x2 = dv(k); next(21); val y2 = dv(k)
                               if (pts.isEmpty()) { pts.add(x1); pts.add(y1) }; pts.add(x2); pts.add(y2) }
                        2 -> { next(10); val cx = dv(k); next(20); val cy = dv(k); next(40); val rr = dv(k); next(50); val a1 = dv(k); next(51); val a2 = dv(k)
                               next(73); val ccw = (fastInt(v[k]) ?: 1) != 0
                               val ap = if (ccw) arcPoints(cx, cy, rr, a1, a2) else arcPoints(cx, cy, rr, -a2, -a1).let { q ->
                                   // saat yönü yay: noktaları ters sırayla
                                   val o = DoubleArray(q.size); val m = q.size / 2
                                   for (t in 0 until m) { o[2 * t] = q[2 * (m - 1 - t)]; o[2 * t + 1] = q[2 * (m - 1 - t) + 1] }; o }
                               for (t in 0 until ap.size / 2) { pts.add(ap[2 * t]); pts.add(ap[2 * t + 1]) } }
                        else -> { next(10); pts.add(dv(k)); next(20); pts.add(dv(k)) }
                    }
                }
            }
            if (pts.size >= 6) { loopList.add(pts.toDoubleArray()); flagList.add(flags) }
        }
        if (loopList.isEmpty()) return null
        // desen çizgileri: 78 adet; her biri 53 açı, 43/44 taban, 45/46 öteleme, 79 kesik sayısı, 49 kesikler
        val lines = ArrayList<DoubleArray>()
        if (!solid && next(78) < c.size) {
            val nl = fastInt(v[k]) ?: 0; k++
            repeat(nl.coerceAtMost(64)) {
                if (next(53) >= c.size) return@repeat
                val ang = dv(k); k++
                next(43); val bx = dv(k); next(44); val by = dv(k); next(45); val ox = dv(k); next(46); val oy = dv(k)
                next(79); val nd = (fastInt(v[k]) ?: 0).coerceIn(0, 64); k++
                val l = DoubleArray(5 + nd); l[0] = ang; l[1] = bx; l[2] = by; l[3] = ox; l[4] = oy
                for (q in 0 until nd) { if (next(49) >= c.size) break; l[5 + q] = dv(k); k++ }
                lines.add(l)
            }
        }
        return HatchDef(loopList, solid, lines, gradColor, flagList.toIntArray())
    }

    /**
     * Tarama deseni (AutoCAD gibi): her desen ailesi için taban noktasından öteleme adımlarıyla paralel çizgiler;
     * sınır döngüleri çift-tek kuralıyla kırpılır, kesik deseni (pozitif çizgi, negatif boşluk) uygulanır.
     * Çok sık desenlerde aile başına en çok 4000 çizgi, tarama başına 80.000 parça. Çıktı nesne koordinatında.
     */
    inline fun pattern(h: HatchDef, emit: (Double, Double, Double, Double) -> Unit) {
        val loops = h.loops
        var budget = 80_000
        val ts = ArrayList<Double>()
        for (l in h.lines) {
            if (budget <= 0) break
            val a = Math.toRadians(l[0]); val ux = cos(a); val uy = sin(a); val nx = -uy; val ny = ux
            val bx = l[1]; val by = l[2]; val ox = l[3]; val oy = l[4]
            val perp = ox * nx + oy * ny
            if (abs(perp) < 1e-9) continue
            var dmin = Double.MAX_VALUE; var dmax = -Double.MAX_VALUE
            for (p in loops) for (q in 0 until p.size / 2) { val dd = (p[2 * q] - bx) * nx + (p[2 * q + 1] - by) * ny; if (dd < dmin) dmin = dd; if (dd > dmax) dmax = dd }
            var k0 = ceil(dmin / perp).toLong(); var k1 = floor(dmax / perp).toLong()
            if (k0 > k1) { val t = k0; k0 = k1; k1 = t }
            if (k1 - k0 > 4000) continue
            val nd = l.size - 5
            var period = 0.0; for (q in 0 until nd) period += abs(l[5 + q])
            var kk = k0
            while (kk <= k1 && budget > 0) {
                val px = bx + kk * ox; val py = by + kk * oy
                kk++
                ts.clear()
                for (p in loops) {
                    val n = p.size / 2
                    for (q in 0 until n) {
                        val q2 = (q + 1) % n
                        val ax = p[2 * q] - px; val ay = p[2 * q + 1] - py; val cx = p[2 * q2] - px; val cy = p[2 * q2 + 1] - py
                        val da = ax * nx + ay * ny; val dc = cx * nx + cy * ny
                        if ((da > 0) == (dc > 0)) continue
                        val ta = ax * ux + ay * uy; val tc = cx * ux + cy * uy
                        ts.add(ta + (tc - ta) * da / (da - dc))
                    }
                }
                if (ts.size < 2) continue
                ts.sort()
                var i = 0
                while (i + 1 < ts.size && budget > 0) {
                    val s0 = ts[i]; val s1 = ts[i + 1]; i += 2
                    if (s1 - s0 < 1e-9) continue
                    if (nd == 0 || period < 1e-9) {
                        emit(px + ux * s0, py + uy * s0, px + ux * s1, py + uy * s1); budget--
                        continue
                    }
                    // desen başlangıcı: (s − faz) periyodun katı; her satırın deseni kendi başlangıç noktasından
                    var pos = floor(s0 / period) * period
                    var guard = 0
                    while (pos < s1 && guard++ < 20000 && budget > 0) {
                        for (q in 0 until nd) {
                            val dl = l[5 + q]; val len = abs(dl)
                            if (dl > 0) {
                                val a0 = maxOf(pos, s0); val a1 = minOf(pos + len, s1)
                                if (a1 > a0) { emit(px + ux * a0, py + uy * a0, px + ux * a1, py + uy * a1); budget-- }
                            } else if (dl == 0.0 && pos >= s0 && pos <= s1) {
                                // nokta: çok kısa çizgi
                                val e = period * 0.02
                                emit(px + ux * pos, py + uy * pos, px + ux * (pos + e), py + uy * (pos + e)); budget--
                            }
                            pos += len
                            if (pos >= s1 || budget <= 0) break
                        }
                    }
                }
            }
        }
    }
}
