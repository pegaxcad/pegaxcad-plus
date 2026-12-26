package com.pega.sahacad

import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.Base64

/** Düzeltme kaynağı ayarı. mode: NTRIP (TUSAGA-Aktif / caster) veya TCP (bazdan doğrudan RTCM). */
data class CorrectionProfile(
    val name: String,
    val mode: String = "NTRIP",      // "NTRIP" | "TCP"
    val host: String = "",
    val port: Int = 2101,
    val mount: String = "",
    val user: String = "",
    val pass: String = "",
    val v2: Boolean = false,
    val ggaSec: Int = 10
)

class Mountpoint(val name: String, val format: String, val details: String, val identifier: String,
                 val lat: Double, val lon: Double, val needsGga: Boolean)

/**
 * NTRIP 1.0 / 2.0 istemcisi ve ham TCP RTCM istemcisi. Tek iş parçacığı; kopunca artan bekleme ile
 * yeniden bağlanır. Gelen düzeltme [sink] ile alıcıya iletilir; VRS için [gga] aralıklarla gönderilir.
 */
class CorrectionClient(
    private val p: CorrectionProfile,
    private val sink: (ByteArray, Int) -> Unit,
    private val gga: () -> String?,
    private val listener: Listener
) {
    interface Listener {
        fun onState(state: State, message: String)
        fun onData(totalBytes: Long)
    }
    enum class State { CONNECTING, CONNECTED, ERROR, STOPPED }

    @Volatile private var running = false
    @Volatile private var socket: Socket? = null
    private var thread: Thread? = null
    var totalBytes = 0L; private set
    @Volatile var lastDataAt = 0L; private set

    fun start() {
        if (running) return
        running = true
        thread = Thread({ loop() }, "duzeltme").apply { isDaemon = true; start() }
    }

    fun stop() {
        running = false
        runCatching { socket?.close() }
        listener.onState(State.STOPPED, Tr("Durduruldu"))
    }

    private fun loop() {
        var wait = 2000L
        while (running) {
            try {
                session()
                wait = 2000L
            } catch (e: FatalError) {
                listener.onState(State.ERROR, e.message ?: Tr("Hata"))
                running = false
                return
            } catch (e: Exception) {
                if (!running) return
                listener.onState(State.ERROR, Tr("{0} · {1} sn sonra yeniden denenecek", (e.message ?: e.javaClass.simpleName), (wait / 1000)))
            } finally {
                runCatching { socket?.close() }
            }
            if (!running) return
            try { Thread.sleep(wait) } catch (_: InterruptedException) { return }
            wait = (wait * 2).coerceAtMost(30_000L)
        }
    }

    private class FatalError(msg: String) : Exception(msg)

    private fun session() {
        listener.onState(State.CONNECTING, Tr("{0}:{1} bağlanıyor…", p.host, p.port))
        val s = Socket()
        socket = s
        s.connect(InetSocketAddress(p.host, p.port), 8000)
        s.soTimeout = 1000
        s.tcpNoDelay = true
        val ins = s.getInputStream(); val out = s.getOutputStream()
        var chunked = false
        if (p.mode == "NTRIP") {
            out.write(request(p, gga()).toByteArray(Charsets.ISO_8859_1)); out.flush()
            val status = readLine(ins, 8000) ?: throw Exception(Tr("Sunucu yanıt vermedi"))
            when {
                status.startsWith("ICY 200") -> {}
                status.startsWith("HTTP/") && status.contains(" 200") -> {
                    while (true) {
                        val h = readLine(ins, 8000) ?: break
                        if (h.isEmpty()) break
                        if (h.lowercase().startsWith(Tr("transfer-encoding:")) && h.lowercase().contains("chunked")) chunked = true
                    }
                }
                status.startsWith("SOURCETABLE") -> throw FatalError(Tr("\"{0}\" bağlama noktası bulunamadı. Listeyi getirip seçin.", p.mount))
                status.contains("401") -> throw FatalError(Tr("Kullanıcı adı veya şifre hatalı (401)"))
                status.contains("403") -> throw FatalError(Tr("Erişim reddedildi (403): hesap süresi / yetki kontrol edin"))
                else -> throw Exception(Tr("Sunucu yanıtı: {0}", status))
            }
        }
        listener.onState(State.CONNECTED, if (p.mode == "NTRIP") Tr("{0} bağlı", p.mount) else Tr("{0}:{1} bağlı", p.host, p.port))
        lastDataAt = System.currentTimeMillis()
        var lastGga = 0L
        val buf = ByteArray(4096)
        val dec = if (chunked) ChunkDecoder() else null
        while (running) {
            val now = System.currentTimeMillis()
            if (p.mode == "NTRIP" && p.ggaSec > 0 && now - lastGga >= p.ggaSec * 1000L) {
                gga()?.let { out.write((it + "\r\n").toByteArray(Charsets.US_ASCII)); out.flush() }
                lastGga = now
            }
            val n = try { ins.read(buf) } catch (_: SocketTimeoutException) { 0 }
            if (n < 0) throw Exception(Tr("Sunucu bağlantıyı kapattı"))
            if (n > 0) {
                lastDataAt = System.currentTimeMillis()
                if (dec != null) dec.feed(buf, n) { b, len -> deliver(b, len) } else deliver(buf, n)
            } else if (System.currentTimeMillis() - lastDataAt > 20_000) {
                throw Exception(Tr("20 sn'dir düzeltme gelmiyor"))
            }
        }
    }

    private fun deliver(b: ByteArray, n: Int) {
        RtcmStats.feed(b, n)
        totalBytes += n
        sink(b, n)
        listener.onData(totalBytes)
    }

    /** HTTP "chunked" kod çözücü (NTRIP 2.0). */
    private class ChunkDecoder {
        private var remaining = 0
        private val head = StringBuilder()
        private var state = 0 // 0 boyut satırı, 1 veri, 2 veri sonu CRLF
        private val out = ByteArray(4096)
        fun feed(b: ByteArray, n: Int, emit: (ByteArray, Int) -> Unit) {
            var i = 0; var o = 0
            while (i < n) {
                when (state) {
                    0 -> {
                        val c = b[i++].toInt().toChar()
                        if (c == '\n') {
                            remaining = head.toString().trim().substringBefore(';').toIntOrNull(16) ?: 0
                            head.setLength(0)
                            state = if (remaining > 0) 1 else 2
                        } else if (c != '\r') head.append(c)
                    }
                    1 -> {
                        val take = minOf(remaining, n - i, out.size - o)
                        System.arraycopy(b, i, out, o, take)
                        i += take; o += take; remaining -= take
                        if (o == out.size) { emit(out, o); o = 0 }
                        if (remaining == 0) state = 2
                    }
                    else -> { val c = b[i++].toInt().toChar(); if (c == '\n') state = 0 }
                }
            }
            if (o > 0) emit(out, o)
        }
    }

    companion object {
        private fun auth(u: String, pw: String) =
            if (u.isEmpty()) "" else "Authorization: Basic " + Base64.getEncoder().encodeToString("$u:$pw".toByteArray(Charsets.UTF_8)) + "\r\n"

        fun request(p: CorrectionProfile, gga: String?): String {
            val sb = StringBuilder()
            if (p.v2) {
                sb.append("GET /${p.mount} HTTP/1.1\r\nHost: ${p.host}:${p.port}\r\nNtrip-Version: Ntrip/2.0\r\n")
                sb.append("User-Agent: NTRIP PegaXCAD/1.0\r\n").append(auth(p.user, p.pass))
                if (gga != null) sb.append("Ntrip-GGA: ").append(gga).append("\r\n")
                sb.append("Connection: close\r\n\r\n")
            } else {
                sb.append("GET /${p.mount} HTTP/1.0\r\nUser-Agent: NTRIP PegaXCAD/1.0\r\n").append(auth(p.user, p.pass))
                sb.append("Accept: */*\r\nConnection: close\r\n\r\n")
            }
            return sb.toString()
        }

        private fun readLine(ins: InputStream, timeoutMs: Long): String? {
            val sb = StringBuilder()
            val until = System.currentTimeMillis() + timeoutMs
            while (System.currentTimeMillis() < until) {
                val c = try { ins.read() } catch (_: SocketTimeoutException) { continue }
                if (c < 0) return if (sb.isEmpty()) null else sb.toString()
                if (c == '\n'.code) return sb.toString().trimEnd('\r')
                sb.append(c.toChar())
                if (sb.length > 2048) return sb.toString()
            }
            return null
        }

        /** Caster'dan bağlama noktası listesini (sourcetable) getirir. Bloklayan çağrı. */
        fun sourcetable(host: String, port: Int, user: String, pass: String): List<Mountpoint> {
            Socket().use { s ->
                s.connect(InetSocketAddress(host, port), 8000)
                s.soTimeout = 1000
                val out: OutputStream = s.getOutputStream()
                out.write(("GET / HTTP/1.0\r\nUser-Agent: NTRIP PegaXCAD/1.0\r\n" + auth(user, pass) +
                    "Accept: */*\r\nConnection: close\r\n\r\n").toByteArray(Charsets.ISO_8859_1))
                out.flush()
                val ins = s.getInputStream()
                val list = ArrayList<Mountpoint>()
                val until = System.currentTimeMillis() + 15000
                while (System.currentTimeMillis() < until) {
                    val line = readLine(ins, 5000) ?: break
                    if (line.startsWith("ENDSOURCETABLE")) break
                    if (line.startsWith("STR;")) {
                        val f = line.split(';')
                        list.add(Mountpoint(f.getOrElse(1) { "" }, f.getOrElse(3) { "" }, f.getOrElse(4) { "" },
                            f.getOrElse(2) { "" }, f.getOrNull(9)?.toDoubleOrNull() ?: Double.NaN,
                            f.getOrNull(10)?.toDoubleOrNull() ?: Double.NaN, f.getOrNull(11) == "1"))
                    }
                }
                return list
            }
        }
    }
}


/**
 * Gelen düzeltme akışının içeriği (tanılama): RTCM 3 çerçeveleri (0xD3, 10 bit uzunluk, CRC-24Q) ayrıştırılır;
 * mesaj türleri ve sayıları, CRC hataları, RTCM dışı veri. Alıcının neden FIX olmadığını anlamaya yarar
 * (ör. eski alıcı MSM mesajlarını (1074…) çözemez → RTCM 3.1 bağlama noktası denenmeli).
 */
object RtcmStats {
    private val buf = ByteArray(1100); private var len = 0
    val counts = java.util.TreeMap<Int, Int>()
    @Volatile var frames = 0; private set
    @Volatile var crcErrors = 0; private set
    @Volatile var junk = 0L; private set
    @Volatile var stationId = -1; private set

    @Synchronized fun reset() { len = 0; counts.clear(); frames = 0; crcErrors = 0; junk = 0; stationId = -1 }

    @Synchronized fun feed(b: ByteArray, n: Int) {
        for (i in 0 until n) {
            val v = b[i]
            if (len == 0 && (v.toInt() and 0xFF) != 0xD3) { junk++; continue }
            if (len < buf.size) buf[len++] = v else { len = 0; continue }
            if (len >= 3) {
                val plen = ((buf[1].toInt() and 0x03) shl 8) or (buf[2].toInt() and 0xFF)
                if ((buf[1].toInt() and 0xFC) != 0 || plen > 1023) { junk += len; len = 0; continue }
                if (len == plen + 6) {
                    val crc = ((buf[plen + 3].toInt() and 0xFF) shl 16) or ((buf[plen + 4].toInt() and 0xFF) shl 8) or (buf[plen + 5].toInt() and 0xFF)
                    if (crc24q(buf, plen + 3) == crc && plen >= 2) {
                        val type = ((buf[3].toInt() and 0xFF) shl 4) or ((buf[4].toInt() and 0xF0) shr 4)
                        counts[type] = (counts[type] ?: 0) + 1; frames++
                        if ((type == 1005 || type == 1006) && plen >= 4) stationId = ((buf[4].toInt() and 0x0F) shl 8) or (buf[5].toInt() and 0xFF)
                    } else crcErrors++
                    len = 0
                }
            }
        }
    }

    private fun crc24q(d: ByteArray, n: Int): Int {
        var crc = 0
        for (i in 0 until n) {
            crc = crc xor ((d[i].toInt() and 0xFF) shl 16)
            for (k in 0 until 8) { crc = crc shl 1; if (crc and 0x1000000 != 0) crc = crc xor 0x1864CFB }
        }
        return crc and 0xFFFFFF
    }

    /** MSM (RTCM 3.2+) mesajı var mı (1071–1137) */
    val hasMsm get() = synchronized(this) { counts.keys.any { it in 1071..1137 } }
    /** Eski (RTCM 3.0/3.1) gözlem mesajları (1001–1004, 1009–1012) */
    val hasLegacy get() = synchronized(this) { counts.keys.any { it in 1001..1004 || it in 1009..1012 } }

    /** Kısa özet: "RTCM 3 · 1005×4 1074×38 … · CRC hatası 0" */
    fun summary(): String = synchronized(this) {
        if (frames == 0) return if (junk > 0) Tr("RTCM 3 çerçevesi bulunamadı ({0} bayt başka biçim: CMR ya da sunucu mesajı olabilir)", junk) else ""
        val kinds = counts.entries.joinToString(" ") { "${it.key}×${it.value}" }
        Tr("RTCM 3 · {0}", kinds) + (if (crcErrors > 0) Tr(" · CRC hatası {0}", crcErrors) else "") +
            (if (hasMsm && !hasLegacy) Tr(" · MSM") else if (hasLegacy && !hasMsm) Tr(" · RTCM 3.1 (eski)") else "")
    }
}
