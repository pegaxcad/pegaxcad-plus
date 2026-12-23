package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Tesviye (platform / hat + şev) — Android'den bağımsız.
 *
 * Proje şekli ([Shape]) her noktada bir taban kotu ve şeklin dışına olan yatay uzaklığı verir. Şeklin dışında
 * şevler uzaklıkla doğrusal yükselir (kazı, oran 1:mCut = yatay:düşey) ya da alçalır (dolgu, 1:mFill). Arazi
 * kazı şevinin üstündeyse kazı, dolgu şevinin altındaysa dolgu bölgesidir; şev arazi ile buluştuğu yerde biter
 * (topuk/tepe hattı, "daylight"). Köşelerde şev, uzaklığa bağlı olduğundan koni gibi döner (gerçek tesviye gibi).
 *
 * Sonuç yüzeyi: bölge dışındaki arazi köşeleri + bölge sınırı (topuk hattı, araziden) + şekil sınırı (taban
 * kotunda) + şev bölgesinde ızgara noktaları; şekil sınırı ve topuk hattı kırıklık hattı olarak üçgenlenir.
 * Üçgenler katmanlara ayrılır: PLATFORM (ya da YOL), ŞEV_KAZI, ŞEV_DOLGU, ARAZİ.
 */
object Grading {

    interface Shape {
        /** Şeklin dış sınırı (kapalı çokgen x,y…). */
        val outline: DoubleArray
        val label: String
        fun inside(x: Double, y: Double): Boolean
        /** Taban kotu (şekildeki en yakın yerin kotu) ve dışarı uzaklık (içte 0). */
        fun base(x: Double, y: Double, out: DoubleArray)
        /** Sınır noktaları (sıklaştırılmış) ve kotları. */
        fun boundary(step: Double): Pair<DoubleArray, DoubleArray>
        /** Hangi yan: +1 sol, −1 sağ (eksenin çizim yönüne göre); yanı olmayan şekillerde 0. */
        fun side(x: Double, y: Double): Int = 0
    }

    /**
     * Şev kesiti (tek yan, kazı ya da dolgu). Oranlar DÜŞEY : YATAY = 1 : m (m = yatay / düşey).
     * [kind] 0 tek oran, 1 palyeli (her [benchH] m yükseklikte [benchW] m palye, eğim [benchPct] %, [benchIn] içe),
     * 2 özel: [rows] satır satır şev (m, yükseklik) / palye (genişlik, eğim %); son şev satırı araziye kadar sürer.
     * Kazıda uzaklıkla yükselir, dolguda alçalır: [rise] her ikisinde de pozitif büyüklük verir.
     */
    class Slope(val kind: Int = 0, val m: Double = 1.0, val benchH: Double = 6.0, val benchW: Double = 3.0,
                val benchPct: Double = 4.0, val benchIn: Boolean = true, val rows: List<Row> = emptyList()) {
        /** [bench] false: şev (a = m, b = yükseklik) · true: palye (a = genişlik, b = eğim %, [inward] içe). */
        class Row(val bench: Boolean, val a: Double, val b: Double, val inward: Boolean = true)
        private val segW: DoubleArray; private val segH: DoubleArray
        private val repeat: Boolean
        val tailM: Double
        init {
            val w = ArrayList<Double>(); val h = ArrayList<Double>()
            fun bh(width: Double, pct: Double, inward: Boolean) = width * pct / 100.0 * (if (inward) -1 else 1)
            when (kind) {
                1 -> { val mm = safeM(m); w.add(benchH * mm); h.add(benchH); w.add(benchW); h.add(bh(benchW, benchPct, benchIn)); repeat = benchH > 0 && benchW >= 0; tailM = mm }
                2 -> {
                    val last = rows.indexOfLast { !it.bench }
                    for (k in 0 until last) { val r = rows[k]
                        if (r.bench) { w.add(r.a.coerceAtLeast(0.0)); h.add(bh(r.a.coerceAtLeast(0.0), r.b, r.inward)) }
                        else { val hh = r.b.coerceAtLeast(0.0); w.add(hh * safeM(r.a)); h.add(hh) } }
                    tailM = if (last >= 0) safeM(rows[last].a) else 1.5; repeat = false
                }
                else -> { tailM = safeM(m); repeat = false }
            }
            segW = w.toDoubleArray(); segH = h.toDoubleArray()
        }
        private val perW = segW.sum(); private val perH = segH.sum()
        /** Şekil kenarından [d] m yatay uzaklıkta düşey fark (≥ 0 beklenir; palye eğimi küçük ters fark verebilir). */
        fun rise(d: Double): Double {
            if (d <= 0) return 0.0
            var x = d; var z = 0.0
            if (repeat && perW > 1e-9) { val k = kotlin.math.floor(x / perW); z += k * perH; x -= k * perW }
            for (i in segW.indices) {
                if (x <= segW[i]) return z + (if (segW[i] > 1e-12) segH[i] * x / segW[i] else segH[i])
                x -= segW[i]; z += segH[i]
            }
            return z + x / tailM
        }
        /** [dz] m düşey farka ulaşmak için yaklaşık en çok yatay uzaklık (etki alanı için). */
        fun reach(dz: Double): Double {
            if (dz <= 0) return 0.0
            if (repeat && perH > 1e-9) return dz / perH * perW + perW
            return segW.sum() + dz * tailM + segW.sum() * 0.0
        }
        /** Basit gösterim için eşdeğer oran (tek oranda m). */
        val mainM get() = if (kind == 2) tailM else safeM(m)
        val isSimple get() = kind == 0
        fun encode(): String = buildString {
            append(kind).append(';').append(n(m)).append(';').append(n(benchH)).append(';').append(n(benchW)).append(';').append(n(benchPct)).append(';').append(if (benchIn) 1 else 0).append(';')
            append(rows.joinToString("|") { (if (it.bench) "p" else "s") + ":" + n(it.a) + ":" + n(it.b) + ":" + (if (it.inward) 1 else 0) })
        }
        /** Kesit parçaları (yatay, düşey) — çizim için; son eleman araziye kadar giden oran (yatay/düşey = tailM). */
        fun pieces(upTo: Double): List<DoubleArray> {
            val out = ArrayList<DoubleArray>(); var z = 0.0; var guard = 0
            while (guard++ < 200) {
                for (i in segW.indices) { if (z >= upTo) return out; out.add(doubleArrayOf(segW[i], segH[i])); z += segH[i] }
                if (!repeat || perH <= 1e-9) break
            }
            if (z < upTo) out.add(doubleArrayOf((upTo - z) * tailM, upTo - z))
            return out
        }
        companion object {
            fun safeM(m: Double) = if (m.isNaN()) 1.0 else m.coerceIn(0.001, 1000.0)
            private fun n(v: Double) = String.format(java.util.Locale.US, "%.4f", v).trimEnd('0').trimEnd('.')
            fun decode(t: String?, def: Slope): Slope = runCatching {
                val p = t!!.split(';')
                val rows = if (p.size > 6 && p[6].isNotEmpty()) p[6].split('|').map { r -> val q = r.split(':'); Row(q[0] == "p", q[1].toDouble(), q[2].toDouble(), q.getOrNull(3) != "0") } else emptyList()
                Slope(p[0].toInt(), p[1].toDouble(), p[2].toDouble(), p[3].toDouble(), p[4].toDouble(), p[5] == "1", rows)
            }.getOrDefault(def)
        }
    }

    /** Kazı ve dolgu şevleri; [cutR]/[fillR] verilirse sağ yan (hat) için ayrı. */
    class Slopes(val cut: Slope, val fill: Slope, val cutR: Slope? = null, val fillR: Slope? = null) {
        val sided get() = cutR != null || fillR != null
        fun cut(side: Int) = if (side < 0) cutR ?: cut else cut
        fun fill(side: Int) = if (side < 0) fillR ?: fill else fill
        fun cutReach(dz: Double) = max(cut.reach(dz), cutR?.reach(dz) ?: 0.0)
        fun fillReach(dz: Double) = max(fill.reach(dz), fillR?.reach(dz) ?: 0.0)
        fun valid() = listOfNotNull(cut, fill, cutR, fillR).all { it.mainM > 0 }
        companion object { fun simple(mCut: Double, mFill: Double) = Slopes(Slope(0, mCut), Slope(0, mFill)) }
    }

    /** Sabit kotlu platform (kapalı çokgen). */
    class Platform(poly: DoubleArray, val level: Double) : Shape {
        override val outline = if (Geom.area(poly) < 0) reverse(poly) else poly
        override val label = "PLATFORM"
        override fun inside(x: Double, y: Double) = Geom.inPoly(outline, x, y)
        override fun base(x: Double, y: Double, out: DoubleArray) { out[0] = level; out[1] = if (inside(x, y)) 0.0 else Geom.polyDist(outline, x, y) }
        override fun boundary(step: Double): Pair<DoubleArray, DoubleArray> {
            val p = Geom.densify(outline, step, true); return p to DoubleArray(p.size / 2) { level }
        }
    }

    /**
     * Köşe kotlu platform (eğimli / çok kotlu alan): sınır köşelerinin kotları verilir; kenarlarda kot doğrusal,
     * içerisi köşelerden (ve sınırdan) kurulan üçgen modelden. Şevler en yakın sınır noktasının kotundan başlar.
     */
    class PlatformZ(poly: DoubleArray, zs: DoubleArray) : Shape {
        override val outline: DoubleArray
        val zv: DoubleArray
        init {
            if (Geom.area(poly) < 0) { outline = reverse(poly); zv = zs.reversedArray() } else { outline = poly; zv = zs }
        }
        override val label = "PLATFORM"
        private val n = outline.size / 2
        private val inner: TinModel? = run {
            val bp = boundary(max(perimeter() / 400, 0.5))
            val m = bp.first.size / 2
            val br = IntArray(2 * m) { if (it % 2 == 0) it / 2 else (it / 2 + 1) % m }
            SurfaceOps.build("p", DoubleArray(m) { bp.first[2 * it] }, DoubleArray(m) { bp.first[2 * it + 1] }, bp.second, br, outline, 0.0).surf?.toTin()
        }
        private fun perimeter(): Double { var s = 0.0; for (i in 0 until n) { val j = (i + 1) % n; s += hypot(outline[2 * j] - outline[2 * i], outline[2 * j + 1] - outline[2 * i + 1]) }; return s }
        val zMin get() = zv.minOrNull() ?: 0.0
        val zMax get() = zv.maxOrNull() ?: 0.0

        override fun inside(x: Double, y: Double) = Geom.inPoly(outline, x, y)
        /** Sınıra en yakın nokta: uzaklık ve oradaki kot. */
        private fun nearest(x: Double, y: Double, out: DoubleArray) {
            var bd = Double.MAX_VALUE; var bz = zv[0]
            for (i in 0 until n) {
                val j = (i + 1) % n
                val ax = outline[2 * i]; val ay = outline[2 * i + 1]; val dx = outline[2 * j] - ax; val dy = outline[2 * j + 1] - ay
                val l2 = dx * dx + dy * dy
                val t = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
                val d = hypot(x - ax - t * dx, y - ay - t * dy)
                if (d < bd) { bd = d; bz = zv[i] + (zv[j] - zv[i]) * t }
            }
            out[0] = bz; out[1] = bd
        }
        override fun base(x: Double, y: Double, out: DoubleArray) {
            if (inside(x, y)) {
                val z = inner?.zAt(x, y) ?: Double.NaN
                if (!z.isNaN()) { out[0] = z; out[1] = 0.0; return }
                nearest(x, y, out); out[1] = 0.0; return
            }
            nearest(x, y, out)
        }
        override fun boundary(step: Double): Pair<DoubleArray, DoubleArray> {
            val p = ArrayList<Double>(); val z = ArrayList<Double>()
            for (i in 0 until n) {
                val j = (i + 1) % n
                val ax = outline[2 * i]; val ay = outline[2 * i + 1]; val bx = outline[2 * j]; val by = outline[2 * j + 1]
                val k = max(1, ceil(hypot(bx - ax, by - ay) / step).toInt().coerceAtMost(100_000))
                for (q in 0 until k) { val t = q.toDouble() / k; p.add(ax + (bx - ax) * t); p.add(ay + (by - ay) * t); z.add(zv[i] + (zv[j] - zv[i]) * t) }
            }
            return p.toDoubleArray() to z.toDoubleArray()
        }
    }

    /**
     * Hat + şev (yol, kanal, set): eksen çizgisi [line], başta [z0] sonda [z1] kot (eğim istasyona göre doğrusal),
     * sola [wL] sağa [wR] genişlik (eksene göre, ilerleme yönünde). Kesitte yatay.
     */
    class Corridor(val line: DoubleArray, val z0: Double, val z1: Double, val wL: Double, val wR: Double,
                   /** köşe başına kot (boy kesit); verilirse [z0]/[z1] yerine köşeler arasında doğrusal */
                   val profile: DoubleArray? = null) : Shape {
        private val n = line.size / 2
        private val st = DoubleArray(n).also { s -> for (i in 1 until n) s[i] = s[i - 1] + hypot(line[2 * i] - line[2 * i - 2], line[2 * i + 1] - line[2 * i - 1]) }
        val length get() = st[n - 1]
        override val label = "YOL"
        override val outline: DoubleArray = run {
            val left = offset(wL); val right = offset(-wR)
            val out = DoubleArray(left.size + right.size)
            System.arraycopy(right, 0, out, 0, right.size)                        // sağ kenar ileri
            for (i in 0 until left.size / 2) { out[right.size + 2 * i] = left[left.size - 2 - 2 * i]; out[right.size + 2 * i + 1] = left[left.size - 1 - 2 * i] }   // sol kenar geri
            if (Geom.area(out) < 0) reverse(out) else out
        }

        fun zAtStation(s: Double): Double {
            val pr = profile
            if (pr != null && pr.size == n) {
                if (s <= 0) return pr[0]; if (s >= st[n - 1]) return pr[n - 1]
                var i = 1; while (i < n - 1 && st[i] < s) i++
                val l = st[i] - st[i - 1]; return if (l <= 0) pr[i] else pr[i - 1] + (pr[i] - pr[i - 1]) * (s - st[i - 1]) / l
            }
            return if (length <= 0) z0 else z0 + (z1 - z0) * (s / length).coerceIn(0.0, 1.0)
        }

        /** Eksene en yakın nokta: istasyon. */
        fun station(x: Double, y: Double): Double {
            var best = Double.MAX_VALUE; var bs = 0.0
            for (i in 0 until n - 1) {
                val ax = line[2 * i]; val ay = line[2 * i + 1]; val bx = line[2 * i + 2]; val by = line[2 * i + 3]
                val dx = bx - ax; val dy = by - ay; val l2 = dx * dx + dy * dy
                val t = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
                val d = hypot(x - ax - t * dx, y - ay - t * dy)
                if (d < best) { best = d; bs = st[i] + t * sqrt(l2) }
            }
            return bs
        }

        override fun side(x: Double, y: Double): Int {
            var best = Double.MAX_VALUE; var cr = 0.0
            for (i in 0 until n - 1) {
                val ax = line[2 * i]; val ay = line[2 * i + 1]; val dx = line[2 * i + 2] - ax; val dy = line[2 * i + 3] - ay; val l2 = dx * dx + dy * dy
                val t = if (l2 > 0) (((x - ax) * dx + (y - ay) * dy) / l2).coerceIn(0.0, 1.0) else 0.0
                val d = hypot(x - ax - t * dx, y - ay - t * dy)
                if (d < best) { best = d; cr = dx * (y - ay) - dy * (x - ax) }
            }
            return if (cr >= 0) 1 else -1
        }

        /** Ekseni [w] kadar sola (+) / sağa (−) öteler; köşelerde açıortay (sınırlı). */
        private fun offset(w: Double): DoubleArray {
            val out = DoubleArray(2 * n)
            for (i in 0 until n) {
                var nx = 0.0; var ny = 0.0
                if (i > 0) { val dx = line[2 * i] - line[2 * i - 2]; val dy = line[2 * i + 1] - line[2 * i - 1]; val l = hypot(dx, dy).coerceAtLeast(1e-12); nx += -dy / l; ny += dx / l }
                if (i < n - 1) { val dx = line[2 * i + 2] - line[2 * i]; val dy = line[2 * i + 3] - line[2 * i + 1]; val l = hypot(dx, dy).coerceAtLeast(1e-12); nx += -dy / l; ny += dx / l }
                val l = hypot(nx, ny).coerceAtLeast(1e-12); nx /= l; ny /= l
                // açıortay boyu: 1/cos(yarım açı), en çok 3 kat
                var k = 1.0
                if (i > 0 && i < n - 1) {
                    val dx = line[2 * i + 2] - line[2 * i]; val dy = line[2 * i + 3] - line[2 * i + 1]; val ll = hypot(dx, dy).coerceAtLeast(1e-12)
                    val c = (-dy / ll) * nx + (dx / ll) * ny
                    k = (1.0 / c.coerceAtLeast(1.0 / 3))
                }
                out[2 * i] = line[2 * i] + nx * w * k; out[2 * i + 1] = line[2 * i + 1] + ny * w * k
            }
            return out
        }

        override fun inside(x: Double, y: Double) = Geom.inPoly(outline, x, y)
        override fun base(x: Double, y: Double, out: DoubleArray) {
            out[0] = zAtStation(station(x, y)); out[1] = if (inside(x, y)) 0.0 else Geom.polyDist(outline, x, y)
        }
        override fun boundary(step: Double): Pair<DoubleArray, DoubleArray> {
            val p = Geom.densify(outline, step, true)
            return p to DoubleArray(p.size / 2) { zAtStation(station(p[2 * it], p[2 * it + 1])) }
        }
    }

    /** Douglas–Peucker sadeleştirme (x,y…); uçlar korunur. */
    fun simplify(p: DoubleArray, tol: Double): DoubleArray {
        val n = p.size / 2; if (n < 3) return p
        val keep = BooleanArray(n); keep[0] = true; keep[n - 1] = true
        val stack = ArrayList<Int>(); stack.add(0); stack.add(n - 1)
        while (stack.isNotEmpty()) {
            val b = stack.removeAt(stack.size - 1); val a = stack.removeAt(stack.size - 1)
            var best = -1; var bd = tol
            for (i in a + 1 until b) { val d = Geom.segDist(p[2 * i], p[2 * i + 1], p[2 * a], p[2 * a + 1], p[2 * b], p[2 * b + 1]); if (d > bd) { bd = d; best = i } }
            if (best >= 0) { keep[best] = true; stack.add(a); stack.add(best); stack.add(best); stack.add(b) }
        }
        val out = ArrayList<Double>(); for (i in 0 until n) if (keep[i]) { out.add(p[2 * i]); out.add(p[2 * i + 1]) }
        return out.toDoubleArray()
    }

    private fun reverse(p: DoubleArray): DoubleArray { val n = p.size / 2; return DoubleArray(p.size) { i -> p[2 * (n - 1 - i / 2) + i % 2] } }

    class Result(val surf: Surf, val volume: TinAnalysis.Volume, val daylight: List<DoubleArray>, val cell: Double,
                 val platformArea: Double, val cutSlopeArea: Double, val fillSlopeArea: Double, val failedBreaklines: Int)

    /** Bölge fonksiyonu: > 0 bölgede (şekil içi ya da şevin arazi ile kesiştiği yere kadar). */
    private class Field(val g: TinModel, val s: Shape, val sl: Slopes) {
        private val b = DoubleArray(2)
        private fun zc(x: Double, y: Double) = b[0] + (if (sl.sided) sl.cut(s.side(x, y)) else sl.cut).rise(b[1])
        private fun zf(x: Double, y: Double) = b[0] - (if (sl.sided) sl.fill(s.side(x, y)) else sl.fill).rise(b[1])
        fun f(x: Double, y: Double): Double {
            val gz = g.zAt(x, y)
            if (s.inside(x, y)) return 1.0
            if (gz.isNaN()) return -1e9
            s.base(x, y, b)
            val zc = zc(x, y); val zf = zf(x, y)
            return max(gz - zc, zf - gz)
        }
        /** Proje kotu (bölge dışında NaN). */
        fun design(x: Double, y: Double): Double {
            s.base(x, y, b)
            if (b[1] <= 0) return b[0]
            val gz = g.zAt(x, y); if (gz.isNaN()) return Double.NaN
            val zc = zc(x, y); val zf = zf(x, y)
            return when { gz > zc -> zc; gz < zf -> zf; else -> Double.NaN }
        }
    }

    /**
     * Tesviye. [ground] arazi, [mCut]/[mFill] şev oranları (yatay/düşey, ör. 1.0 ve 1.5), [cell] ızgara (m; 0 = otomatik).
     */
    fun grade(ground: TinModel, groundSurf: Surf, shape: Shape, mCut: Double, mFill: Double, cell0: Double, name: String,
              progress: ((Float) -> Unit)? = null): Result = grade(ground, groundSurf, shape, Slopes.simple(mCut, mFill), cell0, name, progress)

    /** Tesviye: şevler [sl] kesitleriyle (tek oran, palyeli, özel; hatta sol / sağ ayrı olabilir). */
    fun grade(ground: TinModel, groundSurf: Surf, shape: Shape, sl: Slopes, cell0: Double, name: String,
              progress: ((Float) -> Unit)? = null): Result {
        val fld = Field(ground, shape, sl)
        // etki alanı: şekil kutusu + en uzun şev
        var sx0 = Double.MAX_VALUE; var sy0 = Double.MAX_VALUE; var sx1 = -Double.MAX_VALUE; var sy1 = -Double.MAX_VALUE
        val o = shape.outline
        for (i in 0 until o.size / 2) { sx0 = min(sx0, o[2 * i]); sx1 = max(sx1, o[2 * i]); sy0 = min(sy0, o[2 * i + 1]); sy1 = max(sy1, o[2 * i + 1]) }
        val bnd = shape.boundary(1e9)
        var zb0 = Double.MAX_VALUE; var zb1 = -Double.MAX_VALUE; for (v in bnd.second) { zb0 = min(zb0, v); zb1 = max(zb1, v) }
        val reach = max(sl.cutReach((ground.maxZ - zb0).coerceAtLeast(0.0)), sl.fillReach((zb1 - ground.minZ).coerceAtLeast(0.0))) * 1.02 + 1.0
        val bx0 = max(sx0 - reach, ground.minX); val bx1 = min(sx1 + reach, ground.maxX)
        val by0 = max(sy0 - reach, ground.minY); val by1 = min(sy1 + reach, ground.maxY)
        val area = max((bx1 - bx0) * (by1 - by0), 1.0)
        val cell = if (cell0 > 0) cell0 else sqrt(area / 160_000.0).coerceIn(0.25, 10.0)
        val nx = max(2, ceil((bx1 - bx0) / cell).toInt() + 1); val ny = max(2, ceil((by1 - by0) / cell).toInt() + 1)
        val F = DoubleArray(nx * ny)
        for (j in 0 until ny) {
            for (i in 0 until nx) F[j * nx + i] = fld.f(bx0 + i * cell, by0 + j * cell)
            if (progress != null && j % 16 == 0) progress(0.4f * j / ny)
        }
        // topuk hattı: f = 0 eğrisi (yürüyen kareler; uçlar komşu düğümlerden doğrusal)
        val day = marching(F, nx, ny, bx0, by0, cell)
        progress?.invoke(0.45f)

        val xs = ArrayList<Double>(); val ys = ArrayList<Double>(); val zs = ArrayList<Double>(); val brk = ArrayList<Int>()
        // yakın nokta denetimi için kaba hash
        val near = HashMap<Long, MutableList<Int>>()
        fun gx(x: Double) = kotlin.math.floor((x - bx0) / cell * 2).toLong()
        fun gy(y: Double) = kotlin.math.floor((y - by0) / cell * 2).toLong()
        fun hk(x: Double, y: Double) = (gx(x) shl 32) xor (gy(y) and 0xffffffffL)
        fun addPt(x: Double, y: Double, z: Double): Int { xs.add(x); ys.add(y); zs.add(z); near.getOrPut(hk(x, y)) { ArrayList() }.add(xs.size - 1); return xs.size - 1 }
        fun crowded(x: Double, y: Double, r: Double): Boolean {
            val cx = gx(x); val cy = gy(y)
            for (dx in -1..1) for (dy in -1..1) near[((cx + dx) shl 32) xor ((cy + dy) and 0xffffffffL)]?.forEach { k -> if (hypot(xs[k] - x, ys[k] - y) < r) return true }
            return false
        }
        // çıktı ağı aralığı: hesap ızgarasından 3 kat seyrek (şevler düzlem / koni; sık nokta gereksiz üçgen yapar)
        val os = cell * 3
        // 1) şekil sınırı (taban kotunda), kırıklık
        val (bp, bz) = shape.boundary(os)
        val first = xs.size
        for (k in 0 until bp.size / 2) addPt(bp[2 * k], bp[2 * k + 1], bz[k])
        val nb = xs.size - first
        for (k in 0 until nb) { brk.add(first + k); brk.add(first + (k + 1) % nb) }
        // 1b) şeklin içi: seyrek ızgara (düz platformda uzun şerit üçgenleri önler; hatta kot istasyona göre)
        run {
            val step = os * 2
            val ni = ((sx1 - sx0) / step).toInt() + 1; val nj = ((sy1 - sy0) / step).toInt() + 1
            if (ni.toLong() * nj < 400_000) for (j in 0..nj) for (i in 0..ni) {
                val x = sx0 + i * step; val y = sy0 + j * step
                if (!shape.inside(x, y) || Geom.polyDist(o, x, y) < os * 0.8) continue
                val b2 = DoubleArray(2); shape.base(x, y, b2)
                addPt(x, y, b2[0])
            }
        }
        // 2) topuk hattı (arazi kotunda), kırıklık
        for (l0 in day) {
            val l = simplify(l0, cell * 0.35)
            var prev = -1; var firstIdx = -1
            for (k in 0 until l.size / 2) {
                val x = l[2 * k]; val y = l[2 * k + 1]
                if (shape.inside(x, y) || crowded(x, y, os * 0.35)) continue
                val gz = ground.zAt(x, y); if (gz.isNaN()) { prev = -1; continue }
                val id = addPt(x, y, gz)
                if (prev >= 0) { brk.add(prev); brk.add(id) }
                if (firstIdx < 0) firstIdx = id
                prev = id
            }
        }
        // 3) şev bölgesindeki ızgara noktaları
        for (j in 0 until ny step 3) for (i in 0 until nx step 3) {
            if (F[j * nx + i] <= 0) continue
            val x = bx0 + i * cell; val y = by0 + j * cell
            if (shape.inside(x, y)) continue
            if (crowded(x, y, os * 0.45)) continue
            val dz = fld.design(x, y); if (dz.isNaN()) continue
            addPt(x, y, dz)
        }
        // 4) bölge dışındaki arazi köşeleri; arazinin kenarları da kırıklık olarak korunur (bölgeye girmeyenler)
        val gs = groundSurf
        val gmap = IntArray(gs.vertexCount) { -1 }
        val inBox = BooleanArray(gs.vertexCount)
        for (v in 0 until gs.vertexCount) {
            val x = gs.x[v]; val y = gs.y[v]
            if (x >= bx0 - cell && x <= bx1 + cell && y >= by0 - cell && y <= by1 + cell) {
                inBox[v] = true
                if (fld.f(x, y) > 0) continue
                if (crowded(x, y, os * 0.3)) continue
            }
            gmap[v] = addPt(x, y, gs.z[v])
        }
        for ((key, _) in gs.edgeMap()) {
            val a = (key ushr 32).toInt(); val b = (key and 0xffffffffL).toInt()
            if (gmap[a] < 0 || gmap[b] < 0) continue
            if ((inBox[a] || inBox[b]) && fld.f((gs.x[a] + gs.x[b]) / 2, (gs.y[a] + gs.y[b]) / 2) > 0) continue
            brk.add(gmap[a]); brk.add(gmap[b])
        }
        progress?.invoke(0.6f)
        val built = SurfaceOps.build(name, xs.toDoubleArray(), ys.toDoubleArray(), zs.toDoubleArray(), brk.toIntArray(), null, 0.0)
        val s0 = built.surf ?: throw IllegalStateException(Tr("yüzey üçgenlenemedi"))
        progress?.invoke(0.75f)
        // katmanlar ve araziden taşan üçgenler
        val layers = listOf("ARAZİ", shape.label, "ŞEV_KAZI", "ŞEV_DOLGU")
        val keep = BooleanArray(s0.triangleCount); val lay = IntArray(s0.triangleCount)
        val c = DoubleArray(2)
        var aPlat = 0.0; var aCut = 0.0; var aFill = 0.0
        for (t in 0 until s0.triangleCount) {
            SurfaceOps.centroid(s0, t, c)
            val a = abs(s0.area2(t)) / 2
            if (shape.inside(c[0], c[1])) { keep[t] = true; lay[t] = 1; aPlat += a; continue }
            val gz = ground.zAt(c[0], c[1])
            if (gz.isNaN()) continue
            keep[t] = true
            if (fld.f(c[0], c[1]) > 0) {
                val dz = fld.design(c[0], c[1])
                if (!dz.isNaN() && gz < dz) { lay[t] = 3; aFill += a } else { lay[t] = 2; aCut += a }
            } else lay[t] = 0
        }
        val s1 = Surf(name, s0.x, s0.y, s0.z, s0.tri, lay, layers).keep(keep)
        progress?.invoke(0.8f)
        val vol = TinAnalysis.volume(ground, { x, y -> if (fld.f(x, y) > 0) fld.design(x, y) else Double.NaN }, null, 400_000) { p -> progress?.invoke(0.8f + 0.2f * p) }
        return Result(s1, vol, day, cell, aPlat, aCut, aFill, built.failedBreaklines)
    }

    /** Platform için dengeli kot: kazı ≈ dolgu (şevler dahil). Kaba ızgarayla ikiye bölme. */
    fun balanceLevel(ground: TinModel, poly: DoubleArray, mCut: Double, mFill: Double): Double = balanceLevel(ground, poly, Slopes.simple(mCut, mFill))
    fun balanceLevel(ground: TinModel, poly: DoubleArray, sl: Slopes): Double {
        var lo = ground.minZ; var hi = ground.maxZ
        repeat(26) {
            val mid = (lo + hi) / 2
            val fld = Field(ground, Platform(poly, mid), sl)
            val v = TinAnalysis.volume(ground, { x, y -> if (fld.f(x, y) > 0) fld.design(x, y) else Double.NaN }, null, 40_000)
            if (v.net > 0) lo = mid else hi = mid      // kazı fazlası → kot yükselt
        }
        return (lo + hi) / 2
    }

    /**
     * Köşe kotlu platform için dengeleme: bütün kotlara eklenecek sabit fark (kazı ≈ dolgu).
     */
    fun balanceOffset(ground: TinModel, poly: DoubleArray, zs: DoubleArray, mCut: Double, mFill: Double): Double = balanceOffset(ground, poly, zs, Slopes.simple(mCut, mFill))
    fun balanceOffset(ground: TinModel, poly: DoubleArray, zs: DoubleArray, sl: Slopes): Double {
        var lo = ground.minZ - (zs.maxOrNull() ?: 0.0); var hi = ground.maxZ - (zs.minOrNull() ?: 0.0)
        repeat(24) {
            val mid = (lo + hi) / 2
            val fld = Field(ground, PlatformZ(poly, DoubleArray(zs.size) { zs[it] + mid }), sl)
            val v = TinAnalysis.volume(ground, { x, y -> if (fld.f(x, y) > 0) fld.design(x, y) else Double.NaN }, null, 30_000)
            if (v.net > 0) lo = mid else hi = mid
        }
        return (lo + hi) / 2
    }

    /** Yürüyen kareler: f = 0 eğrileri (x,y dizileri, zincirlenmiş). */
    fun marching(F: DoubleArray, nx: Int, ny: Int, x0: Double, y0: Double, cell: Double): List<DoubleArray> {
        // kenar noktası kimliği: yatay kenar (i,j)-(i+1,j) → 2·(j·nx+i), düşey (i,j)-(i,j+1) → 2·(j·nx+i)+1
        val pos = HashMap<Long, DoubleArray>()
        val adj = HashMap<Long, MutableList<Long>>()
        fun pt(id: Long): Long {
            if (!pos.containsKey(id)) {
                val k = (id / 2).toInt(); val i = k % nx; val j = k / nx
                val vert = id % 2 == 1L
                val a = F[j * nx + i]; val b = if (vert) F[(j + 1) * nx + i] else F[j * nx + i + 1]
                val t = if (a.isFinite() && b.isFinite() && abs(a - b) > 1e-15) (a / (a - b)).coerceIn(0.0, 1.0) else 0.5
                pos[id] = if (vert) doubleArrayOf(x0 + i * cell, y0 + (j + t) * cell) else doubleArrayOf(x0 + (i + t) * cell, y0 + j * cell)
            }
            return id
        }
        fun seg(a: Long, b: Long) { pt(a); pt(b); adj.getOrPut(a) { ArrayList() }.add(b); adj.getOrPut(b) { ArrayList() }.add(a) }
        for (j in 0 until ny - 1) for (i in 0 until nx - 1) {
            val v0 = F[j * nx + i]; val v1 = F[j * nx + i + 1]; val v2 = F[(j + 1) * nx + i + 1]; val v3 = F[(j + 1) * nx + i]
            val c = (if (v0 > 0) 1 else 0) or (if (v1 > 0) 2 else 0) or (if (v2 > 0) 4 else 0) or (if (v3 > 0) 8 else 0)
            if (c == 0 || c == 15) continue
            val bottom = 2L * (j * nx + i); val top = 2L * ((j + 1) * nx + i)
            val left = 2L * (j * nx + i) + 1; val right = 2L * (j * nx + i + 1) + 1
            when (c) {
                1, 14 -> seg(left, bottom); 2, 13 -> seg(bottom, right); 3, 12 -> seg(left, right)
                4, 11 -> seg(right, top); 6, 9 -> seg(bottom, top); 7, 8 -> seg(left, top)
                5, 10 -> {
                    val center = (v0 + v1 + v2 + v3) / 4
                    if ((center > 0) == (c == 5)) { seg(left, top); seg(bottom, right) } else { seg(left, bottom); seg(right, top) }
                }
            }
        }
        // zincirleme
        val used = HashSet<Long>()
        val out = ArrayList<DoubleArray>()
        fun key(a: Long, b: Long) = if (a < b) "$a-$b" else "$b-$a"
        val usedE = HashSet<String>()
        val starts = adj.keys.sortedBy { (adj[it]?.size ?: 0) != 1 }   // önce açık uçlar
        for (s in starts) {
            val nb = adj[s] ?: continue
            for (n0 in nb) {
                if (!usedE.add(key(s, n0))) continue
                val chain = ArrayList<Long>(); chain.add(s); chain.add(n0)
                var prev = s; var cur = n0
                while (true) {
                    val nx2 = adj[cur]?.firstOrNull { it != prev && !usedE.contains(key(cur, it)) } ?: break
                    usedE.add(key(cur, nx2)); chain.add(nx2); prev = cur; cur = nx2
                    if (cur == s) break
                }
                used.addAll(chain)
                val arr = DoubleArray(chain.size * 2)
                for ((k, id) in chain.withIndex()) { val p = pos[id]!!; arr[2 * k] = p[0]; arr[2 * k + 1] = p[1] }
                out.add(arr)
            }
        }
        return out
    }

    // ---------------------------------------------------------------- iki yüzey farkı

    class Diff(val volume: TinAnalysis.Volume, val isopach: Surf?, val dzMin: Double, val dzMax: Double)

    /** A − B: A, B'nin üstündeyse "kazı" (A fazlası). Kalınlık yüzeyi A'nın köşelerinde (z = A − B). */
    fun difference(a: TinModel, aSurf: Surf, b: TinModel, name: String, progress: ((Float) -> Unit)? = null): Diff {
        val v = TinAnalysis.volume(a, { x, y -> b.zAt(x, y) }, null, 600_000, progress)
        val dz = DoubleArray(aSurf.vertexCount) { val zb = b.zAt(aSurf.x[it], aSurf.y[it]); if (zb.isNaN()) Double.NaN else aSurf.z[it] - zb }
        val keep = BooleanArray(aSurf.triangleCount) { t -> (0..2).all { !dz[aSurf.tri[3 * t + it]].isNaN() } }
        var lo = Double.MAX_VALUE; var hi = -Double.MAX_VALUE
        for (d in dz) if (!d.isNaN()) { lo = min(lo, d); hi = max(hi, d) }
        val iso = if (keep.any { it }) Surf(name, aSurf.x, aSurf.y, DoubleArray(dz.size) { if (dz[it].isNaN()) 0.0 else dz[it] }, aSurf.tri, IntArray(aSurf.triangleCount), listOf("FARK")).keep(keep) else null
        return Diff(v, iso, if (lo == Double.MAX_VALUE) 0.0 else lo, if (hi == -Double.MAX_VALUE) 0.0 else hi)
    }
}
