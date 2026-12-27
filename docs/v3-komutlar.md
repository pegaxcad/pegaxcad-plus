# Komutların yeri, sürüm 0.3

Tablo programdan üretilir: `YAZ=1 npm run test:gorunum`. Aynı test, yeri olmayan komut bulursa ya da tablo eskimişse kalır. Bütün komutlar ayrıca Ctrl+K ve komut satırından çalışır. “(açılan menü)” düğmenin ya da grup adının okudur.

## 0.1 sürümünden gelenler (408)

| Komut | Kimlik | Yeri |
|---|---|---|
| Yeni | `new` | Dosya sekmeleri · Dosya (açılan menü) |
| Aç… | `open` | Başlık · Dosya (açılan menü) |
| Projeyi kaydet | `projectSave` | Başlık · Dosya (açılan menü) |
| Projeyi farklı adla kaydet… | `projectSaveAs` | Dosya (açılan menü) |
| Proje şablonu ve paketler… | `packages` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Çizimi farklı kaydet… | `save` | Dosya (açılan menü) · Çizim › Çıktı › Dışa aktar · Harita › Çıktı › Dışa aktar · Harita › Yüzey: bütün katmanlar › Çıktı (açılan menü) · Harita › Yol › Çıktı (açılan menü) · Harita › Kazı › Çıktı (açılan menü) |
| Yazdır… | `print` | Başlık · Dosya (açılan menü) · Çizim › Çıktı › Çıktı · Harita › Çıktı › Çıktı |
| Toplu çıktı… | `printAll` | Dosya (açılan menü) · Çizim › Çıktı › Çıktı · Harita › Çıktı › Çıktı |
| Toplu çıktıyı durdur | `printStop` | Dosya (açılan menü) · Çizim › Çıktı › Çıktı · Harita › Çıktı › Çıktı |
| Referanslar | `refs` | Dosya (açılan menü) · Çizim › Ekle › Referanslar · Harita › Ekle › Referanslar |
| Referans ekle… | `refAttach` | Dosya (açılan menü) · Çizim › Ekle › Referanslar · Harita › Ekle › Referanslar |
| Referansları yeniden yükle | `refReloadAll` | Dosya (açılan menü) · Çizim › Ekle › Referanslar · Harita › Ekle › Referanslar |
| Revizyon karşılaştırma | `compare` | Dosya (açılan menü) · Çizim › Yönet › Karşılaştırma · Harita › Analiz › Karşılaştırma |
| Dosyayı denetle… | `fileCheck` | Dosya (açılan menü) · Çizim › Yönet › Dosya bakımı · Harita › Yönet › Dosya bakımı |
| Yedekler… | `backups` | Dosya (açılan menü) · Çizim › Yönet › Dosya bakımı · Harita › Yönet › Dosya bakımı |
| Sonraki sekme | `tabNext` | Dosya (açılan menü) |
| Önceki sekme | `tabPrevious` | Dosya (açılan menü) |
| Sekmeyi kapat | `tabClose` | Dosya (açılan menü) |
| Geri al | `editUndo` | Başlık |
| Yinele | `editRedo` | Başlık |
| İşlem geçmişi… | `historyOpen` | Çizim › Yönet › Geçmiş · Harita › Yönet › Geçmiş |
| İşlem günlüğü… | `journal` | Çizim › Yönet › Geçmiş · Harita › Yönet › Geçmiş |
| Panoya kopyala | `clipCopy` | Çizim › Giriş › Pano · Harita › Giriş › Pano |
| Kes | `clipCut` | Çizim › Giriş › Pano · Harita › Giriş › Pano |
| Panodan yapıştır | `editPaste` | Çizim › Giriş › Pano · Harita › Giriş › Pano |
| Seç | `editSelect` | Çizim › Giriş › Seç · Harita › Giriş › Seç |
| Önceki seçim | `selectBack` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Sorguyla seç… | `selectQuery` | Çizim › Giriş › Seç · Harita › Giriş › Seç |
| Benzerini seç | `selectSimilar` | Çizim › Giriş › Seç · Çizim › Giriş › Araçlar · Harita › Giriş › Seç |
| Benzerini seç: ölçütler… | `similarChoose` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Grupla… | `groupMake` | Çizim › Giriş › Araçlar · Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Grubu çöz | `groupBreak` | Çizim › Giriş › Seç (açılan menü) · Çizim › Giriş › Araçlar (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Dikdörtgen çit | `editFenceRect` | Çizim › Giriş › Seç · Harita › Giriş › Seç |
| Çokgen çit | `editFencePolygon` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Daire çit | `editFenceCircle` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çizgi çit | `editFenceLine` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Nesneden çit | `editFenceObject` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çitin aldıklarını kopyala | `editFenceCopy` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çitin aldıklarını taşı | `editFenceMove` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çitin aldıklarını sil | `fenceDelete` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çitin aldıklarını dışa aktar… | `fenceExport` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çitin aldıklarını seç | `fenceSelect` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çiti kaydet… | `fenceSave` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Çiti kaldır | `fenceClear` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Tümünü seç | `selectAll` | Çizim › Giriş › Seç (açılan menü) · Harita › Giriş › Seç (açılan menü) |
| Sil | `editDelete` | Çizim › Giriş › Değiştir · Harita › Giriş › Pano · Harita › Değiştir › Biçim · Harita › Nokta: 3 seçili › Pano · Harita › Parsel (alan seçilince) |
| Makro kaydet | `macroRecord` | Çizim › Yönet › Makrolar · Harita › Yönet › Makrolar |
| Görev veya komut ara | `search` | Başlık · Dosya (açılan menü) |
| Tümünü göster | `zoomAll` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Pencereyle yakınlaştır | `zoomWindow` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Seçilene yakınlaştır | `zoomSelected` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma · Harita › Parsel (alan seçilince) |
| Önceki görünüm | `zoomPrevious` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Sonraki görünüm | `zoomNext` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Ölçeğe göre yakınlaştır | `zoomScale` | Çizim › Görünüm › Yakınlaştırma (açılan menü) · Harita › Görünüm › Yakınlaştırma (açılan menü) |
| Görünümü döndür… | `viewTurn` | Çizim › Görünüm › Yakınlaştırma (açılan menü) · Harita › Görünüm › Yakınlaştırma (açılan menü) |
| Kuzey yukarı | `viewNorth` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Görünümü kaydet… | `viewSave` | Çizim › Görünüm › Kayıtlı görünümler · Harita › Görünüm › Kayıtlı görünümler |
| Görünümleri düzenle… | `viewsManage` | Çizim › Görünüm › Kayıtlı görünümler · Harita › Görünüm › Kayıtlı görünümler |
| Tek pencere | `panes_1` | Çizim › Görünüm › Pencereler · Harita › Görünüm › Pencereler |
| İki pencere | `panes_2` | Çizim › Görünüm › Pencereler · Harita › Görünüm › Pencereler |
| Üç pencere | `panes_3` | Çizim › Görünüm › Pencereler · Harita › Görünüm › Pencereler |
| Dört pencere | `panes_4` | Çizim › Görünüm › Pencereler (açılan menü) · Harita › Görünüm › Pencereler (açılan menü) |
| Çizgi kalınlığı | `show_weights` | Durum çubuğu · Çizim › Görünüm › Etiket ve kalınlık · Harita › Görünüm › Etiket ve kalınlık |
| Dolgular | `show_fills` | Çizim › Görünüm › Gösterim · Harita › Görünüm › Gösterim |
| Yazılar | `show_texts` | Çizim › Görünüm › Gösterim · Harita › Görünüm › Gösterim |
| Nokta numaraları | `show_numbers` | Çizim › Görünüm › Gösterim · Harita › Görünüm › Gösterim |
| Kot etiketleri | `show_heights` | Çizim › Görünüm › Gösterim · Harita › Analiz › Arazi · Harita › Görünüm › Gösterim |
| Yalnız seçileni göster | `veilOnly` | Çizim › Giriş › Katman ve özellik (açılan menü) · Çizim › Görünüm › Yalıtma · Harita › Giriş › Katman ve özellik (açılan menü) · Harita › Görünüm › Yalıtma · Harita › Parsel (alan seçilince) |
| Seçileni gizle | `veilHide` | Çizim › Giriş › Katman ve özellik (açılan menü) · Çizim › Görünüm › Yalıtma · Harita › Giriş › Katman ve özellik (açılan menü) · Harita › Görünüm › Yalıtma |
| Hepsini göster | `veilEnd` | Çizim › Giriş › Katman ve özellik (açılan menü) · Çizim › Görünüm › Yalıtma · Harita › Giriş › Katman ve özellik (açılan menü) · Harita › Görünüm › Yalıtma |
| Öne getir | `orderFront` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Çizim sırası |
| Arkaya gönder | `orderBack` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Çizim sırası |
| Nesnenin üstüne | `editAbove` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Çizim sırası |
| Taramaları arkaya | `orderHatches` | Çizim › Giriş › Çizim (açılan menü) · Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Çizim (açılan menü) · Harita › Değiştir › Çizim sırası |
| Yazıları öne | `orderTexts` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Çizim sırası |
| Harita kapalı | `mapNone` | Çizim › Görünüm › Arka plan · Harita › Görünüm › Arka plan |
| Sokak haritası | `mapStreet` | Çizim › Görünüm › Arka plan · Harita › Görünüm › Arka plan |
| Uydu görüntüsü | `mapSatellite` | Çizim › Görünüm › Arka plan · Harita › Görünüm › Arka plan |
| Katmanlar | `layers` | Çizim › Giriş › Katman ve özellik · Harita › Giriş › Katman ve özellik |
| Seçili nesnenin katmanını geçerli yap | `layerOfSelection` | Çizim › Giriş › Katman ve özellik · Harita › Giriş › Katman ve özellik |
| Katmanı yalıt | `layerIsolate` | Çizim › Giriş › Katman ve özellik · Harita › Giriş › Katman ve özellik |
| Katmanı yalıt, ötekileri soldur | `layerIsolateFade` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Katman yalıtmasını bitir | `layerIsolateEnd` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Katman durumunu kaydet… | `layerStateSave` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Standarda uymayan katmanları göster | `standardShow` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Katmanları standarda uydur | `standardFix` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Standarda uymayan nesneleri seç | `standardSelect` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| 3B görünüm | `solid` | Çizim › Görünüm › 3B bakış · Harita › Görünüm › 3B bakış · Harita › Yüzey: bütün katmanlar › Hesap · Harita › Yol › Çıktı · Harita › Kazı › Çıktı |
| Yakalama | `modeSnap` | Durum çubuğu · Çizim › Görünüm › İmleç · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › İmleç · Harita › Görünüm › Kipler (açılan menü) |
| İzleme | `modeTrack` | Durum çubuğu · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Kipler (açılan menü) |
| Grup seçimi | `modeGroups` | Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Kipler (açılan menü) |
| Izgarayı göster | `modeMesh` | Çizim › Görünüm › Gösterim · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Gösterim · Harita › Görünüm › Kipler (açılan menü) |
| Orto | `modeOrtho` | Durum çubuğu · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Kipler (açılan menü) |
| Izgara | `modeGrid` | Durum çubuğu · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Kipler (açılan menü) |
| Kutupsal | `modePolar` | Durum çubuğu · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › Kipler (açılan menü) |
| İmleç yanında istem | `modeTip` | Durum çubuğu · Çizim › Görünüm › İmleç · Çizim › Görünüm › Kipler (açılan menü) · Harita › Görünüm › İmleç · Harita › Görünüm › Kipler (açılan menü) |
| Ekseni kenara hizala | `axis_align` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Ekseni imlece taşı | `axis_move` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Ekseni kaldır | `axis_clear` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Panel: Proje gezgini | `panel:explorer` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Giriş › Paletler · Harita › Yönet › Çalışma alanları (açılan menü) |
| Panel: Özellikler | `panel:side` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Giriş › Paletler · Harita › Yönet › Çalışma alanları (açılan menü) |
| Panel: Komut satırı | `panel:command` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Proje gezgini: ayrı pencere | `window:explorer` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Arazi: ayrı pencere | `window:terrain` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Modül: ayrı pencere | `window:tool` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Özellikler: ayrı pencere | `window:side` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Komut satırı: ayrı pencere | `window:command` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Düzeni sıfırla | `layoutReset` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Harita düzeni | `workMap` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Kübaj düzeni | `workVolume` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Yol düzeni | `workRoad` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Altyapı düzeni | `workUtility` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Çalışma alanını kaydet… | `workspaceSave` | Çizim › Yönet › Çalışma alanları · Harita › Yönet › Çalışma alanları |
| Ayarlar… | `settings` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Arayüzü düzenle… | `customize` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Ayarları dosyaya kaydet… | `settingsExport` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Ayarları dosyadan al… | `settingsImport` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Çizgi | `editSegment` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Polyline | `editLine` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Poligon | `editPolygon` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Dikdörtgen | `editRect` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Düzgün çokgen | `editRegular` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Daire | `editCircle` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Yay | `editArc` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Eğri (spline) | `editSpline` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Elips | `editEllipse` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Revizyon bulutu | `editCloud` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Nokta | `editPoint` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim · Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Nokta |
| Tarama | `editHatch` | Çizim › Giriş › Çizim · Harita › Giriş › Çizim |
| Yardımcı doğru | `editXline` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Işın | `editRay` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Çizim (açılan menü) |
| Yazı | `editText` | Çizim › Giriş › Açıklama · Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Çok satırlı yazı | `editMtext` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Akıllı ölçü | `editDim` | Çizim › Giriş › Açıklama · Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Ölçü: Yatay | `dim:horizontal` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Düşey | `dim:vertical` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Hizalı | `dim:aligned` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Döndürülmüş | `dim:rotated` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Açı | `dim:angular` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Yay boyu | `dim:arcLength` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Yarıçap | `dim:radial` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Çap | `dim:diametral` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Koordinat | `dim:ordinate` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Taban çizgisi | `dim:baseline` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Ölçü: Zincir | `dim:chain` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Bütün kenarları ölç | `dimEdges` | Çizim › Giriş › Açıklama · Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| İşaret çizgisi | `editLeader` | Çizim › Giriş › Açıklama · Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Kol ekle | `editLeg` | Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Akıllı sembol | `editSymbol` | Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı · Harita › Analiz › Arazi |
| Tablo | `editTable` | Çizim › Giriş › Açıklama · Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Tüm alanlara alan yaz | `labelAreas` | Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket · Harita › Analiz › Kadastro |
| Tüm noktalara kot yaz | `labelLevels` | Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Toplu etiket… | `labelAll` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Çakışmaları gider | `declutter` | Çizim › Açıklama › Ölçü ve etiket · Harita › Açıklama › Ölçü ve etiket |
| Kâğıt boylu yap… | `paperOn` | Çizim › Açıklama › Yazı (açılan menü) · Harita › Açıklama › Yazı (açılan menü) |
| Kâğıt boyunu kaldır | `paperOff` | Çizim › Açıklama › Yazı (açılan menü) · Harita › Açıklama › Yazı (açılan menü) |
| Çizimin ölçeği… | `drawingScale` | Çizim › Açıklama › Yazı (açılan menü) · Harita › Açıklama › Yazı (açılan menü) |
| Bul ve değiştir… | `textFind` | Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Yazım denetimi… | `textSpell` | Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Yazı, ölçü ve etiket stilleri… | `styles` | Çizim › Giriş › Açıklama (açılan menü) · Çizim › Açıklama › Yazı · Harita › Açıklama › Yazı |
| Bağı kopanları seç | `notesBroken` | Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Yeniden bağla | `noteReconnect` | Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Bloklar ve semboller | `blocks` | Çizim › Giriş › Blok · Çizim › Giriş › Blok (açılan menü) · Çizim › Ekle › Blok · Çizim › Ekle › Blok (açılan menü) · Harita › Ekle › Blok · Harita › Ekle › Blok (açılan menü) |
| Blok ekle | `editInsert` | Çizim › Giriş › Blok · Çizim › Ekle › Blok · Harita › Ekle › Blok |
| Blok tanımla | `editDefine` | Çizim › Giriş › Blok · Çizim › Ekle › Blok · Harita › Ekle › Blok |
| Öznitelik | `editAttribute` | Çizim › Giriş › Blok · Çizim › Ekle › Blok · Harita › Ekle › Blok |
| Bloğu yerinde düzenle | `blockOpen` | Çizim › Giriş › Blok (açılan menü) · Çizim › Ekle › Blok (açılan menü) · Harita › Ekle › Blok (açılan menü) |
| Bloğu kaydet ve kapat | `blockClose` | Çizim › Ekle › Blok (açılan menü) · Harita › Ekle › Blok (açılan menü) |
| Blok değişikliğinden vazgeç | `blockDiscard` | Çizim › Ekle › Blok (açılan menü) · Harita › Ekle › Blok (açılan menü) |
| Nesneye bağla | `editPin` | Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Bağını çöz | `noteUnpin` | Çizim › Açıklama › Ölçü ve etiket (açılan menü) · Harita › Açıklama › Ölçü ve etiket (açılan menü) |
| Öznitelik tablosu | `attributeTable` | Çizim › Ekle › Blok (açılan menü) · Harita › Ekle › Blok (açılan menü) |
| Taşı | `editMove` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Taşıma · Harita › Nokta: 3 seçili › Pano · Harita › Parsel (alan seçilince) |
| Kopyala | `editCopy` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Taşıma · Harita › Nokta: 3 seçili › Pano · Harita › Parsel (alan seçilince) |
| Döndür | `editRotate` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Taşıma · Harita › Nokta: 3 seçili › Koordinat (açılan menü) · Harita › Parsel (alan seçilince) |
| Ölçekle | `editScale` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Taşıma · Harita › Nokta: 3 seçili › Koordinat (açılan menü) |
| Aynala | `editMirror` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Taşıma |
| Esnet | `editStretch` | Çizim › Giriş › Değiştir · Harita › Değiştir › Taşıma |
| Hizala | `editAlign` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Taşıma |
| Dizi | `editArray` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Taşıma |
| Özellik eşle | `editMatch` | Çizim › Giriş › Katman ve özellik · Harita › Giriş › Katman ve özellik |
| Ofset | `editOffset` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Biçim · Harita › Parsel (alan seçilince) |
| Paralel taşı | `editParallel` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Taşıma |
| Uzat | `editExtend` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Kırp | `editTrim` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir · Harita › Değiştir › Biçim |
| Köşede birleştir | `editCorner` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Köşe yuvarla | `editFillet` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Pah | `editChamfer` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Böl | `editSplit` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Kır | `editBreak` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Köşe ekle | `editAddVertex` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Çoklu çizgi düzenle | `editPline` | Çizim › Giriş › Çizim (açılan menü) · Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Çizim (açılan menü) · Harita › Değiştir › Biçim |
| Patlat | `editExplode` | Çizim › Giriş › Değiştir · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Birleştir | `editJoin` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim |
| Diziyi çöz | `arrayBreak` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Taşıma (açılan menü) |
| Kilitle | `editLock` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim (açılan menü) |
| Kilidi aç | `editUnlock` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Değiştir › Biçim (açılan menü) |
| Çizim temizliği… | `cleanDrawing` | Çizim › Giriş › Değiştir (açılan menü) · Çizim › Yönet › Dosya bakımı · Harita › Değiştir › Biçim (açılan menü) · Harita › Yönet › Dosya bakımı |
| Mesafe | `editMeasure` | Çizim › Giriş › Araçlar · Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Alan | `editArea` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Semt | `editAzimuth` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Açı ölç | `editAngle` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Hızlı ölç | `editAround` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Koordinat oku | `editIdentify` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Hesap makinesi | `calculator` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Listele | `editList` | Çizim › Yönet › Ölç · Harita › Ölçü › Ölç |
| Nokta / GNSS içe aktar | `taskImport` | Çizim › Giriş › Çizim (açılan menü) · Çizim › Ekle › Veri · Harita › Giriş › Zemin verisi · Harita › Giriş › Çizim (açılan menü) · Harita › Ekle › Veri · Harita › Ölçü › Veri · Harita › Nokta: 3 seçili › Nokta |
| Parsel alanı hesapla | `taskArea` | Harita › Analiz › Kadastro · Harita › Ölçü › Kadastro |
| Kübaj hesapla | `taskVolume` | Harita › Giriş › Kesit görünümleri · Harita › Analiz › Kübaj · Harita › Yüzey: bütün katmanlar › Hesap |
| Dışa aktar | `taskExport` | Dosya (açılan menü) · Çizim › Yönet › Karşılaştırma · Çizim › Çıktı › Dışa aktar · Harita › Analiz › Karşılaştırma · Harita › Çıktı › Dışa aktar · Harita › Yüzey: bütün katmanlar › Çıktı (açılan menü) · Harita › Yol › Çıktı (açılan menü) · Harita › Kazı › Çıktı (açılan menü) · Harita › Nokta: 3 seçili › Nokta |
| Aplikasyon listesi | `stakeList` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Ölçü › Ölçme · Harita › Yol › Çıktı |
| Koordinat dönüşümü | `coords` | Çizim › Ekle › Veri · Harita › Giriş › Zemin verisi (açılan menü) · Harita › Ekle › Veri · Harita › Ölçü › Veri · Harita › Nokta: 3 seçili › Koordinat (açılan menü) |
| Nokta grubu | `pointGroup` | Çizim › Giriş › Çizim (açılan menü) · Harita › Giriş › Zemin verisi · Harita › Giriş › Zemin verisi (açılan menü) · Harita › Giriş › Çizim (açılan menü) · Harita › Ekle › Veri · Harita › Ölçü › Veri · Harita › Nokta: 3 seçili › Seç ve denetle |
| Yol | `roadMenu` | Harita › Giriş › Tasarım · Harita › Giriş › Tasarım (açılan menü) |
| Altyapı ekranı | `utilityView` | Harita › Giriş › Tasarım · Harita › Analiz › Kübaj |
| Temel kazısı | `pit` | Harita › Giriş › Tasarım (açılan menü) · Harita › Analiz › Kübaj |
| Arazi düzenleme | `grading` | Harita › Giriş › Tasarım (açılan menü) · Harita › Analiz › Kübaj |
| Arazi | `terrain` | Harita › Giriş › Zemin verisi |
| Ölçü | `survey` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Ölçü › Ölçme |
| Kadastro | `cadastre` | Harita › Giriş › Tasarım · Harita › Analiz › Kadastro · Harita › Ölçü › Kadastro · Harita › Parsel (alan seçilince) |
| Altyapı | `utility` | Harita › Giriş › Tasarım (açılan menü) |
| Kavşak | `junction` | Harita › Giriş › Tasarım · Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Kavşak |
| Pafta | `plot` | Çizim › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti |
| Pafta ekle | `sheetNew` | Durum çubuğu · Çizim › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti |
| Paftayı yeniden adlandır… | `sheetRename` | Çizim › Çıktı › Pafta seti (açılan menü) · Harita › Çıktı › Pafta seti (açılan menü) |
| Paftayı kopyala | `sheetCopy` | Çizim › Çıktı › Pafta seti · Çizim › Çıktı › Pafta seti (açılan menü) · Harita › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti (açılan menü) |
| Paftayı sola al | `sheetLeft` | Çizim › Çıktı › Pafta seti (açılan menü) · Harita › Çıktı › Pafta seti (açılan menü) |
| Paftayı sağa al | `sheetRight` | Çizim › Çıktı › Pafta seti (açılan menü) · Harita › Çıktı › Pafta seti (açılan menü) |
| Paftayı sil… | `sheetRemove` | Çizim › Çıktı › Pafta seti · Çizim › Çıktı › Pafta seti (açılan menü) · Harita › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti (açılan menü) |
| Bölümleme paftaları… | `sheetTiles` | Çizim › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti |
| Yol boyunca paftalar… | `sheetAlong` | Çizim › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti |
| İçindekiler | `sheetContents` | Çizim › Çıktı › Pafta seti · Harita › Çıktı › Pafta seti |
| Kesit şablonu | `template` | Çizim › Çıktı › Çıktı · Harita › Giriş › Tasarım (açılan menü) · Harita › Çıktı › Çıktı |
| Eklentiler… | `extensions` | Dosya (açılan menü) · Çizim › Yönet › Program · Harita › Yönet › Program |
| Kısayollar… | `helpShortcuts` | Dosya (açılan menü) |
| Hakkında | `helpAbout` | Dosya (açılan menü) |
| Dönüştür | `editTransform` | Çizim › Giriş › Değiştir (açılan menü) · Harita › Giriş › Zemin verisi (açılan menü) · Harita › Ekle › Veri · Harita › Değiştir › Biçim (açılan menü) · Harita › Ölçü › Veri · Harita › Nokta: 3 seçili › Koordinat |
| Aplikasyon | `editStakeout` | Harita › Ölçü › Ölçme |
| Kaydır | `pan` | Çizim › Görünüm › Yakınlaştırma · Harita › Görünüm › Yakınlaştırma |
| Üstten bak | `solidView_top` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Kuzeyden bak | `solidView_north` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Doğudan bak | `solidView_east` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Güneyden bak | `solidView_south` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Batıdan bak | `solidView_west` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Kuzeydoğudan izometrik | `solidView_northEast` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Güneydoğudan izometrik | `solidView_southEast` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Güneybatıdan izometrik | `solidView_southWest` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Kuzeybatıdan izometrik | `solidView_northWest` | Çizim › Görünüm › 3B bakış (açılan menü) · Harita › Görünüm › 3B bakış (açılan menü) |
| Alan yaz | `quickArea` | Harita › Parsel (alan seçilince) |
| Seçilen alanı kübaj sınırı yap | `quickVolume` | Harita › Parsel (alan seçilince) |
| Kenar uzunlukları | `editLabelLengths` | Harita › Parsel (alan seçilince) |
| Parseli böl | `quickSplit` | Harita › Analiz › Kadastro · Harita › Ölçü › Kadastro · Harita › Parsel (alan seçilince) |
| Katmanı geçerli yap | `layerCurrent` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Katmanı yeniden adlandır… | `layerRename` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Katmanı birleştir… | `layerMerge` | Çizim › Giriş › Katman ve özellik (açılan menü) · Harita › Giriş › Katman ve özellik (açılan menü) |
| Bitir | `commandFinish` | Süren komuta sağ tık |
| Son girdiyi geri al | `commandBack` | Süren komuta sağ tık |
| İptal | `commandCancel` | Süren komuta sağ tık |
| Seçenek: Yay | `option:arc` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kapat | `option:close` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Geri al | `option:undo` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kopya | `option:copy` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Önceki | `option:previous` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Son çizilen | `option:last` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yarıçap | `option:radius` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Çap | `option:diameter` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: İki nokta | `option:two` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Üç nokta | `option:three` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Teğet-teğet-yarıçap | `option:tangents` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Merkez | `option:center` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yarıçap ile | `option:bulge` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Teğet devam | `option:tangent` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Döndürülmüş | `option:turned` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yuvarlak köşe | `option:round` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Pahlı köşe | `option:bevel` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Dıştan teğet | `option:outer` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kontrol noktalı | `option:control` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Dikdörtgen | `option:boxed` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Çokgen | `option:corners` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Serbest | `option:free` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Nesneden | `option:object` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yatay | `option:horizontal` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Düşey | `option:vertical` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Noktadan geçen | `option:through` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kaynağı sil | `option:erase` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Geçerli katmana | `option:current` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Referans | `option:reference` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Ölçekle | `option:resize` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Dizi olarak | `option:series` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Satır ve sütun | `option:rows` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kutupsal | `option:polar` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yol boyunca | `option:along` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Otomatik | `option:smart` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Hizalı | `option:aligned` | Süren komutun seçeneği: komut satırı, sağ tık |
| Ölçü seçeneği: Döndürülmüş | `option:rotated` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Açı | `option:angular` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Yay boyu | `option:arcLength` | Süren komutun seçeneği: komut satırı, sağ tık |
| Ölçü seçeneği: Yarıçap | `option:radial` | Süren komutun seçeneği: komut satırı, sağ tık |
| Ölçü seçeneği: Çap | `option:diametral` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Koordinat | `option:ordinate` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Taban çizgisi | `option:baseline` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Zincir | `option:chain` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kol sil | `option:dropLeg` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Ekle | `option:plus` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Çıkar | `option:minus` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: İki doğru | `option:lines` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kot | `option:level` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Eğim oku | `option:slope` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Nirengi | `option:station` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Aynala | `option:flip` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Dönüşü göster | `option:aimed` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Katman geçerliye göre | `option:relative` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Nesneye bağla | `option:tie` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Ters çevir | `option:reverse` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Düzleştir | `option:decurve` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kalınlık ver | `option:width` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Çift köşeleri sil | `option:clean` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Aç | `option:open` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Birleştir | `option:join` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Başlangıç noktası | `option:origin` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Uzat | `option:toExtend` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçenek: Kırp | `option:toTrim` | Süren komutun seçeneği: komut satırı, sağ tık |
| Seçim modu: Yeni | `pick:new` | Seçim çubuğu |
| Seçim modu: Ekle | `pick:add` | Seçim çubuğu |
| Seçim modu: Çıkar | `pick:remove` | Seçim çubuğu |
| Seçim modu: Tersine çevir | `pick:toggle` | Seçim çubuğu |
| Tek seferlik yakalama: Uç | `snap:end` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Orta | `snap:mid` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Merkez | `snap:center` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Nokta | `snap:node` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Çeyrek | `snap:quadrant` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Kesişim | `snap:intersection` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Dik | `snap:perpendicular` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: En yakın | `snap:nearest` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Teğet | `snap:tangent` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Görünen kesişim | `snap:apparent` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Ekleme noktası | `snap:insertion` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Ağırlık merkezi | `snap:centroid` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Parsel köşesi | `snap:corner` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Eksende km | `snap:station` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Yüzey kotu | `snap:surface` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Uzantı | `snap:extension` | Durum çubuğu; Shift + sağ tık |
| Tek seferlik yakalama: Paralel | `snap:parallel` | Durum çubuğu; Shift + sağ tık |
| Köşeyi taşı | `grip_move` | Tutamağa sağ tık |
| Bu kenara köşe ekle | `grip_add` | Tutamağa sağ tık |
| Köşeyi sil | `grip_delete` | Tutamağa sağ tık |
| Yaya çevir | `grip_arc` | Tutamağa sağ tık |
| Düz çizgiye çevir | `grip_line` | Tutamağa sağ tık |
| Seçimi daralt: Çizgi | `narrow:Line` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Poligon | `narrow:Polygon` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Polyline | `narrow:LwPolyline` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Polyline (3B/ağ) | `narrow:Polyline` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Daire | `narrow:Circle` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Yay | `narrow:Arc` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Nokta | `narrow:Point` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Yazı | `narrow:Text` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Paragraf yazı | `narrow:MText` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Blok | `narrow:Insert` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Tarama | `narrow:Hatch` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Eğri | `narrow:Spline` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Elips | `narrow:Ellipse` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Yardımcı çizgi | `narrow:Ray` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Ölçü | `narrow:Dimension` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Kılavuz | `narrow:Leader` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Dolu üçgen/dörtgen | `narrow:Solid` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Öznitelik | `narrow:Attrib` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Kalın çizgi | `narrow:Trace` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: 3B yüz | `narrow:Face3d` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Gömülü nesne | `narrow:Ole2Frame` | Seçime sağ tık › Seçimi daralt |
| Seçimi daralt: Öteki | `narrow:Other` | Seçime sağ tık › Seçimi daralt |
| Komut geçmişi | `commandHistory` | Çizim › Yönet › Geçmiş · Harita › Yönet › Geçmiş |
| Tema | `setting:theme` | Yönet › Ayarlar |
| Dil | `setting:language` | Yönet › Ayarlar |
| İmleç kolu | `setting:cursor` | Yönet › Ayarlar |
| İmleç rozeti | `setting:badge` | Yönet › Ayarlar |
| Kilitli katman opaklığı | `setting:fade` | Yönet › Ayarlar |
| Kapatılan katman hesaptaysa | `setting:hiddenLayer` | Yönet › Ayarlar |
| Yakınlaştırma adımı | `setting:zoomStep` | Yönet › Ayarlar |
| Yumuşak geçiş | `setting:animate` | Yönet › Ayarlar |
| Ekran ölçüsü | `setting:pxmm` | Yönet › Ayarlar |
| Coğrafi kuzey | `setting:trueNorth` | Yönet › Ayarlar |
| Bağlı pencereler | `setting:follow` | Yönet › Ayarlar |
| Kısa sağ tık Enter olsun | `setting:quickRight` | Yönet › Ayarlar |
| Harita | `setting:map` | Yönet › Ayarlar |
| Uydu adresi | `setting:satellite` | Yönet › Ayarlar |
| Haritayı paftaya bas | `setting:mapPlot` | Yönet › Ayarlar |
| Seçim kutusu | `setting:pickBox` | Yönet › Ayarlar |
| Tıklama yeni seçim başlatsın | `setting:clickNew` | Yönet › Ayarlar |
| Üst üste nesnede liste aç | `setting:pickList` | Yönet › Ayarlar |
| Dolgunun içinden seç | `setting:pickFill` | Yönet › Ayarlar |
| Parseli içinden seç | `setting:pickInside` | Yönet › Ayarlar |
| Tutamaç sınırı | `setting:gripLimit` | Yönet › Ayarlar |
| Ortak köşe birlikte taşınsın | `setting:shared` | Yönet › Ayarlar |
| Yakalama kutusu | `setting:snapReach` | Yönet › Ayarlar |
| Yakalama önceliği | `setting:snapOrder` | Yönet › Ayarlar |
| İki adımlı yakalama | `setting:tentative` | Yönet › Ayarlar |
| Kutupsal izleme adımı | `setting:polarStep` | Yönet › Ayarlar |
| Uzunluk birimi | `setting:units_length` | Yönet › Ayarlar |
| Alan birimi | `setting:units_area` | Yönet › Ayarlar |
| Hacim birimi | `setting:units_volume` | Yönet › Ayarlar |
| Ondalık basamak | `setting:unitDigits` | Yönet › Ayarlar |
| Hassasiyet | `setting:digits` | Yönet › Ayarlar |
| Açı birimi | `setting:angle` | Yönet › Ayarlar |
| Açının yönü | `setting:angleWay` | Yönet › Ayarlar |
| Yedek aralığı | `setting:backup` | Yönet › Ayarlar |
| Saklanan yedek | `setting:backupKeep` | Yönet › Ayarlar |
| Günlükteki ad | `setting:who` | Yönet › Ayarlar |
| Kritik ayar bildirimi | `setting:watch` | Yönet › Ayarlar |

## 0.2 ve 0.3 sürümünde eklenenler (166)

| Komut | Kimlik | Yeri |
|---|---|---|
| Panel: Katmanlar | `panel:layers` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Giriş › Paletler · Harita › Yönet › Çalışma alanları (açılan menü) |
| Katmanlar: ayrı pencere | `window:layers` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Harita ve inşaat | `spaceSite` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Çizim | `spaceDraw` | Çizim › Yönet › Çalışma alanları (açılan menü) · Harita › Yönet › Çalışma alanları (açılan menü) |
| Yeni yüzey | `surfaceNew` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Yüzey: bütün katmanlar › Oluştur |
| Veri ekle | `surfaceAdd` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Yüzey: bütün katmanlar › Oluştur |
| Kırık hat ekle | `surfaceBreak` | Harita › Yüzey: bütün katmanlar › Oluştur |
| Eklenen kırık hatları sil | `surfaceBreakClear` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Dış sınır | `surfaceOuter` | Harita › Yüzey: bütün katmanlar › Oluştur |
| Dış sınırı kaldır | `surfaceOuterClear` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| En uzun kenar sınırı | `surfaceEdge` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Delik | `surfaceHole` | Harita › Yüzey: bütün katmanlar › Oluştur |
| Gizli bölge | `surfaceHide` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Delik ve gizli bölgeleri kaldır | `surfaceHoleClear` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Düz üçgenlere ara nokta | `surfaceFit` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Yüzeyi sil | `surfaceDelete` | Harita › Yüzey: bütün katmanlar › Oluştur (açılan menü) |
| Kenar çevir | `surfaceFlip` | Harita › Yüzey: bütün katmanlar › Üçgen düzelt |
| Üçgen ekle | `surfaceTriangleAdd` | Harita › Yüzey: bütün katmanlar › Üçgen düzelt |
| Üçgen sil | `surfaceTriangleRemove` | Harita › Yüzey: bütün katmanlar › Üçgen düzelt |
| Sadeleştir | `surfaceSimplify` | Harita › Yüzey: bütün katmanlar › Üçgen düzelt |
| Kot düzelt | `surfaceSetZ` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Nokta ekle | `surfacePointAdd` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Nokta sil | `surfacePointRemove` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Nokta taşı | `surfacePointMove` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Yükselt, alçalt | `surfaceRaise` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Kırık hat kotu | `surfaceGrade` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Yüzeyleri birleştir | `surfaceMerge` | Harita › Yüzey: bütün katmanlar › Nokta ve kot düzelt |
| Otomatik düzelt | `surfaceRepair` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Yüzey: bütün katmanlar › Denetim |
| Yüzeyi denetle | `surfaceCheck` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Yüzey: bütün katmanlar › Denetim |
| Şüpheli kotlar | `surfaceSuspect` | Harita › Yüzey: bütün katmanlar › Denetim (açılan menü) |
| Ölçüyle karşılaştır | `surfaceCompare` | Harita › Yüzey: bütün katmanlar › Denetim (açılan menü) |
| Yüzey düzeltmeleri | `surfaceEdits` | Harita › Yüzey: bütün katmanlar › Üçgen düzelt · Harita › Yüzey: bütün katmanlar › Denetim (açılan menü) |
| Eğri geçir | `surfaceContours` | Harita › Yüzey: bütün katmanlar › Eşyükselti |
| Yüzey görünümü | `surfaceStyle` | Harita › Yüzey: bütün katmanlar › Eşyükselti · Harita › Yüzey: bütün katmanlar › Eşyükselti (açılan menü) |
| Yarım eğri | `surfaceHalf` | Harita › Yüzey: bütün katmanlar › Eşyükselti (açılan menü) |
| Eğri kotu yaz | `surfaceLabels` | Harita › Yüzey: bütün katmanlar › Eşyükselti |
| Yumuşat | `surfaceSmooth` | Harita › Yüzey: bütün katmanlar › Eşyükselti |
| Çizime işle | `surfaceDraw` | Harita › Yüzey: bütün katmanlar › Eşyükselti |
| Eğim | `surfaceSlope` | Harita › Analiz › Arazi · Harita › Yüzey: bütün katmanlar › Analiz |
| Bakı | `surfaceAspect` | Harita › Analiz › Arazi (açılan menü) · Harita › Yüzey: bütün katmanlar › Analiz |
| Kot renkleri | `surfaceLevels` | Harita › Analiz › Arazi (açılan menü) · Harita › Yüzey: bütün katmanlar › Analiz |
| Kot göstergesi ekle | `surfaceLegend` | Harita › Yüzey: bütün katmanlar › Analiz (açılan menü) |
| Su akışı | `surfaceWater` | Harita › Analiz › Arazi · Harita › Yüzey: bütün katmanlar › Analiz |
| İstatistik | `surfaceStats` | Harita › Analiz › Arazi · Harita › Yüzey: bütün katmanlar › Hesap |
| Yüzeyi kaydet | `surfaceSave` | Harita › Yüzey: bütün katmanlar › Çıktı |
| Toplu nokta işlemi | `points` | Harita › Giriş › Zemin verisi |
| Nokta tablosu | `pointTable` | Harita › Giriş › Paletler · Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Nokta |
| Noktaları denetle | `pointCheck` | Harita › Nokta: 3 seçili › Seç ve denetle |
| Özgün değere dön | `pointOriginal` | Harita › Ölçü › Veri · Harita › Nokta: 3 seçili › Nokta |
| Y ile X'i değiştir | `pointSwap` | Harita › Nokta: 3 seçili › Koordinat |
| Noktaları ötele | `pointShift` | Harita › Nokta: 3 seçili › Koordinat |
| Yuvarla | `pointRound` | Harita › Nokta: 3 seçili › Koordinat |
| Ekle, çıkar | `pointRaise` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Kot |
| Yüzeyden al | `pointDrape` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Kot |
| Aynı kotu ver | `pointSame` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Kot |
| Yazıdan al | `pointLevelText` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Kot |
| Kotu çarp | `pointTimes` | Harita › Nokta: 3 seçili › Kot (açılan menü) |
| Kotu sil | `pointNoLevelSet` | Harita › Nokta: 3 seçili › Kot (açılan menü) |
| Yeniden numarala | `pointNumber` | Harita › Nokta: 3 seçili › Ad ve kod |
| Önek, sonek | `pointAffix` | Harita › Nokta: 3 seçili › Ad ve kod |
| Bul, değiştir | `pointReplace` | Harita › Nokta: 3 seçili › Ad ve kod |
| Adı yazıdan al | `pointNameText` | Harita › Nokta: 3 seçili › Ad ve kod |
| Kod ver | `pointCode` | Harita › Nokta: 3 seçili › Ad ve kod |
| Çizgi köşelerinden nokta | `pointCorners` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Nokta (açılan menü) |
| Çizgi boyunca nokta | `pointAlong` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Nokta (açılan menü) |
| Yüzeyden ızgara nokta | `pointGrid` | Harita › Giriş › Zemin verisi (açılan menü) · Harita › Nokta: 3 seçili › Nokta (açılan menü) |
| Aynı yerdekiler | `pointTwins` | Harita › Nokta: 3 seçili › Seç ve denetle |
| Aynı adlılar | `pointSameName` | Harita › Nokta: 3 seçili › Seç ve denetle (açılan menü) |
| Kotsuzlar | `pointNoLevel` | Harita › Nokta: 3 seçili › Seç ve denetle |
| Yüzeye uymayan kot | `pointOdd` | Harita › Nokta: 3 seçili › Seç ve denetle (açılan menü) |
| Etiketler | `tags` | Çizim › Açıklama › Etiket ve kalınlık · Çizim › Görünüm › Etiket ve kalınlık · Harita › Açıklama › Etiket ve kalınlık · Harita › Görünüm › Etiket ve kalınlık · Harita › Nokta: 3 seçili › Görünüm |
| Etiket takımı: Sade | `tagSet:tagSetPlain` | Çizim › Açıklama › Etiket ve kalınlık (açılan menü) · Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Açıklama › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm (açılan menü) |
| Etiket takımı: Arazi | `tagSet:tagSetLand` | Çizim › Açıklama › Etiket ve kalınlık (açılan menü) · Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Açıklama › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm (açılan menü) |
| Etiket takımı: Parsel | `tagSet:tagSetParcel` | Çizim › Açıklama › Etiket ve kalınlık (açılan menü) · Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Açıklama › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm (açılan menü) |
| Etiket takımı: Kontrol | `tagSet:tagSetCheck` | Çizim › Açıklama › Etiket ve kalınlık (açılan menü) · Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Açıklama › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm (açılan menü) |
| Nokta adı | `tag_name` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm |
| Nokta kotu | `tag_level` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Nokta: 3 seçili › Görünüm |
| Nokta kodu | `tag_code` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Kenar uzunluğu | `tag_length` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Köşe kotu | `tag_corner` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Semt ve eğim | `tag_bearing` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Alan adı | `tag_areaName` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Alan (m²) | `tag_area` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Üçgen köşe kotu | `tag_triangle` | Çizim › Görünüm › Etiket ve kalınlık (açılan menü) · Harita › Görünüm › Etiket ve kalınlık (açılan menü) |
| Çizime yaz | `tagsDraw` | Çizim › Açıklama › Etiket ve kalınlık · Harita › Açıklama › Etiket ve kalınlık · Harita › Nokta: 3 seçili › Görünüm |
| Seçileni kalın göster | `thickPicked` | Çizim › Görünüm › Etiket ve kalınlık · Harita › Görünüm › Etiket ve kalınlık |
| İmleç | `cursor` | Çizim › Görünüm › İmleç · Harita › Görünüm › İmleç |
| Küçük | `cursorSet:cursorSmall` | Çizim › Görünüm › İmleç (açılan menü) · Harita › Görünüm › İmleç (açılan menü) |
| Orta | `cursorSet:cursorMedium` | Çizim › Görünüm › İmleç (açılan menü) · Harita › Görünüm › İmleç (açılan menü) |
| Sonsuz | `cursorSet:cursorWhole` | Çizim › Görünüm › İmleç (açılan menü) · Harita › Görünüm › İmleç (açılan menü) |
| Büyük ekran | `cursorSet:cursorBig` | Çizim › Görünüm › İmleç (açılan menü) · Harita › Görünüm › İmleç (açılan menü) |
| Sonsuz imleç | `cursorEndless` | Çizim › Görünüm › İmleç · Harita › Görünüm › İmleç |
| Yeni yol | `roadNew` | Harita › Yol › Güzergâh (açılan menü) |
| Yol çiz | `roadDraw` | Harita › Giriş › Tasarım · Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Güzergâh |
| Some taşı | `roadIp` | Harita › Yol › Güzergâh |
| Çizimdeki çizgiden al | `roadFromLines` | Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Güzergâh |
| Sıfır çizgisi | `roadZero` | Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Güzergâh |
| Ölçüden eksen | `roadFit` | Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Güzergâh (açılan menü) |
| LandXML’den al | `roadImport` | Harita › Giriş › Tasarım (açılan menü) · Harita › Ekle › Veri · Harita › Yol › Güzergâh (açılan menü) |
| Yolu sil | `roadDelete` | Harita › Yol › Güzergâh (açılan menü) |
| Kurp ve klotoid | `roadCurve` | Harita › Yol › Yatay kurp |
| Bileşik kurp | `roadCurve2` | Harita › Yol › Yatay kurp |
| Noktadan geçen kurp | `roadThrough` | Harita › Yol › Yatay kurp (açılan menü) |
| Dever | `roadSuper` | Harita › Yol › Yatay kurp |
| Kurpta genişletme | `roadWidening` | Harita › Yol › Yatay kurp (açılan menü) |
| Kırmızı çizgi | `roadGrade` | Harita › Yol › Profil |
| Düşey kurp | `roadVertical` | Harita › Yol › Profil |
| Boy kesit | `roadProfile` | Harita › Giriş › Tasarım · Harita › Yol › Profil |
| Kot sabitle | `roadFixLevel` | Harita › Yol › Profil |
| Kazı–dolgu dengele | `roadBalance` | Harita › Yol › Hesap · Harita › Yol › Profil (açılan menü) |
| Tip kesit | `roadSection` | Harita › Giriş › Tasarım · Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Kesit ve şev |
| Kaldırım ve otopark | `roadParts` | Harita › Yol › Kesit ve şev (açılan menü) |
| Şev kuralları | `roadSlopes` | Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Kesit ve şev |
| Ek şerit ve cep | `roadLanes` | Harita › Yol › Kesit ve şev |
| Hendek ve palye | `roadDitch` | Harita › Yol › Kesit ve şev |
| Tipi km’ye ata | `roadTypes` | Harita › Yol › Kesit ve şev |
| Yolu bağla | `roadLink` | Harita › Yol › Kavşak |
| Yolu böl | `roadSplit` | Harita › Yol › Kavşak |
| Yolları birleştir | `roadJoin` | Harita › Yol › Kavşak (açılan menü) |
| Km ayarla | `roadStations` | Harita › Yol › Kavşak |
| KGM denetimi | `roadCheck` | Harita › Giriş › Tasarım (açılan menü) · Harita › Yol › Denetim |
| Görüş mesafesi | `roadSight` | Harita › Yol › Denetim |
| Seçenek karşılaştır | `roadOptions` | Harita › Yol › Denetim |
| Yapılmış yol (as-built) | `roadAsBuilt` | Harita › Yol › Denetim |
| Yol kübajı | `roadVolume` | Harita › Giriş › Kesit görünümleri (açılan menü) · Harita › Analiz › Kübaj · Harita › Yol › Hesap |
| Depo, ariyet, sınıf | `roadDepots` | Harita › Yol › Hesap (açılan menü) |
| Kütle eğrisi | `roadMass` | Harita › Yol › Hesap |
| Üstyapı metrajı | `roadPavement` | Harita › Yol › Hesap |
| Kamulaştırma | `roadExpropriate` | Harita › Yol › Çıktı (açılan menü) |
| Yolu kaydet | `roadSave` | Harita › Yol › Çıktı |
| Kazı | `dig` | Harita › Giriş › Tasarım · Harita › Analiz › Kübaj |
| Kazı alanı göster | `digPick` | Harita › Giriş › Tasarım (açılan menü) · Harita › Kazı › Kazı alanı |
| Çizimden topluca al | `digCollect` | Harita › Giriş › Tasarım (açılan menü) · Harita › Kazı › Kazı alanı |
| Taban kotu | `digLevel` | Harita › Kazı › Kazı alanı |
| Çalışma payı | `digPay` | Harita › Kazı › Kazı alanı |
| Boru, duvar hendeği | `digTrench` | Harita › Giriş › Tasarım (açılan menü) · Harita › Kazı › Kazı alanı |
| Kademeli temel | `digStep` | Harita › Kazı › Kazı alanı (açılan menü) |
| Parsel sınırını göster | `digParcel` | Harita › Kazı › Kazı alanı (açılan menü) |
| Platform | `digPlatform` | Harita › Giriş › Tasarım (açılan menü) · Harita › Kazı › Terasman |
| Platformu taşı | `digMove` | Harita › Kazı › Terasman (açılan menü) |
| Platformu yükselt, alçalt | `digRaise` | Harita › Kazı › Terasman |
| Dengele | `digBalance` | Harita › Kazı › Terasman |
| Yol terasmanı | `digRoad` | Harita › Kazı › Terasman |
| Şev tanımı | `digSlope` | Harita › Kazı › Şev ve kenar |
| Kazı şev kuralları | `digRules` | Harita › Kazı › Şev ve kenar (açılan menü) |
| Kenar düzenle | `digEdge` | Harita › Kazı › Şev ve kenar |
| Palye | `digBench` | Harita › Kazı › Şev ve kenar |
| İksalı dik kenar | `digShored` | Harita › Kazı › Şev ve kenar |
| Rampa | `digRamp` | Harita › Kazı › Şev ve kenar |
| Aşamalar | `digStages` | Harita › Kazı › Aşama |
| Geri dolgu | `digBackfill` | Harita › Kazı › Aşama |
| Kesişenler | `digCommon` | Harita › Kazı › Aşama |
| Ara alım | `digInterim` | Harita › Analiz › Hakediş · Harita › Kazı › Aşama |
| Denetle | `digCheck` | Harita › Kazı › Denetim |
| Kübaj | `digTable` | Harita › Giriş › Kesit görünümleri (açılan menü) · Harita › Kazı › Denetim |
| Kesit | `digSection` | Harita › Kazı › Denetim |
| Zemin sınıfı | `digSoils` | Harita › Kazı › Denetim |
| Kesit paftaları | `digSheets` | Harita › Kazı › Çıktı |
| Kazı planı paftası | `digPlan` | Harita › Kazı › Çıktı (açılan menü) |
| Kazı aplikasyonu | `digStakes` | Harita › Kazı › Çıktı |
| Sade üçgen model | `digMesh` | Harita › Kazı › Çıktı (açılan menü) |
| Kaydet | `digSave` | Harita › Kazı › Çıktı |
| Taşıma | `digHaul` | Harita › Kazı › Denetim |
| Tek temel raporu | `digOne` | Harita › Kazı › Denetim (açılan menü) |
| Yol, yüzey ya da kazı ekle | `partAdd` | Harita › Kazı › Çıktı (açılan menü) |
| Kesit al | `sectionCut` | Harita › Giriş › Kesit görünümleri · Harita › Analiz › Arazi · Harita › Yüzey: bütün katmanlar › Hesap |
