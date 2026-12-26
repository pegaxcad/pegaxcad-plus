package com.pega.sahacad

import java.io.BufferedWriter
import java.io.File

/**
 * Yol hakemi: `ReferansKt --yol <çıktı>`. KGM değerleri (`RoadStd`) ve aynı elemanlara uygulanan geometri kuralları
 * (`RoadCheck.checkHorizontal`, `checkVertical`, `coordination`, `sight`; özel işlevler yansımayla çağrılır). Her satır girdisini de taşır; Rust
 * (`pegax-diff --yol`) aynı girdiyle hesaplar. Alanlar `|` ile ayrılır.
 */
internal fun yol(cikti: String) {
    I18n.en = false
    val rnd = java.util.Random(8)
    fun arasi(a: Double, b: Double) = a + (b - a) * rnd.nextDouble()
    File(cikti).bufferedWriter(bufferSize = 1 shl 20).use { w ->
        val hizlar = (0..40).map { 15.0 + it * 2.75 } + RoadStd.SPEEDS.map { it.toDouble() }
        val tablolar = listOf(RoadStd.DGM, RoadStd.GGM, RoadStd.FMAX, RoadStd.LMIN_CURVE, RoadStd.RMAX_SPIRAL, RoadStd.DELTA_G,
            RoadStd.K_CREST, RoadStd.K_SAG, RoadStd.K_CREST_GGM, RoadStd.V_RUN)
        for (v in hizlar) {
            w.satir("tablo", v, *tablolar.map { RoadStd.at(it, v) }.toTypedArray(), RoadStd.rmin(v, 4.0), RoadStd.rmin(v, 6.0), RoadStd.rmin(v, 8.0))
            for (g in -20..20 step 2) w.satir("dgm", v, g / 100.0, RoadStd.dgm(v, g / 100.0))
        }
        for (k in 0 until 40_000) {
            val v = if (k % 2 == 0) RoadStd.SPEEDS[rnd.nextInt(11)].toDouble() else arasi(15.0, 130.0)
            val r = if (k % 3 == 0) (5 + rnd.nextInt(800)) * 5.0 else arasi(10.0, 6000.0)
            val emax = arrayOf(4.0, 6.0, 8.0)[rnd.nextInt(3)]; val en = if (k % 5 == 0) 2.5 else 2.0
            val lanes = arrayOf(1.0, 1.5, 2.0, 2.5, 3.0, 4.0)[rnd.nextInt(6)]
            val e = RoadStd.superelevation(v, r, emax, en); val lr = RoadStd.lr(v, e[0], lanes, 3.5)
            val pav = arasi(5.0, 8.0); val t = RoadStd.VEHICLES[rnd.nextInt(5)]; val serit = 2 + rnd.nextInt(3)
            w.satir("kurp", v, r, emax, en, lanes, e[0], e[1].toInt(), lr, RoadStd.lt(lr, e[0], en), RoadStd.lrOnTangent(v, lanes), RoadStd.lsMin(v, r),
                RoadStd.lsMax(r), RoadStd.lateralClearance(r, RoadStd.dgm(v)), pav, t, serit, RoadStd.widening(r, v, pav, t, serit))
        }
        for (c in RoadStd.CLASSES) for (t in RoadStd.Topo.entries)
            w.satir("sinif", c.id, t.ordinal, c.divided, c.emax, c.speedOptions(t)[0].toDouble(), c.speedOptions(t)[1].toDouble(), c.grade(t), c.laneW(t), c.shoulderW(t), c.platform[t.ordinal])

        val yatay = RoadCheck::class.java.getDeclaredMethod("checkHorizontal", RoadCheck.Result::class.java).apply { isAccessible = true }
        val dusey = RoadCheck::class.java.getDeclaredMethod("checkVertical", RoadCheck.Result::class.java).apply { isAccessible = true }
        val uyum = RoadCheck::class.java.getDeclaredMethod("coordination", RoadCheck.Result::class.java).apply { isAccessible = true }
        val gorus = RoadCheck::class.java.getDeclaredMethod("sight", RoadCheck.Result::class.java).apply { isAccessible = true }
        /** eşit aralıklı, dalgalı boy kesit */
        fun profil(res: RoadCheck.Result, boy: Double, dik: Double) {
            val n = 2 + (boy / 5.0).toInt(); val ara = boy / (n - 1)
            val dalga = List(3) { doubleArrayOf(arasi(80.0, 900.0), arasi(0.0, 6.0), arasi(0.1, 1.0) * dik) }
            val egim = arasi(-0.06, 0.06)
            res.profS = DoubleArray(n) { it * ara }
            res.profZ = DoubleArray(n) { i -> 100 + egim * i * ara + dalga.sumOf { (l, faz, g) -> g * l / 6 * Math.sin(faz + 6.28 * i * ara / l) } }
            w.satir("profil", *res.profS.toTypedArray()); w.satir("kot", *res.profZ.toTypedArray())
        }
        for (k in 0 until 6000) {
            val c = RoadStd.CLASSES[rnd.nextInt(9)]; val t = RoadStd.Topo.entries[rnd.nextInt(3)]
            val v = c.speedOptions(t)[rnd.nextInt(2)].toDouble(); val emax = arrayOf(c.emax, 6.0)[rnd.nextInt(2)]; val arac = RoadStd.VEHICLES[rnd.nextInt(5)]
            val g = RoadCheck.Input(doubleArrayOf(0.0, 0.0, 1.0, 0.0), null, null, c, t, v, emax, arac, 0.0, 0)
            val res = RoadCheck.Result(g, Transport.Route(g.xy))
            w.satir("yol", c.id, t.ordinal, v, emax, arac)
            var s = 0.0
            for (i in 0..rnd.nextInt(8)) {
                val e = when (rnd.nextInt(8)) {
                    0, 1, 2 -> RoadCheck.HElem(RoadCheck.HType.TANGENT, s, s + if (rnd.nextInt(4) == 0) arasi(500.0, 4000.0) else arasi(1.0, 500.0))
                    3 -> RoadCheck.HElem(RoadCheck.HType.BREAK, s, s).also { it.delta = arasi(0.1, 40.0) }
                    else -> {
                        val r = RoadStd.rmin(v, emax) * arasi(0.6, if (rnd.nextInt(3) == 0) 12.0 else 2.5)
                        val ls1 = if (rnd.nextInt(3) == 0) 0.0 else RoadStd.lsMin(v, r) * arasi(0.2, 3.0)
                        val ls2 = if (rnd.nextInt(3) == 0) ls1 else if (rnd.nextInt(2) == 0) 0.0 else RoadStd.lsMin(v, r) * arasi(0.2, 3.0)
                        val delta = arasi(0.5, 60.0)
                        RoadCheck.HElem(RoadCheck.HType.CURVE, s, s + ls1 + ls2 + Math.toRadians(delta) * r).also { it.r = r; it.ls1 = ls1; it.ls2 = ls2; it.delta = delta; it.dir = if (rnd.nextBoolean()) 1 else -1 }
                    }
                }
                s = e.s1; res.h.add(e)
                w.satir("yatay", e.type.ordinal, e.s0, e.s1, e.r, e.ls1, e.ls2, e.delta, e.dir)
            }
            s = 0.0
            for (i in 0..rnd.nextInt(6)) {
                val g1 = arasi(-0.12, 0.12) * (if (rnd.nextInt(3) == 0) 0.05 else 1.0)
                val e = if (rnd.nextBoolean()) RoadCheck.VElem(RoadCheck.VType.GRADE, s, s + arasi(5.0, 600.0), g1, g1)
                    else { val g2 = arasi(-0.12, 0.12); RoadCheck.VElem(if (g2 < g1) RoadCheck.VType.CREST else RoadCheck.VType.SAG, s, s + arasi(1.0, 500.0), g1, g2) }
                s = e.s1; res.v.add(e)
                w.satir("dusey", e.type.ordinal, e.s0, e.s1, e.g1, e.g2)
            }
            yatay.invoke(RoadCheck, res); dusey.invoke(RoadCheck, res)
            val boy = maxOf(20.0, res.h.last().s1)
            val res2 = RoadCheck.Result(g, Transport.Route(doubleArrayOf(0.0, 0.0, boy, 0.0))); res2.h.addAll(res.h); res2.v.addAll(res.v)
            profil(res2, boy, 0.08); uyum.invoke(RoadCheck, res2); res.issues.addAll(res2.issues)
            for (e in res.h) if (e.type == RoadCheck.HType.CURVE) w.satir("deger", e.e, e.eState, e.lr, e.widen, e.lateral, e.vSafe)
            // başlıktaki yuvarlanmış sayılar, kuralın Rust'taki değerlerinin denetimidir
            for (q in res.issues) w.satir("bulgu", q.s0, q.s1, q.sev.ordinal, q.ref, q.title)
            w.satir("bitti")
        }

        // 3B görüş: kıvrılan kırık hat, dalgalı boy kesit, dalgalı arazi
        for (k in 0 until 40) {
            val c = RoadStd.CLASSES[rnd.nextInt(9)]; val t = RoadStd.Topo.entries[rnd.nextInt(3)]; val v = c.speedOptions(t)[rnd.nextInt(2)].toDouble()
            val n = if (k % 10 == 0) 700 else 40 + rnd.nextInt(120)
            val xy = DoubleArray(2 * n); var yon = arasi(0.0, 6.0); var kivrim = 0.0
            for (i in 1 until n) {
                if (i % 12 == 1) kivrim = arasi(-0.09, 0.09) * rnd.nextInt(2)
                yon += kivrim
                xy[2 * i] = xy[2 * i - 2] + 7 * Math.cos(yon); xy[2 * i + 1] = xy[2 * i - 1] + 7 * Math.sin(yon)
            }
            val rota = Transport.Route(xy)
            val bos = RoadCheck.Result(RoadCheck.Input(xy, null, null, c, t, v), rota)
            w.satir("gorus", c.id, t.ordinal, v); w.satir("hat", *xy.toTypedArray())
            profil(bos, rota.length, 0.06)
            // arazi yola yakın kotlarda, yer yer üstünde
            val b = TinModel.Builder(); val x0 = xy.filterIndexed { i, _ -> i % 2 == 0 }; val y0 = xy.filterIndexed { i, _ -> i % 2 == 1 }
            val ust = arasi(-3.0, 2.0); val m = 30; val gx = (x0.max() - x0.min() + 40) / m; val gy = (y0.max() - y0.min() + 40) / m
            val z = DoubleArray((m + 1) * (m + 1)) { i ->
                val px = x0.min() - 20 + i % (m + 1) * gx; val py = y0.min() - 20 + i / (m + 1) * gy
                val yakin = (0 until n).minBy { j -> Math.hypot(xy[2 * j] - px, xy[2 * j + 1] - py) }
                RoadCheck.zRoad(bos, rota.s[minOf(yakin, rota.n - 1)]) + ust + arasi(-3.0, 3.0)
            }
            w.satir("arazi", m, x0.min() - 20, y0.min() - 20, gx, gy, *z.toTypedArray())
            fun p(i: Int, j: Int) = doubleArrayOf(x0.min() - 20 + i * gx, y0.min() - 20 + j * gy, z[j * (m + 1) + i])
            for (j in 0 until m) for (i in 0 until m) for (u in listOf(listOf(p(i, j), p(i + 1, j), p(i + 1, j + 1)), listOf(p(i, j), p(i + 1, j + 1), p(i, j + 1))))
                b.add(u[0][0], u[0][1], u[0][2], u[1][0], u[1][1], u[1][2], u[2][0], u[2][1], u[2][2], 0)
            val res = RoadCheck.Result(RoadCheck.Input(xy, null, b.build(), c, t, v), rota)
            res.profS = bos.profS; res.profZ = bos.profZ
            gorus.invoke(RoadCheck, res)
            for (i in res.sightS.indices) w.satir("goz", res.sightS[i], res.sightF[i], res.sightB[i], res.reqF[i], res.reqB[i])
            for (q in res.issues) w.satir("bulgu", q.s0, q.s1, q.sev.ordinal, q.ref, q.title)
            w.satir("gecis", res.passingPct)
        }
    }
}

private fun BufferedWriter.satir(vararg v: Any) { write(v.joinToString("|")); write("\n") }
