# PegaXCad+

Masaüstü harita ve inşaat CAD programı. Çekirdek Rust, uygulama Tauri 2 (TypeScript + React, WebGPU / WebGL2).

**Şu anki sürüm (Aşama 1):** DXF ve DWG (R13, R14, 2000) açma, kaydırma, yakınlaştırma, tümünü göster, katman aç/kapa, imleç koordinatı.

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
DWG okuyucu ACadSharp'tan (MIT) uyarlanmıştır: [third_party/ACadSharp-LICENSE.txt](third_party/ACadSharp-LICENSE.txt).
`testdata/sample_AC1014.dwg` ve `sample_AC1015.dwg` ACadSharp'ın örnek çizimleridir (aynı lisans).
Matematik işlevleri fdlibm'den uyarlanmıştır (Copyright © 1993 Sun Microsystems, Inc.).
