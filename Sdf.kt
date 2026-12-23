package com.pega.sahacad

import kotlin.math.sqrt

/**
 * İşaretli uzaklık alanı (SDF): kaplama maskesinden (0–255) her pikselin harf kenarına uzaklığı.
 * Felzenszwalb–Huttenlocher kesin öklid uzaklık dönüşümü (O(n)). Android'den bağımsızdır.
 * Çıktı: 0.5 (128) = kenar; içeride büyür, dışarıda küçülür; ±spread piksel [0,255] aralığına yayılır.
 */
object Sdf {
    private const val INF = 1e20

    fun compute(cover: IntArray, w: Int, h: Int, spread: Int): ByteArray {
        val inside = DoubleArray(w * h); val outside = DoubleArray(w * h)
        for (i in 0 until w * h) {
            val inn = cover[i] >= 128
            inside[i] = if (inn) INF else 0.0      // içerideki pikselin dışarıya uzaklığı
            outside[i] = if (inn) 0.0 else INF     // dışarıdaki pikselin içeriye uzaklığı
        }
        edt(inside, w, h); edt(outside, w, h)
        val out = ByteArray(w * h)
        for (i in 0 until w * h) {
            val d = sqrt(outside[i]) - sqrt(inside[i])        // + dışarıda, - içeride
            val v = (0.5 - d / (2.0 * spread)).coerceIn(0.0, 1.0)
            out[i] = (v * 255 + 0.5).toInt().toByte()
        }
        return out
    }

    private fun edt(g: DoubleArray, w: Int, h: Int) {
        val n = maxOf(w, h)
        val f = DoubleArray(n); val d = DoubleArray(n); val v = IntArray(n); val z = DoubleArray(n + 1)
        for (x in 0 until w) {
            for (y in 0 until h) f[y] = g[y * w + x]
            edt1(f, h, d, v, z)
            for (y in 0 until h) g[y * w + x] = d[y]
        }
        for (y in 0 until h) {
            for (x in 0 until w) f[x] = g[y * w + x]
            edt1(f, w, d, v, z)
            for (x in 0 until w) g[y * w + x] = d[x]
        }
    }

    private fun edt1(f: DoubleArray, n: Int, d: DoubleArray, v: IntArray, z: DoubleArray) {
        var k = 0
        v[0] = 0; z[0] = -INF; z[1] = INF
        for (q in 1 until n) {
            var s = ((f[q] + q * q) - (f[v[k]] + v[k] * v[k])) / (2.0 * q - 2.0 * v[k])
            while (s <= z[k]) {
                k--
                s = ((f[q] + q * q) - (f[v[k]] + v[k] * v[k])) / (2.0 * q - 2.0 * v[k])
            }
            k++
            v[k] = q; z[k] = s; z[k + 1] = INF
        }
        k = 0
        for (q in 0 until n) {
            while (z[k + 1] < q) k++
            val dq = (q - v[k]).toDouble()
            d[q] = dq * dq + f[v[k]]
        }
    }
}
