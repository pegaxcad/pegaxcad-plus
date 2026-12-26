#!/usr/bin/env python3
"""Üç boyutlu görünüm örneği: 200 × 160 m. Zemin z = 100 + 0,05x + 0,02y, tasarım z = 105 + 0,02y; farkları 0,05x − 5 olduğundan
sıfır çizgisi x = 100'dedir, kazı ve dolgu 40 000'er m³'tür. Üstünde 3B yüzler, kotlu çizgiler ve yapılar vardır.

Kullanım: referans/sentetik_3b.py testdata/uc_boyut/nesneler.dxf
"""
import sys

X, Y = 466000.0, 4205000.0
out = []


def add(kind, layer, *codes):
    out.extend(["0", kind, "8", layer, *map(str, codes)])


def at(k, x, y, z, origin=True):
    return [10 + k, repr(X + x if origin else x), 20 + k, repr(Y + y if origin else y), 30 + k, repr(float(z))]


def face(layer, *points, origin=True):
    points = [*points, points[-1]][:4]
    add("3DFACE", layer, *[c for k, p in enumerate(points) for c in at(k, *p, origin=origin)])


def ring(layer, *points, data=()):
    codes = ["90", len(points), "70", 1]
    for x, y in points:
        codes += ["10", repr(X + x), "20", repr(Y + y)]
    if data:
        codes += ["1001", "PEGAXCAD"]
        for name, value in data:
            codes += ["1000", f"{name}={value}"]
    add("LWPOLYLINE", layer, *codes)


def box(x, y, w, h):
    return (x, y), (x + w, y), (x + w, y + h), (x, y + h)


out += ["0", "SECTION", "2", "BLOCKS", "0", "BLOCK", "8", "0", "2", "LEVHA", "70", "0", "10", "0", "20", "0", "30", "0"]
face("0", (0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1), origin=False)
out += ["0", "ENDBLK", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]
# iki yüzeyin noktaları karşılıklı değildir: üçgenleri birbirini keser
for i in range(11):
    for j in range(9):
        x, y = 20.0 * i, 20.0 * j
        add("POINT", "ZEMIN", *at(0, x, y, 100 + 0.05 * x + 0.02 * y))
for x in 0.0, 45.0, 85.0, 130.0, 200.0:
    for y in 0.0, 55.0, 105.0, 160.0:
        add("POINT", "TASARIM", *at(0, x, y, 105 + 0.02 * y))
# 10 m'lik küpün üç yüzü ve bir üçgen; 3 ve 6 kat büyütülmüş, döndürülmüş blok
face("NESNE", (150, 120, 120), (160, 120, 120), (160, 130, 120), (150, 130, 120))
face("NESNE", (150, 120, 110), (160, 120, 110), (160, 120, 120), (150, 120, 120))
face("NESNE", (160, 120, 110), (160, 130, 110), (160, 130, 120), (160, 120, 120))
face("NESNE", (170, 120, 110), (180, 120, 110), (175, 120, 120))
add("INSERT", "NESNE", "2", "LEVHA", *at(0, 20, 130, 115), "41", "3", "42", "1", "43", "6", "50", "90")
# hava hattı (3B çoklu çizgi), kotlu çizgi, kotlu çoklu çizgi; kotsuz çizgi araziye serilir
add("POLYLINE", "HAT", "66", "1", "70", "8", "10", "0", "20", "0", "30", "0")
for x, z in (10, 125), (100, 120), (190, 130):
    add("VERTEX", "HAT", *at(0, x, 80, z), "70", "32")
add("SEQEND", "HAT")
add("LINE", "HAT", *at(0, 10, 90, 125), *at(1, 10, 90, 110))
add("LWPOLYLINE", "HAT", "90", 2, "70", 0, "38", "118", "10", repr(X + 30), "20", repr(Y + 90), "42", "1", "10", repr(X + 50), "20", repr(Y + 90))
add("LINE", "YOL", *at(0, 0, 100, 0), *at(1, 200, 100, 0))
# yapılar: kat yazısı, yazılı yükseklik, avlu, zeminin dışı
ring("BINA", *box(20, 20, 20, 10))
add("TEXT", "BINA_YAZI", *at(0, 28, 24, 0), "40", "2", "1", "B+3K")
ring("BINA", *box(60, 20, 10, 10), data=[("YUKSEKLIK", "12,5")])
ring("BINA", *box(100, 20, 30, 20))
ring("BINA", *box(110, 25, 10, 10))
ring("BINA", *box(300, 20, 10, 10))
out += ["0", "ENDSEC", "0", "EOF"]
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(map(str, out)) + "\n")
