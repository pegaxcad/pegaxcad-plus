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

### Şartname Adım 1 (arayüz ve görüntüleme)
```bash
cd app && npm run build && npm run test:adim1
```
```bash
cd app && npm run test:milyon
```
```bash
cd app/src-tauri && cargo build --release --features tauri/custom-protocol && ../tests/adim1-acilis.sh
```
Sonuçlar ve ölçülen değerler: [docs/adim-1.md](docs/adim-1.md).

### Şartname Adım 2 (komutlar ve geri alma)
```bash
cd app && npm run build && npm run test:adim2
```
```bash
cargo test -p pegax-project --test gerial
```
Sonuçlar: [docs/adim-2.md](docs/adim-2.md).

### Şartname Adım 3 (seçim ve yakalama)
```bash
cd app && npm run build && npm run test:adim3
```
```bash
cargo test -p pegax-edit --test secim && cargo test -p pegax-project --test yakalama
```
```bash
cargo run --release -p pegax-edit --example sure 1000000
```
Sonuçlar: [docs/adim-3.md](docs/adim-3.md).

### Şartname Adım 4 (temel çizim ve değiştirme)
```bash
cd app && npm run build && npm run test:adim4
```
```bash
cargo test -p pegax-edit --test cizim --test degistir && cargo test -p pegax-project --test bagli
```
Sonuçlar: [docs/adim-4.md](docs/adim-4.md).

### Şartname Adım 5 (katmanlar ve özellikler)
```bash
cd app && npm run build && npm run test:adim5
```
```bash
cargo test -p pegax-edit --test katman && cargo test -p pegax-project --test standart
```
Sonuçlar: [docs/adim-5.md](docs/adim-5.md).

### Şartname Adım 6 (yazı, ölçü ve bloklar)
```bash
cd app && npm run build && npm run test:adim6
```
```bash
cargo test -p pegax-edit --test not && cargo test -p pegax-project --test not && cargo test -p pegax-dwg --test blok
```
Sonuçlar: [docs/adim-6.md](docs/adim-6.md).

### Şartname Adım 7 (harita nesneleri, veri alışverişi, ölçme, koordinat)
```bash
cd app && npm run build && npm run test:adim7
```
```bash
cargo test -p pegax-project -p pegax-survey -p pegax-crs -p pegax-exchange
```
Sonuçlar: [docs/adim-7.md](docs/adim-7.md).

### Şartname Adım 8 (referanslar, pafta ve çıktı)
```bash
cd app && npm run build && npm run test:adim8
```
```bash
cargo test -p pegax-project --test referans --test pafta && cargo test -p pegax-plot
```
Sonuçlar: [docs/adim-8.md](docs/adim-8.md).

### Şartname Adım 9 (şablon, özelleştirme, veri güvenliği, performans)
```bash
cargo build --release -p pegax-project --example basarim
```
```bash
cd app && npm run build && npm run test:adim9
```
```bash
cargo test -p pegax-project --test paket --test guvenlik --test karsilastir && cargo test -p pegax-io --test denetim
```
```bash
./basarim.sh
```
Sonuçlar: [docs/adim-9.md](docs/adim-9.md). Örnek eklenti: [testdata/eklenti/ornek.js](testdata/eklenti/ornek.js).

### Şartname Adım 10 (3B görünüm, artan hesap, modüller)
```bash
cd app && npm run build && npm run test:adim10
```
```bash
cargo test -p pegax-tin --test artan && cargo test -p pegax-project --test sahne --test gerial
```
Sonuçlar: [docs/adim-10.md](docs/adim-10.md).

**Test donanımı** (süre ölçümleri): bulut sanal makinesi, Intel Xeon 2.30 GHz, 4 çekirdek, 16 GB bellek, Ubuntu; ekran kartı yoktur, çizimi işlemci yapar (SwiftShader, WebGL2). Süre testinin çizimi 1 000 000 nesneli, 54 MB'lık bir DXF'tir. Ekran kartlı Windows bilgisayarda ölçülmemiştir.

## Belgeler
[docs/SARTNAME.md](docs/SARTNAME.md) şartname · [CLAUDE.md](CLAUDE.md) ilkeler ve düzen · [KAYNAK.md](KAYNAK.md) Kotlin kaynakları

## Üçüncü taraf
DWG okuyucu ve yazıcı ACadSharp'tan (MIT) uyarlanmıştır: [third_party/ACadSharp-LICENSE.txt](third_party/ACadSharp-LICENSE.txt).
`testdata/sample_AC10*.dwg` dosyaları ACadSharp'ın örnek çizimleridir (aynı lisans).
Matematik işlevleri fdlibm'den uyarlanmıştır (Copyright © 1993 Sun Microsystems, Inc.).
PDF'lere gömülen yazı tipi Liberation Sans'tır (SIL OFL 1.1): [third_party/LiberationSans-OFL.txt](third_party/LiberationSans-OFL.txt).
PDF altlığı ve sayfa görüntüsü hayro iledir (MIT; gömülü yazı tipleri ve CMap BSD): [third_party/hayro-LICENSE.txt](third_party/hayro-LICENSE.txt).
