# Adım 8 planı: referanslar, pafta, çıktı (Bölüm 9'un referans dosyaları, Bölüm 11)

## Plan
1. **Ölçek bilen boy** (`pegax_edit::paper`): çizimin bir ölçeği vardır. Yazı ve sembol kâğıt boyunu (mm) taşır, ölçü ve etiket stilinindir. Pafta penceresi başka ölçekteyse aynı düzenleyicide geçici olarak o ölçeğe geçilir, çizim alınır, geri sarılır: ayrı bir yol yoktur.
2. **Pafta** (`pegax_plot::layout`): sayfa ayarı, antet alanları, pencereler (dikdörtgen ya da çokgen; plan ya da boy kesit), pafta seti, içindekiler, ulusal bölümleme, yol boyunca plan ve boy kesit. PDF'e katman, yer imi, coğrafi ölçü (GeoPDF), çizgi tablosu.
3. **Görüntü** (`pegax-raster`): PDF sayfasından PNG, TIFF, SVG; altlık olarak PDF, GeoTIFF, PNG, JPEG. Ekrandaki pafta, yazılacak PDF'in resmidir: ikinci bir çizici yoktur.
4. **Referanslar** (`pegax_project::refs`): liste projededir; çizim ayrı tampondadır, kendi katman görünürlüğüyle. Koordinat dönüşümü `reproject` ve `pegax_crs`'tir.
5. **Arayüz**: alt sekmeler (Model, paftalar), pafta ekranı, referans paneli, toplu çıktı kuyruğu.

## Test listesi
| No | Kabul |
|---|---|
| T9.10 | ED50 referans TUREF projede pyproj ile 1 mm içinde |
| T9.11 | DWG, DXF, NCZ, görüntü eklenir; durum yüklü, bulunamadı, güncellenmiş |
| T9.12 | Kırpma: dikdörtgen, çokgen, ters |
| T9.13 | Referans katmanı kapatılır, projeye yazılır, referans değişince korunur |
| T9.14 | Dosya diskte değişince bildirim, tek tıkla yenileme |
| T9.15 | Bağlama (bind) tek adımda, geri alınır |
| T9.16 | GeoTIFF kendi yerinde; koordinatsız görüntü noktalarla, artık hatayla |
| T11.01 | 2,5 mm yazı 1/1000 ve 1/500 penceresinde 2,5 ± 0,05 mm |
| T11.02 | 1/1000'de 100 m, 100 ± 0,1 mm |
| T11.03 | 100 paftalık toplu PDF arka planda, arayüz kilitlenmez |
| T11.04 | GeoPDF koordinatı 1 cm içinde |
| T11.05 | Pafta sekmesi: ekle, yeniden adlandır, kopyala, sırala |
| T11.06 | Çokgen, dönük ve kilitli pencere |
| T11.07 | Antet alanları dolar; içindekiler paftası |
| T11.08 | Ulusal bölümleme: adlar, komşular, köşe koordinatları |
| T11.09 | Yol boyunca plan ve altında boy kesit |
| T11.10 | Sayfa ayarı adla saklanır, başka projeden alınır |
| T11.11 | Çizgi tablosu: renge ve katmana göre kalınlık, tek renk, gri |
| T11.12 | PDF yazısı aranır, yer imi ve katmanlar vardır |
| T11.13 | PNG, TIFF, SVG; çözünürlük |
| T11.14 | Yazdır penceresi: önizleme |
