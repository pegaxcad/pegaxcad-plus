#!/usr/bin/env python3
"""Arayüz tasarımındaki ana ekranın çizimi (tasarim/ekranlar/Main.dc.html): ekrandaki SVG birimi 1 m'dir,
E = x + 420978.4, N = 4182872.3 − y. Eşyükselti eğrileri zeminin kendisidir; bina taraması çizgi çizgi yazılır.

Kullanım: referans/sentetik_sincan.py testdata/tasarim/PROJE1_SINCAN.dxf
"""
import math
import sys

E0, N0 = 420978.4, 4182872.3
LAYERS = {
    "0": 0xFFFFFF, "PARSEL": 0x8A96A3, "PARSEL_NO": 0x7C8794, "YAPI": 0xA08566, "YAPI_TARAMA": 0x6B5A47, "YOL_KENAR": 0x5E6873,
    "YOL_EKSEN": 0x8C96A1, "ESYUKSELTI": 0x1F3142, "ESYUKSELTI_YAZI": 0x4A6C8A, "KOT_NOKTA": 0xE6EDF3, "NIRENGI": 0xE6EDF3,
}
out = []


# köşe koordinatları özellikler panelindeki tablodan
SELECTED = [(e + 421000 - E0, N0 - n - 4182000) for e, n in ((318.40, 702.15), (498.72, 722.31), (538.06, 542.90), (448.51, 462.47), (338.27, 512.66))]


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), value if isinstance(value, str) else repr(value)])


def at(p, z=0.0):
    return (10, round(E0 + p[0], 4)), (20, round(N0 - p[1], 4)), (30, z)


def poly(layer, points, closed=False):
    put((0, "LWPOLYLINE"), (8, layer), (90, len(points)), (70, int(closed)))
    for p in points:
        put(*at(p)[:2])


def level(points, z, color):
    """Kotu her köşesinde yazılı 3B çoklu çizgi: arazi yüzeyi bunlardan kurulur."""
    put((0, "POLYLINE"), (8, "ESYUKSELTI"), (420, color), (66, 1), (70, 8), (10, 0.0), (20, 0.0), (30, 0.0))
    for p in points:
        put((0, "VERTEX"), (8, "ESYUKSELTI"), *at(p, z), (70, 32))
    put((0, "SEQEND"))


def text(layer, p, height, value, angle=0.0):
    put((0, "TEXT"), (8, layer), *at(p), (40, height), (1, value), (50, angle))


def bezier(p0, p1, p2, p3, n=16):
    for i in range(1, n + 1):
        t = i / n
        yield tuple((1 - t) ** 3 * a + 3 * t * (1 - t) ** 2 * b + 3 * t * t * (1 - t) * c + t**3 * d for a, b, c, d in zip(p0, p1, p2, p3))


def contour(y):
    """`M40 y C200 y−12 330 y+13 480 y−2 S720 y−22 860 y−10`"""
    a, b, c = (40, y), (480, y - 2), (860, y - 10)
    return [a, *bezier(a, (200, y - 12), (330, y + 13), b), *bezier(b, (630, y - 17), (720, y - 22), c)]


def hatch(ring, step=6.0):
    """45°'lik tarama çizgileri: x + y = sabit."""
    s = [x + y for x, y in ring]
    k = math.ceil(min(s) / (step * math.sqrt(2)))
    while (c := k * step * math.sqrt(2)) < max(s):
        cut = []
        for a, b in zip(ring, ring[1:] + ring[:1]):
            u, v = a[0] + a[1] - c, b[0] + b[1] - c
            if (u > 0) != (v > 0):
                t = u / (u - v)
                cut.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
        if len(cut) == 2:
            put((0, "LINE"), (8, "YAPI_TARAMA"), *at(cut[0]), (11, round(E0 + cut[1][0], 4)), (21, round(N0 - cut[1][1], 4)), (31, 0.0))
        k += 1


put((0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LTYPE"), (70, 1), (0, "LTYPE"), (2, "EKSEN"), (70, 0), (3, "Eksen"), (72, 65), (73, 4), (40, 27.0))
put((49, 16.0), (74, 0), (49, -5.0), (74, 0), (49, 3.0), (74, 0), (49, -3.0), (74, 0), (0, "ENDTAB"), (0, "TABLE"), (2, "LAYER"), (70, len(LAYERS)))
for name, color in LAYERS.items():
    put((0, "LAYER"), (2, name), (70, 0), (62, 7), (420, color), (6, "EKSEN" if name == "YOL_EKSEN" else "CONTINUOUS"))
put((0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES"))

# 925'ten 919'a: tasarımda olmayan iki eğri köşe kotlarının ara değeri içindir
for k in range(-2, 13):
    y = 120 + k * 41.7
    level(contour(y), 924 - k / 2, 0x1F3142 if k % 2 else 0x2D4A63)
for k in range(5):
    text("ESYUKSELTI_YAZI", (60, 115 + k * 83.4), 7, str(924 - k))

for ring in (
    [(160, 185), (340, 170.2), (359.9, 359.7), (180, 372)],
    SELECTED,
    [(520.3, 150), (700, 130), (725, 300), (559.7, 329.4)],
    [(559.7, 329.4), (725, 300), (745, 440), (520, 470), (470.1, 409.8)],
):
    poly("PARSEL", ring, True)
for p, name in (((230, 340), "128/3"), ((417, 290), "128/4"), ((630, 305), "128/5"), ((640, 450), "128/6")):
    text("PARSEL_NO", p, 9, name)
for ring in ([(210, 230), (290, 224), (296, 300), (216, 306)], [(580, 190), (660, 182), (668, 262), (588, 270)], [(600, 360), (680, 352), (686, 412), (606, 420)]):
    poly("YAPI", ring, True)
    hatch(ring)

poly("YOL_KENAR", [(40, 572), (860, 518)])
poly("YOL_KENAR", [(40, 612), (860, 558)])
poly("YOL_EKSEN", [(40, 592), (860, 538)])
for km, x in ((200, 200), (400, 400), (600, 600)):
    y = 592 - (x - 40) * 54 / 820
    poly("YOL_EKSEN", [(x, y - 5), (x, y + 5)])
    text("YOL_EKSEN", (x - 14, y + 18.5), 7, f"0+{km}")
for layer, p, z, name in (("NIRENGI", (246, 235), 922.51, "P12"), ("NIRENGI", (651, 195), 924.01, "P31"), ("KOT_NOKTA", (420, 265), 922.52, "P47")):
    put((0, "POINT"), (8, layer), *at(p, z))
    text(layer, (p[0] + 6, p[1] - 3), 7, f"{name} {z:.2f}")
put((0, "ENDSEC"), (0, "EOF"))
open(sys.argv[1], "w", encoding="ascii", newline="\n").write("\n".join(out) + "\n")
