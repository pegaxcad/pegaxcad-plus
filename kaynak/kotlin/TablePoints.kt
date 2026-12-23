package com.pega.sahacad

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * Çizimdeki koordinat tablosundan nokta: kullanıcı ilk satırda nokta adı, Y, X (ve isteğe bağlı Z) yazılarını
 * seçer; aynı sütun düzenindeki diğer satırlar kendiliğinden bulunur. Hücreler ayrı yazı ya da alt alta satırlı
 * tek yazı (MTEXT) olabilir. Android'den bağımsız.
 */
object TablePoints {
    class Row(val name: String, val y: Double, val x: Double, val z: Double, val ids: IntArray)

    /** Yazıdaki sayı (465543.447 · 465.543,447 · 980,604 · -12.5). Yoksa null. */
    fun parseNum(s0: String?): Double? {
        val s = s0?.replace(' ', ' ')?.trim() ?: return null
        val m = Regex("[-+−]?\\d[\\d.,' ]*").find(s) ?: return null
        var t = m.value.replace(" ", "").replace("'", "").replace('−', '-').trimEnd('.', ',')
        val lastDot = t.lastIndexOf('.'); val lastCom = t.lastIndexOf(',')
        t = when {
            lastDot >= 0 && lastCom >= 0 -> if (lastCom > lastDot) t.replace(".", "").replace(',', '.') else t.replace(",", "")
            lastCom >= 0 -> if (t.count { it == ',' } == 1) t.replace(',', '.') else t.replace(",", "")
            t.count { it == '.' } > 1 -> { val i = t.lastIndexOf('.'); t.substring(0, i).replace(".", "") + t.substring(i) }
            else -> t
        }
        return t.toDoubleOrNull()
    }

    /** Hücre metnini satırlara ayırır (MTEXT alt alta değerleri boşlukla birleşmiş olabilir). */
    fun tokens(s: String?): List<String> = s?.trim()?.split(Regex("\\s+"))?.filter { it.isNotEmpty() } ?: emptyList()

    /**
     * Satırları bulur. [ids]: ad, Y, X, (Z ya da −1) yazılarının model indisleri.
     * Türk ölçme düzeni: Y = doğu (sağa), X = kuzey (yukarı). Y ile X yer değiştirmişse (Y 7 haneli kuzey gibi) düzeltilir.
     */
    fun detect(m: CadModel, ids: IntArray): Pair<List<Row>, Boolean> {
        val n0 = m.ents[ids[0]]!!; val yE = m.ents[ids[1]]!!; val xE = m.ents[ids[2]]!!; val zE = if (ids[3] >= 0) m.ents[ids[3]] else null
        // alt alta satırlı tek hücre: belirteç sayıları tutuyorsa sütunlar satır satır
        val tn = tokens(n0.text); val ty = tokens(yE.text); val tx = tokens(xE.text); val tz = tokens(zE?.text)
        val rows = ArrayList<Row>()
        if (tn.size >= 2 && ty.size == tn.size && tx.size == tn.size) {
            for (i in tn.indices) {
                val y = parseNum(ty[i]) ?: continue; val x = parseNum(tx[i]) ?: continue
                val z = if (tz.size == tn.size) parseNum(tz[i]) ?: Double.NaN else Double.NaN
                rows.add(Row(tn[i], y, x, z, ids.copyOf()))
            }
            return fix(rows)
        }
        val h = max(n0.h, 1e-6)
        val cols = listOfNotNull(yE, xE, zE)
        val gaps = cols.map { abs(it.x(0) - n0.x(0)) }.filter { it > h * 0.5 } + (if (zE != null) listOf(abs(xE.x(0) - yE.x(0)), abs(zE.x(0) - xE.x(0))) else listOf(abs(xE.x(0) - yE.x(0))))
        val colGap = gaps.filter { it > h * 0.5 }.minOrNull() ?: (h * 10)
        val tolX = max(0.4 * colGap, 0.6 * h).coerceAtMost(colGap * 0.49)
        val tolY = 0.6 * h
        fun dx(e: CadEnt) = e.x(0) - n0.x(0)
        fun dy(e: CadEnt) = e.y(0) - n0.y(0)
        val b = m.bounds(true)
        // ad sütunu: aynı x hizasında, benzer boyda yazılar
        val names = ArrayList<Int>()
        m.query(n0.x(0) - tolX, b[1] - 1, n0.x(0) + tolX, b[3] + 1) { i ->
            val e = m.ents.getOrNull(i) ?: return@query
            if (e.type != CadEnt.T_TEXT || !m.visible(e)) return@query
            if (abs(e.x(0) - n0.x(0)) > tolX || e.h < h * 0.6 || e.h > h * 1.6 || abs(e.rot - n0.rot) > 1.0) return@query
            if ((e.text ?: "").isBlank()) return@query
            names.add(i)
        }
        fun cellAt(px: Double, py: Double, numeric: Boolean): Int {
            var best = -1; var bd = Double.MAX_VALUE
            m.query(px - tolX, py - tolY, px + tolX, py + tolY) { i ->
                val e = m.ents.getOrNull(i) ?: return@query
                if (e.type != CadEnt.T_TEXT || !m.visible(e)) return@query
                if (abs(e.x(0) - px) > tolX || abs(e.y(0) - py) > tolY) return@query
                if (numeric && parseNum(e.text) == null) return@query
                val d = abs(e.x(0) - px) + 2 * abs(e.y(0) - py)
                if (d < bd) { bd = d; best = i }
            }
            return best
        }
        for (ni in names) {
            val n = m.ents[ni]!!
            val yi = cellAt(n.x(0) + dx(yE), n.y(0) + dy(yE), true); if (yi < 0) continue
            val xi = cellAt(n.x(0) + dx(xE), n.y(0) + dy(xE), true); if (xi < 0) continue
            val zi = if (zE != null) cellAt(n.x(0) + dx(zE), n.y(0) + dy(zE), true) else -1
            val y = parseNum(m.ents[yi]!!.text)!!; val x = parseNum(m.ents[xi]!!.text)!!
            val z = if (zi >= 0) parseNum(m.ents[zi]!!.text) ?: Double.NaN else Double.NaN
            rows.add(Row(n.text!!.trim(), y, x, z, intArrayOf(ni, yi, xi, zi)))
        }
        // aynı yazı iki satırda kullanılmasın; tablo sırası (yukarıdan aşağı)
        val seen = HashSet<Int>()
        val uniq = rows.sortedByDescending { m.ents[it.ids[0]]!!.y(0) }.filter { r -> r.ids.filter { it >= 0 }.all { seen.add(it) } }
        // seçilen satır mutlaka listede
        return fix(if (uniq.none { it.ids[0] == ids[0] }) listOf(Row(n0.text!!.trim(), parseNum(yE.text)!!, parseNum(xE.text)!!, parseNum(zE?.text) ?: Double.NaN, ids.copyOf())) + uniq else uniq)
    }

    /** Y doğu (6 hane), X kuzey (7 hane) olmalı; tersse yer değiştirir. Dönüş: (satırlar, düzeltildi mi). */
    private fun fix(rows: List<Row>): Pair<List<Row>, Boolean> {
        if (rows.isEmpty()) return rows to false
        val swapped = rows.count { abs(it.y) >= 1_000_000 && abs(it.x) < 1_000_000 } > rows.size / 2
        return (if (swapped) rows.map { Row(it.name, it.x, it.y, it.z, it.ids) } else rows) to swapped
    }

    /** Satırların kapsadığı alan (x0,y0,x1,y1) — dünya: doğu, kuzey. */
    fun box(rows: List<Row>): DoubleArray {
        var a = Double.MAX_VALUE; var b = Double.MAX_VALUE; var c = -Double.MAX_VALUE; var d = -Double.MAX_VALUE
        for (r in rows) { a = min(a, r.y); c = max(c, r.y); b = min(b, r.x); d = max(d, r.x) }
        return doubleArrayOf(a, b, c, d)
    }
}
