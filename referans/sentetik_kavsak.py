#!/usr/bin/env python3
"""Kavşak örneği: 400 m'lik doğu–batı yolu. x = 100'de kuzeyden biten kol (T), x = 250'de köşesiz kesen yol (dört kol), x = 400'de
yaya geçen ana yol (R = 300, 5 m'lik kirişlerle çizilmiş) ve ondan 60° aşağıya ayrılan kol.

Kullanım: referans/sentetik_kavsak.py testdata/kavsak/yollar.dxf
"""
import math
import sys

X, Y = 466000.0, 4205000.0
out = ["0", "SECTION", "2", "ENTITIES"]


def line(*points):
    out.extend(["0", "LWPOLYLINE", "8", "YOL", "90", str(len(points)), "70", "0"])
    for x, y in points:
        out.extend(["10", repr(X + x), "20", repr(Y + y)])


line((0, 0), (400, 0))
line((100, 120), (100, 0))
line((250, -100), (250, 100))
line(*[(400 + 300 * math.sin(i / 60), 300 - 300 * math.cos(i / 60)) for i in range(31)])
line((400, 0), (400 + 100 * math.cos(math.radians(60)), -100 * math.sin(math.radians(60))))
out.extend(["0", "ENDSEC", "0", "EOF"])
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(out) + "\n")
