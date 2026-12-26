#!/usr/bin/env python3
"""Hakem karşılaştırması için sentetik DXF üretir (sabit tohum: çıktı hep aynı).

Gerçek dosyalarda az geçen ya da hiç geçmeyen durumlar: ayna / eğik normal, iç içe ve dizi blok, XCLIP, ağlar, çizgi
tipleri, MTEXT biçim kodları, tanımsız katman, olağan dışı sayı yazımları, CP1254 kodlaması, bozuk kayıtlar.
Kullanım: referans/sentetik.py <klasör>
"""
import random
import sys
from pathlib import Path

LAYERS = ["0", "YOL", "Şev", "İSTİNAT", "gizli", "Donuk", "tabloda-yok", "yol"]
TYPES = ["CONTINUOUS", "KESIK", "Nokta", "GRO", "ByLayer", "ByBlock", "YOK"]
BLOCKS = ["AGAC", "ic", "DIS", "Döngü", "OLCU"]
MTEXTS = [
    r"{\fArial|b0;\H1.5x;Ada \C1;123}\PKot: \S1/2; \{a\\b\}\~c", r"\pi1.5,l2,qc;Bir\P\pxqr;İki\PÜç\P", r"\W0.8;\fTimes New Roman|b1;%%c20 %%p3 45%%D",
    r"\S1^2;\S3#4; \LAltı\l çizgi\Nson", r"{\C3;{\H2x;iç}dış}\Pdevam\P", "   ", r"açık { grup \H0.5x", "sonda ters\\", r"\pxi-2,l3,ql;\C256;x\P\C300;y\H3;z",
]
TEXTS = ["1234", "%%uAlt%%u çizgi", "Ø%%C %%d%%P", "  boşluklu  ", "", " ", r"\U+0130mar", "Parsel ğüşıöç ĞÜŞİÖÇ", "%%%uo"]


class Gen:
    def __init__(self, seed, broken=True):
        self.broken = broken  # sayı yerine metin ya da boş değer; eğride köşelerin yalnız bir kısmında kot
        self.r = random.Random(seed)
        self.o = []
        self.h = 0x100

    def g(self, *kv):
        for k in range(0, len(kv), 2):
            self.o.append((kv[k], kv[k + 1]))

    def num(self, v):
        """Aynı sayının değişik yazımları."""
        k = self.r.randrange(40)
        return {0: f"{v:.3f}", 1: f"{v:e}", 2: f"  {v} ", 3: f"{v:+.6f}", 4: f"{v:.25f}", 5: f"{v:.0f}.", **({6: "abc", 7: ""} if self.broken else {})}.get(k, repr(v))

    def c(self, code, v):
        self.g(code, self.num(v))

    def xy(self, code=0, s=400.0, z=True, always=False):
        base = (434000.0, 4188000.0) if s > 100 else (0.0, 0.0)
        for k, b in enumerate(base):
            self.c(10 * (k + 1) + code, b + self.r.uniform(-s, s))
        if z and (always or self.r.random() < 0.7):
            self.c(30 + code, self.r.choice([0.0, 100.25, self.r.uniform(-5, 900)]))

    def head(self, t):
        r = self.r
        self.g(0, t)
        if r.random() < 0.97:
            self.g(8, r.choice(LAYERS))
        if r.random() < 0.4:
            self.g(62, r.choice([0, 256, 1, 3, 7, 30, 133, 251, 300, -2]))
        if r.random() < 0.1:
            self.g(420, r.choice([255, 0xFF8000, 16777215, "bozuk"]))
        if r.random() < 0.4:
            self.g(6, r.choice(TYPES))
        if r.random() < 0.15:
            self.g(48, r.choice([0.5, 2.0, 0.0, -1]))
        if r.random() < 0.2:
            self.g(370, r.choice([-3, -2, -1, 0, 13, 50, 211]))
        if r.random() < 0.02:
            self.g(67, 1)
        if r.random() < 0.02:
            self.g(60, 1)

    def normal(self):
        k = self.r.random()
        if k < 0.15:
            self.g(210, 0.0, 220, 0.0, 230, -1.0)
        elif k < 0.25:
            for c in (210, 220, 230):
                self.g(c, repr(self.r.uniform(-1, 1)))
        elif k < 0.3:
            self.g(210, 0.001, 220, -0.002, 230, 0.999)

    def entity(self, s, blocks):
        """blocks: içine konabilecek blok adları."""
        r = self.r
        t = r.choice(["LINE", "LWPOLYLINE", "LWPOLYLINE", "POLYLINE", "ARC", "CIRCLE", "TEXT", "MTEXT", "POINT", "3DFACE", "INSERT", "INSERT",
                      "HATCH", "ELLIPSE", "SPLINE", "SOLID", "TRACE", "LEADER", "ATTRIB", "DIMENSION", "OLE2FRAME", "VIEWPORT"])
        size = s / 20
        if t == "INSERT" and not blocks:
            t = "LINE"
        self.head(t)
        if t == "LINE":
            self.xy(0, s), self.xy(1, s), self.normal()
        elif t == "LWPOLYLINE":
            n = r.randrange(0, 9)
            self.g(90, n, 70, r.choice([0, 1, 128, 129]))
            if r.random() < 0.3:
                self.c(38, 55.5)
            for _ in range(n):
                self.xy(0, s, z=False)
                if r.random() < 0.4:
                    self.c(42, r.choice([1.0, -0.4142, r.uniform(-3, 3), 1e-12]))
            self.normal()
        elif t == "POLYLINE":
            mode = r.randrange(6)
            if mode == 0:  # ızgara ağ
                m, n = r.randrange(1, 5), r.randrange(1, 5)
                self.g(70, 16 | r.choice([0, 1, 32, 33]), 71, m, 72, n)
                for _ in range(m * n - (r.random() < 0.1)):
                    self.g(0, "VERTEX", 8, "0", 70, 64), self.xy(0, s)
            elif mode == 1:  # çok yüzlü ağ
                n = r.randrange(3, 9)
                self.g(70, 64)
                for _ in range(n):
                    self.g(0, "VERTEX", 70, 192), self.xy(0, s)
                for _ in range(r.randrange(1, 6)):
                    self.g(0, "VERTEX", 70, 128)
                    for c in range(71, 75):
                        self.g(c, r.choice([1, 1, 1, -1]) * r.randrange(0, n + 2))
            else:
                self.g(70, r.choice([0, 1, 8, 9, 4, 128])), self.normal()
                for _ in range(r.randrange(0, 8)):
                    self.g(0, "VERTEX", 70, r.choice([0, 0, 0, 16, 32])), self.xy(0, s)
                    if r.random() < 0.3:
                        self.c(42, r.uniform(-2, 2))
            if r.random() < 0.95:
                self.g(0, "SEQEND")
        elif t in ("ARC", "CIRCLE"):
            self.xy(0, s), self.c(40, r.uniform(0.1, size * 3))
            if t == "ARC":
                self.c(50, r.choice([0, 90, 350, r.uniform(-400, 720)])), self.c(51, r.choice([0, 90, 10, 360, r.uniform(0, 360)]))
            self.normal()
        elif t in ("TEXT", "ATTRIB"):
            self.xy(0, s), self.c(40, r.uniform(0.5, size)), self.g(1, r.choice(TEXTS))
            if r.random() < 0.5:
                self.c(50, r.uniform(0, 360))
            if r.random() < 0.6:
                self.g(72, r.randrange(0, 7), 73, r.randrange(0, 5), 74, r.randrange(0, 5))
            if r.random() < 0.6:
                self.xy(1, s)
            if r.random() < 0.3:
                self.g(41, r.choice([0.8, 0.01, 30]), 51, r.choice([15, 345, 120]))
            self.normal()
        elif t == "MTEXT":
            self.xy(0, s), self.c(40, r.uniform(0.5, size)), self.g(41, r.choice([0, size * 5]), 71, r.randrange(0, 11))
            m = r.choice(MTEXTS)
            if r.random() < 0.3:
                self.g(3, "uzun yazının ilk parçası " * 3 + m)
            self.g(1, m, 44, r.choice([1, 0.1, 1.5, 9]))
            if r.random() < 0.4:
                self.g(11, repr(r.uniform(-1, 1)), 21, repr(r.uniform(-1, 1)), 31, 0)
            else:
                self.c(50, r.uniform(0, 360))
            self.normal()
        elif t == "POINT":
            self.xy(0, s)
            if r.random() < 0.3:
                self.g(1, r.choice(["P.12", " "]), 3, "AĞAÇ")
        elif t in ("3DFACE", "SOLID", "TRACE"):
            for k in range(4):
                self.xy(k, s)
            if t == "3DFACE":
                self.g(70, r.choice([0, 1, 15]))
            else:
                self.normal()
        elif t == "INSERT":
            self.insert(s, blocks)
        elif t == "HATCH":
            self.hatch(s, size)
        elif t == "ELLIPSE":
            self.xy(0, s)
            self.g(11, repr(r.uniform(-size, size)), 21, repr(r.uniform(-size, size)), 31, 0), self.c(40, r.uniform(0.1, 1))
            if r.random() < 0.6:
                self.c(41, r.uniform(0, 6)), self.c(42, r.uniform(0, 6.283))
            self.normal()
        elif t == "SPLINE":
            self.g(70, r.choice([8, 9]))
            z = dict(z=True) if self.broken else r.choice([dict(z=False), dict(always=True)])
            for _ in range(r.randrange(0, 7)):
                self.xy(0, s, **z)
            for _ in range(r.choice([0, 0, 1, 2, 5])):
                self.xy(1, s, **z)
        elif t == "LEADER":
            for _ in range(r.randrange(1, 5)):
                self.xy(0, s)
        elif t == "DIMENSION":
            self.g(2, r.choice(["OLCU", "yok"])), self.xy(0, s)
        elif t == "OLE2FRAME":
            self.xy(0, s), self.xy(1, s)

    def insert(self, s, blocks):
        r = self.r
        self.g(2, r.choice(blocks + ["OLMAYAN"]))
        clip = r.random()
        if clip < 0.25:
            self.g(102, "{ACAD_XDICTIONARY", 360, r.choice(["D1", "D2", "D3", "D9"]), 102, "}")
        self.xy(0, s)
        for c in (41, 42, 43):
            if r.random() < 0.5:
                self.g(c, r.choice([2.0, -1.0, 0.5, 1.0]))
        if r.random() < 0.6:
            self.c(50, r.uniform(0, 360))
        if r.random() < 0.1:
            self.g(70, r.randrange(0, 4), 71, r.randrange(0, 4), 44, 12.5, 45, -8)
        self.normal()
        if 0.2 < clip < 0.35:
            self.g(1001, "PEGAXCAD", 1000, "XCLIP")
            for x, y in [(-3, -3), (6, -2), (4, 7), (-2, 5)]:
                self.g(1010, x, 1020, y)
        elif r.random() < 0.1:
            self.g(1001, "BASKA", 1070, 5, 1001, "PEGAXCAD", 1070, 35)

    def hatch(self, s, size):
        r = self.r
        ox, oy = (434000 + r.uniform(-s, s), 4188000 + r.uniform(-s, s)) if s > 100 else (0.0, 0.0)
        solid = r.random() < 0.4
        self.g(10, 0, 20, 0, 30, 0), self.normal()
        self.g(2, "DESEN", 70, int(solid), 71, 0)
        n = r.randrange(1, 4)
        self.g(91, n)
        for k in range(n):
            q = size * 4 / (k + 1)
            if r.random() < 0.5:
                self.g(92, 2, 72, 0, 73, 1, 93, 5)
                for a, b in [(-1, -1), (1, -1), (1.2, 0.3), (0.2, 1), (-1, 0.6)]:
                    self.g(10, repr(ox + a * q), 20, repr(oy + b * q))
            else:
                self.g(92, 1, 93, 3)
                self.g(72, 1, 10, repr(ox - q), 20, repr(oy), 11, repr(ox + q), 21, repr(oy))
                self.g(72, 2, 10, repr(ox), 20, repr(oy), 40, repr(q), 50, 0, 51, 90, 73, 1)
                self.g(72, 2, 10, repr(ox), 20, repr(oy), 40, repr(q), 50, 180, 51, 270, 73, 0)
            self.g(97, 0)
        self.g(75, 0, 76, 1)
        if not solid:
            self.g(52, 0, 41, 1, 77, 0, 78, 2)
            for ang in (r.choice([0, 45, 30.5]), 120):
                d = r.choice([[], [2.0, -1.0], [1.5, -0.5, 0.0, -0.5]])
                self.g(53, ang, 43, 1, 44, 2, 45, repr(-size / 5), 46, repr(size / 6), 79, len(d))
                for x in d:
                    self.g(49, x)
        if r.random() < 0.15:
            self.g(450, 1, 421, 0x3366CC)

    def saving(self):
        """Yalnız kaydetmede fark eden durumlar."""
        g = self.g
        g(0, "INSERT", 8, "A<b>/c", 2, "AGAC", 66, 1, 10, 434000, 20, 4188000)
        for k, tag in enumerate(["PARSEL NO", "Ada/No", ""]):
            g(0, "ATTRIB", 8, "0", 10, 434000 + k, 20, 4188000, 40, 1, 1, f"{k}", 2, tag, 70, 0, 7, "Başlık/1")
        g(0, "SEQEND", 0, "TEXT", 8, "a_B__C", 10, 434000, 20, 4188000, 40, 1, 7, "yalnız burada", 1, "漢字 Ω €")
        for dz in (0, 5e-10, 2e-9, 1e-6, 0.5):   # kot farkı 1e-9'dan küçükse düz çoklu çizgi
            g(0, "POLYLINE", 8, "0", 66, 1, 70, 8, 0, "VERTEX", 10, 434000, 20, 4188000, 30, 100, 70, 32)
            g(0, "VERTEX", 10, 434010, 20, 4188000, 30, repr(100 + dz), 70, 32, 0, "SEQEND")

    def file(self, count, odd):
        g = self.g
        g(999, "PegaXCad+ sentetik sınama dosyası", 0, "SECTION", 2, "HEADER", 9, "$ACADVER", 1, "AC1015", 9, "$LTSCALE", 40, "1.5", 9, "$PLINEGEN", 70, int(odd), 0, "ENDSEC")
        g(0, "SECTION", 2, "TABLES", 0, "TABLE", 2, "LTYPE")
        g(0, "LTYPE", 2, "KESIK", 70, 0, 40, 6, 49, 4, 74, 0, 49, -2, 74, 0)
        g(0, "LTYPE", 2, "NOKTA", 40, 3, 49, 0, 49, -3)
        g(0, "LTYPE", 2, "GRO", 40, 20, 49, 12, 74, 0, 49, -8, 74, 2, 46, 2.5, 50, 0, 44, -6, 45, -1.2, 9, "GRO")
        g(0, "LTYPE", 2, "TEK", 49, 5, 0, "ENDTAB", 0, "TABLE", 2, "LAYER")
        for n, c, f, lt, lw in [("YOL", 3, 0, "KESIK", 30), ("Şev", 40, 0, "GRO", -3), ("İSTİNAT", 5, 0, "Continuous", 50), ("GİZLİ", -4, 0, "Nokta", 0), ("gizli", -6, 0, "NOKTA", 9), ("DONUK", 2, 1, "TEK", 13), ("Yol", 1, 0, "GRO", 70)]:
            g(0, "LAYER", 2, n, 70, f, 62, c, 6, lt, 370, lw)
        g(0, "ENDTAB")
        if not self.broken:
            g(0, "TABLE", 2, "STYLE", 0, "STYLE", 2, "Standard", 3, "romans.shx", 41, 0.9)
            g(0, "STYLE", 2, "Başlık/1", 3, "arial.ttf", 4, "buyuk.shx", 40, 2.5, 41, 0, 50, 15, 70, 4, 71, 2, 0, "STYLE", 2, "BAşLıK/1", 3, "x.shx", 0, "ENDTAB")
        g(0, "ENDSEC", 0, "SECTION", 2, "BLOCKS")
        for i, b in enumerate(BLOCKS):
            g(0, "BLOCK", 8, "0", 2, b, 70, 0, 10, i, 20, -i, 30, 0)
            for _ in range(12):
                self.entity(10.0, BLOCKS[:i])
            if not self.broken:   # stil tabloda yok: tanıtıcı sırası blokların dolaşma sırasıyla verilir
                g(0, "TEXT", 8, "0", 10, 1, 20, 1, 40, 1, 7, f"stil {b}", 1, "yazı")
            if b == "DIS":   # yerleşim içindeki ölçü bloğu: çizgi tipi çevredeki yerleşimden gelmeli
                g(0, "DIMENSION", 8, "0", 2, "OLCU")
            if b == "OLCU":
                g(0, "LINE", 8, "0", 10, -40, 20, 0, 11, 60, 21, 5)
            if b == "Döngü":   # kendini içeren blok: derinlik sınırında durmalı
                g(0, "INSERT", 8, "0", 2, b, 10, 1, 20, 0)
            g(0, "ENDBLK")
        g(0, "ENDSEC", 0, "SECTION", 2, "ENTITIES")
        if not self.broken:
            self.saving()
        for _ in range(count):
            self.entity(400.0, BLOCKS)
            if odd and self.r.random() < 0.02:
                g(0, "VERTEX", 8, "yetim", 10, 1, 20, 2)
        g(0, "ENDSEC", 0, "SECTION", 2, "OBJECTS")
        for d, f in (("D1", "F1"), ("D2", "F2"), ("D3", "F3")):
            g(0, "DICTIONARY", 5, d, 3, "BASKA", 350, "0", 3, "ACAD_FILTER", 360, d + "A")
            g(0, "DICTIONARY", 5, d + "A", 3, "SPATIAL", 360, f)
        eye = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]
        for f, pts, m in (("F1", [(-5, -4), (5, 6)], eye + eye), ("F2", [(0, 0), (8, 0), (4, 9)], [0, 1, 0, -2, -1, 0, 0, 3, 0, 0, 1, 0] + eye), ("F3", [(0, 0), (6, 0), (6, 6), (3, 2), (0, 6)], eye + [1, 0, 0, 1, 0, 1, 0, -1, 0, 0, 1, 0])):
            g(0, "SPATIAL_FILTER", 5, f, 70, len(pts))
            for x, y in pts:
                g(10, x, 20, y)
            g(210, 0, 220, 0, 230, 1, 11, 0, 21, 0, 31, 0, 71, 1, 72, int(f == "F2"))
            if f == "F2":
                g(40, 99)
            g(73, 0)
            for v in m:
                g(40, v)
        g(0, "ENDSEC", 0, "EOF")


def main():
    out = Path(sys.argv[1])
    files = [
        ("sentetik-1254.dxf", 20, 1500, False, "cp1254", "\r\n", True),
        ("sentetik-utf8.dxf", 23, 1500, True, "utf-8", "\n", True),
        # kaydetme karşılaştırması: bozuk sayılı köşeyi hakemin görüntüleyicisi atlar, düzenleyicisi 0 sayar;
        # kotu eksik köşeli eğride de koordinatları kaydırır
        ("sentetik-kayit.dxf", 31, 1500, False, "utf-8", "\n", False),
    ]
    for name, seed, count, odd, enc, nl, broken in files:
        x = Gen(seed, broken)
        x.file(count, odd)
        t = "".join(f"{c:>3}{nl}{v}{nl}" for c, v in x.o)
        if odd:   # hizası bozuk satır: yalnız o satır atlanmalı
            t = t.replace(f"  0{nl}ENDBLK{nl}", f"bozuk satır{nl}  0{nl}ENDBLK{nl}", 1)
        (out / name).write_bytes(t.encode(enc))


main()
