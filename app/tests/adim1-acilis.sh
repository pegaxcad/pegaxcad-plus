#!/usr/bin/env bash
# Şartname T1.13: masaüstü uygulamasının soğuk açılışı (Linux; Xvfb, ImageMagick).
# Süre, sürecin başlamasından menünün (işaret ve başlıklar) ekranda görünmesine kadardır.
# Ekran yoklaması süreye en çok bir yoklama boyu ekler; boyu da yazılır.
# Derleme: npm run build && (cd src-tauri && cargo build --release --features tauri/custom-protocol)
set -euo pipefail
app="${1:-$(dirname "$0")/../../target/release/pegaxcad}"
export XDG_DATA_HOME="$(mktemp -d)" XDG_CONFIG_HOME="$(mktemp -d)" XDG_CACHE_HOME="$(mktemp -d)" WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
export DISPLAY=:97
Xvfb :97 -screen 0 1440x900x24 >/dev/null 2>&1 & x=$!
trap 'kill $x 2>/dev/null || true' EXIT
sleep 1
for k in 1 2 3; do
  # disk önbelleği boşaltılırsa açılış soğuktur (yetki yoksa söylenir)
  sync; if echo 3 2>/dev/null > /proc/sys/vm/drop_caches; then kind=soğuk; else kind=ılık; fi
  t=$(date +%s%N)
  "$app" >/dev/null 2>&1 & p=$!
  seen=
  for _ in $(seq 400); do
    q=$(date +%s%N); colors=$(import -window root -crop 300x36+0+0 -format %k info: 2>/dev/null || echo 0)
    if [ "$colors" -gt 40 ]; then seen=1; break; fi
    sleep 0.01
  done
  n=$(date +%s%N); poll=$(( (n - q) / 1000000 ))
  ms=$(( ($(date +%s%N) - t) / 1000000 ))
  if [ -n "$seen" ]; then echo "T1.13 açılış $k ($kind): $ms ms (yoklama $poll ms)"; else echo "T1.13 açılış $k: pencere görünmedi"; fi
  [ -n "${EKRAN:-}" ] && import -window root "$EKRAN/acilis.png"
  kill $p; wait $p 2>/dev/null || true
done
