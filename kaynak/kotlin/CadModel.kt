package com.pega.sahacad

import java.nio.charset.Charset
import java.util.Locale
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

/**
 * Düzenlenebilir çizim modeli (CAD düzenleme ve yüzey işlemleri ortak) — Android'den bağımsız.
 * Nesneler tek tek tutulur (çizgi, çoklu çizgi / alan, daire, yay, nokta, yazı, blok, 3B yüz); her köşenin kotu
 * vardır. Desteklenmeyen türler (tarama, ölçü…) [CadEnt.T_RAW] olarak korunur ve sınır çizgileriyle gösterilir.
 * Dışa aktarma: DXF R12 (AutoCAD ve bütün CAD programları okur).
 */
class CadLayer(var name: String, var color: Int, var visible: Boolean = true, var locked: Boolean = false,
               /** çizgi kalınlığı (1/100 mm); −3 varsayılan */
               var lw: Int = -3,
               /** katman silindi (nesneleri de silindi); nesneler geri alınırsa katman yeniden görünür */
               var removed: Boolean = false,
               /** çizgi tipi adı (null: sürekli) */
               var ltype: String? = null) {
    /** dosyadaki özgün ad (yeniden adlandırılınca; taban çizimle eşleşme bununla) */
    var srcName: String? = null
    val baseName get() = srcName ?: name
}

/** Çizgi tipi: ad, açıklama, desen uzunluğu, kesikler (+ çizgi, − boşluk, 0 nokta). */
class LineType(val name: String, val desc: String, val total: Double, val dashes: DoubleArray,
               /** öğeler olduğu gibi (49, 74 ve karmaşık öğede 75/46/50/44/45/9): yazılı tipler (GRO, TML…) kaydederken bozulmasın */
               val elems: List<Pair<Int, String>> = emptyList())

/** Çizgi kalınlıkları (1/100 mm, AutoCAD standart dizisi). */
object Lineweight {
    val VALUES = intArrayOf(0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211)
    fun label(v: Int) = when { v == -1 -> Tr("Katmandan"); v == -2 -> Tr("Bloktan"); v < 0 -> Tr("Varsayılan"); else -> String.format(I18n.loc, "%.2f mm", v / 100.0) }
    /** Ekranda çizgi genişliği (dp): 0,25 mm ve altı ince (1 piksel). */
    fun dp(v: Int): Float = if (v <= 25) 0f else (v / 100f * 4.2f).coerceAtMost(9f)
}

/** Metin birikimi: 8 M karakteri aşınca geçici dosyaya taşar (büyük çizimi kaydederken bellek dolmasın). */
internal class Spill(private val limit: Int = 8 shl 20) {
    private val sb = StringBuilder(1 shl 12)
    private var f: java.io.File? = null; private var w: java.io.Writer? = null
    fun append(s: CharSequence) {
        val ww = w
        if (ww != null) { ww.append(s); return }
        sb.append(s)
        if (sb.length > limit) DxfParser.tempDir?.let { d -> runCatching {
            val t = java.io.File.createTempFile("dxf", ".part", d)
            w = t.bufferedWriter(Charsets.UTF_8, 1 shl 16).also { it.append(sb) }; f = t; sb.setLength(0) } }
    }
    fun writeTo(o: java.io.Writer) {
        val ww = w ?: run { o.append(sb); return }
        ww.close(); val t = f!!
        try { t.bufferedReader(Charsets.UTF_8, 1 shl 16).use { it.copyTo(o, 1 shl 16) } } finally { t.delete() }
    }
}

/** Tembel blokların ortak kaynağı: kayıt deposu + yükleme anındaki kırpma tabloları + açılmış içerik önbelleği. */
internal class LazySrc(val m: CadModel, val arena: RecArena, val dicts: Map<String, Rec>, val filters: Map<String, Rec>,
                       val bases: Map<String, DoubleArray>) {
    private companion object { const val CAP = 150_000 }
    private val cache = LinkedHashMap<LazyBlock, List<CadEnt>>(256, 0.75f, true)
    private var total = 0

    /** Bloğun içeriği (önbellekten ya da kayıtlardan). Depo ve dönüştürme tek iş parçacığında: kilitli. */
    @Synchronized fun content(b: LazyBlock): List<CadEnt> {
        cache[b]?.let { return it }
        val l = synchronized(arena) { CadModel.decodeBlock(this, b.from, b.to, b.bx, b.by) }
        cache[b] = l; total += l.size
        if (total > CAP) { val it = cache.entries.iterator()
            while (total > CAP && cache.size > 1 && it.hasNext()) { val e = it.next(); if (e.key === b) continue; total -= e.value.size; it.remove() } }
        return l
    }
}

/**
 * Büyük çizimde blok tanımı (C2): nesneleri yığında tutulmaz, gerektiğinde depodaki kayıtlardan çevrilir.
 * Liste kimliği sabit (değişiklik denetimi `!==` ile çalışır); içeriği değiştirilmez (düzenleme yeni liste koyar).
 */
internal class LazyBlock(private val src: LazySrc, val from: Int, val to: Int, val bx: Double, val by: Double) : AbstractList<CadEnt>() {
    private fun c() = src.content(this)
    override val size: Int get() = c().size
    override fun get(index: Int): CadEnt = c()[index]
    override fun iterator(): Iterator<CadEnt> = c().iterator()
    override fun equals(other: Any?) = this === other
    override fun hashCode() = System.identityHashCode(this)
}

class CadEnt(
    var type: Int,
    var layer: Int,
    /** ARGB; 0 = katman rengi */
    var color: Int = 0,
    /** köşeler: x, y, z üçlüleri */
    var p: DoubleArray,
    var closed: Boolean = false,
    /** çoklu çizgi köşe başına yay şişkinliği (yoksa null) */
    var bulge: DoubleArray? = null,
    var r: Double = 0.0, var a0: Double = 0.0, var a1: Double = 0.0,
    var text: String? = null, var h: Double = 0.0, var rot: Double = 0.0,
    /** blok adı (INSERT) ya da nokta adı (POINT) */
    var name: String? = null,
    var sx: Double = 1.0, var sy: Double = 1.0,
    var code: String? = null,
    /** T_RAW: gösterim için sınır çizgileri (x,y çiftleri, NaN ayırıcı) */
    var rawLines: DoubleArray? = null,
    var rawType: String? = null,
    /** nesne kilidi: seçilemez / değiştirilemez (katman kilidinden bağımsız) */
    var locked: Boolean = false,
    /** çizgi kalınlığı (1/100 mm); −1 katmandan, −3 varsayılan */
    var lw: Int = -1,
    /** INSERT: XCLIP kırpma sınırı (blok yerel koordinatında x,y,x,y…); yoksa null */
    var clip: DoubleArray? = null,
    /** HATCH (T_RAW): desen / dolgu tanımı ve tanımdan bu yana uygulanan dönüşüm (taşı, döndür, ayna…) */
    var hatch: HatchDef? = null,
    var hatchTf: Affine? = null,
    /** Kaynak kayıt: ENTITIES bölümündeki sıra (GNSS çizimiyle eşleme; −1 = sonradan çizilen) */
    var src: Int = -1,
    /** Kayıpsız kaydetme için ek bilgi (yazı stili, hizalama, MTEXT, öznitelik, tarama deseni); çoğu nesnede null */
    var meta: EntMeta? = null
) {
    val n get() = p.size / 3
    fun x(i: Int) = p[3 * i]; fun y(i: Int) = p[3 * i + 1]; fun z(i: Int) = p[3 * i + 2]
    fun copy() = CadEnt(type, layer, color, p.copyOf(), closed, bulge?.copyOf(), r, a0, a1, text, h, rot, name, sx, sy, code, rawLines?.copyOf(), rawType, locked, lw, clip?.copyOf(), hatch, hatchTf, src, meta?.copy())

    /** Yazının MTEXT olarak saklanıp saklanmadığı. */
    val isMtext get() = meta?.mtext != null

    val typeName get() = when (type) {
        T_POINT -> Tr("Nokta"); T_LINE -> Tr("Doğru"); T_PLINE -> if (closed) Tr("Alan (kapalı çoklu çizgi)") else Tr("Çoklu doğru"); T_CIRCLE -> Tr("Daire"); T_ARC -> Tr("Yay")
        T_TEXT -> Tr("Yazı"); T_INSERT -> if (clip != null) Tr("Blok (kırpılmış)") else Tr("Blok"); T_FACE -> Tr("3B yüz"); else -> rawType?.let { Tr("{0} (korunur)", Tr(it)) } ?: Tr("Diğer")
    }

    companion object {
        const val T_POINT = 1; const val T_LINE = 2; const val T_PLINE = 3; const val T_CIRCLE = 4; const val T_ARC = 5
        const val T_TEXT = 6; const val T_INSERT = 7; const val T_FACE = 8; const val T_RAW = 9
        /** Renk "BLOKTAN" (ByBlock): blok içinde yerleşimin rengini alır; dışında katman rengi. */
        const val BYBLOCK = 0x00000001
    }
}

/**
 * Nesnenin kayıpsız yazılması için ek bilgi. Yazı: stil adı, yatay / düşey hizalama ve ikinci nokta (hizalı yazıda
 * 10/20 ilk nokta; [CadEnt.p] görünen hizalama noktasıdır), genişlik çarpanı, eğiklik. MTEXT: biçim kodlu ham metin,
 * bağlama noktası, kutu genişliği, satır aralığı. Öznitelik: etiket ve bağlı olduğu blok yerleşimi. Tarama: desen adı,
 * açısı, ölçeği, stili.
 */
class EntMeta(
    var style: String? = null,
    var ha: Int = 0, var va: Int = 0,
    var p2: DoubleArray? = null,
    var wf: Double = 1.0, var obl: Double = 0.0,
    var mtext: String? = null, var attach: Int = 1, var mwidth: Double = 0.0, var lineSp: Double = 1.0,
    var attTag: String? = null, var attOwner: CadEnt? = null,
    var hName: String? = null, var hAngle: Double = 0.0, var hScale: Double = 1.0, var hStyle: Int = 0, var hType: Int = 1,
    /** Kaynak türü korunacaksa (ör. "SOLID": dolu dörtgen olarak geri yazılır) */
    var kind: String? = null,
    /** Çoklu çizgi sabit genişliği (43) */
    var width: Double = 0.0,
    /** Nesnenin çizgi tipi (null: katmandan) ve ölçeği */
    var ltype: String? = null, var ltScale: Double = 1.0
) {
    fun copy() = EntMeta(style, ha, va, p2?.copyOf(), wf, obl, mtext, attach, mwidth, lineSp, attTag, attOwner, hName, hAngle, hScale, hStyle, hType, kind, width, ltype, ltScale)
}

/** Yazı stili (STYLE tablosu): ad, yazı tipi dosyası (arial.ttf, romans.shx…), büyük yazı tipi, genişlik, eğiklik. */
class TextStyle(val name: String, var font: String = "txt", var bigFont: String = "", var height: Double = 0.0,
                var width: Double = 1.0, var oblique: Double = 0.0, var flags: Int = 0, var gen: Int = 0)

class CadModel {
    /** yükleme sırasında XCLIP zinciri (sonra boşaltılır) */
    private val ldDicts = HashMap<String, Rec>()
    private val ldFilters = HashMap<String, Rec>()
    /**
     * Yüklendiği andaki nesneler (kimlik): aynı nesne duruyorsa GNSS çizimindeki karşılığı gösterilir; değişen,
     * silinen ve yeni nesneler modelden çizilir (tek çizim verisi, iki ekran).
     */
    var baseEnts: Array<CadEnt?> = emptyArray(); private set
    /** Dosyadan okunduğu andaki nesneler (kimlik karşılaştırması): otomatik kurtarma kaydı yalnız farkı yazar. */
    var origin: Array<CadEnt?> = emptyArray()
    var originLayers = 0
    /** Dosyadan okunduğu andaki blok tanımları (kimlik): kurtarma kaydı değişen tanımları da yazar. */
    var originBlocks: Map<String, List<CadEnt>> = emptyMap()
    var baseLayerColors = IntArray(0); private set

    /** Yüklemeden beri değişmiş (ya da yeni) nesne mi: tabandan değil modelden çizilir. */
    fun edited(i: Int): Boolean {
        val e = ents.getOrNull(i) ?: return false
        if (i >= baseEnts.size || e !== baseEnts[i]) return true
        // katman rengi değiştiyse o katmanın nesneleri de modelden (taban eski renkte)
        if (e.layer < baseLayerColors.size && layers[e.layer].color != baseLayerColors[e.layer]) return true
        // tek kayıttan birden çok nesne (çok yüzlü ağın yüzleri): biri değişince kayıt tabandan gizlenir,
        // değişmeyen kardeşleri de modelden çizilmeli
        return e.src >= 0 && e.src in sharedSrc() && e.src in hiddenCached()
    }

    private var shared: Set<Int>? = null
    private fun sharedSrc(): Set<Int> = shared ?: run {
        val seen = HashSet<Int>(); val out = HashSet<Int>()
        for (b in baseEnts) if (b != null && b.src >= 0 && !seen.add(b.src)) out.add(b.src)
        out.also { shared = it }
    }
    @Volatile private var hidVer = -1; @Volatile private var hidSet: Set<Int> = emptySet()
    private fun hiddenCached(): Set<Int> { val v = version; if (hidVer != v) { hidSet = hiddenSources(); hidVer = v }; return hidSet }

    /** Tabanda gizlenecek kaynak kayıtlar: değişen ya da silinen yüklenmiş nesneler. */
    fun hiddenSources(): Set<Int> {
        val out = HashSet<Int>()
        for (i in baseEnts.indices) { val b = baseEnts[i] ?: continue; if (b.src < 0) continue
            val e = ents.getOrNull(i)
            if (e !== b || (e.layer < baseLayerColors.size && layers[e.layer].color != baseLayerColors[e.layer])) out.add(b.src) }
        return out
    }
    val layers = ArrayList<CadLayer>()
    /** Silinen nesneler null olur (indisler sabit kalır; geri alma için). */
    val ents = ArrayList<CadEnt?>()
    val blocks = HashMap<String, List<CadEnt>>()
    /** Çizgi tipleri (ad büyük harf anahtar); kaydederken LTYPE tablosuna yazılır. */
    val ltypes = LinkedHashMap<String, LineType>()
    /** Çizgi tipi genel ölçeği ($LTSCALE): kaydederken korunur */
    var ltScale = 1.0
    /** Yazı stilleri (ad büyük harf anahtar); dosyadan okunur, kaydederken STYLE tablosuna yazılır. */
    val styles = LinkedHashMap<String, TextStyle>()
    var current = 0
    @Volatile var version = 0; private set

    fun layerIndex(name: String, color: Int = 0xFFFFFFFF.toInt()): Int {
        val i = layers.indexOfFirst { it.name.equals(name, true) }
        if (i >= 0) { layers[i].removed = false; return i }
        layers.add(CadLayer(name, color)); return layers.size - 1
    }

    /** Etkin çizgi kalınlığı (1/100 mm; katmandan / varsayılan çözülür, ince = 0). */
    fun lwOf(e: CadEnt): Int { val v = if (e.lw >= 0) e.lw else layers.getOrNull(e.layer)?.lw ?: -3; return if (v < 0) 0 else v }
    fun colorOf(e: CadEnt): Int = if (e.color != 0 && e.color != CadEnt.BYBLOCK) e.color else layers.getOrNull(e.layer)?.color ?: -1
    fun visible(e: CadEnt) = layers.getOrNull(e.layer)?.visible != false
    fun editable(e: CadEnt) = !e.locked && layers.getOrNull(e.layer)?.let { it.visible && !it.locked } != false

    // ---------------------------------------------------------------- değişiklik ve geri alma
    /** Nesne değişikliği; [block] doluysa blok tanımı değişikliği ([idx] = −1, tanım önce / sonra). */
    class Change(val idx: Int, val before: CadEnt?, val after: CadEnt?, val block: String? = null, val bBefore: List<CadEnt>? = null, val bAfter: List<CadEnt>? = null,
                 /** katman değişikliği (ad / temizlendi): [li] katman sırası, öncesi ve sonrası */
                 val li: Int = -1, val lBefore: LayerState? = null, val lAfter: LayerState? = null)
    class LayerState(val name: String, val removed: Boolean)
    private fun applyLayer(li: Int, st: LayerState?) { val l = layers.getOrNull(li) ?: return; if (st == null) return; l.name = st.name; l.removed = st.removed }
    /** Katman adı / temizlenme durumu (geri alınabilir; açık [edit] içinde çağrılmalı). */
    fun layerEdit(li: Int, name: String, removed: Boolean) {
        val l = layers.getOrNull(li) ?: return
        val b = LayerState(l.name, l.removed); if (l.srcName == null && l.name != name) l.srcName = l.name; l.name = name; l.removed = removed
        pending?.add(Change(-1, null, null, li = li, lBefore = b, lAfter = LayerState(name, removed))); version++
    }
    /** Her katmanın nesne sayısı (model alanı) ve blok tanımlarında kullanılıp kullanılmadığı. */
    fun layerCounts(): IntArray { val c = IntArray(layers.size); for (e in ents) if (e != null && e.layer in c.indices) c[e.layer]++; return c }
    /** Blok tanımlarında kullanılan katmanlar (blok sürümü ve katman sayısı değişmedikçe önbellekten: büyük çizimde bütün bloklar açılmasın). */
    fun layersInBlocks(): BooleanArray {
        lib?.let { (v, u) -> if (v == blockVer * 31L + blocks.size && u.size == layers.size) return u.copyOf() }
        val u = BooleanArray(layers.size); blocks.values.forEach { l -> l.forEach { if (it.layer in u.indices) u[it.layer] = true } }
        lib = (blockVer * 31L + blocks.size) to u; return u.copyOf()
    }
    private var lib: Pair<Long, BooleanArray>? = null
    /** Geri alma adımı: komut adı, saat ve değişiklikler (akıllı geri alma zaman çizelgesi). */
    class Step(val label: String, val time: Long, val changes: List<Change>) {
        /** Adım numarası (oturumda artan; taslak başlangıcı bununla işaretlenir). */
        var serial = 0L
    }
    private val undoStack = ArrayList<Step>()
    private val redoStack = ArrayList<Step>()
    private var pending: ArrayList<Change>? = null
    private var serials = 0L
    /** Son kayıttan / taslak başlangıcından beri adımlar için. */
    val steps: List<Step> get() = undoStack
    val lastSerial get() = undoStack.lastOrNull()?.serial ?: 0L

    /** Bir komutun bütün değişiklikleri tek geri alma adımı olur. */
    fun edit(label: String = Tr("Düzenleme"), block: () -> Unit) {
        pending = ArrayList()
        try { block() } finally {
            val p = pending!!; pending = null
            if (p.isNotEmpty()) { undoStack.add(Step(label, System.currentTimeMillis(), p).also { it.serial = ++serials }); if (undoStack.size > 200) undoStack.removeAt(0); redoStack.clear() }
            version++
        }
    }

    /**
     * Akıllı geri alma: yalnızca [step] adımını geri alır (sonraki adımlar korunur). Adımın nesnesi sonradan
     * değiştiyse çakışma vardır, geri alınmaz ve false döner. Geri alma da yeni bir adımdır (yinelenebilir).
     */
    fun undoOnly(step: Step): Boolean {
        for (c in step.changes) if (c.li >= 0) { val l = layers.getOrNull(c.li); if (l == null || l.name != c.lAfter?.name || l.removed != c.lAfter.removed) return false }
            else if (c.block != null) { if (blocks[c.block] !== c.bAfter) return false } else if (ents.getOrNull(c.idx) !== c.after) return false
        edit(Tr("Geri alındı: {0}", step.label)) { for (c in step.changes.asReversed()) if (c.li >= 0) c.lBefore?.let { layerEdit(c.li, it.name, it.removed) } else if (c.block != null) setBlock(c.block, c.bBefore) else set(c.idx, c.before) }
        return true
    }

    /** Çizicinin yeniden kuracağı nesneler. */
    val changed: MutableSet<Int> = java.util.concurrent.ConcurrentHashMap.newKeySet()
    fun add(e: CadEnt): Int { ents.add(e); pending?.add(Change(ents.size - 1, null, e)); changed.add(ents.size - 1); return ents.size - 1 }
    fun set(i: Int, e: CadEnt?) { val old = ents[i]; ents[i] = e; pending?.add(Change(i, old, e)); changed.add(i) }
    fun remove(i: Int) = set(i, null)

    // ---------------------------------------------------------------- blok tanımı düzenleme
    /** Blok tanımları değişince artar (çizici / kutu önbellekleri bununla yenilenir). */
    @Volatile var blockVer = 0; private set
    private fun putBlock(key: String, def: List<CadEnt>?) { if (def == null) blocks.remove(key) else blocks[key] = def; blockInfos.clear(); blockVer++ }
    /** Blok tanımını değiştirir (geri alınabilir); null siler. */
    fun setBlock(name: String, def: List<CadEnt>?) {
        val k = name.uppercase(Locale.ROOT); val old = blocks[k]
        putBlock(k, def); pending?.add(Change(-1, null, null, k, old, def)); version++
    }
    /** Geri alma kaydına girmeden nesne yazar (blok düzenleme oturumunun geçici nesneleri). */
    fun quietSet(i: Int, e: CadEnt?) { ents[i] = e; changed.add(i); version++ }
    fun quietAdd(e: CadEnt): Int { ents.add(e); changed.add(ents.size - 1); version++; return ents.size - 1 }
    /** Seçim kapsamı: blok düzenlerken yalnız bu indisten sonrası (oturum nesneleri) seçilir; −1 kapalı. */
    var scopeFrom = -1
    fun inScope(i: Int) = scopeFrom < 0 || i >= scopeFrom

    /**
     * [serial] adımından sonraki adımları geri almadan siler (blok düzenleme oturumu tek adıma toplanırken).
     * Bu adımlardaki, [keep] dışında kalan nesne değişiklikleri ve blok değişiklikleri birleştirilip döner
     * (ilk "önce", son "sonra"): yeni toplu adıma yeniden yazılırlar, geri alma tutarlı kalır.
     */
    fun dropStepsAfter(serial: Long, keep: (Int) -> Boolean): List<Change> {
        val firstEnt = LinkedHashMap<Int, CadEnt?>(); val firstBlock = LinkedHashMap<String, List<CadEnt>?>()
        val dropped = undoStack.filter { it.serial > serial }
        for (st in dropped) for (c in st.changes) {
            if (c.li >= 0) continue
            if (c.block != null) { if (!firstBlock.containsKey(c.block)) firstBlock[c.block] = c.bBefore }
            else if (keep(c.idx) && !firstEnt.containsKey(c.idx)) firstEnt[c.idx] = c.before
        }
        undoStack.removeAll(dropped.toSet()); redoStack.clear(); version++
        val out = ArrayList<Change>()
        for ((i, b) in firstEnt) if (ents.getOrNull(i) !== b) out.add(Change(i, b, ents.getOrNull(i)))
        for ((k, b) in firstBlock) if (blocks[k] !== b) out.add(Change(-1, null, null, k, b, blocks[k]))
        return out
    }
    /** Birleştirilmiş değişiklikleri açık düzenleme adımına ekler (durum zaten uygulanmış). */
    fun record(cs: List<Change>) { val p = pending ?: return; p.addAll(cs); for (c in cs) if (c.block == null && c.li < 0) changed.add(c.idx) }

    /** [name] bloğunu (iç içe de olsa) kullanan blok mu. */
    fun usesBlock(blk: String?, name: String, depth: Int = 0): Boolean {
        val k = blk?.uppercase(Locale.ROOT) ?: return false
        if (k == name.uppercase(Locale.ROOT)) return true
        if (depth > 8) return false
        return blocks[k]?.any { it.type == CadEnt.T_INSERT && usesBlock(it.name, name, depth + 1) } == true
    }
    /** Çizimde (model alanında) bu bloğun yerleşim sayısı. */
    fun insertCount(name: String) = ents.count { it?.type == CadEnt.T_INSERT && it.name.equals(name, true) }
    /** Kullanılmayan blok adı: AGAC_1, AGAC_2… */
    fun uniqueBlockName(base: String): String { var k = 1; while (blocks.containsKey("${base}_$k".uppercase(Locale.ROOT))) k++; return "${base}_$k" }

    fun clearRedo() { redoStack.clear() }
    val canUndo get() = undoStack.isNotEmpty()
    val canRedo get() = redoStack.isNotEmpty()
    fun undo(): Boolean {
        val s = undoStack.removeLastOrNull() ?: return false
        for (c in s.changes.asReversed()) if (c.li >= 0) applyLayer(c.li, c.lBefore) else if (c.block != null) putBlock(c.block, c.bBefore) else { ents[c.idx] = c.before; changed.add(c.idx) }
        redoStack.add(s); version++; return true
    }
    fun redo(): Boolean {
        val s = redoStack.removeLastOrNull() ?: return false
        for (c in s.changes) if (c.li >= 0) applyLayer(c.li, c.lAfter) else if (c.block != null) putBlock(c.block, c.bAfter) else { ents[c.idx] = c.after; changed.add(c.idx) }
        undoStack.add(s); version++; return true
    }
    /** [serial] adımından sonraki bütün adımları geri alır (taslağı at). */
    fun undoTo(serial: Long) { while ((undoStack.lastOrNull()?.serial ?: 0L) > serial) if (!undo()) break; redoStack.clear() }
    val undoLabel get() = undoStack.lastOrNull()?.label
    val redoLabel get() = redoStack.lastOrNull()?.label
    fun touch() { version++ }

    fun liveCount() = ents.count { it != null }

    // ---------------------------------------------------------------- geometri

    /** Nesnenin çizgileri (dünya koordinatı): f(x1,y1,x2,y2). Yaylar parçalanır. Bloklar tanımından. */
    fun segments(e: CadEnt, f: (Double, Double, Double, Double) -> Unit) { segs(e, Affine.I, 0, f) }

    private fun segs(e: CadEnt, t: Affine, depth: Int, f: (Double, Double, Double, Double) -> Unit) {
        when (e.type) {
            CadEnt.T_LINE -> f(t.x(e.x(0), e.y(0)), t.y(e.x(0), e.y(0)), t.x(e.x(1), e.y(1)), t.y(e.x(1), e.y(1)))
            CadEnt.T_PLINE, CadEnt.T_FACE -> {
                val n = e.n; if (n < 2) return
                val segN = if (e.closed || e.type == CadEnt.T_FACE) n else n - 1
                for (i in 0 until segN) {
                    val j = (i + 1) % n
                    val b = e.bulge?.getOrNull(i) ?: 0.0
                    if (abs(b) < 1e-9) f(t.x(e.x(i), e.y(i)), t.y(e.x(i), e.y(i)), t.x(e.x(j), e.y(j)), t.y(e.x(j), e.y(j)))
                    else {
                        val pts = Geo2.bulgePoints(e.x(i), e.y(i), e.x(j), e.y(j), b)
                        for (k in 0 until pts.size / 2 - 1) f(t.x(pts[2 * k], pts[2 * k + 1]), t.y(pts[2 * k], pts[2 * k + 1]), t.x(pts[2 * k + 2], pts[2 * k + 3]), t.y(pts[2 * k + 2], pts[2 * k + 3]))
                    }
                }
            }
            CadEnt.T_CIRCLE, CadEnt.T_ARC -> {
                val cx = e.x(0); val cy = e.y(0)
                val s = if (e.type == CadEnt.T_CIRCLE) 0.0 else e.a0
                var en = if (e.type == CadEnt.T_CIRCLE) 360.0 else e.a1
                if (en <= s) en += 360.0
                val k = max(8, ceil((en - s) / 360.0 * 72).toInt())
                var px = cx + e.r * cos(Math.toRadians(s)); var py = cy + e.r * sin(Math.toRadians(s))
                for (q in 1..k) {
                    val a = Math.toRadians(s + (en - s) * q / k)
                    val nx = cx + e.r * cos(a); val ny = cy + e.r * sin(a)
                    f(t.x(px, py), t.y(px, py), t.x(nx, ny), t.y(nx, ny)); px = nx; py = ny
                }
            }
            CadEnt.T_POINT -> {
                // küçük artı (ekranda nokta olarak ayrıca çizilir)
            }
            CadEnt.T_INSERT -> {
                if (depth > 8) return
                val b = blocks[e.name?.uppercase(Locale.ROOT)] ?: return
                val m = t.then(insertTf(e))
                val g = clipped(e, m, f)
                for (c in b) segs(c, m, depth + 1, g)
            }
            CadEnt.T_RAW -> {
                val l = e.rawLines ?: return
                var k = 0
                while (k + 3 < l.size) {
                    if (l[k].isNaN() || l[k + 2].isNaN()) { k += 2; continue }
                    f(t.x(l[k], l[k + 1]), t.y(l[k], l[k + 1]), t.x(l[k + 2], l[k + 3]), t.y(l[k + 2], l[k + 3])); k += 2
                }
            }
        }
    }

    /**
     * Taramanın görüntüsü (GNSS ekranındaki gibi): desenli taramada desen çizgileri [seg], düz dolguda üçgenler
     * [tri] (döngü başına x,y×3…). [t]: nesne → çıktı dönüşümü.
     */
    /** Dolu dörtgen (DXF SOLID / TRACE; OLE'den gelen Excel hücre dolguları da böyle): iki üçgen, yoksa null. */
    fun solidTris(e: CadEnt, t: Affine): DoubleArray? {
        if (e.meta?.kind != "SOLID" || e.n < 3 || e.type != CadEnt.T_PLINE) return null
        val x = { i: Int -> t.x(e.x(i), e.y(i)) }; val y = { i: Int -> t.y(e.x(i), e.y(i)) }
        return if (e.n >= 4) doubleArrayOf(x(0), y(0), x(1), y(1), x(2), y(2), x(0), y(0), x(2), y(2), x(3), y(3))
        else doubleArrayOf(x(0), y(0), x(1), y(1), x(2), y(2))
    }

    fun hatchDraw(e: CadEnt, t: Affine, seg: (Double, Double, Double, Double) -> Unit, tri: ((DoubleArray) -> Unit)?) {
        val h = e.hatch ?: return
        val m = t.then(e.hatchTf ?: Affine.I)
        if (h.solid) {
            if (tri == null) return
            for (lp in h.loops) {
                val w = DoubleArray(lp.size) { i -> if (i % 2 == 0) m.x(lp[i], lp[i + 1]) else m.y(lp[i - 1], lp[i]) }
                val ix = Triangulate.earClip(w); if (ix.isEmpty()) continue
                tri(DoubleArray(ix.size * 2) { q -> w[2 * ix[q / 2] + (q and 1)] })
            }
            return
        }
        HatchGeo.pattern(h) { x1, y1, x2, y2 -> seg(m.x(x1, y1), m.y(x1, y1), m.x(x2, y2), m.y(x2, y2)) }
    }

    /**
     * Blok içeriği çizim için (GNSS ekranındaki kurallarla): f(x1,y1,x2,y2, renk, kalınlık), blok yerel koordinatında.
     * renk: ARGB ya da [CadEnt.BYBLOCK] (çizerken yerleşimin rengini alır; "0" katmanındaki katman renkliler de);
     * kalınlık: 1/100 mm ya da −1 (yerleşiminki). Gizli katmandaki nesneler atlanır; [clip] ve iç içe XCLIP uygulanır.
     */
    /** [fill]: (üçgenler, renk, keep) — keep: SOLID dolgusu (taramalar kapalıyken de çizilir). */
    fun blockDraw(name: String, clip: DoubleArray?, fill: ((DoubleArray, Int, Boolean) -> Unit)? = null, f: (Double, Double, Double, Double, Int, Int) -> Unit) {
        val list = blocks[name.uppercase(Locale.ROOT)] ?: return
        val cl = clip?.let { listOf(it) }
        val top: (Double, Double, Double, Double, Int, Int) -> Unit = if (cl == null) f else { x1, y1, x2, y2, c, w ->
            val iv = XClip.clipSeg(cl, x1, y1, x2, y2); var k = 0
            while (k + 1 < iv.size) { val a = iv[k]; val b = iv[k + 1]; f(x1 + (x2 - x1) * a, y1 + (y2 - y1) * a, x1 + (x2 - x1) * b, y1 + (y2 - y1) * b, c, w); k += 2 }
        }
        val fillTop: ((DoubleArray, Int, Boolean) -> Unit)? = if (fill == null || clip == null) fill else { tr, cc, kp -> fill(triIn(tr, clip), cc, kp) }
        for (c in list) bDraw(c, Affine.I, CadEnt.BYBLOCK, -1, 1, top, fillTop)
    }

    /** Ağırlık merkezi sınırın içinde kalan üçgenler. */
    private fun triIn(tr: DoubleArray, poly: DoubleArray): DoubleArray {
        val out = DoubleArrayBuf(); var i = 0
        while (i + 5 < tr.size) { if (XClip.inPoly(poly, (tr[i] + tr[i + 2] + tr[i + 4]) / 3, (tr[i + 1] + tr[i + 3] + tr[i + 5]) / 3)) for (q in 0..5) out.add(tr[i + q]); i += 6 }
        return out.toArray()
    }

    private fun bDraw(c: CadEnt, t: Affine, inhColor: Int, inhLw: Int, depth: Int, f: (Double, Double, Double, Double, Int, Int) -> Unit,
                      fill: ((DoubleArray, Int, Boolean) -> Unit)?) {
        if (depth > 8 || c.type == CadEnt.T_TEXT || c.type == CadEnt.T_POINT) return
        val l = layers.getOrNull(c.layer)
        val layer0 = l == null || l.name == "0"
        if (!layer0 && !l!!.visible) return
        val col = when { c.color == CadEnt.BYBLOCK -> inhColor; c.color != 0 -> c.color; layer0 -> inhColor; else -> l!!.color }
        val lw = when { c.lw >= 0 -> c.lw; layer0 -> inhLw; else -> if (l!!.lw >= 0) l.lw else 0 }
        if (c.type == CadEnt.T_INSERT) {
            val b = blocks[c.name?.uppercase(Locale.ROOT)] ?: return
            val m = t.then(insertTf(c))
            val g: (Double, Double, Double, Double, Int, Int) -> Unit = c.clip?.let { cp ->
                val cl = listOf(DoubleArray(cp.size) { i -> if (i % 2 == 0) m.x(cp[i], cp[i + 1]) else m.y(cp[i - 1], cp[i]) })
                val w: (Double, Double, Double, Double, Int, Int) -> Unit = { x1, y1, x2, y2, cc, ww -> val iv = XClip.clipSeg(cl, x1, y1, x2, y2); var k = 0
                    while (k + 1 < iv.size) { val a = iv[k]; val bb = iv[k + 1]; f(x1 + (x2 - x1) * a, y1 + (y2 - y1) * a, x1 + (x2 - x1) * bb, y1 + (y2 - y1) * bb, cc, ww); k += 2 } }
                w
            } ?: f
            // iç içe kırpmada dolgu üçgeni ağırlık merkezine göre (GNSS ekranındaki gibi)
            val fl2: ((DoubleArray, Int, Boolean) -> Unit)? = if (fill == null) null else c.clip?.let { cp ->
                val pl = DoubleArray(cp.size) { i -> if (i % 2 == 0) m.x(cp[i], cp[i + 1]) else m.y(cp[i - 1], cp[i]) }
                val r: (DoubleArray, Int, Boolean) -> Unit = { tr, cc, kp -> fill(triIn(tr, pl), cc, kp) }
                r
            } ?: fill
            for (q in b) bDraw(q, m, col, lw, depth + 1, g, fl2)
            return
        }
        if (c.hatch != null) { hatchDraw(c, t, { x1, y1, x2, y2 -> f(x1, y1, x2, y2, col, lw) }, fill?.let { fl -> { tr: DoubleArray -> fl(tr, col, false) } }); return }
        if (fill != null) solidTris(c, t)?.let { fill(it, col, true) }
        segs(c, t, depth) { x1, y1, x2, y2 -> f(x1, y1, x2, y2, col, lw) }
    }

    /** XCLIP'li yerleşimde parçaları sınırla kırpan sarmalayıcı ([m]: blok yerel → çıktı); kırpma yoksa [f]. */
    private fun clipped(e: CadEnt, m: Affine, f: (Double, Double, Double, Double) -> Unit): (Double, Double, Double, Double) -> Unit {
        val c = e.clip ?: return f
        val cl = listOf(DoubleArray(c.size) { i -> if (i % 2 == 0) m.x(c[i], c[i + 1]) else m.y(c[i - 1], c[i]) })
        return { x1, y1, x2, y2 ->
            val iv = XClip.clipSeg(cl, x1, y1, x2, y2)
            var k = 0
            while (k + 1 < iv.size) { val a = iv[k]; val b = iv[k + 1]
                f(x1 + (x2 - x1) * a, y1 + (y2 - y1) * a, x1 + (x2 - x1) * b, y1 + (y2 - y1) * b); k += 2 }
        }
    }

    fun insertTf(e: CadEnt): Affine = Affine.translate(e.x(0), e.y(0)).then(Affine.rotate(e.rot)).then(Affine.scale(e.sx, e.sy))

    /** Sınır kutusu (x0,y0,x1,y1). */
    fun bbox(e: CadEnt): DoubleArray {
        val b = doubleArrayOf(Double.MAX_VALUE, Double.MAX_VALUE, -Double.MAX_VALUE, -Double.MAX_VALUE)
        fun inc(x: Double, y: Double) { if (x < b[0]) b[0] = x; if (y < b[1]) b[1] = y; if (x > b[2]) b[2] = x; if (y > b[3]) b[3] = y }
        when (e.type) {
            CadEnt.T_POINT -> inc(e.x(0), e.y(0))
            CadEnt.T_TEXT -> { inc(e.x(0), e.y(0)); val w = (e.text?.length ?: 1) * e.h * 0.6; val a = Math.toRadians(e.rot)
                inc(e.x(0) + w * cos(a), e.y(0) + w * sin(a)); inc(e.x(0) - e.h * sin(a), e.y(0) + e.h * cos(a)) }
            CadEnt.T_INSERT -> { val bi = blockInfo(e.name); if (bi != null && bi.box[0] <= bi.box[2]) { val m = insertTf(e); var q = bi.box
                // kırpılmışsa: blok kutusu ile kırpma sınırının kutusunun kesişimi
                e.clip?.let { c -> var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
                    for (i in 0 until c.size / 2) { x0 = min(x0, c[2 * i]); x1 = max(x1, c[2 * i]); y0 = min(y0, c[2 * i + 1]); y1 = max(y1, c[2 * i + 1]) }
                    q = doubleArrayOf(max(q[0], x0), max(q[1], y0), min(q[2], x1), min(q[3], y1)) }
                if (q[0] <= q[2] && q[1] <= q[3]) for ((px, py) in listOf(q[0] to q[1], q[2] to q[1], q[2] to q[3], q[0] to q[3])) inc(m.x(px, py), m.y(px, py)) } }
            else -> segments(e) { x1, y1, x2, y2 -> inc(x1, y1); inc(x2, y2) }
        }
        if (b[0] > b[2] && e.n > 0) { inc(e.x(0), e.y(0)) }
        return b
    }

    /** Noktanın nesneye uzaklığı (seçim). */
    fun dist(e: CadEnt, x: Double, y: Double, near: Double = Double.POSITIVE_INFINITY): Double {
        var d = Double.MAX_VALUE
        when (e.type) {
            CadEnt.T_POINT -> d = hypot(e.x(0) - x, e.y(0) - y)
            CadEnt.T_TEXT -> { val b = bbox(e); d = if (x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3]) 0.0 else hypot(max(b[0] - x, max(0.0, x - b[2])), max(b[1] - y, max(0.0, y - b[3]))) }
            CadEnt.T_INSERT -> { val r = if (near.isInfinite()) Double.MAX_VALUE / 4 else near
                segmentsIn(e, x - r, y - r, x + r, y + r) { x1, y1, x2, y2 -> val q = Geom.segDist(x, y, x1, y1, x2, y2); if (q < d) d = q } }
            else -> segments(e) { x1, y1, x2, y2 -> val q = Geom.segDist(x, y, x1, y1, x2, y2); if (q < d) d = q }
        }
        return d
    }

    // ---------------------------------------------------------------- blok önbelleği
    /** Blok tanımının yerel kutusu, toplam parça sayısı, çocuk kutuları ve örnek noktaları (bir kez hesaplanır). */
    class BlockInfo(val box: DoubleArray, val count: Long, private val childBoxes: Array<DoubleArray?>?, val sx: DoubleArray, val sy: DoubleArray,
                    /** büyük çizimde çocuk kutuları düz dizide: kutu köşesine göre float, dışa yuvarlanmış (NaN: boş) */
                    private val cbF: FloatArray? = null) {
        /** [i]. çocuğun kutusu [out]'a; yoksa false. */
        fun child(i: Int, out: DoubleArray): Boolean {
            val f = cbF
            if (f != null) { if (4 * i + 3 >= f.size || f[4 * i].isNaN()) return false
                out[0] = box[0] + f[4 * i]; out[1] = box[1] + f[4 * i + 1]; out[2] = box[0] + f[4 * i + 2]; out[3] = box[1] + f[4 * i + 3]; return true }
            val b = childBoxes?.getOrNull(i) ?: return false
            System.arraycopy(b, 0, out, 0, 4); return true
        }
    }
    private val blockInfos = HashMap<String, BlockInfo?>()

    fun blockInfo(name: String?): BlockInfo? {
        val key = name?.uppercase(Locale.ROOT) ?: return null
        if (blockInfos.containsKey(key)) return blockInfos[key]
        blockInfos[key] = null                                   // kendini içeren blok koruması
        val list = blocks[key] ?: return null
        val big = list is LazyBlock   // çok büyük çizim: özet bilgiler küçük tutulur
        val cb = arrayOfNulls<DoubleArray>(list.size)
        val box = doubleArrayOf(Double.MAX_VALUE, Double.MAX_VALUE, -Double.MAX_VALUE, -Double.MAX_VALUE)
        var count = 0L
        val rnd = java.util.Random(7); val cap = if (big && blocks.size > 5000) 48 else 3000   // binlerce blokta örnekler yığını doldurmasın
        val sx = DoubleArray(cap); val sy = DoubleArray(cap); var seen = 0L; var ns = 0
        fun sample(x: Double, y: Double, w: Long = 1) { var k = 0L; while (k < w) { seen++
            if (ns < cap) { sx[ns] = x; sy[ns] = y; ns++ } else { val j = (rnd.nextDouble() * seen).toLong(); if (j < cap) { sx[j.toInt()] = x; sy[j.toInt()] = y } }; k++ } }
        for ((i, c) in list.withIndex()) {
            val b = bbox(c); cb[i] = b
            if (b[0] <= b[2]) { box[0] = min(box[0], b[0]); box[1] = min(box[1], b[1]); box[2] = max(box[2], b[2]); box[3] = max(box[3], b[3]) }
            if (c.type == CadEnt.T_INSERT) {
                val ci = blockInfo(c.name) ?: continue
                count += ci.count
                val m = insertTf(c); val per = max(1L, ci.count / max(1, ci.sx.size))
                for (k in ci.sx.indices) sample(m.x(ci.sx[k], ci.sy[k]), m.y(ci.sx[k], ci.sy[k]), min(per, 64))
            } else if (c.type != CadEnt.T_TEXT) {
                segments(c) { x1, y1, x2, y2 -> count++; sample((x1 + x2) / 2, (y1 + y2) / 2) }
                if (c.type == CadEnt.T_POINT) { count++; sample(c.x(0), c.y(0)) }
            }
        }
        val bi = if (!big) BlockInfo(box, count, cb, sx.copyOf(ns), sy.copyOf(ns)) else {
            val f = FloatArray(4 * cb.size)
            for (i in cb.indices) { val b = cb[i]
                if (b == null || b[0] > b[2]) { f[4 * i] = Float.NaN; continue }
                f[4 * i] = Math.nextDown((b[0] - box[0]).toFloat()); f[4 * i + 1] = Math.nextDown((b[1] - box[1]).toFloat())
                f[4 * i + 2] = Math.nextUp((b[2] - box[0]).toFloat()); f[4 * i + 3] = Math.nextUp((b[3] - box[1]).toFloat()) }
            BlockInfo(box, count, null, sx.copyOf(ns), sy.copyOf(ns), f)
        }
        blockInfos[key] = bi
        return bi
    }

    /**
     * Kutuyla kesişebilecek parçalar: bloklarda yalnızca kutuya değen çocuklara inilir (büyük iç içe bloklarda
     * seçim, yakalama ve kesişim hızlı kalır). Blok dışı nesnelerde tüm parçalar verilir.
     */
    fun segmentsIn(e: CadEnt, qx0: Double, qy0: Double, qx1: Double, qy1: Double, f: (Double, Double, Double, Double) -> Unit) =
        segsIn(e, Affine.I, qx0, qy0, qx1, qy1, 0, f)

    private fun segsIn(e: CadEnt, t: Affine, qx0: Double, qy0: Double, qx1: Double, qy1: Double, depth: Int, f: (Double, Double, Double, Double) -> Unit) {
        if (e.type != CadEnt.T_INSERT) { segs(e, t, depth, f); return }
        if (depth > 8) return
        val bi = blockInfo(e.name) ?: return
        val list = blocks[e.name?.uppercase(Locale.ROOT)] ?: return
        val m = t.then(insertTf(e))
        val inv = m.inverse() ?: return
        val g = clipped(e, m, f)
        var lx0 = Double.MAX_VALUE; var ly0 = Double.MAX_VALUE; var lx1 = -Double.MAX_VALUE; var ly1 = -Double.MAX_VALUE
        for ((px, py) in listOf(qx0 to qy0, qx1 to qy0, qx1 to qy1, qx0 to qy1)) { val x = inv.x(px, py); val y = inv.y(px, py)
            lx0 = min(lx0, x); ly0 = min(ly0, y); lx1 = max(lx1, x); ly1 = max(ly1, y) }
        val b = DoubleArray(4)
        for ((i, c) in list.withIndex()) {
            if (!bi.child(i, b)) continue
            if (b[0] > b[2] || b[0] > lx1 || b[2] < lx0 || b[1] > ly1 || b[3] < ly0) continue
            segsIn(c, m, qx0, qy0, qx1, qy1, depth + 1, g)
        }
    }

    /** Nesnenin parça sayısı (bloklarda önbellekten). */
    fun segCount(e: CadEnt): Long = when (e.type) {
        CadEnt.T_INSERT -> blockInfo(e.name)?.count ?: 0L
        CadEnt.T_TEXT -> 0L
        CadEnt.T_POINT -> 1L
        else -> { var k = 0L; segments(e) { _, _, _, _ -> k++ }; k }
    }

    /** Çizgi uzunluğu ve (kapalıysa) alanı. */
    fun length(e: CadEnt): Double { var s = 0.0; segments(e) { a, b, c, d -> s += hypot(c - a, d - b) }; return s }
    fun area(e: CadEnt): Double = when {
        e.type == CadEnt.T_CIRCLE -> PI * e.r * e.r
        e.type == CadEnt.T_PLINE && e.closed -> { val xs = ArrayList<Double>(); segments(e) { a, b, _, _ -> xs.add(a); xs.add(b) }; abs(Geom.area(xs.toDoubleArray())) }
        else -> 0.0
    }

    /** Kapalı alanın köşeleri (yaylar parçalanmış), x,y. */
    fun polygonXY(e: CadEnt): DoubleArray { val xs = ArrayList<Double>(); segments(e) { a, b, _, _ -> xs.add(a); xs.add(b) }; return xs.toDoubleArray() }

    /** Köşe noktaları (yakalama ve tutamaçlar): x, y, z, nesne köşe no. */
    fun vertices(e: CadEnt, f: (Double, Double, Double, Int) -> Unit) {
        when (e.type) {
            CadEnt.T_LINE, CadEnt.T_PLINE, CadEnt.T_FACE, CadEnt.T_POINT, CadEnt.T_TEXT, CadEnt.T_INSERT -> for (i in 0 until e.n) f(e.x(i), e.y(i), e.z(i), i)
            CadEnt.T_CIRCLE -> { f(e.x(0), e.y(0), e.z(0), 0); for (k in 0..3) { val a = k * PI / 2; f(e.x(0) + e.r * cos(a), e.y(0) + e.r * sin(a), e.z(0), -1) } }
            CadEnt.T_ARC -> { f(e.x(0), e.y(0), e.z(0), 0); val a = Math.toRadians(e.a0); val b = Math.toRadians(e.a1)
                f(e.x(0) + e.r * cos(a), e.y(0) + e.r * sin(a), e.z(0), -1); f(e.x(0) + e.r * cos(b), e.y(0) + e.r * sin(b), e.z(0), -1) }
        }
    }

    // ---------------------------------------------------------------- dönüşümler

    /** Nesneye düzlem dönüşümü uygular (taşı, döndür, ölçekle, aynala). */
    fun transform(e: CadEnt, t: Affine): CadEnt {
        val o = e.copy()
        for (i in 0 until o.n) { val x = o.p[3 * i]; val y = o.p[3 * i + 1]; o.p[3 * i] = t.x(x, y); o.p[3 * i + 1] = t.y(x, y) }
        val mirror = t.det < 0
        val s = sqrt(abs(t.det))
        val rotDeg = Math.toDegrees(atan2(t.b, t.a))
        when (o.type) {
            CadEnt.T_CIRCLE -> o.r *= s
            CadEnt.T_ARC -> {
                o.r *= s
                // açıları dönüşmüş uç noktalarından
                val p0 = doubleArrayOf(e.x(0) + e.r * cos(Math.toRadians(e.a0)), e.y(0) + e.r * sin(Math.toRadians(e.a0)))
                val p1 = doubleArrayOf(e.x(0) + e.r * cos(Math.toRadians(e.a1)), e.y(0) + e.r * sin(Math.toRadians(e.a1)))
                var a0 = Math.toDegrees(atan2(t.y(p0[0], p0[1]) - o.y(0), t.x(p0[0], p0[1]) - o.x(0)))
                var a1 = Math.toDegrees(atan2(t.y(p1[0], p1[1]) - o.y(0), t.x(p1[0], p1[1]) - o.x(0)))
                if (mirror) { val k = a0; a0 = a1; a1 = k }
                o.a0 = a0; o.a1 = a1
            }
            CadEnt.T_TEXT -> { o.h *= s; o.rot = e.rot + rotDeg
                o.meta?.let { m -> m.p2?.let { q -> val x = q[0]; val y = q[1]; q[0] = t.x(x, y); q[1] = t.y(x, y) }; m.mwidth *= s } }
            CadEnt.T_INSERT -> { o.rot = e.rot + rotDeg; o.sx *= s; o.sy *= s * (if (mirror) -1 else 1) }
            CadEnt.T_PLINE -> { if (mirror) o.bulge = o.bulge?.let { b -> DoubleArray(b.size) { -b[it] } }; o.meta?.let { it.width *= s } }
            CadEnt.T_RAW -> { o.rawLines = o.rawLines?.let { l -> DoubleArray(l.size) { k -> if (l[k].isNaN()) Double.NaN else if (k % 2 == 0) t.x(l[k], l[k + 1]) else t.y(l[k - 1], l[k]) } }
                if (o.hatch != null) o.hatchTf = t.then(e.hatchTf ?: Affine.I) }
        }
        return o
    }

    /** Patlatma: çoklu çizgi → doğru / yay; blok → içindeki nesneler (yerleşime göre); diğerleri değişmez. */
    fun explode(e: CadEnt): List<CadEnt> {
        val out = ArrayList<CadEnt>()
        when (e.type) {
            CadEnt.T_PLINE -> {
                val n = e.n; val segN = if (e.closed) n else n - 1
                for (i in 0 until segN) {
                    val j = (i + 1) % n
                    val b = e.bulge?.getOrNull(i) ?: 0.0
                    if (abs(b) < 1e-9) out.add(CadEnt(CadEnt.T_LINE, e.layer, e.color, doubleArrayOf(e.x(i), e.y(i), e.z(i), e.x(j), e.y(j), e.z(j))))
                    else {
                        val a = Geo2.bulgeArc(e.x(i), e.y(i), e.x(j), e.y(j), b)
                        out.add(CadEnt(CadEnt.T_ARC, e.layer, e.color, doubleArrayOf(a[0], a[1], e.z(i)), r = a[2], a0 = a[3], a1 = a[4]))
                    }
                }
            }
            CadEnt.T_INSERT -> {
                val b = blocks[e.name?.uppercase(Locale.ROOT)] ?: return listOf(e)
                val t = insertTf(e)
                for (c in b) {
                    val k = transform(c, t)
                    // blok içinde "0" katmanı yerleşimin katmanını alır
                    if (layers.getOrNull(k.layer)?.name == "0") { k.layer = e.layer; if (k.color == 0) k.color = e.color }
                    if (k.color == CadEnt.BYBLOCK) k.color = e.color
                    for (q in 0 until k.n) k.p[3 * q + 2] += e.z(0)
                    out.add(k)
                }
            }
            CadEnt.T_FACE -> out.add(CadEnt(CadEnt.T_PLINE, e.layer, e.color, e.p.copyOf(), closed = true))
            else -> out.add(e)
        }
        return out
    }

    /** Öteleme (offset): doğru, çoklu çizgi (düz parçalar), daire, yay. [side] > 0 sol, < 0 sağ. */
    fun offset(e: CadEnt, d: Double, side: Double): CadEnt? {
        val o = e.copy()
        when (e.type) {
            CadEnt.T_LINE -> { val dx = e.x(1) - e.x(0); val dy = e.y(1) - e.y(0); val l = hypot(dx, dy); if (l < 1e-12) return null
                val nx = -dy / l * d * side; val ny = dx / l * d * side
                for (i in 0..1) { o.p[3 * i] += nx; o.p[3 * i + 1] += ny } }
            CadEnt.T_CIRCLE, CadEnt.T_ARC -> { o.r = e.r + d * side; if (o.r <= 0) return null }
            CadEnt.T_PLINE -> {
                if (e.bulge?.any { abs(it) > 1e-9 } == true) return null
                val n = e.n
                for (i in 0 until n) {
                    val ip = if (i > 0) i - 1 else if (e.closed) n - 1 else -1
                    val inx = if (i < n - 1) i + 1 else if (e.closed) 0 else -1
                    var nx = 0.0; var ny = 0.0; var c = 1.0
                    var n1x = 0.0; var n1y = 0.0; var n2x = 0.0; var n2y = 0.0
                    if (ip >= 0) { val dx = e.x(i) - e.x(ip); val dy = e.y(i) - e.y(ip); val l = hypot(dx, dy).coerceAtLeast(1e-12); n1x = -dy / l; n1y = dx / l }
                    if (inx >= 0) { val dx = e.x(inx) - e.x(i); val dy = e.y(inx) - e.y(i); val l = hypot(dx, dy).coerceAtLeast(1e-12); n2x = -dy / l; n2y = dx / l }
                    nx = n1x + n2x; ny = n1y + n2y
                    val l = hypot(nx, ny)
                    if (l < 1e-9) { nx = n2x; ny = n2y } else { nx /= l; ny /= l
                        if (ip >= 0 && inx >= 0) c = (nx * n2x + ny * n2y).coerceAtLeast(0.2) }
                    o.p[3 * i] = e.x(i) + nx * d * side / c; o.p[3 * i + 1] = e.y(i) + ny * d * side / c
                }
            }
            else -> return null
        }
        return o
    }

    // ---------------------------------------------------------------- uzamsal dizin

    private var idxVer = -1
    private var grid: Grid? = null
    private class Grid(val x0: Double, val y0: Double, val cell: Double, val nx: Int, val ny: Int, val start: IntArray, val items: IntArray, val boxes: Array<DoubleArray?>)

    private fun index(): Grid {
        grid?.let { if (idxVer == version) return it }
        val boxes = Array(ents.size) { i -> ents[i]?.let { bbox(it) } }
        var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (b in boxes) if (b != null && b[0] <= b[2]) { x0 = min(x0, b[0]); y0 = min(y0, b[1]); x1 = max(x1, b[2]); y1 = max(y1, b[3]) }
        if (x0 > x1) { x0 = 0.0; y0 = 0.0; x1 = 1.0; y1 = 1.0 }
        fullBox = doubleArrayOf(x0, y0, x1, y1)
        (robustSamples() ?: robust(boxes))?.let { x0 = it[0]; y0 = it[1]; x1 = it[2]; y1 = it[3] }
        viewBox = doubleArrayOf(x0, y0, x1, y1)
        val cell = max(max(x1 - x0, y1 - y0) / 256, 1e-6)
        val nx = ((x1 - x0) / cell).toInt() + 1; val ny = ((y1 - y0) / cell).toInt() + 1
        val count = IntArray(nx * ny + 1)
        fun span(b: DoubleArray, f: (Int) -> Unit) {
            val a = ((b[0] - x0) / cell).toInt().coerceIn(0, nx - 1); val c = ((b[2] - x0) / cell).toInt().coerceIn(0, nx - 1)
            val d = ((b[1] - y0) / cell).toInt().coerceIn(0, ny - 1); val e = ((b[3] - y0) / cell).toInt().coerceIn(0, ny - 1)
            if ((c - a + 1).toLong() * (e - d + 1) > 4096) { f(-1); return }
            for (y in d..e) for (x in a..c) f(y * nx + x)
        }
        val big = ArrayList<Int>()
        for ((i, b) in boxes.withIndex()) if (b != null && b[0] <= b[2]) span(b) { if (it >= 0) count[it + 1]++ else big.add(i) }
        for (k in 1 until count.size) count[k] += count[k - 1]
        val items = IntArray(count.last()); val fill = count.copyOf()
        for ((i, b) in boxes.withIndex()) if (b != null && b[0] <= b[2]) span(b) { if (it >= 0) items[fill[it]++] = i }
        bigItems = big.toIntArray()
        val g = Grid(x0, y0, cell, nx, ny, count, items, boxes)
        grid = g; idxVer = version
        return g
    }
    private var bigItems = IntArray(0)
    private var fullBox = doubleArrayOf(0.0, 0.0, 1.0, 1.0)
    private var viewBox = fullBox

    /**
     * Uzakta tek tük duran nesneleri (0,0'da unutulmuş nokta, bozuk blok) dışarıda bırakan kutu: nesne merkezlerinin
     * %0,5–%99,5 dilimi biraz genişletilir; bu kutu tüm kutunun dörtte birinden büyükse null (gerek yok).
     */
    private fun robust(boxes: Array<DoubleArray?>): DoubleArray? {
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>()
        for (b in boxes) if (b != null && b[0] <= b[2]) { xs.add((b[0] + b[2]) / 2); ys.add((b[1] + b[3]) / 2) }
        val n = xs.size; if (n < 20) return null
        val sx = xs.toDoubleArray(); val sy = ys.toDoubleArray(); sx.sort(); sy.sort()
        val lo = (n * 0.005).toInt(); val hi = n - 1 - lo
        val w = sx[hi] - sx[lo]; val h = sy[hi] - sy[lo]
        val ex0 = sx[lo] - w * 0.25 - 1; val ex1 = sx[hi] + w * 0.25 + 1; val ey0 = sy[lo] - h * 0.25 - 1; val ey1 = sy[hi] + h * 0.25 + 1
        var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
        for (b in boxes) if (b != null && b[0] <= b[2]) {
            val cx = (b[0] + b[2]) / 2; val cy = (b[1] + b[3]) / 2
            if (cx < ex0 || cx > ex1 || cy < ey0 || cy > ey1) continue
            x0 = min(x0, max(b[0], ex0)); y0 = min(y0, max(b[1], ey0)); x1 = max(x1, min(b[2], ex1)); y1 = max(y1, min(b[3], ey1))
        }
        if (x0 > x1) return null
        val f = fullBox
        val fa = max(f[2] - f[0], 1e-9) * max(f[3] - f[1], 1e-9); val va = max(x1 - x0, 1e-9) * max(y1 - y0, 1e-9)
        return if (va > fa * 0.25) null else doubleArrayOf(x0, y0, x1, y1)
    }

    /**
     * Çizgi parçası düzeyinde ayıklama (az sayıda nesnenin büyük bloklar içerdiği çizimler): parça orta noktalarından
     * en çok ~150 bin örnek; %0,5–%99,5 dilimi %5 genişletilir. Tüm kutunun dörtte birinden küçükse kullanılır.
     */
    private fun robustSamples(): DoubleArray? {
        var total = 0L
        val counts = LongArray(ents.size) { i -> ents[i]?.let { if (visible(it)) segCount(it) else 0L } ?: 0L }
        for (c in counts) total += c
        if (total < 50) return null
        val budget = 150_000.0
        val xs = ArrayList<Double>(); val ys = ArrayList<Double>()
        val stride = max(1L, (total / budget).toLong()); var k = 0L
        for ((i, e) in ents.withIndex()) {
            if (e == null || counts[i] == 0L) continue
            if (e.type == CadEnt.T_INSERT) {
                val bi = blockInfo(e.name) ?: continue; val m = insertTf(e)
                val want = max(1, min(bi.sx.size.toLong(), (counts[i] * budget / total).toLong() + 1).toInt())
                val step = max(1, bi.sx.size / want)
                val cl = e.clip
                var j = 0; while (j < bi.sx.size) { if (cl == null || XClip.inPoly(cl, bi.sx[j], bi.sy[j])) { xs.add(m.x(bi.sx[j], bi.sy[j])); ys.add(m.y(bi.sx[j], bi.sy[j])) }; j += step }
            } else if (e.type == CadEnt.T_POINT) { if (k++ % stride == 0L) { xs.add(e.x(0)); ys.add(e.y(0)) } }
            else segments(e) { a, b, c, d -> if (k++ % stride == 0L) { xs.add((a + c) / 2); ys.add((b + d) / 2) } }
        }
        val n = xs.size; if (n < 20) return null
        val sx = xs.toDoubleArray(); val sy = ys.toDoubleArray(); sx.sort(); sy.sort()
        val lo = (n * 0.005).toInt(); val hi = n - 1 - lo
        val w = max(sx[hi] - sx[lo], 1.0); val h = max(sy[hi] - sy[lo], 1.0)
        val b = doubleArrayOf(sx[lo] - w * 0.05, sy[lo] - h * 0.05, sx[hi] + w * 0.05, sy[hi] + h * 0.05)
        val f = fullBox
        val fa = max(f[2] - f[0], 1e-9) * max(f[3] - f[1], 1e-9); val va = (b[2] - b[0]) * (b[3] - b[1])
        return if (va > fa * 0.25) null else b
    }

    /** Kutuyla kesişebilecek nesneler. */
    fun query(qx0: Double, qy0: Double, qx1: Double, qy1: Double, f: (Int) -> Unit) {
        val g = index()
        val seen = HashSet<Int>()
        for (i in bigItems) if (seen.add(i)) f(i)
        val a = ((qx0 - g.x0) / g.cell).toInt().coerceIn(0, g.nx - 1); val c = ((qx1 - g.x0) / g.cell).toInt().coerceIn(0, g.nx - 1)
        val d = ((qy0 - g.y0) / g.cell).toInt().coerceIn(0, g.ny - 1); val e = ((qy1 - g.y0) / g.cell).toInt().coerceIn(0, g.ny - 1)
        for (y in d..e) for (x in a..c) { val cc = y * g.nx + x; for (k in g.start[cc] until g.start[cc + 1]) { val i = g.items[k]; if (seen.add(i)) f(i) } }
    }

    /** En yakın nesne (r içinde), [filter] uygunsa. */
    /** Dokunulan yerdeki seçilebilir nesneler, yakından uzağa: (nesne, uzaklık). */
    fun pickAll(x: Double, y: Double, r: Double): List<Pair<Int, Double>> {
        val out = ArrayList<Pair<Int, Double>>()
        query(x - r, y - r, x + r, y + r) { i ->
            val e = ents.getOrNull(i) ?: return@query
            if (!editable(e) || !inScope(i)) return@query
            val d = dist(e, x, y, r)
            if (d < r) out.add(i to d)
        }
        return out.sortedBy { it.second }
    }

    /** Katmanda nesne var mı (silinmiş katmanların görünürlüğü için). */
    fun layerUsed(l: Int): Boolean = ents.any { it != null && it.layer == l }

    fun pick(x: Double, y: Double, r: Double, filter: (CadEnt) -> Boolean = { true }): Int {
        var best = -1; var bd = r
        query(x - r, y - r, x + r, y + r) { i ->
            val e = ents.getOrNull(i) ?: return@query
            if (!editable(e) || !inScope(i) || !filter(e)) return@query
            val d = dist(e, x, y, r)
            if (d < bd || (d == bd && best >= 0 && e.type == CadEnt.T_POINT)) { bd = d; best = i }
        }
        return best
    }

    /** Görünüm kutusu (uzaktaki tek tük nesneler hariç); [all] ise her şeyi kapsayan kutu. */
    fun bounds(all: Boolean = false): DoubleArray { index(); return (if (all) fullBox else viewBox).copyOf() }

    // ---------------------------------------------------------------- kesişim, kırp, uzat, böl, birleştir

    /** Parça ile bütün görünür çizgilerin kesişim parametreleri (0..1), [skip] nesnesi hariç kendi parçalarıyla da. */
    fun intersections(ax: Double, ay: Double, bx: Double, by: Double, skip: Int, extend: Double = 0.0): List<Double> {
        val out = ArrayList<Double>()
        val dx = bx - ax; val dy = by - ay
        val ex0 = min(ax, bx) - abs(dx) * extend; val ex1 = max(ax, bx) + abs(dx) * extend
        val ey0 = min(ay, by) - abs(dy) * extend; val ey1 = max(ay, by) + abs(dy) * extend
        query(ex0, ey0, ex1, ey1) { i ->
            val e = ents.getOrNull(i) ?: return@query
            if (!visible(e) || e.type == CadEnt.T_TEXT || e.type == CadEnt.T_POINT) return@query
            segmentsIn(e, ex0, ey0, ex1, ey1) { x1, y1, x2, y2 ->
                if (i == skip && ((abs(x1 - ax) < 1e-9 && abs(y1 - ay) < 1e-9) || (abs(x2 - bx) < 1e-9 && abs(y2 - by) < 1e-9) ||
                            (abs(x1 - bx) < 1e-9 && abs(y1 - by) < 1e-9) || (abs(x2 - ax) < 1e-9 && abs(y2 - ay) < 1e-9))) return@segmentsIn
                val ex = x2 - x1; val ey = y2 - y1
                val den = dx * ey - dy * ex
                if (abs(den) < 1e-15) return@segmentsIn
                val t = ((x1 - ax) * ey - (y1 - ay) * ex) / den
                val u = ((x1 - ax) * dy - (y1 - ay) * dx) / den
                if (u >= -1e-9 && u <= 1 + 1e-9) out.add(t)
            }
        }
        return out
    }

    /**
     * Kırp: dokunulan parçanın, dokunma noktasını çevreleyen iki kesişim arasındaki kısmı silinir
     * (doğru ve düz çoklu çizgi parçası). Sonuç nesneleri döndürür; kesişim yoksa null.
     */
    fun trim(i: Int, x: Double, y: Double): List<CadEnt>? {
        val e = ents[i] ?: return null
        if (e.type != CadEnt.T_LINE && e.type != CadEnt.T_PLINE) return null
        // dokunulan parça
        val n = e.n; val segN = if (e.type == CadEnt.T_LINE) 1 else if (e.closed) n else n - 1
        var si = 0; var bd = Double.MAX_VALUE
        for (k in 0 until segN) { val j = (k + 1) % n; val d = Geom.segDist(x, y, e.x(k), e.y(k), e.x(j), e.y(j)); if (d < bd) { bd = d; si = k } }
        if ((e.bulge?.getOrNull(si) ?: 0.0) != 0.0) return null
        val sj = (si + 1) % n
        val ax = e.x(si); val ay = e.y(si); val bx = e.x(sj); val by = e.y(sj)
        val l2 = (bx - ax) * (bx - ax) + (by - ay) * (by - ay); if (l2 < 1e-18) return null
        val tp = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / l2
        val ts = intersections(ax, ay, bx, by, i).filter { it > 1e-9 && it < 1 - 1e-9 }
        val lo = ts.filter { it < tp }.maxOrNull(); val hi = ts.filter { it > tp }.minOrNull()
        if (lo == null && hi == null) return null
        fun pt(t: Double) = doubleArrayOf(ax + (bx - ax) * t, ay + (by - ay) * t, e.z(si) + (e.z(sj) - e.z(si)) * t)
        val out = ArrayList<CadEnt>()
        if (e.type == CadEnt.T_LINE) {
            if (lo != null) out.add(CadEnt(CadEnt.T_LINE, e.layer, e.color, doubleArrayOf(ax, ay, e.z(0)) + pt(lo)))
            if (hi != null) out.add(CadEnt(CadEnt.T_LINE, e.layer, e.color, pt(hi) + doubleArrayOf(bx, by, e.z(1))))
            return out
        }
        // çoklu çizgi: kesilen parçanın öncesi ve sonrası
        val before = ArrayList<Double>(); val after = ArrayList<Double>()
        if (!e.closed) {
            for (k in 0..si) { before.add(e.x(k)); before.add(e.y(k)); before.add(e.z(k)) }
            if (lo != null) before.addAll(pt(lo).toList()) else before.clear()
            if (hi != null) after.addAll(pt(hi).toList())
            if (hi != null) for (k in sj until n) { after.add(e.x(k)); after.add(e.y(k)); after.add(e.z(k)) }
            if (before.size >= 6) out.add(CadEnt(CadEnt.T_PLINE, e.layer, e.color, before.toDoubleArray()))
            if (after.size >= 6) out.add(CadEnt(CadEnt.T_PLINE, e.layer, e.color, after.toDoubleArray()))
        } else {
            // kapalı: kesilen parçanın sonundan dolaşıp başına gelen tek açık çizgi
            val ring = ArrayList<Double>()
            if (hi != null) ring.addAll(pt(hi).toList())
            for (q in 1..n) { val k = (si + q) % n; ring.add(e.x(k)); ring.add(e.y(k)); ring.add(e.z(k)) }
            if (lo != null) ring.addAll(pt(lo).toList())
            if (ring.size >= 6) out.add(CadEnt(CadEnt.T_PLINE, e.layer, e.color, ring.toDoubleArray()))
        }
        return out
    }

    /** Uzat: doğru ya da açık çoklu çizginin dokunulan ucu, yönündeki ilk kesişime kadar uzatılır. */
    fun extend(i: Int, x: Double, y: Double): CadEnt? {
        val e = ents[i] ?: return null
        if (e.type != CadEnt.T_LINE && !(e.type == CadEnt.T_PLINE && !e.closed)) return null
        val n = e.n
        val atStart = hypot(x - e.x(0), y - e.y(0)) < hypot(x - e.x(n - 1), y - e.y(n - 1))
        val iEnd = if (atStart) 0 else n - 1; val iPrev = if (atStart) 1 else n - 2
        val ax = e.x(iPrev); val ay = e.y(iPrev); val bx = e.x(iEnd); val by = e.y(iEnd)
        val l = hypot(bx - ax, by - ay); if (l < 1e-12) return null
        val far = 1e4 / l + 1
        val cx = ax + (bx - ax) * far; val cy = ay + (by - ay) * far
        val ts = intersections(ax, ay, cx, cy, i, 0.0).filter { it * far > 1 + 1e-9 }
        val t = ts.minOrNull() ?: return null
        val o = e.copy()
        o.p[3 * iEnd] = ax + (cx - ax) * t; o.p[3 * iEnd + 1] = ay + (cy - ay) * t
        return o
    }

    /** Böl: doğru / çoklu çizgi dokunulan noktadan ikiye ayrılır. */
    fun breakAt(i: Int, x: Double, y: Double): List<CadEnt>? {
        val e = ents[i] ?: return null
        if (e.type != CadEnt.T_LINE && e.type != CadEnt.T_PLINE) return null
        val n = e.n; val segN = if (e.type == CadEnt.T_LINE) 1 else if (e.closed) n else n - 1
        var si = 0; var bd = Double.MAX_VALUE
        for (k in 0 until segN) { val j = (k + 1) % n; val d = Geom.segDist(x, y, e.x(k), e.y(k), e.x(j), e.y(j)); if (d < bd) { bd = d; si = k } }
        val sj = (si + 1) % n
        val ax = e.x(si); val ay = e.y(si); val bx = e.x(sj); val by = e.y(sj)
        val l2 = (bx - ax) * (bx - ax) + (by - ay) * (by - ay); if (l2 < 1e-18) return null
        val t = (((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / l2).coerceIn(0.0, 1.0)
        val m = doubleArrayOf(ax + (bx - ax) * t, ay + (by - ay) * t, e.z(si) + (e.z(sj) - e.z(si)) * t)
        if (e.type == CadEnt.T_LINE) return listOf(CadEnt(CadEnt.T_LINE, e.layer, e.color, doubleArrayOf(ax, ay, e.z(0)) + m), CadEnt(CadEnt.T_LINE, e.layer, e.color, m + doubleArrayOf(bx, by, e.z(1))))
        val a = ArrayList<Double>(); val b = ArrayList<Double>()
        if (!e.closed) {
            for (k in 0..si) { a.add(e.x(k)); a.add(e.y(k)); a.add(e.z(k)) }; a.addAll(m.toList())
            b.addAll(m.toList()); for (k in sj until n) { b.add(e.x(k)); b.add(e.y(k)); b.add(e.z(k)) }
            return listOf(CadEnt(CadEnt.T_PLINE, e.layer, e.color, a.toDoubleArray()), CadEnt(CadEnt.T_PLINE, e.layer, e.color, b.toDoubleArray()))
        }
        a.addAll(m.toList()); for (q in 1..n) { val k = (si + q) % n; a.add(e.x(k)); a.add(e.y(k)); a.add(e.z(k)) }; a.addAll(m.toList())
        return listOf(CadEnt(CadEnt.T_PLINE, e.layer, e.color, a.toDoubleArray()))
    }

    /** Birleştir: uçları (1 mm) çakışan doğru / açık çoklu çizgiler tek çoklu çizgi olur; kapanırsa alan olur. */
    fun join(ids: List<Int>): List<CadEnt> {
        val parts = ids.mapNotNull { ents.getOrNull(it) }.filter { it.type == CadEnt.T_LINE || (it.type == CadEnt.T_PLINE && !it.closed && it.bulge?.all { b -> b == 0.0 } != false) }
            .map { e -> ArrayList((0 until e.n).map { doubleArrayOf(e.x(it), e.y(it), e.z(it)) }) }.toMutableList()
        if (parts.isEmpty()) return emptyList()
        val layer = ents[ids.first { ents.getOrNull(it) != null }]!!.layer
        fun same(a: DoubleArray, b: DoubleArray) = abs(a[0] - b[0]) < 1e-3 && abs(a[1] - b[1]) < 1e-3
        val out = ArrayList<CadEnt>()
        while (parts.isNotEmpty()) {
            val cur = parts.removeAt(0)
            var grown = true
            while (grown) {
                grown = false
                val it = parts.iterator()
                while (it.hasNext()) {
                    val q = it.next()
                    when {
                        same(cur.last(), q.first()) -> { cur.addAll(q.drop(1)); it.remove(); grown = true }
                        same(cur.last(), q.last()) -> { cur.addAll(q.reversed().drop(1)); it.remove(); grown = true }
                        same(cur.first(), q.last()) -> { cur.addAll(0, q.dropLast(1)); it.remove(); grown = true }
                        same(cur.first(), q.first()) -> { cur.addAll(0, q.reversed().dropLast(1)); it.remove(); grown = true }
                    }
                }
            }
            val closed = cur.size > 3 && same(cur.first(), cur.last())
            if (closed) cur.removeAt(cur.size - 1)
            out.add(CadEnt(CadEnt.T_PLINE, layer, 0, cur.flatMap { it.toList() }.toDoubleArray(), closed = closed))
        }
        return out
    }

    // ---------------------------------------------------------------- DXF R2000 çıktısı

    /**
     * DXF R2000 (AC1015, ANSI_1254). R12 yerine R2000: AutoCAD R12 dosyasında katman / blok adlarına eski kuralı
     * uygular (yalnızca A–Z 0–9 $ - _; boşluk, +, Türkçe harf yok) ve "Improper table entry name" diyerek dosyayı
     * reddeder. R2000 iskeleti [Dxf2000]; her nesne tanıtıcı (5), sahip (330) ve alt sınıf (100) kodlarıyla yazılır.
     */
    /** DXF baytları (küçük çizim). Büyükte [writeDxf] ile doğrudan dosyaya yazın. */
    fun toDxf(): ByteArray = java.io.ByteArrayOutputStream().also { writeDxf(it) }.toByteArray()

    /** DXF'i akışa yazar: büyük bölümler (bloklar, nesneler) belleği aşarsa geçici dosyada birikir; çıktı [toDxf] ile aynı. */
    fun writeDxf(os: java.io.OutputStream) {
        var next = Dxf2000.FIRST_HANDLE
        val objs = StringBuilder(); dxfObjs = objs
        fun h(): String = java.lang.Long.toHexString(next++).uppercase(Locale.ROOT)
        fun gen(f: (g: (Int, Any) -> Unit) -> Unit): String {
            val sb = StringBuilder(1 shl 12)
            f { c, v -> sb.append(c).append('\n').append(if (v is Double) fmt(v) else esc(v.toString())).append('\n') }
            return sb.toString()
        }
        fun genSpill(f: (g: (Int, Any) -> Unit) -> Unit): Spill {
            val sp = Spill(); val sb = StringBuilder(1 shl 16)
            f { c, v -> sb.append(c).append('\n').append(if (v is Double) fmt(v) else esc(v.toString())).append('\n'); if (sb.length > (1 shl 20)) { sp.append(sb); sb.setLength(0) } }
            sp.append(sb); return sp
        }
        // katmanlar ("0" her zaman var)
        val used = layersInBlocks(); for (e in ents) if (e != null && e.layer in used.indices) used[e.layer] = true
        val outLayers = layers.withIndex().filter { (k, l) -> !l.removed || used[k] }.map { it.value }
        val seenL = HashSet<String>()
        val layerText = gen { g ->
            fun layer(name: String, color: Int, visible: Boolean, locked: Boolean, lw: Int, lt: String? = null) {
                if (!seenL.add(name.uppercase(Locale.ROOT))) return
                g(0, "LAYER"); g(5, h()); g(330, Dxf2000.LAYER_TABLE); g(100, "AcDbSymbolTableRecord"); g(100, "AcDbLayerTableRecord")
                g(2, name); g(70, if (locked) 4 else 0); g(62, if (visible) color else -color); g(6, lt?.let { ltOut(it) } ?: "Continuous")
                if (name.equals("Defpoints", true)) g(290, 0)
                g(370, if (lw >= 0) lw else -3); g(390, Dxf2000.PLOTSTYLE)
            }
            for (l in outLayers) layer(symName(l.name.ifEmpty { "0" }), AciMatch.nearest(l.color), l.visible, l.locked, l.lw, l.ltype)
            if ("0" !in seenL) layer("0", 7, true, false, -3)
        }
        // bloklar (iç içe olanlar dahil); tanımı olmayan bloğa yerleşim varsa boş tanım
        val usedBlocks = LinkedHashSet<String>()
        ents.forEach { e -> if (e?.type == CadEnt.T_INSERT) e.name?.uppercase(Locale.ROOT)?.let { usedBlocks.add(it) } }
        var grow = true
        while (grow) { grow = false; for (bn in usedBlocks.toList()) blocks[bn]?.forEach { c -> if (c.type == CadEnt.T_INSERT) c.name?.uppercase(Locale.ROOT)?.let { if (usedBlocks.add(it)) grow = true } } }
        val brHandle = LinkedHashMap<String, String>()     // çıktı adı → blok kaydı tanıtıcısı
        val blockSrc = LinkedHashMap<String, String>()     // çıktı adı → kaynak anahtar
        for (bn in usedBlocks) { val on = blockOut(bn); if (on !in brHandle) { brHandle[on] = h(); blockSrc[on] = bn } }
        val brText = gen { g ->
            for ((on, hd) in brHandle) { g(0, "BLOCK_RECORD"); g(5, hd); g(330, Dxf2000.BR_TABLE); g(100, "AcDbSymbolTableRecord"); g(100, "AcDbBlockTableRecord"); g(2, on); g(340, "0") }
        }
        val blocksText = genSpill { g ->
            for ((on, hd) in brHandle) {
                g(0, "BLOCK"); g(5, h()); g(330, hd); g(100, "AcDbEntity"); g(8, "0"); g(100, "AcDbBlockBegin")
                g(2, on); g(70, 0); g(10, 0.0); g(20, 0.0); g(30, 0.0); g(3, on); g(1, "")
                blocks[blockSrc[on]]?.let { list -> val att = attribsOf(list); list.forEach { c -> if (!isAttrib(c, att)) entity(c, hd, ::h, g, att) } }
                g(0, "ENDBLK"); g(5, h()); g(330, hd); g(100, "AcDbEntity"); g(8, "0"); g(100, "AcDbBlockEnd")
            }
        }
        val entAtt = attribsOf(ents)
        val entText = genSpill { g -> for (e in ents) if (e != null && !isAttrib(e, entAtt)) entity(e, Dxf2000.MODEL_SPACE, ::h, g, entAtt) }
        // yazı stilleri: dosyadakiler + yazıların kullandığı ama tabloda olmayanlar (Standard her zaman, tanıtıcısı 29)
        val styleOut = LinkedHashMap<String, TextStyle>()
        styleOut["STANDARD"] = styles["STANDARD"] ?: TextStyle("Standard", "txt")
        for ((k, st) in styles) styleOut.putIfAbsent(k, st)
        fun need(e: CadEnt) { e.meta?.style?.let { st -> val key = symKey(symName(st)); if (key !in styleOut) styleOut[key] = TextStyle(symName(st), "txt") } }
        ents.forEach { e -> if (e?.type == CadEnt.T_TEXT) need(e) }; blocks.values.forEach { l -> l.forEach { if (it.type == CadEnt.T_TEXT) need(it) } }
        val styleText = gen { g ->
            for ((k, st) in styleOut) {
                g(0, "STYLE"); g(5, if (k == "STANDARD") "29" else h()); g(330, "5"); g(100, "AcDbSymbolTableRecord"); g(100, "AcDbTextStyleTableRecord")
                g(2, if (k == "STANDARD") "Standard" else symName(st.name)); g(70, st.flags and 0x45); g(40, st.height); g(41, if (st.width > 0) st.width else 1.0)
                g(50, st.oblique); g(71, st.gen); g(42, 2.5); g(3, st.font.ifEmpty { "txt" }); g(4, st.bigFont)
            }
        }
        val ltText = gen { g ->
            for (lt in ltypes.values) {
                g(0, "LTYPE"); g(5, h()); g(330, "2"); g(100, "AcDbSymbolTableRecord"); g(100, "AcDbLinetypeTableRecord")
                g(2, symName(lt.name)); g(70, 0); g(3, lt.desc); g(72, 65); g(73, lt.dashes.size); g(40, lt.total)
                if (lt.elems.any { it.first == 74 && it.second != "0" }) { for ((c, v) in lt.elems) { g(c, v); if (c == 75) g(340, "29") } }   // yazı stili: Standard
                else for (d in lt.dashes) { g(49, d); g(74, 0) }
            }
        }
        val b = bounds()
        val ok = b[0] <= b[2]
        // AutoCAD açılışta bütün çizimi göstersin (VPORT *Active: merkez, yükseklik; en-boy 1.34 varsayımıyla)
        val vcx = if (ok) (b[0] + b[2]) / 2 else 0.0; val vcy = if (ok) (b[1] + b[3]) / 2 else 0.0
        val vh = if (ok) max(max(b[3] - b[1], (b[2] - b[0]) / 1.34) * 1.08, 1.0) else 1000.0
        val out = Dxf2000.TEMPLATE
            .replace("{{VCX}}", fmt(vcx)).replace("{{VCY}}", fmt(vcy)).replace("{{VH}}", fmt(vh))
            .replace("{{STYLECOUNT}}", styleOut.size.toString()).replace("{{STYLES}}\n", styleText)
            .replace("{{LTCOUNT}}", (ltypes.size + 3).toString()).replace("{{LTYPES}}\n", ltText)
            .replace("{{LTSCALE}}", fmt(if (ltScale > 1e-9) ltScale else 1.0))
            .replace("{{X0}}", fmt(if (ok) b[0] else 0.0)).replace("{{Y0}}", fmt(if (ok) b[1] else 0.0))
            .replace("{{X1}}", fmt(if (ok) b[2] else 0.0)).replace("{{Y1}}", fmt(if (ok) b[3] else 0.0))
            .replace("{{LAYERCOUNT}}", seenL.size.toString()).replace("{{BRCOUNT}}", (brHandle.size + 2).toString())
            .replace("{{LAYERS}}\n", layerText).replace("{{BLOCKRECORDS}}\n", brText)
            .replace("{{HANDSEED}}", java.lang.Long.toHexString(next + 1).uppercase(Locale.ROOT))
        // ANSI_1254: Türkçe harfler kod sayfasıyla; kod sayfasında olmayanlar [esc] ile \U+XXXX yazıldı
        val iB = out.indexOf("{{BLOCKS}}\n"); val iE = out.indexOf("{{ENTITIES}}\n"); val iO = out.indexOf("{{OBJECTS}}\n")
        val w = java.io.OutputStreamWriter(java.io.BufferedOutputStream(os, 1 shl 16), CP1254 ?: Charsets.ISO_8859_1)
        w.write(out, 0, iB); blocksText.writeTo(w)
        w.write(out, iB + 11, iE - iB - 11); entText.writeTo(w)
        w.write(out, iE + 13, iO - iE - 13); w.write(objs.toString())
        w.write(out, iO + 12, out.length - iO - 12)
        w.flush()
    }

    /**
     * Kod sayfasında (Windows-1254) olmayan karakterler AutoCAD'in DXF kaçışıyla \U+XXXX (ezdxf / ODA gibi);
     * denetim karakterleri boşluk. Türkçe harfler olduğu gibi kalır (ANSI_1254 baytı olarak yazılır).
     */
    internal fun esc(s: String): String {
        var plain = true; for (ch in s) if (ch.code > 126 || ch.code < 32) { plain = false; break }
        if (plain) return s
        val enc = CP1254?.newEncoder()
        val sb = StringBuilder(s.length + 16)
        for (ch in s) when {
            ch.code < 32 -> sb.append(' ')
            ch.code > 126 && (enc == null || !enc.canEncode(ch)) -> sb.append("\\U+").append(String.format(Locale.ROOT, "%04X", ch.code))
            else -> sb.append(ch)
        }
        return sb.toString()
    }

    /** toDxf sırasında OBJECTS bölümüne eklenecek nesneler (XCLIP sözlükleri ve süzgeçleri) */
    private var dxfObjs: StringBuilder? = null

    /** XCLIP sınırı: kapanış tekrarı atılır; en az iki köşe (iki köşe: dikdörtgen). */
    internal fun xclipPoly(c: DoubleArray): DoubleArray? {
        var n = c.size / 2
        if (n >= 3 && c[0] == c[2 * n - 2] && c[1] == c[2 * n - 1]) n--
        if (n < 2 || (0 until 2 * n).any { !c[it].isFinite() }) return null
        return c.copyOf(2 * n)
    }

    /** AutoCAD XCLIP yapısı: yerleşimin sözlüğü → ACAD_FILTER → SPATIAL → SPATIAL_FILTER (blok koordinatında sınır). */
    private fun xclipDxf(sb: StringBuilder, insert: String, xd: String, h: () -> String, c: DoubleArray) {
        val fd = h(); val sf = h()
        fun g(code: Int, v: Any) { sb.append(code).append('\n').append(if (v is Double) fmt(v) else v.toString()).append('\n') }
        g(0, "DICTIONARY"); g(5, xd); g(330, insert); g(100, "AcDbDictionary"); g(280, 1); g(281, 1); g(3, "ACAD_FILTER"); g(360, fd)
        g(0, "DICTIONARY"); g(5, fd); g(330, xd); g(100, "AcDbDictionary"); g(280, 1); g(281, 1); g(3, "SPATIAL"); g(360, sf)
        g(0, "SPATIAL_FILTER"); g(5, sf); g(102, "{ACAD_REACTORS"); g(330, fd); g(102, "}"); g(330, fd); g(100, "AcDbFilter"); g(100, "AcDbSpatialFilter")
        g(70, c.size / 2); for (i in 0 until c.size / 2) { g(10, c[2 * i]); g(20, c[2 * i + 1]) }
        g(210, 0.0); g(220, 0.0); g(230, 1.0); g(11, 0.0); g(21, 0.0); g(31, 0.0); g(71, 1); g(72, 0); g(73, 0)
        repeat(2) { for (v in XCLIP_IDENTITY) g(40, v) }
    }

    /** Bir listedeki öznitelikler (yazı, etiketli) → sahibi olan blok yerleşimi. */
    internal fun attribsOf(list: List<CadEnt?>): Map<CadEnt, List<CadEnt>> {
        val owners = HashSet<CadEnt>(); for (e in list) if (e?.type == CadEnt.T_INSERT) owners.add(e)
        val out = HashMap<CadEnt, MutableList<CadEnt>>()
        for (e in list) { val m = e?.meta ?: continue; val o = m.attOwner ?: continue; if (m.attTag != null && e.type == CadEnt.T_TEXT && o in owners) out.getOrPut(o) { ArrayList() }.add(e) }
        return out
    }
    internal fun isAttrib(e: CadEnt, att: Map<CadEnt, List<CadEnt>>): Boolean { val o = e.meta?.attOwner ?: return false; return att[o]?.contains(e) == true }

    internal fun safe(s: String) = s.replace('\n', ' ').replace('\r', ' ')

    /** AutoCAD'in ad kurallarında yasak karakterler (katman / blok adı). */
    internal fun symName(s: String): String {
        val t = safe(s).trim().map { if (it in "<>/\\\":;?*|,=`" || it.code < 32 || it == '\uFFFD') '_' else it }.joinToString("")
        return t.ifEmpty { "0" }
    }
    fun layerOut(i: Int): String = symName(layers.getOrNull(i)?.name?.ifEmpty { "0" } ?: "0")
    /**
     * Blok adının DXF'teki biçimi: tanım (BLOCK) ve yerleşim (INSERT) aynı yazılır (büyük harf, Locale.ROOT: AutoCAD
     * Türkçe ı/İ harflerini büyük-küçük harf eşlemesinde ayırt edebilir). Adsız bloklar (*D, *U…) adlı bloğa çevrilir:
     * R12'de adsız blok adı yalnızca *D12 biçiminde geçerlidir.
     */
    fun blockOut(n: String): String {
        val u = n.trim().uppercase(Locale.ROOT)
        return if (u.startsWith("*")) "PX_" + symName(u.drop(1)) else symName(u)
    }
    private fun fmt(v: Double) = if (v.isFinite()) String.format(Locale.US, "%.6f", v).trimEnd('0').let { if (it.endsWith(".")) it + "0" else it } else "0.0"

    /** Çizgi tipi adı: tabloda yoksa sürekli (AutoCAD tanımsız çizgi tipini reddeder). */
    internal fun ltOut(n: String): String = when {
        n.equals("ByBlock", true) -> "ByBlock"; n.equals("ByLayer", true) -> "ByLayer"; n.equals("Continuous", true) -> "Continuous"
        ltypes.containsKey(symKey(n)) -> symName(ltypes[symKey(n)]!!.name)
        else -> "Continuous"
    }

    internal fun styleOf(e: CadEnt) = e.meta?.style?.let { symName(it) } ?: "Standard"

    /** TEXT / ATTRIB gövdesi (AcDbText): ilk nokta, yükseklik, değer, açı, genişlik, eğiklik, stil, hizalama. */
    private fun textBody(e: CadEnt, g: (Int, Any) -> Unit, attrib: Boolean) {
        val m = e.meta
        val ha = m?.ha ?: 0; val va = m?.va ?: 0
        val aligned = ha != 0 || va != 0
        val p1 = if (aligned) m?.p2 ?: e.p else e.p
        g(10, p1[0]); g(20, p1[1]); g(30, p1.getOrElse(2) { 0.0 }); g(40, if (e.h > 0) e.h else 1.0); g(1, safe(e.text ?: ""))
        if (e.rot != 0.0) g(50, e.rot)
        m?.wf?.let { if (it > 0 && abs(it - 1.0) > 1e-9) g(41, it) }
        m?.obl?.let { if (abs(it) > 1e-9) g(51, it) }
        g(7, styleOf(e))
        if (ha != 0) g(72, ha)
        if (aligned) { g(11, e.x(0)); g(21, e.y(0)); g(31, e.z(0)) }
        if (attrib) { g(100, "AcDbAttribute"); g(2, symName(m?.attTag ?: "ETIKET").replace(' ', '_')); g(70, 0); if (va != 0) g(74, va) }
        else { g(100, "AcDbText"); if (va != 0) g(73, va) }
    }

    /** MTEXT: biçim kodlu metin 250 karakterlik parçalar halinde (3 … 3, 1). Yazı değiştiyse düz metinden. */
    private fun mtext(e: CadEnt, @Suppress("UNUSED_PARAMETER") me: String, g: (Int, Any) -> Unit) {
        val m = e.meta!!
        val raw = m.mtext
        val txt = if (raw != null && cleanMtext(raw).trim() == (e.text ?: "").trim()) raw else (e.text ?: "").replace("\n", "\\P")
        g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)); g(40, if (e.h > 0) e.h else 1.0)
        if (m.mwidth > 0) g(41, m.mwidth)
        g(71, m.attach.coerceIn(1, 9)); g(72, 1)
        val t = txt.replace("\r", "").replace("\n", "\\P")
        var i = 0
        while (t.length - i > 250) { g(3, t.substring(i, i + 250)); i += 250 }
        g(1, t.substring(i))
        g(7, styleOf(e))
        val a = Math.toRadians(e.rot); g(11, cos(a)); g(21, sin(a)); g(31, 0.0)
        if (abs(m.lineSp - 1.0) > 1e-6 && m.lineSp > 0) { g(73, 1); g(44, m.lineSp) }
    }

    /** HATCH: sınırlar çoklu çizgi yolu olarak (yaylar sıklaştırılmış), desen adı, açı, ölçek ve desen çizgileri. */
    private fun hatch(e: CadEnt, hd: HatchDef, @Suppress("UNUSED_PARAMETER") me: String, g: (Int, Any) -> Unit) {
        val t = e.hatchTf ?: Affine.I
        val m = e.meta
        val solid = hd.solid
        g(10, 0.0); g(20, 0.0); g(30, e.z(0)); g(210, 0.0); g(220, 0.0); g(230, 1.0)
        g(2, symName(m?.hName ?: if (solid) "SOLID" else "USER")); g(70, if (solid) 1 else 0); g(71, 0)
        g(91, hd.loops.size)
        for ((li, lp) in hd.loops.withIndex()) {
            var n = lp.size / 2
            if (n >= 2 && lp[0] == lp[2 * n - 2] && lp[1] == lp[2 * n - 1]) n--
            // sınır bayrakları korunur (1 dış, 16 en dış); bilinmiyorsa dış sınır
            g(92, 2 or ((hd.loopFlags?.getOrNull(li) ?: 1) and 0x1D)); g(72, 0); g(73, 1); g(93, n)
            for (q in 0 until n) { g(10, t.x(lp[2 * q], lp[2 * q + 1])); g(20, t.y(lp[2 * q], lp[2 * q + 1])) }
            g(97, 0)
        }
        g(75, m?.hStyle ?: 0); g(76, m?.hType ?: 1)
        if (!solid) {
            val sc = sqrt(abs(t.det)); val rot = Math.toDegrees(atan2(t.b, t.a))
            g(52, (m?.hAngle ?: 0.0) + rot); g(41, (m?.hScale ?: 1.0) * sc); g(77, 0)
            g(78, hd.lines.size)
            for (l in hd.lines) {
                g(53, l[0] + rot); g(43, t.x(l[1], l[2])); g(44, t.y(l[1], l[2]))
                g(45, t.a * l[3] + t.c * l[4]); g(46, t.b * l[3] + t.d * l[4])
                g(79, l.size - 5); for (q in 5 until l.size) g(49, l[q] * sc)
            }
        }
        g(98, 0)
        hd.gradColor?.let { g(450, 1); g(451, 0); g(452, 1); g(453, 1); g(460, 0.0); g(461, 0.0); g(462, 1.0); g(463, 0.0); g(421, it and 0xFFFFFF); g(470, "LINEAR") }
    }

    /** Tek nesne (R2000): [owner] sahibin blok kaydı tanıtıcısı, [h] yeni tanıtıcı üretir. */
    private fun entity(e: CadEnt, owner: String, h: () -> String, g: (Int, Any) -> Unit, att: Map<CadEnt, List<CadEnt>> = emptyMap()) {
        val lay = layerOut(e.layer)
        // AutoCAD'in reddettiği bozuk geometri yazılmaz (sıfır yarıçap, tek köşeli çoklu çizgi, NaN)
        if (e.p.any { it.isNaN() || it.isInfinite() }) return
        if ((e.type == CadEnt.T_CIRCLE || e.type == CadEnt.T_ARC) && !(e.r > 0)) return
        if (e.type == CadEnt.T_PLINE && e.n < 2) return
        fun head(t: String, sub: String, xd: String? = null): String {
            val me = h()
            g(0, t); g(5, me); if (xd != null) { g(102, "{ACAD_XDICTIONARY"); g(360, xd); g(102, "}") }; g(330, owner); g(100, "AcDbEntity"); g(8, lay)
            if (e.color == CadEnt.BYBLOCK) g(62, 0) else if (e.color != 0) g(62, AciMatch.nearest(e.color))
            if (e.lw >= 0) g(370, e.lw)
            e.meta?.let { m -> m.ltype?.let { g(6, ltOut(it)) }; if (abs(m.ltScale - 1.0) > 1e-9 && m.ltScale > 0) g(48, m.ltScale) }
            g(100, sub)
            return me
        }
        when (e.type) {
            CadEnt.T_POINT -> { head("POINT", "AcDbPoint"); g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)) }
            CadEnt.T_LINE -> { head("LINE", "AcDbLine"); g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)); g(11, e.x(1)); g(21, e.y(1)); g(31, e.z(1)) }
            CadEnt.T_CIRCLE -> { head("CIRCLE", "AcDbCircle"); g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)); g(40, e.r) }
            CadEnt.T_ARC -> { head("ARC", "AcDbCircle"); g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)); g(40, e.r); g(100, "AcDbArc"); g(50, e.a0); g(51, e.a1) }
            CadEnt.T_TEXT -> if (e.isMtext) mtext(e, head("MTEXT", "AcDbMText"), g) else { head("TEXT", "AcDbText"); textBody(e, g, false) }
            CadEnt.T_INSERT -> { val atts = att[e].orEmpty()
                val clip = e.clip?.let { xclipPoly(it) }
                val xd = if (clip != null) h() else null
                val me = head("INSERT", "AcDbBlockReference", xd); if (atts.isNotEmpty()) g(66, 1)
                if (clip != null && xd != null) dxfObjs?.let { xclipDxf(it, me, xd, h, clip) }
                g(2, blockOut(e.name ?: "")); g(10, e.x(0)); g(20, e.y(0)); g(30, e.z(0)); g(41, if (e.sx != 0.0) e.sx else 1.0); g(42, if (e.sy != 0.0) e.sy else 1.0); g(43, 1.0)
                if (e.rot != 0.0) g(50, e.rot)
                // XCLIP: PEGAXCAD genişletilmiş verisi (PegaXCAD iki ekranda da kırpılmış açar)
                e.clip?.let { c -> g(1001, "PEGAXCAD"); g(1000, "XCLIP"); for (i in 0 until c.size / 2) { g(1010, c[2 * i]); g(1020, c[2 * i + 1]) } }
                if (atts.isNotEmpty()) {
                    for (a in atts) {
                        g(0, "ATTRIB"); g(5, h()); g(330, me); g(100, "AcDbEntity"); g(8, layerOut(a.layer))
                        if (a.color == CadEnt.BYBLOCK) g(62, 0) else if (a.color != 0) g(62, AciMatch.nearest(a.color))
                        g(100, "AcDbText"); textBody(a, g, true)
                    }
                    g(0, "SEQEND"); g(5, h()); g(330, me); g(100, "AcDbEntity"); g(8, lay)
                } }
            CadEnt.T_FACE -> { head("3DFACE", "AcDbFace"); for (k in 0..3) { val q = min(k, e.n - 1); g(10 + k, e.x(q)); g(20 + k, e.y(q)); g(30 + k, e.z(q)) } }
            CadEnt.T_PLINE -> {
                if (e.meta?.kind == "SOLID" && e.n == 4 && e.closed && e.bulge == null) {
                    // dolu dörtgen: SOLID köşe sırası 1-2-4-3
                    head("SOLID", "AcDbTrace"); val o = intArrayOf(0, 1, 3, 2)
                    for (k in 0..3) { g(10 + k, e.x(o[k])); g(20 + k, e.y(o[k])); g(30 + k, e.z(o[k])) }
                    return
                }
                val z0 = e.z(0); val flat = (0 until e.n).all { abs(e.z(it) - z0) < 1e-9 }
                if (flat) {
                    // kotlu 2B çoklu çizgi
                    head("LWPOLYLINE", "AcDbPolyline"); g(90, e.n); g(70, if (e.closed) 1 else 0); e.meta?.width?.let { if (it > 0) g(43, it) }; if (z0 != 0.0) g(38, z0)
                    for (i in 0 until e.n) { g(10, e.x(i)); g(20, e.y(i)); val bl = e.bulge?.getOrNull(i) ?: 0.0; if (bl != 0.0) g(42, bl) }
                } else {
                    // farklı kotlu köşeler: 3B çoklu çizgi
                    val me = head("POLYLINE", "AcDb3dPolyline"); g(66, 1); g(10, 0.0); g(20, 0.0); g(30, 0.0); g(70, 8 or (if (e.closed) 1 else 0))
                    for (i in 0 until e.n) {
                        g(0, "VERTEX"); g(5, h()); g(330, me); g(100, "AcDbEntity"); g(8, lay); g(100, "AcDbVertex"); g(100, "AcDb3dPolylineVertex")
                        g(10, e.x(i)); g(20, e.y(i)); g(30, e.z(i)); g(70, 32)
                    }
                    g(0, "SEQEND"); g(5, h()); g(330, me); g(100, "AcDbEntity"); g(8, lay)
                }
            }
            CadEnt.T_RAW -> {
                val hd = e.hatch
                if (hd != null && hd.loops.isNotEmpty()) { hatch(e, hd, head("HATCH", "AcDbHatch"), g); return }
                // korunan başka nesne: sınır çizgileri olarak
                val l = e.rawLines ?: return
                var k = 0
                while (k + 3 < l.size) {
                    if (!l[k].isNaN() && !l[k + 2].isNaN()) { head("LINE", "AcDbLine"); g(10, l[k]); g(20, l[k + 1]); g(30, 0.0); g(11, l[k + 2]); g(21, l[k + 3]); g(31, 0.0) }
                    k += 2
                }
            }
        }
    }

    companion object {
        /**
         * Dosyadan model: DWG / DXF / NCZ / KML kayıtları. Bloklar tanımlarıyla, öznitelikler yazı olarak.
         * Elips ve eğri (spline) çoklu çizgiye, MTEXT yazıya çevrilir; tarama ve ölçüler korunur (sınırlarıyla).
         */
        /**
         * Uygulamanın başka yerlerinde üretilen basit DXF metni (nokta, yol denetimi, taşıma, yüzey 3DFACE) → AutoCAD'in
         * kabul ettiği DXF R2000 (katman adlarında boşluk / Türkçe harf R12'de reddediliyordu).
         */
        fun r2000(text: String): ByteArray = load(text.toByteArray(Charsets.UTF_8)).toDxf()

        /** Tablo adı anahtarı: AutoCAD gibi yalnız ASCII harflerde büyük/küçük ayrımı yok ("ARIAL" ile "ARıAL" ayrı). */
        /** 3×4 birim dönüşüm (satır sıralı): SPATIAL_FILTER ters ve düz dönüşümü */
        internal val XCLIP_IDENTITY = doubleArrayOf(1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0)
        fun symKey(n: String): String { val sb = StringBuilder(n.length); for (ch in n) sb.append(if (ch in 'a'..'z') ch - 32 else ch); return sb.toString() }

        internal val CP1254: Charset? = runCatching { Charset.forName("windows-1254") }.getOrNull()

        /**
         * Açılış için gereken yaklaşık Java belleği. Büyük dosyada kayıtlar depoda, bloklar tembel: model ≈ dosyanın
         * 1,25 katı (E-F-G 181 MB → 194 MB ölçüldü); dosya eşlenemiyorsa baytları da eklenir. Küçük dosyada eski tahmin.
         */
        fun heapNeed(f: java.io.File): Long {
            val len = f.length()
            if (!(DxfParser.useArena && lazyBlocks && DxfParser.tempDir != null && len > DxfParser.recArenaMin)) return len * 9 + (96L shl 20)
            val head = runCatching { f.inputStream().use { s -> ByteArray(6).also { s.read(it) } } }.getOrNull()
            val v = head?.let { String(it, Charsets.ISO_8859_1) }
            val mapped = v == "AC1012" || v == "AC1014" || v == "AC1015"
            return len * 5 / 4 + (if (mapped) 0L else len) + (64L shl 20)
        }

        /** Dosyadan: büyük R13–R2000 DWG belleğe eşlenerek, diğerleri baytlarla. */
        internal fun load(f: java.io.File, cm: Double = 33.0, skipUnused: Boolean = false): CadModel {
            val recs = DxfParser.recordsMapped(f, skipUnused) ?: return load(f.readBytes(), cm, skipUnused)
            val a = DxfParser.lastArena; DxfParser.lastArena = null
            return fromRecords(recs, if (lazyBlocks) a else null).also { it.origin = it.ents.toTypedArray(); it.originLayers = it.layers.size; it.originBlocks = HashMap(it.blocks) }
        }

        internal fun load(bytes: ByteArray, cm: Double = 33.0, skipUnused: Boolean = false): CadModel =
            DxfParser.records(bytes, cm, skipUnused).let { recs -> val a = DxfParser.lastArena; DxfParser.lastArena = null
                fromRecords(recs, if (lazyBlocks) a else null) }.also { it.origin = it.ents.toTypedArray(); it.originLayers = it.layers.size; it.originBlocks = HashMap(it.blocks) }

        /**
         * Taban çizimle eşleşme oranı: çizgi türü kaynaklı nesnelerin kaç tanesinin tabanda karşılığı var (aynı dosya,
         * aynı kayıt sırası). Düşükse taban kullanılmaz.
         */
        fun baseCoverage(m: CadModel, d: DxfDrawing): Double {
            if (!d.hasEnt) return 0.0
            var n = 0; var hit = 0
            for (e in m.ents) { if (e == null || e.src < 0) continue
                if (e.type != CadEnt.T_LINE && e.type != CadEnt.T_PLINE && e.type != CadEnt.T_CIRCLE && e.type != CadEnt.T_ARC) continue
                if (!m.visible(e)) continue
                n++; if (d.entRanges.containsKey(e.src)) hit++ }
            for (e in m.ents) { if (e == null || e.src < 0 || e.type != CadEnt.T_TEXT || !m.visible(e)) continue; n++; if (d.textEnts.contains(e.src)) hit++ }
            return if (n == 0) 1.0 else hit.toDouble() / n
        }

        /** Büyük dosyada blok tanımları tembel (C2). Kapatmak için false. */
        @Volatile var lazyBlocks = true

        /** Tembel blok içeriği: kayıtları baştan nesneye çevirir (yüklemedeki döngünün aynısı). */
        internal fun decodeBlock(src: LazySrc, from: Int, to: Int, bx: Double, by: Double): List<CadEnt> {
            val m = src.m; val recs = src.arena.view(0) { src.arena.size }
            if (src.filters.isNotEmpty()) { m.ldDicts.putAll(src.dicts); m.ldFilters.putAll(src.filters) }
            try {
                val list = ArrayList<CadEnt>(); var lastIns: CadEnt? = null; var k = from
                while (k < to) {
                    val r = recs[k]; val isAtt = r.type == "ATTRIB"
                    k = convert(m, recs, k) { e0 -> val e = if (bx != 0.0 || by != 0.0) m.transform(e0, Affine.translate(-bx, -by)) else e0
                        if (e.type == CadEnt.T_INSERT) lastIns = e else if (isAtt) e.meta?.attOwner = lastIns
                        list.add(e) }
                }
                if (src.filters.isNotEmpty()) for (e in list) fixClip(e, src.bases)
                return list
            } finally { if (src.filters.isNotEmpty()) { m.ldDicts.clear(); m.ldFilters.clear() } }
        }

        /** Kırpma sınırları blok tanımı koordinatında: tanım taban noktasına göre kaydırılmış blok içeriğine taşı. */
        private fun fixClip(e: CadEnt, bases: Map<String, DoubleArray>) {
            val c = e.clip ?: return
            val b = bases[e.name?.trim()?.uppercase()] ?: return
            if (b[0] != 0.0 || b[1] != 0.0) for (i in 0 until c.size / 2) { c[2 * i] -= b[0]; c[2 * i + 1] -= b[1] }
        }

        internal fun fromRecords(recs: List<Rec>, arena: RecArena? = null): CadModel {
            val m = CadModel()
            m.layerIndex("0")
            // XCLIP: sözlükler ve kırpma süzgeçleri (OBJECTS bölümü varlıklardan sonra gelir: önce taranır)
            for (r in recs) when (r.type) {
                "DICTIONARY", "ACDBDICTIONARYWDFLT" -> r.s(5)?.trim()?.uppercase()?.let { m.ldDicts[it] = r }
                "SPATIAL_FILTER" -> r.s(5)?.trim()?.uppercase()?.let { m.ldFilters[it] = r }
            }
            val bases = HashMap<String, DoubleArray>()
            var section = ""
            var entStart = 0
            var curBlock: ArrayList<CadEnt>? = null; var curName: String? = null
            var bx = 0.0; var by = 0.0
            var lastIns: CadEnt? = null
            var blockFrom = 0
            val lazy = arena?.let { LazySrc(m, it, HashMap(m.ldDicts), HashMap(m.ldFilters), bases) }
            var k = 0
            while (k < recs.size) {
                val r = recs[k]; k++
                when (r.type) {
                    "SECTION" -> { section = r.s(2)?.trim()?.uppercase() ?: ""; entStart = k
                        if (section == "HEADER") for (j in r.codes.indices) if (r.codes[j] == 9 && r.vals[j].trim().equals("\$LTSCALE", true) && j + 1 < r.codes.size)
                            r.vals[j + 1].trim().toDoubleOrNull()?.let { if (it > 1e-9 && it < 1e7) m.ltScale = it }
                        continue }
                    "ENDSEC" -> { section = ""; continue }
                    "EOF" -> break
                }
                when (section) {
                    "TABLES" -> if (r.type == "LTYPE") {
                        val nm = r.s(2)?.trim()
                        if (!nm.isNullOrEmpty() && !nm.equals("ByLayer", true) && !nm.equals("ByBlock", true) && !nm.equals("Continuous", true)) {
                            val d = ArrayList<Double>(); for (j in r.codes.indices) if (r.codes[j] == 49) d.add(r.numOrNull(j) ?: 0.0)
                            val el = ArrayList<Pair<Int, String>>(); var on = false
                            for (j in r.codes.indices) { val c = r.codes[j]; if (c == 49) on = true
                                if (on && c in intArrayOf(49, 74, 75, 46, 50, 44, 45, 9)) el.add(c to r.vals[j].trim().let { if (c == 9) r.vals[j] else it }) }
                            m.ltypes[symKey(nm)] = LineType(nm, r.s(3) ?: "", r.d(40), d.toDoubleArray(), el)
                        }
                    } else if (r.type == "STYLE") {
                        val nm = r.s(2)?.trim()
                        if (!nm.isNullOrEmpty()) m.styles[symKey(nm)] = TextStyle(nm, r.s(3)?.trim() ?: "", r.s(4)?.trim() ?: "", r.d(40), r.d(41, 1.0), r.d(50), r.int(70), r.int(71))
                    } else if (r.type == "LAYER") {
                        val nm = r.s(2)?.trim() ?: continue
                        val c = r.int(62, 7)
                        val tc = r.s(420)?.let { fastInt(it) }?.let { (0xFF shl 24) or (it and 0xFFFFFF) }
                        val i = m.layerIndex(nm, tc ?: AciPalette.argb(abs(c).coerceIn(1, 255)))
                        m.layers[i].color = tc ?: AciPalette.argb(abs(c).coerceIn(1, 255))
                        m.layers[i].visible = c >= 0 && (r.int(70) and 1) == 0
                        lwRec(r)?.let { m.layers[i].lw = it }
                        r.s(6)?.trim()?.takeIf { it.isNotEmpty() && !it.equals("Continuous", true) }?.let { m.layers[i].ltype = it }
                    }
                    "BLOCKS" -> when (r.type) {
                        "BLOCK" -> { curName = (r.s(2) ?: r.s(3))?.trim()?.uppercase(); curBlock = ArrayList(); bx = r.d(10); by = r.d(20)
                            curName?.let { bases[it] = doubleArrayOf(bx, by) }; blockFrom = k }
                        "ENDBLK" -> { val nm = curName; val b = curBlock
                            if (nm != null && b != null) m.blocks[nm] = lazy?.let { LazyBlock(it, blockFrom, k - 1, bx, by) } ?: b
                            curName = null; curBlock = null }
                        else -> { val list = curBlock ?: continue
                            val isAtt = r.type == "ATTRIB"
                            // tembel blokta da çevrilir (katmanlar aynı sırayla oluşsun) ama sonuç tutulmaz
                            k = if (lazy != null) convert(m, recs, k - 1) { } else convert(m, recs, k - 1) { e0 -> val e = if (bx != 0.0 || by != 0.0) m.transform(e0, Affine.translate(-bx, -by)) else e0
                                if (e.type == CadEnt.T_INSERT) lastIns = e else if (isAtt) e.meta?.attOwner = lastIns
                                list.add(e) } }
                    }
                    "ENTITIES" -> { val ord = k - 1 - entStart; val isAtt = r.type == "ATTRIB"
                        k = convert(m, recs, k - 1) { e -> e.src = ord
                            if (e.type == CadEnt.T_INSERT) lastIns = e else if (isAtt) e.meta?.attOwner = lastIns
                            m.ents.add(e) } }
                }
            }
            if (m.ldFilters.isNotEmpty()) { for (e in m.ents) if (e != null) fixClip(e, bases); for (l in m.blocks.values) if (l !is LazyBlock) for (e in l) fixClip(e, bases) }
            m.ldDicts.clear(); m.ldFilters.clear()
            m.baseEnts = m.ents.toTypedArray()
            m.baseLayerColors = IntArray(m.layers.size) { m.layers[it].color }
            m.version++
            return m
        }

        /**
         * Çok yüzlü ağ (70 & 64) ya da ızgara ağ (70 & 16) yüzleri: her yüz bir 3DFACE (üçgen 9, dörtgen 12 değer).
         * Görüntüleyicideki gibi aynı köşe sırası; kaydedince yüzler 3DFACE olarak yazılır.
         */
        private fun meshFaces(recs: List<Rec>, from: Int, to: Int, r: Rec, flags: Int, out: (DoubleArray) -> Unit) {
            val px = ArrayList<Double>(); val py = ArrayList<Double>(); val pz = ArrayList<Double>()
            val faces = ArrayList<IntArray>()
            if (flags and 64 != 0) {
                for (j in from until to) { val v = recs[j]; if (v.type != "VERTEX") continue
                    val fl = v.int(70)
                    if (fl and 64 != 0) { px.add(v.d(10)); py.add(v.d(20)); pz.add(v.d(30)) }
                    else if (fl and 128 != 0) faces.add(IntArray(4) { abs(v.int(71 + it)) - 1 }) }
            } else {
                for (j in from until to) { val v = recs[j]; if (v.type != "VERTEX") continue; px.add(v.d(10)); py.add(v.d(20)); pz.add(v.d(30)) }
                val m = r.int(71); val n = r.int(72)
                if (m < 2 || n < 2 || px.size < m * n) return
                val mi = if (flags and 1 != 0) m else m - 1; val nj = if (flags and 32 != 0) n else n - 1
                for (i in 0 until mi) for (j in 0 until nj) { val i2 = (i + 1) % m; val j2 = (j + 1) % n
                    faces.add(intArrayOf(i * n + j, i * n + j2, i2 * n + j2, i2 * n + j)) }
            }
            val nv = px.size
            for (f in faces) {
                val c = IntArray(4); var k = 0
                for (q in 0 until 4) { val i = f[q]
                    if (i < 0 || i >= nv || (k > 0 && i == c[k - 1]) || (q == 3 && k > 0 && i == c[0])) continue
                    c[k++] = i }
                if (k < 3) continue
                out(DoubleArray(3 * k) { val i = c[it / 3]; when (it % 3) { 0 -> px[i]; 1 -> py[i]; else -> pz[i] } })
            }
        }

        /** Bir kaydı (ve POLYLINE köşelerini) nesneye çevirir; sonraki kayıt indisini döndürür. */
        private fun convert(m: CadModel, recs: List<Rec>, at: Int, out0: (CadEnt) -> Unit): Int {
            val lwv = lwRec(recs[at]) ?: -1
            val ltv = recs[at].s(6)?.trim()?.takeIf { it.isNotEmpty() && !it.equals("ByLayer", true) }
            val lts = recs[at].d(48, 1.0)
            val out: (CadEnt) -> Unit = { e -> e.lw = lwv
                if (ltv != null || abs(lts - 1.0) > 1e-9) (e.meta ?: EntMeta().also { e.meta = it }).let { it.ltype = ltv; it.ltScale = lts }
                out0(e) }
            val r = recs[at]; var k = at + 1
            if (r.type == DwgReader.PLACEHOLDER) return k   // yalnız kayıt sırasını korur
            if (r.int(67) == 1) {   // kağıt alanı
                if (r.type == "POLYLINE") { while (k < recs.size && recs[k].type == "VERTEX") k++; if (k < recs.size && recs[k].type == "SEQEND") k++ }
                return k
            }
            val layer = m.layerIndex(r.s(8)?.trim() ?: "0")
            val tc = r.s(420)?.let { fastInt(it) }?.let { (0xFF shl 24) or (it and 0xFFFFFF) }
            val ci = r.int(62, 256)
            val color = tc ?: if (ci in 1..255) AciPalette.argb(ci) else if (ci == 0) CadEnt.BYBLOCK else 0
            val flip = r.d(230, 1.0) < 0 && abs(r.d(210)) < 1e-9 && abs(r.d(220)) < 1e-9
            fun fx(x: Double) = if (flip) -x else x
            // eğik normal (210/220 ≠ 0): nesne koordinat sistemi (OCS) → dünya; ana ekrandaki okuyucuyla aynı yöntem.
            // Yapılmazsa bu nesneler milyonlarca metre uzağa düşer, CAD'de sınırlar ve GPU başlangıcı bozulur (titreme).
            val nX = r.d(210); val nY = r.d(220)
            val oc: Affine? = if ((abs(nX) > 1e-9 || abs(nY) > 1e-9) && r.type in OCS_TYPES &&
                !(r.type == "POLYLINE" && (r.int(70) and (8 or 16 or 64)) != 0))
                ocs(nX, nY, r.d(230, 1.0), if (r.type == "LWPOLYLINE") r.d(38) else r.d(30)) else null
            if (oc != null) { val o0 = out; val keepRot = r.type == "MTEXT" && r.has(11); return convertBody(m, recs, at, k, r, layer, color, flip, { e -> applyOcs(e, oc, keepRot); o0(e) }) }
            return convertBody(m, recs, at, k, r, layer, color, flip, out)
        }

        private val OCS_TYPES = setOf("CIRCLE", "ARC", "LWPOLYLINE", "POLYLINE", "SOLID", "TRACE", "TEXT", "ATTRIB", "MTEXT", "INSERT", "HATCH")

        /** AutoCAD keyfi eksen algoritması: OCS → dünya (z: nesnenin kotu). */
        internal fun ocs(nx0: Double, ny0: Double, nz0: Double, z: Double): Affine {
            val l = kotlin.math.sqrt(nx0 * nx0 + ny0 * ny0 + nz0 * nz0).takeIf { it > 1e-12 } ?: return Affine.I
            val nx = nx0 / l; val ny = ny0 / l; val nz = nz0 / l
            var ax: Double; var ay: Double; var az: Double
            if (abs(nx) < 1.0 / 64 && abs(ny) < 1.0 / 64) { ax = nz; ay = 0.0; az = -nx } else { ax = -ny; ay = nx; az = 0.0 }
            val la = kotlin.math.sqrt(ax * ax + ay * ay + az * az); ax /= la; ay /= la; az /= la
            val bx = ny * az - nz * ay; val by = nz * ax - nx * az
            return Affine(ax, ay, bx, by, nx * z, ny * z)
        }

        /** OCS'deki nesneyi dünyaya çevirir (konum, açılar, yay yönleri; aynalı dönüşümde ters çevrilir). */
        private fun applyOcs(e: CadEnt, t: Affine, keepRot: Boolean) {
            val mir = t.det < 0
            val th = Math.toDegrees(kotlin.math.atan2(t.b, t.a))
            for (q in 0 until e.p.size / 3) { val x = e.p[3 * q]; val y = e.p[3 * q + 1]; e.p[3 * q] = t.x(x, y); e.p[3 * q + 1] = t.y(x, y) }
            when (e.type) {
                CadEnt.T_ARC -> if (mir) { val a = e.a0; e.a0 = th - e.a1; e.a1 = th - a } else { e.a0 += th; e.a1 += th }
                CadEnt.T_PLINE -> if (mir) e.bulge = e.bulge?.let { b -> DoubleArray(b.size) { -b[it] } }
                CadEnt.T_TEXT -> { if (!keepRot) e.rot = if (mir) th - e.rot else th + e.rot
                    e.meta?.p2?.let { q -> val x = q[0]; val y = q[1]; q[0] = t.x(x, y); q[1] = t.y(x, y) } }
                CadEnt.T_INSERT -> if (mir) { e.rot = th - e.rot; e.sy = -e.sy } else e.rot += th
                CadEnt.T_RAW -> { e.rawLines = e.rawLines?.let { l -> DoubleArray(l.size) { k -> if (l[k].isNaN()) Double.NaN else if (k % 2 == 0) t.x(l[k], l[k + 1]) else t.y(l[k - 1], l[k]) } }
                    if (e.hatch != null) e.hatchTf = t }
            }
        }

        private fun convertBody(m: CadModel, recs: List<Rec>, at: Int, k0: Int, r: Rec, layer: Int, color: Int, flip: Boolean, out: (CadEnt) -> Unit): Int {
            var k = k0
            fun fx(x: Double) = if (flip) -x else x
            when (r.type) {
                "LINE" -> out(CadEnt(CadEnt.T_LINE, layer, color, doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(11), r.d(21), r.d(31))))
                "POINT" -> out(CadEnt(CadEnt.T_POINT, layer, color, doubleArrayOf(r.d(10), r.d(20), r.d(30)), name = r.s(1)?.trim()?.ifEmpty { null }, code = r.s(3)?.trim()?.ifEmpty { null }))
                "CIRCLE" -> out(CadEnt(CadEnt.T_CIRCLE, layer, color, doubleArrayOf(fx(r.d(10)), r.d(20), r.d(30)), r = r.d(40)))
                "ARC" -> { var a0 = r.d(50); var a1 = r.d(51); if (flip) { val t = 180 - a1; a1 = 180 - a0; a0 = t }
                    out(CadEnt(CadEnt.T_ARC, layer, color, doubleArrayOf(fx(r.d(10)), r.d(20), r.d(30)), r = r.d(40), a0 = a0, a1 = a1)) }
                "LWPOLYLINE" -> {
                    val xs = ArrayList<Double>(); val bs = ArrayList<Double>(); val z = r.d(38)
                    var cx = Double.NaN
                    for (j in r.codes.indices) when (r.codes[j]) {
                        10 -> { cx = (r.numOrNull(j) ?: 0.0) }
                        20 -> { xs.add(fx(cx)); xs.add((r.numOrNull(j) ?: 0.0)); xs.add(z); bs.add(0.0) }
                        42 -> if (bs.isNotEmpty()) bs[bs.size - 1] = (r.numOrNull(j) ?: 0.0) * (if (flip) -1 else 1)
                    }
                    if (xs.size >= 6) out(CadEnt(CadEnt.T_PLINE, layer, color, xs.toDoubleArray(), closed = (r.int(70) and 1) != 0, bulge = if (bs.any { it != 0.0 }) bs.toDoubleArray() else null,
                        meta = r.d(43).takeIf { it > 0 }?.let { EntMeta(width = it) }))
                }
                "POLYLINE" -> {
                    val flags = r.int(70)
                    val xs = ArrayList<Double>(); val bs = ArrayList<Double>()
                    val elev = r.d(30)
                    while (k < recs.size && recs[k].type == "VERTEX") {
                        val v = recs[k]; k++
                        if (v.int(70) and 16 != 0) continue
                        xs.add(fx(v.d(10))); xs.add(v.d(20)); xs.add(if (flags and 8 != 0) v.d(30) else (if (v.has(30)) v.d(30) else elev)); bs.add(v.d(42) * (if (flip) -1 else 1))
                    }
                    if (k < recs.size && recs[k].type == "SEQEND") k++
                    if (flags and (16 or 64) != 0) { meshFaces(recs, at + 1, k, r, flags) { p -> out(CadEnt(CadEnt.T_FACE, layer, color, p, closed = true)) }; return k }
                    if (xs.size >= 6) out(CadEnt(CadEnt.T_PLINE, layer, color, xs.toDoubleArray(), closed = (flags and 1) != 0, bulge = if (bs.any { it != 0.0 }) bs.toDoubleArray() else null))
                }
                "3DFACE" -> {
                    val p = doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(11), r.d(21), r.d(31), r.d(12), r.d(22), r.d(32), r.d(13), r.d(23), r.d(33))
                    val tri = abs(p[9] - p[6]) < 1e-9 && abs(p[10] - p[7]) < 1e-9
                    out(CadEnt(CadEnt.T_FACE, layer, color, if (tri) p.copyOf(9) else p, closed = true))
                }
                "TEXT", "ATTRIB", "MTEXT" -> {
                    var t = r.s(1) ?: ""
                    var raw: String? = null
                    if (r.type == "MTEXT") { val sb = StringBuilder(); for (j in r.codes.indices) if (r.codes[j] == 3) sb.append(r.vals[j]); sb.append(t); raw = sb.toString(); t = cleanMtext(raw) }
                    if (t.isBlank()) return k
                    var x = r.d(10); var y = r.d(20)
                    val meta = EntMeta(style = r.s(7)?.trim()?.ifEmpty { null })
                    if (r.type != "MTEXT") {
                        meta.ha = r.int(72); meta.va = r.int(73); meta.wf = r.d(41, 1.0); meta.obl = r.d(51)
                        if ((meta.ha != 0 || meta.va != 0) && r.has(11)) { meta.p2 = doubleArrayOf(fx(x), y, r.d(30)); x = r.d(11); y = r.d(21) }
                        if (r.type == "ATTRIB") meta.attTag = r.s(2)?.trim()
                    } else {
                        meta.mtext = raw; meta.attach = r.int(71, 1); meta.mwidth = r.d(41); meta.lineSp = r.d(44, 1.0)
                    }
                    val rot = if (r.type == "MTEXT" && r.has(11)) Math.toDegrees(atan2(r.d(21), r.d(11))) else r.d(50)
                    out(CadEnt(CadEnt.T_TEXT, layer, color, doubleArrayOf(fx(x), y, r.d(30)), text = t.trim(), h = r.d(40, 1.0), rot = rot, meta = meta))
                }
                "INSERT" -> {
                    val nm = r.s(2)?.trim() ?: return k
                    out(CadEnt(CadEnt.T_INSERT, layer, color, doubleArrayOf(fx(r.d(10)), r.d(20), r.d(30)), name = nm, sx = r.d(41, 1.0), sy = r.d(42, 1.0), rot = r.d(50),
                        clip = (if (m.ldFilters.isEmpty()) null else XClip.of(r, m.ldDicts, m.ldFilters)) ?: XClip.fromXdata(r)))
                }
                "ELLIPSE" -> {
                    val cx = r.d(10); val cy = r.d(20); val mx = r.d(11); val my = r.d(21); val ratio = r.d(40, 1.0)
                    val t0 = r.d(41, 0.0); var t1 = r.d(42, 2 * PI); if (t1 <= t0) t1 += 2 * PI
                    val full = abs(t1 - t0 - 2 * PI) < 1e-9
                    val steps = max(16, ceil((t1 - t0) / (2 * PI) * 72).toInt())
                    val n = if (full) steps else steps + 1
                    val p = DoubleArray(3 * n)
                    for (i in 0 until n) { val t = t0 + (t1 - t0) * i / steps
                        p[3 * i] = cx + mx * cos(t) - ratio * my * sin(t); p[3 * i + 1] = cy + my * cos(t) + ratio * mx * sin(t); p[3 * i + 2] = r.d(30) }
                    out(CadEnt(CadEnt.T_PLINE, layer, color, p, closed = full))
                }
                "SPLINE" -> {
                    val fit = ArrayList<Double>(); val ctl = ArrayList<Double>()
                    for (j in r.codes.indices) when (r.codes[j]) { 10, 20, 30 -> ctl.add((r.numOrNull(j) ?: 0.0)); 11, 21, 31 -> fit.add((r.numOrNull(j) ?: 0.0)) }
                    val src = if (fit.size >= 6) fit else ctl
                    // koordinatlar 10/20/30 sırasıyla gelir; 30 yoksa ikili
                    val has3 = r.codes.count { it == 30 || it == 31 } > 0
                    val p = ArrayList<Double>()
                    if (has3) p.addAll(src.take(src.size - src.size % 3)) else { var i = 0; while (i + 1 < src.size) { p.add(src[i]); p.add(src[i + 1]); p.add(0.0); i += 2 } }
                    if (p.size >= 6) out(CadEnt(CadEnt.T_PLINE, layer, color, p.toDoubleArray(), closed = (r.int(70) and 1) != 0))
                }
                "SOLID", "TRACE" -> out(CadEnt(CadEnt.T_PLINE, layer, color, doubleArrayOf(r.d(10), r.d(20), 0.0, r.d(11), r.d(21), 0.0, r.d(13), r.d(23), 0.0, r.d(12), r.d(22), 0.0), closed = true, meta = EntMeta(kind = "SOLID")))
                "LEADER" -> {
                    // kılavuz çizgisi: köşeleri açık çoklu çizgi (ok başı bloğu yok)
                    val xs = ArrayList<Double>(); var cx = Double.NaN
                    for (j in r.codes.indices) when (r.codes[j]) { 10 -> cx = r.numOrNull(j) ?: 0.0; 20 -> { xs.add(fx(cx)); xs.add(r.numOrNull(j) ?: 0.0); xs.add(0.0) } }
                    if (xs.size >= 6) out(CadEnt(CadEnt.T_PLINE, layer, color, xs.toDoubleArray()))
                }
                "HATCH" -> {
                    // korunur: sınır döngüleri gösterilir (desen ana ekranda çizilir)
                    val l = ArrayList<Double>()
                    var first = true
                    for (j in r.codes.indices) when (r.codes[j]) {
                        92 -> { if (!first) { l.add(Double.NaN); l.add(Double.NaN) }; first = false }
                        10 -> l.add((r.numOrNull(j) ?: 0.0)); 20 -> l.add((r.numOrNull(j) ?: 0.0))
                    }
                    if (l.size >= 6) out(CadEnt(CadEnt.T_RAW, layer, color, doubleArrayOf(l[0], l[1], r.d(30)), rawLines = l.toDoubleArray(), rawType = "Tarama",
                        hatch = HatchGeo.parse(r), hatchTf = if (flip) Affine(-1.0, 0.0, 0.0, 1.0, 0.0, 0.0) else null,
                        meta = EntMeta(hName = r.s(2)?.trim()?.ifEmpty { null }, hAngle = r.d(52), hScale = r.d(41, 1.0), hStyle = r.int(75), hType = r.int(76, 1))))
                }
                "DIMENSION" -> {
                    val nm = r.s(2)?.trim() ?: return k
                    out(CadEnt(CadEnt.T_INSERT, layer, color, doubleArrayOf(0.0, 0.0, 0.0), name = nm))
                }
                else -> {}
            }
            return k
        }

        /** Kayıttan çizgi kalınlığı: DXF 370 ya da PEGAXCAD genişletilmiş verisi; yoksa null. */
        private fun lwRec(r: Rec): Int? {
            for (j in r.codes.indices) if (r.codes[j] == 1001 && r.vals[j].trim() == "PEGAXCAD") {
                for (k in j + 1 until r.codes.size) { if (r.codes[k] == 1001) break; if (r.codes[k] == 1070) return fastInt(r.vals[k].trim()) }
            }
            if (r.has(370)) return r.int(370, -1)
            return null
        }

        private val mtCodes = Regex("\\\\[fFHWQTACcp][^;]*;|\\\\[LlOoKkNn]|[{}]")
        internal fun cleanMtext(s: String) = mtCodes.replace(s.replace("\\P", " "), "").replace("\\~", " ")
    }
}

/** 2B afin dönüşüm: x' = a·x + c·y + e, y' = b·x + d·y + f. */
class Affine(val a: Double, val b: Double, val c: Double, val d: Double, val e: Double, val f: Double) {
    fun x(px: Double, py: Double) = a * px + c * py + e
    fun y(px: Double, py: Double) = b * px + d * py + f
    fun then(o: Affine) = Affine(a * o.a + c * o.b, b * o.a + d * o.b, a * o.c + c * o.d, b * o.c + d * o.d, a * o.e + c * o.f + e, b * o.e + d * o.f + f)
    val det get() = a * d - b * c
    fun inverse(): Affine? { val k = det; if (abs(k) < 1e-300) return null
        return Affine(d / k, -b / k, -c / k, a / k, (c * f - d * e) / k, (b * e - a * f) / k) }
    companion object {
        val I = Affine(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
        fun translate(x: Double, y: Double) = Affine(1.0, 0.0, 0.0, 1.0, x, y)
        fun scale(sx: Double, sy: Double) = Affine(sx, 0.0, 0.0, sy, 0.0, 0.0)
        fun rotate(deg: Double): Affine { val r = Math.toRadians(deg); return Affine(cos(r), sin(r), -sin(r), cos(r), 0.0, 0.0) }
        /** (px, py) etrafında döndürme / ölçek. */
        fun about(px: Double, py: Double, m: Affine) = translate(px, py).then(m).then(translate(-px, -py))
        /** a–b doğrusuna göre aynalama. */
        fun mirror(ax: Double, ay: Double, bx: Double, by: Double): Affine {
            val ang = atan2(by - ay, bx - ax); val c2 = cos(2 * ang); val s2 = sin(2 * ang)
            return about(ax, ay, Affine(c2, s2, s2, -c2, 0.0, 0.0))
        }
    }
}

object Geo2 {
    /** Şişkinlikli parça: ara noktalar (x,y; uçlar dahil). */
    fun bulgePoints(x1: Double, y1: Double, x2: Double, y2: Double, b: Double): DoubleArray {
        val a = bulgeArc(x1, y1, x2, y2, b)
        val sweep = 4 * atan(b)
        val steps = max(2, ceil(abs(sweep) / (2 * PI) * 72).toInt())
        val a0 = atan2(y1 - a[1], x1 - a[0])
        val out = DoubleArray((steps + 1) * 2)
        for (i in 0..steps) { val t = a0 + sweep * i / steps; out[2 * i] = a[0] + a[2] * cos(t); out[2 * i + 1] = a[1] + a[2] * sin(t) }
        out[0] = x1; out[1] = y1; out[2 * steps] = x2; out[2 * steps + 1] = y2
        return out
    }

    /** Şişkinlikten yay: merkez x, y, yarıçap, başlangıç ve bitiş açısı (derece, saat tersi). */
    fun bulgeArc(x1: Double, y1: Double, x2: Double, y2: Double, b: Double): DoubleArray {
        val k = (1 - b * b) / (4 * b)
        val cx = (x1 + x2) / 2 - (y2 - y1) * k; val cy = (y1 + y2) / 2 + (x2 - x1) * k
        val r = hypot(x1 - cx, y1 - cy)
        var s = Math.toDegrees(atan2(y1 - cy, x1 - cx)); var e = Math.toDegrees(atan2(y2 - cy, x2 - cx))
        if (b < 0) { val t = s; s = e; e = t }
        return doubleArrayOf(cx, cy, r, s, e)
    }

    /** Üç noktadan geçen yay: merkez x, y, yarıçap, başlangıç, bitiş (saat tersi); doğrusal ise null. */
    fun arc3(x1: Double, y1: Double, x2: Double, y2: Double, x3: Double, y3: Double): DoubleArray? {
        val d = 2 * (x1 * (y2 - y3) + x2 * (y3 - y1) + x3 * (y1 - y2))
        if (abs(d) < 1e-12) return null
        val ux = ((x1 * x1 + y1 * y1) * (y2 - y3) + (x2 * x2 + y2 * y2) * (y3 - y1) + (x3 * x3 + y3 * y3) * (y1 - y2)) / d
        val uy = ((x1 * x1 + y1 * y1) * (x3 - x2) + (x2 * x2 + y2 * y2) * (x1 - x3) + (x3 * x3 + y3 * y3) * (x2 - x1)) / d
        val r = hypot(x1 - ux, y1 - uy)
        var s = Math.toDegrees(atan2(y1 - uy, x1 - ux)); var e = Math.toDegrees(atan2(y3 - uy, x3 - ux))
        // orta nokta yay üzerinde değilse yön ters
        val ccw = (x2 - x1) * (y3 - y1) - (y2 - y1) * (x3 - x1) > 0
        if (!ccw) { val t = s; s = e; e = t }
        return doubleArrayOf(ux, uy, r, s, e)
    }

    @Suppress("unused") fun tanDeg(d: Double) = tan(Math.toRadians(d))
}

/** RGB → en yakın ACI (DXF R12 renkleri). */
object AciMatch {
    fun nearest(argb: Int): Int {
        var best = 7; var bd = Long.MAX_VALUE
        val r = (argb shr 16) and 0xFF; val g = (argb shr 8) and 0xFF; val b = argb and 0xFF
        for (i in 1..255) {
            val c = AciPalette.rgb(i)
            val dr = r - ((c shr 16) and 0xFF); val dg = g - ((c shr 8) and 0xFF); val db = b - (c and 0xFF)
            val d = dr.toLong() * dr + dg.toLong() * dg + db.toLong() * db
            if (d < bd) { bd = d; best = i; if (d == 0L) break }
        }
        return best
    }
}

internal class DoubleArrayBuf { private var d = DoubleArray(64); var size = 0
    fun add(v: Double) { if (size == d.size) d = d.copyOf(size * 2); d[size++] = v }
    fun toArray() = d.copyOf(size) }
