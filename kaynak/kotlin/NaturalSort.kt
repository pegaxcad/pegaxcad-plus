package com.pega.sahacad

/**
 * Doğal sıralama (P2 < P10): her ad bir kez parçalara ayrılır, sıralama hazır anahtarlarla yapılır.
 * (Eski yöntem her karşılaştırmada iki ada düzenli ifade uyguluyordu; 50 bin noktada liste donuyordu.)
 */
object NaturalSort {
    /** Ad → parçalar: sayılar (baştaki sıfırlar atılmış) ve sayı olmayan bölümler (küçük harf). */
    fun key(s: String): Array<String> {
        val out = ArrayList<String>(4)
        val t = s.lowercase()
        var i = 0
        while (i < t.length) {
            val d = t[i].isDigit()
            var j = i
            while (j < t.length && t[j].isDigit() == d) j++
            out.add(if (d) "\u0000" + t.substring(i, j).trimStart('0') else t.substring(i, j))
            i = j
        }
        return out.toTypedArray()
    }

    fun compare(a: Array<String>, b: Array<String>): Int {
        for (i in 0 until minOf(a.size, b.size)) {
            val x = a[i]; val y = b[i]
            val c = if (x.startsWith('\u0000') && y.startsWith('\u0000')) {
                if (x.length != y.length) x.length - y.length else x.compareTo(y)
            } else x.compareTo(y)
            if (c != 0) return c
        }
        return a.size - b.size
    }

    fun byName(l: List<SurveyPoint>): List<SurveyPoint> =
        l.map { it to key(it.name) }.sortedWith { a, b -> compare(a.second, b.second) }.map { it.first }

    fun byCodeThenName(l: List<SurveyPoint>): List<SurveyPoint> =
        l.map { Triple(it, it.code.lowercase(), key(it.name)) }
            .sortedWith { a, b -> a.second.compareTo(b.second).let { if (it != 0) it else compare(a.third, b.third) } }.map { it.first }
}
