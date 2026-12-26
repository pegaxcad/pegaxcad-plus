package com.pega.sahacad

/*
 * AutoCAD 2004+ (AC1018, AC1024, AC1027, AC1032) dosya kabı: şifreli başlık, sayfa haritası,
 * bölüm haritası ve LZ77 sıkıştırılmış sayfalar. ACadSharp'tan (MIT) uyarlanmıştır.
 */
internal class Container18(private val d: ByteArray) {

    private fun i32(b: ByteArray, o: Int): Int =
        (b[o].toInt() and 0xFF) or ((b[o + 1].toInt() and 0xFF) shl 8) or
        ((b[o + 2].toInt() and 0xFF) shl 16) or ((b[o + 3].toInt() and 0xFF) shl 24)

    private fun i64(b: ByteArray, o: Int): Long =
        (i32(b, o).toLong() and 0xFFFFFFFFL) or (i32(b, o + 4).toLong() shl 32)

    private class Page(val number: Int, val size: Int, var seeker: Long)
    private class Local(val page: Int, val offset: Long, var dSize: Long, val empty: Boolean)

    /**
     * Çok büyük nesne bölümü (çözülmüş hâli [pagedOver] bayttan büyük) bütün olarak açılmaz: [paged] sayfaları
     * gerektikçe çözer. Örnek: 43 MB'lık AC1027 dosyada nesne bölümü 622 MB (telefon belleğine sığmıyordu).
     */
    var pagedOver = 96L shl 20
    var paged: Paged? = null; private set

    /** Bölüm adı -> çözülmüş içerik (yalnızca gerekenler). */
    fun sections(wanted: Set<String> = setOf("AcDb:Classes", "AcDb:Handles", "AcDb:AcDbObjects", "AcDb:Header")): Map<String, ByteArray> {
        // 0x80: 0x6C baytlık şifreli başlık
        val h = d.copyOfRange(0x80, 0x80 + 0x6C)
        var seed = 1
        for (i in h.indices) {
            seed = seed * 0x343FD + 0x269EC3
            h[i] = (h[i].toInt() xor ((seed ushr 16) and 0xFF)).toByte()
        }
        val id = String(h, 0, 11, Charsets.ISO_8859_1)
        if (id != "AcFssFcAJMB") throw IllegalStateException(Tr("DWG başlığı çözülemedi"))
        val sectionMapId = i32(h, 92)
        val pageMapAddr = i64(h, 84) + 0x100

        // sayfa haritası
        val pm = Lz77.decompress(d, (pageMapAddr + 20).toInt(), i32(d, pageMapAddr.toInt() + 4))
        val pages = HashMap<Int, Page>()
        var p = 0; var total = 0x100L
        while (p + 8 <= pm.size) {
            val num = i32(pm, p); val size = i32(pm, p + 4); p += 8
            if (num >= 0) pages[num] = Page(num, size, total) else p += 16
            total += size.toLong() and 0xFFFFFFFFL
        }

        // bölüm haritası
        val smPage = pages[sectionMapId] ?: throw IllegalStateException(Tr("Bölüm haritası yok"))
        val sm = Lz77.decompress(d, (smPage.seeker + 20).toInt(), i32(d, smPage.seeker.toInt() + 4))
        val nDesc = i32(sm, 0)
        var q = 20
        val out = HashMap<String, ByteArray>()
        repeat(nDesc) {
            val sectionSize = i64(sm, q); val pageCount = i32(sm, q + 8)
            val pageSize = i32(sm, q + 12).toLong() and 0xFFFFFFFFL
            val compressed = i32(sm, q + 20) == 2
            val name = String(sm, q + 32, 64, Charsets.ISO_8859_1).substringBefore('\u0000')
            q += 96
            val locals = ArrayList<Local>()
            var counter = 0L
            for (j in 0 until pageCount) {
                val pn = i32(sm, q); val off = i64(sm, q + 8); q += 16
                while (counter < off) { locals.add(Local(-1, counter, pageSize, true)); counter += pageSize }
                locals.add(Local(pn, off, pageSize, false)); counter += pageSize
            }
            val left = if (pageSize > 0) sectionSize % pageSize else 0
            if (left > 0 && locals.isNotEmpty()) locals.last().dSize = left
            if (name in wanted) {
                if (name == "AcDb:AcDbObjects" && sectionSize > pagedOver && pageSize > 0)
                    paged = Paged(locals.map { l -> PagedLocal(l.offset, l.dSize, if (l.empty) -1L else pages[l.page]?.seeker ?: -1L) }, compressed, sectionSize)
                else out[name] = assemble(locals, pages, compressed)
            }
        }
        return out
    }

    internal class PagedLocal(val offset: Long, val size: Long, val seeker: Long)

    /** Nesne bölümü: sayfalar istendikçe çözülür (son kullanılan [cacheMax] sayfa bellekte). */
    inner class Paged(private val locals: List<PagedLocal>, private val compressed: Boolean, override val size: Long) : ObjSlices {
        private val cacheMax = 96
        private val cache = object : LinkedHashMap<Int, ByteArray>(cacheMax * 2, 0.75f, true) {
            override fun removeEldestEntry(e: MutableMap.MutableEntry<Int, ByteArray>?) = size > cacheMax
        }
        private fun index(off: Long): Int {
            var lo = 0; var hi = locals.size - 1
            while (lo < hi) { val m = (lo + hi + 1) ushr 1; if (locals[m].offset <= off) lo = m else hi = m - 1 }
            return lo
        }
        private fun page(i: Int): ByteArray = cache.getOrPut(i) {
            val l = locals[i]
            if (l.seeker < 0) return@getOrPut ByteArray(l.size.toInt())
            val pos = l.seeker.toInt()
            val buf = Lz77.Out(l.size.toInt().coerceAtLeast(16))
            if (compressed) Lz77.decompressInto(d, pos + 32, buf)
            else { val mask = 0x4164536B xor pos; val n = i32(d, pos + 8) xor mask; for (k in 0 until n) buf.put(d[pos + 32 + k].toInt()) }
            buf.toArray()
        }
        /** [off] konumundan [len] bayt (sayfa sınırlarını aşabilir; bölüm sonunda kısalır). */
        override fun slice(off: Long, len: Int): ByteArray {
            val n = minOf(len.toLong(), size - off).coerceAtLeast(0L).toInt()
            val out = ByteArray(n)
            var done = 0; var i = index(off)
            while (done < n && i < locals.size) {
                val p = page(i); val start = (off + done - locals[i].offset).toInt()
                val k = minOf(n - done, p.size - start)
                if (k <= 0) break
                System.arraycopy(p, start, out, done, k); done += k; i++
            }
            return if (done == n) out else out.copyOf(done)
        }
    }

    private fun assemble(locals: List<Local>, pages: Map<Int, Page>, compressed: Boolean): ByteArray {
        val buf = Lz77.Out(locals.sumOf { it.dSize }.toInt().coerceAtLeast(16))
        for (l in locals) {
            if (l.empty) { repeat(l.dSize.toInt()) { buf.put(0) }; continue }
            val pg = pages[l.page] ?: continue
            val pos = pg.seeker.toInt()
            val mask = 0x4164536B xor pos
            val compSize = i32(d, pos + 8) xor mask
            if (compressed) Lz77.decompressInto(d, pos + 32, buf)
            else for (k in 0 until compSize) buf.put(d[pos + 32 + k].toInt())
        }
        return buf.toArray()
    }
}

/** DWG 2004+ LZ77 çözücü. */
internal object Lz77 {
    class Out(cap: Int) {
        var a = ByteArray(cap); var n = 0
        fun put(v: Int) { if (n == a.size) a = a.copyOf(a.size * 2); a[n++] = v.toByte() }
        fun toArray() = a.copyOf(n)
    }

    fun decompress(src: ByteArray, start: Int, size: Int): ByteArray {
        val o = Out(size.coerceAtLeast(16)); decompressInto(src, start, o); return o.toArray()
    }

    fun decompressInto(src: ByteArray, start: Int, dst: Out) {
        var i = start
        fun rd(): Int = if (i < src.size) src[i++].toInt() and 0xFF else throw IndexOutOfBoundsException("LZ77")
        fun copyLit(n: Int): Int { repeat(n) { dst.put(rd()) }; return rd() }
        fun litCount(code: Int): Int {
            var low = code and 0x0F
            if (low == 0) {
                var b = rd()
                while (b == 0) { low += 0xFF; b = rd() }
                low += 0x0F + b
            }
            return low
        }
        fun compBytes(op: Int, valid: Int): Int {
            var c = op and valid
            if (c == 0) {
                var b = rd()
                while (b == 0) { c += 0xFF; b = rd() }
                c += b + valid
            }
            return c + 2
        }
        var op1 = rd()
        if (op1 > 0x11) op1 = copyLit(op1 - 17)
        if (op1 and 0xF0 == 0) op1 = copyLit(litCount(op1) + 3)
        while (op1 != 0x11) {
            var off: Int
            val cnt: Int
            if (op1 < 0x10 || op1 >= 0x40) {
                cnt = (op1 shr 4) - 1
                val op2 = rd()
                off = ((op1 shr 2 and 3) or (op2 shl 2)) + 1
            } else if (op1 < 0x20) {
                cnt = compBytes(op1, 7)
                off = (op1 and 8) shl 11
                val b1 = rd(); off = off or (b1 shr 2); off = off or (rd() shl 6); off += 0x4000
                op1 = b1
            } else {
                cnt = compBytes(op1, 0x1F)
                off = 0
                val b1 = rd(); off = off or (b1 shr 2); off = off or (rd() shl 6); off += 1
                op1 = b1
            }
            val from = dst.n - off
            if (from < 0) throw IllegalStateException(Tr("LZ77 geri başvuru"))
            for (k in 0 until cnt) dst.put(dst.a[from + k].toInt())
            var lit = op1 and 3
            if (lit == 0) {
                op1 = rd()
                if (op1 and 0xF0 == 0) lit = litCount(op1) + 3
            }
            if (lit > 0) op1 = copyLit(lit)
        }
    }
}

/*
 * AutoCAD 2007 (AC1021) dosya kabı: Reed-Solomon (255,239 / 255,251) serpiştirilmiş sayfalar, 2007'ye özgü
 * sıkıştırma, UTF-16 bölüm adları. Yerleşim, Open Design Alliance'ın yayımladığı .dwg biçim belgesinde ve
 * dosyaların kendisinde gözlenen yapıya göre yazıldı. Hata düzeltme kodu çözülmez (bozuk olmayan dosyada veri
 * baytları olduğu gibi okunur).
 */
internal class Container21(private val d: ByteArray) {
    var debug: ((String) -> Unit)? = null
    internal var pageHook: ((Long, Long, Long, ByteArray) -> Unit)? = null

    private fun i64(b: ByteArray, o: Int): Long {
        var v = 0L
        for (k in 7 downTo 0) v = (v shl 8) or (b[o + k].toLong() and 0xFF)
        return v
    }

    private class Page(val id: Long, val size: Long, val offset: Long)
    private class SecPage(val offset: Long, val size: Long, val id: Long, val uncomp: Long, val comp: Long)
    private class Sec(val name: String, val dataSize: Long, val pages: List<SecPage>)

    /** Serpiştirmeyi çözer: [blocks] blok, her biri [dataSize] veri baytı (hata düzeltme baytları atlanır). */
    private fun deRs(src: ByteArray, srcOff: Int, blocks: Int, dataSize: Int): ByteArray {
        val out = ByteArray(blocks * dataSize)
        var k = 0
        for (i in 0 until blocks) {
            var s = srcOff + i
            for (j in 0 until dataSize) { out[k++] = if (s < src.size) src[s] else 0; s += blocks }
        }
        return out
    }

    /** Sistem sayfası (sayfa / bölüm haritası): 239'luk bloklar, [repeat] kez yinelenmiş. */
    private fun systemPage(at: Long, sizeComp: Long, sizeUncomp: Long, repeat: Long): ByteArray {
        val pesize = ((sizeComp + 7) and 7L.inv()) * repeat
        val blocks = ((pesize + 238) / 239).toInt()
        val pe = deRs(d, at.toInt(), blocks, 239)
        return if (sizeComp < sizeUncomp) Lz2007.decompress(pe, 0, minOf(pe.size.toLong(), sizeComp).toInt(), sizeUncomp.toInt())
        else pe.copyOf(sizeUncomp.toInt())
    }

    fun sections(wanted: Set<String> = setOf("AcDb:Classes", "AcDb:Handles", "AcDb:AcDbObjects", "AcDb:Header")): Map<String, ByteArray> {
        // dosya başlığı: 0x80'de 0x3D8 bayt, 3 blok × 239
        val pe = deRs(d, 0x80, 3, 239)
        val comprLen = (pe[24].toInt() and 0xFF) or ((pe[25].toInt() and 0xFF) shl 8) or ((pe[26].toInt() and 0xFF) shl 16) or ((pe[27].toInt() and 0xFF) shl 24)
        val hdr = if (comprLen > 0) Lz2007.decompress(pe, 32, minOf(comprLen, 3 * 239 - 32), 0x110) else pe.copyOfRange(32, 32 + 0x110)
        fun f(i: Int) = i64(hdr, 8 * i)
        val pmOffset = f(7); val pmComp = f(10); val pmUncomp = f(11); val pmCorr = f(3)
        val smComp = f(22); val smId = f(24); val smUncomp = f(25); val smCorr = f(27)
        if (pmComp <= 0 || pmUncomp <= 0 || pmOffset < 0 || 0x480 + pmOffset >= d.size) throw IllegalStateException(Tr("2007 başlığı çözülemedi"))

        // sayfa haritası: (boyut, kimlik) çiftleri; sayfalar 0x480'den ardışık
        val pm = systemPage(0x480 + pmOffset, pmComp, pmUncomp, pmCorr)
        val pages = HashMap<Long, Page>()
        var off = 0x480L; var p = 0
        while (p + 16 <= pm.size) {
            val size = i64(pm, p); val id = i64(pm, p + 8); p += 16
            pages[id] = Page(id, size, off); off += size
        }

        // bölüm haritası
        val smPage = pages[smId] ?: throw IllegalStateException(Tr("2007 bölüm haritası yok"))
        val sm = systemPage(smPage.offset, smComp, smUncomp, smCorr)
        val secs = ArrayList<Sec>()
        p = 0
        while (p + 64 <= sm.size) {
            val dataSize = i64(sm, p); val nameLen = i64(sm, p + 32).toInt(); val numPages = i64(sm, p + 56)
            p += 64
            if (nameLen < 0 || nameLen > 96 || dataSize < 0 || dataSize > 0x2f000000L) break
            val nl = if (nameLen and 1 == 1) nameLen + 1 else nameLen
            val name = String(sm, p, minOf(nl, sm.size - p), Charsets.UTF_16LE).substringBefore('\u0000')
            p += nl
            val list = ArrayList<SecPage>()
            for (i in 0 until numPages.coerceIn(0, 0xF0000).toInt()) {
                if (p + 56 > sm.size) break
                list.add(SecPage(i64(sm, p), i64(sm, p + 8), i64(sm, p + 16), i64(sm, p + 24), i64(sm, p + 32)))
                p += 56
            }
            secs.add(Sec(name, dataSize, list))
        }

        val out = HashMap<String, ByteArray>()
        for (s in secs) {
            debug?.invoke("${s.name} ${s.dataSize} " + s.pages.joinToString { "[${it.offset} c${it.comp} u${it.uncomp} id${it.id}]" })
            if (s.name !in wanted) continue
            val buf = ByteArray(s.dataSize.toInt())
            for (sp in s.pages) {
                val pg = pages[sp.id] ?: throw IllegalStateException(Tr("2007 sayfası yok: {0}", sp.id))
                if (sp.offset + sp.uncomp > buf.size) throw IllegalStateException(Tr("2007 sayfa sınırı"))
                if (sp.comp != sp.uncomp) {
                    val pes = (sp.comp + 7) and 7L.inv()
                    val blocks = ((pes + 250) / 251).toInt()
                    val peData = deRs(d, pg.offset.toInt(), blocks, 251)
                    val dec = Lz2007.decompress(peData, 0, minOf(peData.size.toLong(), sp.comp).toInt(), sp.uncomp.toInt())
                    pageHook?.invoke(pg.offset, sp.comp, sp.uncomp, dec)
                    if (Lz2007.lastLen != sp.uncomp.toInt()) debug?.invoke(Tr("eksik çözme: sayfa {0} @{1} {2}/{3} sayfa boyu {4} bloklar {5}", sp.id, sp.offset, Lz2007.lastLen, sp.uncomp, pg.size, blocks))
                    System.arraycopy(dec, 0, buf, sp.offset.toInt(), minOf(dec.size, sp.uncomp.toInt()))
                } else {
                    // sıkıştırılmamış sayfa da Reed-Solomon serpiştirmeli saklanır (doğrudan kopyalanırsa bayt sırası karışık kalır)
                    val pes = (sp.uncomp + 7) and 7L.inv()
                    val blocks = ((pes + 250) / 251).toInt()
                    val peData = deRs(d, pg.offset.toInt(), blocks, 251)
                    System.arraycopy(peData, 0, buf, sp.offset.toInt(), sp.uncomp.toInt())
                }
            }
            out[s.name] = buf
        }
        return out
    }
}

/**
 * AutoCAD 2007 (AC1021) sıkıştırması. PegaXCAD için biçimin kendisinden yazıldı.
 *
 * Akış: [değişmez blok][eşleşme]…  Bir eşleşme, çıktıda geriye doğru (uzaklık, uzunluk) kopyasıdır; eşleşmenin
 * son baytının alt 3 biti ardından gelen değişmez bloğun boyudur (0 ise yeni bir işlem kodu okunur).
 * 2007'de değişmez bloklar, dosyaya baytları bozulmuş bir sırayla yazılır: 32'lik gruplarda 8 baytlık dört
 * parça ters sırada; kalan 1–31 bayt için sıra [LIT_ORDER] tablosundadır (biçimin sabit verisi).
 */
internal object Lz2007 {
    /** Test: son çözmede üretilen bayt sayısı. */
    @Volatile var lastLen = 0

    /** n (1..31) baytlık değişmez blok: çıktının k. baytı, kaynağın LIT_ORDER[n][k]. baytıdır. */
    private val LIT_ORDER: Array<ByteArray> = arrayOf(
        "", "00", "0100", "020100", "00010203", "0400010203", "050102030400", "06050102030400", "0001020304050607",
        "080001020304050607", "09010203040506070800", "0a09010203040506070800", "08090a0b0001020304050607",
        "0c08090a0b0001020304050607", "0d090a0b0c010203040506070800", "0e0d090a0b0c010203040506070800",
        "08090a0b0c0d0e0f0001020304050607", "090a0b0c0d0e0f10080001020304050607", "11090a0b0c0d0e0f10010203040506070800",
        "12111008090a0b0c0d0e0f0001020304050607", "1011121308090a0b0c0d0e0f0001020304050607",
        "141011121308090a0b0c0d0e0f0001020304050607", "15141011121308090a0b0c0d0e0f0001020304050607",
        "1615141011121308090a0b0c0d0e0f0001020304050607", "101112131415161708090a0b0c0d0e0f0001020304050607",
        "11121314151617181008090a0b0c0d0e0f0001020304050607", "1911121314151617181008090a0b0c0d0e0f0001020304050607",
        "1a1911121314151617181008090a0b0c0d0e0f0001020304050607", "18191a1b101112131415161708090a0b0c0d0e0f0001020304050607",
        "1c18191a1b101112131415161708090a0b0c0d0e0f0001020304050607", "1d1c18191a1b101112131415161708090a0b0c0d0e0f0001020304050607",
        "1e1a1b1c1d12131415161718190a0b0c0d0e0f101102030405060708090100"
    ).map { h -> ByteArray(h.length / 2) { h.substring(2 * it, 2 * it + 2).toInt(16).toByte() } }.toTypedArray()

    /** Çözücü durumu: kaynak / hedef konumu ve son okunan eşleşme. */
    private class Dec(val src: ByteArray, var sp: Int, val end: Int, val out: ByteArray) {
        var dp = 0
        var matchOff = 0; var matchLen = 0; var tail = 0     // tail: eşleşmenin son baytı (alt 3 bit = değişmez sayısı)

        fun u8(): Int = if (sp < src.size) src[sp++].toInt() and 0xFF else throw IndexOutOfBoundsException("LZ2007")
        val done get() = sp >= end

        /** Değişmez blok: n bayt, 2007 bayt sırasıyla. */
        fun literals(n: Int) {
            if (dp + n > out.size || sp + n > end) throw IllegalStateException(Tr("LZ2007 taşma"))
            var left = n
            while (left >= 32) {
                for (q in 3 downTo 0) { System.arraycopy(src, sp + 8 * q, out, dp, 8); dp += 8 }
                sp += 32; left -= 32
            }
            if (left > 0) { val ord = LIT_ORDER[left]; for (k in 0 until left) out[dp++] = src[sp + ord[k]]; sp += left }
        }

        /** İşlem koduna göre değişmez blok uzunluğu (0x00–0x0F: 8 + kod; 0x0F'de ek baytlar). */
        fun literalRun(op: Int): Int {
            var n = op + 8
            if (n == 0x17) {
                val b = u8(); n += b
                if (b == 0xFF) { var w: Int; do { w = u8() or (u8() shl 8); n += w } while (w == 0xFFFF) }
            }
            return n
        }

        /** Eşleşme kodunu çözer: [matchOff], [matchLen], [tail]. Üst dört bit kodun biçimini belirler. */
        fun match(op: Int) {
            val hi = op ushr 4
            when {
                hi >= 3 -> {               // kısa: uzunluk üst dört bitte
                    tail = u8(); matchLen = hi; matchOff = (op and 0x0F) + ((tail and 0xF8) shl 1) + 1
                }
                hi == 2 -> {               // uzun uzaklık (16 bit)
                    matchOff = u8() or (u8() shl 8); matchLen = op and 7
                    if (op and 8 == 0) { tail = u8(); matchLen += tail and 0xF8 }
                    else { matchOff += 1; val mid = u8(); tail = u8(); matchLen = ((tail and 0xF8) shl 8) + matchLen + (mid shl 3) + 0x100 }
                }
                hi == 1 -> {               // orta: 3–18 bayt
                    val lo = u8(); tail = u8(); matchLen = (op and 0x0F) + 3; matchOff = lo + ((tail and 0xF8) shl 5) + 1
                }
                else -> {                  // uzun: 19 bayt ve üstü
                    val lo = u8(); tail = u8()
                    matchLen = (op and 0x0F) + 0x13 + ((tail ushr 3) and 0x10); matchOff = lo + ((tail and 0x78) shl 5) + 1
                }
            }
        }

        fun copyBack() {
            if (dp + matchLen > out.size) throw IllegalStateException(Tr("LZ2007 taşma"))
            if (matchOff > dp) throw IllegalStateException(Tr("LZ2007 geri başvuru"))
            var s = dp - matchOff
            repeat(matchLen) { out[dp++] = out[s++] }
        }
    }

    fun decompress(src: ByteArray, start: Int, srcSize: Int, dstSize: Int): ByteArray {
        val d = Dec(src, start, minOf(src.size, start + srcSize), ByteArray(dstSize))
        var op = d.u8()
        // akışın başında 0x2X: iki bayt atlanır, ilk değişmez blok boyu sonraki baytın alt üç bitinde
        var lit = 0
        if (op and 0xF0 == 0x20) { d.sp += 2; lit = d.u8() and 7; if (lit == 0) throw IllegalStateException(Tr("LZ2007 sıfır uzunluk")) }
        while (!d.done) {
            d.literals(if (lit != 0) lit else d.literalRun(op))
            lit = 0
            if (d.done) break
            op = d.u8(); d.match(op)
            while (true) {
                d.copyBack()
                lit = d.tail and 7
                if (lit != 0 || d.done) break
                op = d.u8()
                if (op ushr 4 == 0) break                 // yeni değişmez blok (uzunluk bu koddan)
                if (op ushr 4 == 0x0F) op = op and 0x0F   // 0xFx: uzun eşleşme biçimi
                d.match(op)
            }
        }
        lastLen = d.dp
        return d.out
    }
}
