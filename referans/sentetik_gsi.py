#!/usr/bin/env python3
"""Leica GSI-16 örneği: bilinen koordinatlardan iki yarım silsile ölçü (testdata/olcu/poligon.gsi)."""
import math
import pathlib

R, K = 6371000.0, 0.13
P = {"A": (465000.0, 4204000.0, 100.0), "B": (465310.5, 4204120.25, 112.5), "P1": (465140.0, 4203810.0, 95.0),
     "P2": (465330.0, 4203700.0, 90.25), "P3": (465520.0, 4203850.0, 105.0), "C": (465700.0, 4204010.0, 110.0),
     "E": (465905.0, 4204220.0, 130.0), "d1": (465200.0, 4203750.0, 91.5)}
STATIONS = [("A", 1.55, 40, ["B", "P1"]), ("P1", 1.60, 120, ["A", "B", "P2"]), ("P2", 1.40, 300, ["P1", "P3"]),
            ("P3", 1.45, 10, ["P2", "C"]), ("C", 1.52, 200, ["P3", "E"])]


def word(wi, info, value):
    sign = "-" if isinstance(value, int) and value < 0 else "+"
    return f"{wi}{info}{sign}{str(abs(value) if isinstance(value, int) else value):0>16}"


lines = []


def row(name, *words):
    lines.append("*" + " ".join([word("11", f"{len(lines) + 1:04d}", name), *words]) + " ")


def shot(at, i, turn, to, target, code=None, faces=2):
    (e, n, z), (e2, n2, z2) = P[at], P[to]
    h = math.hypot(e2 - e, n2 - n)
    up = z2 + target - z - i - (1 - K) * h * h / (2 * R)
    hz, v = math.degrees(math.atan2(e2 - e, n2 - n)) / 0.9 - turn, math.degrees(math.atan2(h, up)) / 0.9
    for a, b in [(hz, v), (hz + 200, 400 - v)][:faces]:
        w = [word("21", ".322", round(a % 400 * 1e4) * 10), word("22", ".322", round(b * 1e4) * 10),
             word("31", "..00", round(math.hypot(h, up) * 1000)), word("87", "..10", round(target * 1000))]
        row(to, *w, *([word("71", "....", code)] if code else []))


for at, i, turn, targets in STATIONS:
    known = P[at] if at in "AC" else (0, 0, 0)
    row(at, *(word(wi, "..10", round(v * 1000)) for wi, v in zip(("84", "85", "86", "88"), (*known, i))))
    for to in targets:
        shot(at, i, turn, to, 1.5)
    if at == "P2":
        shot(at, i, turn, "d1", 1.8, "AGAC", 1)

out = pathlib.Path(__file__).parent.parent / "testdata/olcu/poligon.gsi"
out.write_bytes("\r\n".join(lines).encode() + b"\r\n")
