# Kanonik JSON

Kotlin hakeminin (`referans/src/Referans.kt`) yazdığı, Rust'ın (`crates/pegax-diff/src/canonical.rs`) aynı sırayla ürettiği biçim. Karşılaştırma akarak yapılır; yüzlerce MB'lık dosyalar belleğe alınmaz.

- `.dxf` → `<ad>.json`. `.dwg` ve `.ncz` önce Kotlin motoruyla DXF'e çevrilir (`<ad>.dxf`), sonra o DXF'in JSON'u yazılır. Böylece Rust DXF okuyucusu bugünden gerçek proje verisiyle sınanır; DWG/NCZ okuyucular çevrildikçe doğrudan karşılaştırmaya geçilir.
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
