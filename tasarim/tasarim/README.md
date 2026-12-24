# PegaXCad+ arayüz tasarımları (referans)

Bu klasör uygulamanın hedef görünümüdür. Arayüz kodu bu tasarımlara birebir uymalıdır.

- `ekranlar/N-Ad.png`: her ekranın görüntüsü (1480 px genişlik).
- `ekranlar/*.dc.html`: aynı ekranların kaynağı. Renk, yazı tipi, boşluk, yazı boyutu ve yerleşim değerleri buradan okunur. Bu dosyalar tasarım aracının biçimindedir; olduğu gibi çalıştırılmaz, değerler React bileşenlerine aktarılır.
- `PegaXCad-arayuz-tasarimlari.pdf`: hepsi tek belgede, ekran açıklamalarıyla.

Tasarım değerleri:
- Arka plan #0D1014, panel #11151A / #14181E, kenar #252C35
- Metin #E6EDF3, ikincil metin #8C96A1
- Vurgu turuncu #F5A524, seçim camgöbeği #4CC9F0, uygun yeşil #3FB950
- Arayüz yazı tipi Inter; sayılar ve koordinatlar JetBrains Mono

Ekranlardaki sayılar örnek hesaplardır; uygulamada hepsi hesap motorundan gelmelidir.
