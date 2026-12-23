package com.pega.sahacad

import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.channels.FileChannel

/**
 * Blok tanımı kayıtları için sıkıştırılmış depo (büyük çizim motoru, 3b).
 *
 * Kayıtlar sırayla bayt dizisine yazılır; okurken yeniden [Rec] olarak kurulur (aynı içerik, aynı sıra).
 * [DxfParser.tempDir] verilmişse sayfalar geçici dosyaya eşlenir (mmap): Java yığınına sayılmaz.
 * Verilmemişse ya da disk yetmezse sayfalar yığında tutulur (yine nesne başına ~3 kat küçük).
 */
internal class RecArena {
    private companion object {
        const val MAP_PAGE = 32 shl 20
        const val HEAP_PAGE = 1 shl 20
        const val SHIFT = 32
        /** Diskte bırakılacak en az boş yer (telefonun kendisi için). */
        const val DISK_MARGIN = 512L shl 20
    }

    private val pages = ArrayList<ByteBuffer>()
    private val readers = ArrayList<ByteBuffer>()
    private var cur: ByteBuffer? = null
    private var file: RandomAccessFile? = null
    private var dir: File? = DxfParser.tempDir
    private var filePos = 0L
    /** Kayıt başlangıçları: (sayfa << 32) | konum */
    private var offs = LongArray(1024)
    var size = 0; private set
    /** Bellek dışına (dosyaya) yazılan bayt; sınama ve ölçüm için. */
    var mappedBytes = 0L; private set
    var heapBytes = 0L; private set

    private val types = ArrayList<String>()
    private val typeIds = HashMap<String, Int>()

    private var buf = ByteArray(4096); private var n = 0

    private fun ensure(k: Int) { if (n + k > buf.size) buf = buf.copyOf(maxOf(buf.size * 2, n + k)) }
    private fun varint(v0: Int) {
        ensure(5); var v = v0
        while (v and 0x7F.inv() != 0) { buf[n++] = ((v and 0x7F) or 0x80).toByte(); v = v ushr 7 }
        buf[n++] = v.toByte()
    }
    private fun long8(v: Long) {
        ensure(8); for (i in 0 until 8) buf[n++] = (v ushr (8 * i)).toByte()
    }

    fun add(r: Rec) {
        n = 4  // uzunluk sonra
        val tid = typeIds.getOrPut(r.type) { types.add(r.type); types.size - 1 }
        varint(tid)
        val c = r.codes; varint(c.size)
        val anyNum = r.nv != null
        ensure(1); buf[n++] = if (anyNum) 1 else 0
        for (k in c.indices) {
            val zz = (c[k] shl 1) xor (c[k] shr 31)
            val s = r.vals.raw(k)
            if (s == null) { varint(zz * 4 + 1); long8(java.lang.Double.doubleToRawLongBits(r.nv!![k])); continue }
            var latin = true
            for (ch in s) if (ch.code > 0xFF) { latin = false; break }
            if (latin) {
                varint(zz * 4 + 2); varint(s.length); ensure(s.length)
                for (ch in s) buf[n++] = ch.code.toByte()
            } else {
                varint(zz * 4 + 3); varint(s.length); ensure(2 * s.length)
                for (ch in s) { buf[n++] = ch.code.toByte(); buf[n++] = (ch.code ushr 8).toByte() }
            }
        }
        val len = n
        buf[0] = len.toByte(); buf[1] = (len ushr 8).toByte(); buf[2] = (len ushr 16).toByte(); buf[3] = (len ushr 24).toByte()
        var p = cur
        if (p == null || p.remaining() < len) { p = newPage(len); cur = p }
        val off = (pages.size - 1).toLong() shl SHIFT or p.position().toLong()
        p.put(buf, 0, len)
        if (size == offs.size) offs = offs.copyOf(size * 2)
        offs[size++] = off
    }

    private fun newPage(need: Int): ByteBuffer {
        var pg: ByteBuffer? = null
        val d = dir
        if (d != null) try {
            val sz = maxOf(MAP_PAGE, need)
            if (d.usableSpace < sz + DISK_MARGIN) throw java.io.IOException("disk")
            val f = file ?: run {
                val tf = File.createTempFile("blk", ".arena", d)
                RandomAccessFile(tf, "rw").also { tf.delete() }   // eşleme açık kaldıkça yer ayrılı; kapanınca kendiliğinden silinir
            }.also { file = it }
            pg = f.channel.map(FileChannel.MapMode.READ_WRITE, filePos, sz.toLong())
            filePos += sz; mappedBytes += sz
        } catch (_: Throwable) { dir = null }
        if (pg == null) { val sz = maxOf(HEAP_PAGE, need); pg = ByteBuffer.wrap(ByteArray(sz)); heapBytes += sz }
        pages.add(pg); readers.add(pg.duplicate())
        return pg
    }

    private var rb = ByteArray(4096)

    operator fun get(i: Int): Rec {
        val off = offs[i]
        val rd = readers[(off ushr SHIFT).toInt()]
        val pos = (off and 0xFFFFFFFFL).toInt()
        val len = (rd.get(pos).toInt() and 0xFF) or ((rd.get(pos + 1).toInt() and 0xFF) shl 8) or
            ((rd.get(pos + 2).toInt() and 0xFF) shl 16) or ((rd.get(pos + 3).toInt() and 0xFF) shl 24)
        if (len > rb.size) rb = ByteArray(maxOf(len, rb.size * 2))
        rd.position(pos); rd.get(rb, 0, len)
        val b = rb
        var q = 4
        fun vi(): Int {
            var r = 0; var sh = 0
            while (true) { val x = b[q++].toInt(); r = r or ((x and 0x7F) shl sh); if (x and 0x80 == 0) return r; sh += 7 }
        }
        val type = types[vi()]
        val cnt = vi()
        val anyNum = b[q++].toInt() != 0
        val codes = IntArray(cnt); val sv = arrayOfNulls<String>(cnt)
        val nv = if (anyNum) DoubleArray(cnt) else null
        for (k in 0 until cnt) {
            val t = vi(); val kind = t and 3; val zz = t ushr 2
            codes[k] = (zz ushr 1) xor -(zz and 1)
            when (kind) {
                1 -> { var v = 0L; for (j in 0 until 8) v = v or ((b[q + j].toLong() and 0xFF) shl (8 * j)); q += 8
                    nv!![k] = java.lang.Double.longBitsToDouble(v) }
                2 -> { val l = vi(); sv[k] = String(b, q, l, Charsets.ISO_8859_1); q += l }
                else -> { val l = vi(); val ch = CharArray(l) { j -> ((b[q + 2 * j].toInt() and 0xFF) or ((b[q + 2 * j + 1].toInt() and 0xFF) shl 8)).toChar() }
                    q += 2 * l; sv[k] = String(ch) }
            }
        }
        return Rec(type, codes, sv, nv)
    }

    /** [from]'dan başlayan [count] kaydın liste görünümü (son okunan önbellekte: aynı kayda art arda erişim ucuz). */
    fun view(from: Int, count: () -> Int): List<Rec> = object : AbstractList<Rec>() {
        private var li = -1; private var lr: Rec? = null
        override val size get() = count()
        override fun get(index: Int): Rec {
            if (index == li) return lr!!
            val r = this@RecArena[from + index]; li = index; lr = r; return r
        }
    }

    fun close() {
        pages.clear(); readers.clear(); cur = null
        try { file?.close() } catch (_: Throwable) {}
        file = null; offs = LongArray(0); size = 0
    }
}
