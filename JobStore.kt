package com.pega.sahacad

import java.io.ByteArrayInputStream
import java.io.File
import java.io.FileOutputStream
import java.util.Properties
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/**
 * İş (proje): kendi klasöründe çizimler, noktalar, tespit fotoğrafları ve ayarlar. Android'den bağımsız.
 *
 *   isler/<id>/job.properties   ad, tarihler, koordinat / yükseklik sistemi, çizim listesi, etkin çizim
 *   isler/<id>/noktalar.json    noktalar (PointStore biçimi)
 *   isler/<id>/cizimler/        çizimlerin kopyaları (DWG, DXF, NCZ, KML…)
 *   isler/<id>/onbellek/        dönüştürülmüş çizim önbelleği (paylaşılmaz)
 *   isler/<id>/tespit/          fotoğraflı tespitler
 *
 * Paylaşım biçimi .pxd (PegaXCAD iş dosyası): önbellek hariç iş klasörünün ZIP'i.
 */
class Job internal constructor(val dir: File) {
    private val props = Properties()

    init { File(dir, FILE).takeIf { it.exists() }?.inputStream()?.use { props.load(it) } }

    val id: String get() = dir.name
    var name: String
        get() = props.getProperty("name", Tr("İş"))
        set(v) { props.setProperty("name", v.trim().ifEmpty { Tr("İş") }) }
    val created: Long get() = props.getProperty("created")?.toLongOrNull() ?: dir.lastModified()
    val modified: Long get() = props.getProperty("modified")?.toLongOrNull() ?: created
    /** Koordinat sistemi indisi (Crs.list) ve yükseklik sistemi; yoksa null. */
    var crs: Int?
        get() = props.getProperty("crs")?.toIntOrNull()
        set(v) { if (v == null) props.remove("crs") else props.setProperty("crs", "$v") }
    var heightMode: Int?
        get() = props.getProperty("heightMode")?.toIntOrNull()
        set(v) { if (v == null) props.remove("heightMode") else props.setProperty("heightMode", "$v") }

    val pointsFile get() = File(dir, "noktalar.json")
    val drawingsDir get() = File(dir, "cizimler").apply { mkdirs() }
    val cacheDir get() = File(dir, "onbellek").apply { mkdirs() }
    val photosDir get() = File(dir, "tespit").apply { mkdirs() }

    /** Çizimler: dosya adı (cizimler/ içinde). */
    val drawings: List<String>
        get() = (0 until (props.getProperty("drawings")?.toIntOrNull() ?: 0)).mapNotNull { props.getProperty(Tr("drawing.{0}", it)) }
            .filter { File(drawingsDir, it).exists() }
    var active: String?
        get() = props.getProperty("active")?.takeIf { File(drawingsDir, it).exists() }
        set(v) { if (v == null) props.remove("active") else props.setProperty("active", v) }

    /** Çizim dosyasını işe kopyalar (aynı adlı varsa numaralandırır); dosya adını döndürür. */
    /** Çizimi bu adla yazar (varsa üzerine): CAD düzenlemenin çalışma kopyası. */
    fun putDrawing(name: String, bytes: ByteArray): String {
        val fn = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "cizim.dxf" }
        val f = File(drawingsDir, fn); val tmp = File(drawingsDir, "$fn.tmp")
        tmp.writeBytes(bytes); if (!tmp.renameTo(f)) { f.writeBytes(bytes); tmp.delete() }
        if (fn !in drawings) { val list = drawings.toMutableList(); list.add(fn); writeList(list) }
        return fn
    }

    /** [putDrawing] gibi, ama içerik doğrudan dosyaya yazılır (büyük çizim belleğe alınmaz). */
    fun putDrawingWith(name: String, write: (java.io.OutputStream) -> Unit): String {
        val fn = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "cizim.dxf" }
        val f = File(drawingsDir, fn); val tmp = File(drawingsDir, "$fn.tmp")
        tmp.outputStream().use(write); if (!tmp.renameTo(f)) { tmp.copyTo(f, true); tmp.delete() }
        if (fn !in drawings) { val list = drawings.toMutableList(); list.add(fn); writeList(list) }
        return fn
    }

    /** [addDrawing] gibi, ama içerik doğrudan dosyaya yazılır; aynı içerikli dosya varsa onu döndürür. */
    fun addDrawingWith(name: String, write: (java.io.OutputStream) -> Unit): String {
        val tmp = File(drawingsDir, ".yeni_" + System.nanoTime() + ".tmp")
        tmp.outputStream().use(write)
        val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "cizim" }
        var fn = safe; var k = 2
        val base = safe.substringBeforeLast('.'); val ext = safe.substringAfterLast('.', "")
        while (File(drawingsDir, fn).exists()) {
            if (sameFile(File(drawingsDir, fn), tmp)) { tmp.delete(); return fn }
            fn = if (ext.isEmpty()) "$base ($k)" else "$base ($k).$ext"; k++
        }
        val f = File(drawingsDir, fn); if (!tmp.renameTo(f)) { tmp.copyTo(f, true); tmp.delete() }
        val list = drawings.toMutableList(); list.add(fn); writeList(list)
        return fn
    }

    private fun sameFile(a: File, b: File): Boolean {
        if (a.length() != b.length()) return false
        a.inputStream().buffered(1 shl 16).use { x -> b.inputStream().buffered(1 shl 16).use { y ->
            while (true) { val p = x.read(); if (p != y.read()) return false; if (p < 0) return true } } }
    }

    fun addDrawing(name: String, bytes: ByteArray): String {
        val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "cizim" }
        var fn = safe; var k = 2
        val base = safe.substringBeforeLast('.'); val ext = safe.substringAfterLast('.', "")
        while (File(drawingsDir, fn).exists()) {
            if (File(drawingsDir, fn).readBytes().contentEquals(bytes)) return fn     // aynı dosya: yeniden kopyalama
            fn = if (ext.isEmpty()) "$base ($k)" else "$base ($k).$ext"; k++
        }
        File(drawingsDir, fn).writeBytes(bytes)
        val list = drawings.toMutableList(); list.add(fn); writeList(list)
        return fn
    }

    /** Serbest ayar (ör. çizime özel patlatılan bloklar). */
    fun prop(key: String): String? = props.getProperty(key)
    fun setProp(key: String, v: String?) { if (v == null) props.remove(key) else props.setProperty(key, v) }

    fun removeDrawing(fn: String) {
        File(drawingsDir, fn).delete()
        writeList(drawings.filter { it != fn })
        if (active == fn) active = drawings.firstOrNull()
    }

    private fun writeList(list: List<String>) {
        (0 until 1000).forEach { props.remove(Tr("drawing.{0}", it)) }
        props.setProperty("drawings", "${list.size}")
        list.forEachIndexed { i, s -> props.setProperty(Tr("drawing.{0}", i), s) }
    }

    /** Nokta sayısı (dosyayı ayrıştırmadan, kaba). */
    fun pointCount(): Int = if (!pointsFile.exists()) 0 else Regex("\"id\"\\s*:").findAll(pointsFile.readText()).count()

    internal fun stampCreated() { props.setProperty("created", "${System.currentTimeMillis()}") }

    fun save() {
        props.setProperty("modified", "${System.currentTimeMillis()}")
        dir.mkdirs()
        FileOutputStream(File(dir, FILE)).use { props.store(it, Tr("PegaXCAD is")) }
    }

    companion object { const val FILE = "job.properties" }
}

object JobStore {
    /** Paylaşım uzantısı (PegaXCAD iş dosyası). Eski test sürümlerinin .sahacad dosyaları da açılır. */
    const val EXT = "pxd"
    const val OLD_EXT = "sahacad"

    fun root(filesDir: File) = File(filesDir, "isler").apply { mkdirs() }

    fun list(filesDir: File): List<Job> = (root(filesDir).listFiles() ?: emptyArray())
        .filter { File(it, Job.FILE).exists() }.map { Job(it) }.sortedByDescending { it.modified }

    fun get(filesDir: File, id: String?): Job? = id?.let { File(root(filesDir), it) }?.takeIf { File(it, Job.FILE).exists() }?.let { Job(it) }

    fun create(filesDir: File, name: String): Job {
        var dir: File
        var t = System.currentTimeMillis()
        do { dir = File(root(filesDir), "is_$t"); t++ } while (dir.exists())
        dir.mkdirs()
        val j = Job(dir)
        j.name = name
        j.stampCreated()
        j.save()
        return j
    }

    fun delete(job: Job) { job.dir.deleteRecursively() }

    /**
     * İlk açılış (iş yapısı öncesi sürümden): eski noktalar, tespit fotoğrafları ve son çizim
     * "Önceki çalışma" işine taşınır. Bir şey taşındıysa işi döndürür.
     */
    fun migrate(filesDir: File, lastDrawing: File?, lastName: String?): Job? {
        if (list(filesDir).isNotEmpty()) return null
        val oldPoints = File(filesDir, "points.json")
        val oldPhotos = File(filesDir, "tespit")
        val hasPhotos = oldPhotos.isDirectory && (oldPhotos.listFiles()?.isNotEmpty() == true)
        val hasDrawing = lastDrawing?.exists() == true
        if (!oldPoints.exists() && !hasPhotos && !hasDrawing) return null
        val j = create(filesDir, Tr("Önceki çalışma"))
        if (oldPoints.exists()) oldPoints.copyTo(j.pointsFile, overwrite = true).also { oldPoints.renameTo(File(filesDir, "points_isler_oncesi_yedek.json")) }
        if (hasPhotos) oldPhotos.listFiles()?.forEach { it.copyTo(File(j.photosDir, it.name), overwrite = true) }
        if (hasDrawing) {
            val nm = (lastName ?: Tr("son çizim")).substringBeforeLast('.') + ".dxf"
            j.active = j.addDrawing(nm, lastDrawing!!.readBytes())
        }
        j.save()
        return j
    }

    /** .pxd: önbellek hariç iş klasörü ZIP'i. */
    fun export(job: Job, out: File) {
        out.parentFile?.mkdirs()
        ZipOutputStream(FileOutputStream(out)).use { z ->
            job.dir.walkTopDown().filter { it.isFile }.forEach { f ->
                val rel = f.relativeTo(job.dir).invariantSeparatorsPath
                if (rel.startsWith("onbellek/")) return@forEach
                z.putNextEntry(ZipEntry(rel)); f.inputStream().use { it.copyTo(z) }; z.closeEntry()
            }
        }
    }

    /** Dosya bir .pxd iş arşivi mi (kökte job.properties). */
    fun isArchive(bytes: ByteArray): Boolean {
        if (bytes.size < 4 || bytes[0] != 'P'.code.toByte() || bytes[1] != 'K'.code.toByte()) return false
        return runCatching {
            ZipInputStream(ByteArrayInputStream(bytes)).use { z ->
                while (true) { val e = z.nextEntry ?: break; if (e.name == Job.FILE) return true }
                false
            }
        }.getOrDefault(false)
    }

    /** .pxd içe aktarma: yeni iş klasörüne açılır (ad çakışırsa "(2)" eklenir); zip-slip korumalı. */
    fun import(filesDir: File, bytes: ByteArray): Job {
        if (!isArchive(bytes)) throw IllegalStateException(Tr("Geçerli bir .{0} iş dosyası değil", EXT))
        val j = create(filesDir, Tr("içe aktarılıyor"))
        try { return unpack(filesDir, j, bytes) } catch (e: Exception) { j.dir.deleteRecursively(); throw e }
    }

    private fun unpack(filesDir: File, j: Job, bytes: ByteArray): Job {
        val base = j.dir.canonicalFile
        var total = 0L
        ZipInputStream(ByteArrayInputStream(bytes)).use { z ->
            while (true) {
                val e = z.nextEntry ?: break
                if (e.isDirectory) continue
                val f = File(base, e.name).canonicalFile
                if (!f.path.startsWith(base.path + File.separator)) throw IllegalStateException(Tr("Geçersiz dosya yolu: {0}", e.name))
                f.parentFile?.mkdirs()
                FileOutputStream(f).use { o ->
                    val buf = ByteArray(65536)
                    while (true) { val n = z.read(buf); if (n < 0) break; total += n
                        if (total > 2_000_000_000L) throw IllegalStateException(Tr("Arşiv çok büyük")); o.write(buf, 0, n) }
                }
            }
        }
        val imported = Job(j.dir)
        val names = list(filesDir).filter { it.id != imported.id }.map { it.name }.toSet()
        var nm = imported.name; var k = 2
        while (nm in names) { nm = "${imported.name} ($k)"; k++ }
        imported.name = nm
        imported.save()
        return imported
    }
}
