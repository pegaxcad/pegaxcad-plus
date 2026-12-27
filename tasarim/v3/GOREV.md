# PegaXCad+ 0.3: görev tanımı

Bu dosya tek seferde yapılacak işin tamamıdır. Kaynakların önceliği: bu dosya, `docs/SARTNAME.md`, `tasarim/v3/ekranlar`, `tasarim/v2`. Çelişirse önde gelen geçerlidir. `CLAUDE.md`'deki ilkeler (hesap önce gelir, her şey dinamik, hakemle bit bit karşılaştırma) aynen sürer.

| Dosya | İçerik |
|---|---|
| `ekranlar/NN-*.png`, `.html` | Hedef ekranlar. Ölçü ve stil HTML'den okunur |
| `isler.csv` | 169 iş: modül, grup, ad, açıklama, durum (`var` ya da `yeni`), simge |
| `simgeler/` | 16 ve 32 px SVG; `kullanim.csv` hangi düğmede durduğunu söyler |
| `referans/` | Örnek girdiler, beklenen sonuçlar ve bunları üreten deneme kodu |

## 0. Çalışma kuralları

1. **Soru sorma, onay bekleme.** Bu dosyada yanıtı olmayan bir karar çıkarsa mühendislikte en güvenli, kullanıcıda en az şaşırtan seçeneği uygula ve `docs/v3.md` dosyasının "Verilen kararlar" bölümüne bir satır yaz.
2. İşi Bölüm 1'den 8'e sırayla yap. Her bölüm bitince testleri koş, kaydet (commit) ve dala gönder. `docs/v3.md` içinde her işin durumunu tut (yapıldı, yapılamadı ve nedeni). Oturum kesilirse "devam et" denince bu dosyadan kaldığın yeri bul.
3. `main` dalına doğrudan yazma, birleştirme yapma, geçmişi zorla değiştirme (force push), sürüm yayımlama. Bitince bir PR aç; birleştirmeyi kullanıcı yapacak.
4. Var olan hiçbir komut, kısayol, makro ya da dosya okuma yeteneği kaybolmaz. Var olan testlerin denetlediği koşulu gevşetme. Düğmenin yeri değiştiği için kırılan arayüz testinde yalnız yer bilgisi güncellenir.
5. Ekrana örnek sayı yazma. Tasarımdaki sayılar `referans/` verisinden gelir; programda hepsi hesaptan çıkar.
6. Yapılamayan işi "bitti" diye yazma. Düğmesi basılamaz durumda "Hazırlanıyor" ipucuyla durur ve sonuç listesinde adıyla geçer.
7. GPL lisanslı koda bakma, kopyalama. Yeni bağımlılık MIT, Apache-2.0, BSD ya da benzeri olur; lisansı kurulum paketine girer.
8. `isler.csv`'deki `var` işareti kod okunarak konmuştur. Gerçekte eksikse `yeni` say ve yaz.
9. `claude/beautiful-curie-dyg8fx` dalında `main`'de olmayan üç test kaydı var. Yeni dala önce onları al.
10. Müşteri çizimi, anahtar ya da parola depoya girmez.

## 1. Kendi dosya biçimimiz

Karar: programın kendi dosyaları vardır. **Kaydet her zaman `.pegax` yazar.** DWG, DXF, NCZ, LandXML ve KML yalnız **Aç** ve **Dışa aktar** altındadır. Netcad'in KTB ve KSE dosyaları yazılmaz, menüde adı geçmez.

| Uzantı | İçerik |
|---|---|
| `.pegax` | Bütün proje: çizimin kendisi, yüzeyler, yollar, kazılar, kübaj, paftalar, görünüm takımları |
| `.pegaxyol` | Tek yol: güzergâh, kırmızı çizgi, tip kesit, şev kuralları, dever, istasyon |
| `.pegaxyuzey` | Tek yüzey: noktalar, üçgenler, kırık hatlar, sınırlar, düzeltme listesi |
| `.pegaxkazi` | Tek kazı: alanlar, platformlar, aşamalar, kenar tanımları |
| `.pegaxsablon`, `.pegaxkatman`, `.pegaxtus`, `.pegaxayar` | Bugünkü gibi kalır |

- `.pegax` bugün çizimi dışarıdan okuyor. Artık çizim dosyanın içindedir: dış DWG ya da NCZ silinse de proje açılır.
- Biçim: bölümlü ikili kap; sihirli imza, sürüm, bölüm dizini, her bölümde sağlama toplamı ve sıkıştırma. Çizim bölümü belge modelinin kayıpsız hâlidir (kimlikler, çizim sırası, kilit, ek veri, bağlı etiketler, bilinmeyen alanlar dâhil). Bilinmeyen bölüm okunurken atlanır, kaydederken korunur.
- Kayıt güvenli olur: geçici dosyaya yaz, diske işle, sonra yer değiştir. Yarıda kesilen kayıt eski dosyayı bozmaz.
- Eski (sürüm 1 ve 2) `.pegax` dosyaları açılır; ilk kayıtta yeni biçime geçer ve eskisi `.yedek` olarak yanında kalır. Çizimi bulunamayan eski proje için bugünkü yol sürer.
- DWG ya da NCZ açılınca adı "… (içe aktarıldı)" olan yeni proje doğar; özgün dosyanın üstüne yazılmaz.
- Windows dosya ilişkisi dört yeni uzantı için kurulur. Çift tıklanan `.pegaxyol`, `.pegaxyuzey`, `.pegaxkazi` açık projeye eklenir, proje yoksa yenisi açılır.
- Koordinat sistemi parça dosyalarında da yazılıdır; projeninkinden farklıysa dönüştürme önerilir, sessizce eklenmez.

Kabul: 1 milyon nesneli çizim kaydedilip açılınca belge aynı kalır; kayıt sırasında süreç öldürülünce eski dosya açılır; dış çizim silinince proje açılır; eski örnek projelerin hepsi açılır.

## 2. Ana çerçeve (ekran 13, 14)

Hedef AutoCAD ve Civil 3D düzenine yakın, sakin bir ekrandır. Simge, renk ve ad bize özgüdür; onların simgesi ya da görünümü kopyalanmaz.

- Başlıkta sol üstte çalışma alanı seçici: **Harita ve inşaat** (ilk açılışta bu) ve **Çizim**. Son seçim hatırlanır. Var olan "çalışma alanı" kayıtları korunur, seçicinin altında listelenir.
- Sekmeler. Harita ve inşaat: Giriş, Ekle, Açıklama, Değiştir, Analiz, Görünüm, Yönet, Çıktı, Ölçü. Çizim: Giriş, Ekle, Açıklama, Görünüm, Yönet, Çıktı.
- Bağlam sekmesi: ağaçtan ya da çizimden bir yüzey, yol, kazı, parsel ya da nokta seçilince en sağda kendi sekmesi açılır: "Yüzey: Mevcut zemin", "Yol: Vadi yolu", "Kazı: Site kazısı", "Nokta: 56 seçili". Seçim kalkınca kapanır.
- Solda tek proje ağacı (252 px, kapanabilir). Yüzeyler, yollar, kazılar, nokta grupları, boru ağları, kesit hatları, paftalar. Özellikler ve Katmanlar sağ kenarda kapalı durur; tıklanınca açılır, iğnelenince kalır.
- Altta Model ve pafta sekmeleri, komut satırı ve yalnız simgeli durum çubuğu.
- Seyrek komutlar grup adının okundadır.
- Tasarımlarda dosya sekmesi `.dwg` yazıyor; programda projenin adı `.pegax` uzantısıyla yazılır.
- Eski grupların yeni yeri aşağıdadır. `docs/tasarim-v2-komutlar.md`'deki 408 komutun hepsi yerleşir; yeni tablo `docs/v3-komutlar.md`'ye programdan üretilir ve test, yeri olmayan komut bulursa kalır.

| Bugünkü grup | Harita ve inşaat | Çizim |
|---|---|---|
| Giriş › Seçim, Çizim › Pano | Giriş › Seç, Pano | Giriş › Seç, Pano |
| Çizim › Çizgiler, İşaret | Giriş › Çiz | Giriş › Çiz |
| Çizim › Taşıma, Biçim, Çizim sırası; Giriş › Değiştir | Değiştir (en sık altısı Giriş'te) | Giriş › Değiştir |
| Çizim › Yazı, Ölçü ve etiket | Açıklama | Açıklama (yazı ve ölçü Giriş'te de) |
| Giriş › Katman ve özellik | Giriş › Katman | Giriş › Katman, Özellik |
| Giriş › Blok | Ekle › Blok | Ekle › Blok |
| Harita › Veri, Referanslar | Ekle › Veri, Referans | Ekle › Referans |
| Harita › Ölçme, Ölç, Kadastro | Ölçü; Kadastro Analiz'de de | Yönet › Ölç |
| Harita › Arka plan | Görünüm › Arka plan | Görünüm › Arka plan |
| Arazi, Yol, Altyapı, Yapı | Giriş › Yüzey, Yol, Kazı, Boru, Yapı oluşturma düğmeleri; ayrıntı bağlam sekmesinde | Çalışma alanı değiştirilerek |
| Metraj ve hakediş | Analiz › Hacim, Karşılaştır | Yönet › Karşılaştır |
| Pafta | Çıktı | Çıktı |
| Görünüm › Pencereler, Gösterim, Yalıtma, Kayıtlı görünümler, Yakınlaştırma, Kipler | Görünüm | Görünüm |
| Görünüm › Program, Çalışma alanları; Dosya menüsünün araçları | Yönet | Yönet |

- **Küçük ekran:** 1366 × 768'de her düğme erişilir, hiçbir panelin alt düğmesi kesilmez. Paneller kayar, "Uygula" satırı altta sabit durur. Şerit sağdan küçülür. %100, %125 ve %150 ölçekte denenir.
- **Sağ tık:** yüzey, üçgen, nokta, yol, some, düşey some, kazı alanı, kazı kenarı, etiket ve ağaç satırı için kendi menüsü; ilk satır son komutun yinelenmesidir. "Kısa sağ tık Enter" ayarı bozulmaz.
- **Kısayol:** bütün yeni işler komut kaydındadır, Türkçe kısa adı ve İngilizce karşılığı vardır, Ctrl+K'da bulunur. Var olan tuşlarla çakışmaz.
- Bütün metinler i18n'de Türkçe ve İngilizce durur.

## 3. Nokta işlemleri (ekran 23, 25)

`Y` doğu, `X` kuzeydir. Her toplu iş önizlenir ve tek adımda geri alınır.

- **Toplu işlem paneli:** işlemler sırayla dizilir, sırası değiştirilir, tek tek kapatılır. Tablo eski ve yeni değeri yan yana verir. Plan sonucu gösterir. "Uygula" hepsini tek adım yazar.
- Koordinat: Y ile X'i değiştir; ötele (ΔY, ΔX); basamağa yuvarla (mm, cm, dm).
- Kot: ekle, çıkar; aynı kotu ver; seçilen yüzeyden al (yüzey dışında kalan değişmez, sayılır); yanındaki yazıdan al (uzaklık sınırı ayarlanır, iki aday varsa atanmaz); çarp; sil. Kotsuz nokta 0 sayılmaz.
- Ad: yeniden numarala (önek, başlangıç, artım, basamak doldurma, sıra: listedeki, kuzeyden güneye, batıdan doğuya, en yakın komşu); önek, sonek; bul ve değiştir; yazıdan al. Çizimde var olan adla çakışırsa uygulanmaz, çakışanlar gösterilir.
- Kod: toplu ver.
- Üretme: çizgi köşelerinden, çizgi boyunca aralıkla, yüzeyden ızgara.
- Seçme ve denetim: aynı yerdekiler (1 mm, ilki kalır), aynı adlılar, kotsuz ya da sıfır kotlular, yüzeye uymayan kot (Bölüm 5'teki şüpheli kot ölçütü).
- Nokta tablosu: hücre yerinde değişir, sütuna göre sıralanır, çizimle iki yönlü seçilir, 100 000 satırda akıcıdır.
- Özgün değer: aletten ya da GNSS'ten gelen noktanın ilk Y, X, kot ve adı noktada saklanır, "özgün değere dön" komutu vardır.
- İçe alırken doğu ile kuzeyin ters olduğu anlaşılırsa bugünkü uyarı tek tıkla düzeltmeye bağlanır.

Kabul: `referans/nokta/ham.csv` dosyasına Y–X değiştir, ötele (+0.120, −0.085), kota +1.250 ve "P." 101'den numaralama uygulanınca `beklenen.csv` 1 mm içinde çıkar. (Sıra: düzeltilmiş koordinatla önce `yuvarla(X/9)` büyükten küçüğe, sonra Y küçükten büyüğe; test bu sırayı elle verir.)

## 4. Etiketler, kalınlık ve imleç (ekran 24, 26)

- **Etiketler ekrandadır, çizime karışmaz.** Ayrı ayrı açılır: nokta adı, kotu, kodu; kenar uzunluğu, çizgi köşe kotu, semt ve eğim; alan adı, alan (m²); üçgen köşe kotu. Yazı ekranda sabit boydadır, boyu ayarlanır, çakışan gizlenir, yaklaştıkça çoğalır. Nesne değişince aynı karede değişir.
- Alan adı sırası: verilen ad, ada/parsel, içindeki yazı.
- "Çizime yaz" seçilen etiketleri bağlı etiket olarak çizime ekler.
- Etiket takımları: Sade, Arazi, Parsel, Kontrol; kullanıcı kendi takımını kaydeder.
- Kalınlık: gerçek çizgi kalınlığı (bugünkü) ve seçileni kalın gösterme (1–8 px).
- **İmleç paneli** Görünüm sekmesinin başındadır; `İMLEÇ` (`CURSOR`) komutuyla da açılır. Boy (%0–100; 100 "sonsuz"), kalınlık (1–4 px), görünürlük, renk (Oto: çizim zeminine göre siyah ya da beyaz), seçim kutusunun boyu ve rengi, yakalama uzaklığı, yakalama işaretinin boyu ve rengi, yanında kot, sonsuzun yalnız komutta olması, döndürülmüş görünüme uyma, varsayılana dön. Değişiklik anında görünür.
- "Sonsuz imleç" ayrı bir aç/kapa komutudur, eski boyu hatırlar.
- Durumlar: boşta artı ve kutu; nokta isterken artı; nesne isterken kutu; silerken kırmızı; kilitli katmanda gri ve kilit.
- Takımlar: Küçük, Orta, Sonsuz, Büyük ekran ve kullanıcının kaydettikleri.

Kabul: 1 milyon nesnede imleç ve etiketler açıkken kare süresi hedefi bozulmaz.

## 5. Yüzey modülü (ekran 15, 16)

- Bir projede birden çok **adlı yüzey**. Her birinin kaynakları, kırık hatları, sınırları, stili ve düzeltme listesi ayrıdır.
- Kaynak: noktalar, nokta grubu, 3B çizgiler, eşyükselti eğrileri, hazır üçgenler, LandXML. Eğriden kurarken aynı eğri üstünde kalan düz üçgenler ara noktayla giderilir.
- Sınırlar: dış sınır, delik, gizleme. Kırık hat ekle, çıkar; kırık hat kotlarını iki uçtan eğimle doldur.
- Üçgen: ekle, sil, kenar çevir. Nokta: ekle, taşı, yüzeyden çıkar, kotunu değiştir. Yüzey: yükselt, alçalt (tamamı ya da alan içi), birleştir (üste gelen geçerli), sadeleştir (en çok düşey sapma ile).
- **Denetle ve otomatik düzelt.** Önce önizleme, sonra uygulama. Her düzeltme listeye yazılır, tek tek geri alınır. Kırık hatta dokunulmaz, ölçü noktası silinmez, kotu değişmez.
  1. Uzun kenar: yalnız dıştan içeri kesilir (`sf::trim`).
  2. Sivri kot: nokta yüzeyin dışında tutulur.
  3. Düz üçgen: kenar çevrilir; yetmezse sırt ya da dere çizgisine enterpolasyonla nokta eklenir ve "üretilmiş" diye işaretlenir.
  4. İnce üçgen: içeride kenar çevrilir. Yalnız dış kenardaki silinir. **İçeride üçgen silinmez**, çünkü delik açar ve hacmi bozar. PegaXCAD'in Android sürümü siliyor; bu davranış bilinçli olarak taşınmaz, `CLAUDE.md`'ye yazılır.
  5. Şüpheli kot: komşulara göre sıralanır, karar kullanıcınındır, kendiliğinden düzeltilmez.
- Şüpheli kot ölçütü: noktanın iki halka komşusuna, nokta dışarıda bırakılarak, ağırlıklı ikinci derece yüzey uydurulur (ağırlık `exp(−(d/h)²)`, `h` ortanca uzaklık). Artık, gürbüz ölçeğe (`1.4826 × ortanca|artık|`) bölünür. Kırık hat ve dış kenar noktaları ayrı değerlendirilir. Örnek: `referans/yuzey/supheli_kot.py`.
- Uygulamadan önce hacim etkisi gösterilir.
- Eğri: ara ve ana aralık, yarım eğri, yumuşatma (eğriler kesişmez; kesişecekse yumuşatma o yerde azalır), kot yazma, stil, çizime işleme.
- Analiz: kot renkleri ve lejant, eğim, bakı, su akışı (tıklanan noktadan en dik iniş), istatistik, kontrol noktalarıyla karşılaştırma (en büyük, ortalama, karesel ortalama fark).
- Dışa aktarılan üçgen modeli sade çıkabilir: çakışık noktalar birleşir, ince ve aynı düzlemdeki üçgenler azalır; sapma sınırı yazılır.

Kabul: `referans/yuzey/girdi.json` ile adım adım üçgen, köşe ve alan `beklenen.json`'daki gibi çıkar (alan ±0.05 m²; düz üçgene nokta ekleme kapalıyken). Şüpheli kot listesinin ilk sırasında bilerek konan −2 m hatalı nokta durur, beklenen kot 108.18 ± 0.02 olur. Rastgele 100 yüzeyde otomatik düzeltme delik açmaz.

## 6. Yol modülü (ekran 17, 18, 19)

- Bir projede birden çok **adlı yol**. Bugünkü `Option<Road>` listeye döner; eski projedeki yol ilk satır olur. Her yolun hesabı ayrı düğümdür, birini değiştirmek ötekini hesaplatmaz.
- **Tek km imleci:** plan, boy kesit ve en kesit aynı km'yi gösterir; birinde gezince üçü birlikte kayar.
- **Uygunluk bantları:** boy kesitin altında yatay kurp, dever, düşey kurp (K), duruş görüşü, su akışı (az eğim). Renk kural sonucundandır; tıklanınca kuralı ve KGM'deki yerini söyler, varsa düzeltme önerir.
- **Taşırken değişen:** some ya da düşey some sürüklenirken kazı, dolgu ve kazı fazlası önceki ve yeni değeriyle görünür.
- Güzergâh: çizimdeki çizgi ve yaylardan al (yaylar kurp, kırıklar some olur); sıfır çizgisi (verilen en büyük eğimle iki nokta arasında arazi üstünde yol arar, sonuç taslaktır); ölçülmüş noktalardan en küçük kareler ekseni, artıklarıyla; noktadan geçen kurp.
- Profil: K ya da R ile düşey kurp; kot sabitle (km ve kot kilitlenir, kırmızı çizgi oradan geçer, olmuyorsa nedeni söylenir); eğim kilitleme.
- Tip kesit: şerit, banket, refüj yanında kaldırım, otopark, bordür, yeşil bant parçaları. Km aralığına atanır, aralıklar arasında geçiş boyu vardır. "Plandan ata": eksene dik ölçülen kenar uzaklıklarından her km için tip bulur, emin olmadığını listeler.
- **Şev kuralları:** `cut_slope` ve `fill_slope` tek değerdi. Yerine sıralı kural takımı gelir: koşul (zemin tabakası, kazı ya da dolgu yüksekliği, km aralığı, yan) ve sonuç (şev, basamak, palye). Kaya üstü bir yüzey ya da zeminden sabit derinliktir. Yer yetmezse: kamulaştırma sınırını aşan yanda en az yükseklikte istinat duvarı, 0.5 m adımla. Eski iki değer iki kurallı takıma çevrilir ve sonuç bit bit aynı kalır. Şev yatay:düşey yazılır. Hazır takımlar "örnek" diye adlanır ve zemin raporu uyarısı taşır.
- Hangi km'de hangi kuralın uygulandığı sol ve sağ yan için şerit hâlinde gösterilir.
- Yol ağı: yolu bağla (uç kotu ve isteğe bağlı eğimi ana yolun kaplamasını izler; ana yol değişince yenilenir, döngü reddedilir); yolu böl; iki yolu birleştir (km ve kot korunur).
- Seçenek karşılaştır: aynı yolun kopyaları yan yana; uzunluk, kazı, dolgu, kural ihlali.
- Toprak sınıfı (tabakaya göre), depo ve ariyet noktaları kütle eğrisine girer.
- As-built: vaziyet planındaki eksen, kenar ve kot yazılarından yol kurar; km atar, 20 m'de bir (ayarlanır) kesit çıkarır, uygulama projesiyle farkı verir. Km yazısı ya da yol adı yoksa taslak ad ve km verir, bunları işaretler.
- Kamulaştırma: şev ucundan verilen payla sınır, parsel parsel alan.
- Pafta: yol boyunca plan, boy ve en kesit bugünkü şablonlarla.

Kabul: `referans/yol` üç durum (`eski`, `yeni`, `duzeltilmis`) kazı ve dolguyu `beklenen.json` ile 0.1 m³ içinde verir. `yeni` durumda 0+270–0+360 dere kurbu hatası çıkar (K 14.03, en az 15), öneri kurp boyunu 100 m yapar ve hata kalkar. Şev kuralları örneği kazı 38 338.8, dolgu 14 104.9 m³ verir (±%0.2); 0+640'ta sağ duvar 4.5 m olur.

## 7. Kazı modülü (ekran 20, 21, 22)

"Temel kazısı" ve "Arazi düzenleme" tek modülde birleşir. Komut kimlikleri (`pit`, `grading`) kalır, ikisi de yeni modülü ilgili aşamasında açar. Simülasyon ve taşıma planı korunur.

- Bir kazıda çok **alan** (temel, platform, hendek) ve sıralı **aşamalar** (hazır: 1 Terasman, 2 Temeller, 3 Geri dolgu; eklenir, silinir, sırası değişir). Her aşama bir öncekinin yüzeyinden başlar; aynı toprak iki kez sayılmaz.
- Aşamanın yüzeyi: alanların kazı yüzeylerinin en altı, dolgu yüzeylerinin en üstü. Kesişen alanların ortak hacmi bir kez sayılır ve ayrı satırda gösterilir.
- **Çizimden topluca al:** katman ve kot yazısı kalıbı (varsayılan `TEMEL_ALAN` ve `KK`) seçilir; yazı içinde bulunduğu kapalı çizgiye bağlanır. Aynı değerli yinelenen yazı tektir. Yazısı olmayan ve farklı kotlu alan alınmaz, listede bekler; kullanıcı kotu yazar ya da seçer. Katman panelindeki var olan eşleştirme kodu kullanılır.
- Alan: taban kotu, grobeton, çalışma payı, kademeli taban (alt alanlar), kotları topluca değiştirme.
- **Kenar düzenle:** her kenara ayrı şev, çok palye, iksalı dik kenar (boy ve alan çıkar), rampa (genişlik, eğim, yön). Köşede farklı şevler sürekli birleşir. Yol modülündeki şev kuralları burada da geçerlidir.
- Yol terasmanı: yolun kırmızı kotundan üstyapı kalınlığı düşülerek aşamaya girer; tip kesitten gelir, elle değişebilir.
- Hendek: boru ya da duvar çizgisi boyunca taban genişliği, taban kotu ve şevle.
- Geri dolgu: kazı hacminden yapı ve grobeton hacmi düşülür.
- Ara alım: proje, uygulama ve sahadaki ölçü yüzeyi arasında; yapılan, kalan ve fazla kazı ayrılır.
- Denetim: parsel aşımı (yer, miktar, öneri), kotsuz ya da çift kotlu alan, zeminin dışına taşma, 1.5 m'den derin dik kenarda iksa uyarısı (yönetmelik yorumu değil, hatırlatma).
- Çıktı: alan alan ve aşama aşama kübaj cetveli; kazı planı paftası (kot, şev taraması, çizelge); aplikasyon noktaları; sade üçgen model; kesit seti.

Kabul: `referans/kazi/girdi.json` ile `beklenen.json` çıkar. Doğal zeminden altı temel tek tek bugünkü motorla aynı kalır. Terasman kazısı 8 591.8, dolgusu 1 108.7, birleşik temel 15 459.3, geri dolgu 3 172.2 m³ (±%0.2). Blok F'nin doğu şevi parseli 0.52 m aşar; iksalı dik kenarda temel 15 343.7 m³ olur. Taban kotu değişince cetvel, plan ve kesit birlikte yenilenir.

## 8. Kapanış

1. Kesişen işleri dene: nokta kotu değişince yüzey, yol, kazı ve etiket birlikte yenilenir; geri alınca hepsi eskisine döner.
2. 1366 × 768 ve 1920 × 1080'de 14 ekranın görüntüsünü al, tasarımla yan yana koy (`docs/v3/`). Taşma, kesilme ve üst üste binme kalmasın.
3. Sürüm 0.3.0. CI'ın bütün işleri yeşil olmalı ve `PegaXCad-msi` üretilmeli. Kırmızıysa düzelt, sonra bitir.
4. `CLAUDE.md`'yi yeni düzene göre güncelle, artık geçerli olmayan satırları çıkar.
5. PR açıklaması ve son mesaj Türkçe ve kısa olsun: `isler.csv`'deki her işin sonucu (yapıldı, yapılamadı ve nedeni), verilen kararlar, `.msi` dosyasının nereden indirileceği ve kullanıcının bilgisayarında deneyeceği 15 maddelik liste.
