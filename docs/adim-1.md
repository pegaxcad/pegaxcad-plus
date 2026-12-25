# Adım 1 sonuçları: arayüz (Bölüm 1) ve görüntüleme (Bölüm 3)

Donanım [README](../README.md)'dedir: 4 çekirdekli bulut makinesi, ekran kartı yok (çizimi işlemci yapar). Testler: `npm run test:adim1`, `npm run test:milyon`, `app/tests/adim1-acilis.sh`.

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T1.01 | Çalışma düzeni | geçti | Parsel sekmesi seçimle açıldı, seçim kalkınca kapandı, önceki sekmeye (Çiz) dönüldü |
| T1.02 | Komut arama | geçti | “ote”, “offset”, “ötele”: üçünde de ilk sırada; en uzun 4 ms (sınır 30). Komutun başlığı tasarımdaki gibi “Ofset”tir |
| T1.03 | Bağlam çubuğu | geçti | parsel, çizgi ve nokta için tanımlı listeler |
| T1.04 | Paneller | geçti | taşınan panel yeniden açılışta aynı pikselde |
| T1.05 | Çalışma alanları | geçti | panellerin yeri ve sekme birebir |
| T1.06 | Tema | geçti | koyu temada README'nin dokuz rengi aynı. Açık temanın README değeri yoktur; metin karşıtlığı 17.1 ve 6.0 |
| T1.07 | Çizgi kalitesi | **kaldı** | daire: en çok 0.13 piksel sapma (köşe yok). İkiz çizgi 1:1'de ayrılmıyor: 0,1 mm, 96 dpi ekranda 0,38 pikseldir. 10:1'de ayrı, aralık 0.105 mm |
| T1.08 | Soluklaşma | geçti | opaklık 0.399 |
| T1.09 | Vurgulama | geçti | +1.00 piksel, parlaklık ×1.20, seçili #4CC9F0, tutamaç 8 piksel |
| T1.10 | Yazı tipi | geçti | ondalık noktaların yatay farkı 0.000 piksel |
| T1.11 | Dil | geçti | 2057 anahtar; 19 ekranda 22 271 metin, Türkçe kalan 0 |
| T1.12 | Tasarıma uyum | **kaldı** | fark listesi boş değil (aşağıda) |
| T1.13 | Açılış | **kısmen** | soğuk 1.20–1.29 s; kurulumdan sonraki ilk açılış 2.12–2.26 s (sınır 2 s). Linux'ta ölçüldü |
| T1.14 | Tepki, 1M nesne | geçti | ortanca 2.4 ms, %95'i 6.9 ms, en uzun 13.3 ms (sınır 16) |
| T3.01 | Yakınlaştırma türleri | geçti | tümü %94.0, seçilen %80.0, 1/500 = 7.559 piksel/m |
| T3.02 | Tümünü göster, 1M nesne | **kaldı** | ortanca 210–219 ms, en uzun 256 ms (sınır 100); ekran kartlı makinede ölçülmedi |
| T3.03 | Sınırsız kaydırma | geçti | kapsamın 529 katı |
| T3.04 | Büyük koordinat | geçti | okuma hatası 1.1e-11 m, titreme 0.00 piksel |
| T3.05 | Kayıtlı görünüm | geçti | yer farkı 0.0000 m, ölçek ve katmanlar aynı |
| T3.06 | Çoklu pencere | geçti | dört pencerede ayrı katman görünürlüğü |
| T3.07 | Bağlı pencereler | geçti | 45 yerin hepsinde aynı karede; km farkı doğruda 1e-5 m, kurpta 0.0037 m |
| T3.08 | Görüntü kümesi | geçti | geri alınca 0 bayt fark |
| T3.09 | Çizim sırası | geçti | taramanın üstünde yazı 0 → 36 902 piksel |
| T3.10 | Pencere ayarları | geçti | 1. pencerede 2778 → 1501 piksel, 2. pencerede değişmedi |
| T3.11 | Kuzey oku, ölçek çubuğu | geçti | ok sapması 0.000°, coğrafi kuzey 0.5457° (pyproj 0.5457°), çubuk 75.6 / 76.5 piksel |
| T3.12 | Arka plan haritası | geçti | 0.060 m. Karolar yapaydır, gerçek harita sunucusu denenmedi |
| T3.13 | Ölçeğe göre ekran | geçti | 100.00 mm (hesapla; cetvelle ölçülmedi) |

## `1-Main.png` ile farklar
**Şartnamenin eklettikleri:** sağ üstte şerit sekmeleri; durum çubuğunda seçim ve çit modu, katman, ölçek; “3B” sekmesi; özelliklerde “Değiştir” bölümü.

**Görünüş**
- Seçili parselin bütün kenar boyları yazılı; tasarımda yalnız üst kenar.
- Koordinat kareleri her 100 m'de; tasarımda seyrek.
- Çizim içi yazılar Inter; tasarımda serifli. Parsel adı tasarımda kalın ve ortalı.
- Ana eşyükselti çizgileri tasarımda daha belirgin.
- Bağlam çubuğu birkaç piksel daha geniş, tutamaçlar bir iki piksel daha küçük.
- Ölçek çubuğu ve kuzey oku birkaç piksel ayrı yerde.
- Katman karesi gri (çizimdeki renk); tasarımda camgöbeği.
- Orto kapalı; tasarımda açık. İmleç görünüyor.

**Veri ve hesap**
- Sistem adı “ITRF96 TM30” (Kotlin kitaplığındaki ad); tasarımda “TUREF / TM30”.
- Kübaj +3 155.6 m³ (platform +922.10); tasarımda +4 524.7 m³ (+922.50). Kot aralığı ve köşe kotları yüzey hesabındandır.
- Yüzey adı ESYUKSELTI, dosya .dxf, 11 katman, 3 nokta; tasarımda Zemin_TIN, .dwg, 9 ve 1 284.
