package com.pega.sahacad

import java.io.BufferedWriter
import java.io.File

/**
 * Hakem çalıştırıcısı: Kotlin motorunun çıktısını kanonik JSON'a yazar (biçim: docs/kanonik-json.md).
 *
 * Kullanım: ReferansKt <çıktı klasörü> <dosya>…
 *  - .dxf → <ad>.json
 *  - .dwg / .ncz → motorun ürettiği DXF kayıtları <ad>.dxf olarak yazılır, sonra o DXF'in <ad>.dxf.json çıktısı.
 *    Böylece Rust DXF okuyucusu, DWG/NCZ okuyucular çevrilmeden de gerçek proje verisiyle sınanır.
 *  - Her çizim ayrıca motorun yazıcısıyla <ad>.r2000.dwg olarak kaydedilir: Rust yazıcısının çıktısı onunla bayt bayt
 *    karşılaştırılır. R13–2000 DWG dışındakiler geri de okunur (okuyucu gerçek proje büyüklüğünde R2000 ile sınanır).
 */
fun main(args: Array<String>) {
    I18n.en = false
    // Rust tarafı platformdan bağımsız sonuç için fdlibm türevi libm kullanır; JVM de öyle çalışmalı
    // (-XX:-UseLibmIntrinsic). Aksi halde son bit farkları yanlış alarm verir.
    val rnd = java.util.Random(1)
    repeat(100_000) {
        val x = (rnd.nextDouble() - 0.5) * 20
        check(Math.sin(x) == StrictMath.sin(x) && Math.cos(x) == StrictMath.cos(x)) { "JVM -XX:-UseLibmIntrinsic ile çalıştırılmalı" }
    }
    if (args.firstOrNull() == "--koordinat") return koordinat(args.drop(1))
    if (args.firstOrNull() == "--yol") return yol(args[1])
    if (args.firstOrNull() == "--landxml") return landxml(args.drop(1))
    if (args.firstOrNull() == "--kml") return args.drop(2).forEach { File(args[1], File(it).name + ".kml.dxf").writeText(KmlReader(File(it).readBytes(), 30.0).toDxf()) }
    if (args.firstOrNull() == "--yuzey") return yuzey(args.drop(1))
    require(args.size >= 2) { "kullanım: <çıktı klasörü> <dosya>…" }
    val out = File(args[0]).apply { mkdirs() }
    for (p in args.drop(1)) {
        val f = File(p); val b = f.readBytes()
        cevir(out, f.name, b)
        if (f.name.endsWith(".rust.ncz")) continue   // Rust'ın yazdığı NCZ: yalnız okunur
        val ad = f.name + ".r2000.dwg"; val dwg = DwgWriter2000(model(b)).write()
        File(out, ad).writeBytes(dwg)
        File(out, f.name + ".r2000.dxf").outputStream().use { model(b).writeDxf(it) }
        if (!eskiDwg(b)) cevir(out, ad, dwg)
    }
}

/**
 * CadModel.load'un telefon belleği için tembel çalışan yolları kapalı: büyük dosyada görünüm kutusunun örnek sayısını
 * değiştirir, aynı tanıtıcılı nesnelerde de görüntüleyiciden ayrılır (ikisini birden tutar).
 */
private fun model(b: ByteArray): CadModel {
    CadModel.lazyBlocks = false
    if (!dogrudan(b)) return CadModel.load(b)
    return CadModel.fromRecords(RecBuilder().also { rb -> DwgReader(b).apply { hatchOutlines = false; attribs = true }.write(rb); rb.flush() }.records)
}

private fun surum(b: ByteArray) = String(b, 0, minOf(6, b.size), Charsets.ISO_8859_1)
private fun eskiDwg(b: ByteArray) = surum(b) in setOf("AC1012", "AC1014", "AC1015")
/** Rust'ın doğrudan okuduğu sürümler. */
private fun dogrudan(b: ByteArray) = eskiDwg(b) || surum(b) in setOf("AC1018", "AC1021", "AC1024", "AC1027", "AC1032")

private fun cevir(out: File, ad: String, b: ByteArray) {
    val t0 = System.nanoTime()
    val name: String; val dxf: ByteArray
    if (ad.endsWith(".dxf", true)) { name = ad; dxf = b }
    else {
        name = "$ad.dxf"
        dxf = (if (NczReader.isNcz(b)) NczReader(b).toDxf() else DwgReader(b).toDxf()).toByteArray(Charsets.UTF_8)
        File(out, name).writeBytes(dxf)
    }
    File(out, "$name.json").bufferedWriter(bufferSize = 1 shl 20).use { w ->
        // Uygulama DWG kayıtlarını metne çevirmeden alır; metinden geçen sayı 18 basamakta kesilir (fastD). Rust'ın
        // doğrudan okuduğu sürümlerde hakem de aynı yolu izler.
        if (dogrudan(b)) Kanonik(w).dosya(name, RecBuilder().also { DwgReader(b).write(it); it.flush() }.records, DxfParser.parseFrom("") { DwgReader(b).write(it) })
        else Kanonik(w).dosya(name, DxfParser.records(dxf), DxfParser.parse(dxf))
    }
    System.err.println("$name: ${(System.nanoTime() - t0) / 1_000_000} ms")
}

/** Küçük, akan JSON yazıcı. */
internal class Kanonik(private val w: BufferedWriter) {
    private var first = true
    private fun sep() { if (first) first = false else w.write(",") }
    private fun key(k: String?) { sep(); if (k != null) { str(k); w.write(":") } }
    private inline fun obj(k: String?, f: () -> Unit) { key(k); w.write("{"); first = true; f(); w.write("}"); first = false }
    private inline fun arr(k: String?, f: () -> Unit) { key(k); w.write("["); first = true; f(); w.write("]"); first = false }
    private fun num(k: String?, v: Double) { key(k); w.write(if (v.isNaN() || v.isInfinite()) "null" else v.toString()) }
    private fun int(k: String?, v: Int) { key(k); w.write(v.toString()) }
    private fun bool(k: String?, v: Boolean) { key(k); w.write(v.toString()) }
    private fun s(k: String?, v: String?) { key(k); if (v == null) w.write("null") else str(v) }
    private fun nums(k: String?, v: DoubleArray?) { if (v == null) { key(k); w.write("null") } else arr(k) { for (x in v) num(null, x) } }
    private fun ints(k: String?, v: IntArray?) { if (v == null) { key(k); w.write("null") } else arr(k) { for (x in v) int(null, x) } }
    private fun str(v: String) {
        w.write("\"")
        for (c in v) when {
            c == '"' || c == '\\' -> { w.write("\\"); w.write(c.code) }
            c < ' ' || c.isSurrogate() -> w.write("\\u%04x".format(c.code))
            else -> w.write(c.code)
        }
        w.write("\"")
    }

    fun dosya(ad: String, kayitlar: List<Rec>, d: DxfDrawing) = obj(null) {
        s("bicim", "pegax-kanonik"); int("surum", 1); s("dosya", ad)
        belge(kayitlar)
        cizim(d)
    }

    // ------------------------------------------------------------------ belge: f64 nesneler (okunan kayıt)

    private fun belge(recs: List<Rec>) = obj("belge") {
        var section = ""
        val ents = ArrayList<Rec>()
        val blocks = LinkedHashMap<String, Pair<Rec, ArrayList<Rec>>>()
        var cur: ArrayList<Rec>? = null
        for (r in recs) {
            // DxfParser.feed ile aynı bölüm izleme
            if (r.type == "SECTION") { section = r.s(2)?.trim()?.uppercase() ?: ""; continue }
            if (r.type == "ENDSEC") { section = ""; continue }
            if (r.type == "EOF") continue
            when (section) {
                "ENTITIES" -> ents.add(r)
                "BLOCKS" -> when (r.type) {
                    "BLOCK" -> { val l = ArrayList<Rec>(); (r.s(2) ?: r.s(3))?.trim()?.uppercase()?.let { blocks[it] = r to l }; cur = l }
                    "ENDBLK" -> cur = null
                    else -> cur?.add(r)
                }
            }
        }
        arr("nesneler") { nesneler(ents, true) }
        arr("bloklar") {
            for ((ad, b) in blocks) obj(null) {
                s("ad", ad); nums("taban", doubleArrayOf(b.first.d(10), b.first.d(20)))
                arr("nesneler") { nesneler(b.second, false) }
            }
        }
    }

    private fun nesneler(l: List<Rec>, sira: Boolean) {
        var k = 0
        while (k < l.size) {
            val i = k; val r = l[k++]
            val verts = ArrayList<Rec>()
            if (r.type == "POLYLINE") {
                while (k < l.size && l[k].type == "VERTEX") verts.add(l[k++])
                if (k < l.size && l[k].type == "SEQEND") k++
            }
            obj(null) { if (sira) int("sira", i); nesne(r, verts) }
        }
    }

    private fun lw(r: Rec): Int? {   // DxfParser.lwOf (özel) ile aynı
        for (j in r.codes.indices) if (r.codes[j] == 1001 && r.vals[j].trim() == "PEGAXCAD")
            for (k in j + 1 until r.codes.size) { if (r.codes[k] == 1001) break; if (r.codes[k] == 1070) return fastInt(r.vals[k].trim()) }
        return if (r.has(370)) r.int(370, -1) else null
    }

    private fun nesne(r: Rec, verts: List<Rec>) {
        s("tur", r.type)
        s("katman", r.s(8)?.trim())
        // varsayılanından farklı olan ortak özellikler
        r.int(62, 256).let { if (it != 256) int("renk", it) }
        r.s(420)?.trim()?.toIntOrNull()?.let { int("gercekRenk", it and 0xFFFFFF) }
        r.s(6)?.trim()?.uppercase()?.let { s("cizgiTipi", it) }
        r.d(48, 1.0).let { if (it > 1e-9 && it != 1.0) num("cizgiOlcegi", it) }
        lw(r)?.let { int("kalinlik", it) }
        if (r.int(67) == 1) bool("kagit", true)
        if (r.int(60) == 1) bool("gizli", true)
        val nx = r.d(210); val ny = r.d(220); val nz = r.d(230, 1.0)
        if (nx != 0.0 || ny != 0.0 || nz != 1.0) nums("normal", doubleArrayOf(nx, ny, nz))
        fun n(vararg c: Int) = nums("n", DoubleArray(c.size) { r.d(c[it]) })
        fun seq(vararg c: Int): DoubleArray { val o = ArrayList<Double>()
            for (j in r.codes.indices) if (r.codes[j] in c) r.numOrNull(j)?.let { o.add(it) }
            return o.toDoubleArray() }
        when (r.type) {
            "LINE" -> n(10, 20, 30, 11, 21, 31)
            "LWPOLYLINE" -> {
                int("bayrak", r.int(70)); num("kot", r.d(38))
                val o = ArrayList<Double>()
                for (j in r.codes.indices) { val v = r.numOrNull(j) ?: continue
                    when (r.codes[j]) { 10 -> { o.add(v); o.add(0.0); o.add(0.0) }
                        20 -> if (o.size > 0) o[o.size - 2] = v
                        42 -> if (o.size > 0) o[o.size - 1] = v } }
                nums("n", o.toDoubleArray())
            }
            "POLYLINE" -> {
                val fl = r.int(70); int("bayrak", fl); ints("ag", intArrayOf(r.int(71), r.int(72)))
                // 2B çoklu çizgide kotu yazılmamış köşe nesnenin kotundadır (CadModel ile aynı)
                fun kot(v: Rec) = if (fl and (8 or 16 or 64) == 0 && !v.has(30)) r.d(30) else v.d(30)
                nums("n", DoubleArray(verts.size * 4) { val v = verts[it / 4]; when (it % 4) { 0 -> v.d(10); 1 -> v.d(20); 2 -> kot(v); else -> v.d(42) } })
                ints("koseBayrak", IntArray(verts.size) { verts[it].int(70) })
                if (fl and 64 != 0) ints("yuz", IntArray(verts.size * 4) { verts[it / 4].int(71 + it % 4) })
            }
            "CIRCLE" -> n(10, 20, 30, 40)
            "ARC" -> n(10, 20, 30, 40, 50, 51)
            "POINT" -> { nums("n", doubleArrayOf(r.d(10), r.d(20), if (r.has(30)) r.d(30) else Double.NaN))
                s("ad", r.s(1)?.trim()?.takeIf { it.isNotEmpty() }); s("kod", r.s(3)?.trim()?.takeIf { it.isNotEmpty() }) }
            "3DFACE" -> { n(10, 20, 30, 11, 21, 31, 12, 22, 32, 13, 23, 33); int("bayrak", r.int(70)) }
            "SOLID", "TRACE" -> n(10, 20, 30, 11, 21, 31, 12, 22, 32, 13, 23, 33)
            "TEXT", "ATTRIB" -> {
                nums("n", doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(40, 1.0), r.d(50), r.d(41, 1.0), r.d(51), r.d(11), r.d(21)))
                ints("hiza", intArrayOf(r.int(72), if (r.type == "ATTRIB") r.int(74) else r.int(73), if (r.has(11)) 1 else 0))
                s("yazi", r.s(1) ?: "")
            }
            "MTEXT" -> {
                nums("n", doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(40, 1.0), r.d(50), r.d(41), r.d(44, 1.0), r.d(11), r.d(21)))
                ints("hiza", intArrayOf(r.int(71, 1), if (r.has(11)) 1 else 0))
                val sb = StringBuilder(); for (j in r.codes.indices) if (r.codes[j] == 3) sb.append(r.vals[j])
                s("yazi", sb.append(r.s(1) ?: "").toString())
            }
            "INSERT" -> {
                s("blok", r.s(2)?.trim())
                nums("n", doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(41, 1.0), r.d(42, 1.0), r.d(43, 1.0), r.d(50), r.d(44), r.d(45)))
                ints("dizi", intArrayOf(r.int(70, 1), r.int(71, 1)))
            }
            "DIMENSION" -> s("blok", r.s(2)?.trim())
            "ELLIPSE" -> nums("n", doubleArrayOf(r.d(10), r.d(20), r.d(30), r.d(11), r.d(21), r.d(31), r.d(40, 1.0), r.d(41, 0.0), r.d(42, 2 * Math.PI)))
            "SPLINE" -> { int("bayrak", r.int(70)); nums("kontrol", seq(10, 20)); nums("gecis", seq(11, 21)) }
            "LEADER" -> nums("n", seq(10, 20))
            "OLE2FRAME" -> n(10, 20, 11, 21)
            "HATCH" -> HatchGeo.parse(r).let { h ->
                num("kot", r.d(30))
                if (h == null) s("tarama", null) else obj("tarama") {
                    bool("dolu", h.solid); h.gradColor?.let { int("gecisRengi", it) }
                    ints("donguBayrak", h.loopFlags)
                    arr("donguler") { for (p in h.loops) nums(null, p) }
                    arr("desen") { for (p in h.lines) nums(null, p) }
                }
            }
        }
    }

    // ------------------------------------------------------------------ çizim: DxfDrawing (ekrana giden)

    private fun kosu(k: String, g: GroupRuns) = obj(k) { ints("bas", g.start); ints("deger", g.value); int("adet", g.size) }

    private fun cizim(d: DxfDrawing) = obj("cizim") {
        nums("baslangic", doubleArrayOf(d.originX, d.originY))
        nums("sinir", doubleArrayOf(d.minX, d.minY, d.maxX, d.maxY))
        nums("gorunumKutusu", d.viewBox)
        int("nesneSayisi", d.entityCount)
        arr("katmanlar") { for (l in d.layers) obj(null) { s("ad", l.name); int("renk", l.color); bool("gorunur", l.visible); int("adet", l.count); int("kalinlik", l.lw) } }
        arr("kovalar") { for (b in d.buckets) obj(null) {
            int("katman", b.layer); int("renk", b.color); int("kalinlik", b.lw); int("ilk", b.first)
            arr("parcalar") { for (i in 0 until b.segs.size) num(null, b.segs[i].toDouble()) }
            arr("koseBayrak") { for (f in b.flags) int(null, f.toInt()) }
            kosu("blok", b.grp); kosu("nesne", b.ent)
            ints("hucreBas", b.chunkStart); ints("hucreAdet", b.chunkCount)
            arr("hucreKutu") { for (v in b.chunkBox) num(null, v.toDouble()) }
        } }
        arr("yazilar") { for (t in d.texts) obj(null) {
            nums("n", doubleArrayOf(t.x, t.y, t.height, t.rotDeg, t.widthFactor, t.obliqueDeg, t.wrapWidth, t.lineSpacing, t.fitWidth))
            s("yazi", t.text); int("renk", t.color); int("katman", t.layer); int("yatay", t.hAlign); int("dusey", t.vAlign)
            bool("mtext", t.mtext); bool("serif", t.serif); int("nesne", t.ent)
            if (t.paraFirst != null) nums("ilkSatir", t.paraFirst); if (t.paraLeft != null) nums("solGirinti", t.paraLeft)
            if (t.paraAlign != null) ints("paraHiza", t.paraAlign); if (t.paraHeight != null) nums("paraYukseklik", t.paraHeight)
            if (t.paraColor != null) ints("paraRenk", t.paraColor)
        } }
        obj("noktalar") {
            nums("xy", d.points); ints("katman", d.pointLayers)
            arr("z") { for (z in d.pointZ) num(null, z.toDouble()) }
            arr("ad") { for (x in d.pointNames) s(null, x) }; arr("kod") { for (x in d.pointCodes) s(null, x) }
        }
        obj("merkezler") { nums("xy", d.centers); ints("katman", d.centerLayers) }
        arr("dolgular") { for (f in d.fills) obj(null) {
            int("katman", f.layer); int("renk", f.color); bool("dolu", f.solid); bool("kalici", f.keep)
            arr("ucgenler") { for (i in 0 until f.tris.size) num(null, f.tris[i].toDouble()) }; kosu("nesne", f.ent)
        } }
        arr("blokYerlesimleri") { for (b in d.blockRefs) obj(null) {
            s("ad", b.name); int("katman", b.layer); bool("kirpik", b.clipped); int("parca", b.segs)
            nums("n", doubleArrayOf(b.x, b.y, b.rotDeg, b.sx, b.sy)); nums("kutu", doubleArrayOf(b.x0, b.y0, b.x1, b.y1))
        } }
        val t = d.tin
        if (t == null) s("ucgenModel", null) else obj("ucgenModel") {
            nums("baslangic", doubleArrayOf(t.originX, t.originY)); nums("x", t.vx); nums("y", t.vy); nums("z", t.vz)
            ints("ucgen", t.tri); ints("katman", t.triLayer)
        }
    }
}
