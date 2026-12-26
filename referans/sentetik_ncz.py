#!/usr/bin/env python3
"""Sentetik NCZ: gerçek örneklerde geçmeyen okuma durumları (kesik çizgi, kotlu ve dolgulu alanlar, ek alanlı kayıtlar,
öznitelik bloğu, tanınmayan yapı, bozuk değerler…). Kullanım: sentetik_ncz.py <klasör>"""
import random, struct, sys

KEYS = [b"\x0a@TAR123456", b"\x0b@AMES123456", b""]
TEXTS = ["213.68", "İHALE SINIRI", "", " a b ", "€ “x”", "x" * 200]


def s(t, n):
    b = t if isinstance(t, bytes) else t.encode("cp1254")
    b = b[:n]
    return bytes([len(b)]) + b + bytes(n - len(b))


def rec(prefix, body):
    return bytes([prefix]) + struct.pack("<I", len(body)) + body


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)

    def pos(self):
        return 4188000 + self.r.uniform(0, 900), 434000 + self.r.uniform(0, 900)

    def z(self):
        return self.r.choice([0, 0, 812.35, 1e-4, 2e5, -45.5, float("nan"), self.r.uniform(-10, 1500)])

    def head(self, t, z=None):
        r, (n, e) = self.r, self.pos()
        color = r.choice([0, 0, 4, 48, 200, 255])
        z = self.z() if z is None else z
        first = r.choice([t, 0])   # eski sürümlerde ilk bayt 0
        b = bytes([first, t, r.choice([0, 1, 2, 3, 4, 5, 77])]) + struct.pack("<ddff", n, e, z, r.choice([0, 10]))
        return b + bytes([r.randrange(0, 8), 0, 0, 0, 0, color]) + bytes(81 - 33)

    def entity(self, t):
        r = self.r
        x = b"" if t == 12 or r.random() < 0.7 else bytes(11) + s(r.choice(KEYS)[1:], 16)
        n, e = self.pos()
        h = self.head(t)
        if t == 1:
            b = s(r.choice(["", "P.12", "382/56", " 7 "]), 10) + s(r.choice(["", "KK", "AĞAÇ"]), 6) + struct.pack("<fB", 5, 0)
        elif t == 2:
            b = struct.pack("<ddf", n, e, self.z())
        elif t == 3:
            b = struct.pack("<d", r.uniform(0.1, 50))
        elif t == 4:
            a, c = r.uniform(-7, 7), r.uniform(-7, 7)
            b = struct.pack("<dffHdd", r.uniform(1, 50), a, c, 0, a, c)
        elif t == 5:
            q = r.choice(TEXTS)
            b = struct.pack("<ff", r.uniform(0.5, 9), r.uniform(0, 6.3)) + b"\x43\0\0" + s(q, len(q))
        elif t == 6:
            b = struct.pack("<ffH", r.choice([1, 0.5, 0, 5000, float("nan")]), r.uniform(0, 6.3), 7)
        elif t == 7:
            nv = r.choice([0, 1, 2, 3, 5, 12])
            flat = r.random() < 0.5
            z = self.z()
            v = [(*self.pos(), z if flat else self.z()) for _ in range(nv)]
            if nv > 2 and r.random() < 0.1:
                v = [v[0]] * nv   # alansız: ad yazılmaz
            b = s(r.choice(["", "", "0/5848", "PARK"]), 10) + bytes(4) + bytes([r.choice([0, 0, 1, 2, 3, 16, 17, 19])]) + bytes(11)
            b += b"".join(struct.pack("<ddd", *q) for q in v) + bytes(r.choice([0, 0, 7]))
        elif t == 9:
            b = bytes(45) + b"".join(struct.pack("<ffB", r.uniform(-9, 9), r.uniform(-9, 9), r.randrange(2)) for _ in range(r.choice([0, 1, 2, 30])))
        elif t == 10:
            b = bytes(18) + struct.pack("<dd", r.choice([n, float("inf")]), e) + bytes(4)
        elif t == 12:
            n2, e2 = self.pos()
            b = struct.pack("<ddfddfff", n, e, 812.5, n2, e2, 1e-4, 0, 0)
        elif t == 13:
            f = lambda: r.choice([1, 1, -1, 2.5, 0, 1e5, float("nan")])
            b = s(r.choice(["AĞAÇ", "ic ice", " direk ", "", "YOK"]), 30) + bytes(12) + struct.pack("<ddd", r.choice([0, 1.5, -0.5, 1e6]), f(), f())
        else:
            b = bytes(r.randrange(0, 60))
        body = h + x + b
        if t not in (1, 4, 5, 7, 9, 13) and r.random() < 0.04:
            body = body[: r.randrange(82, max(83, len(body)))]   # kısa kayıt: sayılar sonraki kayıttan okunur (yayda hakem çöker)
        return rec(0x16 if x else 0x15, body)

    def attributed(self):
        """Tür 15: öznitelik bloğu kaydın boyuna dahil değildir."""
        h = self.head(15)
        extra = bytes(self.r.randrange(1, 90))
        return bytes([0x15]) + struct.pack("<I", 113) + h + bytes(24) + struct.pack("<iI", -2, 8 + len(extra)) + extra

    def linetype(self, name, count, items):
        b = bytes(82) + s(name, 10) + bytes([count]) + struct.pack("<ffH", 1, 0, 0)
        for dash, gap in items:
            b += struct.pack("<ffH", dash, gap, 0)
        return b + bytes(219 - len(b))

    def file(self, count):
        r = self.r
        kinds = [1, 2, 2, 3, 4, 5, 6, 7, 7, 7, 9, 10, 12, 13, 28, 37]
        types = [("DUZ", 1, [(500, 0)]), ("KESIK", 2, [(90, -40)]), ("IKILI", 4, [(120, -30), (0, 0), (20, -30)]), ("SEMBOL", 3, [(5, 1144)]),
                 ("SIFIR", 2, [(0, -3)]), ("UZUN", 254, [(400, 100)]), ("COK", 3, [(1500, -3), (1, -1)])]
        lt = b"".join(self.linetype(*t) for t in types)
        layers = [("0NC_DEFAULT", 1, 1), ("YOL", 4, 1), ("yol", 2, 1), ("", 0, 1), ("ŞEV", 300, 0), ("KAPALI", 0, 0)]
        table = bytes(10) + b"\1" + struct.pack("<H", len(layers))
        for name, color, on in layers:
            table += bytes([0xFC | on, 0, 0x12, 0]) + s(name, 20) + struct.pack("<HH", color, 1)
        blocks = rec(0x0D, b"")
        for name in ["AĞAÇ", "ic ice", " direk ", "", "AĞAÇ"]:
            inner = [self.entity(r.choice([1, 2, 3, 4, 5, 6, 7, 13] if name != "AĞAÇ" else [2, 3, 7])) for _ in range(8)]
            blocks += rec(0x0F, s(name, 30)) + b"".join(inner) + rec(0x10, b"")
        objects = rec(0x17, b"")
        for k in range(count):
            objects += self.entity(r.choice(kinds))
            if k % 40 == 7:
                objects += self.attributed()
            if k % 90 == 11:
                objects += rec(r.choice([0x1E, 0x1B, 0x1D]), bytes(30)) + rec(0x21, b"\x09" + bytes(25))
            if k % 100 == 13:   # tanınmayan yapı: ardından zincir yeniden bulunmalı
                objects += rec(0x15, bytes([11, 11]) + bytes(90)) + bytes([0x14, 0x21, 9, 0, 0, 0, 5]) + b"".join(self.entity(2) for _ in range(3))
        objects += rec(0x15, bytes([14, 14]) + bytes(79))
        parts, at, where = [], 125, []
        for p in [rec(2, bytes(366)), rec(3, struct.pack("<d", 1)), rec(4, bytes(32)), rec(0x19, s("8.5.5.1077", 10)), rec(0x0E, bytes(45054)),
                  rec(8, lt), rec(6, table), rec(0x0B, bytes(84)), rec(0x0C, bytes(84)), blocks, objects]:
            parts.append(p), where.append(at)
            at += len(p)
        user, _, _, _, image, types_at, layers_at, fonts, symbols, blocks_at, objects_at = where
        assert types_at + 5 + 82 == 0xB28C
        h = struct.pack("<11I", at, user, layers_at, types_at, 0, 0, fonts, symbols, image, blocks_at, objects_at)
        h += struct.pack("<ddddI", 4188000, 434000, 4188900, 434900, count)
        return rec(1, h + bytes(120 - len(h))) + b"".join(parts)


if __name__ == "__main__":
    open(f"{sys.argv[1]}/sentetik.ncz", "wb").write(Gen(5).file(1500))
