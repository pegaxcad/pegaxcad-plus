package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * Çizimin kâğıda (PDF) dökülmesi: kâğıt boyu ve yönü, alan (ekrandaki görünüm / tüm çizim), ölçek (sığdır ya da
 * 1:N), renkli / siyah-beyaz; altta antet (başlık, tarih, ölçek, kuzey, ölçek çubuğu). Android'den bağımsız:
 * [Gfx] üzerine çizer; Android tarafı [DrawingPdf].
 */
object DrawingPrint {
    private val TR get() = I18n.loc
    const val PT_PER_M = 72.0 / 0.0254          // 1:1 ölçekte metre başına pt

    enum class Paper(val label: String, val w: Float, val h: Float) { A4("A4", 595f, 842f), A3("A3", 842f, 1191f) }

    class Options(
        var paper: Paper = Paper.A4,
        var landscape: Boolean = true,
        /** true: ekrandaki görünüm, false: tüm çizim */
        var view: Boolean = true,
        /** 0 = sığdır, yoksa 1:N */
        var scaleN: Int = 0,
        var mono: Boolean = false,
        var title: String = "",
        /** 0 düşük (150 dpi resim, küçük dosya), 1 orta (vektör; çok büyük çizimde 300 dpi resim), 2 yüksek (her zaman vektör) */
        var quality: Int = 2
    )

    /** Model (CAD düzenleme) katmanı: dünya koordinatı = (ox, oy) + parça. [tri] üçgen dolgu. */
    class Extra(val ox: Double, val oy: Double, val arr: FloatArray, val first: Int, val count: Int, val color: Int, val lwMm: Float, val tri: Boolean)
    class ExtraText(val x: Double, val y: Double, val h: Double, val rotDeg: Double, val text: String, val color: Int)

    /** Basılacak içerik: taban çizim (gizli kaynak kayıtları ve katman görünürlüğüyle) + model katmanı. */
    class Source(val d: DxfDrawing?, val layerVisible: BooleanArray? = null, val hidden: Set<Int> = emptySet(),
                 val extra: List<Extra> = emptyList(), val extraTexts: List<ExtraText> = emptyList(), val box: DoubleArray? = null) {
        fun layerOn(l: Int): Boolean = layerVisible?.getOrNull(l) ?: d?.layers?.getOrNull(l)?.visible ?: true
        /** tüm içerik sınırı */
        fun bounds(): DoubleArray {
            box?.let { return it }
            var x0 = Double.MAX_VALUE; var y0 = Double.MAX_VALUE; var x1 = -Double.MAX_VALUE; var y1 = -Double.MAX_VALUE
            d?.let { if (!it.isEmpty) { val v = it.viewBox; x0 = v[0]; y0 = v[1]; x1 = v[2]; y1 = v[3] } }
            for (e in extra) { var i = e.first * 2; val end = (e.first + e.count) * 2
                while (i + 1 < end) { val x = e.ox + e.arr[i]; val y = e.oy + e.arr[i + 1]; x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y); i += 2 } }
            if (x0 > x1) return doubleArrayOf(0.0, 0.0, 100.0, 100.0)
            return doubleArrayOf(x0, y0, x1, y1)
        }
    }

    /** Sayfa yerleşimi: harita alanı (pt), dünya merkezi ve ölçek (pt / m). */
    class Layout(val pw: Float, val ph: Float, val l: Float, val t: Float, val r: Float, val b: Float, val cx: Double, val cy: Double, val ptPerM: Double) {
        val scaleN get() = PT_PER_M / ptPerM
        fun X(x: Double) = ((l + r) / 2 + (x - cx) * ptPerM).toFloat()
        fun Y(y: Double) = ((t + b) / 2 - (y - cy) * ptPerM).toFloat()
    }

    const val MARGIN = 24f
    const val TITLE_H = 54f

    fun layout(o: Options, area: DoubleArray): Layout {
        val pw = if (o.landscape) o.paper.h else o.paper.w; val ph = if (o.landscape) o.paper.w else o.paper.h
        val l = MARGIN; val t = MARGIN; val r = pw - MARGIN; val b = ph - MARGIN - TITLE_H
        val ww = max(area[2] - area[0], 1e-6); val wh = max(area[3] - area[1], 1e-6)
        val fit = min((r - l) / ww, (b - t) / wh)
        val k = if (o.scaleN > 0) PT_PER_M / o.scaleN else fit
        return Layout(pw, ph, l, t, r, b, (area[0] + area[2]) / 2, (area[1] + area[3]) / 2, k)
    }

    /** Sığdırmada okunur ölçek: 1:N'yi yukarı "güzel" değere yuvarlar (antette gösterilecek değer değil, öneri). */
    fun niceN(n: Double): Int {
        val steps = intArrayOf(100, 200, 250, 500, 1000, 2000, 2500, 5000, 10000, 20000, 25000, 50000, 100000)
        return steps.firstOrNull { it >= n } ?: n.toInt()
    }

    /** Kâğıtta okunur renk: beyaz → siyah, sarı tonları koyulaştırılır; siyah-beyazda hepsi siyah. */
    fun ink(c: Int, mono: Boolean): Int {
        if (mono) return 0xFF000000.toInt()
        val r = (c shr 16) and 0xFF; val g = (c shr 8) and 0xFF; val b = c and 0xFF
        if (r > 235 && g > 235 && b > 235) return 0xFF000000.toInt()
        // açık renkler (parlaklık > %80) beyaz kâğıtta kaybolur: %60'a koyulaştır
        val lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255
        if (lum > 0.72) { val k = 0.6; return (0xFF shl 24) or ((r * k).toInt() shl 16) or ((g * k).toInt() shl 8) or (b * k).toInt() }
        return c or (0xFF shl 24)
    }

    private fun lwPt(lwHundredthMm: Int) = if (lwHundredthMm <= 0) 0.25f else max(0.25f, lwHundredthMm / 100f * 72f / 25.4f)

    /** Harita alanında görünen parça sayısı (vektör / raster kararı için). */
    fun countSegs(src: Source, lay: Layout): Long {
        val d = src.d ?: return src.extra.sumOf { it.count / 2L }
        val x0 = (lay.cx - (lay.r - lay.l) / 2 / lay.ptPerM - d.originX).toFloat(); val x1 = (lay.cx + (lay.r - lay.l) / 2 / lay.ptPerM - d.originX).toFloat()
        val y0 = (lay.cy - (lay.b - lay.t) / 2 / lay.ptPerM - d.originY).toFloat(); val y1 = (lay.cy + (lay.b - lay.t) / 2 / lay.ptPerM - d.originY).toFloat()
        var n = 0L
        for (b in d.buckets) { if (!src.layerOn(b.layer)) continue; b.visibleRuns(x0, y0, x1, y1) { _, c -> n += c } }
        return n + src.extra.sumOf { it.count / 2L }
    }

    /**
     * Harita alanını çizer (kırpılmış). [m] yazı ölçücü (TextLayout). [pxPerPt] raster çıktıda pt başına piksel
     * (vektörde 1): çok küçük ayrıntılar atlanır.
     */
    fun renderMap(g: Gfx, src: Source, lay: Layout, o: Options, m: TextLayout.Measurer) {
        g.save(); g.clip(lay.l, lay.t, lay.r, lay.b)
        g.rect(lay.l, lay.t, lay.r, lay.b, 0xFFFFFFFF.toInt(), true)
        val k = lay.ptPerM
        val d = src.d
        if (d != null) {
            val vx0 = (lay.cx - (lay.r - lay.l) / 2 / k - d.originX).toFloat(); val vx1 = (lay.cx + (lay.r - lay.l) / 2 / k - d.originX).toFloat()
            val vy0 = (lay.cy - (lay.b - lay.t) / 2 / k - d.originY).toFloat(); val vy1 = (lay.cy + (lay.b - lay.t) / 2 / k - d.originY).toFloat()
            g.save()
            g.translate(lay.X(d.originX), lay.Y(d.originY)); g.scale(k.toFloat(), -k.toFloat())
            val inv = (1.0 / k).toFloat()
            // dolgular
            for (f in d.fills) {
                if (!src.layerOn(f.layer) || f.tris.isEmpty()) continue
                val col = ink(f.color, o.mono).let { if (f.solid) it else (it and 0x00FFFFFF) or 0x4D000000 }
                if (src.hidden.isEmpty()) f.tris.chunks(0, f.tris.size) { a, o, m -> g.triangles(if (o == 0) a else a.copyOfRange(o, o + m), m, col) }
                else { val gr = f.ent; for (q in gr.start.indices) { val v = gr.value[q]; if (v >= 0 && v in src.hidden) continue
                    val st = gr.start[q]; val en = if (q + 1 < gr.start.size) gr.start[q + 1] else gr.size
                    if (en > st) g.triangles(FloatArray((en - st) * 6).also { f.tris.copyTo(st * 6, it, 0, it.size) }, (en - st) * 6, col) } }
            }
            // çizgiler
            for (b in d.buckets) {
                if (!src.layerOn(b.layer)) continue
                val col = ink(b.color, o.mono); val w = lwPt(b.lw) * inv
                if (src.hidden.isEmpty()) b.visibleRuns(vx0, vy0, vx1, vy1) { st, cnt -> b.segs.chunks(st * 4, cnt * 4) { a, o, m -> g.lines(a, o, m, col, w) } }
                else { val gr = b.ent; for (q in gr.start.indices) { val v = gr.value[q]; if (v >= 0 && v in src.hidden) continue
                    val st = gr.start[q]; val en = if (q + 1 < gr.start.size) gr.start[q + 1] else gr.size
                    if (en > st) b.segs.chunks(st * 4, (en - st) * 4) { a, o, m -> g.lines(a, o, m, col, w) } } }
            }
            g.restore()
            // noktalar
            if (d.points.isNotEmpty()) {
                val pts = ArrayList<Float>()
                var i = 0
                while (i + 1 < d.points.size) {
                    val li = d.pointLayers.getOrElse(i / 2) { 0 }
                    if (src.layerOn(li)) { val x = lay.X(d.points[i]); val y = lay.Y(d.points[i + 1]); if (x >= lay.l && x <= lay.r && y >= lay.t && y <= lay.b) { pts.add(x); pts.add(y) } }
                    i += 2
                }
                val r = if (pts.size / 2 > 4000) 0.35f else 0.6f
                var q = 0; while (q + 1 < pts.size) { g.circle(pts[q], pts[q + 1], r, if (o.mono) 0xFF000000.toInt() else 0xFF444444.toInt(), true); q += 2 }
            }
            // yazılar
            texts(g, lay, o, m, d.texts.asSequence().filter { src.layerOn(it.layer) && (it.ent < 0 || it.ent !in src.hidden) }.map { it })
        }
        // model katmanı (CAD düzenlemede değişen / yeni nesneler)
        for (e in src.extra) {
            g.save(); g.translate(lay.X(e.ox), lay.Y(e.oy)); g.scale(k.toFloat(), -k.toFloat())
            val col = ink(e.color, o.mono)
            if (e.tri) { val a = e.arr.copyOfRange(e.first * 2, (e.first + e.count) * 2); g.triangles(a, a.size, col) }
            else g.lines(e.arr, e.first * 2, e.count * 2, col, max(0.25f, e.lwMm * 72f / 25.4f) / k.toFloat())
            g.restore()
        }
        for (t in src.extraTexts) {
            val px = lay.X(t.x); val py = lay.Y(t.y); val hp = (t.h * k).toFloat()
            if (hp < 0.6f || px < lay.l - 400 || px > lay.r + 400 || py < lay.t - 400 || py > lay.b + 400) continue
            g.save(); g.translate(px, py); if (t.rotDeg != 0.0) g.rotate(-t.rotDeg.toFloat())
            g.text(t.text, 0f, 0f, hp / m.capRatio, ink(t.color, o.mono)); g.restore()
        }
        g.restore()
    }

    private fun texts(g: Gfx, lay: Layout, o: Options, m: TextLayout.Measurer, list: Sequence<DxfText>) {
        val k = lay.ptPerM.toFloat()
        for (t in list) {
            val cap = (t.height * k)
            if (cap < 0.6) continue
            val px = lay.X(t.x); val py = lay.Y(t.y)
            val reach = cap * (2f + 1.1f * min(t.text.length, 400)) * t.widthFactor.toFloat().coerceAtLeast(0.2f)
            if (px < lay.l - reach || px > lay.r + reach || py < lay.t - reach || py > lay.b + reach) continue
            val l = t.layout ?: TextLayout.layout(t, m).also { t.layout = it }
            g.save(); g.translate(px, py); if (t.rotDeg != 0.0) g.rotate(-t.rotDeg.toFloat())
            for (i in l.lines.indices) {
                val em = l.emOf(i) * k
                val col = ink(l.lineColor?.getOrNull(i)?.takeIf { it != 0 } ?: t.color, o.mono)
                g.text(l.lines[i], l.dx[i] * k, -l.dy[i] * k, em, col, false, 0, l.scaleX, t.serif)
            }
            g.restore()
        }
    }

    /** Antet, çerçeve, kuzey oku ve ölçek çubuğu. [scaleText] antetteki ölçek yazısı. */
    fun renderDecor(g: Gfx, lay: Layout, o: Options, date: String, extraLine: String) {
        val ink = 0xFF1B1F23.toInt(); val gray = 0xFF6E7781.toInt()
        g.rect(lay.l, lay.t, lay.r, lay.b, ink, false, 0.8f)
        // kuzey
        val nx = lay.r - 18f; val ny = lay.t + 20f
        g.circle(nx, ny + 2, 13f, 0xEEFFFFFF.toInt(), true)
        g.polygon(floatArrayOf(nx, ny - 9f, nx + 5.5f, ny + 7f, nx, ny + 3.5f, nx - 5.5f, ny + 7f), 4, ink)
        g.text("K", nx, ny + 17f, 7f, ink, true, 1)
        // ölçek çubuğu (harita içinde sol alt)
        val target = 90.0 / lay.ptPerM
        val sb = RoadDraw.nice(target); val w = (sb * lay.ptPerM).toFloat()
        val bx = lay.l + 10f; val by = lay.b - 10f
        g.rect(bx - 4, by - 14, bx + w + 40, by + 4, 0xEEFFFFFF.toInt(), true, 1f, 3f)
        g.rect(bx, by - 4, bx + w / 2, by, ink, true); g.rect(bx + w / 2, by - 4, bx + w, by, ink, false, 0.6f)
        g.text("0", bx, by - 6, 6f, ink, false, 1)
        g.text(if (sb >= 1000) String.format(TR, Tr("%.0f km"), sb / 1000) else String.format(TR, Tr("%s m"), fmtNum(sb)), bx + w, by - 6, 6f, ink, false, 1)
        // antet
        val t0 = lay.b + 8f; val t1 = lay.ph - MARGIN
        g.rect(lay.l, t0, lay.r, t1, ink, false, 0.8f)
        val c1 = lay.l + (lay.r - lay.l) * 0.52f; val c2 = lay.l + (lay.r - lay.l) * 0.70f; val c3 = lay.l + (lay.r - lay.l) * 0.84f
        for (x in floatArrayOf(c1, c2, c3)) g.line(x, t0, x, t1, ink, 0.5f)
        val mid = (t0 + t1) / 2
        fun cell(x: Float, label: String, value: String, size: Float = 10.5f) {
            g.text(label.uppercase(TR), x + 6f, t0 + 10f, 5.8f, gray, true)
            g.text(value, x + 6f, mid + 9f, size, ink, true)
        }
        val title = o.title.ifEmpty { Tr("Çizim") }
        var ts = 13f; while (ts > 7f && g.textWidth(title, ts, true) > c1 - lay.l - 12f) ts -= 0.5f
        g.text(Tr("ÇİZİM"), lay.l + 6f, t0 + 10f, 5.8f, gray, true)
        g.text(title, lay.l + 6f, mid + 6f, ts, ink, true)
        if (extraLine.isNotEmpty()) g.text(extraLine, lay.l + 6f, t1 - 5f, 6.2f, gray)
        val sc = if (o.scaleN > 0) "1:" + fmtNum(o.scaleN.toDouble()) else "1:" + fmtNum(Math.round(lay.scaleN).toDouble()) + Tr(" (sığdırıldı)")
        cell(c1, Tr("Ölçek · {0} {1}", o.paper.label, (if (o.landscape) Tr("yatay") else Tr("dikey"))), sc, if (o.scaleN > 0) 10.5f else 9f)
        cell(c2, Tr("Tarih"), date)
        cell(c3, Tr("Hazırlayan"), Brand.SHORT, 9.5f)
        g.text("PegaXCAD", c3 + 6f, t1 - 5f, 6.2f, gray)
    }

    private fun fmtNum(v: Double): String = String.format(TR, "%,.0f", v)
}
