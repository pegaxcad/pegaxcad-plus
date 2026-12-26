PegaXCad+ adlı masaüstü harita ve inşaat mühendisliği CAD uygulamasını geliştiriyoruz. Netcad ve Civil 3D'ye
rakip olacak, dünya pazarı için. Depodaki `kaynak/` klasöründe PegaXCAD Android uygulamasının Android'e bağlı
olmayan Kotlin motoru var (DWG R13–2018 okuma, DWG R2000 yazma, DXF, NCZ, koordinat sistemleri, geoit, TIN,
arazi düzenleme, taşıma). Önce KAYNAK.md dosyasını oku. Aşama 0'ı yap.

TEKNOLOJİ
- Kotlin Multiplatform, Gradle (Kotlin DSL)
- Modül `pegax-core`: `kaynak/kotlin` kodundan kurulur. Android bağımlılığı olmayacak. Hedef JVM;
  ileride Android uygulaması da bu modülü kullanacak.
- Modül `pegax-desktop`: Compose Multiplatform Desktop. Çizim alanı için ekran kartı kullanan bir görüntüleyici
  (Skia veya LWJGL/OpenGL; Android'deki CadGlView yaklaşımını örnek al).
- Veri dosyaları (`crslib.bin`, `tg20.bin`, `egm08.bin`) core modülünün kaynakları olacak.

İLKELER (CLAUDE.md dosyasına da yaz)
1. Bilim ve mühendislik önce gelir. Her formülün birim testi ve referans değerle karşılaştırması olacak.
   Görsellik hesabın önüne geçmez.
2. Her şey dinamik. Nesneler bir bağımlılık grafında tutulur. Bir değişiklik sadece etkilenen zinciri yeniden
   hesaplar ve ekrana anında yansır.
3. Mevcut kodun davranışını bozma. Taşırken önce testle sabitle, sonra değiştir.
4. Arayüz Türkçe, metinler çeviriye hazır. Karanlık tema.
5. ACadSharp MIT lisans metni korunacak.

AŞAMA 0 TESLİMLERİ
- `kaynak/kotlin` kodunu `pegax-core` modülüne taşı. Android'e bağlı parçaları ayır:
  `DxfParser`'daki Color yerine ARGB yardımcısı, `Segs`'teki çizimi veriden ayırma, isimle bağlı sınıflar için arayüz.
- Core için testler. DWG/DXF/NCZ okumada nesne ve katman sayısı kontrolü. TG-20 ve EGM2008 için bilinen
  noktalarda geoit yüksekliği. Koordinat dönüşümünde bilinen nokta karşılaştırması.
- Masaüstü uygulaması:
  - DWG, DXF ve NCZ açma
  - Kaydırma, yakınlaştırma, tümünü göster
  - Katman aç/kapa
  - Durum çubuğunda imleç koordinatı (E, N) ve seçili koordinat sistemi
  - DXF ve DWG R2000 olarak kaydetme
- GitHub Actions:
  - Her push'ta testler çalışsın.
  - Windows kurulum dosyası (.msi) artifact olarak üretilsin.

Önce planı ve taşıma sırasını kısaca yaz, sonra uygula. Bitince neyi nasıl test edeceğimi söyle.
