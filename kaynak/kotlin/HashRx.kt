package com.pega.sahacad

import java.util.Locale

/**
 * "#GET / #SET" komut ailesi (AlphaGeo T18R, Meridian M50R ve aynı yazılımlı alıcılar). Android'den bağımsız.
 * Komutlar markanın kendi uygulamasının Bluetooth kaydından çözüldü (01.11.2026, M50R58116423507, yazılım V2_0_54):
 *
 *   SET,MODE,BASE | SET,MODE,ROVER                      → #SET,MODE,BASE,OK
 *   SET,BASE,507,30,3.0000,<boylam>|<enlem>|<h>,RTCM32,REPEAT,   → #SET,BASE,…,OK   (bilinen noktada kurulum;
 *        h = zemin elipsoidal yüksekliği + anten yüksekliği; konum sırası BOYLAM|ENLEM)
 *   SET,INS.ANTHEIGHT,1.945                              → #SET,INS.ANTHEIGHT,1.945,OK
 *   SET,RADIO,<kanal no>,<protokol kodu>,<HIGH|LOW>      → #SET,RADIO,2,80,HIGH,OK
 *   SET,DATALINK,RADIO                                   → #SET,DATALINK,RADIO,OK
 *   GET,MODE / GET,DATALINK / GET,RADIO / GET,BASE       → #GET,…
 *
 * GET,RADIO yanıtı: kanal, protokol, güç, donanım, yazılım, 32 frekans (0 = boş), desteklenen protokol kodları.
 */
object HashRx {
    /** Protokol kodları → adlar (markanın uygulamasındaki sırayla: 3|4|9|10|80). */
    val PROTOCOLS = linkedMapOf(3 to Tr("TrimTalk 450S (9600)"), 4 to Tr("South (9600)"), 9 to Tr("TrimMark III (19200)"), 10 to Tr("South (19200)"), 80 to Tr("Genel (11000)"))
    fun protoName(code: Int) = PROTOCOLS[code] ?: Tr("Protokol {0}", code)

    class Radio(val channel: Int, val proto: Int, val power: String, val freqs: List<Pair<Int, String>>, val protos: List<Int>) {
        fun freqOf(ch: Int) = freqs.firstOrNull { it.first == ch }?.second
        fun label(ch: Int) = "$ch [${freqOf(ch) ?: "?"}]"
    }

    class Base(val id: String, val cutoff: Int, val pdop: String, val lon: Double, val lat: Double, val h: Double, val format: String, val mode: String)

    private fun body(line: String) = line.trim().substringBefore('*')

    /** "#GET,RADIO,1,80,HIGH,H20220710,V1.1.0,450.125|…|0,3|4|9|10|80" */
    fun parseRadio(line: String): Radio? {
        val p = body(line).split(',')
        if (p.size < 8 || p[0] != "#GET" || p[1] != "RADIO") return null
        val ch = p[2].toIntOrNull() ?: return null
        val proto = p[3].toIntOrNull() ?: 0
        val fr = p[7].split('|').mapIndexedNotNull { i, f -> if (f.isBlank() || f == "0") null else (i + 1) to f }
        val protos = p.getOrNull(8)?.split('|')?.mapNotNull { it.toIntOrNull() }.orEmpty().ifEmpty { PROTOCOLS.keys.toList() }
        return Radio(ch, proto, p[4], fr, protos)
    }

    /** "#GET,BASE,507,30,3.0000,30.5612536298|36.8535758325|59.9049,RTCM32,REPEAT,RTCM30|RTCM32" */
    fun parseBase(line: String): Base? {
        val p = body(line).split(',')
        if (p.size < 8 || p[0] != "#GET" || p[1] != "BASE") return null
        val pos = p[5].split('|')
        return Base(p[2], p[3].toIntOrNull() ?: 10, p[4], pos.getOrNull(0)?.toDoubleOrNull() ?: Double.NaN,
            pos.getOrNull(1)?.toDoubleOrNull() ?: Double.NaN, pos.getOrNull(2)?.toDoubleOrNull() ?: Double.NaN, p[6], p[7])
    }

    /** "#GET,MODE,BASE" → "BASE"; "#GET,DATALINK,RADIO" → "RADIO". */
    fun value(line: String, key: String): String? {
        val p = body(line).split(',')
        return if (p.size >= 3 && p[0] == "#GET" && p[1] == key) p[2] else null
    }

    fun setBase(id: String, cutoff: Int, pdop: String, lon: Double, lat: Double, hAnt: Double, format: String = "RTCM32", mode: String = "REPEAT") =
        String.format(Locale.US, "SET,BASE,%s,%d,%s,%.10f|%.10f|%.4f,%s,%s,", id, cutoff, pdop, lon, lat, hAnt, format, mode)

    fun setRadio(ch: Int, proto: Int, power: String) = Tr("SET,RADIO,{0},{1},{2}", ch, proto, power)
    fun setAntHeight(h: Double) = String.format(Locale.US, "SET,INS.ANTHEIGHT,%.3f", h).trimEnd('0').trimEnd('.')

    /** Gönderilen SET komutunun yanıtı mı; true = OK, false = ERROR, null = bu komutun yanıtı değil. */
    fun result(cmd: String, line: String): Boolean? {
        val b = body(line)
        // alıcı komutu aynen yankılar: "#SET,RADIO,2,80,HIGH,OK" (eski bir yanıt — ör. başka kanal — karışmasın)
        if (!b.startsWith("#" + cmd.trimEnd(','))) return null
        return when { b.endsWith(",OK") || b.contains(",OK,") -> true; b.contains("ERROR") -> false; else -> null }
    }
}
