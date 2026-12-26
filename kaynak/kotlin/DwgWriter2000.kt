package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/** DWG bit akışı (MSB önce): BS / BL / BD / DD / RC / RS / RL / RD / TV / tanıtıcı başvurusu. */
internal class DwgBits {
    var buf = ByteArray(256); private set
    var pos = 0L; private set

    private fun grow(nbits: Int) { val need = ((pos + nbits + 7) ushr 3).toInt() + 2; if (need > buf.size) buf = buf.copyOf(max(need, buf.size * 2)) }

    fun bit(v: Boolean) {
        grow(1)
        if (v) { val i = (pos ushr 3).toInt(); buf[i] = (buf[i].toInt() or (0x80 ushr (pos and 7).toInt())).toByte() }
        pos++
    }
    fun bits(v: Int, n: Int) { for (k in n - 1 downTo 0) bit((v ushr k) and 1 == 1) }
    fun bb(v: Int) = bits(v and 3, 2)
    fun rc(v0: Int) {
        val v = v0 and 0xFF; grow(8)
        val i = (pos ushr 3).toInt(); val o = (pos and 7).toInt()
        if (o == 0) buf[i] = v.toByte()
        else { buf[i] = (buf[i].toInt() or (v ushr o)).toByte(); buf[i + 1] = (buf[i + 1].toInt() or ((v shl (8 - o)) and 0xFF)).toByte() }
        pos += 8
    }
    fun rs(v: Int) { rc(v); rc(v ushr 8) }
    fun rl(v: Int) { rs(v); rs(v ushr 16) }
    fun rd(v: Double) { val l = java.lang.Double.doubleToRawLongBits(if (v.isFinite()) v else 0.0); for (k in 0 until 8) rc((l ushr (8 * k)).toInt()) }
    fun bs(v: Int) {
        val s = v.toShort().toInt() and 0xFFFF
        when { s == 0 -> bb(2); s in 1..255 -> { bb(1); rc(s) }; s == 256 -> bb(3); else -> { bb(0); rs(s) } }
    }
    fun bl(v: Int) = when { v == 0 -> bb(2); v in 1..255 -> { bb(1); rc(v) }; else -> { bb(0); rl(v) } }
    fun bd(v0: Double) { val v = if (v0.isFinite()) v0 else 0.0; when { v == 0.0 && 1.0 / v > 0 -> bb(2); v == 1.0 -> bb(1); else -> { bb(0); rd(v) } } }
    /** DD: varsayılanla aynıysa 00, değilse 11 + tam RD. */
    fun dd(v0: Double, def: Double) { val v = if (v0.isFinite()) v0 else 0.0
        if (java.lang.Double.doubleToRawLongBits(v) == java.lang.Double.doubleToRawLongBits(def)) bb(0) else { bb(3); rd(v) } }
    fun bd3(x: Double, y: Double, z: Double) { bd(x); bd(y); bd(z) }
    fun rd2(x: Double, y: Double) { rd(x); rd(y) }
    /** Yükseklik yönü (R2000): 0,0,1 ise tek bit. */
    fun be() = bit(true)
    /** Kalınlık (R2000): 0 ise tek bit. */
    fun bt(t: Double) { if (t == 0.0) bit(true) else { bit(false); bd(t) } }
    fun tvBytes(b: ByteArray) { val n = min(b.size, 32000); bs(n); for (k in 0 until n) rc(b[k].toInt()) }
    /** Tanıtıcı başvurusu: kod<<4 | bayt sayısı, sonra büyük sonlu baytlar. */
    fun h(code: Int, v: Long) {
        if (v == 0L) { rc(code shl 4); return }
        var n = 0; var t = v; while (t != 0L) { n++; t = t ushr 8 }
        rc((code shl 4) or n); for (k in n - 1 downTo 0) rc((v ushr (8 * k)).toInt())
    }
    fun append(o: DwgBits) { val full = (o.pos ushr 3).toInt(); for (k in 0 until full) rc(o.buf[k].toInt()); val rest = (o.pos and 7).toInt()
        if (rest > 0) { val b = o.buf[full].toInt() and 0xFF; for (k in 0 until rest) bit((b ushr (7 - k)) and 1 == 1) } }
    /** Daha önce yazılmış bir RL alanını değiştirir. */
    fun patchRl(at: Long, v: Int) {
        for (k in 0 until 32) {
            val byte = k / 8; val bitInByte = 7 - (k % 8)
            val value = ((v ushr (8 * byte)) ushr bitInByte) and 1
            val p = at + k; val i = (p ushr 3).toInt(); val mask = 0x80 ushr (p and 7).toInt()
            buf[i] = (if (value == 1) buf[i].toInt() or mask else buf[i].toInt() and mask.inv()).toByte()
        }
    }
    fun bytes(): ByteArray = buf.copyOf(((pos + 7) ushr 3).toInt())
}

internal object DwgCrc {
    private val T = IntArray(256) { var c = it; repeat(8) { c = if (c and 1 != 0) (c ushr 1) xor 0xA001 else c ushr 1 }; c }
    fun crc(seed: Int, b: ByteArray, off: Int = 0, len: Int = b.size - off): Int {
        var c = seed
        for (i in off until off + len) c = (c ushr 8) xor T[(c xor b[i].toInt()) and 0xFF]
        return c and 0xFFFF
    }
}

/**
 * Modeli DWG R2000 (AC1015) dosyası olarak yazar: AutoCAD 2000 ve sonrası, BricsCAD, ZWCAD, DWG okuyan bütün
 * programlar açar. Katmanlar (renk, çizgi tipi, kalınlık, kilit), yazı stilleri (yazı tipi dosyası), çizgi tipleri,
 * bloklar ve öznitelikler, yazılar (hizalama, MTEXT), taramalar (desen ve dolgu), çoklu çizgi genişlikleri korunur.
 * Açılışta çizimin tamamı görünür (VPORT ve EXTMIN/EXTMAX).
 */
class DwgWriter2000(private val m: CadModel) {
    private val cs = CadModel.CP1254 ?: Charsets.ISO_8859_1

    // sabit tanıtıcılar
    private companion object {
        const val H_BLOCK_CTL = 1L; const val H_LAYER_CTL = 2L; const val H_STYLE_CTL = 3L; const val H_LTYPE_CTL = 5L
        const val H_VIEW_CTL = 6L; const val H_UCS_CTL = 7L; const val H_VPORT_CTL = 8L; const val H_APPID_CTL = 9L
        const val H_DIMSTYLE_CTL = 0xAL; const val H_VX_CTL = 0xBL; const val H_ROOT = 0xCL; const val H_GROUP = 0xDL
        const val H_PSNAME = 0xEL; const val H_NORMAL = 0xFL; const val H_LAYER0 = 0x10L; const val H_STANDARD = 0x11L
        const val H_APPID_ACAD = 0x12L; const val H_LT_BYBLOCK = 0x14L; const val H_LT_BYLAYER = 0x15L; const val H_LT_CONT = 0x16L
        const val H_MLDICT = 0x17L; const val H_MLSTYLE = 0x18L; const val H_PSDICT = 0x19L; const val H_LAYOUTDICT = 0x1AL
        const val H_MS = 0x1FL; const val H_MS_BLOCK = 0x20L; const val H_MS_END = 0x21L; const val H_MS_LAYOUT = 0x22L
        const val H_PS = 0x23L; const val H_PS_BLOCK = 0x24L; const val H_PS_END = 0x25L; const val H_PS_LAYOUT = 0x26L
        const val H_DIMSTD = 0x27L; const val H_VPORT = 0x28L
        const val CLS_WDFLT = 500; const val CLS_PLACEHOLDER = 501; const val CLS_LAYOUT = 502; const val CLS_SPATIAL_FILTER = 503

        val START_HEADER = hex("CF7B1F23FDDE38A95F7C68B84E6D335F"); val END_HEADER = hex("3084E0DC0221C756A0839747B192CCA0")
        val START_CLASSES = hex("8DA1C4B8C4A9F8C5C0DCF45FE7CFB68A"); val END_CLASSES = hex("725E3B473B56073A3F230BA018304975")
        val START_PREVIEW = hex("1F256D07D43628289D57CA3F9D44102B"); val END_PREVIEW = hex("E0DA92F82BC9D7D762A835C062BBEFD4")
        val END_FILEHEADER = hex("95A04E2899821AE55E41E05F9D3A4D00")
        fun hex(s: String) = ByteArray(s.length / 2) { s.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
        // nesne türleri (R2000 sabit)
        const val TEXT = 1; const val ATTRIB = 2; const val BLOCK = 4; const val ENDBLK = 5; const val SEQEND = 6; const val INSERT = 7
        const val VERTEX_3D = 11; const val POLYLINE_3D = 16; const val ARC = 17; const val CIRCLE = 18; const val LINE = 19
        const val POINT = 27; const val FACE3D = 28; const val SOLID = 31; const val DICTIONARY = 42; const val MTEXT = 44
        const val LWPOLYLINE = 77; const val HATCH = 78
    }

    private var next = 0x30L
    private fun nh() = next++
    /** handle → kodlanmış nesne (MS + veri + CRC) */
    private val objs = java.util.TreeMap<Long, ByteArray>()

    // tablolar: anahtar (symKey) → tanıtıcı
    private val layerH = LinkedHashMap<String, Long>()
    private val ltypeH = LinkedHashMap<String, Long>()
    private val styleH = LinkedHashMap<String, Long>()
    private class Blk(val name: String, val src: String, val hdr: Long, val begin: Long, val end: Long)
    private val blks = LinkedHashMap<String, Blk>()        // çıktı adı (büyük harf) → blok
    private val inserts = HashMap<String, MutableList<Long>>() // çıktı adı → INSERT tanıtıcıları

    // ------------------------------------------------------------------ nesne kodlama
    private inner class Obj(type: Int, val handle: Long) {
        val main = DwgBits(); val hs = DwgBits()
        private val rlAt: Long
        init { main.bs(type); rlAt = main.pos; main.rl(0); main.h(0, handle); main.bs(0) /* EED yok */ }
        fun done() {
            main.patchRl(rlAt, main.pos.toInt())
            main.append(hs)
            val data = main.bytes()
            val out = java.io.ByteArrayOutputStream(data.size + 6)
            val n = data.size
            if (n < 0x8000) { out.write(n and 0xFF); out.write((n ushr 8) and 0xFF) }
            else { out.write(n and 0xFF); out.write(((n ushr 8) and 0x7F) or 0x80); out.write((n ushr 15) and 0xFF); out.write((n ushr 23) and 0xFF) }
            out.write(data)
            val b = out.toByteArray()
            val c = DwgCrc.crc(0xC0C1, b)
            out.write(c and 0xFF); out.write((c ushr 8) and 0xFF)
            objs[handle] = out.toByteArray()
        }
    }

    private fun tv(o: DwgBits, s: String?) = o.tvBytes(m.esc(s ?: "").toByteArray(cs))

    /** Varlık olmayan nesne: sahip, tepki listesi (0), sözlük (yok). */
    private fun nonEnt(type: Int, handle: Long, owner: Long, f: (DwgBits, DwgBits) -> Unit) {
        val o = Obj(type, handle); o.main.bl(0); o.hs.h(4, owner); o.hs.h(3, 0); f(o.main, o.hs); o.done()
    }

    /** Tablo kaydı ortak alanları: ad, 64 bayrağı, xref dizini, xref bağımlılığı (+ xref tanıtıcısı). */
    private fun tableHead(mn: DwgBits, hs: DwgBits, name: String) { tv(mn, name); mn.bit(true); mn.bs(0); mn.bit(false); hs.h(5, 0) }

    private class Ctx(val mode: Int, val owner: Long, val prev: Long, val next: Long, val layer: Long, val color: Int,
                      val ltFlag: Int, val ltH: Long, val ltScale: Double, val lw: Int, val xdic: Long = 0) {
        fun withXdic(x: Long) = Ctx(mode, owner, prev, next, layer, color, ltFlag, ltH, ltScale, lw, x)
    }

    private fun ent(type: Int, handle: Long, c: Ctx, f: (DwgBits, DwgBits) -> Unit) {
        val o = Obj(type, handle); val mn = o.main; val hs = o.hs
        mn.bit(false)                       // grafik yok
        mn.bb(c.mode); if (c.mode == 0) hs.h(4, c.owner)
        mn.bl(0); hs.h(3, c.xdic)           // tepki yok; uzantı sözlüğü (XCLIP) varsa
        mn.bit(false); hs.h(4, c.prev); hs.h(4, c.next)
        mn.bs(c.color); mn.bd(c.ltScale)
        hs.h(5, c.layer)
        mn.bb(c.ltFlag); if (c.ltFlag == 3) hs.h(5, c.ltH)
        mn.bb(0)                            // çizim stili: katmandan
        mn.bs(0)                            // görünür
        mn.rc(c.lw)
        f(mn, hs)
        o.done()
    }

    private fun lwIndex(v: Int): Int = when {
        v == -1 -> 29; v == -2 -> 30; v < 0 -> 31
        else -> { var best = 0; var bd = Int.MAX_VALUE; Lineweight.VALUES.forEachIndexed { i, w -> val d = abs(w - v); if (d < bd) { bd = d; best = i } }; best }
    }
    private fun aci(c: Int) = when (c) { 0 -> 256; CadEnt.BYBLOCK -> 0; else -> AciMatch.nearest(c) }
    private fun layerOf(e: CadEnt) = layerH[CadModel.symKey(m.layerOut(e.layer))] ?: H_LAYER0

    private fun ctx(e: CadEnt, mode: Int, owner: Long, prev: Long, next: Long): Ctx {
        val mt = e.meta
        var flag = 0; var lh = 0L
        mt?.ltype?.let { n ->
            val o = m.ltOut(n)
            when { o.equals("ByLayer", true) -> flag = 0; o.equals("ByBlock", true) -> flag = 1; o.equals("Continuous", true) -> flag = 2
                else -> { val hh = ltypeH[CadModel.symKey(o)]; if (hh != null) { flag = 3; lh = hh } else flag = 2 } }
        }
        val lts = mt?.ltScale?.takeIf { it > 0 && it.isFinite() } ?: 1.0
        return Ctx(mode, owner, prev, next, layerOf(e), aci(e.color), flag, lh, lts, lwIndex(e.lw))
    }

    // ------------------------------------------------------------------ varlıkların planı
    private val K_POINT = 1; private val K_LINE = 2; private val K_CIRCLE = 3; private val K_ARC = 4; private val K_TEXT = 5
    private val K_MTEXT = 6; private val K_INSERT = 7; private val K_FACE = 8; private val K_SOLID = 9; private val K_LWPL = 10
    private val K_PL3D = 11; private val K_HATCH = 12; private val K_RAWLINE = 13

    private class Item(val e: CadEnt, val kind: Int, val h: Long, val seg: Int = 0)

    private fun valid(e: CadEnt): Boolean {
        if (e.p.any { it.isNaN() || it.isInfinite() }) return false
        if ((e.type == CadEnt.T_CIRCLE || e.type == CadEnt.T_ARC) && !(e.r > 0)) return false
        if (e.type == CadEnt.T_PLINE && e.n < 2) return false
        return true
    }

    private fun plan(list: List<CadEnt?>, att: Map<CadEnt, List<CadEnt>>): List<Item> {
        val out = ArrayList<Item>()
        for (e in list) {
            if (e == null || m.isAttrib(e, att) || !valid(e)) continue
            when (e.type) {
                CadEnt.T_POINT -> out.add(Item(e, K_POINT, nh()))
                CadEnt.T_LINE -> if (e.n >= 2) out.add(Item(e, K_LINE, nh()))
                CadEnt.T_CIRCLE -> out.add(Item(e, K_CIRCLE, nh()))
                CadEnt.T_ARC -> out.add(Item(e, K_ARC, nh()))
                CadEnt.T_TEXT -> out.add(Item(e, if (e.isMtext) K_MTEXT else K_TEXT, nh()))
                CadEnt.T_INSERT -> { val it = Item(e, K_INSERT, nh()); out.add(it)
                    inserts.getOrPut(m.blockOut(e.name ?: "").uppercase(Locale.ROOT)) { ArrayList() }.add(it.h) }
                CadEnt.T_FACE -> if (e.n >= 1) out.add(Item(e, K_FACE, nh()))
                CadEnt.T_PLINE -> {
                    if (e.meta?.kind == "SOLID" && e.n == 4 && e.closed && e.bulge == null) { out.add(Item(e, K_SOLID, nh())); continue }
                    val z0 = e.z(0); val flat = (0 until e.n).all { abs(e.z(it) - z0) < 1e-9 }
                    out.add(Item(e, if (flat) K_LWPL else K_PL3D, nh()))
                }
                CadEnt.T_RAW -> {
                    val hd = e.hatch
                    if (hd != null && hd.loops.isNotEmpty()) { out.add(Item(e, K_HATCH, nh())); continue }
                    val l = e.rawLines ?: continue
                    var k = 0
                    while (k + 3 < l.size) { if (!l[k].isNaN() && !l[k + 2].isNaN()) out.add(Item(e, K_RAWLINE, nh(), k)); k += 2 }
                }
            }
        }
        return out
    }

    private fun writeItems(items: List<Item>, mode: Int, owner: Long, att: Map<CadEnt, List<CadEnt>>) {
        for ((i, it) in items.withIndex()) {
            val prev = if (i > 0) items[i - 1].h else 0L
            val nx = if (i + 1 < items.size) items[i + 1].h else 0L
            writeItem(it, ctx(it.e, mode, owner, prev, nx), att)
        }
    }

    private fun styleHandle(e: CadEnt) = styleH[CadModel.symKey(m.styleOf(e))] ?: H_STANDARD

    private fun writeItem(it: Item, c: Ctx, att: Map<CadEnt, List<CadEnt>>) {
        val e = it.e
        when (it.kind) {
            K_POINT -> ent(POINT, it.h, c) { mn, _ -> mn.bd3(e.x(0), e.y(0), e.z(0)); mn.bt(0.0); mn.be(); mn.bd(0.0) }
            K_LINE -> ent(LINE, it.h, c) { mn, _ -> line(mn, e.x(0), e.y(0), e.z(0), e.x(1), e.y(1), e.z(1)) }
            K_RAWLINE -> { val l = e.rawLines!!; val k = it.seg
                ent(LINE, it.h, c) { mn, _ -> line(mn, l[k], l[k + 1], 0.0, l[k + 2], l[k + 3], 0.0) } }
            K_CIRCLE -> ent(CIRCLE, it.h, c) { mn, _ -> mn.bd3(e.x(0), e.y(0), e.z(0)); mn.bd(e.r); mn.bt(0.0); mn.be() }
            K_ARC -> ent(ARC, it.h, c) { mn, _ -> mn.bd3(e.x(0), e.y(0), e.z(0)); mn.bd(e.r); mn.bt(0.0); mn.be()
                mn.bd(Math.toRadians(e.a0)); mn.bd(Math.toRadians(e.a1)) }
            K_TEXT -> ent(TEXT, it.h, c) { mn, hs -> textData(mn, e); hs.h(5, styleHandle(e)) }
            K_MTEXT -> ent(MTEXT, it.h, c) { mn, hs -> mtextData(mn, hs, e) }
            K_FACE -> ent(FACE3D, it.h, c) { mn, _ ->
                fun q(k: Int) = min(k, e.n - 1)
                mn.bit(true)                              // görünmez kenar bayrağı yok
                val z1 = e.z(0); mn.bit(z1 == 0.0); mn.rd(e.x(0)); mn.rd(e.y(0)); if (z1 != 0.0) mn.rd(z1)
                for (k in 1..3) { val a = q(k); val b = q(k - 1); mn.dd(e.x(a), e.x(b)); mn.dd(e.y(a), e.y(b)); mn.dd(e.z(a), e.z(b)) }
            }
            K_SOLID -> ent(SOLID, it.h, c) { mn, _ -> mn.bt(0.0); mn.bd(e.z(0)); for (k in intArrayOf(0, 1, 3, 2)) mn.rd2(e.x(k), e.y(k)); mn.be() }
            K_LWPL -> ent(LWPOLYLINE, it.h, c) { mn, _ -> lwpl(mn, e) }
            K_PL3D -> pl3d(it, c)
            K_HATCH -> ent(HATCH, it.h, c) { mn, _ -> hatchData(mn, e, e.hatch!!) }
            K_INSERT -> insert(it, c, att[e].orEmpty())
        }
    }

    private fun line(mn: DwgBits, x0: Double, y0: Double, z0: Double, x1: Double, y1: Double, z1: Double) {
        val zz = z0 == 0.0 && z1 == 0.0
        mn.bit(zz); mn.rd(x0); mn.dd(x1, x0); mn.rd(y0); mn.dd(y1, y0)
        if (!zz) { mn.rd(z0); mn.dd(z1, z0) }
        mn.bt(0.0); mn.be()
    }

    /** TEXT / ATTRIB gövdesi (R2000 veri bayraklı). */
    private fun textData(mn: DwgBits, e: CadEnt) {
        val md = e.meta
        val ha = md?.ha ?: 0; val va = md?.va ?: 0
        val aligned = ha != 0 || va != 0
        val p1 = if (aligned) md?.p2 ?: e.p else e.p
        val x = p1[0]; val y = p1[1]; val z = p1.getOrElse(2) { 0.0 }
        val rot = Math.toRadians(e.rot); val obl = Math.toRadians(md?.obl ?: 0.0)
        val wf = md?.wf?.takeIf { it > 0 && it.isFinite() } ?: 1.0
        var df = 0x20
        if (z == 0.0) df = df or 1; if (!aligned) df = df or 2; if (obl == 0.0) df = df or 4; if (rot == 0.0) df = df or 8
        if (wf == 1.0) df = df or 0x10; if (ha == 0) df = df or 0x40; if (va == 0) df = df or 0x80
        mn.rc(df)
        if (df and 1 == 0) mn.rd(z)
        mn.rd2(x, y)
        if (df and 2 == 0) { mn.dd(e.x(0), x); mn.dd(e.y(0), y) }
        mn.be(); mn.bt(0.0)
        if (df and 4 == 0) mn.rd(obl)
        if (df and 8 == 0) mn.rd(rot)
        mn.rd(if (e.h > 0) e.h else 1.0)
        if (df and 0x10 == 0) mn.rd(wf)
        tv(mn, m.safe(e.text ?: ""))
        if (df and 0x40 == 0) mn.bs(ha)
        if (df and 0x80 == 0) mn.bs(va)
    }

    private fun mtextData(mn: DwgBits, hs: DwgBits, e: CadEnt) {
        val md = e.meta!!
        val raw = md.mtext
        val txt = if (raw != null && CadModel.cleanMtext(raw).trim() == (e.text ?: "").trim()) raw else (e.text ?: "").replace("\n", "\\P")
        val t = txt.replace("\r", "").replace("\n", "\\P")
        val a = Math.toRadians(e.rot)
        mn.bd3(e.x(0), e.y(0), e.z(0)); mn.bd3(0.0, 0.0, 1.0); mn.bd3(cos(a), sin(a), 0.0)
        mn.bd(max(md.mwidth, 0.0)); mn.bd(if (e.h > 0) e.h else 1.0)
        mn.bs(md.attach.coerceIn(1, 9)); mn.bs(1)
        mn.bd(0.0); mn.bd(0.0)
        tv(mn, t)
        hs.h(5, styleHandle(e))
        mn.bs(1); mn.bd(if (md.lineSp > 0 && md.lineSp.isFinite()) md.lineSp else 1.0); mn.bit(false)
    }

    private fun lwpl(mn: DwgBits, e: CadEnt) {
        val n = e.n; val z0 = e.z(0); val w = e.meta?.width ?: 0.0
        val bul = e.bulge?.let { b -> if ((0 until n).any { (b.getOrNull(it) ?: 0.0) != 0.0 }) b else null }
        var flag = 0
        if (e.closed) flag = flag or 0x200
        if (w > 0) flag = flag or 4
        if (z0 != 0.0) flag = flag or 8
        if (bul != null) flag = flag or 0x10
        mn.bs(flag)
        if (flag and 4 != 0) mn.bd(w)
        if (flag and 8 != 0) mn.bd(z0)
        mn.bl(n)
        if (bul != null) mn.bl(n)
        mn.rd2(e.x(0), e.y(0))
        for (i in 1 until n) { mn.dd(e.x(i), e.x(i - 1)); mn.dd(e.y(i), e.y(i - 1)) }
        if (bul != null) for (i in 0 until n) mn.bd(bul.getOrNull(i) ?: 0.0)
    }

    private fun pl3d(it: Item, c: Ctx) {
        val e = it.e
        val vh = LongArray(e.n) { nh() }; val seq = nh()
        ent(POLYLINE_3D, it.h, c) { mn, hs -> mn.rc(0); mn.rc(if (e.closed) 1 else 0); hs.h(4, vh.first()); hs.h(4, vh.last()); hs.h(3, seq) }
        for (i in 0 until e.n) {
            val cc = Ctx(0, it.h, if (i > 0) vh[i - 1] else 0L, if (i + 1 < e.n) vh[i + 1] else 0L, c.layer, c.color, c.ltFlag, c.ltH, c.ltScale, c.lw)
            ent(VERTEX_3D, vh[i], cc) { mn, _ -> mn.rc(32); mn.bd3(e.x(i), e.y(i), e.z(i)) }
        }
        ent(SEQEND, seq, Ctx(0, it.h, 0, 0, c.layer, c.color, c.ltFlag, c.ltH, c.ltScale, c.lw)) { _, _ -> }
    }

    private fun insert(it: Item, c: Ctx, atts: List<CadEnt>) {
        val e = it.e
        val key = m.blockOut(e.name ?: "").uppercase(Locale.ROOT)
        val bh = blks[key]?.hdr ?: 0L
        val ah = LongArray(atts.size) { nh() }; val seq = if (atts.isNotEmpty()) nh() else 0L
        val clip = e.clip?.let { m.xclipPoly(it) }
        val xd = if (clip != null) nh() else 0L
        ent(INSERT, it.h, if (clip != null) c.withXdic(xd) else c) { mn, hs ->
            mn.bd3(e.x(0), e.y(0), e.z(0))
            val sx = if (e.sx != 0.0 && e.sx.isFinite()) e.sx else 1.0; val sy = if (e.sy != 0.0 && e.sy.isFinite()) e.sy else 1.0; val sz = 1.0
            when {
                sx == 1.0 && sy == 1.0 -> mn.bb(3)
                sx == sy && sx == sz -> { mn.bb(2); mn.rd(sx) }
                sx == 1.0 -> { mn.bb(1); mn.dd(sy, 1.0); mn.dd(sz, 1.0) }
                else -> { mn.bb(0); mn.rd(sx); mn.dd(sy, sx); mn.dd(sz, sx) }
            }
            mn.bd(Math.toRadians(e.rot)); mn.bd3(0.0, 0.0, 1.0)
            mn.bit(atts.isNotEmpty())
            hs.h(5, bh)
            if (atts.isNotEmpty()) { hs.h(4, ah.first()); hs.h(4, ah.last()); hs.h(3, seq) }
        }
        for ((i, a) in atts.withIndex()) {
            val ac = ctx(a, 0, it.h, if (i > 0) ah[i - 1] else 0L, if (i + 1 < ah.size) ah[i + 1] else 0L)
            ent(ATTRIB, ah[i], ac) { mn, hs ->
                textData(mn, a)
                tv(mn, m.symName(a.meta?.attTag ?: "ETIKET").replace(' ', '_'))
                mn.bs(0); mn.rc(0)
                hs.h(5, styleHandle(a))
            }
        }
        if (clip != null) {
            // AutoCAD XCLIP: yerleşimin sözlüğü → ACAD_FILTER → SPATIAL → SPATIAL_FILTER (blok koordinatında sınır)
            val fd = nh(); val sf = nh()
            dictionary(DICTIONARY, xd, it.h, listOf("ACAD_FILTER" to fd), hard = true)
            dictionary(DICTIONARY, fd, xd, listOf("SPATIAL" to sf), hard = true)
            nonEnt(CLS_SPATIAL_FILTER, sf, fd) { mn, _ ->
                mn.bs(clip.size / 2); for (k in 0 until clip.size / 2) mn.rd2(clip[2 * k], clip[2 * k + 1])
                mn.bd3(0.0, 0.0, 1.0); mn.bd3(0.0, 0.0, 0.0)
                mn.bs(1); mn.bs(0); mn.bs(0)
                repeat(2) { for (v in CadModel.XCLIP_IDENTITY) mn.bd(v) }
            }
        }
        if (atts.isNotEmpty()) ent(SEQEND, seq, Ctx(0, it.h, 0, 0, c.layer, c.color, c.ltFlag, c.ltH, c.ltScale, c.lw)) { _, _ -> }
    }

    private fun hatchData(mn: DwgBits, e: CadEnt, hd: HatchDef) {
        val t = e.hatchTf ?: Affine.I
        val md = e.meta
        val solid = hd.solid
        mn.bd(e.z(0)); mn.bd3(0.0, 0.0, 1.0)
        tv(mn, m.symName(md?.hName ?: if (solid) "SOLID" else "USER"))
        mn.bit(solid); mn.bit(false)
        mn.bl(hd.loops.size)
        for ((li, lp) in hd.loops.withIndex()) {
            var n = lp.size / 2
            if (n >= 2 && lp[0] == lp[2 * n - 2] && lp[1] == lp[2 * n - 1]) n--
            mn.bl(2 or ((hd.loopFlags?.getOrNull(li) ?: 1) and 0x19))
            mn.bit(false); mn.bit(true); mn.bl(n)
            for (q in 0 until n) mn.rd2(t.x(lp[2 * q], lp[2 * q + 1]), t.y(lp[2 * q], lp[2 * q + 1]))
            mn.bl(0)
        }
        mn.bs(md?.hStyle ?: 0); mn.bs(md?.hType ?: 1)
        if (!solid) {
            val sc = sqrt(abs(t.det)); val rot = Math.toDegrees(atan2(t.b, t.a))
            mn.bd(Math.toRadians((md?.hAngle ?: 0.0) + rot)); mn.bd((md?.hScale ?: 1.0) * sc); mn.bit(false)
            mn.bs(hd.lines.size)
            for (l in hd.lines) {
                mn.bd(Math.toRadians(l[0] + rot))
                mn.bd(t.x(l[1], l[2])); mn.bd(t.y(l[1], l[2]))
                mn.bd(t.a * l[3] + t.c * l[4]); mn.bd(t.b * l[3] + t.d * l[4])
                mn.bs(l.size - 5); for (q in 5 until l.size) mn.bd(l[q] * sc)
            }
        }
        mn.bl(0)   // tohum noktası yok
    }

    // ------------------------------------------------------------------ tablolar ve sözlükler
    private fun control(type: Int, h: Long, entries: List<Long>, extra: (DwgBits, DwgBits) -> Unit = { _, _ -> }) =
        nonEnt(type, h, 0) { mn, hs -> mn.bl(entries.size); if (type == 68) mn.rc(0); for (x in entries) hs.h(2, x); extra(mn, hs) }

    private fun dictionary(type: Int, h: Long, owner: Long, items: List<Pair<String, Long>>, hard: Boolean = false, extra: (DwgBits, DwgBits) -> Unit = { _, _ -> }) =
        nonEnt(type, h, owner) { mn, hs -> mn.bl(items.size); mn.bs(1); mn.rc(if (hard) 1 else 0); for ((k, _) in items) tv(mn, k); for ((_, v) in items) hs.h(2, v); extra(mn, hs) }

    private fun ltypeRec(h: Long, name: String, desc: String, total: Double, dashes: DoubleArray) =
        nonEnt(57, h, H_LTYPE_CTL) { mn, hs ->
            tableHead(mn, hs, name)
            tv(mn, desc); mn.bd(total); mn.rc(65); mn.rc(dashes.size)
            for (d in dashes) { mn.bd(d); mn.bs(0); mn.rd(0.0); mn.rd(0.0); mn.bd(1.0); mn.bd(0.0); mn.bs(0); hs.h(5, 0) }
            for (k in 0 until 256) mn.rc(0)
        }

    private fun layout(h: Long, name: String, tab: Int, blockHdr: Long, flags: Int, lim: DoubleArray, ext: DoubleArray) =
        nonEnt(CLS_LAYOUT, h, H_LAYOUTDICT) { mn, hs ->
            tv(mn, "none_device"); tv(mn, "ISO_A3_(420.00_x_297.00_MM)")
            mn.bs(flags)
            mn.bd(7.5); mn.bd(20.0); mn.bd(7.5); mn.bd(20.0); mn.bd(420.0); mn.bd(297.0)
            tv(mn, "ISO_A3_(420.00_x_297.00_MM)")
            mn.bd(0.0); mn.bd(0.0)              // çizim başlangıcı
            mn.bs(1); mn.bs(0); mn.bs(if (tab == 0) 0 else 5)
            mn.bd(0.0); mn.bd(0.0); mn.bd(0.0); mn.bd(0.0)
            tv(mn, "")
            mn.bd(1.0); mn.bd(1.0)
            tv(mn, ""); mn.bs(0); mn.bd(1.0); mn.bd(0.0); mn.bd(0.0)
            tv(mn, name); mn.bs(tab); mn.bs(1)
            mn.bd3(0.0, 0.0, 0.0); mn.rd2(lim[0], lim[1]); mn.rd2(lim[2], lim[3])
            mn.bd3(0.0, 0.0, 0.0); mn.bd3(1.0, 0.0, 0.0); mn.bd3(0.0, 1.0, 0.0); mn.bd(0.0); mn.bs(0)
            mn.bd3(ext[0], ext[1], 0.0); mn.bd3(ext[2], ext[3], 0.0)
            hs.h(4, blockHdr); hs.h(4, 0); hs.h(5, 0); hs.h(5, 0)
        }

    private fun blockHeader(h: Long, name: String, begin: Long, end: Long, first: Long, last: Long, ins: List<Long>, layoutH: Long) =
        nonEnt(49, h, H_BLOCK_CTL) { mn, hs ->
            tableHead(mn, hs, name)
            mn.bit(false); mn.bit(false); mn.bit(false); mn.bit(false); mn.bit(false)
            mn.bd3(0.0, 0.0, 0.0); tv(mn, "")
            for (x in ins) mn.rc(1); mn.rc(0)
            tv(mn, ""); mn.bl(0)
            hs.h(3, begin); hs.h(4, first); hs.h(4, last); hs.h(3, end)
            for (x in ins) hs.h(4, x)
            hs.h(5, layoutH)
        }

    private fun blockEnts(name: String, hdr: Long, begin: Long, end: Long, mode: Int) {
        val c = Ctx(mode, hdr, 0, 0, H_LAYER0, 256, 0, 0, 1.0, 29)
        ent(BLOCK, begin, c) { mn, _ -> tv(mn, name) }
        ent(ENDBLK, end, c) { _, _ -> }
    }

    // ------------------------------------------------------------------ dosya
    fun write(): ByteArray {
        // --- katmanlar
        val used = BooleanArray(m.layers.size); for (e in m.ents) if (e != null && e.layer in used.indices) used[e.layer] = true
        m.blocks.values.forEach { l -> l.forEach { if (it.layer in used.indices) used[it.layer] = true } }
        class L(val name: String, val color: Int, val on: Boolean, val locked: Boolean, val lw: Int, val lt: String?)
        val layers = LinkedHashMap<String, L>()
        layerH["0"] = H_LAYER0; layers["0"] = L("0", 7, true, false, -3, null)
        for ((k, l) in m.layers.withIndex()) {
            if (l.removed && !used[k]) continue
            val n = m.layerOut(k); val key = CadModel.symKey(n)
            val rec = L(n, AciMatch.nearest(l.color), l.visible, l.locked, l.lw, l.ltype)
            if (key == "0") { layers["0"] = rec; continue }
            if (key in layerH) continue
            layerH[key] = nh(); layers[key] = rec
        }
        // --- çizgi tipleri
        ltypeH["BYBLOCK"] = H_LT_BYBLOCK; ltypeH["BYLAYER"] = H_LT_BYLAYER; ltypeH["CONTINUOUS"] = H_LT_CONT
        val userLt = LinkedHashMap<String, LineType>()
        for (lt in m.ltypes.values) { val n = m.symName(lt.name); val k = CadModel.symKey(n); if (k in ltypeH) continue; ltypeH[k] = nh(); userLt[k] = lt }
        // --- yazı stilleri (Standard her zaman)
        val styleOut = LinkedHashMap<String, TextStyle>()
        styleOut["STANDARD"] = m.styles["STANDARD"] ?: TextStyle("Standard", "txt")
        for ((k, st) in m.styles) styleOut.putIfAbsent(CadModel.symKey(m.symName(st.name)).ifEmpty { k }, st)
        fun need(e: CadEnt) { e.meta?.style?.let { st -> val key = CadModel.symKey(m.symName(st)); if (key !in styleOut) styleOut[key] = TextStyle(m.symName(st), "txt") } }
        m.ents.forEach { e -> if (e?.type == CadEnt.T_TEXT) need(e) }; m.blocks.values.forEach { l -> l.forEach { if (it.type == CadEnt.T_TEXT) need(it) } }
        for (k in styleOut.keys) styleH[k] = if (k == "STANDARD") H_STANDARD else nh()
        // --- bloklar (iç içe olanlar dahil)
        val usedBlocks = LinkedHashSet<String>()
        m.ents.forEach { e -> if (e?.type == CadEnt.T_INSERT) e.name?.uppercase(Locale.ROOT)?.let { usedBlocks.add(it) } }
        var grow = true
        while (grow) { grow = false; for (bn in usedBlocks.toList()) m.blocks[bn]?.forEach { c -> if (c.type == CadEnt.T_INSERT) c.name?.uppercase(Locale.ROOT)?.let { if (usedBlocks.add(it)) grow = true } } }
        for (bn in usedBlocks) { val on = m.blockOut(bn); val key = on.uppercase(Locale.ROOT); if (key !in blks) blks[key] = Blk(on, bn, nh(), nh(), nh()) }

        // --- varlık planı (tanıtıcılar önce: önceki / sonraki bağları ve blok kayıtlarındaki yerleşim listesi)
        val entAtt = m.attribsOf(m.ents)
        val msItems = plan(m.ents, entAtt)
        val blkItems = LinkedHashMap<String, Pair<List<Item>, Map<CadEnt, List<CadEnt>>>>()
        for ((key, b) in blks) { val list = m.blocks[b.src].orEmpty(); val att = m.attribsOf(list); blkItems[key] = plan(list, att) to att }

        // --- denetim nesneleri
        control(48, H_BLOCK_CTL, blks.values.map { it.hdr }) { _, hs -> hs.h(3, H_MS); hs.h(3, H_PS) }
        control(50, H_LAYER_CTL, layerH.values.toList())
        control(52, H_STYLE_CTL, styleH.values.toList())
        control(56, H_LTYPE_CTL, ltypeH.filterKeys { it != "BYBLOCK" && it != "BYLAYER" }.values.toList()) { _, hs -> hs.h(3, H_LT_BYBLOCK); hs.h(3, H_LT_BYLAYER) }
        control(60, H_VIEW_CTL, emptyList()); control(62, H_UCS_CTL, emptyList())
        control(64, H_VPORT_CTL, listOf(H_VPORT)); control(66, H_APPID_CTL, listOf(H_APPID_ACAD))
        control(68, H_DIMSTYLE_CTL, listOf(H_DIMSTD)); control(70, H_VX_CTL, emptyList())

        // --- sözlükler
        dictionary(DICTIONARY, H_ROOT, 0, listOf("ACAD_GROUP" to H_GROUP, "ACAD_LAYOUT" to H_LAYOUTDICT, "ACAD_MLINESTYLE" to H_MLDICT,
            "ACAD_PLOTSETTINGS" to H_PSDICT, "ACAD_PLOTSTYLENAME" to H_PSNAME))
        dictionary(DICTIONARY, H_GROUP, H_ROOT, emptyList())
        dictionary(CLS_WDFLT, H_PSNAME, H_ROOT, listOf("Normal" to H_NORMAL)) { _, hs -> hs.h(5, H_NORMAL) }
        nonEnt(CLS_PLACEHOLDER, H_NORMAL, H_PSNAME) { _, _ -> }
        dictionary(DICTIONARY, H_MLDICT, H_ROOT, listOf("Standard" to H_MLSTYLE))
        nonEnt(73, H_MLSTYLE, H_MLDICT) { mn, _ ->
            tv(mn, "Standard"); tv(mn, ""); mn.bs(0); mn.bs(256); mn.bd(Math.PI / 2); mn.bd(Math.PI / 2); mn.rc(2)
            mn.bd(0.5); mn.bs(256); mn.bs(32767); mn.bd(-0.5); mn.bs(256); mn.bs(32767)
        }
        dictionary(DICTIONARY, H_PSDICT, H_ROOT, emptyList())
        dictionary(DICTIONARY, H_LAYOUTDICT, H_ROOT, listOf("Layout1" to H_PS_LAYOUT, "Model" to H_MS_LAYOUT))

        // --- kapsam, görünüm
        val b = m.bounds(); val ok = b[0] <= b[2] && b.all { it.isFinite() }
        val ext = if (ok) b else doubleArrayOf(0.0, 0.0, 0.0, 0.0)
        val vcx = if (ok) (b[0] + b[2]) / 2 else 0.0; val vcy = if (ok) (b[1] + b[3]) / 2 else 0.0
        val vh = if (ok) max(max(b[3] - b[1], (b[2] - b[0]) / 1.34) * 1.08, 1.0) else 1000.0

        // --- tablo kayıtları
        for ((key, l) in layers) {
            val h = layerH[key] ?: continue
            nonEnt(51, h, H_LAYER_CTL) { mn, hs ->
                tableHead(mn, hs, l.name)
                var f = (lwIndex(if (l.lw >= 0) l.lw else -3) and 0x1F) shl 5
                if (!l.on) f = f or 2; if (l.locked) f = f or 8; if (!l.name.equals("Defpoints", true)) f = f or 16
                mn.bs(f); mn.bs(if (l.on) l.color else -l.color)
                hs.h(5, H_NORMAL)
                val lt = l.lt?.let { m.ltOut(it) }
                hs.h(5, lt?.let { ltypeH[CadModel.symKey(it)] } ?: H_LT_CONT)
            }
        }
        for ((k, st) in styleOut) {
            nonEnt(53, styleH[k]!!, H_STYLE_CTL) { mn, hs ->
                tableHead(mn, hs, if (k == "STANDARD") "Standard" else m.symName(st.name))
                mn.bit(st.flags and 1 != 0); mn.bit(st.flags and 4 != 0)
                mn.bd(st.height); mn.bd(if (st.width > 0) st.width else 1.0); mn.bd(Math.toRadians(st.oblique)); mn.rc(st.gen); mn.bd(2.5)
                tv(mn, st.font.ifEmpty { "txt" }); tv(mn, st.bigFont)
            }
        }
        ltypeRec(H_LT_BYBLOCK, "ByBlock", "", 0.0, DoubleArray(0))
        ltypeRec(H_LT_BYLAYER, "ByLayer", "", 0.0, DoubleArray(0))
        ltypeRec(H_LT_CONT, "Continuous", "Solid line", 0.0, DoubleArray(0))
        for ((k, lt) in userLt) ltypeRec(ltypeH[k]!!, m.symName(lt.name), lt.desc, lt.total, lt.dashes)
        nonEnt(67, H_APPID_ACAD, H_APPID_CTL) { mn, hs -> tableHead(mn, hs, "ACAD"); mn.rc(0) }
        nonEnt(69, H_DIMSTD, H_DIMSTYLE_CTL) { mn, hs ->
            tableHead(mn, hs, "Standard")
            tv(mn, ""); tv(mn, "")
            for (v in doubleArrayOf(1.0, 0.18, 0.0625, 0.38, 0.18, 0.0, 0.0, 0.0, 0.0)) mn.bd(v)
            mn.bit(false); mn.bit(false); mn.bit(true); mn.bit(true); mn.bit(false); mn.bit(false)
            mn.bs(0); mn.bs(0); mn.bs(0)
            for (v in doubleArrayOf(0.18, 0.09, 0.0, 25.4, 1.0, 0.0, 1.0, 0.09, 0.0)) mn.bd(v)
            mn.bit(false); mn.bs(2); mn.bit(false); mn.bit(false); mn.bit(false); mn.bit(false)
            mn.bs(0); mn.bs(0); mn.bs(0)
            for (v in intArrayOf(0, 4, 4, 2, 2, 0, 0, 2, 46, 0, 0)) mn.bs(v)
            mn.bit(false); mn.bit(false)
            for (v in intArrayOf(1, 0, 0, 0)) mn.bs(v)
            mn.bit(false); mn.bs(3)
            mn.bs(-2); mn.bs(-2)
            mn.bit(false)
            hs.h(5, H_STANDARD); hs.h(5, 0); hs.h(5, 0); hs.h(5, 0); hs.h(5, 0)
        }
        nonEnt(65, H_VPORT, H_VPORT_CTL) { mn, hs ->
            tableHead(mn, hs, "*Active")
            mn.bd(vh); mn.bd(vh * 1.34); mn.rd2(vcx, vcy)
            mn.bd3(0.0, 0.0, 0.0); mn.bd3(0.0, 0.0, 1.0); mn.bd(0.0); mn.bd(50.0); mn.bd(0.0); mn.bd(0.0)
            mn.bits(0, 4); mn.rc(0)
            mn.rd2(0.0, 0.0); mn.rd2(1.0, 1.0)
            mn.bit(false); mn.bs(1000); mn.bit(true); mn.bb(3)
            mn.bit(false); mn.rd2(10.0, 10.0); mn.bit(false); mn.bit(false); mn.bs(0); mn.bd(0.0); mn.rd2(0.0, 0.0); mn.rd2(10.0, 10.0)
            mn.bit(false); mn.bit(true)
            mn.bd3(0.0, 0.0, 0.0); mn.bd3(1.0, 0.0, 0.0); mn.bd3(0.0, 1.0, 0.0); mn.bd(0.0); mn.bs(0)
            hs.h(5, 0); hs.h(5, 0)
        }

        // --- blok kayıtları ve içerikleri
        fun firstLast(l: List<Item>) = (l.firstOrNull()?.h ?: 0L) to (l.lastOrNull()?.h ?: 0L)
        val (msF, msL) = firstLast(msItems)
        blockHeader(H_MS, "*Model_Space", H_MS_BLOCK, H_MS_END, msF, msL, emptyList(), H_MS_LAYOUT)
        blockHeader(H_PS, "*Paper_Space", H_PS_BLOCK, H_PS_END, 0, 0, emptyList(), H_PS_LAYOUT)
        blockEnts("*Model_Space", H_MS, H_MS_BLOCK, H_MS_END, 2)
        blockEnts("*Paper_Space", H_PS, H_PS_BLOCK, H_PS_END, 1)
        layout(H_MS_LAYOUT, "Model", 0, H_MS, 1712, doubleArrayOf(0.0, 0.0, 420.0, 297.0), ext)
        layout(H_PS_LAYOUT, "Layout1", 1, H_PS, 688, doubleArrayOf(0.0, 0.0, 420.0, 297.0), doubleArrayOf(0.0, 0.0, 0.0, 0.0))
        for ((key, bk) in blks) {
            val (items, att) = blkItems[key]!!
            val (f, l) = firstLast(items)
            blockHeader(bk.hdr, bk.name, bk.begin, bk.end, f, l, inserts[key].orEmpty(), 0)
            blockEnts(bk.name, bk.hdr, bk.begin, bk.end, 0)
            writeItems(items, 0, bk.hdr, att)
        }
        writeItems(msItems, 2, H_MS, entAtt)

        return assemble(ext, vcx, vcy, vh)
    }

    private fun julian(ms: Long): Pair<Int, Int> { val day = Math.floorDiv(ms, 86_400_000L); return (day + 2440588L).toInt() to Math.floorMod(ms, 86_400_000L).toInt() }

    private fun header(ext: DoubleArray): ByteArray {
        val o = DwgBits()
        o.bd(412148564080.0); o.bd(1.0); o.bd(1.0); o.bd(1.0)
        tv(o, "m"); tv(o, ""); tv(o, ""); tv(o, "")
        o.bl(24); o.bl(0)
        o.h(5, 0)                                               // VX
        o.bit(true); o.bit(true)                                // DIMASO, DIMSHO
        for (v in booleanArrayOf(false, false, true, true, false, true, false)) o.bit(v)  // PLINEGEN … LIMCHECK
        for (v in booleanArrayOf(true, false, false, false)) o.bit(v)                     // USRTIMER, SKPOLY, ANGDIR, SPLFRAME
        o.bit(false); o.bit(true)                               // MIRRTEXT, WORLDVIEW
        o.bit(true); o.bit(false); o.bit(true)                  // TILEMODE, PLIMCHECK, VISRETAIN
        o.bit(false); o.bit(false)                              // DISPSILH, PELLIPSE
        o.bs(1); o.bs(3020)                                     // PROXYGRAPHICS, TREEDEPTH
        o.bs(2); o.bs(3); o.bs(0); o.bs(0)                      // LUNITS, LUPREC, AUNITS, AUPREC
        o.bs(1); o.bs(0)                                        // ATTMODE, PDMODE
        repeat(5) { o.bs(0) }                                   // USERI1-5
        for (v in intArrayOf(8, 6, 6, 6, 6, 6, 6, 3, 70, 0, 64, 4, 0, 50)) o.bs(v)
        for (v in doubleArrayOf(1.0, 2.5, 0.05, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0)) o.bd(v)
        tv(o, "acad")
        val (jd, jms) = julian(System.currentTimeMillis())
        o.bl(jd); o.bl(jms); o.bl(jd); o.bl(jms)                // TDUCREATE, TDUUPDATE
        o.bl(0); o.bl(0); o.bl(0); o.bl(0)                      // TDINDWG, TDUSRTIMER
        o.bs(256)                                               // CECOLOR
        o.h(0, next)                                            // HANDSEED
        o.h(5, H_LAYER0); o.h(5, H_STANDARD); o.h(5, H_LT_BYLAYER); o.h(5, H_DIMSTD); o.h(5, H_MLSTYLE)
        o.bd(0.0)                                               // PSVPSCALE
        o.bd3(0.0, 0.0, 0.0); o.bd3(1e20, 1e20, 1e20); o.bd3(-1e20, -1e20, -1e20)
        o.rd2(0.0, 0.0); o.rd2(420.0, 297.0); o.bd(0.0)
        o.bd3(0.0, 0.0, 0.0); o.bd3(1.0, 0.0, 0.0); o.bd3(0.0, 1.0, 0.0); o.h(5, 0)
        o.h(5, 0); o.bs(0); o.h(5, 0); repeat(6) { o.bd3(0.0, 0.0, 0.0) }
        o.bd3(0.0, 0.0, 0.0); o.bd3(ext[0], ext[1], 0.0); o.bd3(ext[2], ext[3], 0.0)
        o.rd2(ext[0], ext[1]); o.rd2(ext[2], ext[3]); o.bd(0.0)
        o.bd3(0.0, 0.0, 0.0); o.bd3(1.0, 0.0, 0.0); o.bd3(0.0, 1.0, 0.0); o.h(5, 0)
        o.h(5, 0); o.bs(0); o.h(5, 0); repeat(6) { o.bd3(0.0, 0.0, 0.0) }
        tv(o, ""); tv(o, "")                                    // DIMPOST, DIMAPOST
        for (v in doubleArrayOf(1.0, 0.18, 0.0625, 0.38, 0.18, 0.0, 0.0, 0.0, 0.0)) o.bd(v)
        o.bit(false); o.bit(false); o.bit(true); o.bit(true); o.bit(false); o.bit(false)
        o.bs(0); o.bs(0); o.bs(0)
        for (v in doubleArrayOf(0.18, 0.09, 0.0, 25.4, 1.0, 0.0, 1.0, 0.09)) o.bd(v)
        o.bd(0.0); o.bit(false); o.bs(2); o.bit(false); o.bit(false); o.bit(false); o.bit(false)
        o.bs(0); o.bs(0); o.bs(0)                               // DIMCLRD/E/T
        for (v in intArrayOf(0, 4, 4, 2, 2, 0, 0, 2, 46, 0, 0)) o.bs(v)
        o.bit(false); o.bit(false)
        for (v in intArrayOf(1, 0, 0, 0)) o.bs(v)
        o.bit(false); o.bs(3)
        o.h(5, H_STANDARD); o.h(5, 0); o.h(5, 0); o.h(5, 0); o.h(5, 0)
        o.bs(-2); o.bs(-2)
        o.h(3, H_BLOCK_CTL); o.h(3, H_LAYER_CTL); o.h(3, H_STYLE_CTL); o.h(3, H_LTYPE_CTL); o.h(3, H_VIEW_CTL); o.h(3, H_UCS_CTL)
        o.h(3, H_VPORT_CTL); o.h(5, H_APPID_CTL); o.h(3, H_DIMSTYLE_CTL); o.h(3, H_VX_CTL)
        o.h(5, H_GROUP); o.h(5, H_MLDICT); o.h(5, H_ROOT)
        o.bs(1); o.bs(70); tv(o, ""); tv(o, "")
        o.h(5, H_LAYOUTDICT); o.h(5, H_PSDICT); o.h(5, H_PSNAME)
        o.bl(10781); o.bs(6); o.bs(0)                           // FLAGS, INSUNITS (metre), CEPSNTYPE
        tv(o, "{" + java.util.UUID.randomUUID().toString().uppercase(Locale.ROOT) + "}")
        tv(o, "{" + java.util.UUID.randomUUID().toString().uppercase(Locale.ROOT) + "}")
        o.h(5, H_PS); o.h(5, H_MS); o.h(5, H_LT_BYLAYER); o.h(5, H_LT_BYBLOCK); o.h(5, H_LT_CONT)
        repeat(4) { o.bs(-1) }
        return o.bytes()
    }

    private fun classes(): ByteArray {
        val o = DwgBits()
        fun cls(num: Int, dxf: String, cpp: String) { o.bs(num); o.bs(0); tv(o, "ObjectDBX Classes"); tv(o, cpp); tv(o, dxf); o.bit(false); o.bs(499) }
        cls(CLS_WDFLT, "ACDBDICTIONARYWDFLT", "AcDbDictionaryWithDefault")
        cls(CLS_PLACEHOLDER, "ACDBPLACEHOLDER", "AcDbPlaceHolder")
        cls(CLS_LAYOUT, "LAYOUT", "AcDbLayout")
        cls(CLS_SPATIAL_FILTER, "SPATIAL_FILTER", "AcDbSpatialFilter")
        return o.bytes()
    }

    /** Başlangıç işareti + RL boyut + veri + RS CRC + bitiş işareti. */
    private fun section(start: ByteArray, data: ByteArray, end: ByteArray): ByteArray {
        val out = java.io.ByteArrayOutputStream(data.size + 40)
        out.write(start)
        val body = java.io.ByteArrayOutputStream(data.size + 4)
        val n = data.size; body.write(n and 0xFF); body.write((n ushr 8) and 0xFF); body.write((n ushr 16) and 0xFF); body.write((n ushr 24) and 0xFF)
        body.write(data)
        val bb = body.toByteArray(); out.write(bb)
        val c = DwgCrc.crc(0xC0C1, bb); out.write(c and 0xFF); out.write((c ushr 8) and 0xFF)
        out.write(end)
        return out.toByteArray()
    }

    private fun le(out: java.io.ByteArrayOutputStream, v: Int, bytes: Int) { for (k in 0 until bytes) out.write((v ushr (8 * k)) and 0xFF) }

    private fun auxHeader(): ByteArray {
        val o = java.io.ByteArrayOutputStream()
        o.write(0xFF); o.write(0x77); o.write(0x01)
        le(o, 23, 2); le(o, 0, 2); le(o, 1, 4); le(o, -1, 4); le(o, 1, 2); le(o, 0, 2); le(o, 0, 4)
        le(o, 23, 2); le(o, 0, 2); le(o, 23, 2); le(o, 0, 2)
        le(o, 5, 2); le(o, 0x893, 2); le(o, 5, 2); le(o, 0x893, 2); le(o, 0, 2); le(o, 1, 2)
        repeat(5) { le(o, 0, 4) }
        val (jd, jms) = julian(System.currentTimeMillis())
        le(o, jd, 4); le(o, jms, 4); le(o, jd, 4); le(o, jms, 4)
        le(o, if (next <= 0x7FFFFFFF) next.toInt() else -1, 4)
        le(o, 0, 4); le(o, 0, 2); le(o, 1, 2); le(o, 0, 4); le(o, 0, 4); le(o, 0, 4); le(o, 1, 4)
        repeat(4) { le(o, 0, 4) }
        return o.toByteArray()
    }

    /** Nesne konum haritası: tanıtıcı sırasıyla (fark, konum farkı) çiftleri, ≤ 2032 baytlık bölümler, büyük sonlu CRC. */
    private fun handleMap(offsets: List<Pair<Long, Long>>): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val sec = java.io.ByteArrayOutputStream()
        fun flush() {
            val body = sec.toByteArray(); val size = body.size + 2
            val chunk = ByteArray(size); chunk[0] = (size ushr 8).toByte(); chunk[1] = size.toByte(); System.arraycopy(body, 0, chunk, 2, body.size)
            out.write(chunk); val c = DwgCrc.crc(0xC0C1, chunk); out.write((c ushr 8) and 0xFF); out.write(c and 0xFF)
            sec.reset()
        }
        fun mc(v0: Long, signed: Boolean): ByteArray {
            val b = java.io.ByteArrayOutputStream()
            if (!signed) { var v = v0; while (v >= 0x80) { b.write(((v and 0x7F) or 0x80).toInt()); v = v ushr 7 }; b.write(v.toInt()) }
            else { val neg = v0 < 0; var v = abs(v0)
                while (v >= 0x40) { b.write(((v and 0x7F) or 0x80).toInt()); v = v ushr 7 }
                b.write((v or (if (neg) 0x40 else 0)).toInt()) }
            return b.toByteArray()
        }
        var lastH = 0L; var lastO = 0L
        for ((h, off) in offsets) {
            var a = mc(h - lastH, false); var c = mc(off - lastO, true)
            if (sec.size() + 2 + a.size + c.size > 2032) { flush(); lastH = 0; lastO = 0; a = mc(h, false); c = mc(off, true) }
            sec.write(a); sec.write(c); lastH = h; lastO = off
        }
        flush()
        flush()   // boş bitiş bölümü
        return out.toByteArray()
    }

    private fun assemble(ext: DoubleArray, @Suppress("UNUSED_PARAMETER") vcx: Double, @Suppress("UNUSED_PARAMETER") vcy: Double, @Suppress("UNUSED_PARAMETER") vh: Double): ByteArray {
        val aux = auxHeader()
        val preview = java.io.ByteArrayOutputStream().apply { write(START_PREVIEW); le(this, 1, 4); write(0); write(END_PREVIEW) }.toByteArray()
        val hdr = section(START_HEADER, header(ext), END_HEADER)
        val cls = section(START_CLASSES, classes(), END_CLASSES)
        val objOut = java.io.ByteArrayOutputStream()
        val base = 0x61L + aux.size + preview.size + hdr.size + cls.size
        val offsets = ArrayList<Pair<Long, Long>>(objs.size)
        for ((h, data) in objs) { offsets.add(h to base + objOut.size()); objOut.write(data) }
        val objects = objOut.toByteArray()
        val handles = handleMap(offsets)
        val free = java.io.ByteArrayOutputStream().apply {
            le(this, 0, 4); le(this, objs.size, 4); val (jd, jms) = julian(System.currentTimeMillis()); le(this, jd, 4); le(this, jms, 4)
            le(this, 0, 4); write(4); for (v in intArrayOf(0x32, 0, 0x64, 0, 0x200, 0, -1, 0)) le(this, v, 4)
        }.toByteArray()
        val template = byteArrayOf(0, 0, 1, 0)

        val pAux = 0x61L; val pPrev = pAux + aux.size; val pHdr = pPrev + preview.size; val pCls = pHdr + hdr.size
        val pObj = pCls + cls.size; val pHnd = pObj + objects.size; val pFree = pHnd + handles.size; val pTpl = pFree + free.size

        val fh = java.io.ByteArrayOutputStream()
        fh.write("AC1015".toByteArray(Charsets.US_ASCII)); fh.write(byteArrayOf(0, 0, 0, 0, 0, 15, 1))
        le(fh, pPrev.toInt(), 4); fh.write(0x1B); fh.write(0x19); le(fh, 33, 2); le(fh, 6, 4)
        fun rec(num: Int, at: Long, size: Int) { fh.write(num); le(fh, at.toInt(), 4); le(fh, size, 4) }
        rec(0, pHdr, hdr.size); rec(1, pCls, cls.size); rec(2, pHnd, handles.size); rec(3, pFree, free.size); rec(4, pTpl, template.size); rec(5, pAux, aux.size)
        val c = DwgCrc.crc(0xC0C1, fh.toByteArray()); le(fh, c, 2)
        fh.write(END_FILEHEADER)
        check(fh.size() == 0x61)

        val out = java.io.ByteArrayOutputStream((pTpl + template.size).toInt())
        out.write(fh.toByteArray()); out.write(aux); out.write(preview); out.write(hdr); out.write(cls)
        out.write(objects); out.write(handles); out.write(free); out.write(template)
        return out.toByteArray()
    }
}
