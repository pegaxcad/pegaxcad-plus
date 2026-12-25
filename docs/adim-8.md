# Adım 8: referanslar, pafta ve çıktı

Şartname: Bölüm 9'un referans dosyaları ve Bölüm 11. Testler: `npm run test:adim8` (ekrandan; bölümleri `referans`, `pafta`, `cikti`), `cargo test -p pegax-project --test referans --test pafta`, `cargo test -p pegax-plot`. Örnekler `testdata/referans` (üreteç `referans/sentetik_referans.py`). Donanım [README](../README.md)'dedir.

21 ölçütün 21'i geçti.

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T9.10 | ED50 referans TUREF projede | geçti | PROJ (pyproj) ile en büyük fark 0,15 mm; yöntem ve beklenen doğruluk (± 2 m) panelde yazılı |
| T9.11 | DWG, DXF, NCZ, görüntü; yüklü, bulunamadı, güncellenmiş | geçti | yolu düzeltilen kayıp dosya yüklendi; biçimlerin hepsi Rust: `referans.rs` |
| T9.12 | Kırpma: dikdörtgen, çokgen, ters | geçti | ekrandaki kenarlar okunarak |
| T9.13 | Referans katmanı projede saklanır | geçti | dosya değiştikten sonra da kapalı kaldı |
| T9.14 | Diskteki değişiklik | geçti | en geç 3 s'de durum çubuğunda; tek tıkla yenilendi |
| T9.15 | Çizime işleme (bind) | geçti | tek adım, geri alındı; katmanlar `ad$0$katman` |
| T9.16 | GeoTIFF; koordinatsız görüntü | geçti | GeoTIFF yerinde; kroki dört noktayla, nokta başına artıkla |
| T11.01 | 2,5 mm yazı | geçti | 1/1000'de 2,498, 1/500'de 2,498 mm (1200 nokta/inç sayfada) |
| T11.02 | 1/1000'de 100 m | geçti | uçtan uca 100,118 mm; çizginin iki yuvarlak ucu (0,13 mm) düşülünce 99,988 mm |
| T11.03 | 100 paftalık toplu PDF | geçti | 2,6 s arka planda; o sırada 417 düzenlemenin en uzunu 4,7 ms (Rust); arayüzde kare aralığı ~21 ms |
| T11.04 | GeoPDF koordinatı | geçti | 0,1 mm (Rust) |
| T11.05 | Pafta sekmesi | geçti | ekle, adlandır, kopyala, sırala, sil |
| T11.06 | Çokgen, dönük, kilitli pencere | geçti | kilitli görünüm sürüklenince durdu |
| T11.07 | Antet alanları, içindekiler | geçti | metinler Rust: `pafta.rs` |
| T11.08 | Ulusal bölümleme | geçti | `M23-b-02-b-3-d`; adlar, komşular ve köşeler Rust: `pafta.rs`, `pegax-plot/src/index.rs` |
| T11.09 | Yol boyunca plan ve boy kesit | geçti | Rust: `pafta.rs` |
| T11.10 | Sayfa ayarı | geçti | iki pafta aynı ayarı paylaştı; başka projeden alındı |
| T11.11 | Çizgi tablosu, gri, siyah-beyaz | geçti | gri ve siyahta renkli piksel 0 |
| T11.12 | PDF yazısı, yer imi, katman | geçti | |
| T11.13 | PNG, TIFF, SVG | geçti | 100 → 200 nokta/inçte piksel iki katı |
| T11.14 | Yazdır penceresi | geçti | ölçek ve konum önizlemeyi yeniler; A4 ve A3 aynı işte kendi boyunda, boş sayfasız basıldı |

## Şartname satırları
**Tamam:** iki bölümün bütün satırları; aşağıdaki sınırlarla.

**Sınırlı ya da ayrı davranan**
- **Yazıcı** sistemin yazdırma penceresinden seçilir. Yazıcıya sayfanın görüntüsü (en çok 300 nokta/inç) gider; vektör baskı için PDF yazılıp basılır. Gerçek yazıcıda denenmedi, tarayıcının PDF'e baskısıyla ölçüldü.
- **Beklenen doğruluk** EPSG'nin yazdığı değerdir; dönüşümün matematiği PROJ ile aynıdır, ED50'nin kendisi yerelde birkaç metre sapabilir.
- **Referans çizim** görüntülenir, yakalanır ve basılır; nesneleri seçilip düzenlenemez, önce çizime işlenir. Görüntü çizime işlenemez.
- **En kesit paftaları** eskisi gibi Pafta panelinden (hızlı pafta) ve şablonla üretilir; pafta setine pencere olarak girmez.
- **Kâğıt boyu** yazı ve blokta nesnenin, ölçü ve etikette stilin özelliğidir.

## Yapı
1. **Ölçek bilen boy** (`pegax_edit::paper`): çizimin bir ölçeği vardır. Yazı ve sembol kâğıt boyunu (mm) taşır, ölçü ve etiket stilinindir. Pafta penceresi başka ölçekteyse aynı düzenleyicide geçici olarak o ölçeğe geçilir, çizim alınır, geri sarılır: ayrı bir yol yoktur.
2. **Pafta** (`pegax_plot::layout`): sayfa ayarı, antet alanları, pencereler (dikdörtgen ya da çokgen; plan ya da boy kesit), pafta seti, içindekiler, ulusal bölümleme, yol boyunca plan ve boy kesit. PDF'e katman, yer imi, coğrafi ölçü (GeoPDF), çizgi tablosu.
3. **Görüntü** (`pegax-raster`): PDF sayfasından PNG, TIFF, SVG; altlık olarak PDF, GeoTIFF, PNG, JPEG. Ekrandaki pafta, yazılacak PDF'in resmidir: ikinci bir çizici yoktur.
4. **Referanslar** (`pegax_project::refs`): liste projededir; çizim ayrı tampondadır, kendi katman görünürlüğüyle. Koordinat dönüşümü `reproject` ve `pegax_crs`'tir.
5. **Arayüz**: alt sekmeler (Model, paftalar), pafta ekranı, referans paneli, toplu çıktı kuyruğu.

