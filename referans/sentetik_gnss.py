#!/usr/bin/env python3
"""testdata/olcu/saha.csv: içe aktarma sihirbazının örneği. 1284 GNSS noktası (no, enlem, boylam, elipsoit yüksekliği, kod);
P0457 iki kez, 14 mm arayla; P1102'nin yüksekliği komşularından 14 m düşük. Alan: Denizli, tasarımdaki yerin çevresi."""
import math
import pathlib

rows = []
for k in range(1283):
    i, j = k % 40, k // 40
    lat, lon = 37.7760 + j * 0.0000901, 29.0890 + i * 0.0001136  # yaklaşık 10 m
    h = 958 + 0.12 * i - 0.08 * j + 0.6 * math.sin(i / 6) * math.cos(j / 5)
    name = f"P{k + 1:04}"
    code = "BORDUR" if i % 8 == 0 else "AGAC" if k % 97 == 5 else "ZEMIN"
    if name == "P1102":
        h -= 14
    rows.append((name, lat, lon, h, code))
    if name == "P0457":
        rows.append((name, lat + 0.0000001, lon + 0.0000001, h - 0.005, code))
path = pathlib.Path(__file__).parent.parent / "testdata/olcu/saha.csv"
path.write_text("".join(f"{n},{a:.8f},{b:.8f},{h:.3f},{c}\n" for n, a, b, h, c in rows))
