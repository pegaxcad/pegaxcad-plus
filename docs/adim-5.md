# Adım 5 sonuçları: katmanlar ve özellikler (Bölüm 8)

Donanım [README](../README.md)'dedir (ekran kartsız). Testler: `npm run test:adim5` (ekrandan; bölümleri `katman`, `standart`, `ozellik`, `hesap`, `buyuk`), `cargo test -p pegax-edit --test katman`, `cargo test -p pegax-project --test standart`, `cargo test -p pegax-dwg --test kayit`.

25 ölçütün 25'i geçti. Ekrandan sınanmayıp yalnız çekirdekte sınanan kısımlar “Rust” diye yazılıdır.

| No | Konu | Sonuç | Ölçülen |
|---|---|---|---|
| T8.01 | Katman yöneticisinin bütün sütunları: göster, dondur, kilit, yazdır, renk, çizgi tipi, kalınlık, saydamlık, nesne sayısı, açıklama | geçti | 11 sütun; 6 özellik değişti; iki satır tek adım |
| T8.02 | Kapalı katman hesaplarda kalır ya da çıkar (sorulur); donuk katman çizimden ve hesaptan çıkar, çözülünce aynen döner | geçti | kübaj 24 000.0 m³: kapalıyken aynı, donukken yok, çözülünce aynı |
| T8.03 | Kilitli katman soluk çizilir, yakalanır, değişmez | geçti | renk parlaklığı 73, açık katmanda 122; ucu yakalanır, silinmez |
| T8.04 | Geçerli katman şeritten; seçili nesnenin katmanı tek tıkla geçerli | geçti | şeritten; seçilenin katmanı tek tıkla |
| T8.05 | Görünürlük pencereye ve paftaya özel | geçti | iki pencereden yalnız birinde kapandı; paftada kapalı katman çizimde açık |
| T8.06 | Katman durumu adla kaydedilir, tek tıkla ve tek adımda uygulanır, projede saklanır | geçti | iki durum; görünürlük, donukluk, kalınlık tek tıkla ve tek adımda; projede |
| T8.07 | Filtre: `YOL_*`, özellik, kullanım; elle grup | geçti | `YOL_*` → 2; kilitli → 1; ad + boş → 1; grup → 2 |
| T8.08 | Yalıt: soldur ya da gizle; tek tuşla geri | geçti | gizlenince görünmez, soldurulunca parlaklık 184 → 22; F4 geri getirir |
| T8.09 | Birleştir: nesneler taşınır, boş katman silinir; desenle toplu yeniden adlandırma | geçti | 3 katman → 1, 4 nesne; `YOL_*` → `KGM_*_1` |
| T8.10 | Standart paketleri: hazır, firma, müşteri; çizimden paket | geçti | hazır: KGM (yol), TKGM (kadastro), İller Bankası (altyapı); çizimden firma paketi; müşteri paketi Rust: `standart.rs` |
| T8.11 | Standart denetimi: uymayan katman ve nesne anında işaretlenir, tek tıkla düzelir | geçti | 2 katman ve 1 nesne işaretlendi; tek tıkla düzeldi, tek adımda geri alındı |
| T8.12 | NCZ ve DWG/DXF ad sınırı kayıttan önce gösterilir | geçti | NCZ'de kısalacak ad listelendi; vazgeçince dosya yazılmadı |
| T8.13 | Özellikler paneli Ctrl+1; genel, geometri, mühendislik bölümleri | geçti | parsel seçilince: özellikler, mühendislik, köşe noktaları, ek veri |
| T8.14 | Çoklu seçimde ortak değer görünür, farklı olan “*çeşitli*”; değişiklik hepsine | geçti | katman “*çeşitli*”, çizgi tipi ortak; iki nesneye birden |
| T8.15 | Renk, çizgi tipi, kalınlık, saydamlık: katmandan, bloktan, nesneye özel; özel değer işaretli | geçti | 3 özel değer işaretli; %70 saydam çizgi ekranda soluk (255 üzerinden 55) |
| T8.16 | Çizgi tipleri yüklemesiz; genel ve nesne ölçeği; sınır, çit, istinat, ayırıcı | geçti | parça sayısı: sürekli 1, kesikli 4, nesne ½ 8, genel ×2 4 |
| T8.17 | Çizgi kalınlığı ekranda açılıp kapanır; çıktıda her zaman gerçek | geçti | 2 mm çizgi 8 piksel, kapalıyken 2 piksel; çıktıdaki kalınlık Rust: `pafta.rs` |
| T8.18 | Alan, çevre, uzunluk, kot aralığı, eğim, köşe sayısı canlı | geçti | alan 688.00 m², köşe 4 → 5; kot 100–103 m, eğim %5 |
| T8.19 | Kenarı taşıyarak alanı hedefe getirme, önizlemeli | geçti | 750 m²; kenar 2–3 önizlemeli taşındı |
| T8.20 | Köşe tablosu: Doğu, Kuzey, Z düzenlenir; satır ile köşe birbirini gösterir | geçti | Doğu düzenlendi; satır ↔ köşe iki yönde |
| T8.21 | Ek veri: alanlar, sorguda ve bağlı etikette; projede ve DWG'de | geçti | sorgu 1 nesne buldu; malik değişince etiket yenilendi; projede. DWG Rust: `kayit.rs` |
| T8.22 | 10 000 katmanda yönetici 300 ms, arama 50 ms içinde | geçti | açılış en çok 109 ms; 36 aramanın %95'i 37 ms içinde, en uzunu 45 ms. Bir CI koşusunda tek arama 92 ms sürdü; ayrı ölçülen 144 aramada tekrarlamadı |
| T8.23 | Donuk katman çizim ve yakalama süresine katılmaz (ölçüm) | geçti | 200 000 nesne: seçim 1539 → 2.9 ms, yakalama 7.8 → 3.0 ms (boş yerde 3.1); çizim Rust: `katman.rs` |
| T8.24 | Ters alan 1e-6 m² içinde; bağımsız hesapla | geçti | 16 hedefte en büyük sapma 1.3e-8 m² (Gauss alanı, ayrı hesap) |
| T8.25 | Çoklu seçimde değişen özellik tek geri alma adımı | geçti | 3 nesne, 1 adım |

## Şartname satırları
**Tamam:** Bölüm 8'in katmanlar tablosu (12 satır) ve özellikler tablosu (8 satır); dört kabul ölçütü.

**Sınırlı ya da ayrı davranan**
- **Donuk katman** ekran tamponundan, mekânsal indeksten ve hesaplardan çıkar. Belgedeki kaydı bellekte kalır; yoksa dosyaya yazılamaz ve anında çözülemezdi.
- **Hazır standart paketleri** (KGM, TKGM, İller Bankası) kurumların resmî katman listesi değildir, düzenlenebilir başlangıçtır.
- **Alan hedefi** seçilen kenarı kendine paralel taşır; o kenarı paylaşan komşu parsel taşınmaz.
- **NCZ** saydamlığı, ek veriyi, donukluğu ve “yazdırılmaz” bilgisini taşımaz; proje dosyasında dururlar. DWG'de nesnenin saydamlığı ve ek verisi genişletilmiş veridir.
- **DXF** yalnız okunur; ad uyarısı bu yüzden NCZ ve DWG içindir.
- **10 000 katman ölçümü** tarayıcıdaki arayüzde, ekran kartsız makinededir; Windows masaüstünde ölçülmedi.

## Yapı
1. **Model.** Katmana dondurma, “yazdırılmaz”, saydamlık ve açıklama (`Layer::more`); nesneye saydamlık ve ek veri eklenir. Hakem bunları bilmez, karşılaştırmada eski haline indirilir. DWG'ye katmanın hepsi, nesnenin saydamlığı ve ek verisi genişletilmiş veri olarak yazılır.
2. **Donuk katman.** Nesneleri ekran tamponuna, mekânsal indekse ve hesaplara hiç girmez; dosyaya yazılmaya devam eder. Kapalı katman yalnız çizilmez. Hesapta kullanılan bir katman kapatılırken “hesapta kalsın mı” sorulur: hayır denirse katman dondurulur.
3. **Toplu değişiklik.** Birden çok katmanın değişikliği (durum uygula, standarda uydur, desenle yeniden adlandır) tek istek ve tek geri alma adımıdır.
4. **Projede duranlar.** Katman durumları, filtreler, gruplar, seçilen standart, ek veri alanları.
5. **Standart paketleri** birer JSON dosyasıdır; hazır gelenler kurumların resmî listesi değil, düzenlenebilir başlangıçtır.
6. **Liste** yalnız görünen satırları çizer.
