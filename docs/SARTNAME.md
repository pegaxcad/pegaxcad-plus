# PegaXCad+ Özellik ve Etkileşim Şartnamesi

25 Ara 2026 · @Eyüp

## Amaç ve kullanım

Bu belge PegaXCad+’ın her özelliğinin nasıl davranacağını ve nasıl test edileceğini tanımlar. Claude Code belgeyi bölüm bölüm uygular. Bir bölümün kabul testleri geçmeden sonraki bölüme geçilmez.

AutoCAD ve MicroStation örnek alınır ama kopyalanmaz. Her maddede önce kaynağı, sonra PegaXCad+’ın daha iyi davranışı yazılır. **İlham** sütununda A = AutoCAD, M = MicroStation, N = Netcad, Y = yeni (rakiplerde yok) anlamına gelir.

### Beş ilke

1. **Nesneler ne olduğunu bilir.** Nokta, parsel, yüzey, eksen, kesit birer mühendislik nesnesidir. Alanını, kotunu, komşusunu bilir.
2. **Her şey bağlıdır.** Bir değişiklik bağımlılık grafında sadece etkilenen zinciri yeniden hesaplar ve ekrana anında yansır.
3. **Sürekli denetim.** Hata çıktı anında değil, oluştuğu anda görünür.
4. **Bağlama göre öneri.** Program durumu okur ve bir sonraki mantıklı işlemi önerir; kullanıcıyı zorlamaz.
5. **Tek komut tanımı.** Menü, şerit, kısayol, komut satırı ve sağ tık aynı komut kaydını çağırır. Bir yerde olan komut her yerde vardır.

### Kabul testi kuralları

- Her madde otomatik bir test ya da ölçümle doğrulanır. Testler T\<bölüm>.\<sıra> biçiminde numaralıdır (örnek T4.12); Claude Code raporunu bu numaralarla verir. “Güzel görünüyor” kabul ölçütü değildir.
- Davranış testleri: komut dizisi oynatılır, sonuç beklenen geometriyle karşılaştırılır.
- Süre testleri: 1 milyon nesneli test çiziminde ölçülür. Test donanımı README’de yazılı olur.
- Görünüm testleri: ekran görüntüsü `tasarim/ekranlar` içindeki hedefle karşılaştırılır; farklar listelenir.
- Mühendislik hesapları her zaman bağımsız referans değerle karşılaştırılır. Görsel hiçbir zaman hesabın önüne geçmez.

## 1. Arayüz ve görüntü kalitesi

Arayüz `tasarim/ekranlar` içindeki ekranlara uyar; ana ekran, renkler, simgeler ve düğmeler için tasarim/v2 geçerlidir; profesyonel görünümü belirleyen şey çizgi, yazı ve tepkinin keskinliğidir.

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Çalışma düzeni | A şerit, M görev gezgini | Görev odaklı şerit. Seçime göre sekme değişir: parsel seçilince Parsel araçları öne gelir. |
| Komut arama | A otomatik tamamlama | Ctrl+K ile her komut, ayar ve katman aranır. Türkçe ve İngilizce adlar, eşanlamlılar. |
| Bağlam çubuğu | Y | Seçimin hemen üstünde o nesneye uygun 4–6 işlem. Ana ekran tasarımındaki “Parsel 128/4” çubuğu. |
| Paneller | A paletler, M araç kutuları | Sol gezgin, sağ özellikler, alt komut ve durum. Paneller taşınır, gizlenir, düzen kaydedilir. |
| Çalışma alanları | A workspace | Harita, Kübaj, Yol, Altyapı hazır düzenleri. Kullanıcı kendi düzenini kaydeder. |
| Tema | A koyu/açık | Koyu tema varsayılan, açık tema seçilebilir. Renkler `tasarim/v2/tokens.css` değerleri. |
| Çizgi kalitesi | A high-fidelity | GPU ile kenar yumuşatma (MSAA 4x), gerçek yay ve daire (parçalı değil), her yakınlıkta keskin. |
| Kilitli katman soluklaşması | A line fading, M | Kilitli katman nesneleri %40 soluk gösterilir; oran ayarlanır. |
| Vurgulama | A, M | Üzerine gelinen nesne 2 px kalın ve aydınlık; seçili nesne camgöbeği #4CC9F0 ve tutamaçlı. |
| Yazı tipi |  | Arayüz Inter, sayı ve koordinat JetBrains Mono. Sayılar her yerde hizalı (tabular). |
| Dil |  | Türkçe varsayılan, tüm metinler çeviri dosyasında. İngilizce ikinci dil. |

### Ayrıntılı davranış

**İmleç ve çizim alanı**

- Komut yokken imleç: artı işareti (kollar 40 px, ayarlanabilir %5–100 ekran) ve ortasında 6 px seçim kutusu. Çizgi rengi #F0F1F3, %70 opaklık, 1 px.
- Nokta isteyen komutta: seçim kutusu kaybolur, yalnız artı kalır. Nesne isteyen komutta: yalnız seçim kutusu kalır (A davranışı).
- İmleç yanı rozeti (cursor badge): aktif komutun kısa adı ve yakalama türü, imlecin sağ altında 12 px uzakta. Ayardan kapatılır.
- Çizim alanı arka planı #111316, ızgara çizgileri #24272C; ızgara aralığı ekranda 8 px’ten sıklaşınca bir üst kademeye geçer (1 → 10 → 100 m).

**Vurgulama ve seçim görünümü**

- Üzerine gelme: nesne kendi renginde, 1 px kalınlaşır ve %20 parlaklık artar. Değişim 0 ms; animasyon yok.
- Seçili: #4CC9F0, kesik çizgi değil düz (kalabalık çizimde kesik çizgi okunmaz). Tutamaç: 8 px kare, içi #111316, kenarı #4CC9F0. Üzerine gelinen tutamaç #F5A524 dolu.
- Pencere seçimi dikdörtgeni: kenar #4CC9F0, dolgu %10 opak. Kesişen seçim: kenar #3FB950 kesik, dolgu %10 opak.

**Şerit ve paneller**

- Şerit sekmeleri: Dosya, Giriş, Çizim, Harita, Arazi, Yapı, Yol, Altyapı, Metraj ve hakediş, Pafta, Görünüm. Seçime bağlı sekme (örnek “Parsel”) camgöbeği zeminle ayrılır ve seçim kalkınca kaybolur; kullanıcının son sekmesine dönülür.
- Paneller sürüklenerek kenara yapışır, sekme olarak birleşir, ayrı pencereye (ikinci ekran) alınır. Düzen her çıkışta kaydedilir.
- Ctrl+K paleti: ekranın üst ortasında 640 px genişlik. Sonuçlar gruplu: Komutlar, Katmanlar, Nesneler (nokta no, parsel no), Ayarlar. Enter çalıştırır, Esc kapatır.

**Durum çubuğu (soldan sağa)**

- Yakalama, Orto, Kutupsal, Izgara geçiş düğmeleri; imleç E, N, Z; seçim modu ve çit modu; geçerli katman; koordinat sistemi, birim, açı birimi ve hassasiyet. Her öğe tıklanınca ilgili ayarı açar.

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T1.01 | Çalışma düzeni | Parsel seç, sonra seçimi kaldır | Parsel sekmesi açılır ve kapanır; önceki sekmeye dönülür |
| T1.02 | Komut arama | “ote”, “offset”, “ötele” yaz | Üçünde de Ötele ilk sırada; liste 30 ms içinde |
| T1.03 | Bağlam çubuğu | Parsel, çizgi, nokta sırayla seç | Her türde tanımlı işlem listesi görünür |
| T1.04 | Paneller | Paneli taşı, uygulamayı kapat, aç | Düzen aynı geri gelir |
| T1.05 | Çalışma alanları | Düzen kaydet, başkasına geç, geri dön | Panel ve sekme durumu birebir |
| T1.06 | Tema | Koyu ve açık temada ekran görüntüsü | Renkler README değerleriyle eşleşir |
| T1.07 | Çizgi kalitesi | 0,1 mm aralıklı iki çizgi ve r = 1 km daire, 1:1 ve 1:100000 | Çizgiler ayrı görünür; dairede köşe görülmez |
| T1.08 | Soluklaşma | Katmanı kilitle | Nesneler %40 opaklıkta |
| T1.09 | Vurgulama | Üzerine gel, seç | Yukarıdaki renk ve kalınlıklar piksel örneklemesiyle doğrulanır |
| T1.10 | Yazı tipi | Koordinat sütunları | Ondalık noktalar alt alta hizalı |
| T1.11 | Dil | Dili İngilizceye çevir | Arayüzde çevrilmemiş metin kalmaz (otomatik tarama) |
| T1.12 | Tasarıma uyum | tasarim/v2/ana-ekran.png ile karşılaştırma | Fark listesi boş |
| T1.13 | Açılış | Soğuk açılış süresi | 2 s’den kısa |
| T1.14 | Tepki | 1M nesnede imleç hareketi | Kare süresi 16 ms’den kısa |

## 2. Komut sistemi, kısayollar, fare ve sağ tık

Varsayılan kısayollar AutoCAD uyumludur; ayarlardan Netcad profili seçilebilir ve her tuş yeniden atanabilir.

### Komut satırı

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Komut girme | A komut satırı, M key-in | Alttaki tek kutu. Komut adı, kısa ad, koordinat ve sayı aynı yere yazılır. |
| Otomatik tamamlama | A | Yazarken liste açılır; en sık kullanılan üstte. Ok tuşları ve Enter ile seçilir. |
| Yazım düzeltme | A AutoCorrect | “POLYLNE” → PLINE önerilir. Türkçe karakter eksikse de bulur (“cizgi” → Çizgi). |
| İki dil | Y | Her komutun Türkçe ve İngilizce adı çalışır: OFFSET ve ÖTELE aynı komut. |
| Komut seçenekleri | A | Seçenekler komut satırında tıklanabilir düğme olarak görünür ve imleç yanında da çıkar. |
| Hesaplı giriş | Y | Her sayı kutusu işlem kabul eder: `12.5*2+0.3`, `3/4`. |
| Komutu tekrarla | A | Boş satırda Enter veya Boşluk son komutu tekrarlar. |
| Geçmiş | A F2 | F2 geniş geçmişi açar. Her satır tıklanınca o komut yeniden çalışır. |
| Makro | A, M | İşlem dizisi kaydedilir, adlandırılır ve tek tuşa bağlanır. |

### Varsayılan kısayollar (AutoCAD uyumlu)

| Grup | Kısayollar |
| --- | --- |
| Çizim | L çizgi, PL polyline, C daire, A yay, REC dikdörtgen, POL çokgen, H tarama, PO nokta, SPL spline |
| Değiştirme | E sil, M taşı, CO kopyala, O ötele, TR kırp, EX uzat, MI aynala, S esnet, RO döndür, SC ölçekle, AR dizi, F yuvarla, CHA pah, X patlat, PE polyline düzenle, J birleştir, BR kır |
| Bilgi | DI mesafe, AA alan, LI liste, ID nokta koordinatı |
| Yönetim | LA katman, Ctrl+1 özellikler, MA özellik eşle, I blok ekle, B blok tanımla, MT çok satırlı yazı, DT tek satırlı yazı, DIM ölçü, MLD işaret çizgisi |
| Görünüm | Z yakınlaştır, P kaydır, Z+E tümünü göster |
| Geçişler | F3 yakalama, F7 ızgara, F8 orto, F9 ızgara yakalama, F10 kutupsal izleme, F11 yakalama izleme, F12 dinamik giriş |
| Genel | Ctrl+Z geri al, Ctrl+Y yinele, Ctrl+S kaydet, Esc iptal, Delete seçileni sil, Ctrl+A tümünü seç, Ctrl+K komut ara |

- **Netcad profili:** Netcad kullanıcılarının alışık olduğu tuş eşlemesi ayrı bir profil olarak gelir.
- **Kendi kısayolu:** her komuta tuş atanır. Çakışma anında gösterilir; profiller dışa ve içe aktarılır.
- **Açık konu:** Netcad profilindeki tuş eşlemesi Eyüp’ten alınacak.

### Fare

| Eylem | Davranış |
| --- | --- |
| Tekerlek | İmlecin olduğu noktaya doğru yakınlaştırır ve uzaklaştırır (A). |
| Orta tuş sürükle | Kaydırır. |
| Orta tuş çift tık | Tümünü gösterir. |
| Sol tık | Seçer veya nokta verir. |
| Sağ tık (komut yokken) | Bağlam menüsü: seçime uygun işlemler, son komutlar, özellikler. |
| Sağ tık (komut içinde) | Komut menüsü: Bitir, Son noktayı geri al, Kapat, seçenekler, İptal. |
| Shift + sağ tık | Tek seferlik yakalama menüsü (A). |
| Hızlı sağ tık (200 ms altı) | Ayarlanabilir: Enter yerine geçer (A’daki zamanlamalı sağ tık). Varsayılan kapalı. |

### Ortak komut akışı (her komut uyar)

Her komut aynı durum makinesiyle çalışır. Böylece kullanıcı bir komutu öğrenince hepsini öğrenmiş olur.

1. **Başlat:** komut satırı, kısayol, şerit, menü, sağ tık ya da Ctrl+K. Başka komut çalışıyorsa o iptal edilir (geri alınabilir bir adım bırakmadan). Şeffaf komutlar (yakınlaştır, kaydır, katman aç/kapa, ayar) çalışan komutu kesmez.
2. **Seçim gerekiyorsa:** önceden seçili nesne varsa ve komut uygunsa doğrudan kullanılır. Yoksa “Nesneleri seç” istenir; seçim Enter, Boşluk veya sağ tık > Bitti ile kapanır.
3. **İstem (prompt):** komut satırında ve imleç yanında aynı metin: ne istendiği, varsayılan değer köşeli parantezde, seçenekler tıklanabilir. Örnek: `Başlangıç noktası ya da [Yay/Kalınlık/Geri al] <0.00>:`
4. **Canlı önizleme:** her istemde sonuç imlece göre çizilir; kesin olmayan kısım %50 opak.
5. **Girdi:** tıklama, yakalama, yazılan koordinat, mesafe (imleç yönünde), seçenek harfi. Geçersiz girdi: istem kırmızı yanıp söner, açıklama yazılır, komut bozulmaz.
6. **Bitir:** Enter, Boşluk veya sağ tık > Bitir. Tamamlanan iş tek geri alma adımıdır.
7. **İptal:** Esc. Komut içinde Esc o ana kadar tamamlanmış parçaları korur (örnek: çizgi zincirinin bitmiş parçaları), yarım kalanı atar. İkinci Esc seçimi temizler.
8. **Geri adım:** komut içinde Ctrl+Z ya da G seçeneği son girdiyi geri alır, komuttan çıkmaz.
9. **Tekrar:** komut bitince boş Enter aynı komutu son seçeneklerle yeniden başlatır. Son girilen mesafe ve seçenekler bir sonraki çağrıda varsayılan olur.

### Sağ tık menüleri

| Durum | Menü içeriği |
| --- | --- |
| Komut yok, seçim yok | Son 5 komut, Yapıştır, Tümünü seç, Sorguyla seç, Görünüm (Yakınlaştır, Kaydır, Tümünü göster), Ayarlar |
| Komut yok, seçim var | Seçime uygun komutlar (sık kullanılan 6 tanesi üstte), Kopyala, Kes, Sil, Benzerini seç, Seçimi daralt (türe göre), Yalıt, Gizle, Çizim sırası, Özellikler |
| Komut içinde | Bitir, Son girdiyi geri al, komutun seçenekleri, Tek seferlik yakalama alt menüsü, İptal |
| Tutamaç üzerinde | Tutamaç işlemleri (Bölüm 7) |
| Panel ve tablo üzerinde | O panelin işlemleri (katman tablosunda: Geçerli yap, Yalıt, Yeniden adlandır, Birleştir) |

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T2.01 | Tek komut kaydı | Menü, şerit, sağ tık, kısayol listelerini kayıtla karşılaştır | Kayıtta olmayan öğe sıfır |
| T2.02 | Otomatik tamamlama | İlk harf | Liste 30 ms içinde |
| T2.03 | Yazım düzeltme | “POLYLNE”, “cizgi”, “ofset” | Doğru komut ilk öneri |
| T2.04 | İki dil | Her komutu Türkçe ve İngilizce adıyla başlat | Aynı komut kaydı çalışır |
| T2.05 | Seçenekler | Seçeneğe tıkla ve harfini yaz | İkisi aynı sonucu verir |
| T2.06 | Hesaplı giriş | `12.5*2+0.3` mesafe | 25.3 m |
| T2.07 | Tekrar | Komut sonrası boş Enter | Aynı komut, son seçeneklerle |
| T2.08 | Geçmiş | F2, satıra tıkla | Komut yeniden çalışır |
| T2.09 | Makro | 5 adım kaydet, tuşa bağla, oynat | Sonuç elle yapılanla birebir |
| T2.10 | Kısayollar | Tablodaki her kısayol | Doğru komut başlar (her biri ayrı test) |
| T2.11 | Kısayol çakışması | Kullanılan tuşu başka komuta ata | Uyarı gösterilir, onaysız atanmaz |
| T2.12 | Esc | Çizgi zincirinde 3 parçadan sonra Esc | 3 parça kalır, yarım parça gider |
| T2.13 | Geri adım | Komut içinde Ctrl+Z | Son girdi geri alınır, komut sürer |
| T2.14 | Şeffaf komut | Çizgi çizerken yakınlaştır ve katman kapat | Komut kesilmez |
| T2.15 | Geçersiz girdi | Mesafeye “abc” yaz | Uyarı; komut aynı istemde bekler |
| T2.16 | Sağ tık menüleri | Beş durumun her biri | Menü içeriği tabloyla birebir |
| T2.17 | Shift+sağ tık | Nokta isteminde | Yakalama menüsü açılır |
| T2.18 | Tekerlek yakınlaştırma | 20 adım içeri, 20 dışarı | İmleç altındaki koordinat 1 pikselden az kayar |
| T2.19 | Orta tuş | Sürükle ve çift tık | Kaydırır; tümünü gösterir |

## 3. Görüntüleme ve pencereler

Görünüm GPU üzerinde sürekli çizilir; “regen” komutu ve yenileme beklemesi yoktur.

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Yakınlaştırma | A, M | Pencere, tümü, seçili nesneye, önceki görünüm, ölçeğe göre (1/500, 1/1000). Yumuşak geçişli, kapatılabilir. |
| Sınırsız kaydırma | A REGEN gerekir | Çizim kapsamı dışına da kaydırılır; kapsam sınırı yoktur. |
| Kayıtlı görünümler | M saved views | Ad ve kısayolla kaydedilir. Görünüm, açık katmanları ve ölçeği de saklar. |
| Çoklu pencere | M 8 görünüm | Ekranı 2, 3 veya 4 pencereye böl. Her pencerenin kendi görünümü ve katman görünürlüğü olur. |
| Bağlı pencereler | Y | Plan, boy kesit ve en kesit penceresi bağlıdır. Birinde imleç gezince diğerlerinde aynı km ve nokta işaretlenir. |
| Görüntü kümeleri | M display set | “Sadece seçileni göster” ve “seçileni gizle” geçici olarak uygulanır; tek tuşla geri alınır. |
| Çizim sırası | A DRAWORDER | Öne, arkaya, nesnenin üstüne. Toplu: tüm taramaları arkaya, tüm yazıları öne. |
| Pencere görünüm ayarları | M view attributes | Pencere başına: çizgi kalınlığı, dolgu, yazı, nokta numarası, kot etiketi aç/kapa. |
| Kuzey oku ve ölçek çubuğu | Y | Plan penceresinde her zaman doğru kuzey ve canlı ölçek çubuğu. Grid yönü ile coğrafi kuzey farkı ayarda gösterilir. |
| Arka plan haritası | A online map | Projenin koordinat sistemine göre uydu ve sokak haritası. Kapatılabilir, çıktıya istenirse girer. |

### Ayrıntılı davranış

- **Yakınlaştırma adımı:** tekerlek her çentikte ×1,25 (ayar). Touchpad iki parmakla sürekli yakınlaştırır. Animasyon 120 ms, kapatılabilir.
- **Pencereyle yakınlaştır (Z, P):** iki köşe tıklanır, çerçeve önizlenir, ekran oranı korunarak sığdırılır.
- **Ölçeğe göre:** durum çubuğundaki ölçek kutusuna 1000 yazılınca ekran 1/1000 olur (ekranın fiziksel DPI’ı kullanılır; ilk açılışta kalibrasyon sorulur).
- **Görünüm geçmişi:** son 20 görünüm; “Önceki görünüm” ve “Sonraki görünüm”. Nesne düzenlemesi geçmişe görünüm eklemez.
- **Seçilene yakınlaştır:** seçim kutusu ekranın %80’ini doldurur.
- **Büyük koordinat hassasiyeti:** çizim GPU’ya kamera merkezine göre göreli koordinatla gönderilir (relative-to-eye). TM30 gibi 7 basamaklı koordinatlarda titreme ve kayma olmaz.
- **Bağlı pencereler:** planda imleç eksene en yakın km’yi bulur; boy kesitte o km’de dikey çizgi, en kesit penceresinde o km’nin kesiti. Herhangi bir pencerede tıklama diğerlerini o konuma kaydırır (ayar).

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T3.01 | Yakınlaştırma türleri | Pencere, tümü, seçilene, önceki, ölçek | Her biri beklenen görünüm kutusunu verir |
| T3.02 | Tümünü göster süresi | 1M nesne | 100 ms’den kısa |
| T3.03 | Sınırsız kaydırma | Çizim kapsamının 100 kat dışına kaydır | Engel yok, REGEN gerekmez |
| T3.04 | Büyük koordinat | 4 182 000 kuzeyde 1 mm’lik çizgiye yakınlaş | Titreme yok; okunan koordinat 1e-4 m içinde |
| T3.05 | Kayıtlı görünüm | Kaydet, değiştir, uygula | Görünüm, katmanlar ve ölçek geri gelir |
| T3.06 | Çoklu pencere | 4 pencere, her birinde farklı katman görünürlüğü | Ayarlar birbirini etkilemez |
| T3.07 | Bağlı pencereler | Planda imleci eksen boyunca gezdir | Boy kesit işareti aynı karede, km farkı 0 |
| T3.08 | Görüntü kümesi | Seçileni yalıt, geri al | Tüm görünürlük eski haline döner |
| T3.09 | Çizim sırası | Taramaları arkaya, yazıları öne | Piksel örneklemesiyle doğru üstlük |
| T3.10 | Pencere ayarları | Bir pencerede nokta numaralarını kapat | Diğer pencerelerde görünmeye devam eder |
| T3.11 | Kuzey oku ve ölçek çubuğu | Döndürülmüş görünüm | Ok doğru kuzeyi, çubuk doğru uzunluğu gösterir |
| T3.12 | Arka plan haritası | TM30 projede aç | Bilinen bir yapı köşesi 1 m içinde çakışır |
| T3.13 | Ölçeğe göre ekran | 1/1000 ayarla, ekranda 100 m ölç | Cetvelle 100 mm ± 2 mm |

## 4. Seçim

Seçim, AutoCAD’in pencere/kesişen mantığını MicroStation’ın çit modlarıyla birleştirir; üstüne mühendislik sorguları ve canlı kümeler ekler.

### Tek nesne

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Üzerine gelme önizlemesi | A, M | İmleç altındaki nesne tıklamadan önce vurgulanır; yanında tür ve katman ipucu çıkar. |
| Seçim kutusu boyutu | A pickbox | Varsayılan 6 px, ayarlanır. En yakın nesne kazanır; eşitlikte üstteki. |
| Üst üste nesneler | A seçim döngüsü | Shift+Boşluk ile sırayla geçilir. Belirsizlikte küçük liste açılır: tür, katman, uzunluk. |
| Kilitli nesne | M Lock | Nesne veya katman kilitliyse seçilmez, üzerine gelince kilit simgesi görünür. |
| Çift tık | A | Nesnenin düzenleyicisini açar: yazıda metin, blokta öznitelik, parselde parsel bilgisi. |

### Alan seçimi ve çit

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Pencere | A | Soldan sağa: tamamen içindekiler. Mavi, düz kenarlı dikdörtgen. |
| Kesişen | A | Sağdan sola: dokunanlar da. Yeşil, kesik kenarlı dikdörtgen. |
| Kement (lasso) | A | Basılı tutup sürükleme: serbest şekil. Yön kuralı aynıdır. |
| Çit şekilleri | M fence | Dikdörtgen, çokgen, daire, mevcut kapalı nesneden (örneğin parsel sınırı), çizgi (çizginin kestiği nesneler). |
| Çit modları | M | İçinde, Kesişen, Kırp, Dışında, Dışında+Kesişen, Dışında+Kırp. Mod durum çubuğunda görünür ve tıklanarak değişir. |
| Kırp modu | M clip | Kopyala, taşı, sil ve dışa aktar çit sınırında keserek çalışır. Pafta kesme ve parsel çıkarma tek adımdır. |
| Çiti düzenle | M modify fence | Çitin köşeleri tutamaçla taşınır; çit adlandırılıp kaydedilir. |

### Seçim modları ve komut sırası

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Yeni / Ekle / Çıkar / Tersine çevir | M | Düğmeler seçim çubuğunda. Kısayol: tık ekler (A varsayılanı; ayardan “tık yeni seçim başlatır” yapılabilir, M davranışı), Shift+tık çıkarır (A), Ctrl+Shift+tık tersine çevirir, boşluğa tık veya Esc seçimi temizler. |
| Nesne önce, komut sonra | A noun-verb | Seç → komut. Seçim komuta aktarılır. |
| Komut önce, nesne sonra | A, M | Komut → seç → Enter veya sağ tık ile bitir. |
| Önceki ve son | A P, L | “Önceki seçim” ve “son çizilen” her komutta seçenek olarak sunulur. |
| Seçimi geri al | Y | Seçim değişiklikleri ayrı bir geçmişte tutulur; Ctrl+Shift+Z ile önceki seçime dönülür. |

### Akıllı seçim

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Benzerini seç | A SELECTSIMILAR | Aynı tür ve katman; hangi özelliklerin eşleşeceği seçilir (renk, stil, blok adı, nokta kodu). |
| Sorguyla seç | A QSELECT, FILTER; M select by attributes | Yazılı ifade: `katman = YOL_KENAR ve uzunluk > 50`. Görsel kural oluşturucu da vardır. |
| Mühendislik sorguları | Y | “128/4 içindeki noktalar”, “eksenden 20 m içindeki binalar”, “kotu 920–925 arası noktalar”, “kapanmamış poligonlar”, “çift çizgiler”, “yazısı olmayan parseller”. |
| Kayıtlı sorgular | Y | Sorgu adlandırılır, menüde ve sağ tıkta çıkar. Standart paketlerle hazır sorgular gelir. |
| Adlandırılmış gruplar | A GROUP, M named group | Kalıcı gruplar. Bir üyeye tıklayınca grup seçilir; geçici olarak açılıp tek üye seçilebilir. |
| Canlı kümeler | Y | Kurala bağlı küme. Kurala uyan yeni nesne kendiliğinden katılır, uymayan çıkar. |
| Seçim özeti | A kısmen | “214 nesne: 180 nokta, 30 çizgi, 4 poligon”. Türe tıklayınca seçim o türe daralır. |

### Akışlar

**Tıklama çözümleme**

1. İmleç etrafında seçim kutusu içindeki adaylar R-tree’den alınır; kapalı, donuk ve kilitli katmanlar elenir.
2. Her aday için gerçek geometriye ekran mesafesi hesaplanır (sınır kutusuna değil).
3. En yakın kazanır. Fark 1 px’ten azsa öncelik: seçili olmayan > çizim sırasında üstte olan > daha küçük nesne.
4. Birden fazla aday 1 px içindeyse imleç yanında “+2” rozeti çıkar; Shift+Boşluk adım adım döner, ya da tıklayınca liste açılır (ayar).
5. Dolu nesneler (tarama, dolgu) yalnız kenarından seçilir; içinden seçim ayarla açılır. Parsel içine tıklamak parseli seçer (harita nesneleri istisnası).

**Sürükleme ve pencere**

- Fare basılı 4 px’ten fazla hareket ederse kement, bırakıp iki tıklamayla pencere. Yön, ilk tıklamaya göre belirlenir ve sürükleme sırasında değişebilir.
- Pencere açıkken Ctrl ile kesişen/pencere arasında zorla geçiş yapılır.
- Pencere sırasında seçilecek nesneler canlı vurgulanır (önizleme).

**Çit komutu**

1. Çit şekli seçilir (dikdörtgen, çokgen, daire, nesneden, çizgi).
2. Çit çizilir; çit kalıcıdır, başka komut çalışırken de durur, turuncu kesik çizgiyle görünür.
3. Çite uygulanacak komut verilir (kopyala, taşı, sil, dışa aktar, seçim kümesine çevir). Mod o an durum çubuğunda yazılıdır.
4. Kırp modunda kesilen nesnelerin parçaları önizlenir; onayla uygulanır.

### Sorgu dili

- Biçim: `alan işleç değer`, `ve`, `veya`, `değil`, parantez. İşleçler: `=`, `!=`, `<`, `>`, `<=`, `>=`, `içerir`, `ile başlar`, `arasında`.
- Alanlar: `tür`, `katman`, `renk`, `çizgitipi`, `uzunluk`, `alan`, `kapalı`, `kot`, `kod`, `no`, `blok`, `yazı`, ve kullanıcı ek alanları.
- Mekansal işleçler: `içinde(<nesne>)`, `kesişir(<nesne>)`, `uzaklık(<nesne>) < 20`, `dışında(<nesne>)`. Nesne `parsel 128/4`, `nokta P47`, `seçim` ya da `çit` olabilir.
- Denetim sorguları: `açık poligon`, `çift nesne`, `sıfır uzunluk`, `kendini kesen`, `etiketsiz`.
- İngilizce karşılıklar da çalışır (`type`, `layer`, `inside`...). Hatalı ifadede hata yeri altı çizili gösterilir.
- Örnek: `tür = nokta ve içinde(parsel 128/4) ve kot arasında 920 925`

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T4.01 | Üzerine gelme | 1M nesnede imleç gezdir | Vurgu aynı karede (16 ms) |
| T4.02 | Seçim kutusu | 6 px ve 12 px ayarla | Kutu dışındaki nesne seçilmez |
| T4.03 | En yakın kazanır | 0,5 ve 3 px uzaklıkta iki çizgi | 0,5 px’teki seçilir |
| T4.04 | Seçim döngüsü | Üç üst üste çizgi, Shift+Boşluk | Üçü de sırayla vurgulanır |
| T4.05 | Kilitli | Kilitli katmana tıkla | Seçilmez, kilit simgesi görünür |
| T4.06 | Çift tık | Yazı, blok, parsel | Doğru düzenleyici açılır |
| T4.07 | Pencere | Hazır test çizimi | Beklenen nesne listesi birebir |
| T4.08 | Kesişen | Çapraz çizginin sınır kutusuna dokunan ama çizgiye dokunmayan pencere | Çizgi seçilmez |
| T4.09 | Kement | Serbest şekil, iki yön | Beklenen liste birebir |
| T4.10 | Çit şekilleri | Beş şekil | Her biri beklenen liste |
| T4.11 | Çit modları | Altı mod | Her biri beklenen liste |
| T4.12 | Kırp modu | Parsel sınırıyla kopyala | Kesik geometri 1e-9 m içinde beklenenle aynı |
| T4.13 | Çit düzenleme | Köşe taşı, kaydet, geri çağır | Çit aynı geri gelir |
| T4.14 | Modlar | Yeni, ekle, çıkar, tersine çevir | Seçim kümesi beklenenle aynı |
| T4.15 | Nesne önce | Seç, sonra Taşı | Seçim sorulmadan kullanılır |
| T4.16 | Komut önce | Taşı, sonra seç, sağ tık | Seçim kapanır, komut sürer |
| T4.17 | Önceki ve son | P ve L seçenekleri | Doğru kümeler |
| T4.18 | Seçim geçmişi | 3 seçim değişikliği, Ctrl+Shift+Z | Her adımda önceki küme |
| T4.19 | Benzerini seç | Eşleşme ölçütlerini değiştir | Sonuç ölçütle tutarlı |
| T4.20 | Sorgu dili | 40 hazır ifade ve 10 hatalı ifade | Doğru sonuçlar; hatalılarda doğru hata yeri |
| T4.21 | Mühendislik sorguları | Altı örnek sorgu | Bağımsız hesapla aynı liste |
| T4.22 | Kayıtlı sorgu | Kaydet, sağ tıktan çağır | Aynı sonuç |
| T4.23 | Gruplar | Gruptan üyeye tıkla, geçici aç | Grup ve tek üye seçimi doğru |
| T4.24 | Canlı küme | Kurala uyan nesne çiz, uymayana çevir | Aynı karede katılır ve çıkar |
| T4.25 | Seçim özeti | Karışık seçim, türe tıkla | Sayılar doğru; seçim daralır |
| T4.26 | Hız | 1M nesne | Pencere 50 ms, sorgu 200 ms içinde |

## 5. Hassasiyet: yakalama, izleme, hassas giriş

Yanlış noktaya yakalama bütün modele yayılan hata üretir; bu yüzden yakalama her zaman önce gösterir, sonra alır.

### Nesne yakalama

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Yakalama türleri | A OSNAP, M snap modes | Uç, orta, merkez, düğüm (nokta), kesişim, görünen kesişim, uzantı, dörtte bir, dik, teğet, en yakın, paralel, ekleme noktası, geometrik merkez (ağırlık merkezi). |
| Harita yakalamaları | Y | Nokta numarası, parsel köşesi, eksen km’si (“0+420”), yüzey üzerindeki kot (Z otomatik yüzeyden). |
| Sürekli yakalamalar | A running osnap | F3 açar/kapatır. Hangi türlerin açık olduğu durum çubuğunda simgeyle görünür. |
| Tek seferlik yakalama | A Shift+sağ tık, M tentative | Shift+sağ tık menüsü ya da kısa ad yazarak (END, MID, PER). Sadece o nokta için geçerli. |
| Geçici nokta (onaylı yakalama) | M tentative point | İsteğe bağlı iki adımlı mod: önce yakala ve göster, ikinci tıkla kabul et. Kalabalık çizimde hatayı önler. |
| Yakalama işareti | A marker, M AccuSnap | Her türün kendi şekli ve adı imleç yanında. Tab ile aynı yerdeki alternatif yakalamalar arasında geçilir. |
| Öncelik | Y | Birden çok aday varsa: uç ve kesişim > merkez > orta > en yakın. Öncelik ayarlanır. |

### İzleme ve kısıtlar

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Orto | A F8 | Yatay ve dikey kilit. Orto ve kutupsal birbirini kapatır. |
| Kutupsal izleme | A F10 | Ayarlanabilir açı adımı (örnek 15° veya 50 grad). |
| Yakalama izleme | A F11 | Yakalanan noktalardan yatay, dikey ve kutupsal hizalama çizgileri. İki noktanın izdüşüm kesişimi. |
| Açı kilidi | A `<45` | Komut satırında `<45` ya da grad için `<50g`. |
| AccuDraw tarzı kilitler | M AccuDraw | İmleç yanında mesafe ve açı kutusu. Tab ile kutu geçilir, değer yazılınca kilitlenir. Kilitler bir sonraki noktada kendiliğinden çözülür. |
| Geçici koordinat ekseni | M AccuDraw orijin, A UCS | Bir çizgi veya parsel kenarına hizalanmış geçici eksen; o kenara göre ileri, sağ, sol girilir. |
| Izgara | A F7, F9 | Görüntü ve yakalama ayrı açılır. Izgara araliğı yakınlaştırmaya göre uyumlanır. |

### Koordinat ve harita girişi

| Giriş | Örnek | Anlam |
| --- | --- | --- |
| Mutlak | `421318.40,4182702.15` | Projenin koordinat sisteminde Doğu, Kuzey (A sırası X,Y). |
| Göreli | `@25,-10` | Son noktaya göre. |
| Kutupsal | `@50<120` | Son noktadan 50 m, 120° (veya grad). |
| Semt ve mesafe | `@s 156.2345g 42.10` | Harita altışkanlığı: kuzeyden saat yönünde semt (grad), mesafe. |
| Nokta numarası | `P47` | O noktanın koordinatı. `P47+12k` gibi “12 m kuzey” ofseti de kabul edilir. |
| Eksen üzeri | `0+420 sağ 7.5` | Eksenin 0+420 km’sinde, ekseninden 7,5 m sağda. |
| Başka koordinat sistemi | `wgs 37.7781 29.0915` | Girilen coğrafi koordinat projeye dönüştürülür. |
| Dinamik giriş | A F12 | İmleç yanındaki kutular aynı formatları kabul eder; komut satırına gitmeye gerek yoktur. |

- Açı birimi (derece veya grad) ve yön kuralı (matematik veya jeodezik) proje ayarıdır ve durum çubuğunda görünür. Ana ekran tasarımında “grad · 0.001”.

### Akışlar

**Yakalama çözümleme (her imleç hareketinde)**

1. İmleç etrafındaki yakalama yarıçapı (varsayılan 10 px) içindeki nesneler R-tree’den alınır.
2. Açık yakalama türlerinin aday noktaları hesaplanır. Kesişimler yalnız yarıçap içindeki nesne çiftleri için hesaplanır.
3. Aday sıralaması: önce tür önceliği, sonra ekran mesafesi. Öncelik: uç = kesişim = düğüm > merkez > orta > dik/teğet > en yakın.
4. Kazanan aday işaretlenir; Tab sonraki adaya geçer. İmleç adaydan yarıçap dışına çıkınca işaret kalkar.
5. Yakalanan noktanın Z değeri nesneden gelir; nesne 2B ise ve yüzey yakalaması açıksa yüzeyden okunur. Hangisinin kullanıldığı rozette yazılır.

**İzleme**

- Yakalama noktası üzerinde 300 ms durunca nokta “edinilir” (küçük + işareti). En fazla 7 edinilmiş nokta tutulur.
- İmleç edinilmiş noktanın yatay, dikey veya kutupsal hizasına gelince noktalı izleme çizgisi çıkar ve imleç hizaya yapışır. İki hizanın kesişimi de yakalanabilir.
- Hizadayken yazılan sayı o hiza boyunca mesafe olarak kullanılır.

**Kilitli giriş kutusu (AccuDraw tarzı)**

1. Nokta isteyen komutta ilk noktadan sonra imleç yanında iki kutu çıkar: Mesafe ve Açı (kutupsal) ya da ΔE ve ΔN (dik). Boşluk tuşu ikisi arasında geçiş yapar.
2. Kutuya yazılan değer kilitlenir (kutuda kilit simgesi); imleç yalnız kalan serbestlikte hareket eder.
3. Tab sonraki kutuya geçer; Enter ya da tıklama noktayı kabul eder; kilitler çözülür.
4. Kutudayken `E` geçici ekseni seçili kenara hizalar, `O` geçici ekseni imleçteki noktaya taşır.

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T5.01 | Yakalama türleri | Her tür için hazır geometri | Beklenen nokta 1e-9 m içinde |
| T5.02 | Harita yakalamaları | Nokta no, parsel köşesi, km, yüzey kotu | Doğru nokta ve Z; yüzey kotu bağımsız TIN enterpolasyonuyla 1e-9 m içinde |
| T5.03 | Sürekli yakalama | F3 aç/kapa | Durum çubuğu ve davranış tutarlı |
| T5.04 | Tek seferlik | END yaz, bir nokta al | Sadece o noktada geçerli |
| T5.05 | Geçici nokta | İki adımlı mod | İlk tık nokta vermez, ikinci tık kabul eder |
| T5.06 | İşaret ve Tab | Aynı yerde uç ve kesişim | Tab ile ikisi arasında geçilir |
| T5.07 | Öncelik | Uç ve en yakın aynı mesafede | Uç kazanır |
| T5.08 | Orto ve kutupsal | F8 ve F10 | Birbirini kapatır; açılar adıma oturur |
| T5.09 | Yakalama izleme | İki noktadan hizaların kesişimi | Beklenen nokta 1e-9 m içinde |
| T5.10 | Açı kilidi | `<45`, `<50g` | Doğrultu tam 45° ve 50 grad |
| T5.11 | Kilit kutuları | Mesafe 25 kilitle, açıyı imleçle ver | Nokta tam 25 m uzakta |
| T5.12 | Geçici eksen | Parsel kenarına hizala, ileri 10 sağ 2 | Bağımsız hesapla 1e-9 m içinde |
| T5.13 | Izgara | Yakınlaştır ve uzaklaştır | Kademe 8 px kuralına uyar |
| T5.14 | Mutlak ve göreli | Tablodaki her giriş biçimi | Beklenen koordinat |
| T5.15 | Semt ve mesafe | 6 kenarlı kapalı poligon | Kapanış farkı 1e-6 m’den küçük |
| T5.16 | Nokta numarası | `P47`, `P47+12k` | Doğru koordinat |
| T5.17 | Eksen üzeri | `0+420 sağ 7.5` | Bağımsız eksen hesabıyla 1e-6 m içinde |
| T5.18 | Başka koordinat sistemi | `wgs` girişi | pyproj sonucuyla 1 mm içinde |
| T5.19 | Hız | 1M nesnede imleç hareketi | Aday 16 ms içinde |

## 6. Çizim nesneleri ve harita nesneleri

Temel CAD nesneleri eksiksiz olur; harita nesneleri ise ne olduğunu bilen, hesabı kendi taşıyan nesnelerdir.

### Temel nesneler

| Nesne | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Çizgi | A LINE, M | Zincir halinde devam eder; Enter, Boşluk veya sağ tık > Bitir ile biter. K (Kapat) ve G (Geri) seçenekleri. |
| Polyline | A PLINE | Çizgi ve yay parçaları, sabit veya değişken kalınlık, kapalı/açık. 2B ve 3B (köşe başına Z). |
| Yay | A ARC, M | Başlangıç-orta-bitiş, merkez-başlangıç-açı, başlangıç-bitiş-yarıçap, teğet devam. |
| Daire | A CIRCLE | Merkez-yarıçap, merkez-çap, 2 nokta, 3 nokta, teğet-teğet-yarıçap. |
| Dikdörtgen ve çokgen | A REC, POL | Pah ve yuvarlama seçenekli; döndürülmüş dikdörtgen; iç/dış teğet çokgen. |
| Spline ve elips | A | Kontrol noktalı ve geçiş noktalı spline; elips ve elips yayı. |
| Tarama ve dolgu | A HATCH | ISO ve harita desenleri, düz dolgu, saydamlık, desen başlangıcı. Sınır bağlıdır: sınır değişince tarama güncellenir. Açık sınırda boşluk yeri kırmızı halkayla gösterilir. |
| Bulut (revizyon) | A REVCLOUD | Dikdörtgen, çokgen, serbest ve mevcut nesneden; tutamaçla düzenlenir. |
| Yardımcı çizgiler | A XLINE, RAY | Sonsuz ve yarı sonsuz çizgi; çıktıya girmez (ayrı katman). |
| Yazı, ölçü, blok |  | Bölüm 9 ve 10. |

### Harita nesneleri

| Nesne | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Nokta | N | Numara, kod, Y, X, Z, açıklama, ölçüm kaynağı (GNSS, total station). Numara ve kot etiketi nesneye bağlı. Nokta numarası projede tekildir. |
| Nokta grubu | N, Civil 3D | Kurala göre grup: kod = ZEMIN, kot aralığı, numara aralığı. Grup görünüm stili taşır. Canlıdır. |
| Parsel | N | Topolojik: komşu parsellerle ortak kenarı paylaşır. Ada/parsel no, alan, çevre ve köşe listesini bilir. Boşluk ve bindirme anında işaretlenir. |
| Yüzey (TIN) | N, Civil 3D | Noktalardan, kırık çizgilerden ve sınırdan üretilir. Kaynak değişince yeniden üretilir. Eş yükselti eğrileri, eğim ve yön haritası stildir. |
| Eksen | N NetPro, Civil 3D | Bağlı nesne: aliyman, klotoid, kurp. Km etiketleri ve yönetim noktaları (TS, SC, CS, ST) canlı. Yol modülü tasarımı (7-Yol.png). |
| Kesit hattı | Y | Plan üzerinde taşınabilir hat; bağlı kesit penceresi anında güncellenir. |
| Koordinat sistemi bilgisi | Y | Her proje bir EPSG kodu taşır. Nesneler projeksiyon düzlemindedir; alanlar hem düzlem hem elipsoit olarak gösterilebilir. |

### Kabul testleri

- Her çizim komutunun her seçeneği bir senaryo testiyle çizilir; sonuç geometrisi beklenenle 1e-9 m içinde eşleşir.
- Parsel alanı Gauss (shoelace) formülüyle hesaplanır ve bağımsız referansla karşılaştırılır.
- Ortak kenarı olan iki parselde bir köşe taşınınca iki parselin alan toplamı değişmez (boşluk ve bindirme oluşmaz).
- Taramalı bir sınır taşınınca tarama aynı karede güncellenir.

## 7. Değiştirme komutları ve tutamaçlar

Her değiştirme komutu tıklamadan önce sonucu önizler ve hangi hesapları etkileyeceğini gösterir.

### Komutlar

| Komut | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Sil | A E, M | Seçili nesneler; Delete tuşu da çalışır. Bağlı nesne varsa (örnek: yüzeyin kaynağı noktalar) uyarı ve etki listesi. |
| Taşı ve kopyala | A M, CO | İki yöntem: taban noktası + hedef, ya da yön + mesafe. Kopyada çoklu yerleştirme ve dizi seçeneği. |
| Paralel taşı/kopyala | M Move/Copy Parallel | Mesafe girilir, taraf tıklanır; orijinali koru seçeneği. |
| Ötele | A O | Mesafe veya noktadan geçen; çoklu öteleme tek komutta; katman seçeneği (kaynak veya geçerli). |
| Kırp ve uzat | A TR, EX, M | Hızlı mod: sınır seçmeden, imleç altındaki parça kırpılır. Çizgi çekerek çoklu kırpma. Shift ile kırp ve uzat arasında geçiş (A). |
| Elemana kadar uzat/kısalt | M Trim to Element | İki nesneyi birbirine kadar uzatır veya kısaltır: tek adımda köşe. |
| Aynala | A MI | Ayna çizgisi iki noktayla; kaynağı sil seçeneği. Yazılar ters dönmez (A MIRRTEXT kapalı davranışı). |
| Döndür ve ölçekle | A RO, SC | Referans seçeneği: “bu kenarı şu kenara hizala”. Kopya seçeneği. |
| Esnet | A S | Kesişen seçimle; çok nesneli köşe taşıma. |
| Hizala | A ALIGN | İki nokta çiftiyle taşı-döndür-ölçekle. Harita: “bu çizimi bu iki nirengi noktasına oturt” (Helmert dönüşümü ve artık hata raporu). |
| Dizi | A AR | Dikdörtgen, kutupsal, yol boyunca. Dizi ilişkili kalır: sayı ve aralık sonradan değişir. |
| Yuvarla ve pah | A F, CHA | Yarıçap 0 = keskin köşe. Polyline’ın tüm köşelerine tek seferde. |
| Patlat, birleştir, kır | A X, J, BR | Patlatma bağlantıları koparır; uyarı verir. Birleştirme uçları tolerans içindeyse birleştirir; tolerans ayarlanır. |
| Polyline düzenle | A PE | Köşe ekle, sil, taşı; kalınlık; düzleştir; ters çevir; ardışık çift köşeleri temizle. |
| Özellik eşle | A MA | Kaynaktan hedeflere; hangi özelliklerin aktarılacağı seçilir. |
| Kilitle ve aç | M Lock | Nesne düzeyinde kilit; kilitli nesne silinmez, taşınmaz. |
| Çizim temizliği | A OVERKILL | Çift çizgiler, üst üste parçalar, sıfır uzunluklu nesneler; önce rapor, sonra onayla düzeltme. |

### Tutamaçlar

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Tutamaç gösterimi | A grips | Seçili nesnede köşe, orta ve merkez tutamaçları. 1000’den fazla seçili nesnede gizlenir (ayar). |
| Çok işlevli tutamaç | A | Üzerine gelince menü: köşeyi taşı, köşe ekle, köşeyi sil, yaya çevir, düz çizgiye çevir. |
| Tutamaçla komut | A Enter ile döngü | Tutamaç tutulunca Boşluk ile Esnet > Taşı > Döndür > Ölçekle > Aynala arasında geçilir. Ctrl ile kopya. |
| Sayısal tutamaç | Y | Tutamaç sürüklenirken uzunluk ve açı kutusu çıkar; değer yazılır. |
| Mühendislik tutamaçları | Y | Platformda kot tutamaçı, eksende PI tutamaçı, boy kesitte PVI tutamaçı. Kazi, Yol ve Arazi ekran tasarımlarındaki gibi. |

### Bağlı düzenleme

- **Topolojik taşıma:** ortak kenarı olan parsellerde köşe taşınınca tüm komşular birlikte güncellenir.
- **Etki önizlemesi:** komut onaylanmadan, etkilenecek hesaplar (yüzey, kübaj, kesitler) panelde listelenir.

### Kabul testleri

- Her komut için senaryo testi; önizleme geometrisi ile onay sonrası geometri birebir aynıdır.
- Öteleme yay ve spline’da doğru sonuç verir: ötelenen eğriyle kaynak arasındaki mesafe her noktada istenen değerden 1e-6 m’den fazla sapmaz.
- Helmert hizalaması bilinen bir dönüşümle üretilmiş test verisinde parametreleri 1e-9 göreli hatayla bulur.
- 10 000 nesnelik kırp işlemi 200 ms içinde biter ve tek adımda geri alınır.

## 8. Katmanlar ve özellikler

Katmanlar çizimi düzenler, standartlar katmanları denetler; özellikler paneli mühendislik değerlerini de düzenlenebilir gösterir.

### Katmanlar

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Katman yöneticisi | A LA, M Level Manager | Tablo: göster, dondur, kilit, yazdır, renk, çizgi tipi, kalınlık, saydamlık, nesne sayısı, açıklama. Tasarım: 3-Layers.png. |
| Aç/kapa ve dondur | A | Kapalı: görünmez ama hesaplara dahil edilip edilmeyeceği sorulur. Donuk: bellekten ve hesaptan da çıkar, büyük çizimde hız kazandırır. |
| Kilit | A, M | Kilitli katman soluk görünür, yakalanır ama değiştirilemez. |
| Geçerli katman | A | Şeritte açılır liste. “Seçili nesnenin katmanını geçerli yap” tek tık. |
| Pencereye özel görünürlük | A VP freeze, M | Her pencerede ve paftada katman ayrı açılıp kapanır. |
| Katman durumları | A layer states | Katmanların açık/kapalı/renk durumu adla kaydedilir ve tek tıkla uygulanır (örnek: “Aplikasyon çıktısı”). |
| Filtreler ve gruplar | A, M filtre | Ad deseni (`YOL_*`), özellik ve kullanım filtresi; elle gruplar. |
| Katman yalıtma | A LAYISO | Seçilenin katmanı dışındakileri soldur veya gizle; tek tuşla geri. |
| Katman birleştir ve yeniden adlandır | A LAYMRG | Nesneler hedef katmana taşınır, boş katman silinir. Toplu yeniden adlandırma (desenle). |
| Standart paketleri | A standartlar, Y | KGM, TKGM, İller Bankası, firma ve müşteri paketleri: katman adları, renkleri, çizgi tipleri. |
| Standart denetimi | A CHECKSTANDARDS, Y | Standarda uymayan katman ve nesneler anında işaretlenir; tek tıkla düzeltme önerilir. |
| NCZ/DXF ad uyarısı | N, Y | Hedef formatın sınırları (örnek: NCZ katman adı uzunluğu) kayıttan önce gösterilir. Tasarım: 3-Layers.png. |

### Özellikler

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Özellikler paneli | A Ctrl+1 | Seçime göre genel, geometri ve mühendislik bölümleri. Tasarım: tasarim/v2/ana-ekran.png sağ panel. |
| Çoklu seçim | A | Ortak özellikler gösterilir, farklı olanlar “*çeşitli*” yazar. Değişiklik hepsine uygulanır. |
| Katmandan / Bloktan | A ByLayer, ByBlock | Renk, çizgi tipi, kalınlık, saydamlık katmandan ya da nesneye özel. Özel değer işaretli görünür. |
| Çizgi tipleri | A, M | Yükleme gerekmeden tüm standart tipler; genel ve nesne ölçeği; harita tipleri (sınır, çit, istinat, ayırıcı). |
| Çizgi kalınlığı | A | Ekranda aç/kapa; çıktıda her zaman gerçek kalınlık. |
| Mühendislik özellikleri | Y | Alan, çevre, uzunluk, kot aralığı, eğim, köşe sayısı canlı gösterilir. Alanı değiştirmek için “bu kenarı taşıyarak alanı 1000 m² yap” gibi ters hesap. |
| Köşe tablosu | Y | Poligon köşeleri tablo halinde: Doğu, Kuzey, Z düzenlenebilir; tablo ile çizim bağlıdır. |
| Ek veri | A xdata, M tags | Kullanıcı alanları (malik, pafta no, durum); sorgularda ve etiketlerde kullanılır. |

### Kabul testleri

- 10 000 katmanlı çizimde katman yöneticisi 300 ms içinde açılır; aramada sonuç 50 ms içinde görünür.
- Dondurulan katmanın nesneleri çizim ve yakalama süresine katılmaz (ölçümle doğrulanır).
- Ters alan hesabı hedef alanı 1e-6 m² içinde tutturur ve bağımsız hesapla doğrulanır.
- Çoklu seçimde değiştirilen özellik tek geri alma adımıdır.

## 9. Bloklar, semboller, referans dosyalar

Bloklar DWG ile tam uyumlu kalır; akıllı semboller bulunduğu yerden değer okur, referanslar koordinat sistemini bilir.

### Bloklar ve semboller

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Blok tanımla | A B, M cell | Ad, taban noktası, nesneler; “kaynak nesneleri bloka çevir” seçeneği. |
| Blok ekle | A I, M Place Cell | Kütüphane paneli önizlemeli; sürükle-bırak; ölçek, dönüş, aynalama ekleme sırasında. |
| Blok kütüphanesi | A, M cell library | Klasör ve dosya bazlı kütüphaneler; projeler arası paylaşım; arama. |
| Öznitelikler | A ATTDEF | Bloka bağlı değerler; tabloya ve dış dosyaya aktarım. |
| Blok düzenleyici | A BEDIT, REFEDIT | Yerinde düzenleme; değişiklik tüm kopyalara yansır. |
| Dinamik blok | A | Parametreli bloklar (uzunluk, görünüm seçimi) okunur ve korunur. |
| Göreceli katman | M relative | Blok, geçerli katmana göre kendi katmanlarını kaydırabilir (seçenek). |
| Akıllı semboller | Y | Kot sembolü nokta veya yüzeyden kotu okur; eğim oku iki noktadan eğimi okur; nirengi sembolü nokta bilgisini taşır. Kaynak değişince sembol güncellenir. |
| Bağlantı (association) | M association | Sembol bir nesneye bağlanır; nesne taşınınca sembol de taşınır. |
| Harita sembol setleri | N, Y | Standart paketlerle gelir: çit, elektrik direği, rogar, ağaç, yangın musluğu vb. Nokta koduna göre otomatik yerleşim. |

### Referans dosyalar

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Dış referans ekle | A XREF, M reference attach | DWG, DXF, NCZ ve görüntü dosyaları; ekle veya üst üste bindir modu; göreli ve mutlak yol. |
| Referans yöneticisi | A, M | Liste: durum (yüklü, bulunamadı, güncellenmiş), yol, koordinat sistemi; yeniden yükle, ayır, bağla (bind). |
| Referans kırpma | A XCLIP, M clip | Dikdörtgen veya çokgen sınır; ters kırpma. |
| Referans katmanları | A, M | Referansın katmanları ayrı açılıp kapanır ve projeye kaydedilir; referans değişse de korunur. |
| Değişiklik bildirimi | A | Referans dosya diskte değişince durum çubuğunda bildirim; tek tıkla yeniden yükleme. |
| Koordinat sistemli referans | Y | Referansın EPSG’si projeninkinden farklıysa (örnek ED50 → TUREF) otomatik dönüştürülür. Dönüşüm yöntemi ve beklenen doğruluk gösterilir. |
| Raster ve PDF alt katmanı | A PDF underlay | GeoTIFF koordinatıyla yerine oturur; koordinatsız görüntü iki veya daha fazla noktayla oturtulur (artık hata raporuyla). |

### Kabul testleri

- DWG’den okunan her blok tanımı ve öznitelik, DWG’ye yazılıp tekrar okunduğunda kayıpsızdır (diferansiyel test). Yazıcı şimdilik R2000 olduğu için dinamik blok parametreleri yazılamaz; bu durumda kayıttan önce uyarı verilir.
- ED50 referansın TUREF projeye dönüşümü bağımsız referans uygulamayla (pyproj) karşılaştırılır; fark 1 mm’den küçük.
- Akıllı kot sembolü, kaynağı değiştiği aynı karede yeni değeri gösterir.

## 10. Yazı, etiket, ölçü

Yazı ve ölçü AutoCAD düzeyinde eksiksizdir; etiketler ise nesneye bağlıdır ve değerini nesneden okur.

### Yazı

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Tek satırlı yazı | A DT, M | Yerleşim noktası, yükseklik, açı; hizalama (sol, orta, sağ, üst, alt). |
| Çok satırlı yazı | A MT | Yerinde düzenleyici: kalın, italik, renk, sütun, sekme, girinti, numaralı liste, özel karakter (², °, ±, ø). Çift tıkla düzenlenir. |
| Yazı stilleri | A STYLE | Ad, yazı tipi (TrueType ve SHX), yükseklik, genişlik oranı, eğim. Standart paketlerle gelir. |
| Alanlar (fields) | A FIELD | Yazı içinde canlı değer: `{ALAN}`, `{KOT}`, `{TARIH}`, `{PROJE_ADI}`. En kesit şablonundaki değişkenlerle aynı sistem. |
| Bul ve değiştir | A FIND | Tüm yazılarda, blok özniteliklerinde ve tablolarda; sınırlı alan (seçim içinde). |
| Yazım denetimi | A SPELL | Türkçe ve İngilizce sözlük. |
| Tablo | A TABLE | Hücreli tablo; formül; Excel’den yapıştırma; nesnelere bağlı tablo (koordinat özeti, kübaj tablosu). |

### Etiketler

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| İşaret çizgisi | A MLD | Çoklu çizgi, ok tipi, yazı veya blok içerik; tutamaçtan kol ekle ve sil. |
| Bağlı etiket | Y, Civil 3D | Nesnenin bir özelliğini gösterir: parsel no ve alan, nokta no ve kot, çizgi uzunluğu ve semti, boru çapı ve eğimi. Nesne değişince etiket değişir. |
| Etiket stilleri | Y | Hangi özellik, hangi biçim (ondalık, birim), hangi konum. Standart paketlerle gelir. |
| Çakışmasız yerleşim | Y | Nokta no, kot ve parsel etiketleri üst üste gelmeyecek şekilde otomatik yerleşir; elle taşınan etiket kilitlenir. |
| Toplu etiketleme | N, Y | “Tüm parsellere alan yaz”, “tüm noktalara kot yaz” tek komut; yeni nesneler otomatik etiketlenir (seçenek). |

### Ölçüler

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Akıllı ölçü | A DIM | Nesneye göre tür seçer: çizgiye doğrusal, daireye çap/yarıçap, iki çizgiye açı. İmleç gezerken önizler. |
| Ölçü türleri | A | Yatay, dikey, hizalı, döndürülmüş, açı, yay uzunluğu, yarıçap, çap, koordinat (ordinate), taban çizgisinden ve zincir. |
| Ölçü stilleri | A DIMSTYLE | Ok, yazı, birim, tolerans, ölçek; standart paketlerle gelir. |
| İlişkili ölçü | A | Ölçü nesneye bağlıdır; nesne değişince değer ve konum güncellenir. Bağı kopan ölçü işaretlenir. |
| Harita ölçüleri | Y | Kenar ölçüsü (parsel kenarlarına toplu), semt-mesafe yazısı, eğim yüzdesi, kot farkı. |
| Düzlem ve arazi uzunluğu | Y | Ölçü projeksiyon düzleminde mi, arazide mi (ölçek faktörü ve kot düzeltmeli) gösterileceği seçilir. |

### Kabul testleri

- Bağlı alan etiketi, parsel köşesi taşınınca aynı karede doğru değeri gösterir.
- 5000 nokta etiketinin çakışmasız yerleşimi 1 s içinde biter; çakışan etiket sayısı raporlanır ve sıfır hedeflenir.
- Arazi uzunluğu düzeltmesi (TM ölçek faktörü ve kot indirgemesi) bağımsız jeodezik hesapla karşılaştırılır.

## 11. Pafta, düzen, çıktı

AutoCAD’deki dört ayrı ölçekleme yöntemi yerine tek yöntem vardır: model gerçek boyutta çizilir, yazı ve semboller paftanın ölçeğini bilir.

### Pafta ve düzen

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Model ve pafta | A model/paper space | Alt sekmeler: Model ve paftalar. Pafta sekmesi yeniden adlandırılır, kopyalanır, sıralanır. |
| Pafta pencereleri | A MVIEW | Dikdörtgen ve çokgen pencere; ölçek listeden (1/500, 1/1000, 1/2000...); görünüm kilidi; döndürülmüş pencere (yol boyunca). |
| Ölçek bilen açıklama | A annotative | Yazı, etiket, ölçü ve sembol çıktıda mm olarak tanımlanır; her pencerede kendi ölçeğine göre doğru boyutta görünür. Tek yöntem budur. |
| Antet | A title block | Şablon antet; alanlar proje bilgisinden dolar ({PROJE\_ADI}, {PAFTA\_NO}, {OLCEK}, {TARIH}). Tasarım: 5-Template.png. |
| Pafta seti | A Sheet Set | Proje paftalarının listesi; numaralandırma; içindekiler paftası otomatik. |
| Harita pafta indeksi | N, Y | Ulusal pafta bölümlemesine (örnek 1/1000) göre otomatik pafta üretimi; komşu pafta gösterimi; pafta kenarında koordinat yazıları. |
| Yol boyunca paftalar | Civil 3D plan-profil | Eksen boyunca dönen plan paftaları ve altında boy kesit; en kesit paftaları (5-Template.png şablonuyla). |

### Çıktı

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Yazdır | A PLOT | Yazıcı, kağıt, alan, ölçek, konum; canlı önizleme aynı pencerede. |
| Sayfa ayarları | A PAGESETUP | Adla kaydedilir, paftaya bağlanır, başka projeden alınır. |
| Çizgi kalınlığı ve renk tablosu | A plot style | Renge göre ve katmana göre kalınlık; tek renk, gri tonlama; tablo düzenleyici. |
| PDF | A | Vektör; aranabilir yazı; paftalar ve görünümler için yer imleri; katmanlı PDF (katman aç/kapa korunur). |
| Koordinatlı PDF | Y | GeoPDF: PDF okuyucuda koordinat okunur. |
| Toplu çıktı | A PUBLISH | Pafta setinin tamamı tek komutla; arka planda; sıra ve hata raporu. |
| Diğer biçimler |  | PNG/TIFF (çözünürlük seçmeli), SVG. |

### Kabul testleri

- 1/1000 paftada 2,5 mm olarak tanımlanan yazı çıktıda 2,5 mm ± 0,05 mm ölçülür; 1/500 penceresinde de aynıdır.
- PDF’te 1/1000 ölçekli 100 m’lik çizgi 100 mm ± 0,1 mm ölçülür.
- 100 paftalık toplu PDF çıktısı arka planda çalışır, arayüz kilitlenmez.
- Koordinatlı PDF’te okunan koordinat, çizimdeki koordinatla 1 cm içinde eşleşir (1/1000).

## 12. Şablon, standart, özelleştirme, veri güvenliği, performans

Bir proje şablonu tüm standartları tek pakette taşır; kullanıcının emeği hiçbir koşulda kaybolmaz.

### Şablon ve standart

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Proje şablonu | A DWT, M seed file | Birim, açı birimi, koordinat sistemi, katmanlar, yazı/ölçü/etiket stilleri, semboller, pafta ve antet, en kesit şablonları, kayıtlı sorgular. |
| Standart paketi | Y | Şablonun paylaşılabilir hali: KGM, TKGM, İller Bankası, firma, müşteri. Paket sürümü projeye yazılır; güncelleme projeye sorularak uygulanır. |
| Birimler | A UNITS | Uzunluk, alan, hacim, açı birimi ve basamak sayısı; gösterim ayarıdır, iç hassasiyeti etkilemez (double). |
| Başlangıç ekranı | A New Tab | Son projeler, şablondan yeni, dosya aç, örnek projeler. |

### Özelleştirme

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Arayüz düzenleyici | A CUI | Şerit sekmeleri, paneller, hızlı erişim çubuğu, sağ tık menüleri, çift tık eylemleri, kısayollar düzenlenir. |
| Ayar eşitleme | A | Ayarlar ve profiller dosyaya aktarılır; başka bilgisayara alınır. |
| Eklenti arayüzü | A API, M MDL | Komut ekleme, nesne türü ekleme, panel ekleme. Betik dili ileride karar verilecek (açık konu). |
| Sistem değişkeni izleyici | A SYSVARMONITOR | Kritik ayarlar değişince bildirim ve tek tıkla geri döndürme. |

### Veri güvenliği

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Geri al ve yinele | A, M | Sınırsız; geçmiş listesinden herhangi bir adıma dönüş; kaydetmeden sonra da geçmiş korunur. |
| Otomatik kayıt | A | Varsayılan 5 dakikada bir, arka planda, çalışmayı durdurmadan. |
| Çökme sonrası kurtarma | A | Açılışta kurtarılan dosya önerilir; son işlem günlüğünden en fazla birkaç saniyelik kayıp. |
| Dosya denetimi | A AUDIT, RECOVER | Bozuk DWG/NCZ’de okunabilen her şey kurtarılır; rapor verilir. |
| İşlem günlüğü | Y | Kim, ne zaman, ne yaptı; proje içinde saklanır. |
| Revizyon karşılaştırma | A DWG Compare, Y | İki sürüm üst üste: eklenen yeşil, silinen kırmızı, değişen sarı; değişiklik listesi ve mühendislik farkları (alan, hacim). |
| Dosya biçimleri |  | Okuma: DWG R13–2018, DXF, NCZ. Yazma: DWG R2000, DXF, NCZ. DGN ileride (yol haritasında). |

### Performans hedefleri

| Ölçü | Hedef |
| --- | --- |
| 100 MB DWG açma | 5 s’den kısa, açılırken ilk görüntü 1 s içinde |
| Ekran yenileme | 1M nesnede 60 kare/s |
| Bellek | 1M nesne için 1 GB’tan az |
| Kaydetme | 1M nesne 3 s’den kısa, arayüz kilitlenmeden |
| Geri alma | Her adım 100 ms’den kısa |

- **Açık konu:** test donanımı (işlemci, bellek, ekran kartı) belirlenecek; hedefler o makinede ölçülür.

### Kabul testleri

- Çökme simülasyonu (süreç öldürme) sonrasında kayıp en fazla son 5 saniyenin işlemleridir.
- Revizyon karşılaştırma bilinen değişiklik listesiyle hazırlanmış test çiftinde tüm değişiklikleri eksiksiz bulur.
- Performans tablosundaki her hedef CI’da ölçülür; geçmiş değerlerden %10 kötüleşme testi kırar.

## 13. Nokta ve veri alışverişi

Saha verisi tek sihirbazla, kontrol edilerek içeri alınır; hatalı veri sessizce çizime girmez. Tasarım: 2-Import.png.

### İçe aktarma sihirbazı

1. **Dosya:** sürükle-bırak veya seç. Biçim, ayraç (virgül, noktalı virgül, sekme, boşluk), ondalık işareti ve karakter kodlaması (UTF-8, Windows-1254) otomatik tahmin edilir, değiştirilebilir.
2. **Sütunlar:** ilk 50 satır önizlenir; her sütun bir alana eşlenir (No, Y/Doğu, X/Kuzey, Z, Enlem, Boylam, Elipsoit yüksekliği, Kod, Açıklama, Yok say). Y–X sırası değerlerin büyüklüğünden tahmin edilir ve uyarılır. Eşleme adla kaydedilir.
3. **Koordinat sistemi:** kaynak ve hedef EPSG. Geoit seçilmezse elipsoit yüksekliğinin ortometrik kot olmadığı uyarılır.
4. **Kontrol:** yinelenen numara (arasındaki mesafeyle), komşularına göre kot sapması, proje alanı dışı nokta, boş veya sayı olmayan hücre. Her uyarı için seçenek: ortalamasını al, ikisini de tut, haritada göster, dışarıda bırak.
5. **İçe aktar:** hedef nokta grubu ve katman; yeni numara çakışmasında kural (atla, üzerine yaz, yeniden numarala). İşlem tek geri alma adımıdır.

### Biçimler

| Biçim | Okuma | Yazma | Not |
| --- | --- | --- | --- |
| CSV, TXT, XLSX koordinat listesi | Evet | Evet | Sihirbazla |
| Netcad nokta ve çizim (NCZ) | Evet | Evet | Mevcut Kotlin motoru |
| DXF, DWG | Evet | DXF, DWG R2000 | Mevcut Kotlin motoru |
| LandXML (nokta, yüzey, eksen) | Evet | Evet | Kotlin motorunda yüzey okuma ve yazma var; nokta ve eksen eklenecek |
| KML, KMZ | Evet | Evet | Kotlin motorunda okuma ve dışa aktarma var; WGS84 dönüşümlü |
| NMEA (GNSS kayıt) | Evet | Hayır | Mevcut Kotlin motoru |
| GeoJSON, Shapefile | Evet | Evet | Sonra |
| Total station ham verisi (GSI, SDR vb.) | Sonra | Hayır | Üretici biçimleri tek tek eklenecek |

### Dışa aktarma

- Seçili nesneler, nokta grubu veya çit içi (Kırp modu dahil).
- Sütun sırası, ayraç, basamak sayısı ve hedef koordinat sistemi seçilir; ayar adla kaydedilir.
- Aplikasyon listesi: seçili noktaların koordinat, semt ve mesafe tablosu (PDF ve XLSX).

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T13.01 | Biçim tahmini | 12 farklı ayraç, ondalık, kodlama örneği | Hepsinde doğru tahmin |
| T13.02 | Y–X takas uyarısı | Sütunları ters dosya | Uyarı çıkar |
| T13.03 | Kontrol | Yinelenen, sapmalı, alan dışı nokta içeren dosya | Hepsi bulunur, yanlış alarm yok |
| T13.04 | Dönüşüm | WGS84 → TUREF TM30 | pyproj ile 1 mm içinde |
| T13.05 | Gidiş-dönüş | Her biçimde yaz, oku | Veri kayıpsız (diferansiyel test) |
| T13.06 | Hız | 1M satırlı CSV | 3 s içinde, arayüz kilitlenmeden |
| T13.07 | Türkçe karakter | Windows-1254 açıklamalar | Bozulmadan okunur |

## 14. Ölçme ve sorgu komutları

Ölçme komutları sonucu ekranda ve komut satırında gösterir, istenirse çizime etiket olarak yazar; tüm değerler düzlem ve arazi olarak ayrı verilebilir.

| Komut | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Mesafe | A DI, M | İki nokta: yatay mesafe, eğik mesafe, ΔE, ΔN, ΔZ, semt (grad ve derece), eğim %. Çok noktalı modda toplam. |
| Alan | A AA | Nokta nokta, nesneden, ekle ve çıkar modları (deliklerle). Alan ve çevre; düzlem ve elipsoit alanı. |
| Liste | A LI | Seçili nesnelerin tüm verisi metin olarak; panoya kopyala. |
| Nokta bilgisi | A ID | Koordinat, yüzey kotu (varsa), en yakın nokta numarası. |
| Açı | Y | Üç nokta ya da iki doğru arasındaki açı; grad ve derece. |
| Hızlı ölç | A MEASUREGEOM Quick | İmleç gezerken çevredeki nesnelere uzaklıklar canlı gösterilir. |
| Semt-mesafe ters hesabı | N, Y | İki nokta numarası yazılır (`P12 P47`), semt ve mesafe verilir. |
| Hesap makinesi | A QuickCalc | Panel; birim dönüşümü (grad, derece, rad), koordinattan değer alma, sonucu komuta aktarma. |
| Etiketle | Y | Her ölçme sonucunun yanında “Çizime yaz” düğmesi: bağlı etiket olarak yerleşir (Bölüm 10). |

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T14.01 | Mesafe | Bilinen iki nokta | Tüm değerler bağımsız hesapla 1e-9 içinde |
| T14.02 | Alan | Delikli poligon, ekle ve çıkar | Shoelace referansıyla 1e-6 m² içinde |
| T14.03 | Elipsoit alanı | 1 km² parsel | Bağımsız jeodezik hesapla 1e-3 m² içinde |
| T14.04 | Semt | Dört bölgede birer doğrultu | Grad ve derece doğru, bölge hatası yok |
| T14.05 | Ters hesap | `P12 P47` | Doğru semt ve mesafe |
| T14.06 | Etiketle | Ölç, çizime yaz, noktayı taşı | Etiket güncellenir |

## 15. Koordinat sistemi ve dönüşüm araçları

Her proje tek bir koordinat sistemiyle çalışır; farklı sistemlerdeki veri içeri alınırken ve referans olarak eklenirken dönüştürülür ve dönüşümün doğruluğu her zaman gösterilir. Çekirdek: Kotlin’deki CrsLib, crslib.bin, TG-20 ve EGM2008 geoitleri (Rust’a taşınacak).

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| Proje koordinat sistemi | A Geolocation, N | EPSG koduyla ya da listeden (ülke, datum, projeksiyon, dilim). Durum çubuğunda görünür. |
| Datum dönüşümleri | N | ED50 ↔ ITRF/TUREF, WGS84 ↔ yerel; parametre setleri (3 ve 7 parametreli) seçilir, beklenen doğruluk yazılır. |
| Geoit | N | Elipsoit yüksekliğinden ortometrik kota: TG-20 (Türkiye), EGM2008 (dünya). Geoit kullanılmadan içeri alınan kotlar işaretli kalır. |
| Nokta dönüşüm aracı | N | Tek nokta ya da liste: kaynak ve hedef sistem, sonuç tablosu, dışa aktarma. |
| Ortak noktalarla dönüşüm | N, A ALIGN | Benzerlik (Helmert 4 parametre) ve afin (6 parametre). En az kareler; her ortak noktanın artık hatası, ortalama hata, hatalı noktayı dışlama önerisi. |
| Projeksiyon düzeltmeleri | Y | Uzunluk ölçek faktörü ve kot indirgemesi: arazi uzunluğu ↔ projeksiyon uzunluğu, nokta bazlı gösterim. |
| Dilim geçişi | N | TM27, TM30, TM33 arası ve UTM dilimleri arası dönüşüm. |

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T15.01 | Projeksiyon | 1000 rastgele nokta, 10 EPSG | pyproj ile 1 mm içinde |
| T15.02 | Datum | ED50 → TUREF bilinen ortak noktalar | Yayımlanmış değerlerle belirtilen doğruluk içinde |
| T15.03 | Geoit | TG-20 ve EGM2008 ızgara noktaları ve arası | Kotlin motoruyla 1e-9 m içinde (diferansiyel), resmi değerlerle 1 mm içinde |
| T15.04 | Helmert ve afin | Bilinen parametrelerle üretilmiş veri | Parametreler 1e-9 göreli; artık hatalar sıfıra yakın |
| T15.05 | Hatalı nokta | Bir ortak noktaya 0,5 m hata ekle | O nokta dışlama için önerilir |
| T15.06 | Ölçek faktörü | TM30 orta meridyen ve dilim kenarı | Bağımsız formülle 1e-9 içinde |

## 16. 3B görünüm

3B, katı model tasarımı için değil, arazi, yüzey ve tasarımın kontrol edilmesi için vardır; plan çizimiyle aynı veriyi gösterir.

| Özellik | İlham | PegaXCad+ davranışı |
| --- | --- | --- |
| 3B pencere | A 3DORBIT, Civil 3D Object Viewer | Ayrı pencere ya da mevcut pencerede geçiş. Shift+orta tuş döndürür; tekerlek yakınlaştırır. |
| Hazır bakışlar | A ViewCube | Üst, dört yan, dört köşe izometrik; küp üzerinden tıklama. |
| Düşey abartma | Civil 3D | 1×–10×, kaydırıcıyla; abartma oranı ekranda yazılı durur. |
| Yüzey görüntüleme | N, Civil 3D | Üçgen kenarları, kota göre renk, eğime göre renk, kazı-dolgu farkı (iki yüzey), gölgelendirme. Renk ölçeği ve değerleri her zaman görünür. |
| 3B nesneler | A, M | 3B polyline, 3DFACE, nokta bulutu (sonra), yükseltilmiş yapı blokları. |
| Kesit düzlemi | Y | 3B’de taşınabilir dikey düzlem; kesit penceresi bağlıdır (Bölüm 3). |
| Simülasyon görünümü | Y | Arazi düzenleme modülündeki kademeli kazı-dolgu simülasyonu (9-Arazi.png). |

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T16.01 | Hız | 1M üçgenli yüzey | Döndürmede 60 kare/s |
| T16.02 | Kota göre renk | Bilinen kotlu üçgenler | Renk ölçeğiyle birebir |
| T16.03 | Kazı-dolgu farkı | İki bilinen yüzey | Renk eşikleri hesaplanan farkla tutarlı |
| T16.04 | Abartma | 5× | Gösterilen Z = gerçek Z × 5; okunan koordinat gerçek Z |

## 17. Geri alma ve bağımlılık kuralları

Geri alma yalnız kullanıcının yaptığı değişiklikleri kaydeder; hesaplanan sonuçlar (yüzey, hacim, etiket) kaydedilmez, kaynaktan yeniden hesaplanır. Böylece geri alma her zaman tutarlı bir çizim bırakır.

### Kurallar

1. **Kaynak ve türetilmiş:** her nesne ya kaynaktır (kullanıcının çizdiği, içeri aldığı) ya da türetilmiştir (yüzey, eş yükselti eğrisi, etiket, kesit, hacim). Türetilmiş nesne elle düzenlenemez; düzenlenmek istenirse “bağı kopar ve düzenle” seçeneği sunulur.
2. **Geçersiz kılma:** kullanıcının bir türetilmiş nesneye yaptığı izinli ayar (örnek: etiketin yerini elle taşımak) kaynak değişikliği sayılır ve geri alınır; kaynak değişse de korunur.
3. **Döngü yasağı:** bağımlılık grafında döngü kurulamaz. Döngü yaratacak işlem reddedilir ve hangi zincirin döngü yaratacağı gösterilir.
4. **Hesap sırası:** değişiklikten sonra yalnız etkilenen düğümler, bağımlılık sırasıyla (topolojik sıra) hesaplanır. Aynı girdi her zaman aynı sonucu verir (deterministik).
5. **Uzun hesaplar:** 100 ms’den uzun süren hesap arka planda yapılır. Bu sürede sonuç “güncel değil” işaretiyle (soluk ve saat simgesi) görünür; eski değer asla güncel gibi gösterilmez. Yeni değişiklik gelirse eski hesap iptal edilir.
6. **Bağı koparan işlemler:** patlatma, bağı kopar ve dışa aktarma (DXF/DWG’ye bağsız nesne olarak) açıkça uyarır.
7. **Geri alma birimi:** bir komut = bir adım. Makro ve toplu işlem de tek adımdır. Seçim ve görünüm değişiklikleri adım değildir (kendi geçmişleri vardır).
8. **Geçmiş listesi:** her adım komut adı ve kısa özetle listelenir (“Ötele: 3 nesne, 2,50 m”). Listeden bir adıma tıklamak o noktaya döner.

### Kabul testleri

| Test | Özellik | Yöntem | Geçme ölçütü |
| --- | --- | --- | --- |
| T17.01 | Tutarlılık | Rastgele 1000 komut, sonra hepsini geri al ve yinele | Her adımda türetilmiş sonuçlar sıfırdan hesaplananın aynısı |
| T17.02 | Döngü | Döngü yaratacak bağlantı | Reddedilir, zincir gösterilir |
| T17.03 | Artan hesap | Bir noktayı taşı | Yalnız etkilenen üçgenler ve hacimler yeniden hesaplanır (sayacı ölçülür) |
| T17.04 | Güncel değil işareti | Uzun hesap sırasında ekran görüntüsü | Sonuç soluk ve işaretli |
| T17.05 | Deterministik | Aynı projeyi iki kez aç, hesapla | Sonuçlar bit düzeyinde aynı |
| T17.06 | Elle ayar korunur | Etiketi taşı, kaynağı değiştir | Etiket yeni değeri taşır, elle verilen yer korunur |

## 18. Uygulama sırası ve Claude Code’a verme yöntemi

Bölümler aşağıdaki sırayla uygulanır; her adım bir öncekinin üzerine kurulur ve kabul testleri geçmeden sonrakine geçilmez.

1. **Temel ve görünüm** (Bölüm 1 ve 3): tema, panel düzeni, GPU çizimi, yakınlaştırma ve kaydırma, büyük koordinat hassasiyeti. Hedef: tasarim/v2/ana-ekran.png ile birebir.
2. **Komut altyapısı** (Bölüm 2 ve 17): tek komut kaydı, ortak komut akışı, komut satırı, kısayollar, sağ tık menüleri, geri alma ve bağımlılık grafı çatısı.
3. **Seçim ve yakalama** (Bölüm 4 ve 5): mekansal indeks (R-tree) ile birlikte. Diğer her şey bunun üzerine kurulur.
4. **Temel çizim ve değiştirme** (Bölüm 6 temel nesneler ve 7).
5. **Katmanlar ve özellikler** (Bölüm 8).
6. **Yazı, ölçü ve bloklar** (Bölüm 10 ve 9 bloklar).
7. **Harita nesneleri** (Bölüm 6 harita nesneleri, 13, 14, 15): nokta, nokta grubu, parsel topolojisi, bağlı etiketler, içe/dışa aktarma, ölçme komutları, koordinat dönüşümleri. Koordinat sistemi ve geoit çekirdeği bu adımdan önce Rust’a taşınmış olmalı.
8. **Referanslar ve pafta/çıktı** (Bölüm 9 referanslar ve 11).
9. **Şablon, standart, özelleştirme, veri güvenliği** (Bölüm 12).
10. **Modüller:** 3B görünüm (Bölüm 16), sonra Kübaj, kazı planı, yol, altyapı, arazi düzenleme. Her biri kendi ekran tasarımı ve hesap doğrulamalarıyla.

DWG, NCZ ve TIN motorunun Rust’a taşınması (ILK\_TALIMAT\_RUST.md’deki aşamalar) bu sırayla paralel yürür; arayüz adımları onu beklemez, DXF ile test edilir.

### Claude Code’a verme yöntemi

- Bu belge depoya `docs/SARTNAME.md` olarak konur. Belge güncellenince depodaki kopya da güncellenir.
- Her oturumda tek adım verilir. Örnek mesaj:

```markdown
docs/SARTNAME.md Bölüm 4 (Seçim) uygula. Tablodaki her satır bir özellik; Kabul testleri bölümündeki her madde otomatik test olacak. Önce planı ve test listesini yaz, sonra uygula. Bitince: hangi satırlar tamam, hangileri eksik, test sonuçları ve ölçülen süreler tablo halinde.
```

- Claude Code’un raporu Claude sohbetine getirilir; eksikler ve sapmalar birlikte değerlendirilir, gerekirse şartname güncellenir.

### Açık konular

- Netcad kısayol profilindeki tuş eşlemesi.
- Performans hedeflerinin ölçüleceği test donanımı.
- Eklenti betik dili.
- DGN desteğinin yol haritasındaki yeri (şimdilik sonraya bırakıldı). Bölüm 6–12 henüz komut akışı ve satır bazlı test tablosu düzeyinde değil; uygulama sırası gelmeden Bölüm 1–5 derinliğine getirilecek.
