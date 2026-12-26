package com.pega.sahacad

/**
 * İki çözümlenmiş çizimi birleştirir (asıl çizim + işin yüzeyleri). Yüzey değişince büyük çizimi yeniden
 * okumak yerine yalnızca küçük yüzey çizimi okunup eklenir. Aynı adlı katmanlar birleşir; ek çizimin
 * parçaları asıl çizimin başlangıç noktasına göre yerelleştirilir.
 */
object DrawingMerge {
    fun merge(a: DxfDrawing, b: DxfDrawing): DxfDrawing {
        if (b.isEmpty && b.tin == null) return a
        if (a.isEmpty && a.tin == null && a.texts.isEmpty()) return b
        // katman eşlemesi
        val layers = ArrayList<DxfLayer>(a.layers.size + b.layers.size)
        val byName = HashMap<String, Int>()
        for ((i, l) in a.layers.withIndex()) { val c = DxfLayer(l.name, l.color, l.visible); c.count = l.count; layers.add(c); byName.putIfAbsent(l.name.uppercase(), i) }
        val map = IntArray(b.layers.size) { i ->
            val l = b.layers[i]
            byName[l.name.uppercase()]?.also { layers[it].count += l.count } ?: run {
                val c = DxfLayer(l.name, l.color, l.visible); c.count = l.count; layers.add(c); byName[l.name.uppercase()] = layers.size - 1; layers.size - 1 }
        }
        fun ml(i: Int) = if (i in map.indices) map[i] else i
        val dx = (b.originX - a.originX).toFloat(); val dy = (b.originY - a.originY).toFloat()
        val nBlk = a.blockRefs.size
        val buckets = ArrayList<DxfBucket>(a.buckets.size + b.buckets.size)
        buckets.addAll(a.buckets)
        val base = a.segCount
        for (k in b.buckets) {
            val s = k.segs.toFloatArray(); var j = 0
            while (j < s.size) { s[j] += dx; s[j + 1] += dy; s[j + 2] += dx; s[j + 3] += dy; j += 4 }
            val cb = k.chunkBox.copyOf(); j = 0
            while (j < cb.size) { cb[j] += dx; cb[j + 1] += dy; cb[j + 2] += dx; cb[j + 3] += dy; j += 4 }
            val g = k.grp.map { v -> if (v >= 0) v + nBlk else v }
            buckets.add(DxfBucket(ml(k.layer), k.color, Segs(s), k.flags, k.first + base, g, k.chunkStart, k.chunkCount, cb, lw = k.lw))
        }
        val texts = ArrayList<DxfText>(a.texts.size + b.texts.size); texts.addAll(a.texts)
        for (t in b.texts) texts.add(DxfText(t.x, t.y, t.height, t.rotDeg, t.text, t.color, ml(t.layer), t.hAlign, t.vAlign, t.widthFactor, t.obliqueDeg,
            t.mtext, t.wrapWidth, t.lineSpacing, t.fitWidth, t.paraFirst, t.paraLeft, t.paraAlign, t.paraHeight, t.serif, t.paraColor))
        val na = a.points.size / 2; val nb = b.points.size / 2
        val points = a.points + b.points
        val pointLayers = a.pointLayers + IntArray(b.pointLayers.size) { ml(b.pointLayers[it]) }
        val centers = a.centers + b.centers
        val centerLayers = a.centerLayers + IntArray(b.centerLayers.size) { ml(b.centerLayers[it]) }
        fun names(x: Array<String?>, n: Int) = if (x.size == n) x else Array(n) { x.getOrNull(it) }
        val anyNames = a.pointNames.isNotEmpty() || b.pointNames.isNotEmpty()
        val pointNames = if (anyNames) names(a.pointNames, na) + names(b.pointNames, nb) else emptyArray()
        val anyCodes = a.pointCodes.isNotEmpty() || b.pointCodes.isNotEmpty()
        val pointCodes = if (anyCodes) names(a.pointCodes, na) + names(b.pointCodes, nb) else emptyArray()
        fun zs(x: FloatArray, n: Int) = if (x.size == n) x else FloatArray(n) { x.getOrElse(it) { Float.NaN } }
        val pointZ = if (a.pointZ.isNotEmpty() || b.pointZ.isNotEmpty()) zs(a.pointZ, na) + zs(b.pointZ, nb) else FloatArray(0)
        val fills = ArrayList<DxfFill>(a.fills.size + b.fills.size); fills.addAll(a.fills)
        for (f in b.fills) { val t = f.tris.toFloatArray(); var j = 0; while (j < t.size) { t[j] += dx; t[j + 1] += dy; j += 2 }; fills.add(DxfFill(ml(f.layer), f.color, f.solid, Segs(t)).also { it.keep = f.keep }) }
        val blocks = ArrayList<DxfBlockRef>(a.blockRefs); for (r in b.blockRefs) blocks.add(DxfBlockRef(r.name, ml(r.layer), r.x, r.y, r.rotDeg, r.sx, r.sy, r.clipped).also {
            it.x0 = r.x0; it.y0 = r.y0; it.x1 = r.x1; it.y1 = r.y1; it.segs = r.segs })
        val tin = mergeTin(a.tin, b.tin, map)
        fun mn(p: Double, q: Double) = if (p.isNaN()) q else if (q.isNaN()) p else minOf(p, q)
        fun mx(p: Double, q: Double) = if (p.isNaN()) q else if (q.isNaN()) p else maxOf(p, q)
        val ae = a.isEmpty; val be = b.isEmpty
        val minX = if (ae) b.minX else if (be) a.minX else mn(a.minX, b.minX)
        val minY = if (ae) b.minY else if (be) a.minY else mn(a.minY, b.minY)
        val maxX = if (ae) b.maxX else if (be) a.maxX else mx(a.maxX, b.maxX)
        val maxY = if (ae) b.maxY else if (be) a.maxY else mx(a.maxY, b.maxY)
        return DxfDrawing(a.originX, a.originY, minX, minY, maxX, maxY, layers, buckets, texts, points, pointLayers, centers, centerLayers,
            a.entityCount + b.entityCount, fills, pointNames, pointCodes, pointZ, tin, blocks).also { it.hasEnt = a.hasEnt }
    }

    private fun mergeTin(a: TinModel?, b: TinModel?, map: IntArray): TinModel? {
        if (b == null) return a
        val lay = IntArray(b.triLayer.size) { val l = b.triLayer[it]; if (l in map.indices) map[l] else l }
        if (a == null) return TinModel.restore(b.originX, b.originY, b.vx, b.vy, b.vz, b.tri, lay)
        val dx = b.originX - a.originX; val dy = b.originY - a.originY
        val nv = a.vertexCount
        val vx = a.vx + DoubleArray(b.vertexCount) { b.vx[it] + dx }
        val vy = a.vy + DoubleArray(b.vertexCount) { b.vy[it] + dy }
        val vz = a.vz + b.vz
        val tri = a.tri + IntArray(b.tri.size) { b.tri[it] + nv }
        return TinModel.restore(a.originX, a.originY, vx, vy, vz, tri, a.triLayer + lay)
    }
}
