package com.pega.sahacad

/**
 * Firma bilgileri: açılış ekranında ve "Hakkında" penceresinde gösterilir.
 * Boş bırakılan alanlar ekranda hiç görünmez; doldurmak için yalnızca bu dosyayı düzenleyin.
 */
object Brand {
    const val SHORT = "PEGAX G.E"
    const val FULL = "PEGAX G.E"
    const val CITY = ""
    const val TAGLINE = "Harita · Ölçme · Mühendislik"

    // İletişim (boşsa gösterilmez)
    const val PHONE = ""
    const val EMAIL = "info@pegaxcad.com"
    const val WEB = ""
    const val ADDRESS = ""
    /**
     * Google Play lisans anahtarı (Play Console › uygulama › Para kazanma kurulumu › Lisanslama: "Base64 kodlu RSA
     * ortak anahtarı"). Satın alma imzaları bununla doğrulanır. Boşsa imza denetimi atlanır (yalnızca geliştirme).
     */
    const val PLAY_LICENSE_KEY = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAttyG31asM5i0vbE6NGQmTUh8eQCK8Cp0XtmKiQ/+V7ce1UtV4yd4oFPdRbDGxc5iCm0EnYZwd9vUdugkUIg0lv8oRh5h7qDkoOPVFqMOu16far1ECfXJfuI3WlRFib9LNw/XcZ8GYzrqyO7AYSj4WGoSI51RSaKBDC47ARZHTG5zCorCnAkrYxsPIIPdPWzkTti4cGZdvwl6h/3cdnj5bQA1H+GN3lpEK9hgr8sTFOuk6amP2l8fAQlomt9vH0oMQUfeSBOJpX7l+lz4Ppjq4gfgAdfCh6awUDF646u4ZnkXvMvROm8cmzB+Xp2+PVq3HomUf9e4KESl4vAOiwDS2wIDAQAB"

    fun contactLines(): List<String> = listOf(
        if (PHONE.isNotBlank()) Tr("Tel  {0}", PHONE) else "",
        if (EMAIL.isNotBlank()) Tr("E-posta  {0}", EMAIL) else "",
        if (WEB.isNotBlank()) WEB else "",
        ADDRESS
    ).filter { it.isNotBlank() }
}
