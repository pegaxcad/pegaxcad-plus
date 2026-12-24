#!/usr/bin/env python3
"""testdata/katman/katmanlar.dxf: Katmanlar ekranının örneği. Kilitli ve kapalı katman, çizgi tipi, kalınlık; 49 temel alanı ve
içlerinde 73 `KK:` yazısı (tasarımdaki gibi kimi yinelenmiş), ayrıca çelişen ve yazısız birer alan."""
import pathlib

out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "0", "ENDSEC", "0", "SECTION", "2", "TABLES"]


def put(*pairs):
    for code, value in pairs:
        out.extend([str(code), f"{value:.3f}" if isinstance(value, float) else str(value)])


put((0, "TABLE"), (2, "LTYPE"), (0, "LTYPE"), (2, "CENTER"), (3, "Eksen"), (72, 65), (73, 4), (40, 39.0))
for d in (24.0, -3.0, 9.0, -3.0):
    put((49, d))
put((0, "ENDTAB"), (0, "TABLE"), (2, "LAYER"))
for name, flags, color, linetype, weight in (
    ("0", 0, 7, "Continuous", -3), ("PARSEL", 0, 8, "Continuous", 35), ("YOL_EKSEN", 4, 9, "CENTER", 25),
    ("ESYUKSELTI", 0, -5, "Continuous", 13), ("YAZI", 0, 7, "Continuous", -3), ("TEMEL_ALAN", 0, 4, "Continuous", 50),
    ("COK_UZUN_KATMAN_ADI_ORNEGI", 0, 3, "Continuous", -3), ("BOS", 0, 1, "Continuous", -3),
):
    put((0, "LAYER"), (2, name), (70, flags), (62, color), (6, linetype), (370, weight))
put((0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES"))
O = (421000.0, 4182000.0)


def ring(layer, x, y, w, h):
    put((0, "LWPOLYLINE"), (8, layer), (90, 4), (70, 1))
    for p in ((x, y), (x + w, y), (x + w, y + h), (x, y + h)):
        put((10, O[0] + p[0]), (20, O[1] + p[1]))


def text(layer, x, y, s):
    put((0, "TEXT"), (8, layer), (10, O[0] + x), (20, O[1] + y), (30, 0.0), (40, 0.8), (1, s))


def line(layer, a, b):
    put((0, "LINE"), (8, layer), (10, O[0] + a[0]), (20, O[1] + a[1]), (30, 0.0), (11, O[0] + b[0]), (21, O[1] + b[1]), (31, 0.0))


ring("PARSEL", 0.0, 0.0, 160.0, 160.0)
# 49 alan (7 × 7), 12 × 10 m; kot 920.00 + 0.05·sıra. İlk 24'ünde yazı iki kez: 73 yazı
for k in range(49):
    x, y = 10.0 + 20 * (k % 7), 10.0 + 20 * (k // 7)
    ring("TEMEL_ALAN", x, y, 12.0, 10.0)
    z = f"{920 + 0.05 * k:.2f}"
    text("YAZI", x + 1, y + 6, f"KK: {z}")
    if k < 24:
        text("YAZI", x + 1, y + 3, f"KK:{z.replace('.', ',')}")
text("YAZI", 150.0, 150.0, "KUZEY")
line("YOL_EKSEN", (0.0, 170.0), (160.0, 175.0))
line("ESYUKSELTI", (0.0, 40.0), (160.0, 60.0))
line("COK_UZUN_KATMAN_ADI_ORNEGI", (0.0, -10.0), (160.0, -10.0))
# iki farklı kot yazılmış alan ve yazısız alan, ayrı katmanda
for x, notes in ((200.0, ("KK: 921.00", "KK: 922.00")), (220.0, ()), (240.0, ("KK: 919.50",))):
    ring("PARSEL", x, 0.0, 12.0, 10.0)
    for i, s in enumerate(notes):
        text("YAZI", x + 1, 3.0 + 3 * i, s)
put((0, "ENDSEC"), (0, "EOF"))
path = pathlib.Path(__file__).parent.parent / "testdata/katman/katmanlar.dxf"
path.parent.mkdir(exist_ok=True)
path.write_text("\n".join(out) + "\n")
