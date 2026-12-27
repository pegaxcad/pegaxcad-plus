#!/usr/bin/env bash
# Şartnamenin performans hedefleri (Bölüm 12) ve kötüleşme sayacı.
#   ./basarim.sh          hepsi; hedefi aşan ya da kayıtlı değerden %10'dan çok kötüleşen iş varsa düşer
#   ./basarim.sh yaz      sayacın şimdiki değerlerini kaydeder (bilinçli değişiklikten ya da derleyici yükseltmesinden sonra)
# Süre makineye bağlıdır; kötüleşme bu yüzden komut sayısıyla (valgrind) ölçülür: aynı kod ve derleyicide değer aynıdır.
set -euo pipefail
cd "$(dirname "$0")"
KAYIT=${KAYIT:-testdata/basarim/sayac.txt}
SURUM=$(sed -n 's/^# rustc //p' "$KAYIT" 2>/dev/null || true)
[ "${1:-}" = yaz ] && SURUM=${RUSTUP_TOOLCHAIN:-$(rustc --version | cut -d' ' -f2)}
export RUSTUP_TOOLCHAIN=$SURUM
command -v valgrind >/dev/null || { echo "valgrind kurulu değil" >&2; exit 1; }
# ortak hedef klasörü başka derleyicinin çıktısıyla karışmasın; yalnız taban işlemci komutları
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target}/basarim
cargo build --release --locked -q -p pegax-project --example basarim
B=$CARGO_TARGET_DIR/release/examples/basarim
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT

if [ "${1:-}" != yaz ]; then
  echo "## Bir milyon nesne"; "$B" cizim "$D/milyon.dwg" 1000000
  kod=0; "$B" olc "$D/milyon.dwg" || kod=1; rm "$D/milyon.dwg"
  echo; echo "## 100 MB DWG"; "$B" cizim "$D/yuz.dwg" 1450000
  "$B" olc "$D/yuz.dwg" || kod=1; rm "$D/yuz.dwg"
  echo; echo "## Kötüleşme sayacı (milyon komut; sınır %10)"; echo "| İş | Kayıtlı | Şimdi | Fark | |"; echo "|---|---|---|---|---|"
fi
"$B" cizim "$D/say.dwg" 40000
komut() { taskset -c 0 valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null "$B" say "$@" 2>&1 >/dev/null | sed -n 's/.*I *refs: *//p' | tr -d ,; }
yeni="# rustc $SURUM"
for is in dwg_oku ac dwg_yaz proje_yaz geri_al sec yuzey; do
  n=$(( ($(komut $is "$D") - $(komut $is "$D" hazirlik)) / 1000000 ))
  yeni+=$'\n'"$is $n"
  [ "${1:-}" = yaz ] && { echo "$is $n"; continue; }
  eski=$(sed -n "s/^$is //p" "$KAYIT")
  iyi=✓; [ $((n * 10)) -le $((eski * 11)) ] || { iyi=✗; kod=1; }
  echo "| $is | $eski | $n | %$(awk "BEGIN{printf \"%+.1f\", 100*($n-$eski)/$eski}") | $iyi |"
done
[ "${1:-}" = yaz ] && { mkdir -p "$(dirname $KAYIT)"; echo "$yeni" > "$KAYIT"; exit; }
exit $kod
