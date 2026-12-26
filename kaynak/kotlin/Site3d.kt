package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * 3B vaziyet: vaziyet planından (DWG/DXF/NCZ) binaları, ada içi yolları, kaldırımları, yeşil ve oyun alanlarını,
 * ağaçları ve istinat duvarlarını 3B sahneye çevirir. Android'den bağımsız (masaüstünde sınanabilir).
 *
 * Katmanlar adlarına göre tahmin edilen bir **role** eşlenir (kullanıcı değiştirebilir, kurallar saklanır).
 * Kotlar çizimdeki yazılardan okunur: SBK / ±0.00 (subasman), TSK (tesviye kotu: araziye proje kotu; parantezli göreli değeri varsa ±0.00 de ondan), kat sayısı (B+Z+5, Z+2, 4 KAT);
 * arazi; kot noktaları, eş yükselti eğrileri ve kot yazılarından üçgenlenir.
 */
object Site3d {

    enum class Role(val label: String, val color: Int) {
        NONE(Tr("Kullanma"), 0xFF808080.toInt()),
        BUILDING(Tr("Bina oturumu"), 0xFFE9E2D3.toInt()),
        ROAD(Tr("Yol (asfalt)"), 0xFF4A4F57.toInt()),
        WALK(Tr("Kaldırım / sert zemin"), 0xFFC9C3B6.toInt()),
        GREEN(Tr("Yeşil alan"), 0xFF6FA552.toInt()),
        PLAY(Tr("Oyun / spor alanı"), 0xFFD9774A.toInt()),
        WATER(Tr("Havuz / su"), 0xFF4F9BD9.toInt()),
        PARKING(Tr("Otopark"), 0xFF6B7078.toInt()),
        TREE(Tr("Ağaç"), 0xFF3F7F3A.toInt()),
        WALL(Tr("İstinat duvarı"), 0xFFA7A29A.toInt()),
        CURB(Tr("Bordür"), 0xFFD8D4CC.toInt()),
        GROUND(Tr("Mevcut arazi kotu (nokta, eğri)"), 0xFFB9A27A.toInt()),
        DESIGN(Tr("Proje kotu (yol, platform, sert zemin)"), 0xFFD9B44A.toInt());
    }

    /** Alan rollerinin zeminden yüksekliği (üst üste binen alanlar birbirini ezmesin; kaldırım bordür kadar yüksek). */
    fun lift(r: Role) = when (r) { Role.ROAD -> 0.03; Role.PARKING -> 0.04; Role.GREEN -> 0.06; Role.PLAY -> 0.08; Role.WALK -> 0.15; Role.WATER -> 0.02; else -> 0.0 }

    // ------------------------------------------------------------------ katman adından rol tahmini
    private fun tokens(name: String) = CodeDraw.norm(name).replace(Regex("[^A-Z0-9]+"), " ").trim()

    fun guess(layer: String): Role {
        val n = " " + tokens(layer) + " "
        fun has(vararg w: String) = w.any { n.contains(it) }
        if (has(" YAZI", " ADI", "TEXT", " NO ", " AKS", "KOLON", "PERDE", "ANTET", "CERCEVE", "OLCU", "DIM", "TARAMA ", "HATCH", "IMAR", "PAFTA", "KESIT", "CEPHE", "MIMARI")) {
            // yazı / mimari pafta katmanları: kot yazısı katmanı olabilir
            return if (has(" KOT", "NKOT", "KOTU", "KOTLAR") && !has(" ADI")) (if (designish(n)) Role.DESIGN else Role.GROUND) else Role.NONE
        }
        return when {
            has("OTURUM", " BINA ", " BINALAR", " YAPI ", " BUILDING", "BINA SINIR", "YAPI SINIR", " MEVCUT BINA") -> Role.BUILDING
            has("ISTINAT", "DUVAR", " WALL") && !has("KOT") -> Role.WALL
            has("BORDUR") -> Role.CURB
            has("HAVUZ", " GOLET", " POOL", " SU ALANI") -> Role.WATER
            has("OYUN", "SPOR", "BASKET", "FITNESS", "TENIS", "PLAYGROUND", "FUTBOL", "VOLEYBOL") -> Role.PLAY
            has("OTOPARK", "PARKING") -> Role.PARKING
            has("YESIL", " CIM", "CIM ", " GREEN", " BAHCE", "CP CIM", "PEYZAJ YESIL") -> Role.GREEN
            has("AGAC", "BITKI", " TREE", "TILIA", "PINUS", "PLATANUS", "ACER ") -> Role.TREE
            has("KALDIRIM", "TRETUVAR", "SERT ZEMIN", "PARKE", "YAYA", " PLAZA", "SIDEWALK") && !has("KOT") -> Role.WALK
            has(" YOL", "YOL ", "YOLU", "ASFALT", " ROAD", "E YOL") && !has("KOT", "AKS", "ORTA") -> Role.ROAD
            has(" KOT", "KOT ", "KOTU", "KOTLAR") && designish(n) -> Role.DESIGN
            has(" KOT", "NKOT", "KOTU", "KOTLAR", "EGRI", "KONTUR", "CONTOUR", "NOKTA", " ZEMIN NOKTA", "PLANKOTE", "TOPO") -> Role.GROUND
            has(" PEYZAJ") -> Role.TREE      // yalnız blok içeren peyzaj katmanı: bitki sembolleri
            else -> Role.NONE
        }
    }

    private fun designish(n: String) = listOf("YOL", "SERT", "PZY", "PEYZAJ", "PROJE", "PLATFORM", "TSK", "KIRMIZI", "TRETUVAR", "KALDIRIM", "AVL", "TESVIYE", "BITMIS").any { n.contains(it) }

    // ------------------------------------------------------------------ sahne
    class Building(
        /** taban çokgeni (x,y…) saat yönünün tersine */
        val poly: DoubleArray,
        var base: Double, var height: Double, var floors: Int,
        var name: String,
        /** kaynakların kısa açıklaması: "SBK yazısı", "kat: B+Z+5", "arazi"… */
        var baseFrom: String, var heightFrom: String,
        val layer: Int
    ) {
        val area get() = abs(Poly2.area(poly))
        val cx get() = Poly2.centroid(poly)[0]
        val cy get() = Poly2.centroid(poly)[1]
        val top get() = base + height
    }
    class Area(val role: Role, val poly: DoubleArray, val layer: Int)
    class Tree(val x: Double, val y: Double, val crown: Double, val layer: Int)
    class Wall(val xy: DoubleArray, val height: Double, val role: Role, val layer: Int)

    class Scene(
        val buildings: MutableList<Building>, val areas: List<Area>, val trees: List<Tree>, val walls: List<Wall>,
        /** arazi (yoksa null: düz zemin [baseZ]) */
        val ground: TinModel?, val groundPts: Int,
        /** zemin yokken kullanılan kot */
        val baseZ: Double,
        /** sahnenin plan sınırı x0,y0,x1,y1 */
        val box: DoubleArray,
        /** bağlam çizgileri (x1,y1,x2,y2…) */
        val lines: DoubleArray,
        val notes: List<String>
    ) {
        fun zAt(x: Double, y: Double): Double = ground?.zAt(x, y)?.takeIf { !it.isNaN() } ?: baseZ
    }

    class Options(
        var floorH: Double = 3.0,
        var defaultFloors: Int = 2,
        var wallH: Double = 1.2,
        var useLines: Boolean = true,
        /** çizim biriminin metredeki karşılığı: 1 = metre, 100 = cm, 1000 = mm, 20 = 1/50 ölçekli mm pafta */
        var unit: Double = 1.0,
        /** yalnız bu bölge (çizim birimiyle x0,y0,x1,y1); null = bütün çizim */
        var region: DoubleArray? = null,
        /** çizimde kot noktası yoksa kullanılacak arazi modeli (çizimin 3DFACE üçgenleri ya da işin yüzeyi) */
        var terrain: TinModel? = null,
        /** proje kotunun mevcut araziyi geçersiz kıldığı yarıçap (m) */
        var designRadius: Double = 10.0
    )

    // ------------------------------------------------------------------ kot yazıları
    private fun num(s: String) = s.replace(',', '.').toDoubleOrNull()
    private val reSbk = Regex("""S\s*\.?\s*B\s*\.?\s*K\s*\.?\s*[:=]?\s*(?:(?:±|%%P|\+/-|\+-|\+|-)?\s*0[.,]00\s*[=(]?\s*)?\(?\s*(\d{1,4}[.,]\d{1,3})""")
    private val rePm = Regex("""(?:±|%%P|\+/-|\+-|\+)\s*0[.,]00\s*(?:=|\(|:)\s*(\d{1,4}[.,]\d{1,3})""")
    private val reTsk = Regex("""T\s*\.?\s*S\s*\.?\s*K\s*\.?\s*[:=]\s*(\d{1,4}[.,]\d{1,3})(?:\s*\(\s*([+-]?\s*\d{1,3}[.,]\d{1,3})\s*\))?""")
    private val reFloors = Regex("""(?:^|[^A-Z0-9])(?:\d?\s*B\s*\+\s*)*Z\s*\+\s*(\d{1,2})(?![0-9.,])""")
    private val reKat = Regex("""(\d{1,2})\s*(?:NORMAL\s*)?KAT(?:LI)?\b""")
    private val reNum = Regex("""^[+]?\s*(\d{1,4}[.,]\d{1,3})\s*m?$""")

    class TextInfo(val x: Double, val y: Double, val sbk: Double = Double.NaN, val top: Double = Double.NaN, val rel: Double = Double.NaN,
                   val floors: Int = 0, val floorText: String = "", val raw: String = "")

    fun parse(text: String, x: Double, y: Double): TextInfo? {
        val u = CodeDraw.norm(text.replace("%%p", "±").replace("%%P", "±"))
        // TSK = tesviye kotu (bina çevresindeki bitmiş zemin); parantezdeki değer ±0.00'a göre → ±0.00 = TSK − göreli
        reTsk.find(u)?.let { m -> val a = num(m.groupValues[1]); val r = num(m.groupValues[2].replace(" ", "")) ?: Double.NaN; if (a != null && a > 0) return TextInfo(x, y, top = a, rel = r, raw = text) }
        (reSbk.find(u) ?: rePm.find(u))?.let { m -> val a = num(m.groupValues[1]); if (a != null && a > 0.5) return TextInfo(x, y, sbk = a, raw = text) }
        reFloors.find(u)?.let { m -> val k = m.groupValues[1].toInt(); if (k in 0..60) return TextInfo(x, y, floors = k + 1, floorText = m.value.trim().trimStart { !it.isLetterOrDigit() }, raw = text) }
        if (u.trim() == "Z" || u.trim() == "Z.") return TextInfo(x, y, floors = 1, floorText = "Z", raw = text)
        reKat.find(u)?.let { m -> val k = m.groupValues[1].toInt(); if (k in 1..60 && !u.contains("ADET")) return TextInfo(x, y, floors = k, floorText = m.value, raw = text) }
        return null
    }

    // ------------------------------------------------------------------ çıkarım
    /** Katman başına rol: kaydedilmiş kural yoksa adından tahmin. */
    fun roles(m: CadModel, saved: Map<String, Role>): Array<Role> {
        val cnt = IntArray(m.layers.size); for (e in m.ents) if (e != null && e.layer in cnt.indices) cnt[e.layer]++
        return Array(m.layers.size) { i ->
            val n = m.layers[i].name
            saved[CodeDraw.norm(n)] ?: guess(n).let { g ->
                // binlerce nesneli "duvar" katmanı mimari plan duvarıdır (istinat değil)
                if (g == Role.WALL && cnt[i] > 400) Role.NONE else g
            }
        }
    }

    private const val MAX_DEPTH = 4

    /**
     * Çizim birimi tahmini: 3B noktaların kotu ile hemen yanındaki kot yazısının oranı (ör. 10767 / 538.4 = 20 → 1/50
     * ölçekli mm pafta). Oran tutarlı değilse 1 (metre).
     */
    fun detectUnit(m: CadModel, roles: Array<Role>, region: DoubleArray? = null): Double {
        val pts = ArrayList<DoubleArray>(); val txt = ArrayList<DoubleArray>()
        val visit = { e: CadEnt ->
            val r = roles.getOrElse(e.layer) { Role.NONE }
            if (e.type == CadEnt.T_POINT && abs(e.z(0)) > 1e-3 && pts.size < 4000) pts.add(doubleArrayOf(e.x(0), e.y(0), e.z(0)))
            if (e.type == CadEnt.T_TEXT && (r == Role.GROUND || r == Role.DESIGN) && txt.size < 4000)
                e.text?.let { t -> reNum.matchEntire(t.trim())?.let { mm -> num(mm.groupValues[1])?.let { v -> txt.add(doubleArrayOf(e.x(0), e.y(0), v, max(e.h, 1e-6))) } } }
        }
        if (region != null) m.query(region[0], region[1], region[2], region[3]) { i -> m.ents[i]?.let(visit) } else m.ents.forEach { it?.let(visit) }
        if (pts.size < 5 || txt.size < 5) return 1.0
        // yazıları ızgaraya koy; her noktaya en yakın yazı (yazı boyunun 4 katı içinde)
        val ratios = ArrayList<Double>()
        val hMed = txt.map { it[3] }.sorted()[txt.size / 2]
        val cell = hMed * 4
        val grid = HashMap<Long, MutableList<DoubleArray>>()
        fun key(x: Double, y: Double) = (kotlin.math.floor(x / cell).toLong() shl 32) xor (kotlin.math.floor(y / cell).toLong() and 0xffffffffL)
        for (t in txt) grid.getOrPut(key(t[0], t[1])) { ArrayList() }.add(t)
        for (p in pts) {
            val cx = kotlin.math.floor(p[0] / cell).toLong(); val cy = kotlin.math.floor(p[1] / cell).toLong()
            var best: DoubleArray? = null; var bd = cell
            for (ix in cx - 1..cx + 1) for (iy in cy - 1..cy + 1) grid[(ix shl 32) xor (iy and 0xffffffffL)]?.forEach { t -> val d = hypot(t[0] - p[0], t[1] - p[1]); if (d < bd) { bd = d; best = t } }
            best?.let { if (it[2] > 1e-6) ratios.add(p[2] / it[2]) }
        }
        if (ratios.size < 5) return 1.0
        ratios.sort()
        val med = ratios[ratios.size / 2]
        val close = ratios.count { abs(it - med) < 0.01 * med }
        if (close < ratios.size * 0.6 || abs(med - 1) < 0.01) return 1.0
        val std = doubleArrayOf(10.0, 20.0, 25.0, 40.0, 50.0, 100.0, 200.0, 500.0, 1000.0)
        return std.minByOrNull { abs(it - med) }?.takeIf { abs(it - med) < 0.02 * it } ?: med
    }

    /** Nesneyi (bloklar açılarak) dünya koordinatlı yalın nesnelere ayırır. */
    private fun flatten(m: CadModel, e: CadEnt, depth: Int, out: (CadEnt) -> Unit) {
        if (e.type == CadEnt.T_INSERT && depth < MAX_DEPTH) { for (c in m.explode(e)) flatten(m, c, depth + 1, out) }
        else out(e)
    }

    /** Kapalı halkalar (dünya x,y…): kapalı çoklu çizgi, daire, tarama sınırı, 3B yüz. */
    private fun rings(m: CadModel, e: CadEnt, out: (DoubleArray) -> Unit) {
        when (e.type) {
            CadEnt.T_PLINE -> {
                val closed = e.closed || (e.n > 3 && hypot(e.x(0) - e.x(e.n - 1), e.y(0) - e.y(e.n - 1)) < 0.01)
                if (!closed || e.n < 3) return
                val xy = ArrayList<Double>()
                m.segments(e) { a, b, _, _ -> xy.add(a); xy.add(b) }
                if (xy.size >= 6) out(xy.toDoubleArray())
            }
            CadEnt.T_CIRCLE -> { val k = 32; out(DoubleArray(2 * k) { i -> val a = 2 * Math.PI * (i / 2) / k; if (i % 2 == 0) e.x(0) + e.r * cos(a) else e.y(0) + e.r * sin(a) }) }
            CadEnt.T_FACE -> if (e.n >= 3) out(DoubleArray(2 * e.n) { i -> e.p[3 * (i / 2) + (i % 2)] })
            CadEnt.T_RAW -> {
                val l = e.rawLines ?: return
                if (e.rawType?.startsWith("Tarama") != true) return
                var cur = ArrayList<Double>()
                var k = 0
                while (k + 1 < l.size) {
                    if (l[k].isNaN() || l[k + 1].isNaN()) { if (cur.size >= 6) out(cur.toDoubleArray()); cur = ArrayList(); k += if (l[k].isNaN()) 1 else 2; continue }
                    cur.add(l[k]); cur.add(l[k + 1]); k += 2
                }
                if (cur.size >= 6) out(cur.toDoubleArray())
            }
        }
    }

    /**
     * Sahneyi kurar. [roles]: katman başına rol ([roles] fonksiyonundan). [overrides]: "x,y" anahtarlı (taban ortası,
     * 0,1 m yuvarlanmış) bina düzeltmeleri — kat sayısı, kot.
     */
    fun build(m: CadModel, roles: Array<Role>, opt: Options = Options()): Scene {
        val notes = ArrayList<String>()
        val foot = ArrayList<Pair<DoubleArray, Int>>()
        val areas = ArrayList<Area>(); val trees = ArrayList<Tree>(); val walls = ArrayList<Wall>()
        val texts = ArrayList<TextInfo>(); val names = ArrayList<Triple<Double, Double, String>>()
        val gx = ArrayList<Double>(); val gy = ArrayList<Double>(); val gz = ArrayList<Double>(); val gd = ArrayList<Boolean>()
        val numTexts = ArrayList<DoubleArray>()
        val loose = HashMap<Pair<Role, Int>, DoubleArrayBuf>()

        fun role(e: CadEnt) = roles.getOrElse(e.layer) { Role.NONE }

        val k = if (opt.unit > 0) opt.unit else 1.0
        val toM = Affine.scale(1 / k, 1 / k)
        val reg = opt.region
        val src: List<CadEnt?> = if (reg == null) m.ents else ArrayList<CadEnt?>().also { l -> m.query(reg[0], reg[1], reg[2], reg[3]) { i -> l.add(m.ents[i]) } }
        for (e0 in src) {
            val e1 = e0 ?: continue
            if (!m.visible(e1)) continue
            // çizim birimi metre değilse (cm, mm, 1/50 ölçekli pafta) metreye çevrilir; 3B noktaların kotu da
            val e = if (k == 1.0) e1 else m.transform(e1, toM).also { c -> if (c.type != CadEnt.T_TEXT) for (q in 0 until c.n) c.p[3 * q + 2] /= k }
            val r0 = role(e)
            // yazılar her katmanda taranır (kot / kat yazıları)
            if (e.type == CadEnt.T_TEXT) {
                val t = e.text ?: continue
                parse(t, e.x(0), e.y(0))?.let { texts.add(it) }
                if (r0 == Role.GROUND || r0 == Role.DESIGN) reNum.matchEntire(t.trim())?.let { mm -> num(mm.groupValues[1])?.let { v -> numTexts.add(doubleArrayOf(e.x(0), e.y(0), v, if (r0 == Role.DESIGN) 1.0 else 0.0)) } }
                val ln = CodeDraw.norm(m.layers.getOrNull(e.layer)?.name ?: "")
                if ((ln.contains("ADI") || ln.contains("BLOK") || ln.contains("NAME")) && t.trim().length in 2..40 && parse(t, 0.0, 0.0) == null) names.add(Triple(e.x(0), e.y(0), t.trim()))
                continue
            }
            if (r0 == Role.NONE) continue
            when (r0) {
                Role.TREE -> {
                    if (e.type == CadEnt.T_INSERT || e.type == CadEnt.T_CIRCLE) {
                        val b = m.bbox(e)
                        val d = max(b[2] - b[0], b[3] - b[1])
                        val crown = if (d.isFinite() && d > 0.3) d.coerceIn(1.5, 14.0) else 4.0
                        if (e.type == CadEnt.T_INSERT && d > 40) {
                            // büyük peyzaj bloğu: içindeki küçük bloklar ağaçtır
                            flatten(m, e, 0) { c -> if (c.type == CadEnt.T_CIRCLE && c.r in 0.5..8.0) trees.add(Tree(c.x(0), c.y(0), c.r * 2, e.layer)) }
                        } else trees.add(Tree((b[0] + b[2]) / 2, (b[1] + b[3]) / 2, crown, e.layer))
                    }
                }
                Role.GROUND, Role.DESIGN -> flatten(m, e, 0) { c ->
                    val des = r0 == Role.DESIGN
                    when (c.type) {
                        CadEnt.T_POINT -> if (abs(c.z(0)) > 1e-3) { gx.add(c.x(0)); gy.add(c.y(0)); gz.add(c.z(0)); gd.add(des) }
                        CadEnt.T_LINE, CadEnt.T_PLINE, CadEnt.T_FACE -> {
                            var last = DoubleArray(2) { Double.NaN }
                            for (k in 0 until c.n) {
                                if (abs(c.z(k)) < 1e-3) continue
                                if (!last[0].isNaN() && hypot(c.x(k) - last[0], c.y(k) - last[1]) < 1.0) continue
                                gx.add(c.x(k)); gy.add(c.y(k)); gz.add(c.z(k)); gd.add(des); last = doubleArrayOf(c.x(k), c.y(k))
                            }
                        }
                        CadEnt.T_TEXT -> c.text?.let { t -> reNum.matchEntire(t.trim())?.let { mm -> num(mm.groupValues[1])?.let { v -> numTexts.add(doubleArrayOf(c.x(0), c.y(0), v, if (des) 1.0 else 0.0)) } } }
                        CadEnt.T_INSERT -> if (abs(c.z(0)) > 1e-3 && abs(c.z(0)) < 9000) { gx.add(c.x(0)); gy.add(c.y(0)); gz.add(c.z(0)); gd.add(des) }
                    }
                }
                Role.WALL, Role.CURB -> flatten(m, e, 0) { c ->
                    if (c.type == CadEnt.T_LINE || c.type == CadEnt.T_PLINE || c.type == CadEnt.T_ARC) {
                        val xy = ArrayList<Double>()
                        var first = true
                        m.segments(c) { a, b, cc, d -> if (first) { xy.add(a); xy.add(b); first = false }; xy.add(cc); xy.add(d) }
                        if (xy.size >= 4) walls.add(Wall(xy.toDoubleArray(), if (r0 == Role.CURB) 0.15 else opt.wallH, r0, e.layer))
                    }
                }
                else -> flatten(m, e, 0) { c ->
                    rings(m, c) { ring ->
                        val a = abs(Poly2.area(ring))
                        if (r0 == Role.BUILDING) { if (a >= 6.0) foot.add(ring to e.layer) }
                        else if (a >= 0.5) areas.add(Area(r0, Poly2.ccw(ring), e.layer))
                    }
                    // açık çizgilerle çizilmiş taban / alan: parçalar sonra uç uca eklenip kapalı halka aranır (yol ve kaldırım
                    // kenarları hariç: adanın iç kenarı kapalıdır ama yol değildir)
                    if (c === e && (c.type == CadEnt.T_LINE || (c.type == CadEnt.T_PLINE && !c.closed)) && r0 != Role.ROAD && r0 != Role.WALK)
                        m.segments(c) { a, b, cc, d -> loose.getOrPut(r0 to e.layer) { DoubleArrayBuf() }.apply { add(a); add(b); add(cc); add(d) } }
                }
            }
        }
        for ((rl, buf) in loose) for (ring in ringsFromSegments(buf.toArray(), 0.05)) {
            val a = abs(Poly2.area(ring))
            if (rl.first == Role.BUILDING) { if (a >= 6.0) foot.add(ring to rl.second) } else if (a >= 0.5) areas.add(Area(rl.first, Poly2.ccw(ring), rl.second))
        }

        // ---- bina tabanları: yinelenenler (aynı çizginin taraması, iç içe blok) ve başka bir tabanın içindekiler atılır
        foot.sortByDescending { abs(Poly2.area(it.first)) }
        val kept = ArrayList<Pair<DoubleArray, Int>>()
        for ((p, l) in foot) {
            val c = Poly2.centroid(p); val a = abs(Poly2.area(p))
            val dup = kept.any { (q, _) ->
                val qa = abs(Poly2.area(q))
                (a <= qa * 1.02 && Geom.inPoly(q, c[0], c[1]) && insideCount(q, p) >= 0.8) ||
                        (hypot(Poly2.centroid(q)[0] - c[0], Poly2.centroid(q)[1] - c[1]) < 0.5 && abs(qa - a) < 0.1 * qa)
            }
            if (!dup) kept.add(Poly2.ccw(p) to l)
        }
        if (foot.size != kept.size) notes.add(Tr("{0} yinelenen / iç içe taban ayıklandı", (foot.size - kept.size)))

        // ---- sahne sınırı: binalar varsa onların çevresi; yoksa arazi noktaları ve alanlar (uçtaki %2'ler atılır:
        // paftanın köşesindeki tek tük nesne sahneyi büyütmesin)
        val box = doubleArrayOf(Double.MAX_VALUE, Double.MAX_VALUE, -Double.MAX_VALUE, -Double.MAX_VALUE)
        run {
            val xs = ArrayList<Double>(); val ys = ArrayList<Double>()
            for ((p, _) in kept) for (i in 0 until p.size / 2) { xs.add(p[2 * i]); ys.add(p[2 * i + 1]) }
            val robust = xs.isEmpty()
            if (robust) {
                for (a in areas) for (i in 0 until a.poly.size / 2) { xs.add(a.poly[2 * i]); ys.add(a.poly[2 * i + 1]) }
                for (i in gx.indices) { xs.add(gx[i]); ys.add(gy[i]) }
                for (t in numTexts) { xs.add(t[0]); ys.add(t[1]) }
            }
            if (xs.isNotEmpty()) {
                xs.sort(); ys.sort()
                val lo = if (robust) (xs.size * 0.02).toInt() else 0; val hi = if (robust) xs.size - 1 - lo else xs.size - 1
                box[0] = xs[lo]; box[2] = xs[hi]; box[1] = ys[lo]; box[3] = ys[hi]
            }
        }
        if (box[0] > box[2]) { val b = reg ?: m.bounds(); box[0] = b[0] / k; box[1] = b[1] / k; box[2] = b[2] / k; box[3] = b[3] / k }
        run { val pad = max(20.0, 0.08 * max(box[2] - box[0], box[3] - box[1])); box[0] -= pad; box[1] -= pad; box[2] += pad; box[3] += pad }
        fun inBox(x: Double, y: Double) = x >= box[0] && x <= box[2] && y >= box[1] && y <= box[3]
        areas.retainAll { a -> val c = Poly2.centroid(a.poly); inBox(c[0], c[1]) }
        trees.retainAll { inBox(it.x, it.y) }
        walls.retainAll { inBox(it.xy[0], it.xy[1]) }

        // ---- yazıları binalara bağla: içindeyse o bina; değilse en yakın tabana (sınırına) 12 m'den yakınsa
        val polys = kept.map { it.first }
        fun owner(x: Double, y: Double, maxD: Double): Int {
            var best = -1; var bd = maxD
            for ((i, p) in polys.withIndex()) {
                if (Geom.inPoly(p, x, y)) return i
                val d = Poly2.distToRing(p, x, y); if (d < bd) { bd = d; best = i }
            }
            return best
        }
        val sbkOf = DoubleArray(polys.size) { Double.NaN }; val topOf = DoubleArray(polys.size) { Double.NaN }; val relOf = DoubleArray(polys.size) { Double.NaN }
        val flOf = IntArray(polys.size); val flTxt = Array(polys.size) { "" }; val sbkD = DoubleArray(polys.size) { Double.MAX_VALUE }
        for (t in texts) {
            val i = owner(t.x, t.y, 12.0); if (i < 0) continue
            val d = if (Geom.inPoly(polys[i], t.x, t.y)) 0.0 else Poly2.distToRing(polys[i], t.x, t.y)
            if (!t.sbk.isNaN() && d < sbkD[i]) { sbkOf[i] = t.sbk; sbkD[i] = d }
            if (!t.top.isNaN() && (topOf[i].isNaN() || t.top > topOf[i])) { topOf[i] = t.top; relOf[i] = t.rel }
            if (t.floors > 0 && t.floors > flOf[i]) { flOf[i] = t.floors; flTxt[i] = t.floorText }
        }
        val textBase = DoubleArray(polys.size) { i -> if (!sbkOf[i].isNaN()) sbkOf[i] else if (!topOf[i].isNaN() && !relOf[i].isNaN()) topOf[i] - relOf[i] else Double.NaN }

        // ---- arazi: mevcut kotlar + proje kotları (yol, sert zemin, bina platformu). Proje kotunun çevresindeki
        // (R) mevcut kotlar atılır: tesviye edilmiş yüzey projeden, uzağı mevcut araziden gelir. Aykırılar atılır.
        for (t in numTexts) { gx.add(t[0]); gy.add(t[1]); gz.add(t[2]); gd.add(t[3] > 0.5) }
        for (t in texts) if (!t.top.isNaN()) { gx.add(t.x); gy.add(t.y); gz.add(t.top); gd.add(true) }
        for ((i, p) in polys.withIndex()) if (!textBase[i].isNaN()) for (k in 0 until p.size / 2) { gx.add(p[2 * k]); gy.add(p[2 * k + 1]); gz.add(textBase[i] - 0.15); gd.add(true) }
        val sbkVals = texts.filter { !it.sbk.isNaN() && inBox(it.x, it.y) }.map { it.sbk }
        var idx = gx.indices.filter { inBox(gx[it], gy[it]) }
        var ground: TinModel? = null; var gUsed = 0
        if (idx.size >= 3) {
            val zs = idx.map { gz[it] }.sorted()
            val ref = if (sbkVals.isNotEmpty()) sbkVals.sorted()[sbkVals.size / 2] else zs[zs.size / 2]
            val span = max(60.0, (zs[(zs.size * 0.9).toInt().coerceAtMost(zs.size - 1)] - zs[(zs.size * 0.1).toInt()]) * 2.5)
            val ok0 = idx.filter { abs(gz[it] - ref) <= span }
            if (idx.size - ok0.size > 0) notes.add(Tr("{0} aykırı arazi kotu atıldı", (idx.size - ok0.size)))
            val des = ok0.filter { gd[it] }
            var ok = ok0
            if (des.isNotEmpty() && des.size < ok0.size) {
                val r = opt.designRadius
                val grid = HashMap<Long, MutableList<Int>>()
                fun key(x: Double, y: Double) = (kotlin.math.floor(x / r).toLong() shl 32) xor (kotlin.math.floor(y / r).toLong() and 0xffffffffL)
                for (i in des) grid.getOrPut(key(gx[i], gy[i])) { ArrayList() }.add(i)
                fun nearDesign(x: Double, y: Double): Boolean {
                    val cx = kotlin.math.floor(x / r).toLong(); val cy = kotlin.math.floor(y / r).toLong()
                    for (ix in cx - 1..cx + 1) for (iy in cy - 1..cy + 1) grid[(ix shl 32) xor (iy and 0xffffffffL)]?.forEach { j -> if (hypot(gx[j] - x, gy[j] - y) < r) return true }
                    return false
                }
                ok = ok0.filter { gd[it] || !nearDesign(gx[it], gy[it]) }
                notes.add(Tr("{0} proje kotu · çevresindeki {1} mevcut kot yerine kullanıldı", des.size, (ok0.size - ok.size)))
            }
            idx = ok
            if (ok.size >= 3) {
                val diag = hypot(box[2] - box[0], box[3] - box[1])
                val b = SurfaceOps.build(Tr("Arazi"), DoubleArray(ok.size) { gx[ok[it]] }, DoubleArray(ok.size) { gy[ok[it]] }, DoubleArray(ok.size) { gz[ok[it]] },
                    IntArray(0), null, max(60.0, diag * 0.25))
                ground = b.surf?.toTin(); gUsed = b.used
            }
        }
        if (ground == null && opt.terrain != null && k == 1.0) { ground = opt.terrain; notes.add(Tr("arazi: çizimin üçgen modeli")) }
        val baseZ = when {
            ground != null -> ground.minZ
            sbkVals.isNotEmpty() -> sbkVals.minOrNull()!! - 0.6
            else -> 0.0
        }
        fun zAt(x: Double, y: Double) = ground?.zAt(x, y)?.takeIf { !it.isNaN() } ?: baseZ

        // bir yazı birden çok aynı tip bloğu tarif ediyorsa ("B+Z+5" 33 kez) zaten her birinin içinde/yanındadır
        val buildings = ArrayList<Building>()
        for ((i, p) in polys.withIndex()) {
            val c = Poly2.centroid(p)
            var base: Double; var baseFrom: String
            if (!sbkOf[i].isNaN()) { base = sbkOf[i]; baseFrom = Tr("SBK yazısı") }
            else if (!topOf[i].isNaN() && !relOf[i].isNaN()) { base = topOf[i] - relOf[i]; baseFrom = Tr("TSK yazısından") }
            else { base = zAt(c[0], c[1]); baseFrom = if (ground != null && !ground.zAt(c[0], c[1]).isNaN()) Tr("arazi") else Tr("varsayılan zemin") }
            var floors: Int; var height: Double; var hFrom: String
            when {
                flOf[i] > 0 -> { floors = flOf[i]; height = floors * opt.floorH; hFrom = Tr("kat: {0}", (flTxt[i])) }
                else -> { floors = opt.defaultFloors; height = floors * opt.floorH; hFrom = Tr("varsayılan kat") }
            }
            var best = ""; var bd = Double.MAX_VALUE
            for ((x, y, s) in names) { if (!Geom.inPoly(p, x, y) && Poly2.distToRing(p, x, y) > 4) continue; val d = hypot(x - c[0], y - c[1]); if (d < bd) { bd = d; best = s } }
            buildings.add(Building(p, base, height, floors, best.ifEmpty { Tr("Bina {0}", (i + 1)) }, baseFrom, hFrom, kept[i].second))
        }

        // ---- bitişik bloklar (sıra dükkân, ikiz blok): yazısı olmayan bina komşusunun kotunu / katını alır
        run {
            val n = buildings.size
            val par = IntArray(n) { it }
            fun find(i: Int): Int { var k = i; while (par[k] != k) { par[k] = par[par[k]]; k = par[k] }; return k }
            val bb = buildings.map { b -> val p = b.poly; var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
                for (k in 0 until p.size / 2) { x0 = min(x0, p[2 * k]); y0 = min(y0, p[2 * k + 1]); x1 = max(x1, p[2 * k]); y1 = max(y1, p[2 * k + 1]) }; doubleArrayOf(x0, y0, x1, y1) }
            for (i in 0 until n) for (j in i + 1 until n) {
                val a = bb[i]; val b = bb[j]
                if (a[0] > b[2] + 0.3 || b[0] > a[2] + 0.3 || a[1] > b[3] + 0.3 || b[1] > a[3] + 0.3) continue
                if (touches(buildings[i].poly, buildings[j].poly, 0.3)) par[find(i)] = find(j)
            }
            val groups = (0 until n).groupBy { find(it) }.values.filter { it.size > 1 }
            var filled = 0
            for (g in groups) {
                fun near(i: Int, ok: (Building) -> Boolean): Int? = g.filter { it != i && ok(buildings[it]) }
                    .minByOrNull { hypot(buildings[it].cx - buildings[i].cx, buildings[it].cy - buildings[i].cy) }
                val hasB = { o: Building -> o.baseFrom.endsWith(Tr("yazısı")) || o.baseFrom.startsWith("TSK") }
                val hasH = { o: Building -> o.heightFrom.startsWith("TSK") || o.heightFrom.startsWith(Tr("kat:")) }
                val needB = g.filter { buildings[it].baseFrom == Tr("arazi") || buildings[it].baseFrom.startsWith(Tr("varsayılan")) }
                val needH = g.filter { buildings[it].heightFrom.startsWith(Tr("varsayılan")) }
                for (i in needB) near(i, hasB)?.let { k -> buildings[i].base = buildings[k].base; buildings[i].baseFrom = Tr("komşu blok"); filled++ }
                for (i in needH) near(i, hasH)?.let { k -> buildings[i].height = buildings[k].height; buildings[i].floors = buildings[k].floors; buildings[i].heightFrom = Tr("komşu blok"); filled++ }
                for (i in g) {
                    val b = buildings[i]
                    if (b.name.startsWith(Tr("Bina "))) near(i) { !it.name.startsWith(Tr("Bina ")) }?.let { b.name = buildings[it].name }
                }
            }
            if (filled > 0) notes.add(Tr("{0} bitişik blok grubu · {1} değer komşudan alındı", groups.size, filled))
        }

        // ---- bağlam çizgileri (sahne kutusundaki görünen çizim)
        val lines = DoubleArrayBuf()
        if (opt.useLines) {
            var count = 0
            m.query(box[0] * k, box[1] * k, box[2] * k, box[3] * k) { i ->
                val e = m.ents[i] ?: return@query
                if (!m.visible(e) || e.type == CadEnt.T_TEXT || count > 250_000) return@query
                m.segmentsIn(e, box[0] * k, box[1] * k, box[2] * k, box[3] * k) { a, b, c, d -> if (count++ < 250_000) { lines.add(a / k); lines.add(b / k); lines.add(c / k); lines.add(d / k) } }
            }
        }
        notes.add(0, Tr("{0} bina · {1} alan · {2} ağaç · {3} duvar/bordür · arazi {4}", buildings.size, areas.size, trees.size, walls.size, (if (ground != null) Tr("{0} kot", gUsed) else Tr("yok (düz zemin)"))))
        return Scene(buildings, areas, trees, walls, ground, gUsed, baseZ, box, lines.toArray(), notes)
    }

    /**
     * Uç uca eklenen parçalardan kapalı halkalar (düzlemsel yüzler): uçlar [tol] içinde birleştirilir, sarkan uçlar
     * budanır, her yarım kenardan en sağa dönülerek yüzler izlenir; saat yönünün tersine dönen (içteki) yüzler halkadır.
     * T birleşimleri (bir duvarın başka bir köşeye bağlanması) desteklenir; kesişen ama düğümü olmayan çizgiler bölünmez.
     */
    fun ringsFromSegments(seg: DoubleArray, tol: Double): List<DoubleArray> {
        val n = seg.size / 4
        if (n < 3 || n > 60_000) return emptyList()
        val nodeOf = HashMap<Long, Int>(); val nx = ArrayList<Double>(); val ny = ArrayList<Double>()
        fun node(x: Double, y: Double): Int {
            val kx = Math.round(x / tol); val ky = Math.round(y / tol)
            for (dx in -1L..1L) for (dy in -1L..1L) nodeOf[((kx + dx) shl 32) xor ((ky + dy) and 0xffffffffL)]?.let { if (hypot(nx[it] - x, ny[it] - y) <= tol) return it }
            val id = nx.size; nx.add(x); ny.add(y); nodeOf[(kx shl 32) xor (ky and 0xffffffffL)] = id; return id
        }
        val nb = HashMap<Int, MutableSet<Int>>()
        for (i in 0 until n) {
            val a = node(seg[4 * i], seg[4 * i + 1]); val b = node(seg[4 * i + 2], seg[4 * i + 3])
            if (a == b) continue
            nb.getOrPut(a) { HashSet() }.add(b); nb.getOrPut(b) { HashSet() }.add(a)
        }
        // sarkan uçları buda
        val stack = ArrayDeque(nb.keys.filter { nb[it]!!.size < 2 })
        while (stack.isNotEmpty()) {
            val v = stack.removeLast(); val s = nb[v] ?: continue
            for (w in s) { nb[w]?.let { it.remove(v); if (it.size == 1) stack.addLast(w) } }
            nb.remove(v)
        }
        if (nb.isEmpty()) return emptyList()
        // komşular açıya göre (saat yönünün tersine)
        val ord = HashMap<Int, IntArray>()
        for ((v, s) in nb) ord[v] = s.sortedBy { w -> atan2(ny[w] - ny[v], nx[w] - nx[v]) }.toIntArray()
        val seen = HashSet<Long>()
        fun hk(u: Int, v: Int) = (u.toLong() shl 32) or (v.toLong() and 0xffffffffL)
        val out = ArrayList<DoubleArray>()
        for ((u0, list) in ord) for (v0 in list) {
            if (!seen.add(hk(u0, v0))) continue
            val pts = arrayListOf(u0)
            var u = u0; var v = v0; var guard = 0; var ok = false
            while (guard++ < 5000) {
                val l = ord[v] ?: break
                val i = l.indexOf(u); if (i < 0) break
                val w = l[(i - 1 + l.size) % l.size]          // gelinen yönün hemen saat yönündeki komşu: yüz solda kalır
                pts.add(v)
                u = v; v = w
                if (u == u0 && v == v0) { ok = true; break }
                if (!seen.add(hk(u, v))) break
            }
            if (!ok) continue
            pts.removeAt(pts.size - 1)
            if (pts.size < 3) continue
            val ring = DoubleArray(pts.size * 2) { k -> if (k % 2 == 0) nx[pts[k / 2]] else ny[pts[k / 2]] }
            if (Poly2.area(ring) > 1e-6) out.add(ring)
        }
        return out
    }

    private fun touches(a: DoubleArray, b: DoubleArray, tol: Double): Boolean {
        for (k in 0 until a.size / 2) if (Poly2.distToRing(b, a[2 * k], a[2 * k + 1]) < tol) return true
        for (k in 0 until b.size / 2) if (Poly2.distToRing(a, b[2 * k], b[2 * k + 1]) < tol) return true
        return false
    }

    private fun insideCount(outer: DoubleArray, inner: DoubleArray): Double {
        var k = 0; val n = inner.size / 2
        for (i in 0 until n) if (Geom.inPoly(outer, inner[2 * i], inner[2 * i + 1]) || Poly2.distToRing(outer, inner[2 * i], inner[2 * i + 1]) < 0.05) k++
        return k.toDouble() / max(n, 1)
    }

    // ------------------------------------------------------------------ ağ (mesh)
    /** GL için düz renkli, ışıklı üçgen listesi: konum (sahne kökenine göre), normal, renk (RGB). */
    class Mesh {
        val pos = FloatBuf(); val nrm = FloatBuf(); val col = FloatBuf()
        val linePos = FloatBuf(); val lineCol = FloatBuf()
        val count get() = pos.size / 3
        fun tri(ax: Double, ay: Double, az: Double, bx: Double, by: Double, bz: Double, cx: Double, cy: Double, cz: Double, c: Int, shade: Float = 1f) {
            var nx = (by - ay) * (cz - az) - (bz - az) * (cy - ay); var ny = (bz - az) * (cx - ax) - (bx - ax) * (cz - az); var nz = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            val l = sqrt(nx * nx + ny * ny + nz * nz); if (l < 1e-12) return
            nx /= l; ny /= l; nz /= l
            val r = (c shr 16 and 0xFF) / 255f * shade; val g = (c shr 8 and 0xFF) / 255f * shade; val b = (c and 0xFF) / 255f * shade
            for ((x, y, z) in listOf(Triple(ax, ay, az), Triple(bx, by, bz), Triple(cx, cy, cz))) {
                pos.add(x.toFloat()); pos.add(y.toFloat()); pos.add(z.toFloat())
                nrm.add(nx.toFloat()); nrm.add(ny.toFloat()); nrm.add(nz.toFloat())
                col.add(r); col.add(g); col.add(b)
            }
        }
        fun line(ax: Double, ay: Double, az: Double, bx: Double, by: Double, bz: Double, c: Int, a: Float = 1f) {
            linePos.add(ax.toFloat()); linePos.add(ay.toFloat()); linePos.add(az.toFloat()); linePos.add(bx.toFloat()); linePos.add(by.toFloat()); linePos.add(bz.toFloat())
            val r = (c shr 16 and 0xFF) / 255f; val g = (c shr 8 and 0xFF) / 255f; val b = (c and 0xFF) / 255f
            repeat(2) { lineCol.add(r); lineCol.add(g); lineCol.add(b); lineCol.add(a) }
        }
    }

    class FloatBuf { var d = FloatArray(4096); var size = 0
        fun add(v: Float) { if (size == d.size) d = d.copyOf(size * 2); d[size++] = v }
        fun toArray() = d.copyOf(size) }

    /** Bina renkleri (kat sayısına göre hafif ton farkı; seçilen bina vurgulu). */
    private fun buildingColor(b: Building, sel: Boolean): Int = if (sel) 0xFFF2B33D.toInt() else when {
        b.floors >= 8 -> 0xFFDCD3C2.toInt(); b.floors >= 4 -> 0xFFE7DFCF.toInt(); else -> 0xFFEFE8DA.toInt() }

    /**
     * Sahneyi ağa çevirir. Koordinatlar ([ox], [oy], [oz]) kökenine göre; kot [ex] kadar abartılır.
     * [selected]: vurgulanacak bina sırası (−1 yok).
     */
    fun mesh(s: Scene, ox: Double, oy: Double, oz: Double, ex: Double = 1.0, selected: Int = -1, show: Set<Role>? = null): Mesh {
        val me = Mesh()
        fun X(x: Double) = x - ox
        fun Y(y: Double) = y - oy
        fun Z(z: Double) = (z - oz) * ex
        fun on(r: Role) = show == null || r in show
        // zemin
        val g = s.ground
        if (on(Role.GROUND)) {
            if (g != null) {
                for (t in 0 until g.triangleCount) {
                    val a = g.tri[3 * t]; val b = g.tri[3 * t + 1]; val c = g.tri[3 * t + 2]
                    me.tri(g.vx[a] + g.originX - ox, g.vy[a] + g.originY - oy, Z(g.vz[a]), g.vx[b] + g.originX - ox, g.vy[b] + g.originY - oy, Z(g.vz[b]),
                        g.vx[c] + g.originX - ox, g.vy[c] + g.originY - oy, Z(g.vz[c]), 0xFFCBBF9F.toInt())
                }
            }
            val zb = Z((g?.minZ ?: s.baseZ) - 2.0)
            run {
                val z = Z(s.baseZ - 0.05)
                val b = s.box
                me.tri(X(b[0]), Y(b[1]), z, X(b[2]), Y(b[1]), z, X(b[2]), Y(b[3]), z, 0xFFC4BA9F.toInt())
                me.tri(X(b[0]), Y(b[1]), z, X(b[2]), Y(b[3]), z, X(b[0]), Y(b[3]), z, 0xFFC4BA9F.toInt())
            }
            if (g != null) {
                // maket görünümü: arazinin dış kenarından aşağı inen yan yüzler
                val cnt = HashMap<Long, Int>()
                for (t in 0 until g.triangleCount) for (k in 0 until 3) {
                    val a = g.tri[3 * t + k]; val b = g.tri[3 * t + (k + 1) % 3]
                    val key = min(a, b).toLong() shl 32 or max(a, b).toLong()
                    cnt[key] = (cnt[key] ?: 0) + 1
                }
                for (t in 0 until g.triangleCount) for (k in 0 until 3) {
                    val a = g.tri[3 * t + k]; val b = g.tri[3 * t + (k + 1) % 3]
                    if (cnt[min(a, b).toLong() shl 32 or max(a, b).toLong()] != 1) continue
                    val ax = g.vx[a] + g.originX - ox; val ay = g.vy[a] + g.originY - oy; val bx = g.vx[b] + g.originX - ox; val by = g.vy[b] + g.originY - oy
                    me.tri(ax, ay, zb, bx, by, zb, bx, by, Z(g.vz[b]), 0xFF8E7F66.toInt())
                    me.tri(ax, ay, zb, bx, by, Z(g.vz[b]), ax, ay, Z(g.vz[a]), 0xFF8E7F66.toInt())
                }
            }
        }
        // alanlar: üçgenlenir, köşe kotu araziden (+ rol yüksekliği); büyük üçgenler araziye uysun diye bölünür
        val order = listOf(Role.ROAD, Role.PARKING, Role.GREEN, Role.WATER, Role.PLAY, Role.WALK)
        for (r in order) {
            if (!on(r)) continue
            for (a in s.areas) {
                if (a.role != r) continue
                val ix = Triangulate.earClip(a.poly); if (ix.isEmpty()) continue
                val lf = lift(r)
                for (q in 0 until ix.size / 3) {
                    val p = a.poly
                    subdivide(p[2 * ix[3 * q]], p[2 * ix[3 * q] + 1], p[2 * ix[3 * q + 1]], p[2 * ix[3 * q + 1] + 1], p[2 * ix[3 * q + 2]], p[2 * ix[3 * q + 2] + 1],
                        if (g != null) 4.0 else 1e9, 0) { x1, y1, x2, y2, x3, y3 ->
                        me.tri(X(x1), Y(y1), Z(s.zAt(x1, y1) + lf), X(x2), Y(y2), Z(s.zAt(x2, y2) + lf), X(x3), Y(y3), Z(s.zAt(x3, y3) + lf), r.color)
                    }
                }
                // kaldırım kenarı (bordür yüzü)
                if (r == Role.WALK || r == Role.GREEN) {
                    val n = a.poly.size / 2
                    for (i in 0 until n) {
                        val j = (i + 1) % n
                        val x1 = a.poly[2 * i]; val y1 = a.poly[2 * i + 1]; val x2 = a.poly[2 * j]; val y2 = a.poly[2 * j + 1]
                        val z1 = s.zAt(x1, y1); val z2 = s.zAt(x2, y2)
                        quad(me, X(x1), Y(y1), Z(z1), Z(z1 + lf), X(x2), Y(y2), Z(z2), Z(z2 + lf), 0xFFD6D1C6.toInt())
                    }
                }
            }
        }
        // duvarlar ve bordürler
        for (w in s.walls) {
            if (!on(w.role)) continue
            val n = w.xy.size / 2
            for (i in 0 until n - 1) {
                val x1 = w.xy[2 * i]; val y1 = w.xy[2 * i + 1]; val x2 = w.xy[2 * i + 2]; val y2 = w.xy[2 * i + 3]
                if (hypot(x2 - x1, y2 - y1) < 1e-3) continue
                val z1 = s.zAt(x1, y1); val z2 = s.zAt(x2, y2)
                quad(me, X(x1), Y(y1), Z(z1 - 0.2), Z(z1 + w.height), X(x2), Y(y2), Z(z2 - 0.2), Z(z2 + w.height), w.role.color)
                quad(me, X(x2), Y(y2), Z(z2 - 0.2), Z(z2 + w.height), X(x1), Y(y1), Z(z1 - 0.2), Z(z1 + w.height), w.role.color)
                me.line(X(x1), Y(y1), Z(z1 + w.height), X(x2), Y(y2), Z(z2 + w.height), 0xFF5A5650.toInt(), 0.8f)
            }
        }
        // binalar
        if (on(Role.BUILDING)) for ((bi, b) in s.buildings.withIndex()) {
            val col = buildingColor(b, bi == selected)
            val p = b.poly; val n = p.size / 2
            // taban: bina altındaki en düşük arazi kotuna kadar iner (eğimli arazide boşluk kalmasın)
            var gMin = b.base
            for (i in 0 until n) gMin = min(gMin, s.zAt(p[2 * i], p[2 * i + 1]))
            val z0 = Z(gMin - 0.1); val z1 = Z(b.top)
            for (i in 0 until n) {
                val j = (i + 1) % n
                quad(me, X(p[2 * i]), Y(p[2 * i + 1]), z0, z1, X(p[2 * j]), Y(p[2 * j + 1]), z0, z1, col)
                me.line(X(p[2 * i]), Y(p[2 * i + 1]), Z(b.base), X(p[2 * i]), Y(p[2 * i + 1]), z1, 0xFF4B4740.toInt(), 0.55f)
            }
            // kat çizgileri
            val fh = b.height / max(b.floors, 1)
            for (k in 0..b.floors) {
                val z = Z(b.base + k * fh)
                for (i in 0 until n) { val j = (i + 1) % n; me.line(X(p[2 * i]), Y(p[2 * i + 1]), z, X(p[2 * j]), Y(p[2 * j + 1]), z, 0xFF4B4740.toInt(), if (k == 0 || k == b.floors) 0.9f else 0.35f) }
            }
            // çatı
            val ix = Triangulate.earClip(p)
            val roof = if (bi == selected) 0xFFF5C35A.toInt() else 0xFFB8574A.toInt()
            for (q in 0 until ix.size / 3) {
                val a = ix[3 * q]; val c = ix[3 * q + 1]; val d = ix[3 * q + 2]
                me.tri(X(p[2 * a]), Y(p[2 * a + 1]), z1, X(p[2 * c]), Y(p[2 * c + 1]), z1, X(p[2 * d]), Y(p[2 * d + 1]), z1, roof)
            }
        }
        // ağaçlar: gövde (dikdörtgen prizma) + taç (sekizyüzlü, iki katman)
        if (on(Role.TREE)) for (t in s.trees) {
            val z = s.zAt(t.x, t.y)
            val r = t.crown / 2; val hT = max(1.2, r * 0.6); val hC = max(2.2, r * 1.5)
            val tw = max(0.15, r * 0.08)
            for (k in 0 until 4) {
                val a1 = Math.PI / 2 * k + Math.PI / 4; val a2 = a1 + Math.PI / 2
                quad(me, X(t.x + tw * cos(a1)), Y(t.y + tw * sin(a1)), Z(z), Z(z + hT), X(t.x + tw * cos(a2)), Y(t.y + tw * sin(a2)), Z(z), Z(z + hT), 0xFF6B4F35.toInt())
            }
            val zc = z + hT + hC * 0.45; val top = z + hT + hC; val bot = z + hT
            val k = 8
            for (i in 0 until k) {
                val a1 = 2 * Math.PI * i / k; val a2 = 2 * Math.PI * (i + 1) / k
                val x1 = t.x + r * cos(a1); val y1 = t.y + r * sin(a1); val x2 = t.x + r * cos(a2); val y2 = t.y + r * sin(a2)
                me.tri(X(x1), Y(y1), Z(zc), X(x2), Y(y2), Z(zc), X(t.x), Y(t.y), Z(top), Role.TREE.color)
                me.tri(X(x2), Y(y2), Z(zc), X(x1), Y(y1), Z(zc), X(t.x), Y(t.y), Z(bot), Role.TREE.color, 0.75f)
            }
        }
        // bağlam çizgileri: araziye oturtulmuş
        val l = s.lines
        val lc = 0xFF2E2B27.toInt()
        var i = 0
        while (i + 3 < l.size) {
            me.line(X(l[i]), Y(l[i + 1]), Z(s.zAt(l[i], l[i + 1]) + 0.18), X(l[i + 2]), Y(l[i + 3]), Z(s.zAt(l[i + 2], l[i + 3]) + 0.18), lc, 0.45f)
            i += 4
        }
        return me
    }

    /** Dikey dörtgen (iki üçgen): alt-üst kotlarıyla iki köşe. */
    private fun quad(me: Mesh, x1: Double, y1: Double, z1a: Double, z1b: Double, x2: Double, y2: Double, z2a: Double, z2b: Double, c: Int) {
        // güneyden gelen ışıkta cepheler ayırt edilsin diye yöne göre hafif gölge
        val ang = atan2(y2 - y1, x2 - x1)
        val shade = (0.86 + 0.14 * cos(ang - 0.6)).toFloat()
        me.tri(x1, y1, z1a, x2, y2, z2a, x2, y2, z2b, c, shade)
        me.tri(x1, y1, z1a, x2, y2, z2b, x1, y1, z1b, c, shade)
    }

    /** Üçgeni en uzun kenarı [maxLen]'den kısa olana dek böler (alanlar eğimli araziye otursun). */
    private fun subdivide(x1: Double, y1: Double, x2: Double, y2: Double, x3: Double, y3: Double, maxLen: Double, depth: Int,
                          f: (Double, Double, Double, Double, Double, Double) -> Unit) {
        val a = hypot(x2 - x1, y2 - y1); val b = hypot(x3 - x2, y3 - y2); val c = hypot(x1 - x3, y1 - y3)
        if (max(a, max(b, c)) <= maxLen || depth >= 6) { f(x1, y1, x2, y2, x3, y3); return }
        when {
            a >= b && a >= c -> { val mx = (x1 + x2) / 2; val my = (y1 + y2) / 2; subdivide(x1, y1, mx, my, x3, y3, maxLen, depth + 1, f); subdivide(mx, my, x2, y2, x3, y3, maxLen, depth + 1, f) }
            b >= c -> { val mx = (x2 + x3) / 2; val my = (y2 + y3) / 2; subdivide(x1, y1, x2, y2, mx, my, maxLen, depth + 1, f); subdivide(x1, y1, mx, my, x3, y3, maxLen, depth + 1, f) }
            else -> { val mx = (x3 + x1) / 2; val my = (y3 + y1) / 2; subdivide(x1, y1, x2, y2, mx, my, maxLen, depth + 1, f); subdivide(mx, my, x2, y2, x3, y3, maxLen, depth + 1, f) }
        }
    }

    /** Planda dokunulan bina (yukarıdan bakış seçimi için). */
    fun buildingAt(s: Scene, x: Double, y: Double): Int = s.buildings.indexOfFirst { Geom.inPoly(it.poly, x, y) }

    /**
     * Işının çarptığı en yakın bina (ağ uzayında ışın: [r] = ox, oy, oz, dx, dy, dz; ağ kökeni [ox], [oy], [oz],
     * abartı [ex]). Çatı düzlemi ve cepheler denenir; yoksa −1.
     */
    fun pick(s: Scene, r: DoubleArray, ox: Double, oy: Double, oz: Double, ex: Double): Int {
        var best = -1; var bt = Double.MAX_VALUE
        for ((i, b) in s.buildings.withIndex()) {
            val z1 = (b.top - oz) * ex; val z0 = (b.base - 3 - oz) * ex
            // çatı
            if (abs(r[5]) > 1e-12) {
                val t = (z1 - r[2]) / r[5]
                if (t > 0 && t < bt) { val x = r[0] + t * r[3] + ox; val y = r[1] + t * r[4] + oy; if (Geom.inPoly(b.poly, x, y)) { bt = t; best = i } }
            }
            // cepheler: ışının plan izdüşümü ile kenar kesişimi
            val p = b.poly; val n = p.size / 2
            for (k in 0 until n) {
                val j = (k + 1) % n
                val ax = p[2 * k] - ox; val ay = p[2 * k + 1] - oy; val bx = p[2 * j] - ox; val by = p[2 * j + 1] - oy
                val ex1 = bx - ax; val ey1 = by - ay
                val den = r[3] * ey1 - r[4] * ex1
                if (abs(den) < 1e-12) continue
                val t = ((ax - r[0]) * ey1 - (ay - r[1]) * ex1) / den
                val u = ((ax - r[0]) * r[4] - (ay - r[1]) * r[3]) / den
                if (t <= 0 || t >= bt || u < 0 || u > 1) continue
                val z = r[2] + t * r[5]
                if (z in z0..z1) { bt = t; best = i }
            }
        }
        return best
    }

    // ------------------------------------------------------------------ elle düzeltmeler (kat, kot, ad)
    /** Bina anahtarı: taban ortası (0,1 m) + alan (m²): çizim yeniden okununca aynı binayı bulur. */
    fun key(b: Building): String = String.format(Locale.US, "%.1f,%.1f,%.0f", b.cx, b.cy, b.area)

    class Fix(val floors: Int?, val base: Double?, val name: String?, val height: Double?)

    fun readFixes(text: String): MutableMap<String, Fix> {
        val out = LinkedHashMap<String, Fix>()
        for (l in text.lines()) {
            val f = l.split('\t'); if (f.size < 5) continue
            out[f[0]] = Fix(f[1].toIntOrNull(), f[2].toDoubleOrNull(), f[3].ifEmpty { null }, f[4].toDoubleOrNull())
        }
        return out
    }
    fun writeFixes(m: Map<String, Fix>): String = m.entries.joinToString("\n") { (k, f) ->
        listOf(k, f.floors?.toString() ?: "", f.base?.let { String.format(Locale.US, "%.3f", it) } ?: "", f.name?.replace('\t', ' ')?.replace('\n', ' ') ?: "",
            f.height?.let { String.format(Locale.US, "%.2f", it) } ?: "").joinToString("\t") }

    /** Düzeltmeleri sahneye uygular (kat verilirse yükseklik kat × [floorH], yükseklik verilirse o). */
    fun applyFixes(s: Scene, fixes: Map<String, Fix>, floorH: Double): Int {
        var n = 0
        for (b in s.buildings) {
            val f = fixes[key(b)] ?: continue
            f.base?.let { b.base = it; b.baseFrom = Tr("elle") }
            f.height?.let { b.height = it; b.floors = max(1, Math.round(it / floorH).toInt()); b.heightFrom = Tr("elle") }
            f.floors?.let { if (f.height == null) { b.floors = it; b.height = it * floorH; b.heightFrom = Tr("elle") } }
            f.name?.let { b.name = it }
            n++
        }
        return n
    }
}

/** Basit çokgen yardımcıları (x,y… dizileri). */
object Poly2 {
    fun area(p: DoubleArray): Double { var s = 0.0; val n = p.size / 2; for (i in 0 until n) { val j = (i + 1) % n; s += p[2 * i] * p[2 * j + 1] - p[2 * j] * p[2 * i + 1] }; return s / 2 }
    fun centroid(p: DoubleArray): DoubleArray {
        val a = area(p); val n = p.size / 2
        if (abs(a) < 1e-9) { var x = 0.0; var y = 0.0; for (i in 0 until n) { x += p[2 * i]; y += p[2 * i + 1] }; return doubleArrayOf(x / max(n, 1), y / max(n, 1)) }
        // büyük koordinatlarda hassasiyet: ilk köşeye göre
        val x0 = p[0]; val y0 = p[1]; var cx = 0.0; var cy = 0.0
        for (i in 0 until n) { val j = (i + 1) % n
            val xi = p[2 * i] - x0; val yi = p[2 * i + 1] - y0; val xj = p[2 * j] - x0; val yj = p[2 * j + 1] - y0
            val k = xi * yj - xj * yi; cx += (xi + xj) * k; cy += (yi + yj) * k }
        return doubleArrayOf(x0 + cx / (6 * a), y0 + cy / (6 * a))
    }
    fun ccw(p: DoubleArray): DoubleArray {
        // kapanış köşesi (ilk = son) atılır
        var q = p
        val n = q.size / 2
        if (n > 3 && hypot(q[0] - q[2 * n - 2], q[1] - q[2 * n - 1]) < 1e-6) q = q.copyOf(q.size - 2)
        if (area(q) >= 0) return q
        val m = q.size / 2
        return DoubleArray(q.size) { i -> val k = m - 1 - i / 2; q[2 * k + (i % 2)] }
    }
    fun distToRing(p: DoubleArray, x: Double, y: Double): Double {
        var best = Double.MAX_VALUE; val n = p.size / 2
        for (i in 0 until n) {
            val j = (i + 1) % n
            val ax = p[2 * i]; val ay = p[2 * i + 1]; val bx = p[2 * j]; val by = p[2 * j + 1]
            val dx = bx - ax; val dy = by - ay; val l2 = dx * dx + dy * dy
            val t = if (l2 < 1e-12) 0.0 else (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0)
            best = min(best, hypot(ax + t * dx - x, ay + t * dy - y))
        }
        return best
    }
}
