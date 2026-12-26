#!/usr/bin/env bash
# Diferansiyel test: Kotlin hakemi (JVM) ↔ Rust. Fark varsa çıkış kodu 1.
# Kullanım: ./diff-test.sh [dosya…]   (varsayılan: testdata içindeki bütün çizimler)
# Gerekenler: Rust, JDK 21, curl, unzip. Kotlin derleyicisi ilk çalıştırmada ~/.cache/pegax altına iner.
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$0")"
cikti=target/hakem
rm -rf "$cikti" && mkdir -p "$cikti"
[ $# -gt 0 ] || set -- testdata/*.*
# LandXML çizim karşılaştırmasına girmez; kendi hakemi var
landxml=() cizimler=()
for y in "$@"; do if [[ "${y,,}" == *.xml ]]; then landxml+=("$y"); else cizimler+=("$y"); fi; done
set -- "${cizimler[@]}"
referans/calistir.sh --derle
# dosya başına ayrı JVM, aynı anda en çok 3 (büyük DWG'ler ~2-3 GB kullanır)
# Rust'ın yazdığı NCZ'leri de hakem okur
cargo run --release --quiet -p pegax-diff -- --ncz "$cikti" "$@"
set -- "$@" "$cikti"/*.rust.ncz
veri=kaynak/data
referans/calistir.sh --koordinat "$cikti/koordinat.txt" $veri/crslib.bin $veri/tg20.bin $veri/egm08.bin
cargo run --release --quiet -p pegax-diff -- --koordinat "$cikti/koordinat.txt"
referans/calistir.sh --yol "$cikti/yol.txt"
cargo run --release --quiet -p pegax-diff -- --yol "$cikti/yol.txt"
printf '%s\0' "$@" | xargs -0 -P 3 -n 1 referans/calistir.sh "$cikti"
cargo run --release --quiet -p pegax-diff -- "$cikti" testdata
# yüzey hesapları: üçgen modelli ve kotlu noktalı çizimler, rastgele nokta kümeleri. NCZ'de iki taraf da hakemin DXF metnini
# okur (metinden geçen sayının son biti dosyadakinden ayrılabilir)
yuzeyler=()
for y in "$cikti"/{Ucgen_Model.NCZ,BAKLAN_ÇİZİM_ORT_ITRF_KONTROL.NCZ,sentetik-r2018.dwg}.dxf testdata/{sentetik-utf8,REVIZYON_1000_3-SON}.dxf; do
    if [ -f "$y" ]; then yuzeyler+=("$y"); fi
done
referans/calistir.sh --yuzey "$cikti/yuzey.txt" "${yuzeyler[@]}"
cargo run --release --quiet -p pegax-diff -- --yuzey "$cikti/yuzey.txt" "${yuzeyler[@]}"
# okunan yüzey ve noktalar; yazılan yüzey (üçgen modelli çizimler)
referans/calistir.sh --landxml "$cikti/landxml.txt" "${landxml[@]}" "${yuzeyler[@]}"
cargo run --release --quiet -p pegax-diff -- --landxml "$cikti/landxml.txt"
# KML ve KMZ: hakemin DXF'i ile Rust'ın çizimi
kml=(testdata/alisveris/*.km[lz])
referans/calistir.sh --kml "$cikti" "${kml[@]}"
cargo run --release --quiet -p pegax-diff -- --kml "$cikti" "${kml[@]}"
