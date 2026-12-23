# PegaXCad+ çekirdek kaynağı

PegaXCAD Android uygulamasından (v1.99.x) alınan, Android'e bağlı olmayan motor kodu.
PegaXCad+ masaüstü uygulamasının `pegax-core` modülü bu kodla kurulacak.

## İçerik

- `kaynak/kotlin/`: 61 Kotlin dosyası, yaklaşık 24 900 satır.
  - **DWG okuma:** `DwgReader.kt`, `DwgContainer.kt`, `DwgFormat.kt`. R13–2018 (AC1012–AC1032), 2007 dahil.
    ACadSharp'tan (MIT) uyarlanmış. Okunan çizim DXF kaydına çevrilip DXF motoruna verilir.
  - **DWG yazma:** `DwgWriter2000.kt`, yalnızca R2000 (AC1015). Dosyayı bellekte kurar.
  - **DXF:** `DxfParser.kt`, `Dxf2000.kt`. **NCZ (Netcad):** `NczReader.kt`.
  - **Çizim modeli:** `CadModel.kt`, `DrawingCache.kt`, `DrawingMerge.kt`, `TextLayout.kt`, `AciPalette.kt`.
  - **Koordinat ve geoit:** `CrsLib.kt`, `Projection.kt`, `Geoid.kt`.
  - **Yüzey ve hesap:** `TinModel.kt`, `Triangulate.kt`, `TinAnalysis.kt`, `SurfaceCore.kt`, `Grading.kt`, `Cogo.kt`.
  - **Taşıma ve yol:** `Transport*.kt`, `Vehicle.kt`, `RoadCheck.kt`, `RoadStd.kt`, `RoadDraw.kt`.
  - **Dosya biçimleri:** `LandXml.kt`, `KmlReader.kt`, `KmlExport.kt`, `PointIO.kt`.
  - **GNSS:** `Nmea.kt`, `Ntrip.kt`, `HashRx.kt`, `ReceiverTilt.kt`.
- `kaynak/data/`: `crslib.bin` (koordinat sistemleri), `tg20.bin` (TG-20 geoidi), `egm08.bin` (EGM2008).
- `third_party/ACadSharp-LICENSE.txt`: MIT lisansı. Dağıtılan her sürümde korunmalı.

## Tam bağımsız olmayan iki dosya

- `DxfParser.kt` → `android.graphics.Color` kullanıyor. Yerine küçük bir ARGB yardımcısı konacak.
- `Segs.kt` → `Canvas` ve `Paint` ile çizim yapıyor. Çizim kısmı ayrılacak, veri kısmı çekirdekte kalacak.

Bazı dosyalar Android tarafındaki sınıflara isimle bağlı (`TinGlView`, `Theme`, `Icon`, `License`, `PointStore`,
`DrawingPdf`). Bunlar ya arayüzle değiştirilecek ya da masaüstü katmanına taşınacak.

## Bilerek dışarıda bırakılanlar

- Android arayüzü ve ekranları (Activity, View, GL görünümleri).
- Lisans, imza denetimi ve Play ödeme kodu (`License`, `Sg`, `PlayBilling`, `TrustedClock`). Masaüstü için ayrı kurulacak.
- `AndroidManifest.xml` ve derleme dosyaları: içlerinde API anahtarı ve imzalama ayarları var.

## Dikkat

- TG-20 verisinin ticari dağıtım izni, uygulama satışa çıkmadan önce doğrulanmalı.
