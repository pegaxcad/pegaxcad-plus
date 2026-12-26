package com.pega.sahacad

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.Charset
import kotlin.math.cos
import kotlin.math.sin

/*
 * PegaXCAD NCZ okuyucu (saf Kotlin).
 * Biçim, örnek NCZ dosyaları ve aynı çizimlerin DXF çıktıları karşılaştırılarak çözülmüştür
 * (dış kod kullanılmamıştır). Desteklenenler: nokta (ad), çizgi, polyline / kapalı alan, daire, yay, yazı,
 * sembol (konum + numara), katman adları.
 *
 * Gerçek projelerle (RÖLEVE 4.820, BAKLAN 9.058, REVİZYON 3.457 kayıt) doğrulandı.
 *
 * Yapı (küçük uçlu):
 *  - 0x00: 01 78 00 00 00, 0x05: u32 dosya boyu, 0x31: sınır kutusu (minX(K), minY(D), maxX, maxY) – X kuzey, Y doğu
 *  - katman tablosu: 0x0D'deki ofset; +1'de u32 boy; (boy − 13) / 29 kayıt, +14'ten başlar; ad kayıt+8'de
 *  - nesneler zinciri: başlığın 0x2D'sindeki ofset + 5'ten başlar; kayıt = önek, u32 uzunluk, içerik
 *    önek 0x15: standart · 0x16: ortak başlıktan sonra (81) 28 baytlık ek alan, türe özel alanlar 28 bayt kayar
 *    0x1E, 0x21: türsüz / tablo kayıtları (atlanır)
 *    tür 15 (öznitelikli nesne): öznitelik bloğu boya dahil değil; içerik+105'te fe ff ff ff, ardından u32 =
 *    oradan bloğun sonuna uzaklık. Tanınmayan yapıda zincir, ardışık geçerli kayıtların başladığı ilk yerden sürer.
 *  - içerik: [tür][tür][katman][K double][D double][kot double] … [sınır kutusu @45] … türe özel alanlar @81
 *    1 nokta: @81 ad · 2 çizgi: @81 ikinci nokta (K, D) · 3 daire: @81 yarıçap
 *    4 yay: @81 yarıçap, @99 / @107 başlangıç / bitiş açısı (radyan, doğudan saat tersi)
 *    5 yazı: @81 yükseklik (float), @85 dönüklük (float), @92 metin
 *    6 sembol: @81 ölçek (float), @85 dönüklük (float), @89 sembol no
 *    7 polyline: @96 bayrak (bit0 kapalı), @108'den itibaren köşeler (K, D, kot) × 24 bayt
 *    12 üçgen (3DFACE): köşeler @3/@11, @o/@o+8, @o+20/@o+28; kotlar float @19, @o+16, @o+36 (o = 81)
 *    9 eşyükselti eğrisi: @126'dan 9 baytlık köşeler (Δkuzey f32, Δdoğu f32, bayrak: 0 köşe, 1 kontrol noktası)
 *    10 kutu (dikdörtgen): karşı köşe @99 (K) / @107 (D)
 *    13 blok yerleşimi: ad @81, dönüklük @124, ölçek @132/@140; blok tanımları 0x29 işaretçisindeki bölümde
 *    14 kapanış kaydı
 *  - nokta: ad @81 (en çok 10), kod @92 (en çok 6; tam adı 0x21 kod tablosunda), kot float @19 ve @99
 *  - renk: nesne @32 renk no (0 = tabakadan); katman rengi katman tablosunda
 *  - çizgi tipi: nesne @27 tablo sırası; tablo 0xB28C'de, 219 baytlık kayıtlar (basit kesik desenler uygulanır)
 *  - kalınlık: float @23 (= kalınlık × 10); polyline bayrağı bit1 = dolgu/tarama
 */
class NczReader(private val b: ByteArray) {

    private val bb = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
    private val cs: Charset = runCatching { Charset.forName("windows-1254") }.getOrDefault(Charsets.ISO_8859_1)
    var entityCount = 0; private set

    private fun d(o: Int) = bb.getDouble(o)
    private fun f(o: Int) = bb.getFloat(o).toDouble()
    /** Kot alanı: tanımsız alanlarda kalan çok küçük / anlamsız değerler 0 sayılır. */
    private fun zv(v: Double) = if (v.isFinite() && kotlin.math.abs(v) >= 1e-3 && kotlin.math.abs(v) < 1e5) v else 0.0
    private fun str(o: Int): String { val n = b[o].toInt() and 0xFF; return String(b, o + 1, minOf(n, b.size - o - 1), cs) }

    var skippedBytes = 0L; private set

    /** Kayıt: içerik başı, içerik boyu (tür 15'te öznitelik bloğu dahil kapsam), önek. */
    private class Rec(val off: Int, val len: Int, val span: Int, val prefix: Int)

    private fun recAt(i: Int): Rec? {
        if (i + 6 > b.size) return null
        val pre = b[i].toInt() and 0xFF
        val n = bb.getInt(i + 1)
        if (n < 20 || n > 50_000_000 || i + 5L + n > b.size) return null
        if (pre == 0x1E || pre == 0x1B || pre == 0x1D) return Rec(i + 5, n, n, pre)    // türsüz / ek kayıtlar (atlanır)
        if (pre != 0x15 && pre != 0x16 && pre != 0x21) return null
        // tür kodu içeriğin 2. baytında (yeni sürümlerde 1. bayt da aynı, eski sürümlerde 0)
        val t = if (pre == 0x21) b[i + 5].toInt() and 0xFF else b[i + 6].toInt() and 0xFF
        if (t !in KNOWN) return null
        if (t == 15 && i + 5 + 113 <= b.size && bb.getInt(i + 5 + 105) == -2) {
            val l = bb.getInt(i + 5 + 109)
            if (l > 0 && i + 5L + 105 + l <= b.size) return Rec(i + 5, n, 105 + l, pre)
        }
        return Rec(i + 5, n, n, pre)
    }

    private fun goodRun(start: Int, k: Int): Boolean {
        var i = start
        repeat(k) { val r = recAt(i) ?: return i == b.size; i = r.off + r.span }
        return true
    }

    private fun chain(): List<Rec> {
        val out = ArrayList<Rec>()
        var i = bb.getInt(0x2D) + 5
        if (i < 0x30 || i >= b.size) i = 0x30
        while (i < b.size) {
            val r = recAt(i)
            if (r != null) { out.add(r); i = r.off + r.span; continue }
            // tanınmayan yapı: ardışık 3 geçerli kaydın başladığı ilk yere atla
            var j = i + 1
            while (j < b.size && !(recAt(j) != null && goodRun(j, 3))) j++
            skippedBytes += (j - i); i = j
        }
        return out
    }

    private class Layer(val name: String, val color: Int, val visible: Boolean = true)

    /**
     * Blok tanımları: başlık 0x29'daki ofset + 5'ten. 0x0F = blok başı (içerik: ad), ardından 0x15/0x16 çizim
     * kayıtları (koordinatlar blok tabanına göre), 0x10 (boş) = blok sonu. Eski sürümlerde bölüm yoktur.
     */
    private fun blockDefs(): List<Pair<String, List<Rec>>> {
        val out = ArrayList<Pair<String, List<Rec>>>()
        var i = bb.getInt(0x29) + 5
        if (i < 0x30 || i + 6 > b.size || b[i].toInt() != 0x0F) return out
        var name: String? = null; var recs = ArrayList<Rec>()
        var guard = 0
        while (i + 5 <= b.size && guard++ < 2_000_000) {
            val pre = b[i].toInt() and 0xFF
            val n = bb.getInt(i + 1)
            if (n < 0 || i + 5L + n > b.size) break
            when {
                pre == 0x0F -> { name = str(i + 5).trim(); recs = ArrayList() }
                pre == 0x10 && n == 0 -> { name?.let { if (it.isNotEmpty()) out.add(it to recs) }; name = null }
                (pre == 0x15 || pre == 0x16) && name != null -> recAt(i)?.let { recs.add(it) }
                else -> return out
            }
            i += 5 + n
        }
        return out
    }

    /**
     * Katman tablosu: başlık 0x0D'deki ofset; +1'de u32 tablo boyu; (boy − 13) / 29 kayıt.
     * Kayıt (ilki ofset+22'de): uzunluk, 20 baytlık ad, u16 renk no, u16 bayrak, 4 bayt ayar.
     */
    private fun layerTable(): Map<Int, Layer> {
        val out = HashMap<Int, Layer>()
        val f4 = bb.getInt(0x0D)
        if (f4 <= 0 || f4 + 22 > b.size) return out
        val size = bb.getInt(f4 + 1)
        val cnt = ((size - 13) / 29).coerceIn(0, 4096)
        for (k in 0 until cnt) {
            val q = f4 + 22 + 29 * k
            if (q + 23 > b.size) break
            val n = (b[q].toInt() and 0xFF).coerceAtMost(20)
            // görünürlük: kaydın hemen önündeki baytın 0. biti (0 = kapalı); 24 dosyada DXF ile doğrulandı
            val vis = (b[q - 4].toInt() and 1) == 1
            out[k] = Layer(String(b, q + 1, n, cs), bb.getShort(q + 21).toInt() and 0xFFFF, vis)
        }
        return out
    }

    private fun layers(): Map<Int, String> = layerTable().mapValues { it.value.name }

    /** Çizgi tipi tablosu (0xB28C, 219 baytlık kayıtlar): yalnızca basit kesik desenler (çizgi +, boşluk −). */
    private fun linetypes(): Map<Int, FloatArray> {
        val out = HashMap<Int, FloatArray>()
        var q = 0xB28C; var k = 0
        val lim = minOf(b.size, bb.getInt(0x0D).takeIf { it > q } ?: b.size)
        while (q + 219 <= lim && k < 2000) {
            val n = b[q].toInt() and 0xFF
            if (n == 0 || n > 10) break
            val cnt = b[q + 11].toInt() and 0xFF
            if (cnt in 2..8) {
                // öğe k ≥ 1: (çizgi uzunluğu, −boşluk); sembol kodu (büyük pozitif) varsa desen basit değil
                val pat = ArrayList<Float>(); var simple = true
                for (e in 1 until cnt) {
                    val dash = bb.getFloat(q + 12 + 10 * e); val gap = bb.getFloat(q + 16 + 10 * e)
                    if (dash == 0f && gap == 0f) continue
                    if (dash <= 0f || dash > 1000f || gap > 0f || gap < -1000f) { simple = false; break }
                    pat.add(dash); pat.add(-gap)
                }
                if (simple && pat.size >= 2 && pat.sum() > 1e-3f) out[k] = pat.toFloatArray()
            }
            q += 219; k++
        }
        return out
    }

    /** Kesik desene göre (x1,y1)→(x2,y2) parçalarını üretir; desen, köşelerden geçerek sürer. */
    private class Dasher(val pat: FloatArray) {
        private var idx = 0; private var left = pat[0]
        fun run(x1: Double, y1: Double, x2: Double, y2: Double, emit: (Double, Double, Double, Double) -> Unit) {
            val len = Math.hypot(x2 - x1, y2 - y1)
            if (len <= 0) return
            var t = 0.0
            var guard = 0
            while (t < len && guard++ < 200000) {
                val step = minOf(left.toDouble(), len - t)
                if (idx % 2 == 0) {
                    val a = t / len; val c = (t + step) / len
                    emit(x1 + (x2 - x1) * a, y1 + (y2 - y1) * a, x1 + (x2 - x1) * c, y1 + (y2 - y1) * c)
                }
                t += step; left -= step.toFloat()
                if (left <= 1e-6f) { idx = (idx + 1) % pat.size; left = pat[idx] }
            }
        }
    }

    private fun indexOf(p: ByteArray, from: Int): Int {
        outer@ for (i in from..b.size - p.size) { for (j in p.indices) if (b[i + j] != p[j]) continue@outer; return i }
        return -1
    }

    /** NCZ'yi uygulamanın DXF motorunun anladığı metne çevirir. */
    fun toDxf(): String {
        if (b.size < 0x60 || b[0].toInt() != 1 || b[1].toInt() != 0x78) throw IllegalStateException(Tr("NCZ biçimi tanınmadı"))
        val lt = layerTable()
        val lay = lt.mapValues { it.value.name }
        val ltypes = linetypes()
        val sb = StringBuilder(1 shl 14)
        fun g(c: Int, v: Any) { sb.append(c).append('\n').append(if (v is Double) java.lang.Double.toString(v) else v.toString()).append('\n') }
        g(0, "SECTION"); g(2, "TABLES"); g(0, "TABLE"); g(2, "LAYER")
        val seen = HashSet<String>()
        for (l in lt.values) {
            if (!seen.add(l.name.uppercase())) continue
            g(0, "LAYER"); g(2, l.name.ifEmpty { "0" }); g(70, 0)
            val c = aci(l.color, layer = true)
            g(62, if (l.visible) c else -kotlin.math.abs(c).coerceAtLeast(1)); trueColor(l.color)?.let { g(420, it) }
        }
        g(0, "LAYER"); g(2, L_AREA); g(70, 0); g(62, 2)
        g(0, "ENDTAB"); g(0, "ENDSEC")
        val ext = maxOf(kotlin.math.abs(d(0x31 + 16) - d(0x31)), kotlin.math.abs(d(0x31 + 24) - d(0x31 + 8)))
        val lh = (if (ext.isFinite() && ext > 0) ext / 700.0 else 0.6).coerceIn(0.2, 3.0)
        fun label(layer: String, e: Double, n: Double, t: String) { g(0, "TEXT"); g(8, layer); g(10, e); g(20, n); g(40, lh); g(1, t) }
        fun emit(rec: Rec) {
            if (rec.prefix != 0x15 && rec.prefix != 0x16) return
            val o = rec.off; val n = rec.len
            val x = if (rec.prefix == 0x16) 28 else 0        // 0x16: türe özel alanlar 28 bayt kayar
            val t = b[o + 1].toInt() and 0xFF
            val layer = lay[b[o + 2].toInt() and 0xFF] ?: (b[o + 2].toInt() and 0xFF).toString()
            val col = b[o + 32].toInt() and 0xFF                 // renk no (0 = tabakadan)
            fun head(type: String) {
                g(0, type); g(8, layer.ifEmpty { "0" })
                if (col != 0) { g(62, aci(col, layer = false)); trueColor(col)?.let { g(420, it) } }
            }
            val dash = ltypes[b[o + 27].toInt() and 0xFF]          // nesnenin çizgi tipi (basit kesik desen ise)
            val north = d(o + 3); val east = d(o + 11)
            val z0 = zv(f(o + 19))                               // nesne kotu (çizgi başı, eğri, daire, yay, yazı)
            try {
                when (t) {
                    1 -> {
                        // ad (1) ve kod (3) POINT'e eklenir; etiketler ekranda sabit boyutta çizilir 
                        val name = str(o + 81 + x).trim(); val code = str(o + 92 + x).trim()
                        head("POINT"); g(10, east); g(20, north); g(30, f(o + 19))
                        if (name.isNotEmpty()) g(1, name)
                        if (code.isNotEmpty()) g(3, code)
                    }
                    2 -> {
                        val e2 = d(o + 89 + x); val n2 = d(o + 81 + x); val z2 = zv(f(o + 97 + x))   // bitiş kotu @97
                        if (dash == null) { head("LINE"); g(10, east); g(20, north); g(30, z0); g(11, e2); g(21, n2); g(31, z2) }
                        else {
                            val len = Math.hypot(e2 - east, n2 - north).coerceAtLeast(1e-12)
                            fun zl(a: Double, c: Double) = z0 + (z2 - z0) * (Math.hypot(a - east, c - north) / len)
                            Dasher(dash).run(east, north, e2, n2) { a1, b1, a2, b2 -> head("LINE"); g(10, a1); g(20, b1); g(30, zl(a1, b1)); g(11, a2); g(21, b2); g(31, zl(a2, b2)) }
                        }
                    }
                    3 -> { head("CIRCLE"); g(10, east); g(20, north); g(30, z0); g(40, d(o + 81 + x)) }
                    10 -> {
                        // kutu (dikdörtgen): köşe 1 = nesne konumu, karşı köşe @99 (K) / @107 (D); eksenlere paralel
                        val n2 = d(o + 99 + x); val e2 = d(o + 107 + x)
                        if (n2.isFinite() && e2.isFinite()) {
                            head("LWPOLYLINE"); g(70, 1); if (z0 != 0.0) g(38, z0)
                            g(10, east); g(20, north); g(10, e2); g(20, north); g(10, e2); g(20, n2); g(10, east); g(20, n2)
                        }
                    }
                    4 -> { head("ARC"); g(10, east); g(20, north); g(30, z0); g(40, d(o + 81 + x))
                           g(50, Math.toDegrees(d(o + 99 + x))); g(51, Math.toDegrees(d(o + 107 + x))) }
                    5 -> { head("TEXT"); g(10, east); g(20, north); g(30, z0); g(40, f(o + 81 + x)); g(50, Math.toDegrees(f(o + 85 + x))); g(1, str(o + 92 + x)) }
                    9 -> {
                        // eşyükselti eğrisi: @126'dan itibaren 9 baytlık köşeler (kuzey farkı f32, doğu farkı f32, bayrak);
                        // bayrak 0 = asıl köşe, 1 = yumuşatma kontrol noktası (DXF'e de aktarmaz)
                        val v0 = 126 + x
                        if (n > v0 + 9) {
                            // eğrinin kotu nesne kotunda (@19, float)
                            head("LWPOLYLINE"); g(70, 0); if (z0 != 0.0) g(38, z0)
                            g(10, east); g(20, north)
                            var q = v0
                            while (q + 9 <= n) {
                                if (b[o + q + 8].toInt() == 0) { g(10, east + f(o + q + 4)); g(20, north + f(o + q)) }
                                q += 9
                            }
                        }
                    }
                    13 -> {
                        // adlandırılmış blok yerleşimi: ad @81, dönüklük @124 (radyan), ölçek @132 / @140
                        val bn = str(o + 81 + x).trim()
                        if (bn.isNotEmpty()) {
                            head("INSERT"); g(2, bn); g(10, east); g(20, north)
                            val sx = d(o + 132 + x).takeIf { it.isFinite() && it != 0.0 && kotlin.math.abs(it) < 1e4 } ?: 1.0
                            val sy = d(o + 140 + x).takeIf { it.isFinite() && it != 0.0 && kotlin.math.abs(it) < 1e4 } ?: sx
                            g(41, sx); g(42, sy)
                            val rot = d(o + 124 + x)
                            if (rot.isFinite() && rot != 0.0 && kotlin.math.abs(rot) < 100) g(50, Math.toDegrees(rot))
                        }
                    }
                    12 -> { head("3DFACE")
                            g(10, east); g(20, north); g(30, f(o + 19))
                            g(11, d(o + 89)); g(21, d(o + 81)); g(31, f(o + 97))
                            g(12, d(o + 109)); g(22, d(o + 101)); g(32, f(o + 117))
                            g(13, d(o + 109)); g(23, d(o + 101)); g(33, f(o + 117)) }
                    6 -> { head("INSERT"); g(2, SYMBOL); g(10, east); g(20, north)
                           val s = f(o + 81 + x).takeIf { it > 0 && it < 1000 } ?: 1.0; g(41, s); g(42, s); g(50, Math.toDegrees(f(o + 85 + x))) }
                    7 -> {
                        val v0 = 108 + x
                        val nv = (n - v0) / 24
                        if (nv >= 2) {
                            val flag = b[o + 96 + x].toInt() and 0xFF
                            val closed = flag and 1 != 0
                            // köşe kotları: her köşenin 3. double'ı (@+16); hepsi aynıysa tek yükselti, değilse 3B çoklu doğru
                            val zs = DoubleArray(nv) { k -> zv(d(o + v0 + 24 * k + 16)) }
                            val flat = zs.all { it == zs[0] }
                            // dolgu (alan taraması): bayrak bit1; kapalı kabul edilir
                            if (flag and 2 != 0 && nv >= 3) {
                                head("HATCH"); if (zs[0] != 0.0) g(30, zs[0]); g(70, 1); g(91, 1); g(92, 2); g(72, 0); g(73, 1); g(93, nv)
                                for (k in 0 until nv) { g(10, d(o + v0 + 24 * k + 8)); g(20, d(o + v0 + 24 * k)) }
                            }
                            // alan adı: kapalı alanın ağırlık merkezinde
                            val aname = str(o + 81 + x).trim()
                            if ((closed || flag and 2 != 0) && aname.isNotEmpty() && nv >= 3) {
                                var a2 = 0.0; var cx = 0.0; var cy = 0.0
                                for (k in 0 until nv) {
                                    val x1 = d(o + v0 + 24 * k + 8); val y1 = d(o + v0 + 24 * k)
                                    val k2 = (k + 1) % nv
                                    val x2 = d(o + v0 + 24 * k2 + 8); val y2 = d(o + v0 + 24 * k2)
                                    val cr = x1 * y2 - x2 * y1; a2 += cr; cx += (x1 + x2) * cr; cy += (y1 + y2) * cr
                                }
                                if (kotlin.math.abs(a2) > 1e-9) {
                                    val px = cx / (3 * a2); val py = cy / (3 * a2)
                                    g(0, "TEXT"); g(8, L_AREA); g(10, px); g(20, py); g(40, lh * 1.4); g(72, 1); g(73, 2); g(11, px); g(21, py); g(1, aname)
                                }
                            }
                            if (dash == null && flat) {
                                head("LWPOLYLINE"); g(70, if (closed) 1 else 0); if (zs[0] != 0.0) g(38, zs[0])
                                for (k in 0 until nv) { g(10, d(o + v0 + 24 * k + 8)); g(20, d(o + v0 + 24 * k)) }
                            } else if (dash == null) {
                                head("POLYLINE"); g(66, 1); g(70, 8 or (if (closed) 1 else 0)); g(10, 0.0); g(20, 0.0); g(30, 0.0)
                                for (k in 0 until nv) {
                                    g(0, "VERTEX"); g(8, layer.ifEmpty { "0" }); g(10, d(o + v0 + 24 * k + 8)); g(20, d(o + v0 + 24 * k)); g(30, zs[k]); g(70, 32)
                                }
                                g(0, "SEQEND")
                            } else {
                                val dr = Dasher(dash)
                                for (k in 0 until nv - 1) {
                                    val xa = d(o + v0 + 24 * k + 8); val ya = d(o + v0 + 24 * k); val xb = d(o + v0 + 24 * (k + 1) + 8); val yb = d(o + v0 + 24 * (k + 1))
                                    val za = zs[k]; val zb = zs[k + 1]; val len = Math.hypot(xb - xa, yb - ya).coerceAtLeast(1e-12)
                                    fun zl(p: Double, q: Double) = za + (zb - za) * (Math.hypot(p - xa, q - ya) / len)
                                    dr.run(xa, ya, xb, yb) { a1, b1, a2, b2 ->
                                        head("LINE"); g(10, a1); g(20, b1); g(30, zl(a1, b1)); g(11, a2); g(21, b2); g(31, zl(a2, b2)) }
                                }
                            }
                        }
                    }
                    else -> { entityCount--; }
                }
                entityCount++
            } catch (_: Exception) {}
        }
        g(0, "SECTION"); g(2, "BLOCKS")
        // Kaynak programın sembol kütüphanesi kullanılmaz (dosyada da yoktur): her sembol numarası PegaXCAD'in
        // kendi işaretiyle gösterilir (eşkenar dörtgen + merkez noktası); renk ve ölçek nesneden gelir
        g(0, "BLOCK"); g(2, SYMBOL); g(10, 0.0); g(20, 0.0)
        g(0, "LWPOLYLINE"); g(8, "0"); g(62, 0); g(70, 1); g(10, 0.0); g(20, 0.7); g(10, 0.7); g(20, 0.0); g(10, 0.0); g(20, -0.7); g(10, -0.7); g(20, 0.0)
        g(0, "CIRCLE"); g(8, "0"); g(62, 0); g(10, 0.0); g(20, 0.0); g(40, 0.12)
        g(0, "ENDBLK")
        // dosyadaki kullanıcı blokları (ağaç, sembol çizimleri…): koordinatlar blok tabanına göre
        for ((bname, recs) in blockDefs()) {
            g(0, "BLOCK"); g(2, bname); g(10, 0.0); g(20, 0.0)
            for (r in recs) emit(r)
            g(0, "ENDBLK")
        }
        g(0, "ENDSEC")
        g(0, "SECTION"); g(2, "ENTITIES")
        for (rec in chain()) emit(rec)
        g(0, "ENDSEC"); g(0, "EOF")
        return sb.toString()
    }

    companion object {
        /** Görünüm etiketlerinin karşılığı: ayrı katmanlar (katman panelinden / NCZ görünümünden açılıp kapanır). */
        const val L_NAME = "NCZ · Nokta adları"
        const val L_CODE = "NCZ · Nokta kodları"
        const val L_Z = "NCZ · Nokta kotları"
        const val L_AREA = "NCZ · Alan adları"

        /**
         * renk no → AutoCAD renk no; kaynak programın DXF aktarımından gözlenen eşlemeler.
         * Görülmemiş numaralar için numaranın kendisi (yaklaşık) kullanılır.
         */
        private val ACI = mapOf(1 to 5, 2 to 3, 3 to 4, 4 to 1, 5 to 30, 6 to 56, 7 to 40, 8 to 9, 9 to 150, 10 to 6,
            11 to 91, 12 to 171, 13 to 11, 14 to 2, 15 to 7, 16 to 18, 17 to 172, 19 to 132, 23 to 52, 24 to 15, 25 to 152,
            26 to 212, 28 to 173, 48 to 253, 50 to 94, 160 to 253, 232 to 143,
            35 to 132, 42 to 212, 43 to 93, 45 to 13, 66 to 96, 75 to 97, 80 to 7, 81 to 178, 84 to 18, 110 to 2,
            121 to 157, 122 to 232, 130 to 126, 142 to 51, 153 to 163, 156 to 143, 164 to 31, 170 to 233, 180 to 254, 184 to 9,
            186 to 223, 201 to 233, 206 to 207, 216 to 33, 220 to 43, 237 to 8, 251 to 151)
        fun aci(no: Int, layer: Boolean): Int = when {
            no == 0 -> if (layer) 7 else 256
            else -> ACI[no] ?: no.coerceIn(1, 255)
        }
        /** Renkler yalnızca standart AutoCAD (ACI) paletine eşlenir; kaynak programın kendi RGB paleti kullanılmaz. */
        @Suppress("UNUSED_PARAMETER") fun trueColor(no: Int): Int? = null
        /** NCZ sembolleri için PegaXCAD'in kendi blok adı. */
        const val SYMBOL = "PX_SEMBOL"

        private val KNOWN = setOf(1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 13, 14, 15, 28, 37)
        private val MARK = byteArrayOf(0xFD.toByte(), 0x00, 0x12, 0x00)

        /** Dosya NCZ mi: 01 78 00 00 00 imzası ve başlıktaki boy alanı. */
        fun isNcz(bytes: ByteArray): Boolean {
            if (bytes.size < 0x60) return false
            if (bytes[0].toInt() != 1 || bytes[1].toInt() != 0x78 || bytes[2].toInt() != 0 || bytes[3].toInt() != 0 || bytes[4].toInt() != 0) return false
            val n = ByteBuffer.wrap(bytes, 5, 4).order(ByteOrder.LITTLE_ENDIAN).int
            return n == bytes.size
        }
    }
}
