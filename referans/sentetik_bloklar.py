#!/usr/bin/env python3
"""testdata/kazi/bloklar.dxf: altı bloklu saha. Zemin, parsel, platform ve temeller `tasarim/v3/referans/kazi` girdisinin aynısıdır;
D'nin kot yazısı yoktur, E'nin içinde iki ayrı kot vardır, A'nınki iki kez yazılmıştır."""
import json
import pathlib

ROOT = pathlib.Path(__file__).parent.parent
SOURCE = ROOT / "tasarim/v3/referans/kazi"
O = (500000.0, 4400000.0)
out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), f"{value:.6f}" if isinstance(value, float) else str(value)])


def ring(layer, points):
    put((0, "LWPOLYLINE"), (8, layer), (90, len(points)), (70, 1))
    for x, y in points:
        put((10, O[0] + x), (20, O[1] + y))


def text(x, y, value, height=1.2):
    put((0, "TEXT"), (8, "YAZI"), (10, O[0] + x), (20, O[1] + y), (30, 0.0), (40, height), (1, value))


data = json.loads((SOURCE / "girdi.json").read_text())
for line in (SOURCE / "zemin.txt").read_text().splitlines():
    x, y, z = map(float, line.split())
    put((0, "POINT"), (8, "ZEMIN"), (10, O[0] + x), (20, O[1] + y), (30, z))
ring("PARSEL", data["parsel"])
for name, p in data["platformlar"].items():
    ring("PLATFORM", p["cizgi"])
    x, y = p["cizgi"][0]
    text(x + 1, y + 1, f"{name} platform")
for name, p in data["temeller"].items():
    ring("TEMEL_ALAN", p["cizgi"])
    x, y = p["cizgi"][0]
    text(x + 2, y + 8, f"Blok {name}")
    z = p["taban_kotu"]
    for i, level in enumerate({"A": [z, z], "D": [], "E": [z, z + 0.4]}.get(name, [z])):
        text(x + 2, y + 6 - 2 * i, f"KK {level:.2f}")
put((0, "ENDSEC"), (0, "EOF"))
(ROOT / "testdata/kazi/bloklar.dxf").write_text("\n".join(out) + "\n")
