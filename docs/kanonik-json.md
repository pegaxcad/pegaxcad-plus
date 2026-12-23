# Kanonik JSON

Kotlin hakeminin (`referans/src/Referans.kt`) yazdığı, Rust'ın (`crates/pegax-diff/src/canonical.rs`) aynı sırayla ürettiği biçim. Karşılaştırma akarak yapılır; yüzlerce MB'lık dosyalar belleğe alınmaz.

- `.dxf` → `<ad>.json`.
- `.dwg`, `.ncz` → Kotlin motorunun ürettiği DXF kayıtları (`<ad>.dxf`) ve `<ad>.dxf.json`.
  - Rust'ın okuduğu sürümler (DWG R13–2018; 2007 dışında): dosya Rust'ta doğrudan okunur. Kayıtlar `<ad>.dxf` ile grup grup karşılaştırılır (ondalık sayılar bit bit), JSON da ayrıca. Hakem bu dosyalarda uygulamadaki gibi kayıtları metne çevirmeden alır; metinden geçen sayılar 18 basamakta kesilir.
  - Diğerleri: Rust, hakemin ürettiği DXF'i okur; okuyucular çevrildikçe doğrudan karşılaştırmaya geçilir.
- R13–2000 DWG olmayan her çizim ayrıca Kotlin yazıcısıyla `<ad>.r2000.dwg` olarak kaydedilip yukarıdaki gibi sınanır.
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
