#!/usr/bin/env python3
"""Kadastro örneği: 200 × 120 m'lik düzenleme sahası; alanları elle hesaplanabilir.

Kullanım: referans/sentetik_kadastro.py testdata/kadastro/duzenleme.dxf
"""
import sys

X, Y = 465000.0, 4204000.0
out = ["0", "SECTION", "2", "ENTITIES"]


def ring(layer, points):
    out.extend(["0", "LWPOLYLINE", "8", layer, "90", str(len(points)), "70", "1"])
    for x, y, *bulge in points:
        out.extend(["10", repr(X + x), "20", repr(Y + y), "42", repr(float(*bulge) if bulge else 0.0)])


def box(layer, x0, y0, x1, y1, name=None):
    ring(layer, [(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    if name:
        out.extend(["0", "TEXT", "8", layer + "_NO", "10", repr(X + (x0 + x1) / 2), "20", repr(Y + (y0 + y1) / 2), "40", "3", "1", name])


def line(layer, a, b):
    out.extend(["0", "LINE", "8", layer, "10", repr(X + a[0]), "20", repr(Y + a[1]), "11", repr(X + b[0]), "21", repr(Y + b[1])])


# kadastro parselleri; aralarında 4 m'lik tescil dışı yol. 102/1 sahanın dışında, başı yarım daire
box("PARSEL", 0, 0, 80, 60, "101/1")
box("PARSEL", 80, 0, 200, 60, "101/2")
box("PARSEL", 0, 64, 120, 120, "101/3")
box("PARSEL", 120, 64, 200, 120, "101/4")
ring("PARSEL", [(220, 0), (240, 0), (240, 30, 1), (220, 30)])
out.extend(["0", "TEXT", "8", "PARSEL_NO", "10", repr(X + 226), "20", repr(Y + 15), "40", "3", "1", "102/1"])
# imar planı: yol haçı ve park; imar parselleri
ring("UMUMI", [(95, 0), (105, 0), (105, 55), (200, 55), (200, 65), (105, 65), (105, 120), (95, 120), (95, 65), (0, 65), (0, 55), (95, 55)])
box("UMUMI", 0, 100, 95, 120)
for name, *b in [("1/1", 0, 0, 47.5, 55), ("1/2", 47.5, 0, 95, 55), ("2/1", 105, 0, 152.5, 55), ("2/2", 152.5, 0, 200, 55), ("3/1", 0, 65, 95, 100), ("4/1", 105, 65, 200, 120)]:
    box("IMAR", *b, name)
box("SINIR", 0, 0, 200, 120)
box("KAMU", 70, -10, 100, 70)
# kapalı çizilmemiş iki göz
for a, b in [((0, 200), (40, 200)), ((0, 230), (41, 230)), ((0, 200), (0, 230)), ((15, 198), (15, 231)), ((40, 200), (40, 230))]:
    line("AG", a, b)
out.extend(["0", "ENDSEC", "0", "EOF"])
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(out) + "\n")
