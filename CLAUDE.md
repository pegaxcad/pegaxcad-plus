# PegaXCad+

Netcad ve Civil 3D'ye rakip masaüstü harita / inşaat CAD programı; hedef dünya pazarı. Çekirdek Rust, uygulama Tauri 2 + React.

## İlkeler
1. **Bilim ve mühendislik önce gelir.** Her formülün birim testi ve referans değerle karşılaştırması olur; görsellik hesabın önüne geçmez.
2. **Her şey dinamik.** Nesneler bağımlılık grafında (`pegax-graph`) yaşar; değişiklik yalnız etkilenen zinciri yeniden hesaplar ve ekrana anında yansır.
3. **Büyük dosya baştan hesaba katılır.** Milyonlarca nesneli çizim akarak ve belleğe eşlenerek okunur, veriler SoA tutulur, `unsafe` en azdır (varsayılan yasak; gerekçesi yorumda olan `#[allow]` ile açılır).
4. **Arayüz Türkçe**, i18n'e hazır (`app/src/i18n.ts`; koda metin gömülmez), karanlık tema.

## Kotlin kodunun rolü (`kaynak/kotlin`, bkz. KAYNAK.md)
- **Şartname:** davranış birebir taşınır; tuhaf görünen ayrıntılar saha bulgusudur, "düzeltilmez" (örn. Netcad NCZ'de Z, float32'ye yuvarlanmış double yazılır).
- **Hakem:** CI'da JVM'de değiştirilmeden derlenip çalışır; Rust çıktısı onunla karşılaştırılır.
- `kaynak/` değiştirilmez. `kaynak/ILK_TALIMAT.md` eski Kotlin Multiplatform talimatıdır, geçersizdir.

### Hakemden bilinçli ayrılıklar
- DWG'deki düzlemsel nesnelerin (çoklu çizgi, daire, yay, yazı, blok) kotu: hakemin okuyucusu atar, Rust `extra::ELEVATION` ile belgede taşır ve kaydeder; yoksa DWG'den DWG'ye kayıtta eş yükselti eğrileri kotsuz kalır.
- NCZ sayıları: hakem DXF metninden geçirirken 17 basamaklı sayının son bitini yitirir; Rust dosyadaki double'ı doğrudan alır (kayıtlar bit bit, çizim hakemin DXF metninden karşılaştırılır).
- NCZ yazısındaki satır sonu: hakemin DXF çıktısını bozar, Rust boşluğa çevirir.
- Kotu yalnız bazı noktalarında olan eğri (SPLINE): hakem koordinatları kaydırır, Rust kotu 0 sayar.

- Eşyükselti seviyesi 100 000'i aşan anlamsız aralık: hakemin döngüsü bitmez, Rust eğri üretmez.
- Katman kilidi: hakem DWG'ye kaydederken atar, Rust saklar.
- Kalın çoklu çizginin dolgusu, sonsuz çizgi ve ışın, ELLIPSE ve SPLINE'ın kendisi, nesne kilidi, saydamlık: hakem bilmez; karşılaştırmada eski haline indirilir (`pegax-diff/src/canonical.rs`, `save.rs` › `Known`).
- Boylam farkı 1000 radyanı aşan anlamsız girdi: hakemin sarma döngüsü bitmez, Rust NaN verir.
- LandXML: hakem uzunluk birimini yok sayar, Rust metreye çevirir; hakem dört köşeli yüzün dördüncü köşesini atar, Rust iki üçgen yapar; hakem `pntRef` ile gösterilen noktayı okumaz, Rust okur.

### Koordinat ve geoit denetimi
İki bağımsız denetim vardır. Hakem (`referans/src/Koordinat.kt` ↔ `pegax-diff --koordinat`, `diff-test.sh` koşar) bit bit aynı olmalıdır. PROJ/NGA değerleri (`crates/pegax-crs/tests/proj.txt`, `crates/pegax-geoid/tests/egm2008.txt`; üreteç `referans/proj_ornek.py`) hakemin kendi yanlışını yakalar. Güneye yönelik sistemlerde (TMSO) çizim koordinatı, PROJ'un batı/güney değerinin eksilisidir. Datum dönüşümü iki boyutludur, yükseklik atılır.

### Yüzey denetimi
Hakem (`referans/src/Yuzey.kt` ↔ `pegax-diff --yuzey`, `diff-test.sh` koşar) bit bit aynı olmalıdır; iki taraf aynı işlemleri aynı sırayla ve aynı `java.util.Random` dizisiyle yapar, biri değişirse öteki de değişir. Kimi toplam Java `HashMap` gezinme sırasına bağlıdır (`surface::java_order`). Bağımsız denetim: `crates/pegax-tin/tests/bagimsiz.rs` (kesin yüklemlerle Delaunay koşulu, kapalı formülle hacim). Büyük yüzey süresi: `cargo run --release -p pegax-tin --example olcum`.

Kazı ve dolgunun sınırı (`Settings::boundary`) kapalı bir çizgidir; boşsa iki yüzeyin ortak alanı sayılır.

### Yol denetimi
Hakem (`referans/src/Yol.kt` ↔ `pegax-diff --yol`, `diff-test.sh` koşar): KGM değerleri ve aynı elemanlara uygulanan geometri kuralları bit bit aynı olmalıdır. Hakemde proje yolu ve kübaj yoktur; onların denetimi `crates/pegax-calc/tests/kubaj.rs`'dedir (kapalı formüller ve en kesit kullanmayan plan ızgarası). En kesitte uzaklık sol eksi, sağ artıdır. Süre: `cargo run --release -p pegax-terrain --example yol_suresi`.

İki daireli kurp (`Pi::r2`, ara klotoid `lm`, ilk yay `la`) tek some noktasıdır; `lm` yoksa bileşik kurp, varsa yumurta eğrisidir. Daha çok daireli zincir LandXML'den alınırken dairelerin ortasında bölünür. İstasyon: ayarlarda, raporda ve arayüze giden dizilerde kesintisizdir (`Road::start` + yol boyu; LandXML'in "internal" istasyonu). İstasyon eşitliği (`pegax_calc::station`, arayüzde `ui/stations.ts`; ikisi birlikte değişir; bölüm azalan da olabilir: yazılan = `dir`·kesintisiz + `shift`, yalnız yolun başı artar) yalnız yazılan değeri ve kesit yerlerini değiştirir; `Design` ve içindeki her şey yolun başından ölçer. Kesitler yuvarlak km'lere düşer; başlangıç, aralığın katı değilse kübaj bu yüzden biraz değişir.

Görüş ve uyum (`sight`, `check::coordination`): hakem aynı `RoadCheck.kt`'dir, arazi ve ölçülmüş kırık hatla bit bit karşılaştırılır (`diff-test.sh`). Tasarlanan yolda hakemden ayrılır: engel yüzeyi platform, şevler ve onların dışında arazidir (`sight::Built`); bağımsız denetimi `crates/pegax-calc/tests/gorus.rs`'dedir (tepe kurbu ve dik yarma kapalı formülleri).

Bitkisel toprak (`topsoil`): kazı ve dolgu sıyrılmış zeminden, sıyırma şev uçları arasında; kazı şevinde yalnız kazılan kısım. Her kesitte `dolgu − kazı − sıyırma = tasarım − zemin` (alan, moment ve hacimde) sağlanır. Palye kazıda şevin dibinden, dolguda platform kenarından ölçülür. Palye çizgileri kübaj kesitlerindeki kenarların birleşimidir (`Works::benches`; planda ve `YOL_PALYE` katmanında): palye bir kesitte yoksa çizgi son bulunduğu kesitte biter.

Üstyapı ve genişletme: `Road::layers` üstten altadır; `pavement` yazılmamışsa toplamları toprak işinin üstyapı kalınlığıdır. Toprak işi platformu tek kalınlıkla kazar; tabakaların yanında kalan hacim `Pavement::rest`'tir. `Road::lane_changes` şerit genişliğine eklenir, istasyonları kesintisizdir (`Road::start` + yol boyu); boş kama boyu MUTCD formülündendir. Kama uçları kübaj kesitidir. Denetim: `road.rs` ve `pavement.rs` içindeki kapalı formüller, `crates/pegax-terrain/tests/yol.rs`.

Yol ekranı (`ui/RoadView.tsx`, `tool === "road"`) arazi panelindeki yolun aynısını gösterir ve aynı formu (`RoadForm`) değiştirir; ayrı ayarı yoktur, ayrıntılar panelde kalır. Çizime işleme, kazı–dolgu dengesi, aplikasyon tablosu (`pegax_calc::stake`) ve plan eşyükseltileri `pegax_project::road`'dadır. Sağlanan koşullar `check::passed`'den gelir; sınırlar KGM'dendir (tasarımdaki %6 ve K = 30 AASHTO'nun). Denetim: tasarımın sayılarıyla `crates/pegax-project/tests/yol.rs` (`testdata/yol/baglanti.dxf`, üreteç `referans/sentetik_yol.py`), arayüzü `app/tests/yol.mjs` (`npm run test:yol`).

### Proje dosyası
`pegax_terrain::Settings` olduğu gibi yazılır: yeni ayar alanı `#[serde(default)]` ile eklenir ve `crates/pegax-project/tests/proje.rs` örneğine konur; anlamı değişen alan `VERSION`'ı artırır ve eski dosyanın okunması korunur. Arayüzde `formOf`, `settingsOf`'un tersidir; ikisi birlikte değişir. Yüzey kaynağı dosyada katman adıyla bağlanır.

Otomatik kayıt (`pegax_project::recovery`, arayüzde `ui/autosave.ts`): kaydedilmemiş çalışma, değişiklikten en geç 3 sn sonra uygulamanın veri klasöründeki kurtarma kopyasına yazılır; kullanıcının `.pegax` dosyasına kendiliğinden yazılmaz. Kopya kaydedince ya da bırakınca silinir. Yaşayan pencerenin kopyasını dosya kilidi korur; kilitsiz kopya açılışta ve kendi dosyası açılırken önerilir. Çift tıklanan `.pegax` programa ilk argüman olarak gelir (`startup_file`); çift tıklanan her dosya kendi penceresinde açılır.

### Çizim ve düzenleme
`pegax_edit::Editor` belgeyi tutar; her değişiklik tek geri alınabilir adımdır (`commit(silinenler, eklenenler)`): eski nesne `DELETED` olur, yenisi sona eklenir, kimlikler değişmez. Değişiklik üreten her modül (pafta dışındakiler) nesnelerini böyle ekler. `Revision` son adımın kimliğidir; geri alınca eskisine döner. Ekrana bütün çizim değil yalnız eklenenler ve gizlenecek aralıklar (`Hidden`) gider; `REBUILD` aşılınca (`stale`) tampon baştan kurulur. Proje, düzenlemeleri çizim dosyasına göre saklar (`Project::edits`); bu yüzden düzenlenmiş çizim kendi dosyasının üstüne kaydedilmez. Bir pencerede birden çok çizim açılır (`pegax_project::tabs`): her sekmenin çizimi, geri alması, arazi hesabı ve kurtarma yuvası ayrıdır, istekler geçerli sekmeye gider. Arkadaki sekmenin ekran durumu arayüzdedir (`App.tsx` › `Parked`; `App`'e çizime bağlı yeni durum eklenince oraya da konur). Sekme değişince bekleyen kurtarma kopyası hemen yazılır; süren düzenlemenin sonucu yalnız kendi sekmesinde gösterilir (`opened`). Açık dosya yeniden okunmaz, sekmesine geçilir. Denetim: `tests/sekme.rs`, arayüzü `app/tests/sekmeler.mjs` (`npm run test:sekme`). Araçların durumu ve önizlemesi TS'dedir (`ui/EditPanel.tsx`, `ui/draft.ts`), kalıcı geometri Rust'ta. `pegax_project::Work` çizimi, araziyi ve dosyayı birlikte tutar; masaüstü kabuğu ve arayüz testi aynı `Work`'ü kullanır. Süre: `cargo run --release -p pegax-edit --example sure`.

### Arayüz ve tasarım
Hedef görünüm `tasarim/`'dır (değiştirilmez). Renk, yazı tipi ve ölçü yalnız `app/src/ui/tema.css`'te yazılır; tuvale çizen kod aynı değerleri `ui/theme.ts`'ten okur. Bütün işler `App.tsx`'teki tek kayıttadır (`Command`, `registry`): menüler, menüde durmayanlar (`extra`) ve ayarlar. Yeni iş oraya eklenir (bkz. Komutlar ve geri alma). Başka panel açık değilken sağda Özellikler durur ve seçme kipi açıktır. Ekrandaki sayı boşlukla gruplanır, ondalığı noktadır (`formatNumber`); CSV ve panoya giden sayı dilin ayracını kullanır (`formatSheet`). Koordinat kareleri, kuzey oku ve ölçek `render/decor.ts`'tedir ve çizime dahil değildir. Çerçevenin yükseklikleri tam pikseldir. Karşılaştırma: `node app/tests/tasarim.mjs <klasör>` tasarımdaki çizimi (`testdata/tasarim`, üreteç `referans/sentetik_sincan.py`) açıp ekranı tasarımın altına koyar.

### Komutlar ve geri alma
Menü, şerit, sağ tık, Ctrl+K, komut satırı, kısayol ve makro aynı `Command`'ı çalıştırır. Kimliği (`id`) değişmez: kısayol, makro ve kullanım sayısı onunla saklanır; ileti anahtarıdır, öteki dildeki adı `inOther` verir. Her çalıştırma `exec`'ten geçer (son komut, sayım, makro kaydı); düğmeler `data-command` taşır, kayıtta olmayanı test bulur. Kısa adlar ve tuşlar yalnız `ui/keymap.ts`'tedir (`SHORT`, `KEYS`; henüz gelmeyenler `LATER`, komut gelince oradan çıkar). Tuşların tek dinleyicisi `App.tsx` › `hotKey`'dir; `EditPanel` yalnız Esc, Enter, Boşluk, Backspace ve seçenek harflerini alır.

Araçların akışı `EditPanel.tsx`'tedir: `ask()` istemi, seçenekleri ve boş Enter'ın değerini verir (komut satırı ile imleç yanı aynı metni yazar), `finish`, `cancel`, `back` her araçta aynıdır. Kesin olmayan kısım yarı saydam çizilir. Makro, yakalanmış noktaları ve seçim yerlerini saklar (`MacroStep`); oynatılınca `merge` ile tek adım olur. Sayı kutuları `calc.ts` ile işlem kabul eder.

`pegax_edit::history` adımların özetini ve listeden dönüşü, `link` nesnesine bağlı etiketi tutar: kaynak değişince etiket aynı adımda yeniden üretilir, elle verilen yeri kalır; kaynak yok olursa bağ kopar ve söylenir (`broken`). `Work::editor()` kilittir, aynı deyimde iki kez alınmaz. Arazi hesabı yarıda bırakılabilir (`update_latest` → `None`, `interrupt`); 100 ms'yi aşınca sonuçlar soluk ve işaretli durur (`outdated`). Döngü `GraphError::Cycle` zinciriyle reddedilir. Yüzey bütün üçgenleriyle yeniden kurulur, üçgen düzeyinde artan hesap yoktur. Denetim: `crates/pegax-project/tests/gerial.rs` (1000 rastgele komut, her adımda sıfırdan hesapla), `app/tests/adim2.mjs` (`npm run test:adim2`), sonuçlar `docs/adim-2.md`.

### Seçim ve yakalama
Hepsi `pegax-edit`'tedir ve mekânsal indeksten (`index`: R-tree; eklenen nesne indekse girer, silinen elenir) beslenir: tıklama ve pencere `select`, alan ve çit `region`/`fence`, sorgu dili `query`, adlı grup ve canlı küme `sets`, yakalama `snap`. Eksen km'si ve yüzey kotu çizimin dışından gelir: `pegax_project::aim`. Tıklama gerçek geometriye bakar, kutuya değil; 1 px içindekiler belirsizdir (`ties`), Shift+Boşluk gezer. Sınıra yalnız dokunan nesne kesilmez: komşu parselin ortak kenarı kırpılınca bütün kalır. Blok ile öznitelikleri ardışık durur; `edit` birini değiştirince ötekileri de yeniden yazar. Nesne değişince kimliği değişir: seçim ve grup, yerine gelenleri `Heirs` ile bulur. Sorgu hatası yeriyle döner; sorgunun Türkçe ve İngilizce adları aynı tablodadır. Adı olmayan noktanın adı yanındaki yazının ilk sözcüğüdür (`beside`; kot ad sayılmaz). Kilitli katmandaki nesne seçilemez; kendisi kilitli nesne seçilir ama değişmez (yoksa kilidi açılamaz).

Arayüzde çitin şekli `ui/fence.ts`, izleme ışınları `ui/track.ts`, adres (`P47+12k`, `0+420 sağ 7.5`, `wgs …`) ve kilit kutuları `ui/draft.ts` ile `AccuBox.tsx`, tuş ve fare akışı `EditPanel.tsx`'tedir. Çit, komut bitince de durur. `@50<100g` ve `<50g`'de `g` semttir (kuzeyden saat yönünde), eksiz açı doğudandır. Ekran dışına yazılan koordinata görünüm kayar. Denetim: `tests/secim.rs`, `crates/pegax-project/tests/yakalama.rs`, arayüzü `app/tests/adim3.mjs` (`npm run test:adim3`; `MILYON=1` bir milyon nesneyi de koşar), sonuçlar `docs/adim-3.md`.

### Temel çizim ve değiştirme
Önizlemenin ayrı geometrisi yoktur: `preview`, onaylanınca gidecek isteğin aynısını çekirdekte dener, sonucu ve etkilerini verir, belgeyi iz bırakmadan eski haline döndürür. Yeni değiştirme komutu bu yolla yazılır (`EditPanel.tsx` › `pendingAt` isteği üretir; önizleme de tıklama da onu kullanır). Araçların tanımı `ui/tools.ts`'tedir. Tarama sınırına ve dizi kaynağına bağ `bond.rs`'tedir: kaynak değişince aynı adımda yeniden üretilir, kayıtları değişmezdir. İçine tıklanan alanın sınırı `trace.rs`, eğrinin kesin işlemleri `smooth.rs` ve `pegax_geom::nurbs`, tutamaçlar `grip.rs`, temizlik `clean.rs`'tedir. Etkilenen hesapları `Terrain::affected` söyler. Kilitli nesnenin üstünden geçilir ve sayılır (`skipped`). Platform kotu tutamağı `PlanView`'ın `level` türüdür; eksen ve boy kesit someleri Yol ekranındadır. Denetim: `tests/{cizim,degistir}.rs`, `crates/pegax-project/tests/bagli.rs`, arayüzü `app/tests/adim4.mjs` (`npm run test:adim4`; oturumu Adım 3 ile ortak, `oturum.mjs`), sonuçlar `docs/adim-4.md`.

### Görüntüleme ve çalışma alanı
Şartname `docs/SARTNAME.md`, adımların sonuçları `docs/adim-N.md`'dir. Paneller `ui/docks.tsx`'te durur: içerik kalıcı bir düğümdedir (`hostOf`), yer değişince yeniden kurulmaz; düzen `localStorage`'da `duzen`, ayarlar `ayarlar` (`ui/settings.ts`), dil `dil` anahtarındadır. Ayrı pencere boş adresli `window.open`'tır; Tauri'de yalnız ona izin verilir (`main.rs`). Modül düzeyinde `t()` çağrılmaz: dil çalışırken değişir. Bir ekranda birden çok pencere vardır (`Pane`: katman görünürlüğü ve gösterim ayarları kendisinindir); görünümü `Canvas.tsx` tutar, sürerken hedefi `target()`'tır. Çizici (`render/plan.ts`) iki arka uca (`webgl.ts`, `webgpu.ts`) aynı çizim listesini verir; yakından bakınca kesin parça Rust'tan gelir (`detail`), yay ekrandaki sapmaya göre yeniden bölünür. Çizgi kalınlığı CSS pikselidir, sık pikselli ekranda en az bir CSS pikseli kalır. `.decor`'un `data-marks`'ı (kuzey, çubuk, görünüm) testlerin ekran–dünya bağıdır. Arka plan haritası (`render/tiles.ts`) karoları köşe köşe çizimin sistemine çevirir (`pegax_crs::points`) ve istenirse paftanın altına JPEG olarak girer (`pegax_plot::plan::Backdrop`). Uydu görüntüsünün hazır kaynağı yoktur; adresi kullanıcı verir. Denetim: `tests/adim1-arayuz.mjs`, `adim1-goruntu.mjs` (`npm run test:adim1`; ölçüler ekrandan piksel okunarak), `adim1-milyon.mjs` (`npm run test:milyon`), `adim1-acilis.sh`.

### Üç boyutlu görünüm
Geometri Rust'tadır (`pegax_terrain::scene`, borular `pegax_project::utility::solids`); ikili biçimi `Scene::encode` ↔ `app/src/drawing/scene.ts` birlikte değişir. Yolun altındaki zemin, şev uçları arasındaki ayak iziyle üçgen üçgen tam kesilir: kesilmiş zemin + platform + şevlerin plan alanı arazinin alanıdır (`crates/pegax-project/tests/sahne.rs`). Çizici `render/solid.ts` planınkinden bağımsız bir WebGL2 tuvalidir; panel `ui/SolidView.tsx`, `tool === "solid"` iken durur ve arazi hesabı bittikçe (`onUpdate`) yenilenir. İmlecin altındaki yer ve kot çizilen yüzeyden okunur; denetimi `app/tests/uc_boyut.mjs` (`npm run test:3b`, düzlem arazide). Sürüşte düşey abartma yoktur, göz yüksekliği görüş hesabınınkidir.

### Pafta ve modüller
`pegax-plot` kâğıt ölçüsünde (mm) çizer; PDF yazıcısı da oradadır, yazı tipi (Liberation Sans, OFL) alt kümesi gömülür. Yazı yerleşimi `text.rs`, `TextLayout.kt`'nin ve `textLayout.ts`'in karşılığıdır, birlikte değişir. Paftaya basılan sözcükler arayüzden gelir (`Words`). Denetim: `crates/pegax-plot/tests/pafta.rs` sayfanın içeriğini açıp ölçeği ve yerleri mm olarak geri okur. Komut satırından: `cargo run --release -p pegax-project --example pafta`.

En kesit şablonu (`pegax_plot::template`): çizim bir kez `Mark` listesine (mm) yapılır; PDF, DWG (gerçek ölçüde, 1 birim = 1 m) ve ekrandaki önizleme o listedendir. Şablon projede bütünüyle durur (`Settings::template`); kitaplık uygulamanın veri klasöründedir (`sablonlar/firma`, `sablonlar/musteri`, her şablon bir `.pegaxkesit` JSON'u) ve kitaplıktaki değişiklik eski projenin paftasını değiştirmez. Değişken adları (`{ZEMIN_KOTU}`) dosyaya yazılır, çevrilmez. Örnek paftadan şablon çıkarma (`pegax_project::template::extract`) yalnız tanıdığı satırları alır, bulamadığını `Found` ile söyler. Hazır iki şablon arayüzdedir (`TemplateView.tsx` › `ready`) ve kurumların resmî paftası değildir. Yol yokken görünen örnek kesit paftaya basılmaz. Denetim: `crates/pegax-plot/tests/sablon.rs` tasarımdaki kesitle, `crates/pegax-project/tests/sablon.rs` (DWG'ye yazılan paftadan aynı şablon geri çıkar), arayüzü `app/tests/sablon.mjs` (`npm run test:sablon`).

Yol ve arazi dışındaki modüllerin tek kapısı `pegax_project::Task`'tır (arayüzde `api.ts` › `task`); ayarları proje dosyasında `Modules`'tadır (yeni alan `proje.rs` örneğine de konur), panelleri `App.tsx`'te `tool` ile seçilir ve ortak alanları `ui/form.tsx`'tedir. Arayüz testleri `app/tests/moduller.mjs`'dedir; ortamı `app/tests/ortam.mjs` kurar.

### Ölçü
`pegax-survey` hesaplar, çizimle bağı `pegax_project::survey`'dedir. Bütün ölçüler tek düzenlenebilir metindir (`book`: `K` bilinen nokta, `D` duruş, `N` nivelman); alet dosyaları (`gsi`: Leica GSI, Sokkia SDR, Nikon RAW, üretici kılavuzlarına göre) ona çevrilir ve projede saklanır. Ağa bilinen, durulan ve birden çok duruştan görülen noktalar girer, gerisi detaydır. Kapanma sınırları BÖHHBÜY md. 27'dendir; uyuşumsuz ölçü Pope'un τ sınamasıyla bulunur. Denetim: `tests/ag.rs` yayımlanmış örneklerle (Ghilani 12.6 ve 16.2), `tests/defter.rs` bilinen koordinatlardan üretilen ölçülerle, `tests/dosya.rs` kılavuz örnekleriyle; `referans/sentetik_gsi.py` örnek dosyayı üretir. Biçimi bilinmeyen alan uydurulmaz.

### Kadastro ve imar
`pegax-cadastre` hesaplar, çizimle bağı `pegax_project::cadastre`'dir. Parsel, seçilen katmandaki kapalı çizgidir (ya da çizgi ağının gözü, `faces`); adı içine düşen yazıdandır, ayrı bir parsel tablosu tutulmaz. Yaylar kirişe bölünüp sonuçta yeniden yaya toplanır (`Arcs`). Küme işlemleri `i_overlay` (MIT/Apache) ile 64 bit ızgarada yapılır. Yanılma sınırı (`limits`) 27.9.2022, düzenleme ortaklık payı (`arrange`) 22.2.2020 tarihli, 11.9.2025'te değişen yönetmeliktendir; madde numaraları koddadır. DOP, giren tapu alanından imar parselleri düşülerek bulunur; dağıtım en az yer değiştirme (ulaştırma problemi) çözümüdür, elle verilen paylar korunur. Denetim: `crates/pegax-project/tests/kadastro.rs`, alanları elle bulunan `testdata/kadastro/duzenleme.dxf` ile (`referans/sentetik_kadastro.py`).

### Altyapı
`pegax-pipe` hesaplar, çizimle bağı `pegax_project::utility`'dir. Boru, seçilen katmandaki çizgidir; ucu, köşesi ve birleştiği yer düğüm olur, elle verilen değerler yerle saklanır (`NodeEdit`, `PipeEdit`). Zemin kotu arazi çalışmasından okunur; bulunamayan düğüm söylenir, kot uydurulmaz. Atıksu ölçütleri (kısmi doluluk, çap–eğim tablosu, pik debi, sızma) 6.1.2017 tarihli tebliğin Ek-1'indendir; yağmur suyunun varsayılan doluluğu ve hızı yönetmelikten değil, değiştirilebilir öneridir. Basınçlı şebeke Todini–Pilati gradyan yöntemidir; çap önerisi hız ve basıncı sağlar, en ucuz çözüm olduğu iddia edilmez. Denetim: `crates/pegax-pipe/tests/pressure.rs` EPANET 2.2 sonuçlarıyla (`epanet.txt`, üreteç `referans/epanet_ornek.py`) ve yayımlanmış iki halkalı şebekeyle, `tests/gravity.rs` tebliğdeki tablo ve kapalı formüllerle, `crates/pegax-project/tests/altyapi.rs` `testdata/altyapi/sebeke.dxf` ile (`referans/sentetik_altyapi.py`).

Altyapı ekranı (`ui/UtilityView.tsx`, `tool === "sewer"`) panelin atıksu ve yağmur suyu ayarlarının aynısını değiştirir (`withNode`, `utilitySettings` ortaktır). Yukarıdan boru geliyorsa bacada gereksiz şüt yapılmaz, boru dikleşir; başı ancak en büyük eğim yetmeyince düşürülür. Elle akar kotu (`NodeEdit::invert`) çıkan borunun başını sabitler, örtü ve açıklık bozulursa bayrakla söylenir. Örtü dış tepeden ölçülür; `outer` ve `drop`'un Rust varsayılanı (1 ve 0) eski dosyanın sonucunu korur, yeni projede arayüz 1,13 ve 2 cm verir. Kesişen mevcut hattın kotu çizimde yoktur, örtüsünden bulunur. Baca sürüklenirken `shift` ile önizlenir, bırakınca `Job::Move` çizgilerin köşesini ve adını tek adımda taşır, elle verilen değerlerin yeni yerlerini döndürür; çizginin ortasındaki baca sürüklenmez. Metraj (`Trench::works`) parçalı doğrusal derinlikte kesin integraldir. Mukayese, projede saklanan keşif metrajına (`agreed`) göredir. Denetim: tasarımın sayılarıyla `tests/altyapi.rs` (`testdata/altyapi/atiksu.dxf`, üreteç `referans/sentetik_atiksu.py`), arayüzü `app/tests/altyapi.mjs` (`npm run test:altyapi`).

### Kavşak
`pegax_calc::junction` hesaplar, çizimle bağı `pegax_project::junction`'dır. Yol, seçilen katmandaki eksendir; en az üç kolun buluştuğu yer (kesişme de) kavşaktır, elle verilen değerler yerle ve kolun yönüyle saklanır. Kol, kavşak çevresinde düz sayılır; düz boy yetmezse ya da yaylar çakışırsa neden `Problem` ile söylenir, yarıçap kendiliğinden küçültülmez. Komşu kavşakla sınır yarı yoldur. Görüş uzunluğu AASHTO'nun boşluk süresi, dönüş hızı NCHRP 672 formülüyledir. Hesap plandadır; kavşağın kotlu yüzeyi yoktur. Denetim: `junction.rs` içindeki kapalı formüller ve nokta sayımı, `crates/pegax-project/tests/kavsak.rs` (`testdata/kavsak/yollar.dxf`, üreteç `referans/sentetik_kavsak.py`).

### Kübaj, temel kazısı ve arazi düzenleme
Hesap `pegax_tin::prism` (iki yüzey arasında kesin prizma hacmi), `pegax_calc::{pit, grading}` (kazı ağzı, şev konileri, kademeler, taşıma) içindedir; çizimle bağı `pegax_project::site`'tır. Zemin arazi panelinin yüzeyidir, ayrıca seçilmez. Alanlar çizimdeki kapalı çizgilerdir; adı içindeki yazıdandır, önce yazıyla aynı katmandaki en küçük kapsayan çizgi alınır. Arazi düzenlemede platformların yarma ve dolgu konileri çakışırsa istinat duvarı bildirilir, platform kendiliğinden oynatılmaz; zeminin olmadığı yerde kot da yoktur (NaN). Kabarma katsayıları, birim verim ve sınıf derinlikleri değiştirilebilir öneridir. Arayüzde bu üç iş tam ekrandır (`ui/Workspace.tsx`, ortak plan `PlanView.tsx`, kesit `CutChart.tsx`), 3B simülasyon `SitePlay.tsx`'tedir; rapor `pegax_plot::report`. Denetim: `crates/pegax-tin/tests/prizma.rs` (kapalı formüller, ızgara ve en kesit yöntemi), `crates/pegax-project/tests/saha.rs` tasarımdaki örnek sayılarla (`testdata/kazi/saha.dxf`, üreteç `referans/sentetik_kazi.py`), arayüzü `app/tests/saha.mjs` (`npm run test:saha`; `EKRAN=` verilirse tasarımla alt alta).

### Katmanlar ve içe aktarma
Katmanın kilidi, çizgi tipi ve kalınlığı `Editor::set_layer` ile değişir (`LayerStyle`, projede `Changes::styles`); kilitli katmandaki nesne `commit`'te durdurulur, karışık seçimde atlanır (`skipped`). Çizimde bulunmayan çizgi tipi `LINETYPES`'tan eklenir. Kapalı çizgilere yazıdan kot atama `pegax_project::layers`'tadır: yazı, bütün katmanlarda onu içine alan en küçük çizginindir; farklı kot yazılmış çizgiye kot atanmaz. NCZ'de katman adı 20 karakterdir (Netcad örneklerinden; tasarımdaki 10 değil). İçe aktarma denetimi `survey::Job::Check`'tir; kot sapması (`points::outliers`: 8 komşunun ortancasından 1 m'den ve 5 MAD'den çok ayrılan) öneridir, nokta kendiliğinden atılmaz. İki ekran `ui/LayersView.tsx` ve `ui/ImportView.tsx`'tedir (`Page`; tasarımın bir ton açık renkleri `tema.css` › `.page`). Denetim: `tests/katman.rs`, `tests/olcu.rs` (`referans/sentetik_katman.py`, `sentetik_gnss.py`), arayüzü `app/tests/sayfalar.mjs` (`npm run test:sayfa`).

### NCZ yazma
Kotlin'de NCZ yazıcısı yoktur; şartname Netcad'in kendi yazdığı `testdata/*.NCZ` dosyalarıdır. `crates/pegax-ncz/tests/netcad.rs` onları okuyup yeniden yazar, kayıtları Netcad'inkilerle bayt bayt karşılaştırır; `diff-test.sh` ayrıca her örneği NCZ'ye yazdırıp hakeme okutur. Örneklerde görülmeyen alanın anlamı uydurulmaz.

### LandXML
Hakem (`referans/src/LandXmlHakem.kt` ↔ `pegax-diff --landxml`, `diff-test.sh` koşar): okunan yüzey ve noktalar bit bit, yazılan yüzey üst bilgi dışında satır satır aynı olmalıdır. Güzergâh hakemde yoktur; denetimi `crates/pegax-landxml/tests/landxml.rs`'dedir (`referans/sentetik_landxml.py` güzergâhı eğriliğin sayısal integraliyle kurar). Güzergâh, kurulan yol dosyadaki elemanlardan geçiyorsa alınır; geçmiyorsa nedeni `Obstacle` ile söylenir, sessizce yaklaştırılmaz. Her LandXML yüzeyi ayrı zemindir (`Document::separate_surfaces`).

En kesit, dever ve boru ağı da hakemde yoktur; denetimleri `crates/pegax-landxml/tests/kesit_boru.rs`'dedir (örnekteki kesitler, Python'un eğrilikten integralle bulduğu yerdeki arazi kotunu taşır). Kesit kotu deniz seviyesinden ya da kırmızı çizgiden yazılmış olabilir; Civil 3D aynı güzergâhta zemini birincisiyle, tasarımı ikincisiyle yazar, bu yüzden iki tür için ayrı ayrı ayırt edilir. "Eğim uzaklık" yazılan ve eksene çarpık kesit okunmaz, not düşülür. Dosyadaki tam dever `Pi::e`/`Pi::e2` olur (elle dever); geçiş boyları alınmaz, tasarım hızından bulunur. Birimi yazılmamış boru çapı çevrilmez.
Dosya özeti: `cargo run --release -p pegax-landxml --example ozet dosya.xml`.

## Lisans
- DWG okuyucu ve yazıcı **ACadSharp (MIT)** uyarlamasıdır: `third_party/ACadSharp-LICENSE.txt` ve atıf korunur, kurulum paketine girer.
- Geoit atfı `third_party/GEOIT-ATIF.txt` kurulum paketine girer. TG-20'nin ticari dağıtım izni satıştan önce doğrulanır (KAYNAK.md).
- GPL lisanslı koda (LibreDWG vb.) **bakılmaz**, kod alınmaz.
- PDF'e gömülen Liberation Sans SIL OFL 1.1'dir: `third_party/LiberationSans-OFL.txt` kurulum paketine girer.
- Arayüzün Inter ve JetBrains Mono yazı tipleri SIL OFL 1.1'dir: `third_party/Inter-OFL.txt` ve `third_party/JetBrainsMono-OFL.txt` kurulum paketine girer.
- `pegax-geom/src/math.rs` fdlibm (Sun) uyarlamasıdır; izin notu korunur.

## Düzen
| Yol | İçerik |
|---|---|
| `crates/pegax-geom` | matematik, yüklemler, dönüşüm, yay, kırpma, üçgenleme |
| `crates/pegax-model` | belge (SoA), ekran geometrisi (`tessellate`), kaydedilecek model (`export`), arayüz ikili biçimi (`wire`) |
| `crates/pegax-edit` | çizim düzenleme: mekânsal indeks, seçme, çit, sorgu dili, gruplar, yakalama, çizme, değiştirme (`ops`, `transform`), geri alma, istekler (`request`) |
| `crates/pegax-graph` | bağımlılık grafı |
| `crates/pegax-io` | dosya açma (biçimi imzadan tanır, belleğe eşler) ve kaydetme (geçici dosya + yeniden adlandırma) |
| `crates/pegax-dxf`, `-dwg`, `-ncz` | dosya biçimleri (dwg: R13–2018 okuma, `write/` R2000 yazma; ncz: okuma ve `write/` yazma). DWG, DXF kayıtlarını metne çevirmeden `pegax_dxf::Sink`'e yazar |
| `crates/pegax-landxml` | LandXML 1.0–2.0 okuma, 1.2 yazma: yüzey, nokta, güzergâh (`route`: elemanlardan some noktalarına), en kesit, dever, parsel; boru ağı (yalnız okuma) |
| `crates/pegax-tin` | üçgen model: arama, kesit, hacim (ızgara; kesin prizma `prism`), eşyükselti, eğim, akış (`analysis`), Delaunay ve kırıklık hattı (`delaunay`), kalite ve düzeltme (`surface`) |
| `crates/pegax-terrain` | üç boyutlu görünümün verisi (`scene`); açık çizimin arazi çalışması: ayarlar ve sonuçlar bağımlılık grafında; düzeltme (`edit`, yerle saklanır), boy ve en kesit (`section`), yüzeyi ve yolu kaydetme (`save`), yolun sonuçları (`road`); arayüzün JSON türleri burada |
| `crates/pegax-crs` | koordinat sistemleri: yerleşik TUREF/UTM ve 4047 sistemlik EPSG kütüphanesi, projeksiyonlar, Helmert |
| `crates/pegax-geoid` | TG-20 ve EGM2008 geoit yüksekliği |
| `crates/pegax-calc` | yol: KGM 2022 değerleri (`standard`), güzergâh (`alignment`), kırmızı çizgi (`profile`), tip kesit ve dever (`road`), kübaj (`earthwork`), üstyapı metrajı (`pavement`), kavşak (`junction`), temel kazısı (`pit`), arazi düzenleme (`grading`), geometri kuralları ve yatay–düşey uyum (`check`), görüş mesafesi (`sight`) |
| `crates/pegax-plot` | ölçekli pafta ve PDF: plan (tek, bölünmüş, yol boyunca), boy ve en kesit (`plan`, `section`), antet (`sheet`), hesap raporu (`report`), PDF yazıcısı ve yazı tipi |
| `crates/pegax-survey` | ölçü: nokta listesi (`points`), defter (`book`), alet dosyaları (`gsi`), en küçük kareler (`lsq`, `net`), hesap (`solve`), poligon (`traverse`), 2B dönüşüm (`transform`) |
| `crates/pegax-cadastre` | kadastro ve imar: çokgen ve küme işlemleri (`polygon`), çizgi ağından parsel (`faces`), ifraz (`split`), yanılma sınırı (`limits`), 18. madde (`arrange`) |
| `crates/pegax-pipe` | altyapı: kanal debisi ve Manning (`flow`), kanal tasarımı ve hendek (`gravity`), basınçlı şebeke (`pressure`), seyrek LDLᵀ (`sparse`) |
| `crates/pegax-project` | proje dosyası (`.pegax`, JSON): çizimin yeri ve özeti, katmanlar, sistem, arazi ve yol ayarları; kurtarma kopyası (`recovery`) |
| `crates/pegax-diff` | hakem karşılaştırıcısı |
| `app/` | arayüz; `app/src-tauri` masaüstü kabuğu |
| `referans/` | Kotlin hakem çalıştırıcısı, sentetik DXF, DWG, NCZ ve LandXML üreteçleri |
| `testdata/` | gerçek ve sentetik çizimler |

Çekirdek arayüzden bağımsızdır (ileride Android: uniffi/JNI); `crates/` içine Tauri ya da arayüz bağımlılığı girmez.

## Komutlar
- `cargo test --workspace --exclude pegaxcad`
- `./diff-test.sh [dosya…]`: hakemle karşılaştırma (JDK 21). Tolerans 1e-9; fark çıkarsa tolerans gevşetilmez, nedeni bulunur.
- `cd app && npm ci && npm run tauri dev`
- `cargo build --release -p pegax-io -p pegax-terrain --example ekran --example arazi && cd app && npm run build && npm test`: arayüz testi

## Kurallar
- Çevrilen her davranış için `testdata/`'da örneği olsun; gerçek dosyada yoksa `referans/sentetik.py`'ye (DXF), `referans/sentetik_dwg.py`'ye, `referans/sentetik_ncz.py`'ye ya da `referans/sentetik_landxml.py`'ye eklenir.
- Hakemle aynı sonuç için `sin/cos/tan/asin/atan/atan2/hypot/pow/exp/ln/sinh/cosh/atanh` yalnız `pegax_geom::math`'ten kullanılır; `f64::sin` platforma göre değişir.
- Geometri arayüze JSON ile gitmez. `wire.rs` ile `app/src/drawing/wire.ts` birlikte değişir.

## Aşamalar
0 iskelet, hakem, DXF, uygulama (**bitti**) → 1 DWG R13–2000 okuma (**bitti**) → 2 DWG 2004–2018 kabı (**bitti**) → 3 DWG 2007 (**bitti**) → 4 DWG R2000 yazma (**bitti**) → 5 NCZ okuma/yazma (**bitti**) → 6 koordinat sistemi + geoit (**bitti**) → 7 TIN (**bitti**) → 8 yol ve kübaj (**bitti**) → 9 proje dosyası (**bitti**) → 10 LandXML (**bitti**) → 11 yumurta eğrisi ve başlangıç km'si (**bitti**) → 12 istasyon eşitliği (**bitti**) → 13 bitkisel toprak sıyırma ve palye (**bitti**) → 14 otomatik kayıt ve kurtarma (**bitti**) → 15 görüş mesafesi, yatay–düşey uyum, azalan istasyon, elle dever; LandXML en kesit, dever ve boru ağı (**bitti**) → 16 çizim ve düzenleme (**bitti**) → 17 pafta ve PDF çıktısı (**bitti**) → 18 ölçü: nokta listeleri, alet dosyaları, dengeleme, poligon, dönüşüm (**bitti**) → 19 kadastro ve imar: parsel, ifraz, tevhit, kamulaştırma, 18. madde (**bitti**) → 20 altyapı: atıksu, yağmur suyu, içme suyu (**bitti**) → 21 yol genişletme, üstyapı tabakaları ve kavşak (**bitti**) → 22 tasarımın teması ve ana ekranı (**bitti**) → 23 üç boyutlu görünüm (**bitti**) → 24 kübaj, temel kazısı ve arazi düzenleme ekranları (**bitti**) → 25 katmanlar ekranı ve içe aktarma sihirbazı (**bitti**) → 26 yol ekranı (**bitti**) → 27 altyapı ekranı (**bitti**) → 28 en kesit şablonu düzenleyicisi (**bitti**) → 29 çok belgeli sekmeler (**bitti**) → 30 şartname Adım 1: arayüz ve görüntüleme (**bitti**; kalan ölçütler `docs/adim-1.md`) → 31 şartname Adım 2: komut altyapısı ve geri alma (**bitti**; kalan ölçütler `docs/adim-2.md`) → 32 şartname Adım 3: seçim ve yakalama (**bitti**; kalan ölçütler `docs/adim-3.md`) → 33 şartname Adım 4: temel çizim ve değiştirme (**bitti**; `docs/adim-4.md`)
