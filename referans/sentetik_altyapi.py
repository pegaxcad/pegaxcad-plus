#!/usr/bin/env python3
"""Altyapı örneği: 200 × 120 m, zemini tek düzlem (z = 100 − 0,02x − 0,005y); kotlar ve eğimler elle hesaplanabilir.

Kullanım: referans/sentetik_altyapi.py testdata/altyapi/sebeke.dxf
"""
import sys

X, Y = 466000.0, 4205000.0
out = ["0", "SECTION", "2", "ENTITIES"]


def add(kind, layer, *codes):
    out.extend(["0", kind, "8", layer, *map(str, codes)])


def line(layer, *points, closed=False):
    codes = ["90", len(points), "70", int(closed)]
    for x, y, *bulge in points:
        codes += ["10", repr(X + x), "20", repr(Y + y), "42", repr(float(*bulge) if bulge else 0.0)]
    add("LWPOLYLINE", layer, *codes)


def text(layer, x, y, s):
    add("TEXT", layer, "10", repr(X + x), "20", repr(Y + y), "40", "2", "1", s)


for i in range(13):
    for j in range(9):
        x, y = -60.0 + 25 * i, -30.0 + 22.5 * j
        add("POINT", "ZEMIN", "10", repr(X + x), "20", repr(Y + y), "30", repr(100 - 0.02 * x - 0.005 * y))
# ana hat ve üç kol; KANAL'ın son kolu ana hattın bir kenarının ortasında biter, bir borusu yarım dairedir
for layer in "KANAL", "YAGMUR":
    line(layer, (0, 60), (60, 60), (120, 60), (200, 60))
    line(layer, (60, 120), (60, 60))
line("KANAL", (120, 0), (120, 60))
line("KANAL", (160, 110), (160, 60))
line("KANAL", (0, 20, -1.0), (0, 60))
text("KANAL_NO", 201, 62, "MEVCUT")
text("KANAL_NO", 1, 61, "B1")
# havzalar: 60×60, 60×60 ve akış katsayısı yazılı 80×60
for x0, x1, c in (0, 60, None), (60, 120, None), (120, 200, "0,9"):
    line("HAVZA", (x0, 0), (x1, 0), (x1, 60), (x0, 60), closed=True)
    if c:
        text("HAVZA", (x0 + x1) / 2, 30, c)
# içme suyu: depodan gelen hat, halka ve terfili uç
line("SU", (-50, 0), (0, 0), (200, 0), (200, 120), (0, 120), (0, 0))
line("SU", (100, 0), (100, 120))
line("SU", (200, 120), (210, 120))
line("SU", (210, 120), (210, 140))
text("SU_NO", -49, 1, "DEPO")
out.extend(["0", "ENDSEC", "0", "EOF"])
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(out) + "\n")
