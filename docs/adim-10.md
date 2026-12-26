# Adım 10: 3B görünüm ve modüller

Şartname: Bölüm 16 ve 17, Bölüm 18'in 10. adımı. Testler: `npm run test:adim10` (ekrandan), `cargo test -p pegax-project --test sahne`, `cargo test -p pegax-project --test gerial`.

## Sonuçlar
| No | Ölçüt | Sonuç | Değer |
|---|---|---|---|
| T16.01 | 1M üçgenli yüzeyi döndürme, 60 kare/s | **bu makinede doğrulanamadı** | 1 000 000 üçgen, ekran kartsız: bütün yüzeyle kare 137 ms, dönerken seyreltilmişle 20 ms; durunca bütünü çizilir. Hedef ekran kartlı makinede ölçülmelidir |
| T16.02 | Renk ölçeği birebir | geçti | 25 yerde piksel ile ölçekten hesaplanan renk arasında en büyük kanal farkı 0,5/255 |
| T16.03 | Kazı-dolgu farkının eşikleri | geçti | 41 yerde piksel, hesaplanan farkın sınıfında; yedi sınıfın hepsi görüldü |
| T16.04 | 5× abartma | geçti | 15 m'lik düşey çizginin ekrandaki boyu 5 katı; okunan kot gerçek |
| T17.03 | Artan hesap | **kısmen** | nokta taşınınca yalnız çevresindeki hacim hücreleri yenilenir (testte ortancası %5'in altında), sonuç sıfırdan hesaplananla bit bit aynı. Yüzeyin üçgenleri hâlâ bütünüyle yeniden kurulur |

## Şartname satırları (Bölüm 16)
| Satır | Durum | Denetim |
|---|---|---|
| 3B pencere | tamam | ayrı pencere ya da planın üstü; Shift+orta tuş, orta tuş, tekerlek |
| Hazır bakışlar | tamam | üst, dört yan, dört köşe; küpten ve komuttan |
| Düşey abartma | tamam | 1×–10×, oran görünümde yazılı |
| Yüzey görüntüleme | tamam | kenarlar, kot, eğim, fark, gölge; ölçek görünümde |
| 3B nesneler | tamam | 3B çoklu çizgi, kotlu çizgi, 3DFACE, bloklar, yükseltilmiş yapılar. Nokta bulutu şartnamede “sonra”dır, yapılmadı |
| Kesit düzlemi | tamam | arazi panelinin kesit hattıdır; taşınınca kesit penceresi değişir |
| Simülasyon | tamam | `ui/SitePlay.tsx`, `npm run test:saha` |

## Modüller
Ekranlar önceki aşamalarda tasarımdan yapılmıştı; burada testleri yeniden koşuldu, ekranları değiştirilmedi. Beklenen değerler tasarımdaki örnek hesaplardır.

| Modül | Ekran testi | Hesap doğrulaması |
|---|---|---|
| Kübaj | `test:saha` geçti | `pegax-tin/tests/prizma.rs`: kapalı formül, ızgara ve en kesit yöntemi |
| Temel kazısı | `test:saha` geçti | `pegax-project/tests/saha.rs`: tasarımın sayıları |
| Arazi düzenleme | `test:saha` geçti | `pegax-project/tests/saha.rs`: tasarımın sayıları, taşıma |
| Yol | `test:yol` geçti | `pegax-calc/tests/{kubaj,gorus}.rs`, hakem (`diff-test.sh`), `pegax-project/tests/yol.rs` |
| Altyapı | `test:altyapi` geçti | `pegax-pipe/tests/{gravity,pressure}.rs`: tebliğ tablosu, EPANET 2.2; `pegax-project/tests/altyapi.rs` |

## Bilinen sınırlar
- **Artan hacim:** üçgen sayısı hücre sayısını (800 000) aşan yüzeyde kullanılmaz; eski yüzeyle karşılaştırmak hacmi baştan bulmaktan uzun sürer (1M nokta: 0,48 s'ye 0,20 s). Nokta eklenip silinince de hepsi yeniden hesaplanır, çünkü arama ızgarası değişir.
- **Üçgenleme:** yerel yenileme, düzgün ızgaradaki eş çemberli noktalarda sıfırdan kurulanla aynı üçgenleri vermeyebilir; T17.01 (her adımda aynı sonuç) korunduğu için yapılmadı.
- **Nokta sırası:** yüzeyin noktaları artık belgedeki sırayla değil yerleriyle sıralanır. Düzgün ızgarada köşegenin yönü eski sürümden farklı çıkabilir; ikisi de geçerli Delaunay üçgenlemesidir.
- **Öndeki tarafı gizleme** yalnız iki noktalı kesit hattında çalışır.
- **Yapı yüksekliği** `YUKSEKLIK` ya da `KAT` ek verisinden, yapının içindeki kat yazısından (`3K`, `Z+4`), yoksa panelden alınır. Altında zemin olmayan yapı gösterilmez, sayısı söylenir.

## Plan
1. **3B pencere:** plan üstünde ya da ayrı pencerede; Shift+orta tuş döndürür, orta tuş kaydırır, tekerlek yakınlaştırır.
2. **Hazır bakışlar:** üst, dört yan, dört köşe; bakış küpünden, komuttan ve panelden.
3. **Düşey abartma:** 1×–10× kaydırıcı, oran görünümde yazılı.
4. **Yüzey görüntüleme:** üçgen kenarları, kot rengi, eğim rengi, kazı-dolgu farkı, gölgelendirme; renk ölçeği görünümde.
5. **3B nesneler:** kotlu çizgiler ve 3B çoklu çizgi, 3DFACE, yükseltilmiş yapılar. Nokta bulutu şartnamede sonraya bırakılmıştır.
6. **Kesit düzlemi:** tutamaklarla taşınır; arazi panelinin kesit hattıyla aynı şeydir, kesit penceresi birlikte değişir.
7. **Simülasyon:** arazi düzenlemenin kademeli kazı-dolgusu (`SitePlay`) denetlenir.
8. **Modüller:** kübaj, temel kazısı, yol, altyapı, arazi düzenleme ekranlarının ve hesap doğrulamalarının denetimi.
9. **Bölüm 17:** T17.03'ün eksiği (etkilenmeyen hacmin yeniden hesaplanması) kapatılır.

## Test listesi
| Test | Yöntem |
|---|---|
| T16.01 | 1M üçgenli yüzey döndürülürken kare süresi |
| T16.02 | kotu bilinen yerlerde pikselin rengi, renk ölçeğinden hesaplananla karşılaştırılır (gölge kapalı) |
| T16.03 | iki düzlem arasında farkı bilinen yerlerde pikselin rengi, farkın düştüğü eşiğin rengidir; toplam hacim kapalı formülle |
| T16.04 | 5× abartmada ekrandaki yükseklik 1×'tekinin 5 katı, okunan kot gerçek |
| Satırlar | ayrı pencere, fare, küp, kenarlar, kotlu nesneler, yapılar, kesit düzlemi, simülasyon |
