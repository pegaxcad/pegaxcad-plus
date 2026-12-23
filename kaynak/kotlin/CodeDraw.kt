package com.pega.sahacad

import java.io.File
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Kod kütüphanesi ve kodla otomatik çizim (Android'den bağımsız; test edilebilir).
 *
 * Nokta kodu biçimi:  KOD[hat no] [komut …]
 *   BD      bordür, hat 0          BD1 / BD2   aynı anda ölçülen ayrı bordür hatları
 *   BD1 B   bu noktadan YENİ hat başlat (aynı kodlu önceki hat biter)
 *   BD1 S   hattı bu noktada BİTİR      BD1 K   hattı bu noktada KAPAT (ilk noktaya bağla)
 * Aynı kod + hat numarasına sahip noktalar ölçüm sırasıyla birleştirilir. Alan türündeki kodlar her zaman kapanır.
 * Nokta türündeki kodlar PegaXCAD'in kendi sembolleriyle (PX_…) gösterilir.
 */
object CodeLib {
    enum class Kind(val label: String) { POINT(Tr("Nokta (sembol)")), LINE(Tr("Çizgi")), AREA(Tr("Alan (kapalı)")) }

    /** PegaXCAD'in kendi sembolleri (blok adı PX_<id>). */
    enum class Sym(val label: String) {
        GENEL(Tr("Genel nokta")), AGAC(Tr("Ağaç")), ROGAR(Tr("Rögar / menhol")), DIREK(Tr("Elektrik direği")), TELEFON(Tr("Telefon direği")),
        LAMBA(Tr("Aydınlatma")), VANA(Tr("Vana")), YANGIN(Tr("Yangın musluğu")), MAZGAL(Tr("Mazgal / ızgara")), KUYU(Tr("Kuyu / baca")),
        POLIGON(Tr("Poligon / şahit")), KOT(Tr("Kot noktası")), TABELA(Tr("Tabela / levha"))
    }

    class Code(var code: String, var desc: String, var kind: Kind, var layer: String, var aci: Int, var sym: Sym = Sym.GENEL)

    /** Varsayılan kütüphane: Türkiye'de halihazır ölçümünde yaygın nesneler (kısa, Türkçe karaktersiz kodlar). */
    fun defaults(): MutableList<Code> = mutableListOf(
        Code("BN", Tr("Bina"), Kind.AREA, "BINA", 1),
        Code("DV", Tr("Duvar"), Kind.LINE, "DUVAR", 8),
        Code("IS", Tr("İstinat duvarı"), Kind.LINE, "ISTINAT", 8),
        Code("BD", Tr("Bordür"), Kind.LINE, "BORDUR", 4),
        Code("KL", Tr("Kaldırım"), Kind.LINE, "KALDIRIM", 9),
        Code("YK", Tr("Yol kenarı / asfalt"), Kind.LINE, "YOL_KENARI", 7),
        Code("YE", Tr("Yol ekseni"), Kind.LINE, "YOL_EKSENI", 6),
        Code("CT", Tr("Çit"), Kind.LINE, "CIT", 3),
        Code("TL", Tr("Tel örgü"), Kind.LINE, "TEL_ORGU", 3),
        Code("SVU", Tr("Şev üstü"), Kind.LINE, "SEV_UST", 30),
        Code("SVA", Tr("Şev altı"), Kind.LINE, "SEV_ALT", 34),
        Code("HD", Tr("Hendek"), Kind.LINE, "HENDEK", 5),
        Code("DR", Tr("Dere"), Kind.LINE, "DERE", 5),
        Code("KN", Tr("Kanal"), Kind.LINE, "KANAL", 150),
        Code("EH", Tr("Enerji hattı"), Kind.LINE, "ENERJI_HATTI", 1),
        Code("PS", Tr("Parsel sınırı"), Kind.LINE, "PARSEL", 2),
        Code("YA", Tr("Yeşil alan"), Kind.AREA, "YESIL_ALAN", 3),
        Code("HV", Tr("Havuz"), Kind.AREA, "HAVUZ", 4),
        Code("AG", Tr("Ağaç"), Kind.POINT, "AGAC", 3, Sym.AGAC),
        Code("RG", Tr("Rögar"), Kind.POINT, "ROGAR", 5, Sym.ROGAR),
        Code("ED", Tr("Elektrik direği"), Kind.POINT, "DIREK", 1, Sym.DIREK),
        Code("TD", Tr("Telefon direği"), Kind.POINT, "TELEFON", 6, Sym.TELEFON),
        Code("AY", Tr("Aydınlatma direği"), Kind.POINT, "AYDINLATMA", 2, Sym.LAMBA),
        Code("VN", Tr("Vana"), Kind.POINT, "VANA", 4, Sym.VANA),
        Code("YM", Tr("Yangın musluğu"), Kind.POINT, "YANGIN", 1, Sym.YANGIN),
        Code("MZ", Tr("Mazgal"), Kind.POINT, "MAZGAL", 8, Sym.MAZGAL),
        Code("KY", Tr("Kuyu"), Kind.POINT, "KUYU", 5, Sym.KUYU),
        Code("PL", Tr("Poligon / şahit"), Kind.POINT, "POLIGON", 2, Sym.POLIGON),
        Code("TB", Tr("Tabela"), Kind.POINT, "TABELA", 7, Sym.TABELA),
        Code("KT", Tr("Kot noktası"), Kind.POINT, "KOT", 7, Sym.KOT)
    )

    // ---------------------------------------------------------------- saklama (sekmeyle ayrılmış satırlar)

    fun write(f: File, list: List<Code>) {
        f.parentFile?.mkdirs()
        f.writeText(list.joinToString("\n") { c -> listOf(c.code, c.desc, c.kind.name, c.layer, c.aci.toString(), c.sym.name).joinToString("\t") { it.replace('\t', ' ').replace('\n', ' ') } }, Charsets.UTF_8)
    }

    fun read(f: File): MutableList<Code> {
        if (!f.exists()) return defaults()
        val out = ArrayList<Code>()
        for (l in f.readLines(Charsets.UTF_8)) {
            val p = l.split('\t'); if (p.size < 5 || p[0].isBlank()) continue
            out.add(Code(p[0].trim().uppercase(Locale.ROOT), p[1], runCatching { Kind.valueOf(p[2]) }.getOrDefault(Kind.LINE), p[3].ifBlank { p[0] },
                p[4].toIntOrNull()?.coerceIn(1, 255) ?: 7, p.getOrNull(5)?.let { s -> runCatching { Sym.valueOf(s) }.getOrNull() } ?: Sym.GENEL))
        }
        return if (out.isEmpty()) defaults() else out
    }

    /** CSV (Excel, noktalı virgül): Kod;Açıklama;Tür;Katman;Renk;Sembol */
    fun toCsv(list: List<Code>): String = Tr("Kod;Açıklama;Tür;Katman;Renk;Sembol\n") +
        list.joinToString("\n") { listOf(it.code, it.desc, it.kind.name, it.layer, it.aci.toString(), it.sym.name).joinToString(";") { s -> s.replace(';', ',') } }

    fun fromCsv(text: String): List<Code> = text.lines().drop(1).mapNotNull { l ->
        val p = l.split(';', '\t'); if (p.size < 3 || p[0].isBlank()) return@mapNotNull null
        val kind = Kind.values().firstOrNull { it.name.equals(p[2].trim(), true) || it.label.startsWith(p[2].trim(), true) } ?: Kind.LINE
        Code(p[0].trim().uppercase(Locale.ROOT), p.getOrElse(1) { "" }.trim(), kind, p.getOrElse(3) { p[0] }.trim().ifEmpty { p[0].trim() },
            p.getOrNull(4)?.trim()?.toIntOrNull()?.coerceIn(1, 255) ?: 7, p.getOrNull(5)?.trim()?.let { s -> Sym.values().firstOrNull { it.name.equals(s, true) } } ?: Sym.GENEL)
    }
}

object CodeDraw {
    /** Çizime girecek nokta (grid koordinatı, kot NaN olabilir), ölçüm sırasıyla. */
    class Pt(val name: String, val code: String, val e: Double, val n: Double, val h: Double)

    class Result(val model: CadModel, val lines: Int, val areas: Int, val symbols: Int, val unknown: Map<String, Int>, val used: Int)

    /** Kodu çözümler: (kütüphane kodu, hat no, komutlar) ya da null. En uzun eşleşen kod kullanılır (SVU, SV'den önce). */
    /** Türkçe harfler kodda ASCII karşılığıyla eşlenir (AĞ = AG, ŞVU = SVU). */
    fun norm(s: String): String {
        val u = s.trim().replace('i', 'İ').uppercase(Locale.ROOT)
        val sb = StringBuilder(u.length)
        for (ch in u) sb.append(when (ch) { 'Ç' -> 'C'; 'Ğ' -> 'G'; 'İ' -> 'I'; 'Ö' -> 'O'; 'Ş' -> 'S'; 'Ü' -> 'U'; else -> ch })
        return sb.toString()
    }

    fun parse(raw: String, lib: List<CodeLib.Code>): Triple<CodeLib.Code, Int, Set<Char>>? {
        val toks = norm(raw).split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (toks.isEmpty()) return null
        val t = toks[0]
        val c = lib.filter { val k = norm(it.code); k.isNotEmpty() && t.startsWith(k) && t.substring(k.length).all { ch -> ch.isDigit() } }.maxByOrNull { it.code.length } ?: return null
        val no = t.substring(norm(c.code).length).toIntOrNull() ?: 0
        val cmd = toks.drop(1).mapNotNull { s -> when (s) { "B", "BAS", "BASLA" -> 'B'; "S", "SON", "BITIR" -> 'S'; "K", "KAPAT" -> 'K'; else -> null } }.toSet()
        return Triple(c, no, cmd)
    }

    /**
     * Noktalardan çizim üretir: çizgi / alan kodları çoklu çizgi (kotlu köşelerle), nokta kodları sembol.
     * [symSize] sembol boyu (m); [labels] nokta adı ve kotu yazı olarak da eklenir.
     */
    fun build(pts: List<Pt>, lib: List<CodeLib.Code>, symSize: Double = 1.0, labels: Boolean = false): Result {
        val m = CadModel().also { it.layerIndex("0") }
        val unknown = HashMap<String, Int>()
        // açık hatlar: (kod, no) → noktalar
        val open = LinkedHashMap<Pair<String, Int>, ArrayList<Pt>>()
        val runs = ArrayList<Triple<CodeLib.Code, List<Pt>, Boolean>>()
        var nLines = 0; var nAreas = 0; var nSym = 0; var used = 0
        fun layerOf(c: CodeLib.Code): Int { val i = m.layerIndex(c.layer.ifBlank { c.code }, AciPalette.argb(c.aci)); return i }
        fun flush(key: Pair<String, Int>, c: CodeLib.Code, closed: Boolean) { open.remove(key)?.let { runs.add(Triple(c, it, closed)) } }
        val byCode = lib.associateBy { it.code }
        for (p in pts) {
            if (p.code.isBlank()) continue
            val r = parse(p.code, lib)
            if (r == null) { val k = norm(p.code).split(Regex("\\s+"))[0]; unknown[k] = (unknown[k] ?: 0) + 1; continue }
            used++
            val (c, no, cmd) = r
            if (labels) {
                val li = m.layerIndex("NOKTA_ETIKET", AciPalette.argb(7))
                m.add(CadEnt(CadEnt.T_POINT, li, 0, doubleArrayOf(p.e, p.n, if (p.h.isNaN()) 0.0 else p.h), name = p.name, code = p.code))
                m.add(CadEnt(CadEnt.T_TEXT, li, 0, doubleArrayOf(p.e + symSize * 0.4, p.n + symSize * 0.2, 0.0), text = p.name, h = symSize * 0.5))
                if (!p.h.isNaN()) m.add(CadEnt(CadEnt.T_TEXT, li, 0, doubleArrayOf(p.e + symSize * 0.4, p.n - symSize * 0.6, 0.0), text = String.format(Locale.US, "%.2f", p.h), h = symSize * 0.4))
            }
            if (c.kind == CodeLib.Kind.POINT) {
                val key = "PX_" + c.sym.name
                if (!m.blocks.containsKey(key)) m.blocks[key] = symbol(c.sym)
                m.add(CadEnt(CadEnt.T_INSERT, layerOf(c), 0, doubleArrayOf(p.e, p.n, if (p.h.isNaN()) 0.0 else p.h), name = key, sx = symSize, sy = symSize))
                nSym++
                continue
            }
            val key = c.code to no
            if ('B' in cmd) flush(key, c, false)
            open.getOrPut(key) { ArrayList() }.add(p)
            if ('K' in cmd) flush(key, c, true) else if ('S' in cmd) flush(key, c, false)
        }
        for ((key, list) in open.entries.toList()) { val c = byCode[key.first] ?: continue; runs.add(Triple(c, list, false)) }
        for ((c, list, closed0) in runs) {
            val area = c.kind == CodeLib.Kind.AREA
            val closed = area || closed0
            if (list.size < (if (closed) 3 else 2)) continue
            val p = DoubleArray(list.size * 3)
            list.forEachIndexed { k, q -> p[3 * k] = q.e; p[3 * k + 1] = q.n; p[3 * k + 2] = if (q.h.isNaN()) 0.0 else q.h }
            m.add(CadEnt(CadEnt.T_PLINE, layerOf(c), 0, p, closed = closed))
            if (area) nAreas++ else nLines++
        }
        return Result(m, nLines, nAreas, nSym, unknown, used)
    }

    /** Sembol çizimi (birim boy 1 ≈ 1 m; yerleştirmede ölçeklenir); "0" katmanında, yerleşimin rengini alır. */
    fun symbol(s: CodeLib.Sym): List<CadEnt> {
        val out = ArrayList<CadEnt>()
        fun circle(r: Double, x: Double = 0.0, y: Double = 0.0) { out.add(CadEnt(CadEnt.T_CIRCLE, 0, 0, doubleArrayOf(x, y, 0.0), r = r)) }
        fun line(x1: Double, y1: Double, x2: Double, y2: Double) { out.add(CadEnt(CadEnt.T_LINE, 0, 0, doubleArrayOf(x1, y1, 0.0, x2, y2, 0.0))) }
        fun poly(closed: Boolean, vararg xy: Double) { val p = DoubleArray(xy.size / 2 * 3); for (k in 0 until xy.size / 2) { p[3 * k] = xy[2 * k]; p[3 * k + 1] = xy[2 * k + 1] }; out.add(CadEnt(CadEnt.T_PLINE, 0, 0, p, closed = closed)) }
        when (s) {
            CodeLib.Sym.GENEL -> { circle(0.15); line(-0.3, 0.0, 0.3, 0.0); line(0.0, -0.3, 0.0, 0.3) }
            CodeLib.Sym.AGAC -> { circle(0.5); for (k in 0 until 8) { val a = k * PI / 4; line(0.5 * cos(a), 0.5 * sin(a), 0.65 * cos(a), 0.65 * sin(a)) }; circle(0.06) }
            CodeLib.Sym.ROGAR -> { circle(0.5); circle(0.32); line(-0.32, 0.0, 0.32, 0.0) }
            CodeLib.Sym.DIREK -> { circle(0.22); line(-0.4, -0.4, 0.4, 0.4); line(-0.4, 0.4, 0.4, -0.4) }
            CodeLib.Sym.TELEFON -> { circle(0.22); line(-0.3, 0.35, 0.3, 0.35); line(0.0, 0.35, 0.0, -0.35) }
            CodeLib.Sym.LAMBA -> { circle(0.2); for (k in 0 until 8) { val a = k * PI / 4; line(0.28 * cos(a), 0.28 * sin(a), 0.5 * cos(a), 0.5 * sin(a)) } }
            CodeLib.Sym.VANA -> { poly(true, -0.45, -0.3, -0.45, 0.3, 0.45, -0.3, 0.45, 0.3) }
            CodeLib.Sym.YANGIN -> { circle(0.45); line(0.0, -0.3, 0.0, 0.05); line(0.0, 0.05, -0.22, 0.3); line(0.0, 0.05, 0.22, 0.3) }
            CodeLib.Sym.MAZGAL -> { poly(true, -0.4, -0.3, 0.4, -0.3, 0.4, 0.3, -0.4, 0.3); for (k in -1..1) line(k * 0.2, -0.3, k * 0.2, 0.3) }
            CodeLib.Sym.KUYU -> { poly(true, -0.4, -0.4, 0.4, -0.4, 0.4, 0.4, -0.4, 0.4); circle(0.28) }
            CodeLib.Sym.POLIGON -> { poly(true, 0.0, 0.52, -0.45, -0.26, 0.45, -0.26); circle(0.07) }
            CodeLib.Sym.KOT -> { line(-0.3, 0.0, 0.3, 0.0); line(0.0, -0.3, 0.0, 0.3); circle(0.08) }
            CodeLib.Sym.TABELA -> { line(0.0, -0.4, 0.0, 0.1); poly(true, -0.35, 0.1, 0.35, 0.1, 0.35, 0.45, -0.35, 0.45) }
        }
        return out
    }
}
