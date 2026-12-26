package com.pega.sahacad

import java.util.concurrent.CopyOnWriteArrayList
import kotlin.math.abs
import kotlin.math.acos
import kotlin.math.cos
import kotlin.math.sin

/**
 * GNSS alıcısının kendi IMU'sundan gelen eğim (Android'den bağımsız). Alıcı jalonun tepesine sabit olduğu için
 * eğimi doğrudan jalonun eğimidir; IMU kalibrasyonu alıcının içinde (markanın uygulamasında) yapılır, telefonda
 * ayrıca kalibrasyon gerekmez.
 *
 * Kaynak cümle (AlphaGeo T18R, Meridian M50R ve aynı yazılımlı alıcılar, Bluetooth kaydından çözüldü):
 *   $INS.NAVI,saat,enlem,boylam,h,vN,vE,vU,roll,pitch,heading,?,gx,gy,gz,ax,ay,az,?,durum*cs
 * roll / pitch / heading radyandır. Jalon eğimi: cos(eğim) = cos(roll)·cos(pitch).
 *
 * Eğim düzeltmesi (tilt compensation): alıcının IMU'su hizalanınca (durum kodunun üst 16 biti 2) enlem / boylam / h
 * alanları JALON UCUNUN konumudur (elipsoidal h; alıcıya SET,INS.ANTHEIGHT ile verilen yükseklik düşülmüş).
 * Bluetooth kaydında doğrulandı (31.10.2026, M50R): dik jalonda h_INS = h_GGA − 1,900 (ANTHEIGHT 1,9); hizalanmamışken
 * (üst 16 bit 1) konum alanları 0'dır.
 */
object ReceiverTilt {
    /** Bu süreden eski veri kullanılmaz (ms). */
    const val FRESH_MS = 2000L

    @Volatile var rollRad = Double.NaN; private set
    @Volatile var pitchRad = Double.NaN; private set
    @Volatile var tiltDeg = Double.NaN; private set
    /** Alıcının bildirdiği durum kodu (üst 16 bit: IMU / eğim düzeltmesi aşaması). */
    @Volatile var status = 0L; private set
    @Volatile var at = 0L; private set
    /** Jalon ucu (eğim düzeltmeli): enlem, boylam (derece), elipsoidal h (m); hizalanmamışsa NaN. */
    @Volatile var tipLat = Double.NaN; private set
    @Volatile var tipLon = Double.NaN; private set
    @Volatile var tipH = Double.NaN; private set
    /** Alıcının onayladığı IMU anten yüksekliği (SET,INS.ANTHEIGHT yanıtı); bilinmiyorsa NaN. */
    @Volatile var antHeight = Double.NaN
    /** IMU hizalandı mı (eğim düzeltmesi hazır): durum üst 16 bit ≥ 2 ve konum dolu. */
    val aligned get() = (status shr 16) >= 2 && !tipLat.isNaN()
    /** Taze ve hizalı uç konumu var mı. */
    fun tipReady(now: Long = System.currentTimeMillis(), ms: Long = 1200) = aligned && at > 0 && now - at < ms
    /** Bağlantı boyunca INS cümlesi hiç geldi mi. */
    @Volatile var seen = false; private set

    val listeners = CopyOnWriteArrayList<() -> Unit>()

    fun fresh(now: Long = System.currentTimeMillis()) = at > 0 && now - at < FRESH_MS && !tiltDeg.isNaN()

    fun reset() { rollRad = Double.NaN; pitchRad = Double.NaN; tiltDeg = Double.NaN; status = 0; at = 0; seen = false; tipLat = Double.NaN; tipLon = Double.NaN; tipH = Double.NaN; antHeight = Double.NaN }

    /** "#SET,INS.ANTHEIGHT,1.945,OK" ya da "#GET,INS.ANTHEIGHT,1.945" yanıtından onaylı yükseklik. */
    fun fromReply(line: String) {
        val b = line.trim().substringBefore('*'); val p = b.split(',')
        if (p.size >= 3 && (p[0] == "#SET" || p[0] == "#GET") && p[1] == "INS.ANTHEIGHT") {
            if (p[0] == "#SET" && !b.endsWith(",OK")) return
            p[2].toDoubleOrNull()?.let { antHeight = it }
        }
    }

    /** [f]: virgülle bölünmüş gövde ("INS.NAVI", …). Geçerliyse true. */
    fun fromNmea(f: List<String>, now: Long = System.currentTimeMillis()): Boolean {
        if (f.isEmpty() || f[0] != "INS.NAVI" || f.size < 11) return false
        val r = f[8].toDoubleOrNull() ?: return false
        val p = f[9].toDoubleOrNull() ?: return false
        if (r.isNaN() || p.isNaN() || abs(r) > 3.2 || abs(p) > 1.6) return false
        rollRad = r; pitchRad = p
        tiltDeg = tilt(r, p)
        status = f.last().trim().toLongOrNull() ?: 0L
        val la = f[2].toDoubleOrNull() ?: 0.0; val lo = f[3].toDoubleOrNull() ?: 0.0; val hh = f[4].toDoubleOrNull() ?: Double.NaN
        if ((status shr 16) >= 2 && la != 0.0 && lo != 0.0 && abs(la) <= 90 && abs(lo) <= 180) { tipLat = la; tipLon = lo; tipH = hh }
        else { tipLat = Double.NaN; tipLon = Double.NaN; tipH = Double.NaN }
        at = now; seen = true
        for (l in listeners) runCatching { l() }
        return true
    }

    fun tilt(roll: Double, pitch: Double) = Math.toDegrees(acos((cos(roll) * cos(pitch)).coerceIn(-1.0, 1.0)))

    /** Kabarcık göstergesi için eğim yönü (sağa / ileri bileşenler). */
    val dirX: Float get() = if (rollRad.isNaN()) 0f else sin(rollRad).toFloat()
    val dirY: Float get() = if (pitchRad.isNaN()) 0f else sin(pitchRad).toFloat()
}
