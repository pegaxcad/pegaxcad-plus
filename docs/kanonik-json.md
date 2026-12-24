# Kanonik JSON

Kotlin hakeminin (`referans/src/Referans.kt`) yazdığı, Rust'ın (`crates/pegax-diff/src/canonical.rs`) aynı sırayla ürettiği biçim. Karşılaştırma akarak yapılır; yüzlerce MB'lık dosyalar belleğe alınmaz.

- `.dxf` → `<ad>.json`.
- `.dwg`, `.ncz` → Kotlin motorunun ürettiği DXF kayıtları (`<ad>.dxf`) ve `<ad>.dxf.json`.
  - Rust'ın okuduğu sürümler (DWG R13–2018): dosya Rust'ta doğrudan okunur. Kayıtlar `<ad>.dxf` ile grup grup karşılaştırılır (ondalık sayılar bit bit), JSON da ayrıca. Hakem bu dosyalarda uygulamadaki gibi kayıtları metne çevirmeden alır; metinden geçen sayılar 18 basamakta kesilir.
  - NCZ: kayıtlar aynı biçimde bit bit karşılaştırılır. Hakem NCZ'yi DXF metninden çözdüğü için JSON, aynı `<ad>.dxf` metninden karşılaştırılır.
  - Diğerleri: Rust, hakemin ürettiği DXF'i okur; okuyucular çevrildikçe doğrudan karşılaştırmaya geçilir.
- Kaydetme: her çizim Kotlin yazıcısıyla `<ad>.r2000.dwg` olarak kaydedilir; Rust'ın yazdığı dosya onunla **bayt bayt** aynı olmalıdır. Her kayıtta değişen zaman ve kimlikler hakemin dosyasından alınıp Rust yazıcısına verilir. Farklıysa Rust çıktısı `<ad>.r2000.rust.dwg` olarak yanında kalır. R13–2000 dışındaki çizimlerde kaydedilen dosya ayrıca yukarıdaki gibi okunur.
  - `sentetik-1254.dxf` ve `sentetik-utf8.dxf` karşılaştırılmaz: bozuk sayılı köşede hakemin düzenleyicisi ile görüntüleyicisi ayrılır. Aynı durumlar düzgün sayılarla `sentetik-kayit.dxf`'tedir.
  - Düzlemsel nesnelerin DWG'deki kotunu hakem atar, Rust korur; karşılaştırmada süzülür (`pegax-diff/src/save.rs`).
- NCZ yazma: `pegax-diff --ncz` her çizimi `<ad>.rust.ncz` olarak yazar, hakem de Rust da bu dosyayı okur (Kotlin'de NCZ yazıcısı yoktur). Kayıtların Netcad'inkiyle bayt karşılaştırması `crates/pegax-ncz/tests/netcad.rs`'dedir.
- Alan sırası sabittir. Sonsuz ve NaN `null` yazılır.

## Karşılaştırma kuralı
- Sayılar: mutlak fark ≤ 1e-9. Yazı, tamsayı, mantıksal: tam eşitlik.
- Eksik ya da fazla öğe farktır. Fark varsa çıkış kodu 1 ve ilk farkların yolu yazdırılır (`cizim.kovalar[12].parcalar[40]`).

## İçerik
| Bölüm | Ne |
|---|---|
| `belge` | Dosyadan okunan kayıtlar, `f64`: nesne türü, katman, renk, çizgi tipi, koordinatlar, yazılar, bloklar, tablolar |
| `cizim` | Ekran geometrisi (Kotlin `DxfDrawing`): katmanlar, renk/kalınlık kovalarında çizgi parçaları, yazılar, noktalar, yay merkezleri, dolgular, blok yerleşimleri, üçgen model |

JVM `-XX:-UseLibmIntrinsic` ile çalışır: `sin`/`cos` platformun değil fdlibm'in sonucunu verir. Rust tarafında karşılığı `pegax_geom::math`.
