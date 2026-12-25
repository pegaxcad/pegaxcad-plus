# Adım 4 sonuçları: temel çizim (Bölüm 6, temel nesneler) ve değiştirme (Bölüm 7)

Donanım [README](../README.md)'dedir (ekran kartsız). Testler: `npm run test:adim4` (ekrandan; bölümleri `ciz`, `degistir`, `duzenle`, `tutamac`, `etki`), `cargo test -p pegax-edit --test cizim --test degistir`, `cargo test -p pegax-project --test bagli`; platform kotu `npm run test:saha`, eksen ve boy kesit someleri `npm run test:yol`.

41 ölçütün 41'i geçti. Ekrandan sınanmayıp yalnız çekirdekte sınananlar “Rust” diye yazılıdır.

## Temel nesneler
| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T6.01 | Çizgi: zincir, K ile kapanır, G ile geri; Enter, Boşluk ve sağ tık bitirir | geçti | kapat 3 çizgi, geri 2 çizgi; üç bitirme yolu da |
| T6.02 | Polyline: çizgi+yay, sabit ve değişken kalınlık, köşe başına Z ile 3B | geçti | yay, sabit 0.4 m, değişken 0.4→0.1 m, kotlar 100/101/102 |
| T6.03 | Yay: üç nokta, merkez-başlangıç-açı, başlangıç-bitiş-yarıçap, teğet devam | geçti | dört yöntem; yarıçap 1e-9 m içinde |
| T6.04 | Daire: merkez-yarıçap, merkez-çap, 2 nokta, 3 nokta, teğet-teğet-yarıçap | geçti | beş yöntem; yarıçap 1e-9 m içinde |
| T6.05 | Dikdörtgen: düz, pahlı, yuvarlatılmış, döndürülmüş; çokgen: iç ve dış teğet | geçti | düz, pahlı, yuvarlak, döndürülmüş; altıgen iç ve dış teğet |
| T6.06 | Spline: geçiş noktalı ve kontrol noktalı; elips ve elips yayı | geçti | geçiş noktasından sapma 9e-10 m; elips denklemi 1e-9 |
| T6.07 | Tarama: düz dolgu, ISO ve harita deseni, saydamlık, desen başlangıcı; nesneden ve içine tıklayarak | geçti | düz, ISO02, ÇAYIR; %60 saydamlık ekranda ±2/255 (WebGL2 ve WebGPU), PDF'te de var |
| T6.08 | Sınır taşınınca tarama aynı adımda (aynı karede) güncellenir | geçti | 400 → 500 m², aynı istekte ve tek geri alma adımında |
| T6.09 | Açık sınırda boşluğun yeri kırmızı halkayla gösterilir | geçti | 0.8 m'lik boşluk halkayla gösterilir; ilgisiz boş uçlar sayılmaz |
| T6.10 | Bulut: dikdörtgen, çokgen, serbest, nesneden; tutamaçla düzenlenir | geçti | 20, 15, 19 ve 40 yay; köşe tutamağı olağan çoklu çizgininki |
| T6.11 | Yardımcı çizgi: XLINE ve RAY; kendi katmanında, paftada yok | geçti | iki doğru, yatay, ışın; YARDIMCI katmanında, paftada yok |
| T6.12 | Parsel alanı Gauss formülüyle bağımsız referansa eşit | geçti | 349.211645 m², fark 5.2e-9 m² |
| T6.13 | Ortak kenarlı iki parselde köşe taşınınca alan toplamı değişmez | geçti | iç köşe taşındı, toplam 800 m² kaldı |
| T6.14 | Yeni nesneler proje dosyasında ve DWG'de gidip gelir | geçti | Rust: `bagli.rs`, `cizim.rs`; hakemle 106 dosya aynı |

## Değiştirme ve tutamaçlar
| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T7.01 | Sil: Delete; bağlı nesne varsa etki listesi ve onay | geçti | bağı kopacak nesne sayılır; onaysız silinmez |
| T7.02 | Taşı, kopyala: iki nokta; yön + mesafe; çoklu yerleştirme; diziyle kopya | geçti | dört yöntem |
| T7.03 | Paralel taşı ve kopyala | geçti | 3 m, taşı ve kopyala |
| T7.04 | Ötele: mesafe, noktadan geçen, çoklu, katman seçeneği | geçti | mesafe, noktadan geçen, 3 kez, iki katman seçeneği |
| T7.05 | Öteleme yay, elips ve spline'da her noktada 1e-6 m içinde | geçti | Rust: en büyük sapma ≤ 1e-6 m (`degistir.rs`) |
| T7.06 | Kırp ve uzat: hızlı kip, çizgi çekerek, Shift ile geçiş | geçti | üç yol da |
| T7.07 | Elemana kadar uzat/kısalt: tek adımda köşe | geçti | kesişim tam, tek adım |
| T7.08 | Aynala: kaynağı sil seçeneği; yazı ters dönmez | geçti | kaynağı koru ve sil; yazı düz okunur |
| T7.09 | Döndür ve ölçekle: referans (kenarı kenara hizala), kopya | geçti | açı, kenarı kenara, kopya, katsayı, referans uzunluk |
| T7.10 | Esnet: kesişen seçimle çok nesneli köşe taşıma | geçti | sağ kenar 5 m gitti, sol kenar yerinde |
| T7.11 | Hizala: iki nokta çifti; ikiden çok çiftte artık hata raporu | geçti | “dönüklük -0.0078 g · ölçek 1.00000000 · m₀ 10.9 mm” |
| T7.12 | Helmert parametreleri 1e-9 göreli hatayla | geçti | Rust: büyük koordinatta dört parametre 1e-9 göreli hata içinde (`degistir.rs`) |
| T7.13 | Dizi: dikdörtgen, kutupsal, yol boyunca; sayı ve aralık sonradan değişir; kaynak değişince kopyalar yenilenir | geçti | 2×3 → 2×4, kutupsal 4, yol boyunca 5 |
| T7.14 | Yuvarla ve pah: 0 keskin köşe; bütün köşeler | geçti | 3 m, 0, bütün köşeler, 2×2 pah |
| T7.15 | Patlat (bağ uyarısı), birleştir (tolerans), kır (bir ve iki nokta) | geçti | bağ uyarısı ve onay; tolerans 1 mm; kır iki ve tek noktada |
| T7.16 | Polyline düzenle: köşe ekle, sil, taşı; kalınlık; düzleştir; ters çevir; çift köşe temizle | geçti | hepsi |
| T7.17 | Özellik eşle: aktarılacaklar seçilir | geçti | yalnız seçilen özellik geçer |
| T7.18 | Nesne kilidi: silinmez, taşınmaz; açılınca değişir | geçti | silinmez, taşınmaz; açılınca silinir |
| T7.19 | Çizim temizliği: önce rapor, onayla düzeltme | geçti | sıfır boylu 1, çift 1, üst üste 1 bulundu; onaydan önce çizim değişmez |
| T7.20 | Tutamaçlar: köşe, orta, merkez; sınırdan çok nesnede gizli | geçti | kapalı dörtgende 4 köşe + 4 orta, dairede merkez + 4 çeyrek |
| T7.21 | Tutamaç menüsü: taşı, ekle, sil, yaya ve çizgiye çevir | geçti | beş iş |
| T7.22 | Tutamaçla komut: Boşluk ile döngü, Ctrl ile kopya | geçti | beş iş sırayla; Ctrl ile kopya |
| T7.23 | Sayısal tutamaç: uzunluk ve açı yazılır | geçti | Mesafe ve Açı kutuları; `@5<90` |
| T7.24 | Mühendislik tutamaçları: platform kotu, eksen some noktası, boy kesit some noktası | geçti | platform kotu Arazi düzenleme ekranında (`test:saha`), eksen ve boy kesit someleri Yol ekranında (`test:yol`) |
| T7.25 | Etki önizlemesi: onaydan önce panelde yüzey, kübaj, kesit | geçti | nokta taşınırken yüzey, eşyükselti, kübaj, kesit ve yol yazılır; ilgisiz çizgide liste boş |
| T7.26 | Her komutta önizleme = onay sonrası geometri | geçti | 13 komut ve köşe tutamağı bit bit aynı |
| T7.27 | 10 000 nesnelik kırp 200 ms içinde, tek adımda geri alınır | geçti | Rust: 34 ms (sınır 200) |

## Şartname satırları
**Tamam:** Bölüm 6'nın temel nesneler tablosunun bu adıma giren bütün satırları (çizgi, çoklu çizgi, yay, daire, dikdörtgen ve çokgen, eğri ve elips, tarama, bulut, yardımcı çizgiler); Bölüm 7'nin komut tablosu, tutamaçlar tablosu, topolojik taşıma ve etki önizlemesi.

**Bu adımda değil:** yazı, ölçü ve blok nesneleri (Bölüm 9 ve 10); harita nesneleri (Bölüm 6'nın ikinci tablosu, Adım 5).

**Sınırlı ya da ayrı davranan**
- **3B çoklu çizgi:** köşelerinin kotu farklıysa yay ve kalınlık taşıyamaz; DWG'nin kendi sınırıdır.
- **Tarama saydamlığı:** R2000 DWG'de alanı olmadığından DWG'ye yazılmaz; projede, ekranda ve PDF'te vardır.
- **Bağlar (tarama sınırı, dizi):** proje dosyasında kalır; DWG ve NCZ'ye düz nesne olarak gider.
- **NCZ:** eğri ve elips kırık çizgi olarak yazılır.
- **Mühendislik tutamaçları** plan çiziminde değil, kendi ekranlarındadır (Arazi düzenleme, Yol).
- **Etki önizlemesi** açık arazi çalışmasının hesaplarını (yüzey, eşyükselti, kübaj, kesit, yol) ve bağlı nesneleri sayar. Kadastro, altyapı ve kavşak panellerinin hesaplarını listelemez.

## Yapı

1. **Model.** Spline düğüm vektörü ve dereceyle taşınır (dosyadan da okunur) ve eğri olarak çizilir; sonsuz çizgi ve ışın (`Kind::Ray`), çoklu çizgide köşe köşe değişen kalınlık, nesne kilidi, taramada saydamlık eklenir. DWG'ye ELLIPSE, SPLINE, XLINE, RAY ve kalınlık olarak yazılır. Hakem bunları bilmez: karşılaştırmada eski haline indirilir.
2. **Önizleme.** Ayrı bir önizleme geometrisi yoktur. `preview` isteği, onaylanınca gidecek isteğin aynısını çekirdekte çalıştırır, sonucu çizgi olarak verir ve belgeyi iz bırakmadan eski haline döndürür. Etki listesi de aynı denemeden çıkar.
3. **Bağlar.** Etiketin bağına ek olarak taramanın sınırına, dizinin kaynağına bağı tutulur. Bağlar değişmez kayıtlardır (kimlikler değişmediği için geri alma ayrıca bir şey saklamaz).
4. **Komutlar** `pegax-edit`'te, akışları `EditPanel.tsx`'te: araç tıklamada göndereceği isteği üretir, önizleme aynı isteği dener.
5. **Tutamaçlar** `grips` isteğinden gelir; Boşluk ile Esnet › Taşı › Döndür › Ölçekle › Aynala.
