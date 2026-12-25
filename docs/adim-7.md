# Adım 7 sonuçları: harita nesneleri, veri alışverişi, ölçme, koordinat (Bölüm 6'nın harita nesneleri, 13, 14, 15)

Donanım [README](../README.md)'dedir (ekran kartsız). Testler: `npm run test:adim7` (ekrandan; bölümleri `olcme`, `veri`, `koordinat`, `harita`), `cargo test -p pegax-project --test alisveris --test olcme --test olcu --test kadastro`, `cargo test -p pegax-survey`, `cargo test -p pegax-crs --test proj`; KML hakemi `./diff-test.sh` içindedir (`pegax-diff --kml`). Süre: `cargo run --release -p pegax-project --example nokta_suresi`.

34 ölçütün 34'i geçti. Yalnız çekirdekte sınananlar “Rust” diye yazılıdır.

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T6.10 | Nokta numarası projede tekildir; açıklama ve kaynak saklanır | geçti | dolu P47 yazılınca P49 önerildi; çakışma kuralları Rust: `alisveris.rs` |
| T6.11 | Nokta grubu: kod, kot, numara kuralı; renk; canlı | geçti | yeni nokta eklenince 2 → 3 üye, kendi renginde |
| T6.12 | Parsel: ad, alan, çevre, köşe listesi; boşluk ve bindirme işareti | geçti | 70 m² bindirme çizimde ve listede; Rust: `kadastro.rs` |
| T6.13 | Ortak köşe taşınınca alan toplamı değişmez | geçti | 1600 m² kaldı |
| T6.14 | Yüzey stili: eş yükselti, eğim, yön | geçti | planda boyanır; iki göstergenin alan toplamı yüzeyinki. Rust: `dinamik.rs` |
| T6.15 | Eksen: km etiketleri ve TS, SC, CS, ST | geçti | TS 0+489.14, SC 0+579.14, CS 0+802.04, ST 0+892.04 |
| T6.16 | Kesit hattı planda taşınır, bağlı kesit yenilenir | geçti | sürerken yenilendi |
| T6.17 | Alan düzlem ve elipsoit olarak | geçti | 1576 m² delikli alan |
| T13.01 | Ayraç, ondalık, kodlama tahmini; her biçimin okunması | geçti | 16 bileşimin 16’sı doğru (`tahmin.rs`); KML ve GeoJSON sihirbazdan, ötekiler Rust: `alisveris.rs` |
| T13.02 | Y–X takası uyarısı | geçti | uyarı ve tek tıkla düzeltme |
| T13.03 | Denetim | geçti | 100 noktadaki 6 hatanın hepsi, yanlış uyarı yok (Rust) |
| T13.04 | WGS84 → TM30 | geçti | pyproj ile 1 mm içinde (Rust); KML koordinatları hakemle bit bit aynı |
| T13.05 | Gidiş-dönüş | geçti | nokta, çizgi ve alan her biçimde aynı koordinatta (Rust) |
| T13.06 | 1 000 000 satırlık CSV, 3 s | geçti | önizleme 0,97 s, denetim 2,35 s, alma 2,85 s |
| T13.07 | Windows-1254 | geçti | ĞÜŞİÖÇ bozulmadı |
| T13.08 | Adla saklanan düzen, grup ve katman, çakışma kuralı, tek adım | geçti | 3 nokta tek adımda, grupta |
| T13.09 | Dışa aktarma: kapsam, sütun, ondalık, sistem, adla saklanan ayar | geçti | seçilenler CSV ve KML’e |
| T13.10 | Aplikasyon listesi | geçti | PDF ve XLSX; 50.000 m, 40.9666 g |
| T14.01 | Mesafe: yatay, eğik, farklar, semt, eğim; toplam | geçti | 50.000 m, 40.9666 g, %4 |
| T14.02 | Alan: ekle, çıkar, nesneden | geçti | 800 − 24 = 776 m² |
| T14.03 | 1 km² parselin elipsoit alanı | geçti | bağımsız jeodezik hesapla 1e-3 m² içinde (Rust: `proj.rs`, `olcme.rs`) |
| T14.04 | Semt dört bölgede | geçti | 40.9666, 159.0334, 240.9666, 359.0334 |
| T14.05 | `P12 P47` ters hesabı | geçti | 50.000 m, 40.9666 g |
| T14.06 | Çizime yaz: etiket kaynağı izler | geçti | 800 → 900 m² |
| T14.07 | Açı, hızlı ölç, nokta bilgisi, liste | geçti | 100 g; dört yönde uzaklık; enlem pyproj ile 1e-8° |
| T14.08 | Hesap makinesi: işlem, birim, çizimden değer, komuta aktarma | geçti | yarıçap 5 m daire komutuna gitti |
| T15.01 | Projeksiyon | geçti | 2041 PROJ noktası, 1 mm içinde (Rust: `proj.rs`) |
| T15.02 | ED50 | geçti | IOGP 373-7-2’nin yayımlanmış ED50 noktası 2 cm içinde (değer 3 cm basamakla yazılı); parametre setleri PROJ ile 1 mm |
| T15.03 | TG-20 ve EGM2008 | geçti | hakemle bit bit, NGA değerleriyle (Rust) |
| T15.04 | Helmert ve afin | geçti | parametreler 1e-9 bağıl (Rust: `donusum.rs`) |
| T15.05 | Hatalı ortak nokta | geçti | 0,5 m hatalı nokta önerildi, dağınık küçük hatalarda öneri yok |
| T15.06 | Ölçek katsayısı | geçti | orta meridyen ve dilim kenarında PROJ’la 1e-9 (Rust) |
| T15.07 | Dönüşüm paneli: nokta, liste, parametre seti, dosya | geçti | ED50 için 32 set, doğruluklarıyla |
| T15.08 | Çizimin sistemini değiştirme (dilim geçişi) | geçti | E 500000 → 757090.489, tek adımda geri alındı |

## Şartname satırları
**Tamam:** Bölüm 6'nın harita nesneleri, Bölüm 13, 14 ve 15'in tabloları; aşağıdaki sınırlarla.

**Sınırlı ya da ayrı davranan**
- **ED50 → TUREF:** EPSG'nin yayımladığı parametre setleri kullanılır ve doğruluğu yazılır (Türkiye için ±1–2 m). HGM'nin yerel ortak noktaları depoda yoktur; daha iyi doğruluk için ortak noktalarla dönüşüm kullanılır.
- **Total station:** Leica GSI, Sokkia SDR ve Nikon RAW okunur; öteki üretici biçimleri okunmaz.
- **NCZ'ye nokta açıklaması ve kaynağı** yazılmaz; projede ve DXF/DWG ek verisinde durur.
- **Parsel** ayrı bir nesne değil, kapalı çizgidir; boşluk ve bindirme, Kadastro paneli açıkken işaretlenir.
- **Geoitsiz alınan kot** noktanın `KOT = ELIPSOIT` alanıyla işaretlidir ve Özellikler'de görünür; sorgu dilinde aranamaz.
- **Süreler** ekran kartsız Linux makinede ölçüldü; Windows masaüstünde ölçülmedi.

## Yapı
1. **`pegax-exchange`**: dosya biçimleri; ortak ara tür `Feature` (katman, ad, alanlar, renk, geometri). KML/KMZ, GeoJSON, Shapefile, NMEA; XLSX tablosu. DXF yazıcısı `pegax-dxf`'tedir ve hakemle bayt bayt karşılaştırılır.
2. **`pegax_project::exchange`**: çizim ↔ `Feature`, kapsam (hepsi, seçili, grup, çit; kırpma), hedef sistem, aplikasyon listesi.
3. **Nokta listesi**: açıklama ve kaynak alanı, ondalık işareti, kodlama, sütun takası uyarısı, çakışma kuralı, hedef nokta grubu, adla saklanan eşleme.
4. **Ölçme**: sonuç hesabı çekirdektedir (`pegax_project::measure`); “Çizime yaz” bağlı not üretir.
5. **Koordinat**: dönüşüm parametre setleri, elipsoit alanı, dışlama önerisi; tek panelde nokta dönüşümü ve projeksiyon düzeltmesi.
6. **Harita nesneleri**: tekil nokta numarası, stilli nokta grubu, parsel topolojisi denetimi, kesit hattı, eksen etiketleri.
