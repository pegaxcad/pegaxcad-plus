package com.pega.sahacad

import android.graphics.Canvas
import android.graphics.Paint
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.nio.channels.FileChannel

/**
 * Java yığını dışı bellek (büyük çizim motoru, 3a): geçici dosyaya eşlenmiş (mmap) tamponlar.
 * Eşleme açık kaldıkça dosya yeri ayrılı kalır; dosya hemen silinir, tampon bırakılınca yer kendiliğinden boşalır.
 * Disk yetmezse ya da [DxfParser.tempDir] yoksa null döner (çağıran yığında devam eder).
 */
internal object OffHeap {
    /** Telefonda bırakılacak en az boş yer. */
    private const val DISK_MARGIN = 512L shl 20
    /** Test: çizim bu kadar bayt parça biriktirince yığın dışına geçilir (−1: otomatik). */
    @Volatile var minBytes = -1L

    fun threshold(): Long = if (minBytes >= 0) minBytes else minOf(48L shl 20, Runtime.getRuntime().maxMemory() / 16)

    fun map(bytes: Long): ByteBuffer? {
        val d = DxfParser.tempDir ?: return null
        return try {
            if (d.usableSpace < bytes + DISK_MARGIN) return null
            val f = File.createTempFile("seg", ".map", d)
            try {
                RandomAccessFile(f, "rw").use { it.channel.map(FileChannel.MapMode.READ_WRITE, 0, bytes) }.order(ByteOrder.nativeOrder())
            } finally { f.delete() }
        } catch (_: Throwable) { null }
    }

    /** Küçük float sayfaları büyük eşlenmiş parçalardan dağıtır. */
    class Pool(private val chunk: Int = 32 shl 20) {
        private var cur: ByteBuffer? = null
        private var failed = false
        fun floats(n: Int): FloatBuffer? {
            if (failed) return null
            val bytes = n * 4
            var c = cur
            if (c == null || c.remaining() < bytes) {
                c = map(maxOf(chunk, bytes).toLong()) ?: run { failed = true; return null }
                cur = c
            }
            val s = c.slice().order(ByteOrder.nativeOrder()); s.limit(bytes)
            c.position(c.position() + bytes)
            return s.asFloatBuffer()
        }
    }
}

/**
 * Bir kovanın çizgi parçaları (x1,y1,x2,y2…). Küçük çizimde düz [FloatArray] (eskisi gibi);
 * çok büyük çizimde yığın dışı eşlenmiş tampon. Çizim, yükleme ve sorgular bu sınıf üzerinden.
 */
class Segs private constructor(private val a: FloatArray?, private val fb: FloatBuffer?, val size: Int) {
    constructor(a: FloatArray) : this(a, null, a.size)

    /** Yığındaki dizi (yığın dışıysa null). */
    val array: FloatArray? get() = a
    val offHeap: Boolean get() = a == null

    operator fun get(i: Int): Float = if (a != null) a[i] else fb!!.get(i)
    internal operator fun set(i: Int, v: Float) { if (a != null) a[i] = v else fb!!.put(i, v) }
    fun isEmpty() = size == 0

    /** [off]'tan [n] değeri [dst]'ye kopyalar. */
    fun copyTo(off: Int, dst: FloatArray, dOff: Int, n: Int) {
        if (a != null) System.arraycopy(a, off, dst, dOff, n)
        else { val d = fb!!.duplicate(); d.position(off); d.get(dst, dOff, n) }
    }

    /** [off]..[off]+[n] aralığını tampona (doğrudan, yerel sırada) görünüm olarak verir; yalnız yığın dışında. */
    fun bufferView(off: Int, n: Int): FloatBuffer? {
        val b = fb ?: return null
        val d = b.duplicate(); d.limit(off + n); d.position(off); return d.slice()
    }

    /**
     * Aralığı dizi parçaları halinde verir: yığındaysa tek çağrı (kopyasız), değilse 64 K'lık ortak bir tampona
     * kopyalanarak (parça sınırı 4'ün katı: çizgi ve üçgen bölünmez).
     */
    inline fun chunks(off: Int, n: Int, f: (FloatArray, Int, Int) -> Unit) {
        val arr = array
        if (arr != null) { f(arr, off, n); return }
        val sc = scratch.get()!!
        var o = 0
        while (o < n) { val m = minOf(sc.size, n - o); copyTo(off + o, sc, 0, m); f(sc, 0, m); o += m }
    }

    fun drawLines(c: Canvas, off: Int, n: Int, p: Paint) = chunks(off, n) { arr, o, m -> c.drawLines(arr, o, m, p) }

    fun toFloatArray(): FloatArray = a?.copyOf() ?: FloatArray(size).also { copyTo(0, it, 0, size) }

    /** [java.util.Arrays.hashCode] ile aynı (testler). */
    fun contentHashCode(): Int {
        if (a != null) return a.contentHashCode()
        var h = 1; for (i in 0 until size) h = 31 * h + java.lang.Float.floatToIntBits(fb!!.get(i)); return h
    }

    companion object {
        @PublishedApi internal val scratch: ThreadLocal<FloatArray> = ThreadLocal.withInitial { FloatArray(65520) }   // 4'ün ve 6'nın katı: çizgi ve üçgen bölünmez
        val EMPTY = Segs(FloatArray(0))
        /** [n] değerlik yer: [offHeap] istenmişse ve disk uygunsa eşlenmiş, değilse dizi. */
        internal fun alloc(n: Int, offHeap: Boolean): Segs {
            if (offHeap && n >= 1 shl 16) OffHeap.map(n * 4L)?.let { return Segs(null, it.asFloatBuffer(), n) }
            return Segs(FloatArray(n))
        }
    }
}
