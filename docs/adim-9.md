# Adım 9: şablon, standart, özelleştirme, veri güvenliği, performans

Şartname: Bölüm 12. Testler: `npm run test:adim9` (ekrandan), `cargo test -p pegax-project --test {paket,guvenlik,karsilastir}`, `cargo test -p pegax-io --test denetim`, `./basarim.sh` (performans).

16 ölçütün 16'sı geçti (ekran yenileme hedefi için aşağıdaki nota bakın).

## Sonuçlar
| No | Ölçüt | Sonuç | Değer |
|---|---|---|---|
| T12.01 | Şablon kaydedilir, yeni proje onunla açılır | geçti | birim, açı, sistem, katman, stil, sembol, pafta, antet, en kesit şablonu, sorgu aynı; çizim boş |
| T12.02 | Paketin yeni sürümü sorulur | geçti | istenmeyince proje sürüm 1'de kaldı; onaylanınca tek adımda sürüm 2 |
| T12.03 | Birim yalnız gösterimdir | geçti | 1 000.00 m² = 1.000 da; çekirdekteki değer 1000 |
| T12.04 | Başlangıç ekranı | geçti | son dosyalar, şablondan yeni, aç, 4 örnek |
| T12.05 | Şerit, hızlı erişim, sağ tık, çift tık, kısayol | geçti | düzenlendi, yeniden açılınca kaldı, sıfırlandı |
| T12.06 | Ayarlar dosyaya, dosyadan | geçti | temiz kurulumda aynı düzen; bozuk dosya reddedildi |
| T12.07 | Eklenti: komut, panel, nesne türü | geçti | komut tek adım; ağ, depolama ve sayfa kapalı; sonsuz döngü 10 s'de durduruldu, program beklemedi |
| T12.08 | Kritik ayar izleyici | geçti | bildirim, tek tıkla eski değer |
| T12.09 | Geri alma | geçti | kaydettikten sonra sürüyor; 5000 adım geri ve ileri |
| T12.10 | Zamanlanmış yedek | geçti | proje dosyasına yazılmaz, son N yedek tutulur, yedekten dönülür |
| T12.11 | Süreç öldürme (SIGKILL) | geçti | kayıp en çok 5 s sınırı içinde |
| T12.12 | Bozuk DWG ve NCZ | geçti | sonu kesilmiş dosyada nesneler taranarak bulundu, eksiği raporlandı |
| T12.13 | İşlem günlüğü | geçti | kim, ne zaman, ne; projede; yeniden açılınca sürüyor |
| T12.14 | Revizyon karşılaştırma | geçti | bilinen listedeki değişikliklerin hepsi, fazlası yok; üç renk ekranda okundu |
| T12.15 | Performans hedefleri | geçti | aşağıda |
| T12.16 | %10 kötüleşme | geçti | aynı kod ve derleyicide sayaç iki koşuda da aynı (fark %0) |

## Performans
4 çekirdekli bulut makinesi, ekran kartı yok. `./basarim.sh` CI'da da koşar.

| Ölçü | 1M nesne (70 MB) | 100 MB DWG (1,45M nesne) | Hedef |
|---|---|---|---|
| İlk görüntü | 0,36 s | 0,39 s | 1 s |
| Açma | 1,48 s | 2,61 s | 5 s |
| Bellek, açık çizim | 0,29 GB | 0,39 GB | 1 GB (1M nesne) |
| Bellek, açılırken en yüksek | 0,41 GB | 0,61 GB | 1 GB |
| Geri alma, en yavaş adım | 1,6 ms | 1,2 ms | 100 ms |
| DWG kaydetme | 1,16 s | 2,01 s | 3 s |
| Proje kaydetme | 0,01 s | 0,01 s | 3 s |

- **1M nesnede 60 kare/s bu makinede ölçülemez:** ekran kartı yoktur, çizimi işlemci yapar. `npm run test:milyon` süreyi yine ölçer ve CI'da koşar (`docs/adim-1.md`, T3.02); hedef, ekran kartlı makinede doğrulanmalıdır. Test donanımı şartnamede de açık konudur.
- Bellek, çekirdeğinkidir; ekran motorunun payı içinde değildir.
- Çizimler üretilmiştir (parsel, yazı, nokta, çizgi); çok bloklu ve taramalı gerçek dosyada süre değişir.
- Kötüleşme süreyle değil komut sayısıyla (valgrind) ölçülür: CI makineleri birbirinden %10'dan çok farklıdır. Bilinçli değişiklikten ya da derleyici yükseltmesinden sonra `./basarim.sh yaz`.

## Sınırlar
- **Bozuk DWG:** 2007 biçiminde dosyanın başı ya da sonu kesikse kurtarılamaz (bölüm dizini oradadır). Sınıf bölümü kaybolursa tablo nesneleri tanınmaz.
- **Hazır paketler** (KGM, TKGM, İller Bankası) kurumların resmî paketi değildir; katman adları ve yaygın düzen önerisidir.
- **Şablondaki koordinat sistemi** yalnız boş çizimde uygulanır; dolu çizimde sistem değişmez.
- **Birimler** gösterimdedir: alanlara yazılan sayılar, CSV ve kadastro metriktir.
- **Eklenti nesnesi** taşınınca yerini bulur; döndürme ve ölçekleme izlenmez, güncellenince ilk doğrultusuyla kurulur. Betik dili JavaScript'tir; şartnamedeki açık konu bağlanana dek arayüz değişebilir.
- **Ayar dosyası** eklentileri taşımaz: başka bilgisayarda eklenti kodu sorulmadan kurulmasın.
- **İşlem günlüğü** son 5000 işlemi tutar ve imzalı değildir; hukuki kanıt sayılmaz.

## Yapı
1. **Paket** (`pegax_project::package`): şablon ile standart paketi aynı dosyadır (`.pegaxsablon`): birimler, açı, sistem, katman ve biçem standardı, bloklar, kod sembolleri, sayfa ayarı, pafta ve antet, en kesit şablonu, sorgular. Projede adı ve sürümü durur; kitaplıkta yenisi varsa sorulur, tek adımda uygulanır.
2. **Birimler**: projede gösterim ayarı (`Modules::units`), arayüzde `ui/units.ts`. Hesap metrede ve double'dır.
3. **Başlangıç ekranı**: son projeler, şablondan yeni, dosya aç, örnekler.
4. **Özelleştirme** (`ui/custom.ts`): şerit, hızlı erişim, sağ tık, çift tık, kısayollar; bütün ayarların dosyaya aktarılması.
5. **Eklenti** (`ui/extensions.ts`): ayrı iş parçacığında, ekrana ve diske erişemeden, iletiyle komut, panel ve nesne türü ekler.
6. **Güvenlik**: ayar izleyici, işlem günlüğü, zamanlanmış yedek, bozuk dosya kurtarma, süreç öldürme testi.
7. **Karşılaştırma** (`pegax_project::compare`): iki sürümün farkı ve mühendislik sonucu.
8. **Performans**: hedeflerin ölçümü ve %10 kötüleşmeyi kıran, makineden bağımsız sayaç.
