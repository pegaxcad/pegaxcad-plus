# Adım 3 sonuçları: seçim (Bölüm 4) ve yakalama (Bölüm 5)

Donanım [README](../README.md)'dedir (ekran kartsız). Testler: `npm run test:adim3` (ekrandan), `cargo test -p pegax-edit --test secim`, `cargo test -p pegax-project --test yakalama`. Süreler: `cargo run --release -p pegax-edit --example sure 1000000`.

45 ölçütten 44'ü geçti; T4.26 kısmen.

## Seçim
| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T4.01 | Üzerine gelme | geçti | 1M nesnede ortanca 6.2 ms, %95'i 8.5 ms (sınır 16) |
| T4.02 | Seçim kutusu | geçti | 6 px kutu 5 px'tekini alır, 8 px'tekini almaz; 12 px kutu 8'i alır, 14'ü almaz |
| T4.03 | En yakın kazanır | geçti | 0,5 pikseldeki seçildi, iki yönden de |
| T4.04 | Seçim döngüsü | geçti | üç çizgi sırayla geldi; ipucu “Çizgi · KAT +2” |
| T4.05 | Kilitli | geçti | seçilmez, kilit simgesi çıkar, nedeni yazılır |
| T4.06 | Çift tık | geçti | yazıda metin, blokta öznitelik, parselde ad ve alan |
| T4.07 | Pencere | geçti | içindekiler 4, değenler 9 nesne, birebir |
| T4.08 | Kesişen | geçti | yalnız sınır kutusuna değen pencere seçmez |
| T4.09 | Kement | geçti | iki yönde de beklenen liste |
| T4.10 | Çit şekilleri | geçti | beş şeklin listesi birebir |
| T4.11 | Çit modları | geçti | İçinde 4, Kesişen 9, Kırp 9, Dışında 8, Dışında ve kesişen 13, Dışını kırp 13 nesne; birebir |
| T4.12 | Kırp modu | geçti | parsel sınırında kesilen çizgi 1e-9 m içinde; silme önce gösterilir, Enter ile uygulanır |
| T4.13 | Çit düzenleme | geçti | köşe taşındı; kaydedilip geri çağrılınca aynı |
| T4.14 | Modlar | geçti | dört kip, Shift, Ctrl+Shift, boşluğa tık, Esc |
| T4.15 | Nesne önce | geçti | seçim sorulmaz |
| T4.16 | Komut önce | geçti | sağ tık seçimi bitirir, komut sürer |
| T4.17 | Önceki ve son | geçti | P ve L (Türkçede Ö ve S de) doğru kümeler |
| T4.18 | Seçim geçmişi | geçti | Ctrl+Shift+Z her adımda önceki küme; çizimin geri alması değişmez |
| T4.19 | Benzerini seç | geçti | katman 6, renk 2, ikisi 1, yalnız tür 11 nesne |
| T4.20 | Sorgu dili | geçti | 40 doğru ifade; 10 yanlış ifadede hata yeri; ekranda altı çizili |
| T4.21 | Mühendislik sorguları | geçti | altı örnek sorgu, bağımsız hesapla aynı liste |
| T4.22 | Kayıtlı sorgu | geçti | sağ tıktan aynı sonuç |
| T4.23 | Gruplar | geçti | üyeye tık grubu, grup seçimi kapalıyken tek üyeyi seçer |
| T4.24 | Canlı küme | geçti | 1 → 2 → 1; ara kare yok |
| T4.25 | Seçim özeti | geçti | sayılar doğru; Poligon'a tıklayınca 2 parsel kalır |
| T4.26 | Hız | **kısmen** | aşağıda |

## Yakalama, izleme, koordinat girişi
| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T5.01 | Yakalama türleri | geçti | her tür 1e-9 m içinde |
| T5.02 | Harita yakalamaları | geçti | “Nokta P47 · Z 922.52 (nesne)”; parsel köşesi ve km tam; yüzey kotu düzlem denkleminden 1.1e-13 m |
| T5.03 | Sürekli yakalama | geçti | F3; durum çubuğunda 10 türün simgesi |
| T5.04 | Tek seferlik | geçti | END yalnız o noktada |
| T5.05 | Geçici nokta | geçti | ilk tık önerir, ikincisi alır |
| T5.06 | İşaret ve Tab | geçti | aynı köşede Uç → Kesişim |
| T5.07 | Öncelik | geçti | uç kazanır; sıra ayardan değişir |
| T5.08 | Orto ve kutupsal | geçti | birbirini kapatır; açı 15°'nin katına oturur |
| T5.09 | Yakalama izleme | geçti | iki hizanın kesişimi: sapma 0 m |
| T5.10 | Açı kilidi | geçti | 45.0000000° ve 50.0000000 grad |
| T5.11 | Kilit kutuları | geçti | 25.000000000 m |
| T5.12 | Geçici eksen | geçti | 30° dönük kenarda sapma 0 m |
| T5.13 | Izgara | geçti | dört ölçekte aralık 8 pikselden az değil |
| T5.14 | Mutlak ve göreli | geçti | hepsi 1e-9 m içinde; imleç yanındaki kutuda da |
| T5.15 | Semt ve mesafe | geçti | 6 kenarda kapanış 4.1e-10 m |
| T5.16 | Nokta numarası | geçti | P47, P47+12k, P47+3.5d-2g |
| T5.17 | Eksen üzeri | geçti | doğru, klotoid ve yayda en çok 9e-10 m |
| T5.18 | Başka koordinat sistemi | geçti | pyproj ile fark 0.04 mm |
| T5.19 | Hız | geçti | 1M nesnede ortanca 4.1 ms, %95'i 6.3 ms (sınır 16) |

## T4.26: bir milyon nesnede süreler
| İş (çekirdekte) | Süre |
|---|---|
| Açılışta tabloların kurulması | 172 ms |
| İlk yakalama (indeks o anda kurulur) | 157 ms |
| Yakalama | 0.3 ms |
| Tıklama adayları | 0.2 ms |
| Pencere, çizimin dörtte biri | 6 ms |
| Tümünü seç | 21 ms |
| Çit, kesen | **91 ms** (pencere sınırı 50 ms) |
| Alan sorguları (tür, katman, kot, uzunluk, alan) | 11–64 ms |
| `içinde(parsel …)`, `uzaklık(nokta …) < 100` | 24 ms, 18 ms |
| `açık poligon`, `çift nesne`, `etiketsiz` | 34, 94, 89 ms |
| `kesişir(katman PARSEL)` (250 000 parselin hepsiyle) | **1.8 s** (sınır 200 ms) |

**Ekrandan ölçülen** sürede sonuç listesinin arayüze geçişi de vardır: 1 100 nesnelik pencere 5 ms, hiç nesne bulmayan sorgu 22 ms, 36 000 nesne bulan 142 ms; 238 000 bulan 1 s, 550 000 bulan 1.9 s, 251 000 nesnelik pencere 0.9 s. Listeyi test ortamı süreçler arasında metin olarak taşır; masaüstü programındaki süre ölçülmedi. Yani yüz binlerce nesne seçen pencere ve sorguda sınırın tutulduğu gösterilmiş değildir.

## Şartname satırları
**Tamam:** üzerine gelme, seçim kutusu, üst üste nesneler, çift tık; pencere, kesişen, kement, çitin beş şekli ve altı kipi, kırpma, çiti düzenleme ve kaydetme; seçim kipleri, nesne önce, komut önce, önceki ve son, seçim geçmişi; benzerini seç, sorguyla seç ve kural oluşturucu, mühendislik sorguları, kayıtlı sorgular, gruplar, canlı kümeler, seçim özeti; bütün yakalama türleri, harita yakalamaları, sürekli, tek seferlik ve geçici nokta, işaret, Tab, öncelik; orto, kutupsal, izleme, açı kilidi, kilit kutuları, geçici eksen, ızgara; koordinat girişinin bütün biçimleri, açı birimi ve yönü.

**Eksik ya da ayrı davranan**
- **Kilitli nesne:** kilit yalnız katmandadır; tek nesne kilitlenemez.
- **Sorguda kullanıcı ek alanları:** nesnelere ek alan henüz konulamadığından sorgulanamaz.
- **`@50<100g` ve `<50g`:** `g` yazılınca açı semttir (kuzeyden saat yönünde); `g`'siz açı doğudan derecedir.
- **Nokta adı:** Netcad'den gelen adsız noktanın adı, yanındaki yazının ilk sözcüğünden alınır.
