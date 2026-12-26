package com.pega.sahacad

import java.nio.charset.Charset
import java.util.Locale
import kotlin.math.*

/*
 * PegaXCAD DWG okuyucu (saf Kotlin).
 * ACadSharp (MIT lisansı, © 2021 Albert Domenech, https://github.com/DomCR/ACadSharp) DWG okuma
 * kodundan uyarlanmıştır. Aşama 1: R13, R14, 2000 (AC1012–AC1015).
 * Aşama 2: 2004, 2010, 2013, 2018 (AC1018, AC1024, AC1027, AC1032). Aşama 3: 2007 (AC1021).
 *
 * Çizim, uygulamanın DXF motorunun anladığı biçime (DXF metni) çevrilir; böylece katman, renk,
 * blok, yakalama ve çizim mantığı DXF ile birebir aynı çalışır.
 */

class DwgUnsupportedException(msg: String) : Exception(msg)

private val UNI_ESC = Regex("\\\\U\\+([0-9A-Fa-f]{4})")

/** DWG bit akışı okuyucu. Konum bit cinsindendir. */
internal class BitReader(val buf: ByteArray, var pos: Long = 0) {
    val lenBits = buf.size.toLong() * 8

    private fun byteAt(i: Long): Int {
        if (i < 0 || i >= buf.size) throw IndexOutOfBoundsException(Tr("DWG sonu aşıldı"))
        return buf[i.toInt()].toInt() and 0xFF
    }

    fun bit(): Boolean {
        val b = byteAt(pos ushr 3)
        val v = (b shr (7 - (pos and 7).toInt())) and 1
        pos++
        return v == 1
    }

    fun bits(n: Int): Int { var v = 0; repeat(n) { v = (v shl 1) or (if (bit()) 1 else 0) }; return v }
    fun bb() = bits(2)

    /** RC: ham bayt (hizalı olmayabilir). */
    fun rc(): Int {
        val sh = (pos and 7).toInt()
        val i = pos ushr 3
        val v = if (sh == 0) byteAt(i) else ((byteAt(i) shl sh) or (byteAt(i + 1) ushr (8 - sh))) and 0xFF
        pos += 8
        return v
    }

    fun rs(): Int { val a = rc(); val b = rc(); return ((b shl 8) or a).toShort().toInt() }
    fun rl(): Int { val a = rc(); val b = rc(); val c = rc(); val d = rc(); return a or (b shl 8) or (c shl 16) or (d shl 24) }
    fun rd(): Double {
        var v = 0L
        for (i in 0 until 8) v = v or (rc().toLong() shl (8 * i))
        return java.lang.Double.longBitsToDouble(v)
    }

    fun bs(): Int = when (bb()) { 0 -> rs(); 1 -> rc(); 2 -> 0; else -> 256 }
    fun bl(): Int = when (bb()) { 0 -> rl(); 1 -> rc(); 2 -> 0; else -> throw IllegalStateException(Tr("Geçersiz BL")) }
    fun bd(): Double = when (bb()) { 0 -> rd(); 1 -> 1.0; 2 -> 0.0; else -> throw IllegalStateException(Tr("Geçersiz BD")) }

    /** DD: varsayılanlı bit double. */
    fun dd(def: Double): Double {
        return when (bb()) {
            0 -> def
            1 -> {
                var l = java.lang.Double.doubleToRawLongBits(def)
                l = l and 0xFFFFFFFFL.inv()
                for (i in 0 until 4) l = l or (rc().toLong() shl (8 * i))
                java.lang.Double.longBitsToDouble(l)
            }
            2 -> {
                var l = java.lang.Double.doubleToRawLongBits(def)
                val b4 = rc().toLong(); val b5 = rc().toLong()
                l = (l and (0xFFFFL shl 32).inv()) or (b4 shl 32) or (b5 shl 40)
                l = l and 0xFFFFFFFFL.inv()
                for (i in 0 until 4) l = l or (rc().toLong() shl (8 * i))
                java.lang.Double.longBitsToDouble(l)
            }
            else -> rd()
        }
    }

    fun p3bd() = doubleArrayOf(bd(), bd(), bd())
    fun p2rd() = doubleArrayOf(rd(), rd())

    /** MC: işaretsiz modüler karakter. */
    fun mc(): Long {
        var shift = 0; var v = 0L
        while (true) {
            val b = rc()
            v = v or ((b and 0x7F).toLong() shl shift)
            if (b and 0x80 == 0) return v
            shift += 7
            if (shift > 63) throw IllegalStateException(Tr("Geçersiz MC"))
        }
    }

    /** İşaretli modüler karakter. */
    fun smc(): Long {
        var shift = 0; var v = 0L
        while (true) {
            val b = rc()
            if (b and 0x80 != 0) {
                v = v or ((b and 0x7F).toLong() shl shift); shift += 7
                if (shift > 63) throw IllegalStateException(Tr("Geçersiz MC"))
            } else {
                v = v or ((b and 0x3F).toLong() shl shift)
                return if (b and 0x40 != 0) -v else v
            }
        }
    }

    /** MS: modüler short (nesne boyutu). */
    fun ms(): Int {
        var shift = 0; var v = 0
        while (true) {
            val b1 = rc(); val b2 = rc()
            v = v or (b1 shl shift); shift += 8
            v = v or ((b2 and 0x7F) shl shift); shift += 7
            if (b2 and 0x80 == 0) return v
            if (shift > 30) throw IllegalStateException(Tr("Geçersiz MS"))
        }
    }

    /** Tutamaç (handle) referansı. */
    fun handle(ref: Long = 0): Long {
        val form = rc()
        val code = form ushr 4
        val n = form and 0x0F
        fun raw(): Long { var v = 0L; repeat(n) { v = (v shl 8) or rc().toLong() }; return v }
        return when (code) {
            in 0..5 -> raw()
            6 -> ref + 1
            8 -> ref - 1
            0xA -> ref + raw()
            0xC -> ref - raw()
            else -> throw IllegalStateException(Tr("Geçersiz tutamaç kodu {0}", code))
        }
    }

    fun tv(cs: Charset): String {
        val n = bs()
        if (n <= 0) return ""
        if (n > 65535) throw IllegalStateException(Tr("Geçersiz metin"))
        val b = ByteArray(n) { rc().toByte() }
        val t = String(b, cs).replace("\u0000", "")
        // kod sayfasında olmayan karakterler AutoCAD'de \U+XXXX olarak saklanır
        return if (t.contains("\\U+")) UNI_ESC.replace(t) { m -> m.groupValues[1].toInt(16).toChar().toString() } else t
    }

    fun skipBytes(n: Int) { pos += n.toLong() * 8 }

    /** BLL: 3 bitlik uzunluk + o kadar bayt (küçük uçlu). */
    fun bll(): Long { val n = bits(3); var v = 0L; for (i in 0 until n) v = v or (rc().toLong() shl (8 * i)); return v }

    /** R2007+ metin: BS karakter sayısı, UTF-16LE. */
    fun tvU(): String {
        val n = bs()
        if (n <= 0) return ""
        val b = ByteArray(n * 2) { rc().toByte() }
        return String(b, Charsets.UTF_16LE).replace("\u0000", "")
    }

    fun rsU(): Int { val a = rc(); val b = rc(); return (b shl 8) or a }
}

/** Nesne verisi parça parça: [slice] istenen baytları yeni bir diziye verir (bölüm sonunda kısalır). */
internal interface ObjSlices {
    val size: Long
    fun slice(off: Long, len: Int): ByteArray
}

/** Belleğe eşlenmiş dosyadan parçalar (3d: dosya Java yığınına kopyalanmaz). */
internal class MappedSlices(private val b: java.nio.ByteBuffer) : ObjSlices {
    override val size = b.capacity().toLong()
    override fun slice(off: Long, len: Int): ByteArray {
        val n = minOf(len.toLong(), size - off).coerceAtLeast(0L).toInt()
        val out = ByteArray(n); if (n == 0) return out
        val d = b.duplicate(); d.position(off.toInt()); d.get(out, 0, n); return out
    }
}

/** DWG dosyasını okuyup DXF metnine çeviren okuyucu. */
class DwgReader(private val data: ByteArray) {
    /** Dosyanın tamamı belleğe eşlenmiş (R13–R2000 büyük dosya); [data] yalnız dosya başı. */
    private var fileMap: MappedSlices? = null

    val versionCode: String = String(data, 0, min(6, data.size), Charsets.ISO_8859_1)
    private val ver: Int = when (versionCode) {
        "AC1012" -> 1012; "AC1014" -> 1014; "AC1015" -> 1015
        "AC1018" -> 1018; "AC1021" -> 1021; "AC1024" -> 1024; "AC1027" -> 1027; "AC1032" -> 1032
        else -> 0
    }
    private val r1314 get() = ver in 1012..1014
    private val r2000 get() = ver >= 1015
    private val r2004 get() = ver >= 1018
    private val r2007 get() = ver >= 1021
    private val r2010 get() = ver >= 1024
    private val r2013 get() = ver >= 1027
    private val r2018 get() = ver >= 1032
    private var obj: ByteArray = data            // nesne verisinin bulunduğu tampon
    /** Büyük dosyada nesne bölümü sayfa sayfa (bkz. [Container18.pagedOver]); yoksa [obj] bütün bölümdür. */
    private var paged: ObjSlices? = null
    /** Sınama için: sayfalı okumanın eşiği (null: varsayılan 96 MB). */
    internal var pagedOver: Long? = null
    private var cs: Charset = Charsets.ISO_8859_1

    // ---------------------------------------------------------------- nesne modelleri
    private class Common {
        var handle = 0L; var type = 0; var entMode = 2; var owner = 0L
        var prev = 0L; var next = 0L; var noLinks = true
        var color = 256; var trueColor: Int? = null; var layer = 0L; var invisible = false
        var xdic = 0L               // uzantı sözlüğü (XCLIP: ACAD_FILTER → SPATIAL)
        var lw = -1                 // çizgi kalınlığı (1/100 mm; −1 katmandan, −2 bloktan, −3 varsayılan)
        var ltFlag = 0; var ltype = 0L; var ltScale = 1.0   // çizgi tipi: 0 katmandan, 1 bloktan, 2 sürekli, 3 tutamaç
    }
    /** Sözlük: ad → nesne tutamacı. */
    private class Dict(val names: List<String>, val items: List<Long>)
    /** XCLIP sınırı (SPATIAL_FILTER). */
    private class SpFilter(val pts: List<DoubleArray>, val normal: DoubleArray, val origin: DoubleArray, val display: Int,
                           val front: Double?, val back: Double?, val inv: DoubleArray, val clip: DoubleArray)
    private class Layer(val name: String, val color: Int, val off: Boolean, val frozen: Boolean, val trueColor: Int? = null,
                        val ltype: Long = 0L, val lw: Int = -3, val locked: Boolean = false)
    /** Çizgi tipi (LTYPE): ad, açıklama, desen uzunluğu, kesikler (+ çizgi, − boşluk, 0 nokta). */
    private class LType(val name: String, val desc: String, val total: Double, val dashes: DoubleArray,
                        /** karmaşık öğe (yazı / şekil): bayrak 74, şekil no 75, ölçek 46, dönüş 50 (rad), kaçıklık 44/45, yazı 9 */
                        val flags: IntArray = IntArray(dashes.size), val shape: IntArray = IntArray(dashes.size),
                        val scale: DoubleArray = DoubleArray(dashes.size), val rot: DoubleArray = DoubleArray(dashes.size),
                        val dx: DoubleArray = DoubleArray(dashes.size), val dy: DoubleArray = DoubleArray(dashes.size),
                        val text: Array<String?> = arrayOfNulls(dashes.size))
    private val ltypes = LinkedHashMap<Long, LType>()
    private class BlockHdr(val handle: Long, val name: String, val base: DoubleArray, val xref: Boolean, val anon: Boolean)
    private class Ent(val c: Common, val kind: String) {
        /** grup kodları ve değerleri: ondalık sayı dizide (kutulanmadan), metin ayrı (büyük çizimde ~200 MB az bellek) */
        var codes = CodeList()
        var blockRef = 0L          // INSERT/DIMENSION
        var styleRef = 0L          // TEXT/MTEXT/ATTRIB: yazı stili
        var flags = 0
        /** seyrek alanlar (köşe, çoklu çizgi, blok, tarama, OLE): çoğu nesnede (LINE, ARC…) hiç ayrılmaz */
        private var x: Extra? = null
        private fun ex() = x ?: Extra().also { x = it }
        var firstVertex: Long get() = x?.firstVertex ?: 0L; set(v) { ex().firstVertex = v }
        var lastVertex: Long get() = x?.lastVertex ?: 0L; set(v) { ex().lastVertex = v }
        var elevation: Double get() = x?.elevation ?: 0.0; set(v) { ex().elevation = v }
        var normalZ: Double get() = x?.normalZ ?: 1.0; set(v) { ex().normalZ = v }
        var normalX: Double get() = x?.normalX ?: 0.0; set(v) { ex().normalX = v }   // eğik normal (kopyalanmış bloklar): 210 / 220
        var normalY: Double get() = x?.normalY ?: 0.0; set(v) { ex().normalY = v }
        var vx: Double get() = x?.vx ?: 0.0; set(v) { ex().vx = v }                  // VERTEX
        var vy: Double get() = x?.vy ?: 0.0; set(v) { ex().vy = v }
        var vz: Double get() = x?.vz ?: 0.0; set(v) { ex().vz = v }                  // VERTEX_3D kotu
        var bulge: Double get() = x?.bulge ?: 0.0; set(v) { ex().bulge = v }
        var vflags: Int get() = x?.vflags ?: 0; set(v) { ex().vflags = v }
        var name: String get() = x?.name ?: ""; set(v) { ex().name = v }              // BLOCK entity
        var hatchPaths: List<Pair<List<DoubleArray>, Boolean>>? get() = x?.hatchPaths; set(v) { if (v != null || x != null) ex().hatchPaths = v }   // noktalar (x,y,bulge), kapalı
        var owned: List<Long>? get() = x?.owned; set(v) { if (v != null || x != null) ex().owned = v }      // R2004+: POLYLINE köşe tutamaçları
        var solidFill: Boolean get() = x?.solidFill ?: false; set(v) { ex().solidFill = v }               // HATCH: düz dolgu
        var hatchLines: List<DoubleArray>? get() = x?.hatchLines; set(v) { if (v != null || x != null) ex().hatchLines = v }   // HATCH desen çizgileri
        var gradient: Int? get() = x?.gradient; set(v) { if (v != null || x != null) ex().gradient = v }  // HATCH gradyan dolgu: ilk renk (RGB)
        var ole: ByteArray? get() = x?.ole; set(v) { if (v != null || x != null) ex().ole = v }
        var hatchName: String get() = x?.hatchName ?: ""; set(v) { ex().hatchName = v }
        var hatchFlags: IntArray? get() = x?.hatchFlags; set(v) { if (v != null || x != null) ex().hatchFlags = v }
        var hatchAngle: Double get() = x?.hatchAngle ?: 0.0; set(v) { ex().hatchAngle = v }
        var hatchScale: Double get() = x?.hatchScale ?: 1.0; set(v) { ex().hatchScale = v }
        var hatchStyle: Int get() = x?.hatchStyle ?: 0; set(v) { ex().hatchStyle = v }
        var hatchType: Int get() = x?.hatchType ?: 1; set(v) { ex().hatchType = v }           // OLE2FRAME ikili verisi (Excel tablosu vb.)
        fun add(code: Int, v: Any) { if (v is Double) codes.addNum(code, v) else codes.addStr(code, fmt(v)) }
        /** yazıldıktan sonra belleği bırakır */
        fun release() { codes = CodeList.EMPTY; hatchPaths = null; hatchLines = null; ole = null }
    }

    private val layers = HashMap<Long, Layer>()
    private val blocks = HashMap<Long, BlockHdr>()
    private val blockEntName = HashMap<Long, String>()  // BLOCK_HEADER -> BLOCK varlığındaki ad
    private val ents = LinkedHashMap<Long, Ent>()
    private val classes = HashMap<Int, String>()
    var readErrors = 0; private set
    /** Okuma ilerlemesi (0..1); iptal için bir istisna fırlatabilir. */
    var progress: ((Float) -> Unit)? = null
    /** Tarama sınırları çizilsin mi (karşılaştırma testlerinde kapatılır). */
    var includeHatch = true
    /** Görüntüleme: tarama sınırları ayrıca çizgi olarak yazılır. Düzenleme (CAD modeli) için kapatılır. */
    var hatchOutlines = true
    /** Düzenleme: INSERT öznitelikleri ATTRIB (etiketli) olarak yazılır; görüntülemede düz yazı. */
    var attribs = false
    /**
     * Görüntüleme: hiçbir yerden kullanılmayan blok tanımlarının içi okunmaz (ör. ideCAD çıktısında 31 bin bloğun 147'si
     * kullanılıyor; okuma belleği 1 GB'tan çok azalır). Düzenlemede kapalı: kaydederken bloklar korunsun.
     */
    var skipUnusedBlocks = false
    var skippedBlockEnts = 0; private set
    /**
     * Dizinli (tembel) okuma — büyük çizim motoru: nesneler okunurken yalnız yeri ve sahibi saklanır (nesne başına
     * ~26 bayt), içerik yazılırken bir kez daha okunup hemen bırakılır. 181 MB'lık DWG'de okuyucu belleği ~1,5 GB'tan
     * ~100 MB'a iner. Çıktı aynıdır (bkz. testler).
     */
    var lazy = false
    private var indexing = false
    private val ixKinds = ArrayList<String>(); private val ixKindId = HashMap<String, Int>()
    private var ixN = 0
    private var ixH = LongPack(); private var ixOff = LongPack(); private var ixOwner = LongPack()
    private var ixMode = ByteArray(0); private var ixKind = ByteArray(0)
    private val ixClipX = LinkedHashSet<Long>()
    private var curOff = 0L
    private fun ixAdd(c: Common, kind: String) {
        if (ixN == ixMode.size) { val n = maxOf(1024, ixN + ixN / 2); ixH.grow(n); ixOff.grow(n); ixOwner.grow(n); ixMode = ixMode.copyOf(n); ixKind = ixKind.copyOf(n) }
        val k = ixKindId.getOrPut(kind) { ixKinds.add(kind); ixKinds.size - 1 }
        ixH[ixN] = c.handle; ixOff[ixN] = curOff; ixOwner[ixN] = c.owner; ixMode[ixN] = c.entMode.toByte(); ixKind[ixN] = k.toByte(); ixN++
    }
    /** Dizindeki i. nesneyi yeniden okur (ents'e yazmadan döndürür). */
    private fun decodeAt(i: Int): Ent? {
        val h = ixH[i]; val off = ixOff[i]
        val pg = paged
        try {
            if (pg != null) {
                if (off < 0 || off >= pg.size) return null
                val head = pg.slice(off, 24)
                val r = BitReader(head, 0)
                val size = r.ms(); if (size <= 0) return null
                if (r2010) r.mc()
                val hdr = r.pos / 8
                obj = pg.slice(off, (hdr + size + 2).toInt())
                readObject(h, 0)
            } else readObject(h, off)
        } catch (e: Exception) { readErrors++; return null }
        return ents.remove(h)
    }
    /** okunmayan (hiç kullanılmayan) blok tanımı sayısı */
    var skippedBlocks = 0; private set
    private var scanOnly = false
    private var scanErr = 0
    /** ön tarama: (sahip anahtarı, blok) — sahip anahtarı: model −2, kâğıt −1, yoksa sahip blok tutamacı */
    private val scanRefs = ArrayList<LongArray>()
    private var reachable: HashSet<Long>? = null
    var objectCount = 0; private set
    /** Test: okunamayan / tanınmayan nesneler. */
    internal var debugObj: ((Long, String, Throwable?) -> Unit)? = null
    internal var debugAll = false

    // ---------------------------------------------------------------- dosya yapısı

    private class Section(val seeker: Long, val size: Long)

    /** DXF metni (önbellek ve testler için). */
    fun toDxf(): String { val o = DxfOut.Text(); write(o); return o.toString() }

    /** DXF kayıtlarını doğrudan [out]'a yazar (metne çevirmeden; ayrıştırıcı kayıtları doğrudan alır). */
    /** Deneme: OLE nesnelerinin verisi. */
    internal fun oleBlobs(): List<ByteArray> { read(); return ents.values.mapNotNull { it.ole } }

    fun write(out: DxfOut) {
        read()
        this.out = out
        buildDxf()
    }

    private var out: DxfOut = DxfOut.Text()
    private var readDone = false

    private fun read() {
        if (readDone) return
        readDone = true
        if (ver == 0) throw DwgUnsupportedException(Tr("Tanınmayan DWG sürümü: {0}", versionCode))
        val r = BitReader(data, 0x13L * 8)
        cs = codePage(r.rs())
        val map: ObjMap
        if (ver <= 1015) {
            r.pos = 0x15L * 8
            val n = r.rl()
            val sections = HashMap<Int, Section>()
            for (i in 0 until n) {
                val num = r.rc(); val seek = r.rl().toLong() and 0xFFFFFFFFL; val size = r.rl().toLong() and 0xFFFFFFFFL
                sections[num] = Section(seek, size)
            }
            val fm = fileMap
            if (fm != null) {
                // eşlenmiş dosya: bölümler kendi baytlarıyla (konumlar bölüm başına göre), nesneler tek tek
                fun sec(s: Section) = fm.slice(s.seeker, (s.size + 4096).coerceAtMost(Int.MAX_VALUE.toLong()).toInt())
                sections[1]?.let { readClasses(BitReader(sec(it), 16L * 8)) }
                sections[0]?.let { runCatching { readHeader(BitReader(sec(it), 16L * 8)) }.onFailure { headerErr = it.toString() } }
                map = readObjectMap(sec(sections[2] ?: throw IllegalStateException(Tr("Nesne haritası yok"))), 0)
                paged = fm; obj = ByteArray(0)
            } else {
            sections[1]?.let { readClasses(BitReader(data, (it.seeker + 16) * 8)) }
            sections[0]?.let { runCatching { readHeader(BitReader(data, (it.seeker + 16) * 8)) }.onFailure { headerErr = it.toString() } }
            map = readObjectMap(data, sections[2]?.seeker ?: throw IllegalStateException(Tr("Nesne haritası yok")))
            }
        } else {
            val c18 = if (ver == 1021) null else Container18(data).also { c -> pagedOver?.let { c.pagedOver = it } }
            val secs = c18?.sections() ?: Container21(data).sections()
            secs["AcDb:Classes"]?.let { readClasses(BitReader(it, 16L * 8)) }
            secs["AcDb:Header"]?.let { runCatching { readHeader(BitReader(it, 16L * 8)) }.onFailure { headerErr = it.toString() } }
            map = readObjectMap(secs["AcDb:Handles"] ?: throw IllegalStateException(Tr("Nesne haritası yok")), 0)
            paged = c18?.paged
            if (paged == null) obj = secs["AcDb:AcDbObjects"] ?: throw IllegalStateException(Tr("Nesne bölümü yok"))
        }
        val pg = paged
        if (skipUnusedBlocks) runCatching { scanReachable(map, pg) }.onFailure { reachable = null }
        indexing = lazy
        for (mi in 0 until map.size) { val h = map.h[mi]; val off = map.off[mi]
            curOff = off
            objectCount++
            if (objectCount and 1023 == 0) { MemGuard.check(); progress?.invoke(objectCount.toFloat() / map.size) }
            if (pg != null) {
                // büyük dosya: nesne yalnızca kendi baytlarıyla açılır; okunmayan türler (vekil, AEC…) hiç açılmaz
                try {
                    if (off < 0 || off >= pg.size) continue
                    val head = pg.slice(off, 24)
                    val r = BitReader(head, 0)
                    val size = r.ms(); if (size <= 0) continue
                    if (r2010) r.mc()
                    val hdr = r.pos / 8
                    val type = if (r2010) when (r.bb()) { 0 -> r.rc(); 1 -> 0x1F0 + r.rc(); else -> r.rs() and 0xFFFF } else r.bs()
                    if (typeName(type) == null) continue
                    obj = pg.slice(off, (hdr + size + 2).toInt())
                    readObject(h, 0)
                } catch (e: Exception) { readErrors++; debugObj?.invoke(h, Tr("HATA @{0} (sayfalı)", off), e) }
                continue
            }
            try { readObject(h, off) } catch (e: Exception) { readErrors++; debugObj?.invoke(h, "HATA @$off / ${obj.size}", e) }
        }
        indexing = false
        // tembel okumada nesne verisi yazarken yeniden gerekir
        if (lazy) return
        paged = null
        // nesne bölümü (açılmış hâli) artık gerekmez (okuyucular da tutmasın)
        obj = ByteArray(0)
        if (::o.isInitialized) { o = BitReader(obj, 0); hs = o; tx = o }
    }

    /** Nesne türü (baştaki birkaç bayttan), tam okumadan. */
    private fun peekKind(buf: ByteArray, off: Long): String? {
        if (off < 0 || off >= buf.size) return null
        val r = BitReader(buf, off * 8)
        val size = r.ms(); if (size <= 0) return null
        if (r2010) r.mc()
        val type = if (r2010) when (r.bb()) { 0 -> r.rc(); 1 -> 0x1F0 + r.rc(); else -> r.rs() and 0xFFFF } else r.bs()
        return typeName(type)
    }

    /** Ön tarama: yalnız blok başlıkları ve blok yerleşimleri okunur; model / kâğıt alanından ulaşılabilen bloklar bulunur. */
    private fun scanReachable(map: ObjMap, pg: ObjSlices?) {
        scanOnly = true; scanRefs.clear(); scanErr = 0
        try {
            for (mi in 0 until map.size) { val h = map.h[mi]; val off = map.off[mi]
                try {
                    if (pg != null) {
                        if (off < 0 || off >= pg.size) continue
                        val head = pg.slice(off, 24)
                        val k = peekKind(head, 0) ?: continue
                        if (k != "INSERT" && k != "MINSERT" && k != "DIMENSION" && k != "BLOCK_HEADER") continue
                        val r = BitReader(head, 0); val size = r.ms(); if (r2010) r.mc(); val hdr = r.pos / 8
                        obj = pg.slice(off, (hdr + size + 2).toInt())
                        readObject(h, 0)
                    } else {
                        val k = peekKind(obj, off) ?: continue
                        if (k != "INSERT" && k != "MINSERT" && k != "DIMENSION" && k != "BLOCK_HEADER") continue
                        readObject(h, off)
                    }
                } catch (e: Exception) { scanErr++ }
            }
        } finally { scanOnly = false }
        if (scanErr > 0) { reachable = null; scanRefs.clear(); return }
        val by = HashMap<Long, MutableList<Long>>()
        for (a in scanRefs) by.getOrPut(a[0]) { ArrayList() }.add(a[1])
        val seen = HashSet<Long>(); val st = ArrayDeque<Long>()
        fun push(b: Long) { if (b != 0L && seen.add(b)) st.addLast(b) }
        by[-2L]?.forEach { push(it) }; by[-1L]?.forEach { push(it) }
        for (b in blocks.values) { val up = b.name.uppercase(Locale.ROOT); if (up == "*MODEL_SPACE" || up.startsWith("*PAPER_SPACE")) push(b.handle) }
        while (st.isNotEmpty()) { val b = st.removeLast(); by[b]?.forEach { push(it) } }
        reachable = seen
        skippedBlocks = blocks.values.count { b -> val up = b.name.uppercase(Locale.ROOT); !b.xref && up != "*MODEL_SPACE" && !up.startsWith("*PAPER_SPACE") && b.handle !in seen }
        scanRefs.clear()
    }

    /** Çizim değişkenleri: yalnız çizgi tipi ölçeği (LTSCALE) ve PLINEGEN gerekir; sırası ODA belgesine göre. */
    var ltScaleHdr = 1.0; private set
    var plineGen = false; private set
    var headerErr: String? = null; private set
    var headerLts = Double.NaN; private set
    private fun readHeader(r: BitReader) {
        r.rl()                                                            // boyut
        val maint = data[0x0B].toInt() and 0xFF
        if (ver >= 1024 && maint > 3 || ver > 1027) r.rl()
        if (r2007) r.rl()                                                 // bit cinsinden boyut
        if (r2013) r.bll()
        repeat(4) { r.bd() }
        if (!r2007) repeat(4) { r.tv(cs) }                                // R2007+: metinler ayrı akışta
        r.bl(); r.bl()
        if (ver <= 1014) r.bs()
        if (ver <= 1015) r.handle()
        r.bit(); r.bit()                                                  // DIMASO, DIMSHO
        if (ver <= 1014) r.bit()
        val plg = r.bit()                                                 // PLINEGEN
        repeat(6) { r.bit() }                                             // ORTHO … LIMCHECK
        if (ver <= 1014) r.bit()
        if (r2004) r.bit()
        repeat(4) { r.bit() }                                             // USRTIMER, SKPOLY, ANGDIR, SPLFRAME
        if (ver <= 1014) { r.bit(); r.bit() }
        r.bit(); r.bit()                                                  // MIRRTEXT, WORLDVIEW
        if (ver <= 1014) r.bit()
        repeat(3) { r.bit() }                                             // TILEMODE, PLIMCHECK, VISRETAIN
        if (ver <= 1014) r.bit()
        r.bit(); r.bit(); r.bs()                                          // DISPSILH, PELLIPSE, PROXYGRAPHICS
        if (ver <= 1014) r.bs()
        repeat(5) { r.bs() }                                              // TREEDEPTH, LUNITS, LUPREC, AUNITS, AUPREC
        if (ver <= 1014) r.bs()
        r.bs()                                                            // ATTMODE
        if (ver <= 1014) r.bs()
        r.bs()                                                            // PDMODE
        if (ver <= 1014) r.bs()
        if (r2004) repeat(3) { r.bl() }
        repeat(5) { r.bs() }                                              // USERI1-5
        repeat(14) { r.bs() }                                             // SPLINESEGS … TEXTQLTY
        val lts = r.bd(); headerLts = lts
        if (lts.isFinite() && lts > 1e-9 && lts < 1e7) { ltScaleHdr = lts; plineGen = plg }
    }

    private fun readClasses(r: BitReader) {
        try {
            val startByte = r.pos / 8
            val size = r.rl().toLong() and 0xFFFFFFFFL
            val maint = data[0x0B].toInt() and 0xFF
            if (ver >= 1024 && maint > 3 || ver > 1027) r.rl()
            var tx = r
            var endBits = (startByte + 4 + size) * 8
            var r2007Text = false
            if (r2007) {
                val flagPos = r.pos + (r.rl().toLong() and 0xFFFFFFFFL) - 1
                val saved = r.pos
                val t = BitReader(r.buf, 0)
                val start = positionByFlag(t, flagPos)
                endBits = start
                r.pos = saved
                tx = t; r2007Text = true
                r.bl(); r.bit()
            }
            if (ver == 1018) { r.bs(); r.rc(); r.rc(); r.bit() }
            fun text() = if (r2007Text) tx.tvU() else r.tv(cs)
            while (if (r2007) r.pos < endBits else (r.pos + 7) / 8 < endBits / 8) {
                val num = r.bs()
                if (num < 500) break
                r.bs()
                text(); text()
                val dxf = text()
                r.bit(); r.bs()
                if (r2004) { r.bl(); r.bl(); r.bl(); r.bl(); r.bl() }
                classes[num] = dxf.uppercase(Locale.ROOT)
            }
        } catch (_: Exception) {}
    }

    /** R2007+ metin akışı konumu: sondaki bayrak bitine göre. Boşsa -1. */
    private fun positionByFlag(t: BitReader, flagPos: Long): Long {
        t.pos = flagPos
        if (!t.bit()) return -1
        var length = flagPos - 16
        t.pos = length
        var size = t.rsU().toLong()
        if (size and 0x8000L != 0L) {
            length -= 16
            t.pos = length
            size = size and 0x7FFFL
            size += t.rsU().toLong() shl 15
        }
        val start = length - size
        t.pos = start
        return start
    }

    /** Nesne haritası: tutamaç → dosya konumu (iki düz dizi; nesne başına 16 bayt, kutulu çiftlerde ~70 bayttı). */
    internal class ObjMap { var h = LongArray(1024); var off = LongArray(1024); var size = 0
        fun add(a: Long, b: Long) { if (size == h.size) { h = h.copyOf(size * 2); off = off.copyOf(size * 2) }; h[size] = a; off[size] = b; size++ } }

    private fun readObjectMap(buf: ByteArray, start: Long): ObjMap {
        val out = ObjMap()
        var p = start
        while (p + 2 <= buf.size) {
            val size = ((buf[p.toInt()].toInt() and 0xFF) shl 8) or (buf[p.toInt() + 1].toInt() and 0xFF)
            if (size <= 2) break
            val r = BitReader(buf, (p + 2) * 8)
            val last = p + 2 + min(size - 2, 2032)
            var h = 0L; var loc = 0L
            while (r.pos / 8 < last) {
                val dh = r.mc()
                h += dh
                loc += r.smc()
                if (dh > 0) out.add(h, loc)
            }
            p += size.toLong() + 2
        }
        return out
    }

    // ---------------------------------------------------------------- nesneler

    private lateinit var o: BitReader     // nesne verisi
    private lateinit var hs: BitReader    // tutamaç akışı
    private lateinit var tx: BitReader    // metin akışı (R2007+)
    private var txEmpty = false
    private var objStart = 0L

    /** Değişken metin: R2007+ ayrı UTF-16 akışından, öncesinde kod sayfasıyla. */
    private fun tv(): String = if (r2007) { if (txEmpty) "" else tx.tvU() } else o.tv(cs)

    private fun typeName(t: Int): String? = when (t) {
        1 -> "TEXT"; 2 -> "ATTRIB"; 3 -> "ATTDEF"; 4 -> "BLOCK"; 5 -> "ENDBLK"; 6 -> "SEQEND"
        7 -> "INSERT"; 8 -> "MINSERT"; 10 -> "VERTEX_2D"; 11 -> "VERTEX_3D"; 15 -> "POLYLINE_2D"; 16 -> "POLYLINE_3D"
        12 -> "VERTEX_MESH"; 13 -> "VERTEX_PFACE"; 14 -> "VERTEX_PFACE_FACE"; 29 -> "POLYLINE_PFACE"; 30 -> "POLYLINE_MESH"
        17 -> "ARC"; 18 -> "CIRCLE"; 19 -> "LINE"; in 20..26 -> "DIMENSION"; 27 -> "POINT"; 28 -> "3DFACE"
        31 -> "SOLID"; 32 -> "TRACE"; 74 -> "OLE2FRAME"; 35 -> "ELLIPSE"; 36 -> "SPLINE"; 44 -> "MTEXT"; 45 -> "LEADER"
        42 -> "DICTIONARY"; 49 -> "BLOCK_HEADER"; 51 -> "LAYER"; 53 -> "STYLE"; 57 -> "LTYPE"; 77 -> "LWPOLYLINE"; 78 -> "HATCH"
        else -> if (t >= 500) when (classes[t]) {
            "LWPOLYLINE", "LWPLINE" -> "LWPOLYLINE"; "HATCH" -> "HATCH"; "SPATIAL_FILTER" -> "SPATIAL_FILTER"
            "ACDBDICTIONARYWDFLT" -> "DICTIONARY"
            // AutoCAD tablosu (koordinat listesi vb.): blok yerleşimi gibi başlar; görüntüsü adsız *T bloğunda
            "ACAD_TABLE" -> "INSERT"
            else -> null
        } else null
    }

    private fun readObject(handle: Long, offset: Long) {
        if (offset < 0 || offset >= obj.size) return
        val r = BitReader(obj, offset * 8)
        val size = r.ms()
        if (size <= 0) return
        var handleSize = 0L
        if (r2010) handleSize = r.mc()
        objStart = r.pos
        o = BitReader(obj, objStart)
        hs = BitReader(obj, 0)
        tx = o; txEmpty = false
        if (r2010) {
            val hPos = objStart + size.toLong() * 8 - handleSize
            hs.pos = hPos
            tx = BitReader(obj, 0)
            txEmpty = positionByFlag(tx, hPos - 1) < 0
        }
        val type = if (r2010) when (o.bb()) { 0 -> o.rc(); 1 -> 0x1F0 + o.rc(); else -> o.rs() and 0xFFFF } else o.bs()
        val kind = typeName(type) ?: run { debugObj?.invoke(handle, Tr("tür {0} {1}", type, (classes[type])), null); return }
        if (debugAll) debugObj?.invoke(handle, "OK $kind", null)
        when (kind) {
            "LAYER" -> readLayer()
            "STYLE" -> runCatching { readStyle() }
            "LTYPE" -> runCatching { readLType() }
            "BLOCK_HEADER" -> readBlockHeader()
            "DICTIONARY" -> readDictionary()
            "SPATIAL_FILTER" -> readSpatialFilter()
            else -> readEntity(kind, type)
        }
    }

    /** R2000: RL (tutamaç akışının başlangıcı), tutamaç, EED. */
    private fun commonData(c: Common) {
        if (ver in 1015..1021) {
            val rl = o.rl().toLong() and 0xFFFFFFFFL
            hs.pos = objStart + rl
            if (ver == 1021) { tx = BitReader(obj, 0); txEmpty = positionByFlag(tx, objStart + rl - 1) < 0 }
        }
        c.handle = o.handle()
        var size = o.bs()
        while (size != 0) {
            o.handle()
            o.skipBytes(size)
            size = o.bs()
        }
    }

    private fun nonEntityCommon(c: Common) {
        commonData(c)
        if (r1314) hs.pos = objStart + (o.rl().toLong() and 0xFFFFFFFFL)
        c.owner = hs.handle(c.handle)
        c.xdic = reactorsAndXdic()
    }

    /** Reaktörler ve uzantı sözlüğü; sözlük tutamacını döndürür (yoksa 0). */
    private fun reactorsAndXdic(): Long {
        val nr = o.bl(); if (nr < 0 || nr > 100000) throw IllegalStateException(Tr("reaktör")); repeat(nr) { hs.handle() }
        val noXdic = r2004 && o.bit()
        val x = if (!noXdic) hs.handle() else 0L
        if (r2013) o.bit()        // DS ikili veri bayrağı
        return x
    }

    private fun lwIndex(i: Int): Int = when (i) { 29 -> -1; 30 -> -2; 31 -> -3; in 0..23 -> Lineweight.VALUES[i]; else -> -1 }

    private fun entityCommon(c: Common) {
        commonData(c)
        if (o.bit()) { val n = if (r2010) o.bll() else (o.rl().toLong() and 0xFFFFFFFFL); o.pos += n * 8 }   // grafik
        if (r1314) hs.pos = objStart + (o.rl().toLong() and 0xFFFFFFFFL)
        c.entMode = o.bb()
        if (c.entMode == 0) c.owner = hs.handle(c.handle)
        c.xdic = reactorsAndXdic()
        if (r1314) {
            c.layer = hs.handle()
            if (!o.bit()) hs.handle()
        }
        if (!r2004) {
            c.noLinks = o.bit()
            if (!c.noLinks) { c.prev = hs.handle(c.handle); c.next = hs.handle(c.handle) }
        }
        if (r2004) {
            val v = o.bs()
            var book = false
            if (v == 0) c.color = 0
            else {
                val fl = v and 0xFF00
                when {
                    fl and 0x4000 != 0 -> { c.color = 0; book = true }
                    fl and 0x8000 != 0 -> { val rgb = o.bl(); c.color = 256; c.trueColor = rgb and 0xFFFFFF }
                    else -> c.color = v and 0xFFF
                }
                if (fl and 0x2000 != 0) o.bl()                      // saydamlık
            }
            if (book) hs.handle()
        } else c.color = o.bs()
        c.ltScale = o.bd()        // çizgi tipi ölçeği
        if (!r2000) { c.invisible = o.bs() and 1 == 1; return }
        c.layer = hs.handle()
        c.ltFlag = o.bb(); if (c.ltFlag == 3) c.ltype = hs.handle()   // çizgi tipi
        if (r2007) { if (o.bb() == 3) hs.handle(); o.rc() }         // malzeme, gölge
        if (o.bb() == 3) hs.handle()                                // çizim stili
        if (r2010) { repeat(3) { if (o.bit()) hs.handle() } }       // görsel stiller
        c.invisible = o.bs() and 1 == 1
        c.lw = lwIndex(o.rc())    // çizgi kalınlığı
    }

    /** CMC renk: (ACI, gerçek renk ya da null). */
    private fun cmColor(): Pair<Int, Int?> {
        val idx = o.bs()
        if (!r2004) return idx to null
        val rgb = o.bl()
        val id = o.rc()
        if (id and 1 != 0) tv()
        if (id and 2 != 0) tv()
        return when {
            rgb.toLong() and 0xFFFFFFFFL == 0xC0000000L -> 256 to null
            rgb and 0x01000000 != 0 -> (rgb and 0xFF) to null
            else -> 7 to (rgb and 0xFFFFFF)
        }
    }

    private fun xrefDep() { if (r2007) o.bs() else { o.bit(); o.bs(); o.bit() } }

    private fun readLayer() {
        val c = Common()
        nonEntityCommon(c)
        val name = tv()
        xrefDep()
        var frozen = false; var off = false; var locked = false; var lw = -3
        if (r1314) { frozen = o.bit(); off = o.bit(); o.bit(); locked = o.bit() }
        else { val f = o.bs(); frozen = f and 1 != 0; off = f and 2 != 0; locked = f and 8 != 0; lw = lwIndex((f and 0x3E0) shr 5) }
        val (color, tc) = cmColor()
        val aci = abs(color).let { if (it == 0 || it > 255) 7 else it }
        // tutamaçlar: dış başvuru bloğu, (R2000+) çizim stili, (R2007+) malzeme, çizgi tipi
        val lt = runCatching { hs.handle(); if (r2000) hs.handle(); if (r2007) hs.handle(); hs.handle() }.getOrDefault(0L)
        layers[c.handle] = Layer(name, aci, off || color < 0, frozen, tc, lt, lw, locked)
    }

    /** Yazı stili (STYLE tablosu): ad, yazı tipi dosyası (arial.ttf, romans.shx…), genişlik, eğiklik. */
    private class TStyle(val name: String, val shape: Boolean, val vertical: Boolean, val height: Double, val width: Double, val oblique: Double,
                         val gen: Int, val font: String, val bigFont: String)
    private val styles = LinkedHashMap<Long, TStyle>()

    private fun readStyle() {
        val c = Common()
        nonEntityCommon(c)
        val name = tv()
        xrefDep()
        val shape = o.bit(); val vertical = o.bit()
        val h = o.bd(); val w = o.bd(); val obl = o.bd()
        val gen = o.rc()
        o.bd()
        val font = tv(); val big = tv()
        if (name.isNotEmpty()) styles[c.handle] = TStyle(name, shape, vertical, h, w, obl, gen, font, big)
    }

    private fun readLType() {
        val c = Common()
        nonEntityCommon(c)
        val name = tv()
        xrefDep()
        val desc = tv()
        val total = o.bd()
        o.rc()
        val n = o.rc()
        var text = false
        val d = DoubleArray(n); val fl = IntArray(n); val sh = IntArray(n); val sc = DoubleArray(n); val ro = DoubleArray(n)
        val dx = DoubleArray(n); val dy = DoubleArray(n); val tx = arrayOfNulls<String>(n)
        for (i in 0 until n) {
            d[i] = o.bd(); sh[i] = o.bs(); dx[i] = o.rd(); dy[i] = o.rd(); sc[i] = o.bd(); ro[i] = o.bd()
            fl[i] = o.bs(); if (fl[i] and 2 != 0) text = true
        }
        // yazılar: R13–R2004 her zaman 256 bayt, R2007+ yazı varsa 512 bayt (UTF-16); öğenin şekil no'su bayt kaydırmasıdır
        runCatching {
            val area = if (!r2007) ByteArray(256) { o.rc().toByte() } else if (text) ByteArray(512) { o.rc().toByte() } else null
            if (area != null) for (i in 0 until n) if (fl[i] and 2 != 0) {
                val off = sh[i]; if (off < 0 || off >= area.size) continue
                tx[i] = if (r2007) {
                    val sb = StringBuilder(); var k = off
                    while (k + 1 < area.size) { val ch = (area[k].toInt() and 0xFF) or ((area[k + 1].toInt() and 0xFF) shl 8); if (ch == 0) break; sb.append(ch.toChar()); k += 2 }
                    sb.toString()
                } else {
                    var e = off; while (e < area.size && area[e] != 0.toByte()) e++
                    String(area, off, e - off, cs)
                }
                sh[i] = 0
            }
        }
        if (name.isNotEmpty() && !name.equals("ByLayer", true) && !name.equals("ByBlock", true) && !name.equals("Continuous", true))
            ltypes[c.handle] = LType(name, desc, total, d, fl, sh, sc, ro, dx, dy, tx)
    }
    private fun ltName(h: Long): String? = ltypes[h]?.name

    /** Nesnenin yazı stili adı (yoksa null). */
    private fun styleName(h: Long): String? = styles[h]?.name

    private val dicts = HashMap<Long, Dict>()
    private val filters = HashMap<Long, SpFilter>()

    private fun readDictionary() {
        val c = Common()
        nonEntityCommon(c)
        val n = o.bl()
        if (n < 0 || n > 1_000_000) throw IllegalStateException("DICTIONARY")
        if (r1314) o.rc() else { o.bs(); o.rc() }
        val names = List(n) { tv() }
        val items = List(n) { hs.handle() }
        dicts[c.handle] = Dict(names, items)
    }

    private fun readSpatialFilter() {
        val c = Common()
        nonEntityCommon(c)
        val n = o.bs()
        if (n < 0 || n > 100000) throw IllegalStateException("SPATIAL_FILTER")
        val pts = List(n) { o.p2rd() }
        val normal = o.p3bd(); val origin = o.p3bd()
        val display = o.bs()
        val front = if (o.bs() == 1) o.bd() else null
        val back = if (o.bs() == 1) o.bd() else null
        val inv = DoubleArray(12) { o.bd() }
        val clip = DoubleArray(12) { o.bd() }
        filters[c.handle] = SpFilter(pts, normal, origin, display, front, back, inv, clip)
    }

    /** INSERT'in XCLIP sınırı: uzantı sözlüğü → ACAD_FILTER → SPATIAL. */
    private fun clipOf(xdic: Long): Long? {
        val d = dicts[xdic] ?: return null
        val f = d.names.indexOfFirst { it.equals("ACAD_FILTER", true) }.takeIf { it >= 0 }?.let { dicts[d.items[it]] } ?: return null
        val h = f.names.indexOfFirst { it.equals("SPATIAL", true) }.takeIf { it >= 0 }?.let { f.items[it] } ?: return null
        return h.takeIf { filters.containsKey(it) }
    }

    /** Teşhis: XCLIP'li INSERT sayısı. */
    fun clippedInserts(): Int = ents.values.count { (it.kind == "INSERT" || it.kind == "MINSERT") && clipOf(it.c.xdic) != null }

    private fun readBlockHeader() {
        val c = Common()
        nonEntityCommon(c)
        val name = tv()
        xrefDep()
        val anon = o.bit(); o.bit()
        val xref = o.bit(); val overlay = o.bit()
        if (r2000) o.bit()
        if (r2004 && !xref && !overlay) o.bl()
        val base = o.p3bd()
        blocks[c.handle] = BlockHdr(c.handle, name, base, xref || overlay, anon)
    }

    private fun readEntity(kind: String, type: Int) {
        val c = Common(); c.type = type
        entityCommon(c)
        // kullanılmayan bloğun içi: hiç saklanma
        reachable?.let { rs -> if (!scanOnly && c.entMode == 0 && blocks.containsKey(c.owner) && c.owner !in rs) { skippedBlockEnts++; return } }
        // dizinli okuma: yer + sahip; BLOCK varlığının adı hemen alınır (az sayıda)
        if (indexing && !scanOnly && kind != "BLOCK") {
            if (kind == "ENDBLK" || kind == "SEQEND") return
            ixAdd(c, kind)
            if ((kind == "INSERT" || kind == "MINSERT") && c.xdic != 0L) ixClipX.add(c.xdic)
            return
        }
        val e = Ent(c, kind)
        when (kind) {
            "LINE" -> {
                val p1: DoubleArray; val p2: DoubleArray
                if (r2000) {
                    val zZero = o.bit()
                    val x1 = o.rd(); val x2 = o.dd(x1); val y1 = o.rd(); val y2 = o.dd(y1)
                    var z1 = 0.0; var z2 = 0.0
                    if (!zZero) { z1 = o.rd(); z2 = o.dd(z1) }
                    p1 = doubleArrayOf(x1, y1, z1); p2 = doubleArrayOf(x2, y2, z2)
                } else { p1 = o.p3bd(); p2 = o.p3bd() }
                e.add(10, p1[0]); e.add(20, p1[1]); if (p1[2] != 0.0) e.add(30, p1[2])
                e.add(11, p2[0]); e.add(21, p2[1]); if (p2[2] != 0.0) e.add(31, p2[2])
            }
            "ARC", "CIRCLE" -> {
                val ctr = o.p3bd(); val rad = o.bd()
                thickness(); val n = extrusion()
                e.add(10, ctr[0]); e.add(20, ctr[1]); e.add(40, rad)
                if (kind == "ARC") { e.add(50, Math.toDegrees(o.bd())); e.add(51, Math.toDegrees(o.bd())) }
                addNormal(e, n, ctr[2])
            }
            "POINT" -> { val p = o.p3bd(); e.add(10, p[0]); e.add(20, p[1]); if (p[2] != 0.0) e.add(30, p[2]) }
            "TEXT", "ATTRIB", "ATTDEF" -> readText(e)
            "MTEXT" -> {
                val ins = o.p3bd(); o.p3bd(); val xdir = o.p3bd(); val rectW = o.bd()
                if (r2007) o.bd()
                val h = o.bd(); val attach = o.bs(); o.bs(); o.bd(); o.bd()
                val text = tv()
                var ls = 1.0
                if (r2000) { o.bs(); ls = o.bd(); o.bit() }
                if (rectW > 0) e.add(41, rectW)
                if (ls > 0.05 && ls < 20) e.add(44, ls)
                e.add(10, ins[0]); e.add(20, ins[1]); e.add(11, xdir[0]); e.add(21, xdir[1])
                e.add(40, h); e.add(71, attach); e.add(1, text.replace("\r\n", "\\P").replace("\n", "\\P"))
                e.styleRef = runCatching { hs.handle() }.getOrDefault(0L)
            }
            "LWPOLYLINE" -> readLwPolyline(e)
            "OLE2FRAME" -> {
                o.bs(); if (r2000) o.bs()
                val n = o.bl()
                if (n in 1..64_000_000) e.ole = ByteArray(n) { o.rc().toByte() }
            }
            "POLYLINE_2D" -> {
                e.flags = o.bs(); o.bs(); o.bd(); o.bd(); thickness(); e.elevation = o.bd()
                extrusion().let { n -> e.normalX = n[0]; e.normalY = n[1]; e.normalZ = n[2] }
                polylineVertices(e)
            }
            "POLYLINE_3D" -> {
                o.rc(); val closed = o.rc()
                e.flags = if (closed and 1 != 0) 1 else 0
                polylineVertices(e)
            }
            "VERTEX_2D" -> {
                e.vflags = o.rc(); val p = o.p3bd(); e.vx = p[0]; e.vy = p[1]
                val w = o.bd(); if (w >= 0) o.bd()
                e.bulge = o.bd()
            }
            "VERTEX_3D" -> { e.vflags = o.rc(); val p = o.p3bd(); e.vx = p[0]; e.vy = p[1]; e.vz = p[2] }
            // çok yüzlü ağ (polyface mesh): köşeler + yüzler (köşe sıra no'su 1'den; eksi: görünmez kenar)
            "POLYLINE_PFACE" -> { e.add(71, o.bs()); e.add(72, o.bs()); polylineVertices(e) }
            "POLYLINE_MESH" -> {
                e.flags = o.bs(); o.bs(); val m = o.bs(); val n = o.bs(); o.bs(); o.bs()
                e.add(71, m); e.add(72, n); polylineVertices(e)
            }
            "VERTEX_PFACE", "VERTEX_MESH" -> { e.vflags = o.rc(); val p = o.p3bd(); e.vx = p[0]; e.vy = p[1]; e.vz = p[2] }
            "VERTEX_PFACE_FACE" -> { e.vflags = 128; for (k in 0 until 4) e.add(71 + k, o.bs()) }
            "INSERT", "MINSERT" -> readInsert(e, kind == "MINSERT")
            "DIMENSION" -> { hs.handle(); e.blockRef = hs.handle() }
            "3DFACE" -> {
                val pts = ArrayList<DoubleArray>()
                if (r2000) {
                    val noFlags = o.bit(); val zZero = o.bit()
                    val x = o.rd(); val y = o.rd(); val z = if (zZero) 0.0 else o.rd()
                    var p = doubleArrayOf(x, y, z); pts.add(p)
                    repeat(3) { p = doubleArrayOf(o.dd(p[0]), o.dd(p[1]), o.dd(p[2])); pts.add(p) }
                    if (!noFlags) o.bs()
                } else { repeat(4) { pts.add(o.p3bd()) }; o.bs() }
                for (i in 0 until 4) { e.add(10 + i, pts[i][0]); e.add(20 + i, pts[i][1]); e.add(30 + i, pts[i][2]) }   // kot: arazi modeli
            }
            "SOLID", "TRACE" -> {
                thickness(); o.bd()
                val p = Array(4) { o.p2rd() }
                val n = extrusion()
                for (i in 0 until 4) { e.add(10 + i, p[i][0]); e.add(20 + i, p[i][1]) }
                addNormal(e, n, 0.0)
            }
            "ELLIPSE" -> {
                val ctr = o.p3bd(); val maj = o.p3bd(); o.p3bd()
                val ratio = o.bd(); val s = o.bd(); val en = o.bd()
                e.add(10, ctr[0]); e.add(20, ctr[1]); e.add(11, maj[0]); e.add(21, maj[1])
                e.add(40, ratio); e.add(41, s); e.add(42, en)
            }
            "SPLINE" -> readSpline(e)
            "HATCH" -> readHatch(e)
            "LEADER" -> {
                o.bit(); o.bs(); o.bs()
                val n = o.bl()
                if (n < 0 || n > 100000) throw IllegalStateException("LEADER")
                repeat(n) { val p = o.p3bd(); e.add(10, p[0]); e.add(20, p[1]) }
            }
            "BLOCK" -> e.name = tv()
            else -> {}
        }
        e.codes.trim()
        if (indexing && kind == "BLOCK") { if (e.name.isNotEmpty() && c.entMode == 0) blockEntName[c.owner] = e.name; return }
        if (scanOnly) { scanRefs.add(longArrayOf(when (c.entMode) { 2 -> -2L; 1 -> -1L; else -> c.owner }, e.blockRef)); return }
        ents[c.handle] = e
    }

    private fun polylineVertices(e: Ent) {
        if (r2004) { val n = o.bl(); if (n < 0 || n > 10_000_000) throw IllegalStateException("POLYLINE"); e.owned = List(n) { hs.handle() } }
        else { e.firstVertex = hs.handle(); e.lastVertex = hs.handle() }
    }

    private fun thickness() { if (r2000) { if (!o.bit()) o.bd() } else o.bd() }
    /** Normali ara DXF'e yazar: eğikse 210/220/230 + kot, tam ters ise yalnız 230. */
    private fun addNormal(e: Ent, n: DoubleArray, z: Double, zCode: Int = 30) {
        if (abs(n[0]) > 1e-9 || abs(n[1]) > 1e-9) {
            e.add(210, n[0]); e.add(220, n[1]); e.add(230, n[2]); if (z != 0.0) e.add(zCode, z)
        } else if (n[2] < 0) e.add(230, n[2])
    }

    private fun extrusion(): DoubleArray = if (r2000) { if (o.bit()) doubleArrayOf(0.0, 0.0, 1.0) else o.p3bd() } else o.p3bd()

    private fun readText(e: Ent) {
        var textN = doubleArrayOf(0.0, 0.0, 1.0)
        var elev = 0.0
        val ins: DoubleArray; var align: DoubleArray? = null
        var rot = 0.0; val h: Double; var ha = 0; var va = 0
        var obl = 0.0; var wf = 1.0
        val text: String
        if (r1314) {
            elev = o.bd(); ins = o.p2rd(); align = o.p2rd(); textN = o.p3bd(); o.bd(); obl = o.bd()
            rot = o.bd(); h = o.bd(); wf = o.bd(); text = tv(); o.bs(); ha = o.bs(); va = o.bs()
        } else {
            val df = o.rc()
            if (df and 1 == 0) elev = o.rd()
            ins = o.p2rd()
            if (df and 2 == 0) align = doubleArrayOf(o.dd(ins[0]), o.dd(ins[1]))
            textN = extrusion(); thickness()
            if (df and 4 == 0) obl = o.rd()
            if (df and 8 == 0) rot = o.rd()
            h = o.rd()
            if (df and 0x10 == 0) wf = o.rd()
            text = tv()
            if (df and 0x20 == 0) o.bs()
            if (df and 0x40 == 0) ha = o.bs()
            if (df and 0x80 == 0) va = o.bs()
        }
        if (e.kind != "TEXT") {
            if (r2010) o.rc()
            val multiLine = r2018 && o.rc() > 1
            if (!multiLine) {
                e.name = tv()            // etiket
                o.bs()
                e.flags = o.rc()         // öznitelik bayrakları (1 = görünmez)
            }
        }
        e.add(10, ins[0]); e.add(20, ins[1])
        if (align != null && (ha != 0 || va != 0)) { e.add(11, align[0]); e.add(21, align[1]) }
        e.add(40, h); e.add(50, Math.toDegrees(rot)); e.add(72, ha); e.add(73, va)
        if (wf > 0.01 && abs(wf - 1.0) > 1e-6) e.add(41, wf)
        if (abs(obl) > 1e-6) e.add(51, Math.toDegrees(obl))
        addNormal(e, textN, elev)
        e.add(1, text)
        e.styleRef = runCatching { hs.handle() }.getOrDefault(0L)
    }

    private fun readLwPolyline(e: Ent) {
        val f = o.bs()
        var cw = if (f and 4 != 0) o.bd() else 0.0
        if (f and 8 != 0) e.elevation = o.bd()
        if (f and 2 != 0) o.bd()
        if (f and 1 != 0) { val n = o.p3bd(); e.normalX = n[0]; e.normalY = n[1]; e.normalZ = n[2] }
        val nv = o.bl()
        val nb = if (f and 0x10 != 0) o.bl() else 0
        val nid = if (f and 0x400 != 0) o.bl() else 0
        val nw = if (f and 0x20 != 0) o.bl() else 0
        if (nv < 0 || nv > 5_000_000) throw IllegalStateException("LWPOLYLINE")
        val xs = DoubleArray(nv); val ys = DoubleArray(nv)
        if (r1314) { for (i in 0 until nv) { val p = o.p2rd(); xs[i] = p[0]; ys[i] = p[1] } }
        else if (nv > 0) {
            var x = o.rd(); var y = o.rd(); xs[0] = x; ys[0] = y
            for (i in 1 until nv) { x = o.dd(x); y = o.dd(y); xs[i] = x; ys[i] = y }
        }
        val bul = DoubleArray(nv)
        for (i in 0 until nb) { val b = o.bd(); if (i < nv) bul[i] = b }
        repeat(nid) { o.bl() }
        // köşe genişlikleri: hepsi aynıysa sabit genişlik (çerçeveler, kalın sınırlar)
        var w0 = Double.NaN; var same = true
        repeat(nw) { val a = o.bd(); val b = o.bd(); if (w0.isNaN()) w0 = a; if (abs(a - w0) > 1e-9 || abs(b - w0) > 1e-9) same = false }
        if (nw > 0 && same && cw == 0.0) cw = w0
        e.add(70, if (f and 0x200 != 0) 1 else 0)
        if (cw > 0) e.add(43, cw)
        for (i in 0 until nv) { e.add(10, xs[i]); e.add(20, ys[i]); if (bul[i] != 0.0) e.add(42, bul[i]) }
        addNormal(e, doubleArrayOf(e.normalX, e.normalY, e.normalZ), e.elevation, 38)
    }

    private fun readInsert(e: Ent, minsert: Boolean) {
        val p = o.p3bd()
        var sx = 1.0; var sy = 1.0
        if (r1314) { val s = o.p3bd(); sx = s[0]; sy = s[1] }
        else when (o.bb()) {
            0 -> { sx = o.rd(); sy = o.dd(sx); o.dd(sx) }
            1 -> { sy = o.dd(1.0); o.dd(1.0) }
            2 -> { sx = o.rd(); sy = sx }
            else -> {}
        }
        val rot = o.bd()
        val n = o.p3bd()
        val hasAtts = o.bit()
        if (r2004 && hasAtts) o.bl()
        e.add(10, p[0]); e.add(20, p[1]); e.add(41, sx); e.add(42, sy); e.add(50, Math.toDegrees(rot))
        if (minsert) {
            val cols = o.bs(); val rows = o.bs(); val cSp = o.bd(); val rSp = o.bd()
            e.add(70, cols); e.add(71, rows); e.add(44, cSp); e.add(45, rSp)
        }
        addNormal(e, n, p[2])
        e.blockRef = hs.handle()
    }

    private fun readSpline(e: Ent) {
        var scenario = o.bl()
        var closed13 = false
        if (r2013) {
            val f1 = o.bl(); val kp = o.bl()
            closed13 = f1 and 4 != 0
            scenario = if (kp == 15 || f1 and 8 == 0) 1 else 2
        }
        o.bl()                     // derece
        var nKnots = 0; var nCtrl = 0; var nFit = 0; var weights = false
        var closed = false
        if (scenario == 2) {
            o.bd(); o.p3bd(); o.p3bd(); nFit = o.bl()
        } else {
            o.bit(); closed = o.bit(); o.bit(); o.bd(); o.bd()
            nKnots = o.bl(); nCtrl = o.bl(); weights = o.bit()
        }
        repeat(nKnots) { o.bd() }
        val ctrl = ArrayList<DoubleArray>()
        repeat(nCtrl) { ctrl.add(o.p3bd()); if (weights) o.bd() }
        val fit = ArrayList<DoubleArray>()
        repeat(nFit) { fit.add(o.p3bd()) }
        e.add(70, if (closed || closed13) 1 else 0)
        for (p in ctrl) { e.add(10, p[0]); e.add(20, p[1]) }
        for (p in fit) { e.add(11, p[0]); e.add(21, p[1]) }
    }

    /** Tarama: yalnızca sınır çizgileri okunur (dolgu çizilmez). */
    private fun readHatch(e: Ent) {
        if (r2004) {
            val isGrad = o.bl(); o.bl(); o.bd(); o.bd(); o.bl(); o.bd()
            val nc = o.bl()
            var first: Pair<Int, Int?>? = null
            repeat(nc) { o.bd(); val c = cmColor(); if (first == null) first = c }
            tv()
            if (isGrad != 0) first?.let { (aci, tc) -> e.gradient = tc ?: aciRgb(aci) }
        }
        o.bd(); o.p3bd()          // yükseklik, normal
        e.hatchName = tv(); e.solidFill = o.bit(); o.bit()
        val np = o.bl()
        val paths = ArrayList<Pair<List<DoubleArray>, Boolean>>()
        val pflags = ArrayList<Int>()
        for (i in 0 until np) {
            val flags = o.bl()
            val pts = ArrayList<DoubleArray>()
            var closed = true
            if (flags and 2 == 0) {
                val ns = o.bl()
                for (j in 0 until ns) {
                    when (o.rc()) {
                        1 -> { val a = o.p2rd(); val b = o.p2rd(); addPt(pts, a[0], a[1]); addPt(pts, b[0], b[1]) }
                        2 -> {
                            val c = o.p2rd(); val r = o.bd(); val s = o.bd(); val en = o.bd(); val ccw = o.bit()
                            arcEdge(pts, c[0], c[1], r, r, 0.0, s, en, ccw)
                        }
                        3 -> {
                            val c = o.p2rd(); val m = o.p2rd(); val ratio = o.bd(); val s = o.bd(); val en = o.bd(); val ccw = o.bit()
                            val mr = hypot(m[0], m[1])
                            arcEdge(pts, c[0], c[1], mr, mr * ratio, atan2(m[1], m[0]), s, en, ccw)
                        }
                        4 -> {
                            o.bl(); val rat = o.bit(); o.bit()
                            val nk = o.bl(); val nc = o.bl()
                            repeat(nk) { o.bd() }
                            repeat(nc) { val p = o.p2rd(); if (rat) o.bd(); addPt(pts, p[0], p[1]) }
                            if (r2010) { val nf = o.bl(); if (nf > 0) { repeat(nf) { o.p2rd() }; o.p2rd(); o.p2rd() } }
                        }
                        else -> throw IllegalStateException(Tr("Tarama kenarı"))
                    }
                }
            } else {
                val bul = o.bit(); closed = o.bit()
                val nv = o.bl()
                for (j in 0 until nv) {
                    val p = o.p2rd(); val b = if (bul) o.bd() else 0.0
                    pts.add(doubleArrayOf(p[0], p[1], b))
                }
            }
            val nh = o.bl(); repeat(nh) { hs.handle() }
            if (pts.size >= 2) { paths.add(pts to closed); pflags.add(flags) }
        }
        e.hatchPaths = paths
        e.hatchFlags = pflags.toIntArray()
        // desen: stil, tür; düz dolgu değilse açı, ölçek, çift, desen çizgileri (değerler ölçekli ve döndürülmüş)
        try {
            e.hatchStyle = o.bs(); e.hatchType = o.bs()
            if (!e.solidFill) {
                e.hatchAngle = o.bd(); e.hatchScale = o.bd(); o.bit()
                val nl = o.bs()
                if (nl in 1..64) {
                    val lines = ArrayList<DoubleArray>()
                    repeat(nl) {
                        val ang = o.bd(); val bx = o.bd(); val by = o.bd(); val ox = o.bd(); val oy = o.bd()
                        val nd = o.bs()
                        if (nd < 0 || nd > 64) throw IllegalStateException("desen")
                        val l = DoubleArray(5 + nd); l[0] = ang; l[1] = bx; l[2] = by; l[3] = ox; l[4] = oy
                        for (k in 0 until nd) l[5 + k] = o.bd()
                        lines.add(l)
                    }
                    e.hatchLines = lines
                }
            }
        } catch (_: Exception) { e.hatchLines = null }
    }

    /** ACI → RGB (gradyan rengi için). */
    private fun aciRgb(c: Int): Int = AciPalette.rgb(c)

    private fun addPt(pts: MutableList<DoubleArray>, x: Double, y: Double) {
        val l = pts.lastOrNull()
        if (l != null && abs(l[0] - x) < 1e-9 && abs(l[1] - y) < 1e-9) return
        pts.add(doubleArrayOf(x, y, 0.0))
    }

    private fun arcEdge(pts: MutableList<DoubleArray>, cx: Double, cy: Double, rx: Double, ry: Double, rot: Double,
                        s: Double, en: Double, ccw: Boolean) {
        var a0 = if (ccw) s else -s
        var a1 = if (ccw) en else -en
        if (ccw) { while (a1 <= a0) a1 += 2 * PI } else { while (a1 >= a0) a1 -= 2 * PI }
        val steps = max(4, ceil(abs(a1 - a0) / (2 * PI) * 72).toInt())
        val cr = cos(rot); val sr = sin(rot)
        for (i in 0..steps) {
            val a = a0 + (a1 - a0) * i / steps
            val x = rx * cos(a); val y = ry * sin(a)
            addPt(pts, cx + x * cr - y * sr, cy + x * sr + y * cr)
        }
    }

    // ---------------------------------------------------------------- DXF üretimi

    private val usedFilters = LinkedHashSet<Long>()

    // ---------------------------------------------------------------- tembel yazım (dizinden)
    private var hSorted: IntArray? = null; private var hAsc: Boolean? = null
    /** R2004+ POLYLINE köşeleri tutamaçla: dizinde ikili arama. */
    private fun lazyByHandle(h: Long): Ent? {
        if (!lazy || ixN == 0) return null
        if (hAsc == null) hAsc = (1 until ixN).all { ixH[it - 1] < ixH[it] }
        if (hAsc == true) {   // nesne haritası tutamaca göre sıralı: dizin de sıralı, ek dizi gerekmez
            var lo = 0; var hi = ixN - 1
            while (lo <= hi) { val m = (lo + hi) ushr 1; val v = ixH[m]; if (v < h) lo = m + 1 else if (v > h) hi = m - 1 else return decodeAt(m) }
            return null
        }
        val idx = hSorted ?: (0 until ixN).sortedBy { ixH[it] }.toIntArray().also { hSorted = it }
        var lo = 0; var hi = idx.size - 1
        while (lo <= hi) { val m = (lo + hi) ushr 1; val v = ixH[idx[m]]; if (v < h) lo = m + 1 else if (v > h) hi = m - 1 else return decodeAt(idx[m]) }
        return null
    }

    private fun buildLazyBody() {
        val sb = out
        fun g(code: Int, v: Any) { if (v is Double) sb.gd(code, v) else sb.g(code, fmt(v)) }
        val kids = HashMap<Long, IntList>()
        for (i in 0 until ixN) if (ixMode[i].toInt() == 0) kids.getOrPut(ixOwner[i]) { IntList(4) }.add(i)
        // sahibe göre çocuklar (blok içeriği, köşeler, öznitelikler) istendiği anda okunur
        val byOwner = object : AbstractMap<Long, List<Ent>>() {
            override val entries: Set<Map.Entry<Long, List<Ent>>> get() = throw UnsupportedOperationException()
            override fun containsKey(key: Long) = kids.containsKey(key)
            override fun get(key: Long): List<Ent>? = kids[key]?.let { l -> val out = ArrayList<Ent>(l.size); for (k in 0 until l.size) decodeAt(l.data[k])?.let { out.add(it) }; out }
        }
        g(0, "SECTION"); g(2, "BLOCKS")
        for (b in blocks.values) {
            val up = b.name.uppercase(Locale.ROOT)
            if (up == "*MODEL_SPACE" || up.startsWith("*PAPER_SPACE") || b.xref) continue
            g(0, "BLOCK"); g(2, blockName(b.handle)); g(10, b.base[0]); g(20, b.base[1])
            kids[b.handle]?.let { l -> for (k in 0 until l.size) { if (k and 1023 == 0) MemGuard.check(); val e = decodeAt(l.data[k]) ?: continue; emit(sb, e, byOwner) } }
            g(0, "ENDBLK")
        }
        g(0, "ENDSEC")
        val clipDics = ixClipX.filter { clipOf(it) != null }
        g(0, "SECTION"); g(2, "ENTITIES")
        for (i in 0 until ixN) {
            if (ixMode[i].toInt() != 2) continue
            if (i and 1023 == 0) MemGuard.check()
            val e = decodeAt(i) ?: continue
            emit(sb, e, byOwner)
        }
        g(0, "ENDSEC")
        if (usedFilters.isNotEmpty()) {
            g(0, "SECTION"); g(2, "OBJECTS")
            fun hx(h: Long) = java.lang.Long.toHexString(h).uppercase()
            for (xd in clipDics) {
                val d = dicts[xd]!!
                g(0, "DICTIONARY"); g(5, hx(xd))
                d.names.forEachIndexed { i, nm -> if (nm.equals("ACAD_FILTER", true)) { g(3, "ACAD_FILTER"); g(360, hx(d.items[i])) } }
                val fh = d.items[d.names.indexOfFirst { it.equals("ACAD_FILTER", true) }]
                g(0, "DICTIONARY"); g(5, hx(fh)); g(3, "SPATIAL"); g(360, hx(clipOf(xd)!!))
            }
            for (h in usedFilters) {
                val f = filters[h]!!
                g(0, "SPATIAL_FILTER"); g(5, hx(h)); g(100, "AcDbFilter"); g(100, "AcDbSpatialFilter")
                g(70, f.pts.size); for (p in f.pts) { g(10, p[0]); g(20, p[1]) }
                g(210, f.normal[0]); g(220, f.normal[1]); g(230, f.normal[2])
                g(11, f.origin[0]); g(21, f.origin[1]); g(31, f.origin[2]); g(71, f.display)
                g(72, if (f.front != null) 1 else 0); f.front?.let { g(40, it) }
                g(73, if (f.back != null) 1 else 0); f.back?.let { g(41, it) }
                for (v in f.inv) g(40, v); for (v in f.clip) g(40, v)
            }
            g(0, "ENDSEC")
        }
        g(0, "EOF")
        // okuma bitti: dizin ve nesne verisi bırakılır
        paged = null; obj = ByteArray(0); ixH = LongPack(); ixOff = LongPack(); ixOwner = LongPack(); hAsc = null; ixMode = ByteArray(0); ixKind = ByteArray(0); ixN = 0; hSorted = null
    }

    private fun buildDxf() {
        val sb = out
        fun g(code: Int, v: Any) { if (v is Double) sb.gd(code, v) else sb.g(code, fmt(v)) }
        g(0, "SECTION"); g(2, "HEADER"); g(9, "\$LTSCALE"); g(40, ltScaleHdr); g(9, "\$PLINEGEN"); g(70, if (plineGen) 1 else 0); g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "TABLES")
        if (ltypes.isNotEmpty()) {
            g(0, "TABLE"); g(2, "LTYPE")
            for (lt in ltypes.values) {
                g(0, "LTYPE"); g(2, lt.name); g(70, 0); g(3, lt.desc); g(72, 65); g(73, lt.dashes.size); g(40, lt.total)
                for (i in lt.dashes.indices) {
                    val f = lt.flags[i] and 7; g(49, lt.dashes[i]); g(74, f)
                    if (f != 0) { g(75, lt.shape[i]); g(46, lt.scale[i]); g(50, lt.rot[i]); g(44, lt.dx[i]); g(45, lt.dy[i]); lt.text[i]?.let { g(9, it) } }
                }
            }
            g(0, "ENDTAB")
        }
        g(0, "TABLE"); g(2, "LAYER")
        for (l in layers.values) {
            g(0, "LAYER"); g(2, l.name.ifEmpty { "0" }); g(70, (if (l.frozen) 1 else 0) or (if (l.locked) 4 else 0)); g(62, if (l.off) -l.color else l.color)
            l.trueColor?.let { g(420, it) }
            ltName(l.ltype)?.let { g(6, it) }
            if (attribs && l.lw >= 0) g(370, l.lw)     // yalnız düzenlemede (görüntülemede kalınlık değişmesin)
        }
        g(0, "ENDTAB")
        if (styles.isNotEmpty()) {
            g(0, "TABLE"); g(2, "STYLE")
            for (st in styles.values) {
                g(0, "STYLE"); g(2, st.name); g(70, (if (st.shape) 1 else 0) or (if (st.vertical) 4 else 0))
                g(40, st.height); g(41, st.width); g(50, Math.toDegrees(st.oblique)); g(71, st.gen); g(3, st.font); g(4, st.bigFont)
            }
            g(0, "ENDTAB")
        }
        g(0, "ENDSEC")

        if (lazy) { buildLazyBody(); return }
        // sahiplik: blok içeriği, polyline köşeleri, INSERT öznitelikleri
        val byOwner = HashMap<Long, MutableList<Ent>>()
        for (e in ents.values) {
            if (e.c.entMode == 0) byOwner.getOrPut(e.c.owner) { ArrayList() }.add(e)
            if (e.kind == "BLOCK" && e.name.isNotEmpty()) blockEntName[e.c.owner] = e.name
        }

        g(0, "SECTION"); g(2, "BLOCKS")
        for (b in blocks.values) {
            val up = b.name.uppercase(Locale.ROOT)
            if (up == "*MODEL_SPACE" || up.startsWith("*PAPER_SPACE") || b.xref) continue
            g(0, "BLOCK"); g(2, blockName(b.handle)); g(10, b.base[0]); g(20, b.base[1])
            for (e in byOwner[b.handle].orEmpty()) { emit(sb, e, byOwner); e.release() }
            g(0, "ENDBLK")
        }
        g(0, "ENDSEC")

        // kırpılmış yerleşimlerin sözlükleri (model alanı nesneleri yazıldıkça bırakılacağı için önceden)
        val clipDics = ents.values.filter { (it.kind == "INSERT" || it.kind == "MINSERT") && clipOf(it.c.xdic) != null }.map { it.c.xdic }.distinct()
        g(0, "SECTION"); g(2, "ENTITIES")
        // model alanı: her nesne yazılınca bellekten çıkar (büyük çizimde okunan ve yazılan kopya aynı anda durmasın)
        val it = ents.values.iterator()
        while (it.hasNext()) { val e = it.next(); if (e.c.entMode != 2) continue
            emit(sb, e, byOwner); e.release(); for (a in byOwner[e.c.handle].orEmpty()) if (a.kind == "ATTRIB") a.release()
            if (!e.kind.startsWith("POLYLINE_")) it.remove() }
        g(0, "ENDSEC")
        if (usedFilters.isNotEmpty()) {
            // XCLIP: kullanılan sözlük zinciri ve sınırlar (DXF'teki yapının aynısı)
            g(0, "SECTION"); g(2, "OBJECTS")
            fun hx(h: Long) = java.lang.Long.toHexString(h).uppercase()
            for (xd in clipDics) {
                val d = dicts[xd]!!
                g(0, "DICTIONARY"); g(5, hx(xd))
                d.names.forEachIndexed { i, nm -> if (nm.equals("ACAD_FILTER", true)) { g(3, "ACAD_FILTER"); g(360, hx(d.items[i])) } }
                val fh = d.items[d.names.indexOfFirst { it.equals("ACAD_FILTER", true) }]
                g(0, "DICTIONARY"); g(5, hx(fh)); g(3, "SPATIAL"); g(360, hx(clipOf(xd)!!))
            }
            for (h in usedFilters) {
                val f = filters[h]!!
                g(0, "SPATIAL_FILTER"); g(5, hx(h)); g(100, "AcDbFilter"); g(100, "AcDbSpatialFilter")
                g(70, f.pts.size); for (p in f.pts) { g(10, p[0]); g(20, p[1]) }
                g(210, f.normal[0]); g(220, f.normal[1]); g(230, f.normal[2])
                g(11, f.origin[0]); g(21, f.origin[1]); g(31, f.origin[2]); g(71, f.display)
                g(72, if (f.front != null) 1 else 0); f.front?.let { g(40, it) }
                g(73, if (f.back != null) 1 else 0); f.back?.let { g(41, it) }
                for (v in f.inv) g(40, v); for (v in f.clip) g(40, v)
            }
            g(0, "ENDSEC")
        }
        g(0, "EOF")
        return
    }

    /** Adsız bloklar (*D, *T, *U…) dosyada numarasız saklanır; tutamaçla benzersiz ad verilir. */
    private fun blockName(h: Long): String {
        val b = blocks[h] ?: return "BLK_$h"
        val n = b.name.ifEmpty { blockEntName[h] ?: "BLK_$h" }
        return if (b.anon || n.startsWith("*") && n.length <= 2) "${n}_$h" else n
    }

    /** Doğrulama için: model alanındaki varlıklar, ACadSharp tür adlarıyla. */
    fun modelCounts(): Map<String, Int> = ents.values.filter { it.c.entMode == 2 }.mapNotNull {
        when (it.kind) {
            "LINE" -> "Line"; "LWPOLYLINE" -> "LwPolyline"; "TEXT" -> "TextEntity"; "MTEXT" -> "MText"
            "INSERT", "MINSERT" -> "Insert"; "ARC" -> "Arc"; "CIRCLE" -> "Circle"; "POINT" -> "Point"
            "POLYLINE_2D" -> "Polyline2D"; "POLYLINE_3D" -> "Polyline3D"; "3DFACE" -> "Face3D"; "HATCH" -> "Hatch"
            "POLYLINE_PFACE" -> "PolyfaceMesh"; "POLYLINE_MESH" -> "PolygonMesh"
            "DIMENSION" -> "Dimension"; "SOLID" -> "Solid"; "TRACE" -> "Trace"; "ELLIPSE" -> "Ellipse"
            "SPLINE" -> "Spline"; "LEADER" -> "Leader"; else -> null
        }
    }.groupingBy { it }.eachCount()

    /** Test ve teşhis için: okunan varlık türlerinin sayısı. */
    fun kindCounts(): Map<String, Int> = ents.values.groupingBy { it.kind }.eachCount()

    private fun emit(sb: DxfOut, e: Ent, byOwner: Map<Long, List<Ent>>) {
        fun g(code: Int, v: Any) { if (v is Double) sb.gd(code, v) else sb.g(code, fmt(v)) }
        fun head(type: String) {
            g(0, type); g(8, layers[e.c.layer]?.name?.ifEmpty { "0" } ?: "0")
            if (e.c.color != 256) g(62, e.c.color)
            e.c.trueColor?.let { g(420, it) }
            if (e.c.lw >= 0) g(370, e.c.lw)
            when (e.c.ltFlag) { 1 -> g(6, "ByBlock"); 2 -> g(6, "Continuous"); 3 -> ltName(e.c.ltype)?.let { g(6, it) } }
            if (abs(e.c.ltScale - 1.0) > 1e-9 && e.c.ltScale > 0) g(48, e.c.ltScale)
        }
        if (e.c.invisible) return
        when (e.kind) {
            "LINE", "ARC", "CIRCLE", "POINT", "ELLIPSE", "SPLINE", "3DFACE", "SOLID", "TRACE", "LWPOLYLINE", "LEADER" -> {
                head(e.kind); e.codes.writeTo(sb)
            }
            "TEXT", "MTEXT" -> { head(e.kind); e.codes.writeTo(sb); styleName(e.styleRef)?.let { g(7, it) } }
            "OLE2FRAME" -> e.ole?.let { OleFrame.emit(it, sb, layers[e.c.layer]?.name?.ifEmpty { "0" } ?: "0") }
            "INSERT", "MINSERT" -> {
                if (!blocks.containsKey(e.blockRef)) return
                head("INSERT"); g(2, blockName(e.blockRef))
                e.codes.writeTo(sb)
                clipOf(e.c.xdic)?.let { h -> usedFilters.add(h); g(102, "{ACAD_XDICTIONARY"); g(360, java.lang.Long.toHexString(e.c.xdic).uppercase()); g(102, "}") }
                for (a in byOwner[e.c.handle].orEmpty()) if (a.kind == "ATTRIB" && a.flags and 1 == 0) {
                    // düzenleme için öznitelik olarak (etiketiyle, yerleşime bağlı); görüntülemede yazı
                    g(0, if (attribs) "ATTRIB" else "TEXT"); g(8, layers[a.c.layer]?.name?.ifEmpty { "0" } ?: "0")
                    if (a.c.color != 256) g(62, a.c.color)
                    a.c.trueColor?.let { g(420, it) }
                    a.codes.writeTo(sb)
                    if (attribs) { g(2, a.name); styleName(a.styleRef)?.let { g(7, it) } }
                }
            }
            "DIMENSION" -> {
                if (!blocks.containsKey(e.blockRef)) return
                head("DIMENSION"); g(2, blockName(e.blockRef))
            }
            "POLYLINE_PFACE", "POLYLINE_MESH" -> {
                // DXF'teki yapısıyla: POLYLINE (70 = 64 çok yüzlü / 16 ızgara ağ) + VERTEX'ler + SEQEND
                val verts = vertices(e, byOwner)
                val pts = verts.filter { it.kind == "VERTEX_PFACE" || it.kind == "VERTEX_MESH" }
                val faces = verts.filter { it.kind == "VERTEX_PFACE_FACE" }
                if (pts.isEmpty()) return
                val lay = layers[e.c.layer]?.name?.ifEmpty { "0" } ?: "0"
                val pface = e.kind == "POLYLINE_PFACE"
                if (pface && faces.isEmpty()) return
                head("POLYLINE"); g(66, 1); g(10, 0.0); g(20, 0.0); g(30, 0.0)
                if (pface) { g(70, 64); g(71, pts.size); g(72, faces.size) }
                else { g(70, 16 or (e.flags and (1 or 32))); e.codes.writeTo(sb) }
                for (v in pts) { g(0, "VERTEX"); g(8, lay); g(10, v.vx); g(20, v.vy); g(30, v.vz); g(70, if (pface) 192 else 64) }
                for (f in faces) { g(0, "VERTEX"); g(8, lay); g(10, 0.0); g(20, 0.0); g(30, 0.0); g(70, 128); f.codes.writeTo(sb) }
                g(0, "SEQEND")
            }
            "POLYLINE_2D", "POLYLINE_3D" -> {
                val verts = vertices(e, byOwner)
                if (e.kind == "POLYLINE_2D" && e.flags and (16 or 64) != 0) return
                if (verts.size < 2) return
                if (e.kind == "POLYLINE_3D" && verts.any { it.vz != 0.0 }) {
                    // kotlu köşeler: 3B çoklu çizgi (köşe kotları korunur)
                    head("POLYLINE"); g(66, 1); g(10, 0.0); g(20, 0.0); g(30, 0.0); g(70, 8 or (e.flags and 1))
                    for (v in verts) { g(0, "VERTEX"); g(8, layers[e.c.layer]?.name?.ifEmpty { "0" } ?: "0"); g(10, v.vx); g(20, v.vy); g(30, v.vz); g(70, 32) }
                    g(0, "SEQEND")
                    return
                }
                head("LWPOLYLINE"); g(70, if (e.flags and 1 != 0) 1 else 0)
                for (v in verts) { g(10, v.vx); g(20, v.vy); if (e.kind == "POLYLINE_2D" && v.bulge != 0.0) g(42, v.bulge) }
                if (abs(e.normalX) > 1e-9 || abs(e.normalY) > 1e-9) { g(210, e.normalX); g(220, e.normalY); g(230, e.normalZ); if (e.elevation != 0.0) g(38, e.elevation) }
                else if (e.normalZ < 0) g(230, e.normalZ)
            }
            "HATCH" -> {
                if (!includeHatch) return
                // görüntülemede sınırlar ayrıca çizgi olarak; düzenlemede yalnız tarama (AutoCAD'deki gibi, fazladan nesne yok)
                if (hatchOutlines) for ((pts, closed) in e.hatchPaths.orEmpty()) {
                    head("LWPOLYLINE"); g(70, if (closed) 1 else 0)
                    for (p in pts) { g(10, p[0]); g(20, p[1]); if (p[2] != 0.0) g(42, p[2]) }
                }
                // düzenlemede sınır çizgisi yok ama kayıt sırası görüntülemeyle aynı kalmalı (CAD düzenleme tabanı
                // nesneleri bu sıra numarasıyla eşler): her sınır için boş yer tutucu kayıt
                else repeat(e.hatchPaths.orEmpty().size) { g(0, PLACEHOLDER) }
                // dolgu: sınır yollarıyla HATCH (düz dolgu ise 70 = 1; desenliyse soluk gösterilir)
                val all = e.hatchPaths.orEmpty()
                val fl = e.hatchFlags
                val keep = all.indices.filter { all[it].first.size >= 3 }
                val paths = keep.map { all[it] }
                if (paths.isNotEmpty()) {
                    head("HATCH"); g(2, e.hatchName.ifEmpty { if (e.solidFill) "SOLID" else "USER" }); g(70, if (e.solidFill || e.gradient != null) 1 else 0); g(91, paths.size)
                    // sınır bayrakları korunur (1 dış, 16 en dış, 4 türetilmiş…); yol çoklu çizgi olarak (2)
                    for ((n, i) in keep.withIndex()) { val pts = paths[n].first
                        g(92, 2 or ((fl?.getOrNull(i) ?: 1) and 0x1D)); g(72, 0); g(73, 1); g(93, pts.size); for (p in pts) { g(10, p[0]); g(20, p[1]) } }
                    g(75, e.hatchStyle); g(76, e.hatchType)
                    val hl = e.hatchLines
                    if (!e.solidFill && e.gradient == null && hl != null) {
                        g(52, Math.toDegrees(e.hatchAngle)); g(41, e.hatchScale); g(77, 0); g(78, hl.size)
                        for (l in hl) {
                            g(53, Math.toDegrees(l[0])); g(43, l[1]); g(44, l[2]); g(45, l[3]); g(46, l[4]); g(79, l.size - 5)
                            for (k in 5 until l.size) g(49, l[k])
                        }
                    }
                    e.gradient?.let { g(450, 1); g(421, it) }
                }
            }
            else -> {}
        }
    }

    /** POLYLINE köşeleri: ilk köşeden bağlantılarla, olmazsa tutamaç sırasıyla. */
    private fun vertices(p: Ent, byOwner: Map<Long, List<Ent>>): List<Ent> {
        p.owned?.let { list -> return list.mapNotNull { ents[it] ?: lazyByHandle(it) }.filter { it.kind.startsWith("VERTEX") && it.vflags and 16 == 0 } }
        val owned = byOwner[p.c.handle].orEmpty().filter { it.kind.startsWith("VERTEX") && it.vflags and 16 == 0 }
        if (owned.isEmpty()) return owned
        val chain = ArrayList<Ent>()
        var h = p.firstVertex
        val set = owned.associateBy { it.c.handle }
        var guard = 0
        while (h != 0L && guard++ <= owned.size + 1) {
            val v = set[h] ?: ents[h] ?: break
            if (v.kind.startsWith("VERTEX") && v.vflags and 16 == 0) chain.add(v)
            if (h == p.lastVertex) break
            h = if (v.c.noLinks) h + 1 else v.c.next
        }
        return if (chain.size == set.size) chain else owned.sortedBy { it.c.handle }
    }

    private class Extra {
        var firstVertex = 0L; var lastVertex = 0L
        var elevation = 0.0; var normalZ = 1.0; var normalX = 0.0; var normalY = 0.0
        var vx = 0.0; var vy = 0.0; var vz = 0.0; var bulge = 0.0; var vflags = 0
        var name = ""
        var hatchPaths: List<Pair<List<DoubleArray>, Boolean>>? = null
        var owned: List<Long>? = null
        var solidFill = false
        var hatchLines: List<DoubleArray>? = null
        var gradient: Int? = null
        var ole: ByteArray? = null
        var hatchFlags: IntArray? = null
        var hatchName = ""; var hatchAngle = 0.0; var hatchScale = 1.0; var hatchStyle = 0; var hatchType = 1
    }

    /**
     * Sıkı kod listesi: kod (int) ve sayı (double) dizileri; az sayıdaki metin ayrı küçük dizide (konumuyla).
     * Kutulama ve çift nesnesi yok; okuma bitince [trim] ile kesin boyuta indirilir.
     */
    private class CodeList {
        private var code = IntArray(6); private var num = DoubleArray(6)
        private var sIdx = IntArray(0); private var sVal = arrayOfNulls<String>(0); private var sCount = 0
        var size = 0; private set
        private fun grow() { val n = code.size * 2; code = code.copyOf(n); num = num.copyOf(n) }
        fun addNum(c: Int, v: Double) { if (size == code.size) grow(); code[size] = c; num[size] = v; size++ }
        fun addStr(c: Int, v: String) {
            if (size == code.size) grow()
            if (sCount == sIdx.size) { val n = maxOf(2, sCount * 2); sIdx = sIdx.copyOf(n); sVal = sVal.copyOf(n) }
            sIdx[sCount] = size; sVal[sCount] = v; sCount++
            code[size] = c; size++
        }
        fun trim() { if (code.size != size) { code = code.copyOf(size); num = num.copyOf(size) }; if (sIdx.size != sCount) { sIdx = sIdx.copyOf(sCount); sVal = sVal.copyOf(sCount) } }
        fun writeTo(sb: DxfOut) { var k = 0
            for (i in 0 until size) { if (k < sCount && sIdx[k] == i) { sb.g(code[i], sVal[k]!!); k++ } else sb.gd(code[i], num[i]) } }
        companion object { val EMPTY = CodeList() }
    }

    companion object {
        internal fun fmt(v: Any): String = when (v) {
            is Double -> if (v.isNaN() || v.isInfinite()) "0" else java.lang.Double.toString(v)
            is String -> v.replace('\r', ' ').replace('\n', ' ')
            else -> v.toString()
        }

        /** Kayıt sırasını korumak için boş kayıt (hiçbir okuyucu nesne üretmez). */
        const val PLACEHOLDER = "PXC_YER_TUTUCU"
        private val CODEPAGES = arrayOf(
            "", "US-ASCII", "ISO-8859-1", "ISO-8859-2", "ISO-8859-3", "ISO-8859-4", "ISO-8859-5", "ISO-8859-6",
            "ISO-8859-7", "ISO-8859-8", "ISO-8859-9", "IBM437", "IBM850", "IBM852", "IBM855", "IBM857", "IBM860",
            "IBM861", "IBM863", "IBM864", "IBM865", "IBM869", "Shift_JIS", "x-MacRoman", "Big5", "EUC-KR", "x-Johab",
            "IBM866", "windows-1250", "windows-1251", "windows-1252", "GB2312", "windows-1253", "windows-1254",
            "windows-1255", "windows-1256", "windows-1257", "x-windows-874", "Shift_JIS", "GB2312", "EUC-KR", "Big5",
            "x-Johab", "UTF-16LE", "windows-1258")

        fun codePage(i: Int): Charset {
            val name = CODEPAGES.getOrNull(i)?.takeIf { it.isNotEmpty() } ?: "windows-1252"
            return runCatching { Charset.forName(name) }.getOrDefault(Charsets.ISO_8859_1)
        }

        /** Bu okuyucunun desteklediği sürüm mü? */
        /**
         * Büyük R13–R2000 dosyası için eşlenmiş okuyucu (dosya yığına kopyalanmaz); başka sürümde null
         * (onlar sıkıştırılmış: bayt dizisiyle okunur).
         */
        fun mapped(f: java.io.File): DwgReader? {
            val head = java.io.RandomAccessFile(f, "r").use { raf ->
                val n = minOf(raf.length(), 1L shl 16).toInt(); ByteArray(n).also { raf.readFully(it) } }
            val v = String(head, 0, minOf(6, head.size), Charsets.ISO_8859_1)
            if (v != "AC1012" && v != "AC1014" && v != "AC1015") return null
            val mb = java.io.RandomAccessFile(f, "r").use { it.channel.map(java.nio.channels.FileChannel.MapMode.READ_ONLY, 0, it.length()) }
            return DwgReader(head).also { it.fileMap = MappedSlices(mb) }
        }

        fun supports(bytes: ByteArray): Boolean {
            if (bytes.size < 6) return false
            return String(bytes, 0, 6, Charsets.ISO_8859_1) in setOf("AC1012", "AC1014", "AC1015", "AC1018", "AC1021", "AC1024", "AC1027", "AC1032")
        }
    }
}

/** Tamsayı dizisi: değerler 32 bite sığdıkça 4 bayt, sığmayan ilk değerde 8 bayta geçer (dizin belleği yarıya iner). */
internal class LongPack {
    private var i32: IntArray? = IntArray(0); private var i64: LongArray? = null
    fun grow(n: Int) { i32?.let { i32 = it.copyOf(n) }; i64?.let { i64 = it.copyOf(n) } }
    operator fun get(k: Int): Long { val a = i32; return if (a != null) a[k].toLong() and 0xFFFFFFFFL else i64!![k] }
    operator fun set(k: Int, v: Long) {
        val a = i32
        if (a != null) {
            if (v ushr 32 == 0L) { a[k] = v.toInt(); return }
            i64 = LongArray(a.size) { a[it].toLong() and 0xFFFFFFFFL }; i32 = null
        }
        i64!![k] = v
    }
}
