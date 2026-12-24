# PegaXCad+

Masaüstü harita ve inşaat CAD programı. Çekirdek Rust, uygulama Tauri 2 (TypeScript + React, WebGPU / WebGL2).

**Şu anki sürüm (Aşama 21):** DXF, DWG (R13–2018) Netcad NCZ ve LandXML (yüzey, güzergâh, en kesit, boru ağı) açma, DWG 2000 ya da NCZ olarak kaydetme; boş çizimle başlama, çizgi, yay, daire, nokta ve yazı çizme, taşıma, kopyalama, döndürme, ölçekleme, aynalama, öteleme, budama, uzatma, köşe yuvarlama, bölme, birleştirme, nesne yakalama, koordinat girişi, ölçme, sınırsız geri alma; kaydırma, yakınlaştırma, tümünü göster, katman aç/kapa, imleç koordinatı; ~4100 koordinat sistemi (TUREF, ED50, UTM, dünya) arasından seçim, imlecin WGS84 enlemi, boylamı ve geoit yüksekliği (TG-20, EGM2008); arazi: çizimdeki üçgenlerden ya da kotlu noktalardan yüzey, eşyükselti, eğim, kalite denetimi, sabit kota ya da ikinci yüzeye göre kazı/dolgu, boy ve en kesit, yüzey düzeltme (geri alınabilir), yüzeyi DWG/NCZ/LandXML olarak kaydetme; yol: güzergâh (klotoid–daire, bileşik kurp ve yumurta eğrisi, başlangıç km'si, istasyon eşitliği, azalan istasyon), kırmızı çizgi, KGM 2022 değerleriyle öneri ve geometri denetimi, kurba elle dever, duruş ve geçiş görüşü, yatay–düşey uyum, en kesitler (palyeli şev), kübaj (bitkisel toprak sıyırma dahil) ve kütle eğrisi, güzergâhı LandXML'den alma, yolu DWG/NCZ/LandXML olarak kaydetme; ölçekli pafta ve PDF çıktısı (plan, pafta bölme, yol boyunca paftalar, boy ve en kesit, antet); ölçü: nokta listesi (TXT, CSV, GNSS) alma ve yazma, Leica GSI, Sokkia SDR ve Nikon RAW dosyaları, ağ dengelemesi (yatay ve düşey, uyuşumsuz ölçü sınaması), poligon ve hata sınırları, Helmert ve afin dönüşüm; kadastro ve imar: parsel çizelgesi ve yanılma sınırı, ifraz, tevhit, kamulaştırma, 18. madde (DOP ve dağıtım cetveli); altyapı: atıksu ve yağmur suyu kanalı (debi, çap, eğim, akar kotu, boy kesit, metraj), içme suyu şebekesi (basınç, depo, pompa), planı ve kesiti çizime, boruları LandXML'e yazma; yolda üstyapı tabakaları ve metrajı, ek şerit ve cepler; kavşak: köşe yuvarlama, dönel kavşak, görüş üçgeni, alan ve tabaka metrajı; çalışmayı proje dosyasında (.pegax) saklama; otomatik kayıt ve çökmeden sonra kurtarma; .pegax dosyasını çift tıklayarak açma.

## Kurulum paketi
GitHub → **Actions** → son başarılı **CI** → **Artifacts** → `PegaXCad-msi`.

## Geliştirme
Gerekenler: Rust (stable), Node 22. Windows'ta ayrıca Visual Studio C++ Build Tools; Linux'ta `libwebkit2gtk-4.1-dev librsvg2-dev`.

```bash
cd app && npm ci && npm run tauri dev
```

## Testler
```bash
cargo test --workspace --exclude pegaxcad
```
```bash
./diff-test.sh
```
İkincisi Kotlin motorunu hakem olarak çalıştırır (JDK 21, bash; Windows'ta WSL). Biçim: [docs/kanonik-json.md](docs/kanonik-json.md).

## Belgeler
[CLAUDE.md](CLAUDE.md) ilkeler ve düzen · [KAYNAK.md](KAYNAK.md) Kotlin kaynakları

## Üçüncü taraf
DWG okuyucu ve yazıcı ACadSharp'tan (MIT) uyarlanmıştır: [third_party/ACadSharp-LICENSE.txt](third_party/ACadSharp-LICENSE.txt).
`testdata/sample_AC10*.dwg` dosyaları ACadSharp'ın örnek çizimleridir (aynı lisans).
Matematik işlevleri fdlibm'den uyarlanmıştır (Copyright © 1993 Sun Microsystems, Inc.).
PDF'lere gömülen yazı tipi Liberation Sans'tır (SIL OFL 1.1): [third_party/LiberationSans-OFL.txt](third_party/LiberationSans-OFL.txt).
