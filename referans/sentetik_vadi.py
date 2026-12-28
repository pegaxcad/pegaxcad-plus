#!/usr/bin/env python3
"""testdata/yuzey/vadi.dxf: seçerek yüzey kurmanın (`UCGEN`) örneği. ALIM katmanında 401 kotlu nokta vardır: doğudaki tepede iki
pencereyle seçilecek 34 + 63 nokta, çevrede 300 nokta ve pafta çizelgesinin 4 noktası. `vadi_94.dxf` seçilen 97 noktadan kodu AT olan
üçü çıkınca kalan 94 noktadır; ikisinden aynı yüzey kurulmalıdır."""
import math
import pathlib
import random

ROOT = pathlib.Path(__file__).parent.parent / "testdata/yuzey"
E, N = 421000.0, 4182000.0
rnd = random.Random(7)
# pencereler: [x0, y0, x1, y1]
A, B = (236.0, 96.0, 284.0, 166.0), (288.0, 62.0, 378.0, 166.0)


def level(x, y):
    hill = 14 * math.exp(-(((x - 330) / 62) ** 2 + ((y - 128) / 52) ** 2))
    west = 13 * math.exp(-(((x - 95) / 70) ** 2 + ((y - 120) / 48) ** 2))
    return round(100.5 + 0.035 * y + hill + west - 2.5 * math.exp(-(((y - 38) / 14) ** 2)), 2)


def scatter(x0, y0, x1, y1, n, least):
    out = []
    while len(out) < n:
        p = (round(rnd.uniform(x0, x1), 2), round(rnd.uniform(y0, y1), 2))
        if all(math.hypot(p[0] - q[0], p[1] - q[1]) >= least for q in out):
            out.append(p)
    return out


def inside(p, w, by=0.0):
    return w[0] - by <= p[0] <= w[2] + by and w[1] - by <= p[1] <= w[3] + by


picked = scatter(A[0] + 3, A[1] + 3, A[2] - 3, A[3] - 3, 34, 5.0) + scatter(B[0] + 3, B[1] + 3, B[2] - 3, B[3] - 3, 63, 6.5)
rest = []
while len(rest) < 300:
    p = (round(rnd.uniform(0, 400), 2), round(rnd.uniform(-40, 172), 2))
    road = abs(p[1] - 32) < 14
    # pencerelerin başladığı yer boş kalsın; çizelgenin yeri de
    if inside(p, A, 5) or inside(p, B, 5) or road or (p[0] > 380 and p[1] < 20) or any(math.hypot(p[0] - q[0], p[1] - q[1]) < 7.5 for q in rest):
        continue
    rest.append(p)

out = []


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), f"{value:.6f}" if isinstance(value, float) else str(value)])


def begin():
    out.clear()
    put((0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (0, "ENDSEC"), (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER"), (70, 4))
    for name, color in (("ALIM", 2), ("YOL", 1), ("DERE", 5), ("PAFTA", 7)):
        put((0, "LAYER"), (2, name), (70, 0), (62, color), (6, "CONTINUOUS"))
    put((0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES"))


def finish(name):
    put((0, "ENDSEC"), (0, "EOF"))
    (ROOT / name).write_text("\n".join(out) + "\n")


def point(x, y, z):
    put((0, "POINT"), (8, "ALIM"), (10, E + x), (20, N + y), (30, z))


def text(x, y, h, s, layer):
    put((0, "TEXT"), (8, layer), (10, E + x), (20, N + y), (30, 0.0), (40, h), (1, s))


def line(layer, pts, z=None):
    put((0, "POLYLINE"), (8, layer), (66, 1), (10, 0.0), (20, 0.0), (30, 0.0), (70, 8))
    for x, y in pts:
        put((0, "VERTEX"), (8, layer), (10, E + x), (20, N + y), (30, level(x, y) if z is None else z), (70, 32))
    put((0, "SEQEND"), (8, layer))


begin()
for x, y in picked + rest:
    point(x, y, level(x, y))
    text(x + 1.2, y - 0.8, 2.0, f"{level(x, y):.2f}", "PAFTA")
for k, z in enumerate((980.60, 952.60, 961.52, 948.00)):
    y = -2.0 - 7 * k
    point(398.0, y, z)
    text(402.0, y - 1, 2.6, f"P.{k + 1}", "PAFTA")
    text(425.0, y - 1, 2.6, f"{z:.2f}", "PAFTA")
text(402.0, 6.0, 3.0, "Plankote cizelgesi", "PAFTA")
for x0, y0, x1, y1 in ((392, 12, 445, 12), (392, -28, 445, -28), (392, 3, 445, 3), (392, -28, 392, 12), (445, -28, 445, 12), (420, -28, 420, 3)):
    put((0, "LINE"), (8, "PAFTA"), (10, E + x0), (20, N + y0), (30, 0.0), (11, E + x1), (21, N + y1), (31, 0.0))
for off in (-10.5, -3.5, 3.5, 10.5):
    line("YOL", [(x, 32 + off + 6 * math.cos(x / 60)) for x in range(-5, 385, 12)])
line("DERE", [(182 + 12 * math.sin(y / 30), y) for y in range(48, 168, 9)])
finish("vadi.dxf")

# seçilenlerden en doğudaki üçü bırakılır
gone = sorted(picked)[-3:]
begin()
for x, y in picked:
    if (x, y) not in gone:
        point(x, y, level(x, y))
finish("vadi_94.dxf")
print([(E + x, N + y) for x, y in gone])
