#!/usr/bin/env python3
"""Yol ekranının örneği: tasarımdaki (`tasarim/…/Yol.dc.html`) arazi formülü, 20 m aralıklı kotlu noktalarla. Yolun some noktaları
(0, 0), (620, 330), (1250, 60) bu dosyada değil, testtedir."""
import math
import pathlib

O = (465_000.0, 4_204_000.0)
out = []


def put(*pairs):
    for code, value in pairs:
        out.append(f"{code}\n{value}")


put((0, "SECTION"), (2, "ENTITIES"))
for j in range(33):
    for i in range(71):
        x, y = -60.0 + 20 * i, -140.0 + 20 * j
        z = 940 + 0.010 * x - 0.012 * y + 5 * math.sin(x / 140) + 3 * math.cos((x + 0.6 * y) / 95)
        put((0, "POINT"), (8, "NOKTA"), (10, O[0] + x), (20, O[1] + y), (30, round(z, 4)))
put((0, "ENDSEC"), (0, "EOF"))
path = pathlib.Path(__file__).parent.parent / "testdata/yol/baglanti.dxf"
path.parent.mkdir(exist_ok=True)
path.write_text("\n".join(out) + "\n")
