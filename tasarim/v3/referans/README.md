# Örnek veriler

Hepsi üretilmiş örnektir, müşteri verisi değildir. Testler bu dosyaları okur.

| Klasör | Girdi | Not |
|---|---|---|
| `yuzey` | `girdi.json` (Y, X, kot, katman; kırık hat uçlarının sırası) | Yüzey sınırsız kurulur (`max_edge` 0). Sınırlar: dış kenar 30 m, ince üçgen 3° |
| `yol` | `zemin.txt` (Y X kot), `*.json` (bugünkü `Road` ayarı) | Zemin kırık hatsız, `max_edge` 60 ile kurulur. Sıkışma katsayısı 1.1, kesit aralığı 20 m |
| `kazi` | `zemin.txt` (yerel Y X kot), `girdi.json` | Zemin sınırsız kurulur. Beklenen değerler 0.2 m plan ızgarasındandır; altı temel ayrıca bugünkü motorla karşılaştırılmıştır (en büyük fark %0.03) |
| `nokta` | `ham.csv`, `beklenen.csv` | `ham.csv`'de Y ile X yer değiştirmiştir |

`.py` ve `.rs` dosyaları beklenen değerleri üreten deneme kodudur; çalıştırmak gerekmez, yöntemi gösterir.
