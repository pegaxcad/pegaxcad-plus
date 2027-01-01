#!/usr/bin/env python3
"""testdata/yuzey/dere_yolu.dxf: `tasarim/v3/referans/yuzey/girdi.json`'daki noktalar (NOKTA) ve kırık hatlar (KIRIK, 3B çoklu çizgi)."""
import json
import pathlib

ROOT = pathlib.Path(__file__).parent.parent
data = json.loads((ROOT / "tasarim/v3/referans/yuzey/girdi.json").read_text())
out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]


def put(kind, layer, *points):
    out.extend(["0", kind, "8", layer])
    for k, p in enumerate(points):
        for a, v in zip((10, 20, 30), p):
            out.extend([str(a + k), repr(float(v))])


for p in data["noktalar"]:
    put("POINT", "NOKTA", p[:3])
# ardışık parçalar tek 3B çoklu çizgidir
chains = []
for a, b in data["kirik_hatlar"]:
    if chains and chains[-1][-1] == a:
        chains[-1].append(b)
    else:
        chains.append([a, b])
for c in chains:
    out.extend(["0", "POLYLINE", "8", "KIRIK", "66", "1", "10", "0", "20", "0", "30", "0", "70", "8"])
    for i in c:
        put("VERTEX", "KIRIK", data["noktalar"][i][:3])
        out.extend(["70", "32"])
    out.extend(["0", "SEQEND", "8", "KIRIK"])
out.extend(["0", "ENDSEC", "0", "EOF"])
(ROOT / "testdata/yuzey/dere_yolu.dxf").write_text("\n".join(out) + "\n")
