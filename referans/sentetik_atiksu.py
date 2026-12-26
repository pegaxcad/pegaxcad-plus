#!/usr/bin/env python3
"""Altyapı ekranının örneği: tasarımdaki yedi bacalı atıksu hattı ve onu kesen içme suyu hattı, tasarımın formülle verdiği zeminde
(z = 960 − 0,018x + 0,8·sin(x/45) + 0,01y), 5 m aralıklı kotlu noktalarla.

Kullanım: referans/sentetik_atiksu.py testdata/altyapi/atiksu.dxf
"""
import math
import sys

X, Y = 465000.0, 4204000.0
out = ["0", "SECTION", "2", "ENTITIES"]


def add(kind, layer, *codes):
    out.extend(["0", kind, "8", layer, *map(str, codes)])


def line(layer, *points):
    codes = ["90", len(points), "70", 0]
    for x, y in points:
        codes += ["10", repr(X + x), "20", repr(Y + y)]
    add("LWPOLYLINE", layer, *codes)


for i in range(103):
    for j in range(41):
        x, y = -20.0 + 5 * i, -70.0 + 5 * j
        z = 960 - 0.018 * x + 0.8 * math.sin(x / 45) + 0.01 * y
        add("POINT", "ZEMIN", "10", repr(X + x), "20", repr(Y + y), "30", f"{z:.6f}")
manholes = [(20, 40), (95, 55), (170, 52), (240, 30), (315, 20), (390, 35), (460, 30)]
line("ATIKSU", *manholes)
for k, (x, y) in enumerate(manholes, 1):
    add("TEXT", "BACA_NO", "10", repr(X + x + 1.5), "20", repr(Y + y + 2.0), "40", "2", "1", f"B{k}")
line("ICMESUYU", (200, -50), (262, 110))
out.extend(["0", "ENDSEC", "0", "EOF"])
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(out) + "\n")
