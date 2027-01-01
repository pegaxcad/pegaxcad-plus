#!/usr/bin/env python3
"""testdata/yol/dere.dxf: dereyi geçen yol. Zemin ve eksen `tasarim/v3/referans/yol` girdisinin aynısıdır; eksen, kurpları yay olan
tek çoklu çizgidir."""
import json
import math
import pathlib

ROOT = pathlib.Path(__file__).parent.parent
SOURCE = ROOT / "tasarim/v3/referans/yol"
out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), f"{value:.6f}" if isinstance(value, float) else str(value)])


for line in (SOURCE / "zemin.txt").read_text().splitlines():
    x, y, z = map(float, line.split())
    put((0, "POINT"), (8, "ZEMIN"), (10, x), (20, y), (30, z))

pis = json.loads((SOURCE / "yeni.json").read_text())["pis"]
vertices = [(float(pis[0]["x"]), float(pis[0]["y"]), 0.0)]
for a, b, c in zip(pis, pis[1:], pis[2:]):
    p, q, r = [(v["x"], v["y"]) for v in (a, b, c)]
    u, v = [math.atan2(t[1] - s[1], t[0] - s[0]) for s, t in ((p, q), (q, r))]
    turn = (v - u + math.pi) % (2 * math.pi) - math.pi
    t = b["r"] * math.tan(abs(turn) / 2)
    vertices.append((q[0] - t * math.cos(u), q[1] - t * math.sin(u), math.tan(turn / 4)))
    vertices.append((q[0] + t * math.cos(v), q[1] + t * math.sin(v), 0.0))
vertices.append((float(pis[-1]["x"]), float(pis[-1]["y"]), 0.0))
put((0, "LWPOLYLINE"), (8, "EKSEN"), (90, len(vertices)), (70, 0))
for x, y, bulge in vertices:
    put((10, x), (20, y), (42, bulge))
put((0, "ENDSEC"), (0, "EOF"))
(ROOT / "testdata/yol/dere.dxf").write_text("\n".join(out) + "\n")
