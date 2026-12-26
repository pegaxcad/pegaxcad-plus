# Komutların yeni yeri

0.1 sürümündeki 408 komutun hepsi; kimlikleri, adları, kısayolları ve makroları değişmedi. “Eski yer” menü ve şerit, “yeni yer” `tasarim/v2/ana-ekran.png` düzenindeki şerittir. Tablo programın kendisinden okunur (`YERLER=1 npm run test:gorunum`), o test her komutun kayıtta ve yerinde durduğunu denetler.

Menüde ve şeritte hiç durmamış komutlar (seçenekler, ayarlar, yakalama türleri, sağ tık ve bağlam çubuğu işleri) eskisi gibi komut satırından, Ctrl+K’dan ve kendi panellerinden çalışır.

## Menüde duranlar (236)

| Komut | Kimlik | Eski yer | Yeni yer | Simge |
|---|---|---|---|---|
| Yeni | `new` | Dosya | Dosya (açılan menü) | plus |
| Aç… | `open` | Dosya | Başlık · Dosya (açılan menü) | ac |
| Projeyi kaydet | `projectSave` | Dosya | Başlık · Dosya (açılan menü) | kaydet |
| Projeyi farklı adla kaydet… | `projectSaveAs` | Dosya | Dosya (açılan menü) | kaydet |
| Proje şablonu ve paketler… | `packages` | Dosya | Dosya (açılan menü) | kutuphane |
| Çizimi farklı kaydet… | `save` | Dosya | Dosya (açılan menü) | disa-aktar *(yeni)* |
| Yazdır… | `print` | Dosya + Pafta › Pafta şeridi | Başlık · Dosya (açılan menü) · Pafta › Çıktı | yazdir *(yeni)* |
| Toplu çıktı… | `printAll` | Dosya + Pafta › Pafta şeridi | Dosya (açılan menü) · Pafta › Çıktı | toplu-yazdir *(yeni)* |
| Toplu çıktıyı durdur | `printStop` | Dosya | Dosya (açılan menü) · Pafta › Çıktı | durdur *(yeni)* |
| Referanslar | `refs` | Dosya + Pafta › Referanslar şeridi | Dosya (açılan menü) · Harita › Referanslar · Pafta › Referanslar | referans *(yeni)* |
| Referans ekle… | `refAttach` | Dosya + Pafta › Referanslar şeridi | Dosya (açılan menü) · Harita › Referanslar · Pafta › Referanslar | referans-ekle *(yeni)* |
| Referansları yeniden yükle | `refReloadAll` | Dosya | Dosya (açılan menü) · Harita › Referanslar · Pafta › Referanslar | referans-yenile *(yeni)* |
| Revizyon karşılaştırma | `compare` | Dosya | Dosya (açılan menü) · Giriş › Metraj · Metraj ve hakediş › Karşılaştırma | karsilastir *(yeni)* |
| Dosyayı denetle… | `fileCheck` | Dosya | Dosya (açılan menü) | temizle *(yeni)* |
| Yedekler… | `backups` | Dosya | Dosya (açılan menü) | gecmis *(yeni)* |
| Sonraki sekme | `tabNext` | Dosya | Dosya (açılan menü) | sonraki *(yeni)* |
| Önceki sekme | `tabPrevious` | Dosya | Dosya (açılan menü) | onceki *(yeni)* |
| Sekmeyi kapat | `tabClose` | Dosya | Dosya (açılan menü) | kapat *(yeni)* |
| Geri al | `editUndo` | Düzen + Değiştir › Düzen şeridi | Başlık | geri-al |
| Yinele | `editRedo` | Düzen + Değiştir › Düzen şeridi | Başlık | yinele |
| İşlem geçmişi… | `historyOpen` | Düzen | Giriş › Seçim (açılan menü) | gecmis *(yeni)* |
| İşlem günlüğü… | `journal` | Düzen | Giriş › Seçim (açılan menü) | gunluk *(yeni)* |
| Panoya kopyala | `clipCopy` | Düzen | Giriş › Seçim (açılan menü) · Çizim › Pano | kopyala |
| Kes | `clipCut` | Düzen | Giriş › Seçim (açılan menü) · Çizim › Pano | kes *(yeni)* |
| Panodan yapıştır | `editPaste` | Düzen | Giriş › Seçim (açılan menü) · Çizim › Pano | yapistir *(yeni)* |
| Seç | `editSelect` | Düzen | Giriş › Seçim | sec *(yeni)* |
| Önceki seçim | `selectBack` | Düzen | Giriş › Seçim (açılan menü) | onceki *(yeni)* |
| Sorguyla seç… | `selectQuery` | Düzen | Giriş › Seçim | sorgu |
| Benzerini seç | `selectSimilar` | Düzen | Giriş › Seçim | benzerini-sec |
| Benzerini seç: ölçütler… | `similarChoose` | Düzen | Giriş › Seçim (açılan menü) | benzerini-sec |
| Grupla… | `groupMake` | Düzen › ▸
Gruplar | Giriş › Seçim (açılan menü) | grupla *(yeni)* |
| Grubu çöz | `groupBreak` | Düzen › ▸
Gruplar | Giriş › Seçim (açılan menü) | dizi-coz *(yeni)* |
| Dikdörtgen çit | `editFenceRect` | Düzen › ▸
Çit | Giriş › Seçim | cit |
| Çokgen çit | `editFencePolygon` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | cokgen *(yeni)* |
| Daire çit | `editFenceCircle` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | daire |
| Çizgi çit | `editFenceLine` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | cizgi *(yeni)* |
| Nesneden çit | `editFenceObject` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | cit |
| Çitin aldıklarını kopyala | `editFenceCopy` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | kopyala |
| Çitin aldıklarını taşı | `editFenceMove` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | tasi *(yeni)* |
| Çitin aldıklarını sil | `fenceDelete` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | sil *(yeni)* |
| Çitin aldıklarını dışa aktar… | `fenceExport` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | disa-aktar *(yeni)* |
| Çitin aldıklarını seç | `fenceSelect` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | sec *(yeni)* |
| Çiti kaydet… | `fenceSave` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | kaydet |
| Çiti kaldır | `fenceClear` | Düzen › ▸
Çit | Giriş › Seçim (açılan menü) | kapat *(yeni)* |
| Tümünü seç | `selectAll` | Düzen | Giriş › Seçim (açılan menü) | tumu *(yeni)* |
| Sil | `editDelete` | Düzen + Değiştir › Düzen şeridi | Giriş › Seçim (açılan menü) · Çizim › Biçim | sil *(yeni)* |
| Makro kaydet | `macroRecord` | Düzen › ▸
Makrolar | Giriş › Seçim (açılan menü) | makro *(yeni)* |
| Görev veya komut ara | `search` | Düzen | Başlık · Dosya (açılan menü) · Görünüm › Kipler | search |
| Tümünü göster | `zoomAll` | Görünüm + Görünüm › Yakınlaştırma şeridi | Görünüm başlığı · Görünüm › Yakınlaştırma | tumu *(yeni)* |
| Pencereyle yakınlaştır | `zoomWindow` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma | pencere-yakinlas *(yeni)* |
| Seçilene yakınlaştır | `zoomSelected` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma | secileni-goster *(yeni)* |
| Önceki görünüm | `zoomPrevious` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma | onceki *(yeni)* |
| Sonraki görünüm | `zoomNext` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma | sonraki *(yeni)* |
| Ölçeğe göre yakınlaştır | `zoomScale` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma (açılan menü) | olcekle *(yeni)* |
| Görünümü döndür… | `viewTurn` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma (açılan menü) | dondur |
| Kuzey yukarı | `viewNorth` | Görünüm › ▸
Yakınlaştırma + Görünüm › Yakınlaştırma şeridi | Görünüm › Yakınlaştırma | kuzey *(yeni)* |
| Görünümü kaydet… | `viewSave` | Görünüm › ▸
Kayıtlı görünümler + Görünüm › Kayıtlı görünümler şeridi | Görünüm › Kayıtlı görünümler | gorunum-kaydet *(yeni)* |
| Görünümleri düzenle… | `viewsManage` | Görünüm › ▸
Kayıtlı görünümler + Görünüm › Kayıtlı görünümler şeridi | Görünüm › Kayıtlı görünümler | gorunumler *(yeni)* |
| Tek pencere | `panes_1` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Pencereler | pencere-1 *(yeni)* |
| İki pencere | `panes_2` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Pencereler | pencere-2 *(yeni)* |
| Üç pencere | `panes_3` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Pencereler | pencere-3 *(yeni)* |
| Dört pencere | `panes_4` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Pencereler | pencere-4 *(yeni)* |
| Çizgi kalınlığı | `show_weights` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Durum çubuğu · Görünüm › Gösterim | durum-kalinlik |
| Dolgular | `show_fills` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Gösterim | dolgular *(yeni)* |
| Yazılar | `show_texts` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Gösterim | yazi *(yeni)* |
| Nokta numaraları | `show_numbers` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Görünüm › Gösterim | nokta-adi *(yeni)* |
| Kot etiketleri | `show_heights` | Görünüm › ▸
Pencereler + Görünüm › Pencereler şeridi | Arazi › Kot · Görünüm › Gösterim | nokta-kotu *(yeni)* |
| Yalnız seçileni göster | `veilOnly` | Görünüm › ▸
Yalıtma + Görünüm › Yalıtma şeridi | Giriş › Katman ve özellik (açılan menü) · Görünüm › Yalıtma | yalit |
| Seçileni gizle | `veilHide` | Görünüm › ▸
Yalıtma + Görünüm › Yalıtma şeridi | Giriş › Katman ve özellik (açılan menü) · Görünüm › Yalıtma | eye-off |
| Hepsini göster | `veilEnd` | Görünüm › ▸
Yalıtma + Görünüm › Yalıtma şeridi | Giriş › Katman ve özellik (açılan menü) · Görünüm › Yalıtma | eye |
| Öne getir | `orderFront` | Görünüm › ▸
Çizim sırası + Değiştir › Çizim sırası şeridi | Çizim › Çizim sırası | one-getir *(yeni)* |
| Arkaya gönder | `orderBack` | Görünüm › ▸
Çizim sırası + Değiştir › Çizim sırası şeridi | Çizim › Çizim sırası | arkaya-gonder *(yeni)* |
| Nesnenin üstüne | `editAbove` | Görünüm › ▸
Çizim sırası + Değiştir › Çizim sırası şeridi | Çizim › Çizim sırası | nesne-ustune *(yeni)* |
| Taramaları arkaya | `orderHatches` | Görünüm › ▸
Çizim sırası + Değiştir › Çizim sırası şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizim sırası | tarama-arkaya *(yeni)* |
| Yazıları öne | `orderTexts` | Görünüm › ▸
Çizim sırası + Değiştir › Çizim sırası şeridi | Çizim › Çizim sırası | yazi-one *(yeni)* |
| Harita kapalı | `mapNone` | Görünüm › ▸
Arka plan + Harita › Arka plan şeridi | Harita › Arka plan | altlik-yok *(yeni)* |
| Sokak haritası | `mapStreet` | Görünüm › ▸
Arka plan + Harita › Arka plan şeridi | Harita › Arka plan | altlik-sokak *(yeni)* |
| Uydu görüntüsü | `mapSatellite` | Görünüm › ▸
Arka plan + Harita › Arka plan şeridi | Harita › Arka plan | altlik-uydu *(yeni)* |
| Katmanlar | `layers` | Görünüm | Giriş › Katman ve özellik | katmanlar *(yeni)* |
| Seçili nesnenin katmanını geçerli yap | `layerOfSelection` | Görünüm › ▸
Katman araçları + Giriş ›  şeridi | Giriş › Katman ve özellik | gecerli-yap |
| Katmanı yalıt | `layerIsolate` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik | yalit |
| Katmanı yalıt, ötekileri soldur | `layerIsolateFade` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | yalit |
| Katman yalıtmasını bitir | `layerIsolateEnd` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | eye |
| Katman durumunu kaydet… | `layerStateSave` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | katmanlar *(yeni)* |
| Standarda uymayan katmanları göster | `standardShow` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | yazim *(yeni)* |
| Katmanları standarda uydur | `standardFix` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | ozellik-esle |
| Standarda uymayan nesneleri seç | `standardSelect` | Görünüm › ▸
Katman araçları | Giriş › Katman ve özellik (açılan menü) | sec *(yeni)* |
| 3B görünüm | `solid` | Görünüm | Görünüm başlığı · Arazi › Arazi modeli | uc-boyut *(yeni)* |
| Yakalama | `modeSnap` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-yakalama |
| İzleme | `modeTrack` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-izleme *(yeni)* |
| Grup seçimi | `modeGroups` | Görünüm | Görünüm › Kipler (açılan menü) | durum-grup *(yeni)* |
| Izgarayı göster | `modeMesh` | Görünüm | Görünüm › Gösterim · Görünüm › Kipler (açılan menü) | durum-izgara |
| Orto | `modeOrtho` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-orto |
| Izgara | `modeGrid` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-izgara |
| Kutupsal | `modePolar` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-kutupsal |
| İmleç yanında istem | `modeTip` | Görünüm | Durum çubuğu · Görünüm › Kipler (açılan menü) | durum-dinamik-giris |
| Ekseni kenara hizala | `axis_align` | Görünüm › ▸
Geçici eksen | Görünüm › Kayıtlı görünümler (açılan menü) | eksen-hizala *(yeni)* |
| Ekseni imlece taşı | `axis_move` | Görünüm › ▸
Geçici eksen | Görünüm › Kayıtlı görünümler (açılan menü) | eksen-tasi *(yeni)* |
| Ekseni kaldır | `axis_clear` | Görünüm › ▸
Geçici eksen | Görünüm › Kayıtlı görünümler (açılan menü) | eksen-sifirla *(yeni)* |
| Panel: Proje gezgini | `panel:explorer` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Panel: Özellikler | `panel:side` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Panel: Komut satırı | `panel:command` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Proje gezgini: ayrı pencere | `window:explorer` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Arazi: ayrı pencere | `window:terrain` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Modül: ayrı pencere | `window:tool` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Özellikler: ayrı pencere | `window:side` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Komut satırı: ayrı pencere | `window:command` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Düzeni sıfırla | `layoutReset` | Görünüm › ▸
Paneller | Görünüm › Çalışma alanları (açılan menü) | paneller *(yeni)* |
| Harita düzeni | `workMap` | Görünüm › ▸
Çalışma alanları + Görünüm › Çalışma alanları şeridi | Görünüm › Çalışma alanları (açılan menü) | calisma-alani *(yeni)* |
| Kübaj düzeni | `workVolume` | Görünüm › ▸
Çalışma alanları + Görünüm › Çalışma alanları şeridi | Görünüm › Çalışma alanları (açılan menü) | calisma-alani *(yeni)* |
| Yol düzeni | `workRoad` | Görünüm › ▸
Çalışma alanları + Görünüm › Çalışma alanları şeridi | Görünüm › Çalışma alanları (açılan menü) | calisma-alani *(yeni)* |
| Altyapı düzeni | `workUtility` | Görünüm › ▸
Çalışma alanları + Görünüm › Çalışma alanları şeridi | Görünüm › Çalışma alanları (açılan menü) | calisma-alani *(yeni)* |
| Çalışma alanını kaydet… | `workspaceSave` | Görünüm › ▸
Çalışma alanları + Görünüm › Çalışma alanları şeridi | Görünüm › Çalışma alanları | kaydet |
| Ayarlar… | `settings` | Görünüm | Dosya (açılan menü) · Görünüm › Program | ayarlar *(yeni)* |
| Arayüzü düzenle… | `customize` | Görünüm | Dosya (açılan menü) · Görünüm › Program | ozellestir *(yeni)* |
| Ayarları dosyaya kaydet… | `settingsExport` | Görünüm | Dosya (açılan menü) | disa-aktar *(yeni)* |
| Ayarları dosyadan al… | `settingsImport` | Görünüm | Dosya (açılan menü) | ice-aktar *(yeni)* |
| Çizgi | `editSegment` | Çiz + Giriş › ÇİZ şeridi, Çiz › Çizgiler şeridi | Giriş › Çizim · Çizim › Çizgiler | cizgi *(yeni)* |
| Polyline | `editLine` | Çiz + Giriş › ÇİZ şeridi, Çiz › Çizgiler şeridi | Giriş › Çizim · Çizim › Çizgiler | polyline *(yeni)* |
| Poligon | `editPolygon` | Çiz + Giriş › ÇİZ şeridi, Çiz › Çizgiler şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizgiler | poligon *(yeni)* |
| Dikdörtgen | `editRect` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim · Çizim › Çizgiler | dikdortgen |
| Düzgün çokgen | `editRegular` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizgiler | cokgen *(yeni)* |
| Daire | `editCircle` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim · Çizim › Çizgiler | daire |
| Yay | `editArc` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim · Çizim › Çizgiler | yay |
| Eğri (spline) | `editSpline` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizgiler | spline *(yeni)* |
| Elips | `editEllipse` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizgiler | elips *(yeni)* |
| Revizyon bulutu | `editCloud` | Çiz + Çiz › Çizgiler şeridi | Giriş › Çizim (açılan menü) · Çizim › Çizgiler | bulut *(yeni)* |
| Nokta | `editPoint` | Çiz + Giriş › ÇİZ şeridi, Çiz › Nokta ve yazı şeridi | Giriş › Çizim · Çizim › İşaret | nokta |
| Tarama | `editHatch` | Çiz + Çiz › Nokta ve yazı şeridi | Giriş › Çizim · Çizim › İşaret | tarama |
| Yardımcı doğru | `editXline` | Çiz + Çiz › Nokta ve yazı şeridi | Giriş › Çizim (açılan menü) · Çizim › İşaret | yardimci-dogru *(yeni)* |
| Işın | `editRay` | Çiz + Çiz › Nokta ve yazı şeridi | Giriş › Çizim (açılan menü) · Çizim › İşaret | isin *(yeni)* |
| Yazı | `editText` | Yazı ve ölçü + Giriş › ÇİZ şeridi, Çiz › Nokta ve yazı şeridi | Giriş › Çizim · Çizim › Yazı | yazi *(yeni)* |
| Çok satırlı yazı | `editMtext` | Yazı ve ölçü + Yazı ve ölçü › YAZI şeridi | Giriş › Çizim (açılan menü) · Çizim › Yazı | paragraf *(yeni)* |
| Akıllı ölçü | `editDim` | Yazı ve ölçü + Yazı ve ölçü › ÖLÇÜ şeridi | Giriş › Ölçü ve etiket · Çizim › Ölçü ve etiket | akilli-olcu *(yeni)* |
| Ölçü: Yatay | `dim:horizontal` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Düşey | `dim:vertical` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Hizalı | `dim:aligned` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Döndürülmüş | `dim:rotated` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Açı | `dim:angular` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Yay boyu | `dim:arcLength` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Yarıçap | `dim:radial` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Çap | `dim:diametral` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Koordinat | `dim:ordinate` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Taban çizgisi | `dim:baseline` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Ölçü: Zincir | `dim:chain` | Yazı ve ölçü › ▸
Ölçü türleri | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | mesafe |
| Bütün kenarları ölç | `dimEdges` | Yazı ve ölçü + Yazı ve ölçü › ÖLÇÜ şeridi | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket | kenar-olculeri *(yeni)* |
| İşaret çizgisi | `editLeader` | Yazı ve ölçü + Yazı ve ölçü › ÖLÇÜ şeridi | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket | isaret *(yeni)* |
| Kol ekle | `editLeg` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | kol-ekle *(yeni)* |
| Akıllı sembol | `editSymbol` | Yazı ve ölçü + Yazı ve ölçü › ÖLÇÜ şeridi | Giriş › Ölçü ve etiket · Çizim › Yazı · Arazi › Kot | kot |
| Tablo | `editTable` | Yazı ve ölçü + Yazı ve ölçü › YAZI şeridi | Giriş › Çizim (açılan menü) · Çizim › Yazı · Metraj ve hakediş › Karşılaştırma | tablo |
| Tüm alanlara alan yaz | `labelAreas` | Yazı ve ölçü + Yazı ve ölçü › ETİKET şeridi | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket · Harita › Kadastro | parsel-alani *(yeni)* |
| Tüm noktalara kot yaz | `labelLevels` | Yazı ve ölçü + Yazı ve ölçü › ETİKET şeridi | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket · Arazi › Kot | nokta-kotu *(yeni)* |
| Toplu etiket… | `labelAll` | Yazı ve ölçü + Yazı ve ölçü › ETİKET şeridi | Giriş › Ölçü ve etiket · Çizim › Ölçü ve etiket | etiket |
| Çakışmaları gider | `declutter` | Yazı ve ölçü + Yazı ve ölçü › ETİKET şeridi | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | etiket |
| Kâğıt boylu yap… | `paperOn` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Yazı (açılan menü) | olcek-yaz *(yeni)* |
| Kâğıt boyunu kaldır | `paperOff` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Yazı (açılan menü) | olcek-yaz *(yeni)* |
| Çizimin ölçeği… | `drawingScale` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Yazı (açılan menü) | olcekle *(yeni)* |
| Bul ve değiştir… | `textFind` | Yazı ve ölçü + Yazı ve ölçü › YAZI şeridi | Giriş › Çizim (açılan menü) · Çizim › Yazı | bul *(yeni)* |
| Yazım denetimi… | `textSpell` | Yazı ve ölçü + Yazı ve ölçü › YAZI şeridi | Giriş › Çizim (açılan menü) · Çizim › Yazı | yazim *(yeni)* |
| Yazı, ölçü ve etiket stilleri… | `styles` | Yazı ve ölçü + Yazı ve ölçü › ÖLÇÜ şeridi | Giriş › Çizim · Giriş › Ölçü ve etiket (açılan menü) · Çizim › Yazı · Çizim › Yazı (açılan menü) | stiller *(yeni)* |
| Bağı kopanları seç | `notesBroken` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | kaldir-bag *(yeni)* |
| Yeniden bağla | `noteReconnect` | Yazı ve ölçü | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Ölçü ve etiket (açılan menü) | bagla *(yeni)* |
| Bloklar ve semboller | `blocks` | BLOK + Yazı ve ölçü › BLOK şeridi | Giriş › Blok · Giriş › Blok (açılan menü) | kutuphane |
| Blok ekle | `editInsert` | BLOK + Yazı ve ölçü › BLOK şeridi | Giriş › Blok | blok-ekle *(yeni)* |
| Blok tanımla | `editDefine` | BLOK + Yazı ve ölçü › BLOK şeridi | Giriş › Blok | blok-olustur |
| Öznitelik | `editAttribute` | BLOK | Giriş › Blok | oznitelik |
| Bloğu yerinde düzenle | `blockOpen` | BLOK | Giriş › Blok (açılan menü) | blok-olustur |
| Bloğu kaydet ve kapat | `blockClose` | BLOK | Giriş › Blok (açılan menü) | kaydet |
| Blok değişikliğinden vazgeç | `blockDiscard` | BLOK | Giriş › Blok (açılan menü) | kapat *(yeni)* |
| Nesneye bağla | `editPin` | BLOK | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Biçim (açılan menü) | bagla *(yeni)* |
| Bağını çöz | `noteUnpin` | BLOK | Giriş › Ölçü ve etiket (açılan menü) · Çizim › Biçim (açılan menü) | kaldir-bag *(yeni)* |
| Öznitelik tablosu | `attributeTable` | BLOK + Yazı ve ölçü › BLOK şeridi | Giriş › Blok (açılan menü) | tablo |
| Taşı | `editMove` | Değiştir + Giriş › DEĞİŞTİR şeridi, Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | tasi *(yeni)* |
| Kopyala | `editCopy` | Değiştir + Giriş › DEĞİŞTİR şeridi, Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | kopyala |
| Döndür | `editRotate` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | dondur |
| Ölçekle | `editScale` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir (açılan menü) · Çizim › Taşıma | olcekle *(yeni)* |
| Aynala | `editMirror` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | aynala |
| Esnet | `editStretch` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | esnet |
| Hizala | `editAlign` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir (açılan menü) · Çizim › Taşıma | hizala *(yeni)* |
| Dizi | `editArray` | Değiştir + Değiştir › Taşıma şeridi | Giriş › Değiştir · Çizim › Taşıma | dizi |
| Özellik eşle | `editMatch` | Değiştir + Değiştir › Düzen şeridi | Giriş › Katman ve özellik · Çizim › Biçim (açılan menü) | ozellik-esle |
| Ofset | `editOffset` | Değiştir + Giriş › DEĞİŞTİR şeridi, Değiştir › Biçim şeridi | Giriş › Değiştir · Çizim › Biçim | otele |
| Paralel taşı | `editParallel` | Değiştir | Giriş › Değiştir (açılan menü) · Çizim › Taşıma | paralel *(yeni)* |
| Uzat | `editExtend` | Değiştir + Giriş › DEĞİŞTİR şeridi, Değiştir › Biçim şeridi | Giriş › Değiştir · Çizim › Biçim | uzat |
| Kırp | `editTrim` | Değiştir + Giriş › DEĞİŞTİR şeridi, Değiştir › Biçim şeridi | Giriş › Değiştir · Çizim › Biçim | kirp |
| Köşede birleştir | `editCorner` | Değiştir + Değiştir › Biçim şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | kose *(yeni)* |
| Köşe yuvarla | `editFillet` | Değiştir + Değiştir › Biçim şeridi | Giriş › Değiştir · Çizim › Biçim | yuvarla |
| Pah | `editChamfer` | Değiştir + Değiştir › Biçim şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | pah *(yeni)* |
| Böl | `editSplit` | Değiştir | Giriş › Değiştir (açılan menü) · Çizim › Biçim | bol *(yeni)* |
| Kır | `editBreak` | Değiştir + Değiştir › Biçim şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | kir *(yeni)* |
| Köşe ekle | `editAddVertex` | Değiştir + Değiştir › Biçim şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | kose-ekle *(yeni)* |
| Çoklu çizgi düzenle | `editPline` | Değiştir + Değiştir › Biçim şeridi | Giriş › Çizim (açılan menü) · Giriş › Değiştir (açılan menü) · Çizim › Çizgiler | coklu-duzenle *(yeni)* |
| Patlat | `editExplode` | Değiştir + Değiştir › Düzen şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | patlat *(yeni)* |
| Birleştir | `editJoin` | Değiştir + Değiştir › Düzen şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim | birlestir *(yeni)* |
| Diziyi çöz | `arrayBreak` | Değiştir | Giriş › Değiştir (açılan menü) · Çizim › Taşıma | dizi-coz *(yeni)* |
| Kilitle | `editLock` | Değiştir + Değiştir › Düzen şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim (açılan menü) | kilitle *(yeni)* |
| Kilidi aç | `editUnlock` | Değiştir | Giriş › Değiştir (açılan menü) · Çizim › Biçim (açılan menü) | kilit-ac *(yeni)* |
| Çizim temizliği… | `cleanDrawing` | Değiştir + Değiştir › Düzen şeridi | Giriş › Değiştir (açılan menü) · Çizim › Biçim (açılan menü) | temizle *(yeni)* |
| Mesafe | `editMeasure` | Hesap + Giriş › ÖLÇ şeridi, Hesap › ÖLÇ şeridi | Giriş › Ölçü ve etiket · Harita › Ölç | mesafe |
| Alan | `editArea` | Hesap + Giriş › ÖLÇ şeridi, Hesap › ÖLÇ şeridi | Harita › Ölç | alan *(yeni)* |
| Semt | `editAzimuth` | Hesap + Giriş › ÖLÇ şeridi, Hesap › ÖLÇ şeridi | Harita › Ölç | semt *(yeni)* |
| Açı ölç | `editAngle` | Hesap + Hesap › ÖLÇ şeridi | Harita › Ölç | aci *(yeni)* |
| Hızlı ölç | `editAround` | Hesap + Hesap › ÖLÇ şeridi | Harita › Ölç | hizli-olc *(yeni)* |
| Koordinat oku | `editIdentify` | Hesap | Harita › Ölç | koordinat-oku *(yeni)* |
| Hesap makinesi | `calculator` | Hesap + Hesap › ÖLÇ şeridi | Harita › Ölç | hesap-makinesi *(yeni)* |
| Listele | `editList` | Hesap | Harita › Ölç | listele *(yeni)* |
| Nokta / GNSS içe aktar | `taskImport` | Hesap + Harita › Veri şeridi | Giriş › Çizim (açılan menü) · Harita › Veri | ice-aktar *(yeni)* |
| Parsel alanı hesapla | `taskArea` | Hesap | Giriş › Metraj (açılan menü) · Harita › Kadastro · Metraj ve hakediş › Metraj | parsel-alani *(yeni)* |
| Kübaj hesapla | `taskVolume` | Hesap + Hesap › Toprak işi şeridi | Giriş › Yapı (açılan menü) · Giriş › Metraj (açılan menü) · Arazi › Toprak işi · Yapı › Toprak işi · Metraj ve hakediş › Metraj | kubaj *(yeni)* |
| Dışa aktar | `taskExport` | Hesap + Harita › Veri şeridi | Giriş › Metraj (açılan menü) · Harita › Veri · Metraj ve hakediş › Karşılaştırma | disa-aktar *(yeni)* |
| Aplikasyon listesi | `stakeList` | Hesap | Giriş › Metraj (açılan menü) · Harita › Ölçme · Yol › Aplikasyon · Altyapı › Kesit | aplikasyon *(yeni)* |
| Koordinat dönüşümü | `coords` | Hesap + Harita › Veri şeridi | Harita › Veri | koordinat *(yeni)* |
| Nokta grubu | `pointGroup` | Hesap | Giriş › Çizim (açılan menü) · Harita › Veri | nokta-grubu *(yeni)* |
| Yol | `roadMenu` | Hesap + Hesap › Tasarım şeridi | Giriş › Yapı (açılan menü) · Giriş › Metraj (açılan menü) · Yol › Tasarım · Metraj ve hakediş › Metraj | yol *(yeni)* |
| Altyapı ekranı | `utilityView` | Hesap + Hesap › Tasarım şeridi | Giriş › Yapı (açılan menü) · Giriş › Metraj (açılan menü) · Altyapı › Şebeke · Metraj ve hakediş › Metraj | altyapi *(yeni)* |
| Temel kazısı | `pit` | Hesap + Hesap › Toprak işi şeridi | Giriş › Yapı · Giriş › Metraj (açılan menü) · Arazi › Toprak işi · Yapı › Toprak işi · Metraj ve hakediş › Metraj | kazi |
| Arazi düzenleme | `grading` | Hesap + Hesap › Toprak işi şeridi | Giriş › Yapı (açılan menü) · Giriş › Metraj (açılan menü) · Arazi › Toprak işi · Yapı › Toprak işi · Metraj ve hakediş › Metraj | platform |
| Arazi | `terrain` | Modüller + Modüller › Modüller şeridi | Arazi › Arazi modeli | arazi *(yeni)* |
| Ölçü | `survey` | Modüller + Harita › Veri şeridi, Modüller › Modüller şeridi | Harita › Ölçme | olcme *(yeni)* |
| Kadastro | `cadastre` | Modüller + Harita › Kadastro şeridi, Modüller › Modüller şeridi | Harita › Kadastro | kadastro *(yeni)* |
| Altyapı | `utility` | Modüller + Modüller › Modüller şeridi | Altyapı › Şebeke | boru-hesabi *(yeni)* |
| Kavşak | `junction` | Modüller + Modüller › Modüller şeridi | Giriş › Yapı (açılan menü) · Yol › Tasarım | kavsak *(yeni)* |
| Pafta | `plot` | Modüller + Pafta › Pafta şeridi | Pafta › Pafta seti | plan-ciktisi *(yeni)* |
| Pafta ekle | `sheetNew` | Modüller › ▸
Pafta seti + Pafta › Pafta şeridi | Görünüm başlığı · Pafta › Pafta seti | pafta-ekle *(yeni)* |
| Paftayı yeniden adlandır… | `sheetRename` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti (açılan menü) | adlandir *(yeni)* |
| Paftayı kopyala | `sheetCopy` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti · Pafta › Pafta seti (açılan menü) | pafta-kopyala *(yeni)* |
| Paftayı sola al | `sheetLeft` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti (açılan menü) | pafta-sola *(yeni)* |
| Paftayı sağa al | `sheetRight` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti (açılan menü) | pafta-saga *(yeni)* |
| Paftayı sil… | `sheetRemove` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti · Pafta › Pafta seti (açılan menü) | pafta-sil *(yeni)* |
| Bölümleme paftaları… | `sheetTiles` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti | sayfalara-bol *(yeni)* |
| Yol boyunca paftalar… | `sheetAlong` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Yol › Kesit · Pafta › Pafta seti | yol-boyunca *(yeni)* |
| İçindekiler | `sheetContents` | Modüller › ▸
Pafta seti + Pafta › Pafta seti şeridi | Pafta › Pafta seti | icindekiler *(yeni)* |
| Kesit şablonu | `template` | Modüller + Pafta › Pafta şeridi | Giriş › Yapı (açılan menü) · Yapı › Kesit · Yol › Kesit · Pafta › Çıktı | kesit-sablonu *(yeni)* |
| Eklentiler… | `extensions` | Modüller | Dosya (açılan menü) · Görünüm › Program | eklentiler *(yeni)* |
| Kısayollar… | `helpShortcuts` | Yardım | Dosya (açılan menü) | listele *(yeni)* |
| Hakkında | `helpAbout` | Yardım | Dosya (açılan menü) | proje |

## Menüde durmayanlar (172)

| Komut | Kimlik | Eski yer | Yeni yer | Simge |
|---|---|---|---|---|
| Dönüştür | `editTransform` | Giriş › KOORDİNAT şeridi | Giriş › Değiştir (açılan menü) · Harita › Veri | donusum *(yeni)* |
| Aplikasyon | `editStakeout` | Giriş › KOORDİNAT şeridi | Harita › Ölçme | aplikasyon *(yeni)* |
| Kaydır | `pan` | yalnız komut satırı ve Ctrl+K | Görünüm › Yakınlaştırma | kaydir *(yeni)* |
| Üstten bak | `solidView_top` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış | bakis *(yeni)* |
| Kuzeyden bak | `solidView_north` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış | bakis *(yeni)* |
| Doğudan bak | `solidView_east` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış | bakis *(yeni)* |
| Güneyden bak | `solidView_south` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış | bakis *(yeni)* |
| Batıdan bak | `solidView_west` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış | bakis *(yeni)* |
| Kuzeydoğudan izometrik | `solidView_northEast` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış (açılan menü) | bakis *(yeni)* |
| Güneydoğudan izometrik | `solidView_southEast` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış (açılan menü) | bakis *(yeni)* |
| Güneybatıdan izometrik | `solidView_southWest` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış (açılan menü) | bakis *(yeni)* |
| Kuzeybatıdan izometrik | `solidView_northWest` | yalnız komut satırı ve Ctrl+K | Arazi › 3B bakış (açılan menü) | bakis *(yeni)* |
| Alan yaz | `quickArea` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | parsel-alani *(yeni)* |
| Seçilen alanı kübaj sınırı yap | `quickVolume` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | kazi-dolgu |
| Kenar uzunlukları | `editLabelLengths` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | kenar-olculeri *(yeni)* |
| Parseli böl | `quickSplit` | yalnız komut satırı ve Ctrl+K | Harita › Kadastro | bol *(yeni)* |
| Katmanı geçerli yap | `layerCurrent` | yalnız komut satırı ve Ctrl+K | Giriş › Katman ve özellik (açılan menü) | gecerli-yap |
| Katmanı yeniden adlandır… | `layerRename` | yalnız komut satırı ve Ctrl+K | Giriş › Katman ve özellik (açılan menü) | adlandir *(yeni)* |
| Katmanı birleştir… | `layerMerge` | yalnız komut satırı ve Ctrl+K | Giriş › Katman ve özellik (açılan menü) | birlestir *(yeni)* |
| Bitir | `commandFinish` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Son girdiyi geri al | `commandBack` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| İptal | `commandCancel` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yay | `option:arc` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kapat | `option:close` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Geri al | `option:undo` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kopya | `option:copy` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Önceki | `option:previous` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Son çizilen | `option:last` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yarıçap | `option:radius` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Çap | `option:diameter` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: İki nokta | `option:two` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Üç nokta | `option:three` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Teğet-teğet-yarıçap | `option:tangents` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Merkez | `option:center` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yarıçap ile | `option:bulge` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Teğet devam | `option:tangent` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Döndürülmüş | `option:turned` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yuvarlak köşe | `option:round` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Pahlı köşe | `option:bevel` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Dıştan teğet | `option:outer` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kontrol noktalı | `option:control` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Dikdörtgen | `option:boxed` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Çokgen | `option:corners` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Serbest | `option:free` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Nesneden | `option:object` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yatay | `option:horizontal` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Düşey | `option:vertical` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Noktadan geçen | `option:through` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kaynağı sil | `option:erase` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Geçerli katmana | `option:current` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Referans | `option:reference` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Ölçekle | `option:resize` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Dizi olarak | `option:series` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Satır ve sütun | `option:rows` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kutupsal | `option:polar` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yol boyunca | `option:along` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Otomatik | `option:smart` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Hizalı | `option:aligned` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ölçü seçeneği: Döndürülmüş | `option:rotated` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Açı | `option:angular` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Yay boyu | `option:arcLength` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ölçü seçeneği: Yarıçap | `option:radial` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ölçü seçeneği: Çap | `option:diametral` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Koordinat | `option:ordinate` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Taban çizgisi | `option:baseline` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Zincir | `option:chain` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kol sil | `option:dropLeg` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Ekle | `option:plus` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Çıkar | `option:minus` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: İki doğru | `option:lines` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kot | `option:level` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Eğim oku | `option:slope` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Nirengi | `option:station` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Aynala | `option:flip` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Dönüşü göster | `option:aimed` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Katman geçerliye göre | `option:relative` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Nesneye bağla | `option:tie` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Ters çevir | `option:reverse` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Düzleştir | `option:decurve` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kalınlık ver | `option:width` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Çift köşeleri sil | `option:clean` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Aç | `option:open` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Birleştir | `option:join` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Başlangıç noktası | `option:origin` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Uzat | `option:toExtend` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçenek: Kırp | `option:toTrim` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçim modu: Yeni | `pick:new` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçim modu: Ekle | `pick:add` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçim modu: Çıkar | `pick:remove` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçim modu: Tersine çevir | `pick:toggle` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Uç | `snap:end` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Orta | `snap:mid` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Merkez | `snap:center` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Nokta | `snap:node` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Çeyrek | `snap:quadrant` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Kesişim | `snap:intersection` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Dik | `snap:perpendicular` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: En yakın | `snap:nearest` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Teğet | `snap:tangent` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Görünen kesişim | `snap:apparent` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Ekleme noktası | `snap:insertion` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Ağırlık merkezi | `snap:centroid` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Parsel köşesi | `snap:corner` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Eksende km | `snap:station` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Yüzey kotu | `snap:surface` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Uzantı | `snap:extension` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tek seferlik yakalama: Paralel | `snap:parallel` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Köşeyi taşı | `grip_move` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | tasi *(yeni)* |
| Bu kenara köşe ekle | `grip_add` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | kose-ekle *(yeni)* |
| Köşeyi sil | `grip_delete` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | sil *(yeni)* |
| Yaya çevir | `grip_arc` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | yay |
| Düz çizgiye çevir | `grip_line` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | cizgi *(yeni)* |
| Seçimi daralt: Çizgi | `narrow:Line` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Poligon | `narrow:Polygon` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Polyline | `narrow:LwPolyline` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Polyline (3B/ağ) | `narrow:Polyline` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Daire | `narrow:Circle` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Yay | `narrow:Arc` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Nokta | `narrow:Point` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Yazı | `narrow:Text` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Paragraf yazı | `narrow:MText` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Blok | `narrow:Insert` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Tarama | `narrow:Hatch` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Eğri | `narrow:Spline` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Elips | `narrow:Ellipse` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Yardımcı çizgi | `narrow:Ray` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Ölçü | `narrow:Dimension` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Kılavuz | `narrow:Leader` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Dolu üçgen/dörtgen | `narrow:Solid` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Öznitelik | `narrow:Attrib` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Kalın çizgi | `narrow:Trace` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: 3B yüz | `narrow:Face3d` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Gömülü nesne | `narrow:Ole2Frame` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçimi daralt: Öteki | `narrow:Other` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Komut geçmişi | `commandHistory` | yalnız komut satırı ve Ctrl+K | Görünüm › Kipler | gecmis *(yeni)* |
| Tema | `setting:theme` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Dil | `setting:language` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| İmleç kolu | `setting:cursor` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| İmleç rozeti | `setting:badge` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Kilitli katman opaklığı | `setting:fade` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Kapatılan katman hesaptaysa | `setting:hiddenLayer` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Yakınlaştırma adımı | `setting:zoomStep` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Yumuşak geçiş | `setting:animate` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ekran ölçüsü | `setting:pxmm` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Coğrafi kuzey | `setting:trueNorth` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Bağlı pencereler | `setting:follow` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Kısa sağ tık Enter olsun | `setting:quickRight` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Harita | `setting:map` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Uydu adresi | `setting:satellite` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Haritayı paftaya bas | `setting:mapPlot` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Seçim kutusu | `setting:pickBox` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tıklama yeni seçim başlatsın | `setting:clickNew` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Üst üste nesnede liste aç | `setting:pickList` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Dolgunun içinden seç | `setting:pickFill` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Parseli içinden seç | `setting:pickInside` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Tutamaç sınırı | `setting:gripLimit` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ortak köşe birlikte taşınsın | `setting:shared` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Yakalama kutusu | `setting:snapReach` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Yakalama önceliği | `setting:snapOrder` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| İki adımlı yakalama | `setting:tentative` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Kutupsal izleme adımı | `setting:polarStep` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Uzunluk birimi | `setting:units_length` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Alan birimi | `setting:units_area` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Hacim birimi | `setting:units_volume` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Ondalık basamak | `setting:unitDigits` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Hassasiyet | `setting:digits` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Açı birimi | `setting:angle` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Açının yönü | `setting:angleWay` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Yedek aralığı | `setting:backup` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Saklanan yedek | `setting:backupKeep` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Günlükteki ad | `setting:who` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |
| Kritik ayar bildirimi | `setting:watch` | yalnız komut satırı ve Ctrl+K | komut satırı, Ctrl+K | – |

## Komut olmayan düğmeler

| Düğme | Eski yer | Yeni yer |
|---|---|---|
| Kaydet, geri al, yinele, aç, yazdır | menü | Başlık (sabit düğmeler) |
| Açık çizimlerin sekmeleri, kapatma düğmesi | Başlık | Başlık |
| Görev veya komut ara | Başlık | Başlık |
| Kullanıcının hızlı erişim çubuğu | Başlık | Başlık, sabit düğmelerin yanı |
| Geçerli katman kutusu, yeni katman | Şerit | Giriş › Katman ve özellik |
| Seçimin katmanı | Şerit (kutunun yanı) | Giriş › Katman ve özellik › Geçerli yap |
| Seçimin rengi, çizgi tipi, kalınlığı | Özellikler paneli | Özellikler paneli ve Giriş › Katman ve özellik kutuları |
| Proje ağacı: yüzeyler, hesaplar, yol, kümeler, nokta grupları, koordinat sistemi | Gezgin | Proje paneli; Arazi, Kazı ve dolgu, Yol, Altyapı, Nokta grupları, Kümeler, Koordinat sistemi |
| Katman görünürlüğü, tümünü aç, tümünü kapat, yönet | Gezgin › Katmanlar | Proje panelinin altındaki Katmanlar bölmesi; kilit, süzgeç ve yeni katman eklendi |
| Görevler (nokta al, parsel alanı, kübaj…) | Gezgin’in altı | Proje panelinin “+” menüsü; her biri şeritte de var |
| Model, paftalar, pafta ekle, 3B | Çizimin altı | Görünüm başlığı |
| Yakalama, orto, kutupsal, ızgara, izleme | Durum çubuğu | Durum çubuğu; dinamik giriş ve kalınlık eklendi |
| Yakalama türleri, seçim ve çit kipi, geçerli katman, ölçek, koordinat sistemi, birimler | Durum çubuğu | Durum çubuğu |
