# Adım 2 sonuçları: komut altyapısı (Bölüm 2) ve geri alma, bağımlılık (Bölüm 17)

Donanım [README](../README.md)'dedir. Testler: `npm run test:adim2` (T2.xx, T17.04), `cargo test -p pegax-project --test gerial` (T17.01, T17.03, T17.05, T17.06), `cargo test -p pegax-graph` (T17.02).

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T2.01 | Tek komut kaydı | geçti | kayıtta olmayan öğe 0; 190 komut. Bakılan: menü 213, şerit 94, bağlam çubuğu 4, durum çubuğu 4, sağ tık 22 öğe |
| T2.02 | Otomatik tamamlama | geçti | 30 ilk harfte en uzun 5.7 ms (sınır 30) |
| T2.03 | Yazım düzeltme | geçti | POLYLNE → Polyline, cizgi → Çizgi, ofset ve OTELE → Ofset: hepsi ilk öneri |
| T2.04 | İki dil | geçti | 186 komutun Türkçe ve İngilizce adı aynı kayda gider (4'ü o anda kapalıydı); 21 araç iki adıyla başlatıldı |
| T2.05 | Seçenekler | geçti | Kapat düğmesi ve K harfi: köşeler bit bit aynı |
| T2.06 | Hesaplı giriş | geçti | `12.5*2+0.3` → 25.300000000 m |
| T2.07 | Tekrar | geçti | Enter ve Boşluk yineler; yarıçap 7.5 varsayılan gelir |
| T2.08 | Geçmiş | geçti | F2 ile 35 → 226 piksel; satıra tıklanınca komut yeniden başlar |
| T2.09 | Makro | geçti | beş adım F4'e bağlandı; sonuç elle yapılanla bit bit aynı, geçmişte tek adım |
| T2.10 | Kısayollar | **kaldı** | 46 kısayol doğru; 11'inin komutu henüz yok (aşağıda) |
| T2.11 | Kısayol çakışması | geçti | uyarı çıkar, onaysız atanmaz |
| T2.12 | Esc | geçti | 3 parça kalır, yarım parça gider |
| T2.13 | Geri adım | geçti | son köşe geri alınır, komut sürer |
| T2.14 | Şeffaf komut | geçti | yakınlaştırma ve katman kapatma sırasında çizgi sürdü |
| T2.15 | Geçersiz girdi | geçti | “abc”: uyarı yazılır, istem yanıp söner ve aynı kalır |
| T2.16 | Sağ tık menüleri | geçti | beş menü tablodaki sırayla |
| T2.17 | Shift+sağ tık | geçti | 8 yakalama türü; Merkez, daireye gelince merkezi verir |
| T2.18 | Tekerlek | geçti | 20 içeri 20 dışarı: 1.1e-9 piksel |
| T2.19 | Orta tuş | geçti | kaydırmada sapma 8.9e-9 piksel; çift tık bütün çizimi gösterir |
| T17.01 | Tutarlılık | geçti | 1000 komut, 1000 geri alma, 1000 yineleme: her adımda türetilen sonuçlar sıfırdan hesaplananla aynı |
| T17.02 | Döngü | geçti (yalnız graf) | bağ reddedilir, zincir “a → b → a” diye verilir. Arayüzde döngü kurabilecek bir bağ olmadığından ekranda gösterilmesi denenmedi |
| T17.03 | Artan hesap | **kısmen** | nokta taşınınca zincirdeki her düğüm 1 kez, ötekiler 0 kez hesaplanır. Ama yüzey düğümü bütün üçgenleri yeniden kurar; “yalnız etkilenen üçgenler” sağlanmıyor |
| T17.04 | Güncel değil işareti | geçti | işaret 197 ms'de çıktı; sonuçların parlaklığı %35'e indi, bitince geri geldi. Gecikme yapaydır (2.5 s) |
| T17.05 | Deterministik | geçti | iki açılışta bit bit aynı |
| T17.06 | Elle ayar korunur | geçti | taşınan etiket yerinde kaldı, yazısı yenilendi |

## Komutu henüz olmayan kısayollar
| Kısayol | Komut | Geleceği adım |
|---|---|---|
| F11 | yakalama izleme | 3 |
| SPL, S, CHA, PE | spline, esnet, pah, polyline düzenle | 4 |
| I, B, MT, DT, DIM, MLD | blok ekle, blok tanımla, yazılar, ölçü, işaret çizgisi | 6 |

Bu adlar ayrılmıştır: yazılınca hangi adımda geleceği söylenir, başka komuta atanamaz. Tek satırlı yazı şimdi `T` iledir.

## Şartname satırları
**Tamam:** komut girme, otomatik tamamlama, yazım düzeltme, iki dil, seçenekler, hesaplı giriş, yineleme, geçmiş, makro; profiller (çoğaltma, dışa ve içe aktarma), çakışma uyarısı; fare tablosu; ortak akış; beş sağ tık menüsü; işlem geçmişi penceresi; bağlı alan ve uzunluk etiketi; güncel değil işareti.

**Eksik ya da ayrı davranan**
- **Netcad profili:** ayrı profil var, ama tuş eşlemesi verilmediği için AutoCAD ile aynıdır.
- **Tutamaç menüsü:** köşe işlemleri vardır; Bölüm 7'nin öteki işlemleri Adım 4'tedir.
- **Modül ve arazi panelleri:** sağ tık orada menü açmaz, eskisi gibi çizimi bitirir. Ortak istem de yalnız çizim komutlarındadır.
- **Yazım yanlışı:** Enter öneriyi kendiliğinden çalıştırmaz; ok tuşu ya da tıklama gerekir.
- **Makro:** noktalar kaydedildiği koordinatla yinelenir. Hesap panellerindeki işlemler kaydedilmez.
- **Bağlı etiket:** DWG, DXF ve NCZ'ye düz yazı olarak gider; bağ proje dosyasında kalır, kaydederken söylenir.
