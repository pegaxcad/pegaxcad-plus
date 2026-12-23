package com.pega.sahacad

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Çözümlenmiş çizimin ikili önbelleği: çizgi kovaları, yazılar, noktalar, dolgular, arazi modeli, bloklar.
 * Aynı çizim yeniden açılınca DWG/DXF hiç okunmaz (büyük çizimde saniyeler yerine onda bir saniye).
 * Biçim sürümlüdür; uyuşmazsa ya da bozuksa null döner ve çizim baştan okunur.
 */
object DrawingCache {
    private const val MAGIC = 0x50584331      // "PXC1"
    private const val VERSION = 8

    fun write(d: DxfDrawing, f: File) {
        val tmp = File(f.parentFile, f.name + ".tmp")
        DataOutputStream(BufferedOutputStream(FileOutputStream(tmp), 1 shl 16)).use { o ->
            o.writeInt(MAGIC); o.writeInt(VERSION)
            o.writeDouble(d.originX); o.writeDouble(d.originY); o.writeDouble(d.minX); o.writeDouble(d.minY); o.writeDouble(d.maxX); o.writeDouble(d.maxY)
            o.writeInt(d.entityCount)
            o.writeInt(d.layers.size)
            for (l in d.layers) { o.writeUTF(l.name); o.writeInt(l.color); o.writeBoolean(l.visible); o.writeInt(l.count); o.writeInt(l.lw) }
            o.writeInt(d.buckets.size)
            for (b in d.buckets) {
                o.writeInt(b.layer); o.writeInt(b.color); o.writeInt(b.first); o.writeInt(b.lw)
                segs(o, b.segs); bytes(o, b.flags); ints(o, b.grp.start); ints(o, b.grp.value); o.writeInt(b.grp.size); ints(o, b.ent.start); ints(o, b.ent.value); o.writeInt(b.ent.size); ints(o, b.chunkStart); ints(o, b.chunkCount); floats(o, b.chunkBox)
            }
            o.writeInt(d.texts.size)
            for (t in d.texts) {
                o.writeDouble(t.x); o.writeDouble(t.y); o.writeDouble(t.height); o.writeDouble(t.rotDeg); str(o, t.text); o.writeInt(t.color); o.writeInt(t.layer)
                o.writeInt(t.hAlign); o.writeInt(t.vAlign); o.writeDouble(t.widthFactor); o.writeDouble(t.obliqueDeg); o.writeBoolean(t.mtext); o.writeDouble(t.wrapWidth)
                o.writeDouble(t.lineSpacing); o.writeDouble(t.fitWidth)
                dblsN(o, t.paraFirst); dblsN(o, t.paraLeft); intsN(o, t.paraAlign); dblsN(o, t.paraHeight); o.writeBoolean(t.serif); intsN(o, t.paraColor); o.writeInt(t.ent)
            }
            doubles(o, d.points); ints(o, d.pointLayers); doubles(o, d.centers); ints(o, d.centerLayers)
            o.writeInt(d.fills.size)
            for (fl in d.fills) { o.writeInt(fl.layer); o.writeInt(fl.color); o.writeBoolean(fl.solid); o.writeBoolean(fl.keep); segs(o, fl.tris); ints(o, fl.ent.start); ints(o, fl.ent.value); o.writeInt(fl.ent.size) }
            o.writeInt(d.pointNames.size); for (s in d.pointNames) strN(o, s)
            o.writeInt(d.pointCodes.size); for (s in d.pointCodes) strN(o, s)
            floats(o, d.pointZ)
            val t = d.tin
            o.writeBoolean(t != null)
            if (t != null) { o.writeDouble(t.originX); o.writeDouble(t.originY); doubles(o, t.vx); doubles(o, t.vy); doubles(o, t.vz); ints(o, t.tri); ints(o, t.triLayer) }
            o.writeInt(d.blockRefs.size)
            for (r in d.blockRefs) {
                o.writeUTF(r.name); o.writeInt(r.layer); o.writeDouble(r.x); o.writeDouble(r.y); o.writeDouble(r.rotDeg); o.writeDouble(r.sx); o.writeDouble(r.sy)
                o.writeBoolean(r.clipped); o.writeDouble(r.x0); o.writeDouble(r.y0); o.writeDouble(r.x1); o.writeDouble(r.y1); o.writeInt(r.segs)
            }
            o.writeBoolean(d.hasEnt)
            o.writeInt(MAGIC)
        }
        f.delete(); tmp.renameTo(f)
    }

    fun read(f: File): DxfDrawing? = try {
        DataInputStream(BufferedInputStream(FileInputStream(f), 1 shl 16)).use { i ->
            if (i.readInt() != MAGIC || i.readInt() != VERSION) return null
            val ox = i.readDouble(); val oy = i.readDouble(); val x0 = i.readDouble(); val y0 = i.readDouble(); val x1 = i.readDouble(); val y1 = i.readDouble()
            val ec = i.readInt()
            val layers = List(i.readInt()) { DxfLayer(i.readUTF(), i.readInt(), i.readBoolean()).also { it.count = i.readInt(); it.lw = i.readInt() } }
            val buckets = List(i.readInt()) {
                val l = i.readInt(); val c = i.readInt(); val first = i.readInt(); val lw = i.readInt()
                val sg = rsegs(i); val fb = rbytes(i); val gr = GroupRuns(rints(i), rints(i), i.readInt()); val en = GroupRuns(rints(i), rints(i), i.readInt())
                DxfBucket(l, c, sg, fb, first, gr, rints(i), rints(i), rfloats(i), en, lw)
            }
            val texts = List(i.readInt()) {
                DxfText(i.readDouble(), i.readDouble(), i.readDouble(), i.readDouble(), rstr(i), i.readInt(), i.readInt(),
                    i.readInt(), i.readInt(), i.readDouble(), i.readDouble(), i.readBoolean(), i.readDouble(), i.readDouble(), i.readDouble(),
                    rdblsN(i), rdblsN(i), rintsN(i), rdblsN(i), i.readBoolean(), rintsN(i)).also { it.ent = i.readInt() }
            }
            val pts = rdoubles(i); val pl = rints(i); val cen = rdoubles(i); val cl = rints(i)
            val fills = List(i.readInt()) { val la = i.readInt(); val co = i.readInt(); val so = i.readBoolean(); val kp = i.readBoolean()
                DxfFill(la, co, so, rsegs(i), GroupRuns(rints(i), rints(i), i.readInt())).also { it.keep = kp } }
            val names = Array(i.readInt()) { rstrN(i) }
            val codes = Array(i.readInt()) { rstrN(i) }
            val pz = rfloats(i)
            val tin = if (i.readBoolean()) TinModel.restore(i.readDouble(), i.readDouble(), rdoubles(i), rdoubles(i), rdoubles(i), rints(i), rints(i)) else null
            val refs = List(i.readInt()) {
                DxfBlockRef(i.readUTF(), i.readInt(), i.readDouble(), i.readDouble(), i.readDouble(), i.readDouble(), i.readDouble(), i.readBoolean()).also {
                    it.x0 = i.readDouble(); it.y0 = i.readDouble(); it.x1 = i.readDouble(); it.y1 = i.readDouble(); it.segs = i.readInt() }
            }
            val he = i.readBoolean()
            if (i.readInt() != MAGIC) return null
            DxfDrawing(ox, oy, x0, y0, x1, y1, layers, buckets, texts, pts, pl, cen, cl, ec, fills, names, codes, pz, tin, refs).also { it.hasEnt = he }
        }
    } catch (_: Throwable) { null }

    // ---------------------------------------------------------------- toplu diziler (ByteBuffer ile hızlı)
    private val buf = ThreadLocal.withInitial { ByteBuffer.allocate(1 shl 16).order(ByteOrder.BIG_ENDIAN) }

    private fun floats(o: DataOutputStream, a: FloatArray) {
        o.writeInt(a.size); val b = buf.get(); var k = 0
        while (k < a.size) { b.clear(); val n = minOf(a.size - k, b.capacity() / 4); b.asFloatBuffer().put(a, k, n); o.write(b.array(), 0, n * 4); k += n }
    }
    /** Parçalar: yığın dışındaysa parça parça yazılır; büyükse yine yığın dışına okunur (3a). */
    private fun segs(o: DataOutputStream, s: Segs) {
        val a = s.array; if (a != null) { floats(o, a); return }
        o.writeInt(s.size); val b = buf.get(); val tmp = FloatArray(b.capacity() / 4); var k = 0
        while (k < s.size) { b.clear(); val n = minOf(s.size - k, tmp.size); s.copyTo(k, tmp, 0, n); b.asFloatBuffer().put(tmp, 0, n); o.write(b.array(), 0, n * 4); k += n }
    }
    private fun rsegs(i: DataInputStream): Segs {
        val n = i.readInt()
        val big = DxfParser.offHeapSegs && 4L * n > OffHeap.threshold() / 4
        val sg = Segs.alloc(n, big)
        val b = buf.get(); val tmp = FloatArray(b.capacity() / 4); var k = 0
        val arr = sg.array
        while (k < n) { val m = minOf(n - k, tmp.size); i.readFully(b.array(), 0, m * 4); b.clear()
            if (arr != null) b.asFloatBuffer().get(arr, k, m) else { b.asFloatBuffer().get(tmp, 0, m); for (q in 0 until m) sg[k + q] = tmp[q] }
            k += m }
        return sg
    }
    private fun rfloats(i: DataInputStream): FloatArray {
        val n = i.readInt(); val a = FloatArray(n); val b = buf.get(); var k = 0
        while (k < n) { val m = minOf(n - k, b.capacity() / 4); i.readFully(b.array(), 0, m * 4); b.clear(); b.asFloatBuffer().get(a, k, m); k += m }
        return a
    }
    private fun doubles(o: DataOutputStream, a: DoubleArray) {
        o.writeInt(a.size); val b = buf.get(); var k = 0
        while (k < a.size) { b.clear(); val n = minOf(a.size - k, b.capacity() / 8); b.asDoubleBuffer().put(a, k, n); o.write(b.array(), 0, n * 8); k += n }
    }
    private fun rdoubles(i: DataInputStream): DoubleArray {
        val n = i.readInt(); val a = DoubleArray(n); val b = buf.get(); var k = 0
        while (k < n) { val m = minOf(n - k, b.capacity() / 8); i.readFully(b.array(), 0, m * 8); b.clear(); b.asDoubleBuffer().get(a, k, m); k += m }
        return a
    }
    private fun ints(o: DataOutputStream, a: IntArray) {
        o.writeInt(a.size); val b = buf.get(); var k = 0
        while (k < a.size) { b.clear(); val n = minOf(a.size - k, b.capacity() / 4); b.asIntBuffer().put(a, k, n); o.write(b.array(), 0, n * 4); k += n }
    }
    private fun rints(i: DataInputStream): IntArray {
        val n = i.readInt(); val a = IntArray(n); val b = buf.get(); var k = 0
        while (k < n) { val m = minOf(n - k, b.capacity() / 4); i.readFully(b.array(), 0, m * 4); b.clear(); b.asIntBuffer().get(a, k, m); k += m }
        return a
    }
    private fun bytes(o: DataOutputStream, a: ByteArray) { o.writeInt(a.size); o.write(a) }
    private fun rbytes(i: DataInputStream): ByteArray { val a = ByteArray(i.readInt()); i.readFully(a); return a }
    private fun dblsN(o: DataOutputStream, a: DoubleArray?) { o.writeBoolean(a != null); if (a != null) doubles(o, a) }
    private fun rdblsN(i: DataInputStream) = if (i.readBoolean()) rdoubles(i) else null
    private fun intsN(o: DataOutputStream, a: IntArray?) { o.writeBoolean(a != null); if (a != null) ints(o, a) }
    private fun rintsN(i: DataInputStream) = if (i.readBoolean()) rints(i) else null
    /** writeUTF 64 KB ile sınırlı: uzun yazılar için bayt dizisi. */
    private fun str(o: DataOutputStream, s: String) { val b = s.toByteArray(Charsets.UTF_8); o.writeInt(b.size); o.write(b) }
    private fun rstr(i: DataInputStream): String { val b = ByteArray(i.readInt()); i.readFully(b); return String(b, Charsets.UTF_8) }
    private fun strN(o: DataOutputStream, s: String?) { o.writeBoolean(s != null); if (s != null) str(o, s) }
    private fun rstrN(i: DataInputStream) = if (i.readBoolean()) rstr(i) else null
}
