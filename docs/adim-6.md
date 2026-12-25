# Adım 6 planı: yazı, ölçü ve bloklar (Bölüm 10; Bölüm 9'un bloklar tablosu)

Referans dosyalar (Bölüm 9'un ikinci tablosu) Adım 8'dedir.

## Yapı
1. **Not nesnesi** (`pegax_model::note`). Ölçü, işaret çizgisi, tablo ve akıllı sembol tek türdür: tanım noktaları, biçem adı ve yazısı saklanır; çizgisi ve yazısı bunlardan üretilip adsız bir bloğa konur. Çizim, seçim, yakalama, pafta, NCZ ve DWG kaydı böylece hazır blok yolundan geçer. DWG'de blok yerleşimi olarak durur; canlı hali proje dosyasındadır.
2. **Bağ** (`pegax_edit::tie`). Notun her tanım noktası bir nesnenin köşesine, ortasına, merkezine ya da çevresine bağlanır. Kaynak değişince not aynı adımda yeniden üretilir. Kaynak silinirse not kalır, bağı kopmuş diye işaretlenir.
3. **Bağlı etiket** (`link`) genişler: nokta ve kenar etiketi, `{ALAN:2}` biçimli alanlar, etiket stili, çakışmasız yerleşim, yeni nesneye kendiliğinden etiket.
4. **Blok** tanımı değişince yerleşimler aynı adımda yeniden yazılır; geri alma tanımı da geri getirir. Öznitelik tanımı (ATTDEF) okunur, saklanır, yazılır. Dinamik blok görüntüsüyle okunur, parametresi yazılamadığı kayıttan önce söylenir.
5. **Arazi uzunluğu** projenin koordinat sisteminden (ölçek katsayısı) ve kottan bulunur; bağımsız denetimi elipsoit üzerindeki jeodezik hesaptır.

## Testler
| No | Konu |
|---|---|
| T9.01 | Blok tanımla: ad, taban noktası, nesneler; kaynak nesneler bloka çevrilir ya da kalır |
| T9.02 | Blok ekle: önizleme; ölçek, dönüş ve aynalama ekleme sırasında |
| T9.03 | Blok kütüphanesi: klasördeki dosyalar, arama, önizleme, sürükleyip bırakma, başka çizimde kullanma |
| T9.04 | Öznitelikler: eklerken sorulur, sonradan düzenlenir; tabloya ve CSV'ye aktarılır |
| T9.05 | Blok düzenleyici: yerinde düzenleme bütün kopyalara yansır, tek adımda geri alınır |
| T9.06 | Dinamik blok okunur, görünümü korunur; DWG kaydından önce uyarı |
| T9.07 | Göreceli katman: içerik geçerli katmana göre kendi katmanlarına gider |
| T9.08 | Akıllı semboller: noktadan ve yüzeyden kot, iki noktadan eğim, nirengi; kaynak değişince aynı adımda yenilenir |
| T9.09 | Bağlantı: nesneye bağlı sembol nesneyle taşınır |
| T9.10 | Harita sembol seti; nokta koduna göre kendiliğinden yerleşim |
| T9.11 | DWG'den okunan her blok tanımı ve öznitelik, DWG'ye yazılıp okununca aynıdır (bütün örnek dosyalar) |
| T10.01 | Tek satırlı yazı: yer, yükseklik, açı, hizalama |
| T10.02 | Çok satırlı yazı düzenleyicisi: kalın, italik, altı çizili, renk, sekme, girinti, numaralı liste, sütun, özel karakter; çift tıkla düzenleme |
| T10.03 | Yazı stili: yazı tipi, yükseklik, genişlik oranı, eğim; değişince yazılar yenilenir; standart paketle gelir |
| T10.04 | Alanlar: `{ALAN}`, `{KOT}`, `{TARIH}`, `{PROJE_ADI}` canlıdır |
| T10.05 | Bul ve değiştir: yazı, öznitelik, tablo, ölçü; seçim içinde; tek adım |
| T10.06 | Yazım denetimi: Türkçe ve İngilizce, öneri ve düzeltme |
| T10.07 | Tablo: hücre düzenleme, formül, Excel'den yapıştırma |
| T10.08 | Nesneye bağlı tablo: koordinat özeti ve kübaj tablosu kaynakla yenilenir |
| T10.09 | İşaret çizgisi: birden çok kol, ok tipi, yazı ya da blok; tutamaçtan kol ekle ve sil |
| T10.10 | Bağlı etiket: parsel (ad, alan), nokta (ad, kot), kenar (uzunluk, semt), boru (çap, eğim) |
| T10.11 | Parsel köşesi taşınınca etiket aynı karede doğru değeri gösterir |
| T10.12 | Etiket stilleri: özellik, ondalık, birim, konum; projede ve standart pakette |
| T10.13 | 5000 nokta etiketi 1 s içinde çakışmasız yerleşir; çakışan sayısı raporlanır; elle taşınan yerinde kalır |
| T10.14 | Toplu etiketleme; yeni nesne kendiliğinden etiketlenir (seçenek) |
| T10.15 | Akıllı ölçü: çizgide doğrusal, dairede çap ve yarıçap, iki çizgide açı; önizlemeli |
| T10.16 | Ölçü türleri: yatay, dikey, hizalı, döndürülmüş, açı, yay uzunluğu, yarıçap, çap, koordinat, taban çizgisinden, zincir |
| T10.17 | Ölçü stili: ok, yazı, birim, tolerans, ölçek; değişince ölçüler yenilenir |
| T10.18 | İlişkili ölçü: nesne değişince değer ve yer değişir; bağı kopan işaretlenir |
| T10.19 | Harita ölçüleri: toplu kenar ölçüsü, semt–mesafe, eğim yüzdesi, kot farkı |
| T10.20 | Düzlem ya da arazi uzunluğu seçilir; düzeltme bağımsız jeodezik hesapla karşılaştırılır |
| T10.21 | Kısayollar I, B, T/MT, DT, DIM, MLD çalışır (T2.10 kapanır) |
