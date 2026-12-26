# PegaXCad+ arayüz tasarımı, sürüm 2

Bu klasör ana ekran, renk, simge, düğme ve logo için geçerli kaynaktır. `tasarim/ekranlar` ile çeliştiği yerde bu klasör esas alınır. Eski klasördeki modül ekranlarının yerleşimi ve hesap mantığı geçerlidir, görünümleri sırayla yenilenecek.

| Dosya | İçerik |
| --- | --- |
| `ana-ekran.png` | Hedef görünüm, 1920 × 1080 ekranın 2 kat çözünürlüğü |
| `ana-ekran.html` | Tarayıcıda açılan kaynak. Ölçüler ve stiller buradan okunur |
| `simge-ve-dugme.png`, `.html` | Simge ailesi, altı düğme durumu, ipucu kutusu |
| `tokens.css` | Renk ve yazı değişkenleri |
| `simgeler/buyuk-32` | Şeridin büyük düğmeleri, 32 px |
| `simgeler/kucuk-16` | Küçük düğmeler, proje ağacı, durum çubuğu, 16 px |
| `simgeler/genel` | Arama, göz, kilit gibi genel simgeler (Tabler Icons, MIT, lisansı yanında) |
| `logo` | SVG, PNG ve Windows `.ico` |

## Ölçüler (px, %100 ölçek)

| Bölüm | Ölçü |
| --- | --- |
| Başlık çubuğu | 38 |
| Şerit sekmeleri | 30 |
| Şerit | 98 (büyük düğme 73, küçük düğme 24) |
| Sol panel | 266 geniş |
| Sağ panel | 342 geniş |
| Görünüm başlığı | 28 |
| Komut satırı | 30 |
| Durum çubuğu | 28 |
| Arayüz yazısı | Inter 12/16, etiket 11-11.5 |
| Sayılar | JetBrains Mono 11-12 |

## Kurallar

1. Simgeler SVG olarak kullanılır ve yeniden çizilmez. 16 ve 32 px dışında boyut verilmez; yüksek DPI ekranda SVG kendisi ölçeklenir.
2. Simge renkleri sabittir: beyaz var olan geometri, camgöbeği komutun sonucu, turuncu zemin ve hacim, kırmızı silinen, gri yardımcı. `durum-*` simgeleri `currentColor` kullanır.
3. Yeni simge gerekirse aynı kurala göre çizilir ve onaya sunulur. Başka setten simge eklenmez.
4. Inter ve JetBrains Mono uygulamaya gömülür (ikisi de OFL lisanslı). İnternetten yüklenmez.
5. Pencere daralınca şerit grupları sağdan başlayarak küçülür: büyük düğme küçüğe, küçük düğme yalnız simgeye döner. Hiçbir komut kaybolmaz.
6. Ekrandaki sayılar örnektir. Uygulamada yazılmaz, hesap motorundan gelir. Motorda karşılığı olmayan panel boş durumuyla gösterilir; sahte değer konmaz.
7. Karşılığı henüz yazılmamış komutun düğmesi "kullanılamaz" durumunda ve ipucunda "Hazırlanıyor" yazısıyla durur.
