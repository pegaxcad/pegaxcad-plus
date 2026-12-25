# Adım 6 sonuçları: yazı, ölçü ve bloklar (Bölüm 10; Bölüm 9'un bloklar tablosu)

Donanım [README](../README.md)'dedir (ekran kartsız). Testler: `npm run test:adim6` (ekrandan; bölümleri `blok`, `dinamik`, `yazi`, `etiket`, `olcu`, `buyuk`), `cargo test -p pegax-edit --test not`, `cargo test -p pegax-project --test not`, `cargo test -p pegax-dwg --test blok`, `cargo test -p pegax-crs --test proj`.

32 ölçütün 32'si geçti. Ekrandan sınanmayıp yalnız çekirdekte sınanan kısımlar “Rust” diye yazılıdır. Referans dosyalar (Bölüm 9'un ikinci tablosu) Adım 8'dedir.

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T9.01 | Blok tanımla: ad, taban noktası, nesneler; kaynak nesneler bloka çevrilir ya da kalır | geçti | kaynak bloğa çevrildi ya da kaldı; tek adım |
| T9.02 | Blok ekle: önizleme; ölçek, dönüş ve aynalama ekleme sırasında | geçti | ölçek 2, dönüş yazılarak ve ekranda gösterilerek, aynalı |
| T9.03 | Blok kütüphanesi: klasördeki dosyalar, arama, önizleme, sürükleyip bırakma, başka çizimde kullanma | geçti | klasördeki dosyanın blokları önizlemeli; arama; sürüklenen blok bırakıldığı yere kondu. Başka çizimde kullanma Rust: `pegax-project/tests/not.rs` |
| T9.04 | Öznitelikler: eklerken sorulur, sonradan düzenlenir; tabloya ve CSV'ye aktarılır | geçti | eklerken soruldu, tabloda düzenlendi; CSV ve çizim tablosu aynı değeri yazdı |
| T9.05 | Blok düzenleyici: yerinde düzenleme bütün kopyalara yansır, tek adımda geri alınır | geçti | 3 kopya birlikte değişti |
| T9.06 | Dinamik blok okunur, görünümü korunur; DWG kaydından önce uyarı | geçti | görünümü okundu; kayıttan önce soruldu, vazgeçince yazılmadı |
| T9.07 | Göreceli katman: içerik geçerli katmana göre kendi katmanlarına gider | geçti | `HAT` içeriği `PARSEL-HAT` katmanına gitti |
| T9.08 | Akıllı semboller: noktadan ve yüzeyden kot, iki noktadan eğim, nirengi; kaynak değişince aynı adımda yenilenir | geçti | kot 101.25 → 104.50, eğim %10; nokta değişince aynı adımda. Yüzeyden kot Rust: `not.rs` |
| T9.09 | Bağlantı: nesneye bağlı sembol nesneyle taşınır | geçti | parsel 5,5 m taşındı, bağlı sembol de |
| T9.10 | Harita sembol seti; nokta koduna göre kendiliğinden yerleşim | geçti | 6 sembol grubu; koduna göre ağaç kondu, eşleşmeyen kod söylendi |
| T9.11 | DWG'den okunan her blok tanımı ve öznitelik, DWG'ye yazılıp okununca aynıdır (bütün örnek dosyalar) | geçti | Rust: `pegax-dwg/tests/blok.rs`. 24 dosya, 655 blok, 138 239 nesne, 105 öznitelik tanımı, 4504 öznitelik: kayıp yok |
| T10.01 | Tek satırlı yazı: yer, yükseklik, açı, hizalama | geçti | 2 m, orta hizalı; yeri tıklanan nokta |
| T10.02 | Çok satırlı yazı düzenleyicisi: kalın, italik, altı çizili, renk, sekme, girinti, numaralı liste, sütun, özel karakter; çift tıkla düzenleme | geçti | kalın, italik, özel karakter, sekme, numaralı liste, girinti, iki sütun; çift tıkla düzenlendi |
| T10.03 | Yazı stili: yazı tipi, yükseklik, genişlik oranı, eğim; değişince yazılar yenilenir; standart paketle gelir | geçti | stil 3 → 4 m; onu kullanan yazı aynı adımda. Standart paketle gelmesi Rust: `not.rs` |
| T10.04 | Alanlar: `{ALAN}`, `{KOT}`, `{TARIH}`, `{PROJE_ADI}` canlıdır | geçti | alan 200.00 m², tarih, proje adı |
| T10.05 | Bul ve değiştir: yazı, öznitelik, tablo, ölçü; seçim içinde; tek adım | geçti | 2 yer, tek adımda; öznitelik ve tablo Rust: `pegax-edit/tests/not.rs` |
| T10.06 | Yazım denetimi: Türkçe ve İngilizce, öneri ve düzeltme | geçti | “Elektirik” → “Elektrik” önerildi ve düzeltildi |
| T10.07 | Tablo: hücre düzenleme, formül, Excel'den yapıştırma | geçti | 4 satır yapıştı, formül saklandı; sonucu Rust: `not.rs` |
| T10.08 | Nesneye bağlı tablo: koordinat özeti ve kübaj tablosu kaynakla yenilenir | geçti | koordinat özeti 101.25 → 99.75, aynı adımda; kübaj tablosu Rust: `not.rs` |
| T10.09 | İşaret çizgisi: birden çok kol, ok tipi, yazı ya da blok; tutamaçtan kol ekle ve sil | geçti | 1 → 2 → 1 kol |
| T10.10 | Bağlı etiket: parsel (ad, alan), nokta (ad, kot), kenar (uzunluk, semt), boru (çap, eğim) | geçti | alan 200 ve 100 m², kot 101.25 ve 103.25, semt ve kenar 100.0000 / 30.00; boru Rust: `not.rs` |
| T10.11 | Parsel köşesi taşınınca etiket aynı karede doğru değeri gösterir | geçti | 200 → 350 m²; şekil ve etiket ekrana tek güncellemede gitti, tek geri alma adımı |
| T10.12 | Etiket stilleri: özellik, ondalık, birim, konum; projede ve standart pakette | geçti | “128/4 / 200.0 m²” |
| T10.13 | 5000 nokta etiketi 1 s içinde çakışmasız yerleşir; çakışan sayısı raporlanır; elle taşınan yerinde kalır | geçti | 74–88 ms (sayfadan, veri aktarımı dahil), çakışan 0 |
| T10.14 | Toplu etiketleme; yeni nesne kendiliğinden etiketlenir (seçenek) | geçti | çizilen dikdörtgen aynı adımda etiketlendi |
| T10.15 | Akıllı ölçü: çizgide doğrusal, dairede çap ve yarıçap, iki çizgide açı; önizlemeli | geçti | çizgi 20.00, daire, iki çizgi 90° |
| T10.16 | Ölçü türleri: yatay, dikey, hizalı, döndürülmüş, açı, yay uzunluğu, yarıçap, çap, koordinat, taban çizgisinden, zincir | geçti | 10 tür ekrandan; yay uzunluğu Rust: `not.rs` |
| T10.17 | Ölçü stili: ok, yazı, birim, tolerans, ölçek; değişince ölçüler yenilenir | geçti | yazı 5 mm, eğik çizgi, cm; ölçü aynı adımda yenilendi |
| T10.18 | İlişkili ölçü: nesne değişince değer ve yer değişir; bağı kopan işaretlenir | geçti | 20 → 26.00 m; kaynak silinince kopuk işaretlendi, komutla bulundu |
| T10.19 | Harita ölçüleri: toplu kenar ölçüsü, semt–mesafe, eğim yüzdesi, kot farkı | geçti | 4 kenar tek komutta; eğim %50; kot farkı Rust: `not.rs` |
| T10.20 | Düzlem ya da arazi uzunluğu seçilir; düzeltme bağımsız jeodezik hesapla karşılaştırılır | geçti | 36 örnek, elipsoit üzerindeki jeodezik uzunlukla en büyük bağıl fark 1.7e-8: `pegax-crs/tests/proj.rs` |
| T10.21 | Kısayollar I, B, T/MT, DT, DIM, MLD çalışır (T2.10 kapanır) | geçti | I, B, T, DT, MT, DIM, MLD |

## Şartname satırları
**Tamam:** Bölüm 9'un bloklar tablosu (10 satır; dinamik blok aşağıdaki sınırla), Bölüm 10'un yazı (7), etiket (5) ve ölçü (6) tabloları (yazı stili aşağıdaki sınırla); iki bölümün bu adıma düşen kabul ölçütleri.

**Sınırlı ya da ayrı davranan**
- **DWG'de not:** ölçü, işaret çizgisi, tablo ve akıllı sembol DWG'ye blok yerleşimi olarak yazılır; AutoCAD'in kendi ölçü ve tablo nesnesi olmaz. Canlı hali ve bağı proje dosyasındadır. DWG'den okunan ölçüler de görüntüsüyle gelir, nesneye bağlanmaz.
- **Dinamik blok:** görünümü okunur ve yazılır. Parametreleri R2000'e yazılamaz; kayıttan önce sorulur. Programda uzunluk ya da görünüm seçimi değiştirilemez.
- **SHX yazı tipi:** adı saklanır ve DWG'ye yazılır; ekranda ve PDF'te yerine programın yazı tipi kullanılır. TrueType ekranda bilgisayardakiyle çizilir, PDF'e Liberation Sans gömülür.
- **Çok satırlı yazının sütunları** DWG'ye tek sütun olarak gider.
- **Ölçü yazısı** yazı stilinin yazı tipini alır, genişlik oranını ve eğimini almaz.
- **Boru etiketi:** kolla bölünmüş çizgi kenarında tek etiket durur.
- **Arazi uzunluğu:** kot nesneden, yoksa arazi panelinin yüzeyinden okunur; ikisi de yoksa 0 m sayılır (stil penceresinde yazılıdır) ve yalnız ölçek katsayısı düzeltilir. Koordinatı sistemin alanı dışında kalan yerel çizimde düzlem uzunluğu yazılır.
- **Hazır semboller** kurumların resmî sembol seti değil, başlangıçtır; nokta kodu kuralları projede düzenlenir.
- **Yazım denetimi** sözlükleri açık kaynaktır (`third_party/SOZLUK-*`); meslek terimleri “Sözlüğe ekle” ile eklenir.
- **Süre** tarayıcıdaki arayüzde, ekran kartsız makinede ölçüldü; Windows masaüstünde ölçülmedi.

## Yapı
1. **Not nesnesi** (`pegax_model::note`). Ölçü, işaret çizgisi, tablo ve akıllı sembol tek türdür: tanım noktaları, biçem adı ve yazısı saklanır; çizgisi ve yazısı bunlardan üretilip adsız bir bloğa konur. Çizim, seçim, yakalama, pafta, NCZ ve DWG kaydı böylece hazır blok yolundan geçer. DWG'de blok yerleşimi olarak durur; canlı hali proje dosyasındadır.
2. **Bağ** (`pegax_edit::tie`). Notun her tanım noktası bir nesnenin köşesine, ortasına, merkezine ya da çevresine bağlanır. Kaynak değişince not aynı adımda yeniden üretilir. Kaynak silinirse not kalır, bağı kopmuş diye işaretlenir.
3. **Bağlı etiket** (`link`) genişler: nokta ve kenar etiketi, `{ALAN:2}` biçimli alanlar, etiket stili, çakışmasız yerleşim, yeni nesneye kendiliğinden etiket.
4. **Blok** tanımı değişince yerleşimler aynı adımda yeniden yazılır; geri alma tanımı da geri getirir. Öznitelik tanımı (ATTDEF) okunur, saklanır, yazılır. Dinamik blok görüntüsüyle okunur, parametresi yazılamadığı kayıttan önce söylenir.
5. **Arazi uzunluğu** projenin koordinat sisteminden (ölçek katsayısı) ve kottan bulunur; bağımsız denetimi elipsoit üzerindeki jeodezik hesaptır.
