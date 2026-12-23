package com.pega.sahacad

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.Charset
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot

/**
 * DWG'deki OLE nesnesi (OLE2FRAME — çoğunlukla yapıştırılmış Excel tablosu): AutoCAD'in sakladığı görüntü
 * (OlePres000 akışındaki Windows meta dosyası, WMF) çizgi, dolgu ve yazıya çevrilir; tablo DWG'de göründüğü
 * yerde ve boyutta çizilir. Görüntü yoksa çerçeve ve Tr("OLE nesnesi") yazısı.
 *
 * Veri: 0x5580 + dört köşe (sol üst, sağ üst, sağ alt, sol alt; x,y,z double) + başlık + bileşik belge (CFB).
 */
object OleFrame {
    /** Çıktıya yazar; yazılan nesne sayısını döndürür. */
    fun emit(data: ByteArray, out: DxfOut, layer: String): Int {
        if (data.size < 2 + 96) return 0
        val bb = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN)
        val c = DoubleArray(12) { bb.getDouble(2 + 8 * it) }
        if (c.any { !it.isFinite() }) return 0
        // sol üst, sağ üst, sol alt
        val p0x = c[0]; val p0y = c[1]; val p1x = c[3]; val p1y = c[4]; val p3x = c[9]; val p3y = c[10]
        if (hypot(p1x - p0x, p1y - p0y) < 1e-9 || hypot(p3x - p0x, p3y - p0y) < 1e-9) return 0
        val w = Writer(out, layer, p0x, p0y, p1x - p0x, p1y - p0y, p3x - p0x, p3y - p0y)
        val sig = byteArrayOf(0xD0.toByte(), 0xCF.toByte(), 0x11, 0xE0.toByte(), 0xA1.toByte(), 0xB1.toByte(), 0x1A, 0xE1.toByte())
        val at = indexOf(data, sig, 0, minOf(data.size, 8192))
        var n = 0
        if (at >= 0) runCatching {
            val cfb = Cfb(data, at)
            val pres = cfb.stream("\u0002OlePres000")
            if (pres != null) {
                val wmf = presentationWmf(pres)
                if (wmf != null) n = Wmf(wmf, w).run()
            }
        }
        if (n == 0) {
            // görüntü yok: çerçeve ve ad
            w.rect(0.0, 0.0, 1.0, 1.0, 0x808080)
            w.text(0.03, 0.5, 0.06, Tr("OLE nesnesi"), 0x808080, 0.0)
            n = 5
        }
        return n
    }

    private fun indexOf(a: ByteArray, s: ByteArray, from: Int, to: Int): Int {
        var i = from
        while (i <= to - s.size) { var ok = true; for (j in s.indices) if (a[i + j] != s[j]) { ok = false; break }; if (ok) return i; i++ }
        return -1
    }

    /** OlePres akışından meta dosya (WMF) baytları; başka biçimse null. */
    private fun presentationWmf(p: ByteArray): ByteArray? {
        val b = ByteBuffer.wrap(p).order(ByteOrder.LITTLE_ENDIAN)
        if (p.size < 40) return null
        var pos: Int
        val marker = b.getInt(0)
        val fmt: Int
        if (marker == -1 || marker == -2) { fmt = b.getInt(4); pos = 8 }
        else { pos = 4 + marker; fmt = -1 }    // ANSI biçim adı
        if (fmt != 3 && fmt != 14 && fmt != -1) return null          // CF_METAFILEPICT / CF_ENHMETAFILE (WMF olarak saklanır)
        val td = b.getInt(pos); pos += if (td >= 4) td else 4
        pos += 16          // aspect, lindex, advf, reserved
        if (pos + 12 > p.size) return null
        pos += 8           // genişlik, yükseklik (HIMETRIC)
        val size = b.getInt(pos); pos += 4
        if (size <= 18 || pos + size > p.size) return null
        return p.copyOfRange(pos, pos + size)
    }

    // ---------------------------------------------------------------- bileşik belge (CFB) okuyucu

    private class Cfb(val d: ByteArray, val base: Int) {
        private val b = ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN)
        private val secShift = b.getShort(base + 30).toInt()
        private val sec = 1 shl secShift
        private val miniSec = 1 shl b.getShort(base + 32).toInt()
        private val miniCutoff = b.getInt(base + 56)
        private val fat: IntArray
        private val dirStart = b.getInt(base + 48)
        private val miniFatStart = b.getInt(base + 60)
        private val nMiniFat = b.getInt(base + 64)

        init {
            val nFat = b.getInt(base + 44)
            val fatSecs = ArrayList<Int>()
            for (i in 0 until minOf(109, nFat)) fatSecs.add(b.getInt(base + 76 + 4 * i))
            var difat = b.getInt(base + 68); var guard = 0
            while (fatSecs.size < nFat && difat >= 0 && guard++ < 10000) {
                val o = off(difat)
                for (i in 0 until sec / 4 - 1) { if (fatSecs.size >= nFat) break; fatSecs.add(b.getInt(o + 4 * i)) }
                difat = b.getInt(o + sec - 4)
            }
            val per = sec / 4
            fat = IntArray(fatSecs.size * per)
            for ((k, s) in fatSecs.withIndex()) { val o = off(s); if (o + sec > d.size) continue; for (i in 0 until per) fat[k * per + i] = b.getInt(o + 4 * i) }
        }

        private fun off(s: Int) = base + (s + 1) * sec

        private fun chain(start: Int, f: IntArray): List<Int> {
            val l = ArrayList<Int>(); var s = start; var guard = 0
            while (s >= 0 && s < f.size && guard++ < 1_000_000) { l.add(s); s = f[s] }
            return l
        }

        private fun read(start: Int, size: Long): ByteArray {
            val out = java.io.ByteArrayOutputStream()
            for (s in chain(start, fat)) { val o = off(s); if (o >= d.size) break; out.write(d, o, minOf(sec, d.size - o)) }
            val a = out.toByteArray()
            return if (size in 0..a.size.toLong()) a.copyOf(size.toInt()) else a
        }

        /** Kök düzeydeki adıyla akış. */
        fun stream(name: String): ByteArray? {
            val dir = read(dirStart, -1)
            val db = ByteBuffer.wrap(dir).order(ByteOrder.LITTLE_ENDIAN)
            var rootStart = -1; var rootSize = 0L
            var found = -1
            for (i in 0 until dir.size / 128) {
                val o = i * 128
                val nl = db.getShort(o + 64).toInt(); if (nl < 2 || nl > 64) continue
                val nm = String(dir, o, nl - 2, Charsets.UTF_16LE)
                val type = dir[o + 66].toInt()
                if (type == 5) { rootStart = db.getInt(o + 116); rootSize = db.getInt(o + 120).toLong() and 0xFFFFFFFFL }
                if (type == 2 && nm == name) found = i
            }
            if (found < 0) return null
            val o = found * 128
            val start = db.getInt(o + 116); val size = db.getInt(o + 120).toLong() and 0xFFFFFFFFL
            if (size >= miniCutoff) return read(start, size)
            // küçük akış: mini akıştan
            val mini = read(rootStart, rootSize)
            val mf = read(miniFatStart, nMiniFat.toLong() * sec)
            val mfb = ByteBuffer.wrap(mf).order(ByteOrder.LITTLE_ENDIAN)
            val miniFat = IntArray(mf.size / 4) { mfb.getInt(4 * it) }
            val outS = java.io.ByteArrayOutputStream()
            for (s in chain(start, miniFat)) { val q = s * miniSec; if (q >= mini.size) break; outS.write(mini, q, minOf(miniSec, mini.size - q)) }
            val a = outS.toByteArray()
            return if (size <= a.size) a.copyOf(size.toInt()) else a
        }
    }

    // ---------------------------------------------------------------- çıktı (birim kare → dünya)

    /** (u, v) ∈ [0,1]²: u sağa, v aşağı (meta dosyası düzeni) → çizim. */
    private class Writer(val out: DxfOut, val layer: String, val ox: Double, val oy: Double, val ux: Double, val uy: Double, val vx: Double, val vy: Double) {
        val rot = Math.toDegrees(atan2(uy, ux))
        val hScale = hypot(vx, vy)
        var count = 0
        fun x(u: Double, v: Double) = ox + ux * u + vx * v
        fun y(u: Double, v: Double) = oy + uy * u + vy * v
        private fun g(c: Int, v: String) = out.g(c, v)
        private fun f(v: Double) = String.format(java.util.Locale.US, "%.6f", v)
        private fun head(t: String, rgb: Int) { g(0, t); g(8, layer); g(420, (rgb and 0xFFFFFF).toString()); count++ }
        fun line(u0: Double, v0: Double, u1: Double, v1: Double, rgb: Int) {
            head("LINE", rgb); g(10, f(x(u0, v0))); g(20, f(y(u0, v0))); g(11, f(x(u1, v1))); g(21, f(y(u1, v1)))
        }
        fun fill(u0: Double, v0: Double, u1: Double, v1: Double, rgb: Int) {
            head("SOLID", rgb)
            g(10, f(x(u0, v0))); g(20, f(y(u0, v0))); g(11, f(x(u1, v0))); g(21, f(y(u1, v0)))
            g(12, f(x(u0, v1))); g(22, f(y(u0, v1))); g(13, f(x(u1, v1))); g(23, f(y(u1, v1)))
        }
        fun rect(u0: Double, v0: Double, u1: Double, v1: Double, rgb: Int) {
            line(u0, v0, u1, v0, rgb); line(u1, v0, u1, v1, rgb); line(u1, v1, u0, v1, rgb); line(u0, v1, u0, v0, rgb)
        }
        /** Yazı: (u, v) taban çizgisinde; [h] birim karede büyük harf yüksekliği; [align] 0 sol, 1 orta, 2 sağ. */
        fun text(u: Double, v: Double, h: Double, s: String, rgb: Int, extraRot: Double, align: Int = 0) {
            if (s.isBlank()) return
            head("TEXT", rgb)
            g(10, f(x(u, v))); g(20, f(y(u, v))); g(40, f(h * hScale)); g(1, s)
            val r = rot + extraRot; if (abs(r) > 1e-9) g(50, f(r))
            if (align != 0) { g(72, align.toString()); g(11, f(x(u, v))); g(21, f(y(u, v))) }
        }
    }

    // ---------------------------------------------------------------- WMF yorumlayıcı

    private class Wmf(val d: ByteArray, val w: Writer) {
        private val b = ByteBuffer.wrap(d).order(ByteOrder.LITTLE_ENDIAN)
        private class Pen(val color: Int, val nul: Boolean)
        private class Brush(val color: Int, val nul: Boolean)
        private class Font(val height: Int, val esc: Int, val charset: Int, val face: String)
        private class St(var pen: Pen, var brush: Brush, var font: Font, var textColor: Int, var bkColor: Int, var bkOpaque: Boolean, var align: Int)
        private val objs = arrayOfNulls<Any>(4096)
        private var st = St(Pen(0, false), Brush(0xFFFFFF, false), Font(-12, 0, 162, "Arial"), 0, 0xFFFFFF, true, 0)
        private val stack = ArrayList<St>()
        private var orgX = 0.0; private var orgY = 0.0; private var extX = 0.0; private var extY = 0.0
        private var curX = 0.0; private var curY = 0.0

        private fun u(x: Double) = (x - orgX) / extX
        private fun v(y: Double) = (y - orgY) / extY
        private fun rgb(o: Int): Int { val c = b.getInt(o); return ((c and 0xFF) shl 16) or (c and 0xFF00) or ((c shr 16) and 0xFF) }
        private fun s16(o: Int) = b.getShort(o).toInt()
        private fun add(o: Any) { val i = objs.indexOfFirst { it == null }; if (i >= 0) objs[i] = o }

        fun run(): Int {
            var p = 0
            if (b.getInt(0) == 0x9AC6CDD7.toInt()) {
                // yerleştirilebilir başlık: sınır kutusu
                orgX = s16(6).toDouble(); orgY = s16(8).toDouble(); extX = (s16(10) - s16(6)).toDouble(); extY = (s16(12) - s16(8)).toDouble()
                p = 22
            }
            val hdrWords = s16(p + 2); p += hdrWords * 2
            // pencere ölçüsü bilinmeden çizim yapılamaz: önce kayıtları tara
            if (extX == 0.0 || extY == 0.0) {
                var q = p
                while (q + 6 <= d.size) {
                    val sz = b.getInt(q); val fn = s16(q + 4) and 0xFFFF
                    if (sz < 3) break
                    if (fn == 0x020C) { extY = s16(q + 6).toDouble(); extX = s16(q + 8).toDouble() }
                    if (fn == 0x020B) { orgY = s16(q + 6).toDouble(); orgX = s16(q + 8).toDouble() }
                    if (fn == 0) break
                    q += 2 * sz
                }
            }
            if (extX == 0.0 || extY == 0.0) return 0
            val start = w.count
            // AutoCAD OLE çerçevesini beyaz zeminle (opak) gösterir; boş hücreler de beyaz görünür
            w.fill(0.0, 0.0, 1.0, 1.0, 0xFFFFFF)
            var guard = 0
            while (p + 6 <= d.size && guard++ < 2_000_000) {
                val sz = b.getInt(p); val fn = s16(p + 4) and 0xFFFF
                if (sz < 3 || p + 2L * sz > d.size) break
                val a = p + 6
                try { record(fn, a, 2 * sz - 6) } catch (_: RuntimeException) {}
                if (fn == 0) break
                p += 2 * sz
            }
            return w.count - start
        }

        private fun record(fn: Int, a: Int, len: Int) {
            when (fn) {
                0x020B -> { orgY = s16(a).toDouble(); orgX = s16(a + 2).toDouble() }       // SETWINDOWORG
                0x020C -> { extY = s16(a).toDouble(); extX = s16(a + 2).toDouble() }       // SETWINDOWEXT
                0x0209 -> st.textColor = rgb(a)                                              // SETTEXTCOLOR
                0x0201 -> st.bkColor = rgb(a)                                                // SETBKCOLOR
                0x0102 -> st.bkOpaque = s16(a) == 2                                          // SETBKMODE
                0x012E -> st.align = s16(a)                                                  // SETTEXTALIGN
                0x001E -> stack.add(St(st.pen, st.brush, st.font, st.textColor, st.bkColor, st.bkOpaque, st.align))   // SAVEDC
                0x0127 -> stack.removeLastOrNull()?.let { st = it }                          // RESTOREDC
                0x02FA -> add(Pen(rgb(a + 6), s16(a) and 0xF == 5))                          // CREATEPENINDIRECT
                0x02FC -> add(Brush(rgb(a + 2), s16(a) == 1))                                // CREATEBRUSHINDIRECT
                0x02FB -> {                                                                   // CREATEFONTINDIRECT
                    val h = s16(a); val esc = s16(a + 4); val cs = d[a + 13].toInt() and 0xFF
                    var e = a + 18; val sb = StringBuilder(); while (e < a + len && d[e] != 0.toByte()) { sb.append((d[e].toInt() and 0xFF).toChar()); e++ }
                    add(Font(h, esc, cs, sb.toString()))
                }
                0x00F7, 0x06FF, 0x0142, 0x01F9 -> add(Any())                                  // palet, bölge, desen fırçası: yer tutar
                0x012D -> when (val o = objs.getOrNull(s16(a) and 0xFFFF)) {                 // SELECTOBJECT
                    is Pen -> st.pen = o; is Brush -> st.brush = o; is Font -> st.font = o
                }
                0x01F0 -> { val i = s16(a) and 0xFFFF; if (i < objs.size) objs[i] = null }   // DELETEOBJECT
                0x0214 -> { curY = s16(a).toDouble(); curX = s16(a + 2).toDouble() }         // MOVETO
                0x0213 -> { val y = s16(a).toDouble(); val x = s16(a + 2).toDouble()          // LINETO
                    if (!st.pen.nul) w.line(u(curX), v(curY), u(x), v(y), st.pen.color); curX = x; curY = y }
                0x0325, 0x0324 -> {                                                           // POLYLINE / POLYGON
                    val n = s16(a); val xs = DoubleArray(n) { s16(a + 2 + 4 * it).toDouble() }; val ys = DoubleArray(n) { s16(a + 4 + 4 * it).toDouble() }
                    if (fn == 0x0324 && !st.brush.nul && n == 4 && isAxisRect(xs, ys)) w.fill(u(xs.min()), v(ys.min()), u(xs.max()), v(ys.max()), st.brush.color)
                    if (!st.pen.nul) { for (k in 0 until n - 1) w.line(u(xs[k]), v(ys[k]), u(xs[k + 1]), v(ys[k + 1]), st.pen.color)
                        if (fn == 0x0324 && n > 2) w.line(u(xs[n - 1]), v(ys[n - 1]), u(xs[0]), v(ys[0]), st.pen.color) }
                }
                0x041B -> {                                                                    // RECTANGLE
                    val bt = s16(a).toDouble(); val r = s16(a + 2).toDouble(); val t = s16(a + 4).toDouble(); val l = s16(a + 6).toDouble()
                    if (!st.brush.nul) w.fill(u(l), v(t), u(r), v(bt), st.brush.color)
                    if (!st.pen.nul) w.rect(u(l), v(t), u(r), v(bt), st.pen.color)
                }
                0x0940, 0x061D -> {                                                            // DIBBITBLT (bitmapsiz) / PATBLT: fırça ile dolgu
                    val rop = b.getInt(a)
                    val noBmp = fn == 0x061D || len <= 22
                    if (!noBmp || st.brush.nul) return
                    val off = if (fn == 0x061D) a + 4 else a + 4 + 2 + 4   // ayrılmış + kaynak y,x
                    val (hgt, wid, yd, xd) = if (fn == 0x061D) listOf(s16(a + 4), s16(a + 6), s16(a + 8), s16(a + 10)) else listOf(s16(off), s16(off + 2), s16(off + 4), s16(off + 6))
                    val color = when (rop) { 0x00000042 -> 0; 0x00FF0062 -> 0xFFFFFF; else -> st.brush.color }
                    w.fill(u(xd.toDouble()), v(yd.toDouble()), u((xd + wid).toDouble()), v((yd + hgt).toDouble()), color)
                }
                0x0A32 -> {                                                                    // EXTTEXTOUT
                    val y = s16(a).toDouble(); val x = s16(a + 2).toDouble(); val n = s16(a + 4); val opt = s16(a + 6)
                    var sp = a + 8
                    if (opt and 0x6 != 0) {
                        if (opt and 0x2 != 0 && st.bkOpaque) {
                            val l = s16(sp).toDouble(); val t = s16(sp + 2).toDouble(); val r = s16(sp + 4).toDouble(); val bt = s16(sp + 6).toDouble()
                            if (r > l && bt > t) w.fill(u(l), v(t), u(r), v(bt), st.bkColor)
                        }
                        sp += 8
                    }
                    if (n > 0 && sp + n <= a + len) text(x, y, decode(sp, n))
                }
                0x0521 -> {                                                                    // TEXTOUT
                    val n = s16(a); val sp = a + 2; val q = sp + ((n + 1) and 1.inv())
                    if (n > 0 && q + 4 <= a + len + 2) text(s16(q + 2).toDouble(), s16(q).toDouble(), decode(sp, n))
                }
            }
        }

        private fun isAxisRect(xs: DoubleArray, ys: DoubleArray): Boolean {
            val ux = xs.distinct().size; val uy = ys.distinct().size; return ux == 2 && uy == 2
        }

        private fun decode(at: Int, n: Int): String {
            val cs = when (st.font.charset) { 162 -> "windows-1254"; 238 -> "windows-1250"; 204 -> "windows-1251"; 161 -> "windows-1253"; 2 -> "windows-1252"; else -> "windows-1254" }
            return runCatching { String(d, at, n, Charset.forName(cs)) }.getOrElse { String(d, at, n, Charsets.ISO_8859_1) }.replace("\u0000", "")
        }

        /** Yazı: hizalamaya göre taban çizgisi; yükseklik yazı tipinin büyük harf yüksekliği (≈ 0,72 em). */
        private fun text(x: Double, y: Double, s: String) {
            if (s.isBlank()) return
            val fh = st.font.height
            val em = if (fh < 0) -fh.toDouble() else fh * 0.87
            if (em <= 0) return
            val al = st.align
            val baseY = when { al and 24 == 24 -> y; al and 8 != 0 -> y - em * 0.21; else -> y + em * 0.905 }
            val h = em * 0.716 / abs(extY)
            val hAlign = when { al and 6 == 6 -> 1; al and 2 != 0 -> 2; else -> 0 }
            w.text(u(x), v(baseY), h, s.trimEnd(), st.textColor, st.font.esc / 10.0, hAlign)
        }
    }
}
