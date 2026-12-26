#!/usr/bin/env python3
"""testdata/kazi/saha.dxf: temel kazısı ve arazi düzenleme örneği; zeminler ve ölçüler tasarımdaki örneklerin aynısıdır
(tasarim/tasarim/ekranlar/Kazi.dc.html ve Arazi.dc.html), beklenen sayılar oradan ve kapalı formüllerden gelir."""
import math
import pathlib

O = (465000.0, 4204000.0)
out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), f"{value:.6f}" if isinstance(value, float) else str(value)])


def face(p):
    put((0, "3DFACE"), (8, "ZEMIN"))
    for k, (x, y, z) in enumerate([*p, p[2]]):
        put((10 + k, O[0] + x), (20 + k, O[1] + y), (30 + k, float(z)))


def surface(x0, y0, x1, y1, step, z):
    nx, ny = round((x1 - x0) / step), round((y1 - y0) / step)
    at = lambda i, j: (x0 + i * step, y0 + j * step, z(x0 + i * step, y0 + j * step))
    for j in range(ny):
        for i in range(nx):
            face([at(i, j), at(i + 1, j), at(i + 1, j + 1)])
            face([at(i, j), at(i + 1, j + 1), at(i, j + 1)])


def ring(layer, points, name, height=1.0):
    put((0, "LWPOLYLINE"), (8, layer), (90, len(points)), (70, 1))
    for x, y in points:
        put((10, O[0] + x), (20, O[1] + y))
    if name:
        cx, cy = (sum(p[k] for p in points) / len(points) for k in (0, 1))
        put((0, "TEXT"), (8, layer), (10, O[0] + cx), (20, O[1] + cy), (30, 0.0), (40, height), (1, name))


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


# temel kazısı: doğuya %5 yükselen, kuzeye %2 alçalan düzlem
surface(-20.0, -20.0, 60.0, 50.0, 10.0, lambda x, y: 924 + 0.05 * (x - 20) - 0.02 * (y - 15))
ring("PARSEL", rect(0, 0, 40, 30), "101/1")
ring("TEMEL", rect(4, 7, 28, 23), "TEMEL")
# arazi düzenleme, 200 m doğuda
X = 200.0
surface(X, 0.0, X + 160, 110.0, 5.0, lambda x, y: 100 + 0.08 * y + 0.03 * (x - X) + 0.8 * math.sin((x - X) / 25) * math.cos(y / 30))
ring("PARSEL", rect(X + 5, 5, X + 155, 105), "102/1", 2.0)
for name, r in (("P1", (15, 12, 55, 37)), ("P2", (70, 42, 110, 67)), ("P3", (112, 75, 147, 97))):
    ring("PLATFORM", rect(X + r[0], r[1], X + r[2], r[3]), name)

put((0, "ENDSEC"), (0, "EOF"))
path = pathlib.Path(__file__).parent.parent / "testdata/kazi/saha.dxf"
path.parent.mkdir(exist_ok=True)
path.write_text("\n".join(out) + "\n")
