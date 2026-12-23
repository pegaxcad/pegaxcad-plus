package com.pega.sahacad

import java.util.Locale
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * Yol geometri denetimi raporu (A4 dikey, pt). Android'den bağımsız: sayfalar [Gfx] üzerine çizilir; PDF'e
 * [RoadReport], testlerde resme dökülür.
 */
object RoadReportPages {
    private val TR get() = I18n.loc
    const val PW = 595f; const val PH = 842f; private const val M = 36f
    private const val INK = 0xFF1B1F23.toInt(); private const val GRAY = 0xFF6E7781.toInt(); private const val LINE = 0xFFD0D3D6.toInt()
    private const val RED = 0xFFDC2626.toInt(); private const val AMBER = 0xFFD97706.toInt(); private const val GREEN = 0xFF15803D.toInt(); private const val BLUE = 0xFF2563EB.toInt()
    private const val HEAD = 0xFFF3F4F6.toInt()

    class Meta(val title: String, val axisName: String, val date: String)

    /** Özet karar: (metin, renk düzeyi 0 iyi, 1 uyarı, 2 hata) */
    fun verdict(r: RoadCheck.Result): Pair<String, Int> = when {
        r.errors == 0 && r.warnings == 0 -> Tr("El Kitabı ölçütlerine uygun görünüyor") to 0
        r.errors == 0 -> Tr("Uygun · {0} uyarı kontrol edilmeli", r.warnings) to 1
        else -> Tr("Ölçütleri sağlamıyor · {0} hata, {1} uyarı", r.errors, r.warnings) to 2
    }

    /** Özet ölçüler (rapor ve ekran ortak). */
    fun summary(r: RoadCheck.Result): List<Pair<String, String>> {
        val curves = r.h.filter { it.type == RoadCheck.HType.CURVE }
        val brk = r.h.count { it.type == RoadCheck.HType.BREAK }
        val minR = curves.minByOrNull { it.r }
        val grades = r.v.filter { it.type == RoadCheck.VType.GRADE }
        val maxG = grades.maxByOrNull { abs(it.g1) }
        val crest = r.v.filter { it.type == RoadCheck.VType.CREST }.minByOrNull { it.k }
        val sag = r.v.filter { it.type == RoadCheck.VType.SAG }.minByOrNull { it.k }
        var def = 0.0
        if (r.sightS.size > 1) { val st = r.sightS[1] - r.sightS[0]; for (i in r.sightS.indices) {
            val f = r.sightF[i] < r.reqF[i] - 2.5 && r.sightS[i] + r.reqF[i] <= r.length; val b = r.sightB[i] < r.reqB[i] - 2.5 && r.sightS[i] - r.reqB[i] >= 0
            if (f || b) def += st } }
        val out = ArrayList<Pair<String, String>>()
        out += Tr("Eksen uzunluğu") to String.format(TR, Tr("%,.1f m (km %s – %s)"), r.length, r.km(0.0), r.km(r.length))
        out += Tr("Yatay elemanlar") to String.format(TR, Tr("%d kurp · %d aliyman%s"), curves.size, r.h.count { it.type == RoadCheck.HType.TANGENT }, if (brk > 0) Tr(" · {0} kurpsuz kırılma", brk) else "")
        out += Tr("En küçük yarıçap") to (minR?.let { String.format(TR, Tr("%.0f m (km %s) · asgari %.0f m"), it.r, r.km(it.s0), r.rmin) } ?: "—")
        if (r.profS.isNotEmpty()) {
            out += Tr("En büyük eğim") to (maxG?.let { String.format(TR, Tr("%%%.1f (km %s) · azami %%%.0f"), abs(it.g1) * 100, r.km(it.s0), r.maxGrade) } ?: "—")
            out += Tr("En küçük K (tepe / dere)") to String.format(TR, Tr("%s / %s · asgari %.0f / %.0f"), crest?.let { String.format(TR, "%.1f", it.k) } ?: "—", sag?.let { String.format(TR, "%.1f", it.k) } ?: "—",
                RoadStd.at(RoadStd.K_CREST, r.input.v), RoadStd.at(RoadStd.K_SAG, r.input.v))
            out += Tr("Duruş görüşü yetersiz") to if (def <= 0) Tr("yok") else String.format(TR, Tr("≈ %,.0f m (%%%.0f)"), def, 100 * def / max(r.length, 1.0))
            if (!r.passingPct.isNaN()) out += Tr("Geçiş görüşü sağlanan") to String.format(TR, Tr("%%%.0f (GGM %.0f m)"), r.passingPct, RoadStd.at(RoadStd.GGM, r.input.v))
        } else out += Tr("Boy kesit") to Tr("yok · düşey denetim ve görüş yapılmadı")
        return out
    }

    /** Tasarım değerleri (seçilen sınıf ve hız için). */
    fun design(r: RoadCheck.Result): List<Pair<String, String>> {
        val inp = r.input; val v = inp.v
        return listOf(
            Tr("Yol sınıfı") to "${inp.cls.label} (${inp.cls.group.lowercase(TR)})",
            Tr("Arazi · tasarım hızı") to String.format(TR, Tr("%s · Vt %.0f km/sa"), inp.topo.label, v),
            Tr("Azami dever · taşıt") to String.format(TR, Tr("%%%.0f · %s"), inp.emax, inp.vehicle),
            Tr("Şerit · banket") to String.format(TR, Tr("%.2f m × %d · %.2f m"), r.laneW, r.lanes, inp.cls.shoulderW(inp.topo)),
            Tr("Asgari yarıçap") to String.format(TR, Tr("%.0f m (Tablo 3-5)"), r.rmin),
            Tr("Duruş görüş mesafesi") to String.format(TR, Tr("%.0f m (Tablo 3-1)"), RoadStd.dgm(v)),
            Tr("Geçiş görüş mesafesi") to (RoadStd.at(RoadStd.GGM, v).takeUnless { it.isNaN() || inp.cls.divided }?.let { String.format(TR, Tr("%.0f m (Tablo 3-2)"), it) } ?: "—"),
            Tr("K tepe / dere") to String.format(TR, Tr("%.0f / %.0f (Tablo 3-18)"), RoadStd.at(RoadStd.K_CREST, v), RoadStd.at(RoadStd.K_SAG, v)),
            Tr("Azami boyuna eğim") to String.format(TR, Tr("%%%.0f (Tablo 3-16)"), r.maxGrade),
            Tr("Klotoid gereken R") to String.format(TR, Tr("≤ %.0f m (Tablo 3-9)"), RoadStd.at(RoadStd.RMAX_SPIRAL, v)))
    }

    private fun wrap(g: Gfx, text: String, x: Float, y: Float, w: Float, size: Float, color: Int, bold: Boolean, lh: Float): Float {
        var yy = y
        for (para in text.split('\n')) {
            var line = ""
            for (word in para.split(' ')) {
                val t = if (line.isEmpty()) word else "$line $word"
                if (g.textWidth(t, size, bold) <= w) line = t else { if (line.isNotEmpty()) { g.text(line, x, yy, size, color, bold); yy += lh }; line = word }
            }
            if (line.isNotEmpty()) { g.text(line, x, yy, size, color, bold); yy += lh }
        }
        return yy - lh + 2
    }

    private fun pct(g: Double): String { val v = Math.round(g * 10000) / 100.0; return String.format(TR, "%%%.2f", if (v == 0.0) 0.0 else v) }

    fun render(r: RoadCheck.Result, meta: Meta, newPage: () -> Gfx) {
        var n = 0
        lateinit var g: Gfx
        var y = 0f
        fun page() {
            g = newPage(); n++
            g.rect(0f, 0f, PW, PH, 0xFFFFFFFF.toInt(), true)
            g.text(Tr("Yol geometri denetimi"), M, M + 14, 16f, INK, true)
            g.text("${meta.title} · ${meta.axisName}", M, M + 28, 9f, GRAY)
            g.text(meta.date, PW - M, M + 14, 9f, GRAY, false, 2)
            g.text(Tr("{0} · PegaXCAD", Brand.SHORT), PW - M, M + 28, 9f, GRAY, false, 2)
            g.line(M, M + 36, PW - M, M + 36, LINE, 0.8f)
            g.text(Tr("Sayfa {0}", n), PW / 2, PH - 18f, 8f, GRAY, false, 1)
            g.text(Tr("KGM Karayolu Tasarım El Kitabı (2022) ölçütleriyle ön denetim"), M, PH - 18f, 7f, GRAY)
            y = M + 52
        }
        val lab = 7f
        page()
        // karar
        val (vt, lv) = verdict(r)
        val vc = when (lv) { 0 -> GREEN; 1 -> AMBER; else -> RED }
        g.rect(M, y, PW - M, y + 30, (vc and 0x00FFFFFF) or 0x1A000000, true, 1f, 6f)
        g.rect(M, y, M + 4, y + 30, vc, true)
        g.text(vt, M + 14, y + 20, 12.5f, vc, true)
        y += 44
        // tasarım değerleri | özet
        val cw = (PW - 2 * M - 16) / 2
        fun col(x: Float, rows: List<Pair<String, String>>, head: String): Float {
            var yy = y
            g.text(head.uppercase(TR), x, yy, 8f, INK, true); yy += 14
            for ((a, b) in rows) { g.text(a.uppercase(TR), x, yy, lab, GRAY, true); yy = wrap(g, b, x, yy + 11, cw, 9.5f, INK, false, 11f) + 12 }
            return yy
        }
        val y1 = col(M, design(r), Tr("Tasarım ölçütleri"))
        val y2 = col(M + cw + 16, summary(r), Tr("Sonuç özeti"))
        y = max(y1, y2) + 6
        // plan
        g.text("PLAN", M, y + 8, lab, GRAY, true)
        val pb = PH - 64f
        val fr = RoadDraw.fit(r, M, y + 14, PW - M, pb, 18f)
        RoadDraw.plan(g, M, y + 14, PW - M, pb, r, RoadDraw.PAPER, fr)
        // lejant
        var lx = M; val ly = PH - 48f
        for ((t, c) in listOf(Tr("Aliyman") to RoadDraw.PAPER.tangent, Tr("Kurp") to RoadDraw.PAPER.curve, Tr("Geçiş eğrisi") to RoadDraw.PAPER.spiral, Tr("Kırılma") to RoadDraw.PAPER.brk,
                Tr("Hata") to RED, Tr("Uyarı") to AMBER)) {
            g.rect(lx, ly - 5, lx + 10, ly - 1, c, true); g.text(t, lx + 13, ly, 7f, GRAY); lx += 13 + g.textWidth(t, 7f) + 12
        }

        // sayfa 2: diyagramlar
        page()
        val th = RoadDraw.PAPER
        RoadDraw.curvature(g, M, y, PW - M, y + 150, r, th); y += 162
        RoadDraw.profile(g, M, y, PW - M, y + 330, r, th); y += 342
        RoadDraw.sight(g, M, y, PW - M, min(y + 220, PH - 40), r, th)

        // sayfa 3+: tablolar
        page()
        val rowH = 14f
        fun table(title: String, heads: List<String>, xs: FloatArray, rows: List<Pair<List<String>, Int>>) {
            if (y > PH - 120) page()
            g.text(title, M, y + 4, 12f, INK, true); y += 14
            fun head() { g.rect(M, y, PW - M, y + rowH, HEAD, true); for ((i, h) in heads.withIndex()) g.text(h, xs[i] + 3, y + 10, lab, GRAY, true); y += rowH }
            head()
            for ((cells, c) in rows) {
                if (y > PH - 56) { page(); head() }
                for ((i, t) in cells.withIndex()) g.text(t, xs[i] + 3, y + 10, 8.2f, if (i == 0) c else INK, i == 0)
                y += rowH; g.line(M, y, PW - M, y, LINE, 0.4f)
            }
            y += 14
        }
        fun f0(v: Double, unit: String = "") = if (v.isNaN() || v <= 0) "—" else String.format(TR, "%.0f", v) + unit
        table(Tr("Yatay elemanlar"), listOf(Tr("TÜR"), Tr("BAŞ KM"), Tr("BİTİŞ KM"), "BOY", "R", Tr("Ls GİR/ÇIK"), "A", "Δ", "DEVER", Tr("GENİŞL.")),
            floatArrayOf(M, M + 62, M + 122, M + 182, M + 222, M + 262, M + 322, M + 372, M + 412, M + 462),
            r.h.map { e ->
                val c = when (e.type) { RoadCheck.HType.CURVE -> if (e.r < r.rmin - 0.5) RED else GREEN; RoadCheck.HType.BREAK -> RED; else -> INK }
                when (e.type) {
                    RoadCheck.HType.TANGENT -> listOf(e.type.label, r.km(e.s0), r.km(e.s1), String.format(TR, "%.1f", e.length), "", "", "", "", "", "")
                    RoadCheck.HType.BREAK -> listOf(e.type.label, r.km(e.s0), "", "", "", "", "", String.format(TR, "%.1f°", e.delta), "", "")
                    RoadCheck.HType.CURVE -> listOf(e.type.label + if (e.dir > 0) Tr(" (sol)") else Tr(" (sağ)"), r.km(e.s0), r.km(e.s1), String.format(TR, "%.1f", e.length), String.format(TR, "%.0f", e.r),
                        if (e.ls1 <= 0 && e.ls2 <= 0) "—" else f0(e.ls1) + " / " + f0(e.ls2), if (e.a1 <= 0 && e.a2 <= 0) "—" else f0(e.a1) + "/" + f0(e.a2), String.format(TR, "%.1f°", e.delta),
                        if (e.e.isNaN()) "" else String.format(TR, "%%%.1f", e.e) + when (e.eState) { 0 -> Tr(" ÇE"); 1 -> " TE"; else -> "" },
                        if (e.widen.isNaN()) Tr("kavşak") else String.format(TR, Tr("%.1f m"), e.widen))
                } to c
            })
        if (r.v.isNotEmpty()) table(Tr("Düşey elemanlar"), listOf(Tr("TÜR"), Tr("BAŞ KM"), Tr("BİTİŞ KM"), "BOY", Tr("EĞİM 1"), Tr("EĞİM 2"), "A (%)", "K", Tr("ASGARİ K")),
            floatArrayOf(M, M + 70, M + 130, M + 190, M + 235, M + 290, M + 345, M + 395, M + 445),
            r.v.map { e ->
                if (e.type == RoadCheck.VType.GRADE) {
                    val bad = abs(e.g1) * 100 > r.maxGrade + 0.05
                    listOf(e.type.label, r.km(e.s0), r.km(e.s1), String.format(TR, "%.1f", e.length), pct(e.g1), "", "", "", "") to (if (bad) RED else INK)
                } else {
                    val km = RoadStd.at(if (e.type == RoadCheck.VType.CREST) RoadStd.K_CREST else RoadStd.K_SAG, r.input.v)
                    listOf(e.type.label, r.km(e.s0), r.km(e.s1), String.format(TR, "%.1f", e.length), pct(e.g1), pct(e.g2),
                        String.format(TR, "%.2f", e.a), String.format(TR, "%.1f", e.k), String.format(TR, "%.0f", km)) to (if (e.k < km * 0.95) RED else if (e.type == RoadCheck.VType.CREST) 0xFFEA580C.toInt() else 0xFF0284C7.toInt())
                }
            })
        // sorunlar
        if (y > PH - 120) page()
        val loc = r.issues.filter { !it.global }
        g.text(Tr("Bulgular ({0})", loc.size), M, y + 4, 12f, INK, true); y += 16
        for (it in r.issues.filter { it.global }) { y = wrap(g, "• " + it.title + ": " + it.detail, M, y + 8, PW - 2 * M, 8.2f, BLUE, false, 10f) + 6 }
        val cols = floatArrayOf(M, M + 22, M + 120, M + 300, M + 450)
        fun ihead() { g.rect(M, y, PW - M, y + rowH, HEAD, true); for ((i, h) in listOf("NO", "KM", "BULGU", Tr("AÇIKLAMA"), "KAYNAK").withIndex()) g.text(h, cols[i] + 3, y + 10, lab, GRAY, true); y += rowH }
        ihead()
        if (loc.isEmpty()) { g.text(Tr("Konuma bağlı bulgu yok."), M + 4, y + 11, 9f, INK); y += 20 }
        for ((i, it) in loc.withIndex()) {
            if (y > PH - 70) { page(); ihead() }
            val c = when (it.sev) { RoadCheck.Sev.ERR -> RED; RoadCheck.Sev.WARN -> AMBER; else -> BLUE }
            g.circle(cols[0] + 9, y + 7.5f, 6.5f, c, true)
            g.text("${i + 1}", cols[0] + 9, y + 10.3f, 7.5f, 0xFFFFFFFF.toInt(), true, 1)
            g.text(if (it.point) r.km(it.s0) else r.km(it.s0), cols[1] + 3, y + 10.5f, 8f, INK)
            if (!it.point) g.text("– " + r.km(it.s1), cols[1] + 3, y + 20f, 8f, GRAY)
            val ya = wrap(g, it.title, cols[2] + 3, y + 10.5f, cols[3] - cols[2] - 8, 8.2f, c, true, 10f)
            val yb = wrap(g, it.detail, cols[3] + 3, y + 10.5f, cols[4] - cols[3] - 8, 7.8f, INK, false, 9.5f)
            val yc = wrap(g, it.ref, cols[4] + 3, y + 10.5f, PW - M - cols[4] - 6, 7.5f, GRAY, false, 9f)
            y = maxOf(ya, yb, yc, if (it.point) y + 12 else y + 22) + 4
            g.line(M, y, PW - M, y, LINE, 0.4f)
        }
        y += 16
        fun para(h: String, t: String) {
            if (y > PH - 110) page()
            g.text(h.uppercase(TR), M, y, lab, GRAY, true); y = wrap(g, t, M, y + 12, PW - 2 * M, 8.3f, INK, false, 10.5f) + 10
        }
        para(Tr("Yöntem"), Tr("Eksen, eğrilik çözümlemesiyle (kayan pencerede yön değişimi) aliyman, dairesel kurp ve geçiş eğrisi (klotoid) olarak ayrıştırılır; ") +
            Tr("yarıçap kurbun dairesel kısmındaki ortalama eğrilikten, geçiş eğrisi boyu eğrilik rampasından bulunur. Boy kesit ") +
            (if (r.input.profile == 1) Tr("eksen köşe kotlarından") else Tr("üçgen arazi modelinden")) + Tr(" 1 m aralıkla alınır ve 10 m'de yumuşatılır; eğim 20 m tabanlı, düşey kurplar eğim ") +
            Tr("değişiminden K = L / A ile hesaplanır. Görüş mesafesi her istasyonda iki yönde, şerit ortasından ") + String.format(TR, "%.2f", r.input.eye) + Tr(" m göz yüksekliğiyle ") +
            String.format(TR, "%.2f", r.input.target) + Tr(" m nesneye 3 boyutlu görüş hattı izlenerek bulunur; görüşü yol yüzeyi ve platform dışında arazi modeli keser. ") +
            Tr("Gereken duruş görüş mesafesi Denklem 3-1 ile (t = 2 sn, a = 3,4 m/sn², iniş eğiminde uzar), dever AASHTO Yöntem 5 dağılımıyla (Tablo 3-12…3-14), ") +
            Tr("kurp genişletmesi Tablo 3-7/3-8 ile bulunur."))
        para(Tr("Dikkat"), Tr("Bu rapor tasarım değerlerinin ön denetimidir; mevcut (ölçülmüş) yollarda yarıçaplar ölçüm gürültüsü nedeniyle ortalama değerdir. ") +
            Tr("Kesin değerlendirme proje müellifi mühendis tarafından El Kitabı'nın ilgili bölümleri ve güncel KGM yönergeleriyle yapılmalıdır."))
    }
}
