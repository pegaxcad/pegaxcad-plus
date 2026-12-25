# Adım 5: katmanlar ve özellikler (Bölüm 8)

Plan ve test listesi. Sonuçlar uygulama bitince bu dosyaya yazılır.

## Yapı
1. **Model.** Katmana dondurma, “yazdırılmaz”, saydamlık ve açıklama (`Layer::more`); nesneye saydamlık ve ek veri eklenir. Hakem bunları bilmez, karşılaştırmada eski haline indirilir. DWG'ye katmanın hepsi, nesnenin saydamlığı ve ek verisi genişletilmiş veri olarak yazılır.
2. **Donuk katman.** Nesneleri ekran tamponuna, mekânsal indekse ve hesaplara hiç girmez; dosyaya yazılmaya devam eder. Kapalı katman yalnız çizilmez. Hesapta kullanılan bir katman kapatılırken “hesapta kalsın mı” sorulur: hayır denirse katman dondurulur.
3. **Toplu değişiklik.** Birden çok katmanın değişikliği (durum uygula, standarda uydur, desenle yeniden adlandır) tek istek ve tek geri alma adımıdır.
4. **Projede duranlar.** Katman durumları, filtreler, gruplar, seçilen standart, ek veri alanları.
5. **Standart paketleri** birer JSON dosyasıdır; hazır gelenler kurumların resmî listesi değil, düzenlenebilir başlangıçtır.
6. **Liste** yalnız görünen satırları çizer.

## Test listesi
| No | Konu |
|---|---|
| T8.01 | Katman yöneticisinin bütün sütunları: göster, dondur, kilit, yazdır, renk, çizgi tipi, kalınlık, saydamlık, nesne sayısı, açıklama |
| T8.02 | Kapalı katman hesaplarda kalır ya da çıkar (sorulur); donuk katman çizimden ve hesaptan çıkar, çözülünce aynen döner |
| T8.03 | Kilitli katman soluk çizilir, yakalanır, değişmez |
| T8.04 | Geçerli katman şeritten; seçili nesnenin katmanı tek tıkla geçerli |
| T8.05 | Görünürlük pencereye ve paftaya özel |
| T8.06 | Katman durumu adla kaydedilir, tek tıkla ve tek adımda uygulanır, projede saklanır |
| T8.07 | Filtre: `YOL_*`, özellik, kullanım; elle grup |
| T8.08 | Yalıt: soldur ya da gizle; tek tuşla geri |
| T8.09 | Birleştir: nesneler taşınır, boş katman silinir; desenle toplu yeniden adlandırma |
| T8.10 | Standart paketleri: hazır, firma, müşteri; çizimden paket |
| T8.11 | Standart denetimi: uymayan katman ve nesne anında işaretlenir, tek tıkla düzelir |
| T8.12 | NCZ ve DWG/DXF ad sınırı kayıttan önce gösterilir |
| T8.13 | Özellikler paneli Ctrl+1; genel, geometri, mühendislik bölümleri |
| T8.14 | Çoklu seçimde ortak değer görünür, farklı olan “*çeşitli*”; değişiklik hepsine |
| T8.15 | Renk, çizgi tipi, kalınlık, saydamlık: katmandan, bloktan, nesneye özel; özel değer işaretli |
| T8.16 | Çizgi tipleri yüklemesiz; genel ve nesne ölçeği; sınır, çit, istinat, ayırıcı |
| T8.17 | Çizgi kalınlığı ekranda açılıp kapanır; çıktıda her zaman gerçek |
| T8.18 | Alan, çevre, uzunluk, kot aralığı, eğim, köşe sayısı canlı |
| T8.19 | Kenarı taşıyarak alanı hedefe getirme, önizlemeli |
| T8.20 | Köşe tablosu: Doğu, Kuzey, Z düzenlenir; satır ile köşe birbirini gösterir |
| T8.21 | Ek veri: alanlar, sorguda ve bağlı etikette; projede ve DWG'de |
| T8.22 | 10 000 katmanda yönetici 300 ms, arama 50 ms içinde |
| T8.23 | Donuk katman çizim ve yakalama süresine katılmaz (ölçüm) |
| T8.24 | Ters alan 1e-6 m² içinde; bağımsız hesapla |
| T8.25 | Çoklu seçimde değişen özellik tek geri alma adımı |
