#!/usr/bin/env bash
# Kotlin hakemi: motoru derler (değişmediyse önbellekten) ve verilen dosyaların kanonik JSON'unu üretir.
# Kullanım: referans/calistir.sh <çıktı klasörü> <dosya>…   |   --derle: yalnız derle
set -euo pipefail
kok="$(cd "$(dirname "$0")/.." && pwd)"
onbellek="${PEGAX_CACHE:-$HOME/.cache/pegax}"
surum=2.1.0
sha=b6698d5728ad8f9edcdd01617d638073191d8a03139cc538a391b4e3759ad297
kotlinc="$onbellek/kotlin-$surum/kotlinc/bin/kotlinc"
if [ ! -x "$kotlinc" ]; then
  mkdir -p "$onbellek"
  curl -fsSL --retry 5 -o "$onbellek/kotlinc.zip" "https://github.com/JetBrains/kotlin/releases/download/v$surum/kotlin-compiler-$surum.zip"
  echo "$sha  $onbellek/kotlinc.zip" | sha256sum -c - >&2
  unzip -qo "$onbellek/kotlinc.zip" -d "$onbellek/kotlin-$surum" && rm "$onbellek/kotlinc.zip"
fi
# Yalnız Android arayüz sınıflarına (Gfx, Theme, TinGlView, SurveyPoint…) bağlı dosyalar hakeme alınmaz.
haric='/(DrawingPrint|Overlays3d|RoadDraw|RoadReportPages|RoadScene|Transport3d|Vehicle|NaturalSort|Nmea)\.kt$'
mapfile -t kaynaklar < <(ls "$kok"/kaynak/kotlin/*.kt | grep -Ev "$haric"; ls "$kok"/referans/stubs/android/*.kt "$kok"/referans/src/*.kt)
ozet="$(cat "${kaynaklar[@]}" | sha256sum | cut -c1-16)"
jar="$onbellek/referans-$ozet.jar"
if [ ! -f "$jar" ]; then
  "$kotlinc" -nowarn -include-runtime -d "$jar.tmp.jar" "${kaynaklar[@]}" >&2
  mv "$jar.tmp.jar" "$jar"
fi
[ "${1:-}" = --derle ] && exit 0
exec java -Xmx4g -Dfile.encoding=UTF-8 -Dsun.jnu.encoding=UTF-8 -XX:+UnlockDiagnosticVMOptions -XX:-UseLibmIntrinsic \
  -cp "$jar" com.pega.sahacad.ReferansKt "$@"
