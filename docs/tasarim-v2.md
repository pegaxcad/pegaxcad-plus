# Görünüm yenilemesi (sürüm 0.2.0)

Kaynak: `tasarim/v2`. Yalnız görünüm değişti: komutların kimlikleri, hesaplar ve dosya biçimleri aynıdır; `crates/` içinde sürüm numarasından başka değişiklik yoktur.

- Komutların ve düğmelerin yeni yerleri: [tasarim-v2-komutlar.md](tasarim-v2-komutlar.md)
- Tasarımla yan yana: `tasarim-v2/yan-yana.png` (solda `ana-ekran.png`, sağda program, 1920 × 1080)
- Sonradan çizilen, 26.12.2026'da onaylanan simgeler: `tasarim-v2/yeni-simgeler.png`

## Komutların denetimi
| Denetim | Sonuç |
|---|---|
| 0.1'in 408 komutu kayıtta, adları aynı (`npm run test:gorunum`) | geçti |
| Menüde duran 236 komutun şeritte, menüde, başlıkta ya da durum çubuğunda yeri var | geçti |
| 408 komutun her biri eski ve yeni sürümde aynı çizimde, aynı durumda çalıştırıldı; belge, seçim, araç, panel, pencere ve ileti karşılaştırıldı | 406'sı aynı, 2'si yalnız yazılışta farklı |

Farklı görünen iki komut: `new` (tuval başka boyda olduğundan başlangıç ölçeği 6,8 yerine 6,5) ve `search` (başlık artık büyük harf değil). Yeni sürümde 226 komut şeritteki ya da menüdeki düğmesinden, 155'i komut satırından çalıştırıldı. 27'si o durumda basılamazdı (örneğin geri alınacak adım yokken Geri al); bunlar eski sürümde de aynı durumda etkisizdir ve kendi testlerinde ayrıca çalışırlar. Karşılaştırma komutu başlatmayı denetler; araçların bütün akışı arayüz testlerindedir.

## Testler
Hepsi son derlemede koşuldu. Eski sürümde geçen hiçbir ölçüt kalmadı.

| Denetim | Sonuç |
|---|---|
| Arayüz: eski sürümün 22 paketi ve yeni `test:gorunum` | 23/23 geçti |
| `cargo test --workspace --exclude pegaxcad` | 582 test geçti |
| `cargo fmt --check`, `cargo clippy -D warnings` (Rust 1.101.0) | temiz |
| `./diff-test.sh` | hakemle fark yok |
| `./basarim.sh` | bütün hedefler ve sayaç geçti, en büyük fark %0,8 |

Üç ölçüt eski sürümde de sağlanmıyordu, durumları aynı: T1.07 (1:1'de 0,1 mm aralıklı ikiz çizgi, 0,38 piksel), T4.26 (büyük pencere ve sorgu süresi), T3.02 (bir milyon nesnede tümünü göster; ortanca 283 → 290 ms, ekran kartsız makinede).

Görünüme bağlı testler yeni yerlere göre güncellendi: menülerin yeri, zemin rengi, simge renkleri, tuval boyu. Ölçütler gevşetilmedi. T12.04 bir zamanlama yarışından düşüyordu, açılış iletisi yerine açılmış dosyanın adını bekler oldu. Kurulum paketi (.msi) yalnız CI'da üretilir.

Bu sırada 0.1'den kalma bir hata düzeltildi: hacim ekranlarının kot kutusuna girildiği anda hesap biterse seçim kalkıyor, yazılan sayı eskisinin sonuna eklenip reddediliyordu (zorlanmış denemede eski sürümde 86'da 4; düzeltmeden sonra 164'te 0). `test:saha` ve `test:adim10` açılışı yavaş koşucuda daha uzun bekler, 16.8 yeni kareyi yoklar; ölçütleri aynıdır.

## Kalan farklar
| Tasarımda | Programda | Neden |
|---|---|---|
| İstinat duvarı, temel, menfez, poz, hakediş | Düğmesi var, basılamaz, “Hazırlanıyor” yazar | hesabı henüz yok (README kural 7) |
| Yapılar dalında istinat ve menfezler | dal boş durumuyla durur | motorda karşılığı yok (kural 6) |
| “İstinat duvarı” bağlam sekmesi | seçime göre “Parsel” bağlam sekmesi | duvar nesnesi yok |
| Metraj tablosu: önceki, yeni, fark | hesabın verdiği miktarlar | eski–yeni karşılaştırması motorda yok, örnek sayı yazılmadı |
| Plan üstünde platform kotu kartı | kart Arazi düzenleme ekranında | modül ekranlarının yerleşimine dokunulmadı |
| Pencere başlığında raptiye | yok | bölmeler zaten sabittir, komutu yoktur |
| Kesit bölmesinde tek kesit | boy ve en kesit birlikte | var olan bilgi korundu |
| Durum çubuğu | yakalama türleri, çit kipi, ölçek ve birim seçicileri de durur | var olan düğmeler korundu |
| Görünüm başlığı | Model, pafta ve 3B sekmeleri de burada | çizimin altındaki sekmeler buraya taşındı |
| Katmanlar bölmesinin düğmeleri | tümünü aç, tümünü kapat ve yönet de var | var olan düğmeler korundu |
| Kesit ve metraj bölmeleri hep açık | pencere 1000 pikselden yüksek ve zemin varken | alçak ekranda çizime yer kalsın diye |
| Kesitin altında mesafe–zemin–proje–fark tablosu | grafik ve imleçteki değerler | tablo pafta çıktısındadır, bölmeye eklenmedi |
| Koordinatlar planın alt kenarında cetvel | kare işaretlerinin yanında | 0.1'deki koordinat kareleri korundu |
| Çizim, sayılar, adlar | sentetik örnek çizim, motorun hesapladığı değerler | tasarımdaki sayılar örnektir |

Açık temada paneller açık, çizim alanı koyudur (0.1'deki gibi).

## Simgesi olmayan komutlar
Tasarımın simgeleriyle karşılanmayan komutlar için 16 pikselde 123, bunların şeritte büyük duranları için 32 pikselde 15 simge çizildi (`app/src/simgeler`). Kural README'dekidir: beyaz var olan, camgöbeği sonuç, turuncu zemin ve hacim, kırmızı silinen, gri yardımcı. 26.12.2026'da onaylandı.

| Simge | Boy | Komutlar |
|---|---|---|
| `aci` | 16 | Açı ölç |
| `adlandir` | 16 | Paftayı yeniden adlandır…, Katmanı yeniden adlandır… |
| `akilli-olcu` | 16 | Akıllı ölçü |
| `alan` | 16 | Alan |
| `altlik-sokak` | 16 | Sokak haritası |
| `altlik-uydu` | 16 | Uydu görüntüsü |
| `altlik-yok` | 16 | Harita kapalı |
| `altyapi` | 32 | Altyapı ekranı |
| `aplikasyon` | 16 | Aplikasyon listesi, Aplikasyon |
| `arazi` | 32 | Arazi |
| `arkaya-gonder` | 16 | Arkaya gönder |
| `ayarlar` | 16 | Ayarlar… |
| `bagla` | 16 | Yeniden bağla, Nesneye bağla |
| `bakis` | 16 | Üstten bak, Kuzeyden bak, Doğudan bak, Güneyden bak, Batıdan bak, Kuzeydoğudan izometrik … |
| `baslat` | 16 | komut değil: panel, ağaç ya da menü düğmesi |
| `birlestir` | 16 | Birleştir, Katmanı birleştir… |
| `blok-ekle` | 16 | Blok ekle |
| `bol` | 16 | Böl, Parseli böl |
| `boru-hesabi` | 16 | Altyapı |
| `bul` | 16 | Bul ve değiştir… |
| `bulut` | 16 | Revizyon bulutu |
| `calisma-alani` | 16 | Harita düzeni, Kübaj düzeni, Yol düzeni, Altyapı düzeni |
| `cevir` | 16 | komut değil: panel, ağaç ya da menü düğmesi |
| `cizgi` | 16 | Çizgi çit, Çizgi, Düz çizgiye çevir |
| `cokgen` | 16 | Çokgen çit, Düzgün çokgen |
| `coklu-duzenle` | 16 | Çoklu çizgi düzenle |
| `disa-aktar` | 16, 32 | Çizimi farklı kaydet…, Çitin aldıklarını dışa aktar…, Ayarları dosyaya kaydet…, Dışa aktar |
| `dizi-coz` | 16 | Grubu çöz, Diziyi çöz |
| `dolgular` | 16 | Dolgular |
| `donusum` | 16 | Dönüştür |
| `durdur` | 16 | Toplu çıktıyı durdur |
| `durum-grup` | 16 | Grup seçimi |
| `durum-izleme` | 16 | İzleme |
| `eklentiler` | 16 | Eklentiler… |
| `eksen-hizala` | 16 | Ekseni kenara hizala |
| `eksen-sifirla` | 16 | Ekseni kaldır |
| `eksen-tasi` | 16 | Ekseni imlece taşı |
| `elips` | 16 | Elips |
| `gecmis` | 16 | Yedekler…, İşlem geçmişi…, Komut geçmişi |
| `gorunum-kaydet` | 16 | Görünümü kaydet… |
| `gorunumler` | 16 | Görünümleri düzenle… |
| `grupla` | 16 | Grupla… |
| `gunluk` | 16 | İşlem günlüğü… |
| `hesap-makinesi` | 16 | Hesap makinesi |
| `hizala` | 16 | Hizala |
| `hizli-olc` | 16 | Hızlı ölç |
| `ice-aktar` | 16, 32 | Ayarları dosyadan al…, Nokta / GNSS içe aktar |
| `icindekiler` | 16 | İçindekiler |
| `isaret` | 16 | İşaret çizgisi |
| `isin` | 16 | Işın |
| `kadastro` | 16, 32 | Kadastro |
| `kaldir-bag` | 16 | Bağı kopanları seç, Bağını çöz |
| `kalinliklar` | 16 | komut değil: panel, ağaç ya da menü düğmesi |
| `kapat` | 16 | Sekmeyi kapat, Çiti kaldır, Blok değişikliğinden vazgeç |
| `karsilastir` | 16 | Revizyon karşılaştırma |
| `katmanlar` | 16 | Katmanlar, Katman durumunu kaydet… |
| `kavsak` | 16, 32 | Kavşak |
| `kaydir` | 16 | Kaydır |
| `kenar-olculeri` | 16 | Bütün kenarları ölç, Kenar uzunlukları |
| `kes` | 16 | Kes |
| `kesit-sablonu` | 16 | Kesit şablonu |
| `kilit-ac` | 16 | Kilidi aç |
| `kilitle` | 16 | Kilitle |
| `kir` | 16 | Kır |
| `kol-ekle` | 16 | Kol ekle |
| `koordinat` | 16 | Koordinat dönüşümü |
| `koordinat-oku` | 16 | Koordinat oku |
| `kose` | 16 | Köşede birleştir |
| `kose-ekle` | 16 | Köşe ekle, Bu kenara köşe ekle |
| `kubaj` | 16, 32 | Kübaj hesapla |
| `kuzey` | 16 | Kuzey yukarı |
| `listele` | 16 | Listele, Kısayollar… |
| `makro` | 16 | Makro kaydet |
| `nesne-ustune` | 16 | Nesnenin üstüne |
| `nokta-adi` | 16 | Nokta numaraları |
| `nokta-grubu` | 16 | Nokta grubu |
| `nokta-kotu` | 16 | Kot etiketleri, Tüm noktalara kot yaz |
| `olcek-yaz` | 16 | Kâğıt boylu yap…, Kâğıt boyunu kaldır |
| `olcekle` | 16 | Ölçeğe göre yakınlaştır, Çizimin ölçeği…, Ölçekle |
| `olcme` | 16, 32 | Ölçü |
| `onceki` | 16 | Önceki sekme, Önceki seçim, Önceki görünüm |
| `one-getir` | 16 | Öne getir |
| `ozellestir` | 16 | Arayüzü düzenle… |
| `pafta-ekle` | 16, 32 | Pafta ekle |
| `pafta-kopyala` | 16 | Paftayı kopyala |
| `pafta-saga` | 16 | Paftayı sağa al |
| `pafta-sil` | 16 | Paftayı sil… |
| `pafta-sola` | 16 | Paftayı sola al |
| `pah` | 16 | Pah |
| `paneller` | 16 | Panel: Proje gezgini, Panel: Özellikler, Panel: Komut satırı, Proje gezgini: ayrı pencere, Arazi: ayrı pencere, Modül: ayrı pencere … |
| `paragraf` | 16 | Çok satırlı yazı |
| `paralel` | 16 | Paralel taşı |
| `parsel-alani` | 16 | Tüm alanlara alan yaz, Parsel alanı hesapla, Alan yaz |
| `patlat` | 16 | Patlat |
| `pencere-1` | 16 | Tek pencere |
| `pencere-2` | 16 | İki pencere |
| `pencere-3` | 16 | Üç pencere |
| `pencere-4` | 16 | Dört pencere |
| `pencere-yakinlas` | 16 | Pencereyle yakınlaştır |
| `plan-ciktisi` | 16 | Pafta |
| `poligon` | 16 | Poligon |
| `polyline` | 16 | Polyline |
| `referans` | 16, 32 | Referanslar |
| `referans-ekle` | 16 | Referans ekle… |
| `referans-yenile` | 16 | Referansları yeniden yükle |
| `saat` | 16 | komut değil: panel, ağaç ya da menü düğmesi |
| `sayfalara-bol` | 16 | Bölümleme paftaları… |
| `sec` | 16 | Seç, Çitin aldıklarını seç, Standarda uymayan nesneleri seç |
| `secileni-goster` | 16 | Seçilene yakınlaştır |
| `semt` | 16 | Semt |
| `sil` | 16 | Çitin aldıklarını sil, Sil, Köşeyi sil |
| `sonraki` | 16 | Sonraki sekme, Sonraki görünüm |
| `spline` | 16 | Eğri (spline) |
| `stiller` | 16 | Yazı, ölçü ve etiket stilleri… |
| `tarama-arkaya` | 16 | Taramaları arkaya |
| `tasi` | 16 | Çitin aldıklarını taşı, Taşı, Köşeyi taşı |
| `temizle` | 16 | Dosyayı denetle…, Çizim temizliği… |
| `toplu-yazdir` | 16 | Toplu çıktı… |
| `tumu` | 16, 32 | Tümünü seç, Tümünü göster |
| `uc-boyut` | 16, 32 | 3B görünüm |
| `yapistir` | 16 | Panodan yapıştır |
| `yardimci-dogru` | 16 | Yardımcı doğru |
| `yazdir` | 32 | Yazdır… |
| `yazi` | 32 | Yazılar, Yazı |
| `yazi-one` | 16 | Yazıları öne |
| `yazim` | 16 | Standarda uymayan katmanları göster, Yazım denetimi… |
| `yol` | 32 | Yol |
| `yol-boyunca` | 16 | Yol boyunca paftalar… |
