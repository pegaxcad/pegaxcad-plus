#!/usr/bin/env python3
"""Sentetik DWG üreteci (R13–2018): gerçek dosyalarda bulunmayan durumların örnekleri.

Çıktı: testdata/sentetik-r13.dwg … sentetik-r2018.dwg (her çalıştırmada bayt bayt aynı).
Yalnız okuyucu sınaması içindir: sağlama toplamları ve okuyucunun kullanmadığı bölümler sıfırdır, AutoCAD açmaz.
"""
import math
import struct
import sys
from pathlib import Path

PI = math.pi
MODEL, PAPER, OWNED = 2, 1, 0


class Bits:
    def __init__(self, wide=False):
        self.b = []
        self.t = Bits() if wide else None  # 2007+: metinler ayrı akışta, UTF-16

    def bit(self, *v):
        self.b += [int(bool(x)) for x in v]

    def bb(self, v):
        self.bit(v & 2, v & 1)

    def rc(self, *v):
        for x in v:
            self.b += [x >> k & 1 for k in range(7, -1, -1)]

    def raw(self, b):
        self.rc(*b)

    def rs(self, v):
        self.raw(struct.pack("<H", v & 0xFFFF))

    def rl(self, v):
        self.raw(struct.pack("<I", v & 0xFFFFFFFF))

    def rd(self, *v):
        for x in v:
            self.raw(struct.pack("<d", x))

    def bs(self, *vs):
        for v in vs:
            if v == 0:
                self.bb(2)
            elif v == 256:
                self.bb(3)
            elif 0 < v < 256:
                self.bb(1), self.rc(v)
            else:
                self.bb(0), self.rs(v)

    def bl(self, v):
        if v == 0:
            self.bb(2)
        elif 0 < v < 256:
            self.bb(1), self.rc(v)
        else:
            self.bb(0), self.rl(v)

    def bd(self, *vs):
        for v in vs:
            if v == 0:
                self.bb(2)
            elif v == 1:
                self.bb(1)
            else:
                self.bb(0), self.rd(v)

    def dd(self, v, d):
        a, b = struct.pack("<d", v), struct.pack("<d", d)
        if a == b:
            self.bb(0)
        elif a[4:] == b[4:]:
            self.bb(1), self.raw(a[:4])
        elif a[6:] == b[6:]:
            self.bb(2), self.raw(a[4:6] + a[:4])
        else:
            self.bb(3), self.raw(a)

    def h(self, h, code=5):
        n = (h.bit_length() + 7) // 8
        self.rc(code << 4 | n)
        self.raw(h.to_bytes(n, "big"))

    def bll(self, v):
        n = (v.bit_length() + 7) // 8
        self.bit(n & 4), self.bb(n & 3), self.raw(v.to_bytes(n, "little"))

    def cmc(self, index, rgb=None, names=()):
        """2004+ rengi. rgb verilmezse ACI (256: katmandan)."""
        self.bs(index if rgb is not None else 0)
        self.rl_as_bl(0x0200_0000 | rgb if rgb is not None else 0xC000_0000 if index == 256 else 0xC300_0000 | index)
        self.rc(sum(1 << i for i, n in enumerate(names) if n))
        for n in names:
            if n:
                self.tv(n)

    def rl_as_bl(self, v):
        self.bb(0), self.rl(v)

    def text_end(self):
        """Metin akışını, boyunu ve varlık bitini ekler."""
        n = len(self.t.b)
        if n:
            self.b += self.t.b
            if n >= 0x8000:
                self.rs(n >> 15), self.rs(n & 0x7FFF | 0x8000)
            else:
                self.rs(n)
        self.bit(n)

    def tv(self, s):
        if self.t:
            b = s.encode("utf-16le")
            self.t.bs(len(b) // 2), self.t.raw(b)
            return
        b = s if isinstance(s, bytes) else s.encode("cp1254")
        self.bs(len(b))
        self.raw(b)

    def bytes(self):
        b = self.b + [0] * (-len(self.b) % 8)
        return bytes(int("".join(map(str, b[k : k + 8])), 2) for k in range(0, len(b), 8))


def modular(v, signed=False):
    neg, v = v < 0, abs(v)
    out = []
    while v >= (64 if signed else 128):
        out.append(v & 127 | 128)
        v >>= 7
    out.append(v | (64 if neg else 0))
    return bytes(out)


# ------------------------------------------------------------------ OLE: bileşik belge ve Windows meta dosyası


def wmf(placeable):
    out = []

    def rec(fn, *words, tail=b""):
        body = b"".join(struct.pack("<h", w) if isinstance(w, int) else w for w in words) + tail
        body += b"\0" * (len(body) % 2)
        out.append(struct.pack("<IH", 3 + len(body) // 2, fn) + body)

    def rgb(r, g, b):
        return struct.pack("<BBBB", r, g, b, 0)

    def font(h, esc, charset, face):
        rec(0x02FB, h, 0, esc, 0, 400, bytes([0, 0, 0, charset, 0, 0, 0, 0]), tail=face + b"\0")

    def ext(x, y, s, opt=0, rect=()):
        rec(0x0A32, y, x, len(s), opt, *rect, tail=s)

    rec(0x020B, 10, 20)  # SETWINDOWORG y, x
    rec(0x020C, 1000, 2000)  # SETWINDOWEXT y, x
    rec(0x02FA, 0, 1, 0, rgb(255, 0, 0))  # 0: kırmızı kalem
    rec(0x02FA, 5, 1, 0, rgb(9, 9, 9))  # 1: boş kalem
    rec(0x02FC, 0, rgb(0, 128, 255), 0)  # 2: fırça
    rec(0x02FC, 1, rgb(1, 1, 1), 0)  # 3: boş fırça
    font(-120, 0, 162, b"Arial Tur")  # 4
    font(100, 450, 238, b"Arial")  # 5
    rec(0x00F7, 0)  # 6: palet
    rec(0x012D, 0)
    rec(0x012D, 2)
    rec(0x0214, 100, 100)  # MOVETO y, x
    rec(0x0213, 100, 900)  # LINETO
    rec(0x0213, 500, 900)
    rec(0x0324, 4, 100, 100, 400, 100, 400, 300, 100, 300)  # eksenlere koşut dikdörtgen
    rec(0x0324, 4, 100, 100, 400, 120, 400, 300, 100, 300)  # eğik dörtgen
    rec(0x0325, 3, 500, 500, 600, 700, 800, 500)
    rec(0x001E)
    rec(0x012D, 1)
    rec(0x012D, 3)
    rec(0x041B, 900, 900, 600, 600)  # görünmez dikdörtgen
    rec(0x0213, 10, 10)
    rec(0x0127, -1)
    rec(0x041B, 900, 900, 600, 600)  # RECTANGLE b, r, t, l
    rec(0x01F0, 0)
    rec(0x02FA, 0, 1, 0, rgb(0, 200, 0))  # silinen 0 numarayı alır
    rec(0x012D, 0)
    rec(0x0213, 900, 300)
    rec(0x012D, 4)
    rec(0x012D, 6)
    rec(0x012D, 4000)
    rec(0x0209, rgb(10, 20, 30))
    rec(0x0201, rgb(200, 210, 220))
    for op in (0x42, 0xFF0062, 0xF00021):
        rec(0x061D, struct.pack("<I", op), 50, 60, 700, 100)  # PATBLT h, w, y, x
    rec(0x0940, struct.pack("<I", 0xF00021), 0, 0, 0, 30, 40, 720, 300)
    for align in (0, 24, 8, 6, 2, 26):
        rec(0x012E, align)
        ext(200, 300 + align, "ŞİĞ ölçü  ".encode("cp1254"))
    ext(300, 350, b"kutulu", 2, (290, 340, 500, 460))
    rec(0x0102, 1)
    ext(300, 380, b"saydam", 2, (290, 340, 500, 460))
    ext(300, 390, b"   ")
    rec(0x012D, 5)
    rec(0x0521, 5, b"d\xf5n\xfck\0", 640, 740)  # TEXTOUT; windows-1250
    rec(0x0521, 200, b"eksik")  # bozuk kayıt
    rec(0x0626, 1, 2, 3)  # tanınmayan işlev
    rec(0)
    body = b"".join(out)
    head = struct.pack("<HHHIHIH", 1, 9, 0x300, 9 + len(body) // 2, 16, 40, 0)
    if placeable:
        head = struct.pack("<IHhhhhHIH", 0x9AC6CDD7, 0, 20, 10, 2020, 1010, 96, 0, 0) + head
    return head + body


def cfb(streams, mini_cutoff=4096):
    """En küçük bileşik belge: 512 baytlık kesim, 64 baytlık mini kesim."""
    sectors, fat = [], []

    def store(data):
        if not data:
            return -2
        start, n = len(sectors), (len(data) + 511) // 512
        for k in range(n):
            sectors.append(data[512 * k : 512 * (k + 1)].ljust(512, b"\0"))
            fat.append(start + k + 1 if k < n - 1 else -2)
        return start

    def entry(name, kind, start, size, child=-1):
        n = name.encode("utf-16le") + b"\0\0"
        return n.ljust(64, b"\0") + struct.pack("<HBBiii", len(n), kind, 1, -1, -1, child) + bytes(36) + struct.pack("<iII", start, size, 0)

    mini, mini_fat, entries = b"", [], []
    for name, data in streams:
        if len(data) >= mini_cutoff:
            entries.append((name, store(data), len(data)))
            continue
        start, n = len(mini) // 64, (len(data) + 63) // 64
        mini += data.ljust(64 * n, b"\0")
        mini_fat += [start + k + 1 if k < n - 1 else -2 for k in range(n)]
        entries.append((name, start, len(data)))
    root = store(mini)
    mf = struct.pack(f"<{len(mini_fat)}i", *mini_fat)
    mf = mf.ljust(-(-len(mf) // 512) * 512, b"\xff")
    mini_fat_at = store(mf)
    dir_at = store(entry("Root Entry", 5, root, len(mini), 1) + b"".join(entry(n, 2, s, z) for n, s, z in entries))
    fat_at = len(sectors)
    fat.append(-3)
    assert len(fat) <= 128
    sectors.append(struct.pack("<128i", *(fat + [-1] * (128 - len(fat)))))
    head = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + bytes(16) + struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + bytes(10)
    head += struct.pack("<IiIIiIiI", 1, dir_at, 0, mini_cutoff, mini_fat_at, len(mf) // 512, -2, 0)
    head += struct.pack("<109i", fat_at, *[-1] * 108)
    return head + b"".join(sectors)


def presentation(meta, name=None, fmt=3):
    head = struct.pack("<ii", -1, fmt) if name is None else struct.pack("<i", len(name)) + name
    return head + struct.pack("<iiiii", 4, 1, -1, 2, 0) + struct.pack("<iii", 5000, 3000, len(meta)) + meta


def ole(corners, compound=b""):
    return struct.pack("<H", 0x5580) + struct.pack("<12d", *corners) + bytes(30) + compound


# ------------------------------------------------------------------ 2004+ kabı: LZ77, sayfa ve bölüm haritaları


def lz77(d):
    """Üç geri başvuru biçimini de kullanan açgözlü sıkıştırıcı."""
    out, seen, i, lit = bytearray(), {}, 0, 0

    def long(n):
        while n > 255:
            out.append(0)
            n -= 255
        out.append(n)

    def literals(a, b, at):
        """at: önceki eşleşmenin sonundaki, küçük sayıları taşıyan bayt."""
        n = b - a
        if n == 0:
            return
        if at is None and n < 200 and n != 5:
            out.append(17 + n)
        elif at is not None and n < 4:
            out[at] |= n
        else:
            assert n >= 4
            if n <= 18:
                out.append(n - 3)
            else:
                out.append(0), long(n - 18)
        out.extend(d[a:b])

    last = None
    while i < len(d):
        key = d[i : i + 4]
        j = seen.get(key, -1) if len(key) == 4 else -1
        seen[key] = i
        dist = i - j
        if j < 0 or dist > 0xBFFF or i == 0:
            i += 1
            continue
        n = 4
        while i + n < len(d) and d[j + n] == d[i + n]:
            n += 1
        literals(lit, i, last)
        if dist <= 0x400 and n <= 14:
            last = len(out)
            out.extend([n + 1 << 4 | (dist - 1 & 3) << 2, dist - 1 >> 2])
        else:
            op, mask, off = (0x20, 0x1F, dist - 1) if dist <= 0x4000 else (0x10 | (dist - 0x4000 >> 14) << 3, 7, dist - 0x4000)
            if n - 2 <= mask:
                out.append(op | n - 2)
            else:
                out.append(op), long(n - 2 - mask)
            last = len(out)
            out.extend([(off & 0x3F) << 2, off >> 6 & 0xFF])
        for k in range(i + 1, min(i + n, len(d) - 3)):
            seen[d[k : k + 4]] = k
        i += n
        lit = i
    literals(lit, len(d), last)
    return bytes(out) + b"\x11\0\0"


class Container:
    PAGE = 0x7400

    def __init__(self, compress=True):
        self.compress = compress
        self.pages, self.sections, self.at, self.body = [], [], 0x100, b""

    def add(self, number, data, gap=False):
        data = data.ljust(-(-len(data) // 32) * 32, b"\0")
        self.pages.append((-number if gap else number, len(data)))
        self.body += data
        self.at += len(data)

    def section(self, name, data):
        pages = []
        for off in range(0, len(data), self.PAGE):
            part = data[off : off + self.PAGE]
            if not any(part):
                continue  # sıfır sayfa yazılmaz
            packed = lz77(part) if self.compress else part
            head = [0x4163_043B, len(self.sections) + 1, len(packed), len(part), off, 0, 0, 0]
            number = len(self.pages) + 1
            pages.append((number, len(packed), off))
            self.add(number, struct.pack("<8I", *(v ^ 0x4164_536B ^ self.at for v in head)) + packed)
            if len(self.pages) == 2:
                self.add(len(self.pages) + 1, bytes(64), gap=True)
        self.sections.append((name, len(data), pages))

    def system(self, kind, data):
        packed = lz77(data)
        return struct.pack("<5I", kind, len(data), len(packed), 2, 0) + packed

    def finish(self):
        m = struct.pack("<5I", len(self.sections), 2, self.PAGE, 0, len(self.sections))
        for i, (name, size, pages) in enumerate(self.sections):
            m += struct.pack("<QIIIIII", size, len(pages), self.PAGE, 1, 2 if self.compress else 1, i + 1, 0) + name.encode().ljust(64, b"\0")
            m += b"".join(struct.pack("<iIQ", *p) for p in pages)
        map_id = len(self.pages) + 1
        self.add(map_id, self.system(0x4163_003B, m))
        address = self.at
        m = b"".join(struct.pack("<iI", *p) + (struct.pack("<4i", 1, 0x700, 2, 0x900) if p[0] < 0 else b"") for p in self.pages)
        self.add(map_id + 1, self.system(0x4163_0E3B, m))
        head = bytearray(b"AcFssFcAJMB\0".ljust(0x6C, b"\0"))
        struct.pack_into("<Q", head, 84, address - 0x100)
        struct.pack_into("<i", head, 92, map_id)
        seed = 1
        for i in range(len(head)):
            seed = (seed * 0x343FD + 0x269EC3) & 0xFFFF_FFFF
            head[i] ^= seed >> 16 & 0xFF
        return bytes(head).ljust(0x80, b"\0") + self.body


# ------------------------------------------------------------------ 2007 kabı: kendi sıkıştırması, serpiştirilmiş sayfalar

# n baytlık değişmez blokta çıktının k. baytının kaynaktaki yeri (satır n)
LZ2007_ORDER = [bytes.fromhex(x) for x in """
00
0100
020100
00010203
0400010203
050102030400
06050102030400
0001020304050607
080001020304050607
09010203040506070800
0a09010203040506070800
08090a0b0001020304050607
0c08090a0b0001020304050607
0d090a0b0c010203040506070800
0e0d090a0b0c010203040506070800
08090a0b0c0d0e0f0001020304050607
090a0b0c0d0e0f10080001020304050607
11090a0b0c0d0e0f10010203040506070800
12111008090a0b0c0d0e0f0001020304050607
1011121308090a0b0c0d0e0f0001020304050607
141011121308090a0b0c0d0e0f0001020304050607
15141011121308090a0b0c0d0e0f0001020304050607
1615141011121308090a0b0c0d0e0f0001020304050607
101112131415161708090a0b0c0d0e0f0001020304050607
11121314151617181008090a0b0c0d0e0f0001020304050607
1911121314151617181008090a0b0c0d0e0f0001020304050607
1a1911121314151617181008090a0b0c0d0e0f0001020304050607
18191a1b101112131415161708090a0b0c0d0e0f0001020304050607
1c18191a1b101112131415161708090a0b0c0d0e0f0001020304050607
1d1c18191a1b101112131415161708090a0b0c0d0e0f0001020304050607
1e1a1b1c1d12131415161718190a0b0c0d0e0f101102030405060708090100
""".split("\n")[:-1]]


def lz2007(d):
    """2007 eşleşme biçimlerinin hepsini kullanan açgözlü sıkıştırıcı."""
    out, seen, i, lit = bytearray(), {}, 0, 0
    last = None  # önceki eşleşmenin, sonraki değişmez sayısını (1–7) taşıyan baytı
    chained = False  # önceki öğe de eşleşme

    def literals(a, b):
        n = b - a
        if n == 0:
            return
        if n < 8 and last is None:
            out.extend([0x20, 9, 9, n])
        elif n < 8:
            out[last] |= n
        elif n < 0x17:
            out.append(n - 8)
        else:
            out.append(0x0F)
            n -= 0x17
            out.append(min(n, 0xFF))
            if n >= 0xFF:
                n -= 0xFF
                while n >= 0xFFFF:
                    out.extend([0xFF, 0xFF])
                    n -= 0xFFFF
                out.extend(struct.pack("<H", n))
        while b - a >= 32:
            out.extend(d[a + 24 : a + 32] + d[a + 16 : a + 24] + d[a + 8 : a + 16] + d[a : a + 8])
            a += 32
        part = bytearray(b - a)
        for k, at in enumerate(LZ2007_ORDER[b - a]):
            part[at] = d[a + k]
        out.extend(part)

    while i < len(d):
        key = d[i : i + 4]
        j = seen.get(key, -1) if len(key) == 4 else -1
        seen[key] = i
        dist = i - j
        if j < 0 or dist > 0xFFFF:
            i += 1
            continue
        n = 4
        while i + n < len(d) and d[j + n] == d[i + n]:
            n += 1
        literals(lit, i)
        chained = last is not None and lit == i
        o = dist - 1
        if n <= (14 if chained else 15) and o < 0x200:
            out.extend([n << 4 | o & 15, o >> 4 << 3])
        elif n <= 18 and o < 0x2000:
            out.extend([0x10 | n - 3, o & 0xFF, o >> 8 << 3])
        elif 19 <= n <= 50 and o < 0x1000:
            k = n - 19
            out.extend([(0xF0 if chained else 0) | k & 15, o & 0xFF, k >> 4 << 7 | o >> 8 << 3])
        elif n < 0x100:
            out.extend([0x20 | n & 7, dist & 0xFF, dist >> 8, n & 0xF8])
        else:
            n = min(n, 0x100 + 0xFFFF)
            k = n - 0x100
            out.extend([0x28 | k & 7, o & 0xFF, o >> 8, k >> 3 & 0xFF, k >> 11 << 3])
        last = len(out) - 1
        for k in range(i + 1, min(i + n, len(d) - 3)):
            seen[d[k : k + 4]] = k
        i += n
        lit = i
    literals(lit, len(d))
    return bytes(out)


def interleave(data, block):
    """Reed–Solomon bloklarına serpiştirir. Hata düzeltme baytları gerçek değildir (okuyucu kullanmaz)."""
    n = max(1, -(-len(data) // block))
    data = data.ljust(n * block, b"\xEE")
    out = bytearray(b"\xDD" * (n * 255))
    for i in range(n):
        out[i : n * block : n] = data[block * i : block * (i + 1)]
    return bytes(out)


class Container2007(Container):
    PAGE = 0x7400

    def __init__(self, compress=True):
        super().__init__(compress)
        self.at = 0x480
        if not compress:
            self.PAGE = 0x400  # nesne haritası da birkaç sayfaya bölünsün

    def pack(self, data):
        packed = lz2007(data) if self.compress else data
        return packed if len(packed) < len(data) else data

    def section(self, name, data):
        pages = []
        for off in range(0, len(data), self.PAGE):
            part = data[off : off + self.PAGE]
            if not any(part):
                continue  # sıfır sayfa yazılmaz
            packed = self.pack(part)
            number = len(self.pages) + 1
            pages.append((off, len(part), number, len(part), len(packed), 0, 0))
            self.add(number, interleave(packed.ljust(-(-len(packed) // 8) * 8, b"\xCC"), 251))
            if len(self.pages) == 2:
                self.add(len(self.pages) + 1, bytes(64), gap=True)
        self.sections.append((name, len(data), pages))

    def system(self, data, repeat):
        packed = self.pack(data)
        return len(packed), interleave(packed.ljust(-(-len(packed) // 8) * 8, b"\xCC") * repeat, 239)

    def finish(self):
        m = b""
        for name, size, pages in [("", 0, [])] + self.sections:
            name = name.encode("utf-16le") + b"\0\0" if name else b""
            m += struct.pack("<8Q", size, self.PAGE, 0, 0, len(name), 0, 4, len(pages)) + name
            # dosyada sıra karışık olabilir
            m += b"".join(struct.pack("<7Q", *p) for p in reversed(pages))
        f = [0] * 34
        map_id = f[24] = len(self.pages) + 1
        f[25], f[27] = len(m), 2
        f[22], page = self.system(m, 2)
        self.add(map_id, page)
        f[7] = self.at - 0x480
        m = b"".join(struct.pack("<Qq", p[1], p[0]) for p in self.pages)
        f[11], f[3] = len(m), 3
        f[10], page = self.system(m, 3)
        self.add(map_id + 1, page)
        head = struct.pack("<34Q", *f)
        packed = lz2007(head) if self.compress else b""
        head = interleave((bytes(24) + struct.pack("<ii", len(packed), 0) + (packed or head)).ljust(3 * 239, b"\0"), 239)
        return head.ljust(0x400, b"\0") + self.body


# ------------------------------------------------------------------ DWG


class Dwg:
    CLASSES = ["LWPOLYLINE", "HATCH", "SPATIAL_FILTER", "ACDBDICTIONARYWDFLT", "ACAD_TABLE", "BILINMEYEN"]

    def __init__(self, version, maintenance=0):
        self.v, self.maintenance = version, maintenance
        self.paged, self.wide = version >= 1018, version >= 1021  # 2004+ kabı; ayrı metin akışı
        self.v10 = version >= 1024
        self.old = version < 1015
        self.objects = []  # (tutamaç, baytlar)
        self.next = 0x30
        self.layer = self.ltype = 0

    def nh(self):
        self.next += 1
        return self.next

    def cls(self, name):
        return 500 + self.CLASSES.index(name)

    def finish(self, kind, h, eed, after_eed, body, handles, map_handle):
        """after_eed: R13/R14'te RL'den önceki bitler (varlıklarda önizleme)."""

        def build(rl):
            o = Bits()
            if not self.v10:
                o.bs(kind)
            elif kind < 256:
                o.bb(0), o.rc(kind)
            elif kind - 0x1F0 < 256 and kind % 2:
                o.bb(1), o.rc(kind - 0x1F0)
            else:
                o.bb(2), o.rs(kind)
            if not self.old and not self.v10:
                o.rl(rl)
            o.h(h, 0)
            for data in eed:
                o.bs(len(data)), o.h(0x12), o.raw(data)
            o.bs(0)
            o.b += after_eed.b
            if self.old:
                o.rl(rl)
            o.b += body.b
            if self.wide:
                o.t = body.t
                o.text_end()
            return o

        o = build(len(build(0).b))
        size = b""
        if self.v10:
            size = modular(-(-(len(o.b) + len(handles.b)) // 8) * 8 - len(o.b))
        o.b += handles.b
        data = o.bytes()
        n = len(data)
        ms = struct.pack("<H", n) if n < 0x8000 else struct.pack("<HH", n & 0x7FFF | 0x8000, n >> 15)
        self.objects.append((map_handle or h, ms + size + data + b"\0\0"))
        return h

    def reactors(self, o, hs, reactors, xdic):
        o.bl(len(reactors))
        for r in reactors:
            hs.h(r, 4)
        if self.paged:
            o.bit(not xdic)
        if xdic or not self.paged:
            hs.h(xdic, 3)
        if self.v >= 1027:
            o.bit(0)

    def entity_color(self, o, hs, color, rgb, book, alpha):
        """2004+: bayraklar üst baytta; katalog rengi tutamaçla."""
        flags = 0x4000 * book | 0x8000 * (rgb is not None) | 0x2000 * (alpha is not None)
        o.bs(color | flags)
        if rgb is not None and not book:
            o.rl_as_bl(0xC200_0000 | rgb)
        if alpha is not None:
            o.rl_as_bl(0x0200_0000 | alpha)
        if book:
            hs.h(0x66)

    def record(self, kind, write, h=None, owner=1, reactors=(), xdic=0, handles=()):
        h = h or self.nh()
        body, hs = Bits(self.wide), Bits()
        hs.h(owner, 4)
        self.reactors(body, hs, reactors, xdic)
        write(body, hs)
        for x in handles:
            hs.h(x)
        return self.finish(kind, h, [], Bits(), body, hs, None)

    def ent(self, kind, write, h=None, mode=MODEL, owner=0, links=None, color=256, layer=None, ltype=0, lt=None, scale=1.0,
            invisible=False, lw=29, xdic=0, reactors=(), eed=(), preview=b"", map_handle=None,
            rgb=None, book=False, alpha=None, material=0, visual=0):
        h = h or self.nh()
        body, hs, pre = Bits(self.wide), Bits(), Bits()
        pre.bit(preview)
        if preview:
            (pre.bll if self.v10 else pre.rl)(len(preview)), pre.raw(preview)
        body.bb(mode)
        if mode == OWNED:
            # göreli tutamaç kodları da sınansın
            d = h - owner
            if d == 1:
                hs.rc(0x80)
            elif d == -1:
                hs.rc(0x60)
            elif d > 0:
                hs.h(d, 0xC)
            else:
                hs.h(-d, 0xA)
        self.reactors(body, hs, reactors, xdic)
        layer = layer or self.layer
        if self.old:
            hs.h(layer)
            body.bit(not lt)
            if lt:
                hs.h(lt)
        if self.paged:
            self.entity_color(body, hs, color, rgb, book, alpha)
        else:
            body.bit(links is None)
            for x in links or ():
                hs.h(x, 4)
            body.bs(color)
        body.bd(scale)
        if self.old:
            body.bs(int(invisible))
        else:
            hs.h(layer)
            body.bb(3 if lt else ltype)
            if lt:
                hs.h(lt)
            if self.wide:
                body.bb(3 if material else 0), body.rc(0)
                if material:
                    hs.h(material)
            body.bb(3 if visual else 0)
            if visual:
                hs.h(visual)
            if self.v10:
                body.bit(visual, 0, visual)
                if visual:
                    hs.h(visual), hs.h(visual)
            body.bs(int(invisible)), body.rc(lw)
        write(body, hs)
        return self.finish(kind, h, eed, pre, body, hs, map_handle)

    # ortak alan biçimleri
    def thick(self, o, v=0.0):
        if self.old:
            o.bd(v)
        else:
            o.bit(v == 0)
            if v:
                o.bd(v)

    def normal(self, o, n=(0.0, 0.0, 1.0)):
        if self.old:
            o.bd(*n)
        else:
            o.bit(n == (0.0, 0.0, 1.0))
            if n != (0.0, 0.0, 1.0):
                o.bd(*n)

    # ---- varlıklar
    def line(self, p, q, **k):
        def w(o, _):
            if self.old:
                return o.bd(*p, *q)
            flat = p[2] == 0 and q[2] == 0
            o.bit(flat)
            for i in range(2 if flat else 3):
                o.rd(p[i]), o.dd(q[i], p[i])

        return self.ent(19, w, **k)

    def arc(self, c, r, a=None, n=(0.0, 0.0, 1.0), t=0.0, **k):
        def w(o, _):
            o.bd(*c, r), self.thick(o, t), self.normal(o, n)
            if a:
                o.bd(*a)

        return self.ent(17 if a else 18, w, **k)

    def text(self, s, p, h=2.5, z=0.0, al=None, n=(0.0, 0.0, 1.0), obl=0.0, rot=0.0, wf=1.0, ha=0, va=0, gen=0, t=0.0, kind=1, tag="", flags=0, style=0, lines=False, **k):
        def w(o, hs):
            a = al or p
            if self.old:
                o.bd(z), o.rd(*p, *a), o.bd(*n, t, obl, rot, h, wf), o.tv(s), o.bs(gen, ha, va)
            else:
                absent = [z == 0, al is None, obl == 0, rot == 0, wf == 1, gen == 0, ha == 0, va == 0]
                o.rc(sum(1 << i for i, v in enumerate(absent) if v))
                if z:
                    o.rd(z)
                o.rd(*p)
                if al:
                    o.dd(a[0], p[0]), o.dd(a[1], p[1])
                self.normal(o, n), self.thick(o, t)
                for v, skip in ((obl, obl == 0), (rot, rot == 0), (h, False), (wf, wf == 1)):
                    if not skip:
                        o.rd(v)
                o.tv(s)
                for v in (gen, ha, va):
                    if v:
                        o.bs(v)
            if kind != 1 and self.v10:
                o.rc(0)
                if self.v >= 1032:
                    o.rc(4 if lines else 1)
            if kind != 1 and not (lines and self.v >= 1032):
                o.tv(tag), o.bs(0), o.rc(flags)
                if kind == 3:
                    o.tv("Soru?")
            hs.h(style)

        return self.ent(kind, w, **k)

    def mtext(self, s, p, width=0.0, h=2.0, attach=1, d=(1.0, 0.0, 0.0), spacing=1.0, style=0, **k):
        def w(o, hs):
            o.bd(*p, 0.0, 0.0, 1.0, *d, width)
            if self.wide:
                o.bd(77.0)  # çerçeve yüksekliği
            o.bd(h), o.bs(attach, 5), o.bd(1.0, 2.0), o.tv(s)
            if not self.old:
                o.bs(1), o.bd(spacing), o.bit(0)
            hs.h(style)

        return self.ent(44, w, **k)

    def lwpoly(self, pts, closed=False, bulges=(), widths=(), cw=0.0, z=0.0, n=None, t=0.0, ids=(), fixed=True, **k):
        def w(o, _):
            f = [(1, n), (2, t), (4, cw), (8, z), (0x10, bulges), (0x20, widths), (0x200, closed), (0x400, ids)]
            o.bs(sum(b for b, v in f if v))
            for v in (cw, z, t):
                if v:
                    o.bd(v)
            if n:
                o.bd(*n)
            o.bl(len(pts))
            for v in (bulges, ids, widths):
                if v:
                    o.bl(len(v))
            for i, p in enumerate(pts):
                if self.old or i == 0:
                    o.rd(*p)
                else:
                    o.dd(p[0], pts[i - 1][0]), o.dd(p[1], pts[i - 1][1])
            o.bd(*bulges)
            for i in ids:
                o.bl(i)
            for a in widths:
                o.bd(*a)

        return self.ent(77 if fixed and not self.old else self.cls("LWPOLYLINE"), w, **k)

    def insert(self, block, p, s=(1.0, 1.0, 1.0), rot=0.0, n=(0.0, 0.0, 1.0), grid=None, atts=(), kind=None, **k):
        """atts: öznitelik yazan işlevler (sahip tutamacıyla çağrılır)."""

        def w(o, hs):
            o.bd(*p)
            if self.old:
                o.bd(*s)
            elif s == (1.0, 1.0, 1.0):
                o.bb(3)
            elif s[0] == s[1] == s[2]:
                o.bb(2), o.rd(s[0])
            elif s[0] == 1.0:
                o.bb(1), o.dd(s[1], 1.0), o.dd(s[2], 1.0)
            else:
                o.bb(0), o.rd(s[0]), o.dd(s[1], s[0]), o.dd(s[2], s[0])
            o.bd(rot, *n), o.bit(atts)
            if atts and self.paged:
                o.bl(len(atts))
            if grid:
                o.bs(*grid[:2]), o.bd(*grid[2:])
            hs.h(block)
            if atts:
                hs.h(h + 1, 4), hs.h(h + len(atts), 4), hs.h(h + len(atts) + 1, 3)

        h = self.nh()
        self.ent(kind or (8 if grid else 7), w, h=h, **k)
        for a in atts:
            a(h)
        if atts:
            self.ent(6, lambda o, hs: None, mode=OWNED, owner=h)
        return h

    def poly(self, kind, head, verts, links=False, order=None, last=None, vkind=None, first=None, stop=None, **k):
        """verts: (bayrak, x, y, z, bulge, genişlik) ya da yüz (4 sıra no). links: komşu tutamaçları yazılır."""
        h = self.nh()
        hs_ = [self.nh() for _ in verts]
        seq = order or list(range(len(verts)))  # zincir sırası
        at = {v: i for i, v in enumerate(seq)}

        def w(o, hs):
            head(o)
            if self.paged:
                chain = [first or hs_[seq[0]]] + [hs_[v] for v in seq[1:stop and stop + 1]] if verts else []
                chain += [last] if last else []
                o.bl(len(chain))
                for v in chain + [self.next + 1]:
                    hs.h(v, 3)
                return
            hs.h(first or (hs_[seq[0]] if verts else 0), 4)
            hs.h(last or (hs_[seq[-1] if stop is None else stop] if verts else 0), 4), hs.h(self.next + 1, 3)

        self.ent(kind, w, h=h, **k)
        for i, v in enumerate(verts):
            face = len(v) == 4

            def wv(o, _):
                if face:
                    return o.bs(*v)
                o.rc(v[0]), o.bd(*v[1:4])
                if kind == 15:
                    if v[5] < 0:
                        o.bd(v[5])
                    else:
                        o.bd(v[5], v[5])
                    o.bd(v[4], 0.0)

            pos = at.get(i)
            near = [hs_[seq[j]] if pos is not None and 0 <= j < len(seq) else 0 for j in ((pos or 0) - 1, (pos or 0) + 1)]
            vk = 14 if face else vkind or {15: 10, 16: 11, 29: 13, 30: 12}[kind]
            self.ent(vk, wv, h=hs_[i], mode=OWNED, owner=h, links=near if links else None)
        self.ent(6, lambda o, hs: None, mode=OWNED, owner=h)
        return h

    def poly2d(self, verts, flags=0, z=0.0, n=(0.0, 0.0, 1.0), **k):
        def head(o):
            o.bs(flags, 0), o.bd(0.0, 0.0), self.thick(o), o.bd(z), self.normal(o, n)

        return self.poly(15, head, [(0, *v, 0.0, 0.0, 0.0)[:6] if len(v) == 2 else v for v in verts], **k)

    def poly3d(self, verts, closed=0, **k):
        return self.poly(16, lambda o: o.rc(0, closed), [(32, *v, 0.0, 0.0) for v in verts], **k)

    def hatch(self, paths, name="ANSI31", solid=False, pattern=None, style=0, htype=1, gradient=None, fit=0, **k):
        """gradient: (açık mı, renkler); fit: 2010+ eğri kenarının geçiş noktası sayısı"""

        def w(o, _):
            if self.paged:
                on, colors = gradient or (0, [])
                o.bl(on), o.bl(0), o.bd(0.3, 0.0), o.bl(0), o.bd(0.0), o.bl(len(colors))
                for i, c in enumerate(colors):
                    o.bd(float(i)), o.cmc(*c)
                o.tv("LINEAR" if on else "")
            o.bd(0.0, 0.0, 0.0, 1.0), o.tv(name), o.bit(solid, 0), o.bl(len(paths))
            for flags, edges in paths:
                o.bl(flags)
                if flags & 2:
                    pts, closed = edges
                    bul = any(len(p) > 2 for p in pts)
                    o.bit(bul, closed), o.bl(len(pts))
                    for p in pts:
                        o.rd(*p[:2])
                        if bul:
                            o.bd(p[2] if len(p) > 2 else 0.0)
                else:
                    o.bl(len(edges))
                    for e in edges:
                        o.rc(e[0])
                        if e[0] == 1:
                            o.rd(*e[1:])
                        elif e[0] == 2:
                            o.rd(*e[1:3]), o.bd(*e[3:6]), o.bit(e[6])
                        elif e[0] == 3:
                            o.rd(*e[1:5]), o.bd(*e[5:8]), o.bit(e[8])
                        elif e[0] == 4:
                            knots, ctrl, rat = e[1:]
                            o.bl(3), o.bit(rat, 0), o.bl(len(knots)), o.bl(len(ctrl)), o.bd(*knots)
                            for c in ctrl:
                                o.rd(*c)
                                if rat:
                                    o.bd(0.7)
                            if self.v10:
                                o.bl(fit)
                                if fit:
                                    o.rd(*[1.0, 2.0] * (fit + 2))
                o.bl(1)
                _.h(0x20, 4)
            o.bs(style, htype)
            if not solid:
                angle, scale, lines = pattern or (0.0, 1.0, [])
                o.bd(angle, scale), o.bit(0), o.bs(len(lines))
                for l in lines:
                    o.bd(*l[:5]), o.bs(len(l) - 5), o.bd(*l[5:])
            o.bl(0)

        return self.ent(self.cls("HATCH") if self.old else 78, w, **k)

    # ---- tablolar
    def table_head(self, o, name):
        o.tv(name)
        if self.wide:
            o.bs(0)
        else:
            o.bit(0), o.bs(0), o.bit(0)

    def mk_layer(self, name, color=7, frozen=0, off=0, locked=0, lt=0, lw=3, h=None, rgb=None, names=()):
        def w(o, hs):
            self.table_head(o, name)
            if self.old:
                o.bit(frozen, off, 0, locked)
            else:
                o.bs(frozen | off << 1 | locked << 3 | lw << 5)
            if self.paged:
                o.cmc(color, rgb, names)
            else:
                o.bs(color)
            hs.h(0)
            if not self.old:
                hs.h(0)
            if self.wide:
                hs.h(0x67)
            hs.h(lt)

        return self.record(51, w, h=h, reactors=(5, 6))

    def mk_ltype(self, name, dashes, texts=b"", total=None):
        """dashes: (boy, bayrak, şekil/kaydırma, dx, dy, ölçek, dönüş)"""

        def w(o, hs):
            self.table_head(o, name), o.tv(name + " __ . __")
            o.bd(sum(abs(d[0]) for d in dashes) if total is None else total), o.rc(65, len(dashes))
            for d in dashes:
                d = d + (0, 0, 0.0, 0.0, 1.0, 0.0)[len(d) - 1 :]
                o.bd(d[0]), o.bs(d[2] * (2 if self.wide and d[1] & 2 else 1)), o.rd(d[3], d[4]), o.bd(d[5], d[6]), o.bs(d[1])
            if not self.wide:
                o.raw(texts.ljust(256, b"\0"))
            elif any(len(d) > 1 and d[1] & 2 for d in dashes):
                o.raw(texts.decode("cp1254").encode("utf-16le").ljust(512, b"\0"))

        return self.record(57, w)

    def mk_style(self, name, font, big="", shape=0, vert=0, h=0.0, w=1.0, obl=0.0, gen=0):
        def wr(o, hs):
            self.table_head(o, name), o.bit(shape, vert), o.bd(h, w, obl), o.rc(gen), o.bd(2.5), o.tv(font), o.tv(big)

        return self.record(53, wr)

    def block(self, name, base=(0.0, 0.0, 0.0), anon=0, xref=0, overlay=0, ent_name=None, h=None):
        def w(o, hs):
            self.table_head(o, name), o.bit(anon, 0, xref, overlay)
            if not self.old:
                o.bit(0)
            if self.paged and not xref and not overlay:
                o.bl(3)
            o.bd(*base), o.tv(""), hs.h(0)

        h = self.record(49, w, h=h)
        if ent_name is not None:
            self.ent(4, lambda o, hs: o.tv(ent_name), mode=OWNED, owner=h)
            self.ent(5, lambda o, hs: None, mode=OWNED, owner=h)
        return h

    def dictionary(self, items, kind=42, h=None):
        def w(o, hs):
            o.bl(len(items))
            if not self.old:
                o.bs(1)
            o.rc(0)
            for n, _ in items:
                o.tv(n)
            for _, x in items:
                hs.h(x, 2)

        return self.record(kind, w, h=h)

    def spatial_filter(self, pts, inv, clip, front=None, back=None):
        def w(o, hs):
            o.bs(len(pts))
            for p in pts:
                o.rd(*p)
            o.bd(0.0, 0.0, 1.0, 0.0, 0.0, 0.0), o.bs(1)
            for v in (front, back):
                o.bs(int(v is not None))
                if v is not None:
                    o.bd(v)
            o.bd(*inv, *clip)

        return self.record(self.cls("SPATIAL_FILTER"), w)

    # ---- dosya
    @property
    def long_size(self):
        return self.v10 and self.maintenance > 3 or self.v >= 1032

    def header(self, ltscale, plinegen):
        o, r14, r2004 = Bits(self.wide), self.old, self.paged
        o.rl(0)
        if self.long_size:
            o.rl(0)
        if self.wide:
            o.rl(0)
        if self.v >= 1027:
            o.bll(0x1234567)
        o.bd(412148564080.0, 1.0, 1.0, 1.0)
        for s in ("m", "", "", ""):
            o.tv(s)
        o.bl(24), o.bl(0)
        if r14:
            o.bs(0)
        if not r2004:
            o.h(0)
        o.bit(1, 1, *[0] * r14, plinegen, *[0] * (6 + (r14 or r2004) + 4 + 2 * r14 + 2 + r14 + 3 + r14 + 2))
        o.bs(*[1] * (1 + r14 + 5 + r14 + 1 + r14 + 1 + r14))
        for v in (7, 0, 1000) if r2004 else ():
            o.bl(v)
        o.bs(*[0] * 5, *[300] * 14)
        o.bd(ltscale)
        return o.bytes()

    def classes(self):
        o = Bits(self.wide)
        if self.wide:
            o.bl(499 + len(self.CLASSES)), o.bit(1)
        elif self.paged:
            o.bs(499 + len(self.CLASSES)), o.rc(0, 0), o.bit(1)
        for i, n in enumerate(self.CLASSES):
            o.bs(500 + i, 0), o.tv("ObjectDBX"), o.tv("AcDb" + n.title()), o.tv(n.lower() if i == 2 else n), o.bit(0), o.bs(0x1F2)
            for v in (1, 0x19, 0, 0, 0) if self.paged else ():
                o.bl(v)
        head = b"\0" * 4 * self.long_size
        if self.wide:
            o.text_end()
            head += struct.pack("<I", len(o.b) + 32)
        b = o.bytes()
        return struct.pack("<I", len(b)) + head + b

    def save(self, path, ltscale, plinegen, extra_map=(), compress=True):
        """extra_map: nesnesi olmayan (dosya dışını gösteren) harita girdileri."""
        n = 3
        start = 0x19 + 9 * n + 2 + 16
        body, sections, at = b"", [], start
        if self.paged:
            sections, at = None, 0
        for k, data in enumerate((self.header(ltscale, plinegen), self.classes()) if not self.paged else ()):
            sections.append((k, at, len(data) + 34))
            data = bytes(16) + data + bytes(18)
            body += data
            at += len(data)
        entries = []
        for h, data in self.objects:
            entries.append((h, at))
            body += data
            at += len(data)
        entries.sort(key=lambda e: e[0])  # aynı tutamaçlılar dosya sırasında kalır
        entries += extra_map
        maps, chunk, ph, po = [], b"", 0, 0
        for h, off in entries:
            if h == ph and chunk:  # yinelenen tutamaç yeni bölümde yazılır (fark 0 girdisi okunmaz)
                maps.append(chunk)
                chunk, ph, po = b"", 0, 0
            e = modular(h - ph) + modular(off - po, True)
            if len(chunk) + len(e) > 2030:
                maps.append(chunk)
                chunk, ph, po = b"", 0, 0
                e = modular(h) + modular(off, True)
            chunk += e
            ph, po = h, off
        maps.append(chunk)
        m = b"".join(struct.pack(">H", len(c) + 2) + c + b"\0\0" for c in maps) + b"\0\2\0\0"
        if self.paged:
            c = (Container2007 if self.v == 1021 else Container)(compress)
            for name, data in (("AcDb:Header", bytes(16) + self.header(ltscale, plinegen)), ("AcDb:Classes", bytes(16) + self.classes()), ("AcDb:Handles", m), ("AcDb:AcDbObjects", body)):
                c.section(name, data)
            head = f"AC{self.v}".encode().ljust(0x0B, b"\0") + bytes([self.maintenance, 3]) + bytes(6) + struct.pack("<H", 33)
            Path(path).write_bytes(head.ljust(0x80, b"\0") + c.finish())
            return
        sections.append((2, at, len(m)))
        head = f"AC{self.v}".encode().ljust(0x0D, b"\0") + bytes(4) + bytes(2) + struct.pack("<HI", 33, n)
        head += b"".join(struct.pack("<BII", *s) for s in sections)
        Path(path).write_bytes(head.ljust(start, b"\0") + body + m)


IDENT = (1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0)
TILT = (0.6, 0.0, 0.8)
SLIGHT = (0.001, -0.002, 0.9999975)
X, Y = 434000.0, 4188000.0


def drawing(version, maintenance=0):
    d = Dwg(version, maintenance)
    # --- çizgi tipleri, stiller
    dash = d.mk_ltype("KESİK", [(0.5,), (-0.25,)])
    d.mk_ltype("ByLayer", []), d.mk_ltype("CONTINUOUS", []), d.mk_ltype("", [(1.0,), (-1.0,)])
    gas = d.mk_ltype("GAZ", [(12.7,), (-5.08, 2, 4, -2.54, -1.27, 2.54, 0.0), (0.0, 4, 132, 0.1, 0.2, 1.5, 0.3), (-6.0, 7, 9000)], b"xyz\0GAZ\0")
    d.mk_ltype("BAĞ", [(1.0, 2, 250), (-1.0, 2, -3), (-0.5, 2, 0)], "ŞU".encode("cp1254").ljust(250, b"\0") + b"SONUNA")
    st = d.mk_style("Yazı", "arial.ttf", h=2.5, w=0.8, obl=0.2, gen=2)
    d.mk_style("DİKEY", "romans.shx", "bigfont.shx", vert=1), d.mk_style("", "ltypeshp.shx", shape=1)
    # --- katmanlar: Java HashMap sırası, tablo büyümesi ve büyük tutamaçlar
    d.layer = d.mk_layer("0", 7, h=0x10)
    road = d.mk_layer("YOL_ŞERİT", 1, lt=dash, lw=11)
    d.mk_layer("KAPALI", -3), d.mk_layer("DONUK", 4, frozen=1), d.mk_layer("KİLİTLİ", 5, locked=1), d.mk_layer("SÖNÜK", 6, off=1)
    d.mk_layer("RENKSİZ", 0, lw=31), d.mk_layer("GEÇERSİZ", 300, lw=25)
    noname = d.mk_layer("", 2)
    big = d.mk_layer("BÜYÜK", 30, h=0x1_0002_0003)
    for k in range(40):  # tablo 48'i geçince büyür
        d.mk_layer(f"K{k:02}", 1 + k, h=0x5000 + 0x1357 * k, lt=gas if k % 5 == 0 else 0)
    # --- bloklar
    d.block("*Model_Space", h=0x1F), d.block("*Paper_Space", h=0x1E), d.block("*Paper_Space0", h=0x1D)
    inner = d.block("İÇ", (1.0, 2.0, 0.0), ent_name="İÇ")
    d.line((0.0, 0.0, 0.0), (2.0, 1.0, 0.0), mode=OWNED, owner=inner, color=0, ltype=1)
    d.arc((1.0, 1.0, 0.0), 0.5, mode=OWNED, owner=inner, layer=road)
    outer = d.block("DIŞ", ent_name="DIŞ")
    d.insert(inner, (3.0, 0.0, 0.0), (2.0, 2.0, 2.0), 0.5, mode=OWNED, owner=outer)
    d.lwpoly([(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)], True, mode=OWNED, owner=outer)
    anon = d.block("*D", anon=1, ent_name="*D7")
    d.line((0.0, 0.0, 0.0), (10.0, 0.0, 0.0), mode=OWNED, owner=anon)
    star = d.block("*T")
    d.text("tablo", (0.0, 0.0), mode=OWNED, owner=star)
    anon2 = d.block("*U12", anon=1)
    d.line((0.0, 0.0, 0.0), (0.0, 10.0, 0.0), mode=OWNED, owner=anon2)
    unnamed = d.block("", ent_name="VARLIKTAN")
    d.arc((0.0, 0.0, 0.0), 1.0, mode=OWNED, owner=unnamed)
    nameless = d.block("", ent_name="")
    d.arc((0.0, 0.0, 0.0), 2.0, mode=OWNED, owner=nameless)
    xref = d.block("DIŞBAŞVURU", (5.0, 6.0, 0.0), xref=1)
    d.block("BİNDİRME", (7.0, 8.0, 0.0), overlay=1)

    # --- çizgi: DD biçimleri, kot, ortak alanlar
    for q in ((X, Y), (X + 1e-9, Y + 1e-6), (X + 0.5, Y + 3.25), (X + 1000.0, Y - 5000.0), (-X, 1e-3)):
        d.line((X, Y, 0.0), (*q, 0.0)), d.line((X, Y, 100.5), (*q, 0.0)), d.line((X, Y, 0.0), (*q, 7.0))
    for k, c in enumerate((0, 256, 1, 255)):
        d.line((X, Y + k, 0.0), (X + 9, Y + k, 0.0), color=c, layer=road, scale=(1.0, 0.5, 0.0, -2.0)[k], lt=(None, dash, gas, None)[k])
    for k, lw in enumerate((0, 7, 23, 24, 29, 30, 31)):
        d.line((X, Y - k, 0.0), (X + 9, Y - k, 0.0), lw=lw, ltype=k % 3)
    d.line((X, Y, 0.0), (X + 1, Y, 0.0), invisible=True)
    d.line((X, Y, 0.0), (X + 2, Y, 0.0), layer=noname), d.line((X, Y, 0.0), (X + 3, Y, 0.0), layer=big)
    d.line((X, Y, 0.0), (X + 4, Y, 0.0), layer=0x7777, lt=0x7778)
    d.line((X, Y, 0.0), (X + 5, Y, 0.0), mode=PAPER)
    d.line((X, Y, 0.0), (X + 6, Y, 0.0), eed=(b"\x46\x01\x00", bytes(range(20))), preview=bytes(range(33)), reactors=(0x99, 0x9A), links=(1, 2))
    # --- yay, daire, nokta
    for n in ((0.0, 0.0, 1.0), (0.0, 0.0, -1.0), TILT, SLIGHT):
        d.arc((X, Y, 0.0), 5.0, (0.3, 2.0), n), d.arc((X, Y, 12.0), 5.0, (4.0, 1.0), n, t=1.5), d.arc((X, Y, 3.0), 7.5, None, n)
    d.ent(27, lambda o, _: (o.bd(X, Y, 0.0), d.thick(o), d.normal(o), o.bd(0.0)))
    d.ent(27, lambda o, _: (o.bd(X, Y, 812.345), d.thick(o), d.normal(o), o.bd(0.0)), color=3)
    # --- yazılar
    d.text("ŞĞİ ışçöü", (X, Y), style=st), d.text("kod \\U+0416 %%c20", (X, Y), 3.0, rot=0.7, obl=0.26, wf=0.75, gen=2, t=0.4)
    for ha, va in ((1, 0), (2, 1), (4, 0), (3, 0), (0, 3)):
        d.text(f"h{ha}v{va}", (X, Y), al=(X + 0.001 * ha, Y + 10.0), ha=ha, va=va)
    d.text("aynalı", (X, Y), n=(0.0, 0.0, -1.0), z=4.0), d.text("eğik", (X, Y), n=TILT, z=4.0), d.text("", (X, Y))
    d.text("yön", (X, Y), gen=4, ha=1, va=2, al=(X, Y)), d.text("iki\nsatır\r", (X, Y), wf=0.001), d.text("öznitelik tanımı", (X, Y), kind=3, tag="ET")
    d.mtext("{\\fArial|b0;Uzun} metin\\Pikinci\nüçüncü\r\ndördüncü", (X, Y, 0.0), 40.0, style=st)
    for k, sp in enumerate((0.0, 1.5, 25.0)):
        d.mtext("aralık", (X, Y, 1.0), attach=1 + 4 * k, d=(0.0, 1.0, 0.0), spacing=sp)
    # --- çoklu çizgi
    sq = [(X, Y), (X + 10.0, Y), (X + 10.0, Y + 10.0), (X + 0.25, Y + 10.0)]
    d.lwpoly(sq), d.lwpoly(sq, True, (0.5, 0.0, -1.0, 0.25), cw=0.3, fixed=False), d.lwpoly(sq, True, z=5.0, n=TILT, t=2.0, ids=(1, 2, 3, 4))
    d.lwpoly(sq, widths=[(0.2, 0.2)] * 4), d.lwpoly(sq, widths=[(0.2, 0.2), (0.2, 0.4), (0.0, 0.0), (0.0, 0.0)]), d.lwpoly(sq, widths=[(0.2, 0.2), (0.4, 0.2), (0.2, 0.2), (0.2, 0.2)]), d.lwpoly(sq, widths=[(0.2, 0.2)] * 4, cw=0.1), d.lwpoly(sq, z=3.0, n=(0.0, 0.0, -1.0))
    d.lwpoly(sq, bulges=(0.1,) * 6), d.lwpoly([]), d.lwpoly(sq[:1])
    v2 = [(0, X, Y, 0.0, 0.5, 0.0), (0, X + 5, Y, 0.0, 0.0, -0.4), (0, X + 5, Y + 5, 0.0, -0.3, 0.2)]
    curve = [(1, X + 1, Y, 0.0, 0.0, 0.0), (16, X + 2, Y, 0.0, 0.0, 0.0), (8, X + 3, Y + 1, 0.0, 0.0, 0.0), (0, X + 4, Y, 0.0, 0.0, 0.0)]
    d.poly2d(v2), d.poly2d(v2, 1, links=True), d.poly2d(v2, 1, 6.0, TILT), d.poly2d(v2, 0, 6.0, (0.0, 0.0, -1.0))
    d.poly2d(curve, 4), d.poly2d(curve, 4, links=True), d.poly2d(v2, 16), d.poly2d(v2, 64), d.poly2d(v2[:1]), d.poly2d([])
    d.poly2d(v2 + curve, links=True, order=[2, 0, 1, 6, 5, 4, 3])  # zincir dosya sırasından farklı
    d.poly2d(v2 + curve, links=True, order=[2, 0, 1])  # kopuk zincir: tutamaç sırası
    d.poly2d(v2, links=True, order=[2, 0, 1], stop=0)  # son köşe zincirin ortasında
    d.poly2d(v2, links=True, first=0x7777), d.poly2d(v2, last=0x7777)
    d.poly3d([(X, Y, 0.0), (X + 5, Y, 0.0), (X + 5, Y + 1, 0.0)], 1), d.poly3d([(X, Y, 1.0), (X + 5, Y, 0.0), (X + 5, Y + 1, 9.5)], 1, links=True, layer=road)
    cube = [(192, x, y, z, 0.0, 0.0) for z in (0.0, 2.0) for x, y in ((X, Y), (X + 2, Y), (X + 2, Y + 2), (X, Y + 2))]
    faces = [(1, 2, 3, 4), (5, -6, 7, 8), (1, 2, 6, 0)]
    for verts in (cube + faces, cube, faces):
        d.poly(29, lambda o: o.bs(8, 3), verts, color=4)
    grid = [(64, X + i, Y + j, float(i * j), 0.0, 0.0) for i in range(3) for j in range(4)]
    for f in (0, 1, 33):
        d.poly(30, lambda o: o.bs(16 | f, 0, 3, 4, 0, 0), grid)
    d.poly(30, lambda o: o.bs(16, 0, 0, 0, 0, 0), [])
    # --- yüzler, dolular
    p4 = [(X, Y, 1.0), (X + 4, Y, 1.0), (X + 4, Y + 3, 2.5), (X, Y + 3, 1.0)]
    for z, flags in ((True, 0), (False, 0), (False, 5)):

        def face(o, _):
            if d.old:
                for p in p4:
                    o.bd(*p)
                return o.bs(flags)
            o.bit(flags == 0, z), o.rd(X, Y)
            if not z:
                o.rd(1.0)
            q = (X, Y, 0.0 if z else 1.0)
            for p in p4[1:]:
                for a, b in zip(p, q):
                    o.dd(a, b)
                q = p
            if flags:
                o.bs(flags)

        d.ent(28, face)
    for kind in (31, 32):
        for n in ((0.0, 0.0, 1.0), (0.0, 0.0, -1.0), TILT):
            d.ent(kind, lambda o, _: (d.thick(o, 0.5), o.bd(3.0), o.rd(X, Y, X + 1, Y, X, Y + 1, X + 1, Y + 1), d.normal(o, n)))
    # --- elips, eğri, kılavuz
    for a in ((0.0, 2 * PI), (0.5, 4.0)):
        d.ent(35, lambda o, _: o.bd(X, Y, 3.0, 4.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.4, *a))
    ctrl = [(X + i, Y + (i % 3) * 2.0, 0.5) for i in range(6)]

    def spline(o, closed=0, rational=0, fit=False, flags=None):
        o.bl(2 if fit else 1)
        if d.v >= 1027:
            o.bl((9 if fit else 0) if flags is None else flags[0]), o.bl(0 if flags is None else flags[1])
        o.bl(3)
        if fit:
            o.bd(1e-7, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0), o.bl(len(ctrl))
        else:
            o.bit(rational, closed, 0), o.bd(1e-7, 1e-7), o.bl(10), o.bl(len(ctrl)), o.bit(rational), o.bd(*[0.0] * 4, 1.0, 2.0, *[3.0] * 4)
        for p in ctrl:
            o.bd(*p)
            if rational:
                o.bd(0.5)

    d.ent(36, lambda o, _: spline(o)), d.ent(36, lambda o, _: spline(o, 1, 1)), d.ent(36, lambda o, _: spline(o, fit=True))
    d.ent(45, lambda o, _: (o.bit(0), o.bs(0, 0), o.bl(3), [o.bd(X + i, Y + i * i, 0.0) for i in range(3)]))
    if d.v >= 1027:  # kapalı bayrağı; özel düğüm dizisi noktalardan önce gelir
        d.ent(36, lambda o, _: spline(o, flags=(4, 0))), d.ent(36, lambda o, _: spline(o, flags=(8, 15))), d.ent(36, lambda o, _: spline(o, fit=True, flags=(12, 1)))
    # --- taramalar
    ring = [(1, X, Y, X + 9, Y), (1, X + 9, Y, X + 9, Y + 9), (1, X + 9, Y + 9, X, Y + 9), (1, X, Y + 9, X, Y)]
    pat = (0.3, 2.0, [(PI / 4, X, Y, -0.7, 0.7), (0.0, 0.0, 0.0, 0.0, 1.5, 0.5, -0.25, 0.0, -0.25)])
    d.hatch([(1, ring), (16, [(2, X + 4, Y + 4, 2.0, 0.0, 2 * PI, 1)])], pattern=pat, style=1), d.hatch([(3, (sq, 1))], "SOLID", True, color=2)
    d.hatch([(7, ([(*p, 0.4) for p in sq], 1)), (2, (sq, 0)), (2, (sq[:2], 1)), (0, [ring[0]]), (2, (sq[:1], 1)), (0, [])], "", htype=0)
    for ccw in (0, 1):
        for a in ((0.5, 2.0), (2.0, 0.5), (0.0, PI)):
            d.hatch([(1, [(2, X, Y, 3.0, *a, ccw), (1, X, Y, X + 1, Y)]), (1, [(3, X, Y, 4.0, 3.0, 0.5, *a, ccw)])], "", True)
    d.hatch([(1, [(4, (0.0, 0.0, 1.0, 1.0), [(X, Y), (X + 3, Y + 5), (X + 6, Y)], 0), (4, (0.0, 1.0), [(X + 6, Y), (X + 3, Y - 5)], 1)])], pattern=pat)
    d.hatch([(3, (sq, 1))], "BOZUKDESEN", pattern=(0.1, 1.0, [(0.0,) * 5, (0.0,) * 75])), d.hatch([(3, (sq, 1))], pattern=(0.0, 1.0, [(0.0,) * 5] * 65))
    if d.paged:
        # --- 2004+: gerçek renk, renk kataloğu, saydamlık, gradyan
        tc = d.mk_layer("GERÇEK", 0, rgb=0x12AB7F), d.mk_layer("KATALOG", 0, rgb=0x0080FF, names=("PANTONE 300", "PANTONE")), d.mk_layer("KATMANDAN", 256)
        for k in tc:
            d.line((X, Y, 0.0), (X + 21, Y, 0.0), layer=k)
        for k in (dict(color=0, rgb=0xFF8001), dict(color=5, alpha=128), dict(color=0, rgb=0x000000, alpha=1), dict(color=0, book=True, layer=road), dict(color=0, rgb=5, book=True, alpha=9), dict(color=0), dict(color=256, material=0x68, visual=0x69)):
            d.line((X, Y, 0.0), (X + 22, Y, 0.0), **k)
        for g in ((1, [(0, 0x336699), (0, 0xFFFFFF)]), (1, [(5,), (0, 1)]), (1, [(256,)]), (1, []), (0, [(0, 0x445566, ("Kitap", ""))]), (1, [(0, 0x445566, ("", "Kitap"))])):
            d.hatch([(3, (sq, 1))], "SOLID", True, gradient=g), d.hatch([(3, (sq, 1))], pattern=pat, gradient=g)
        d.text("stilli", (X, Y), style=st, material=0x68), d.text("stilli", (X, Y), style=st, visual=0x69)
        d.insert(outer, (X, Y, 0.0), grid=(4, 2, 12.5, 7.0), atts=[lambda own: d.text("ızgara", (X, Y), kind=2, tag="IZ", mode=OWNED, owner=own)])
        d.text("ab" * 1100, (X, Y)), d.text("漢字 Ω 𝛑" if d.wide else "ANSI", (X, Y))  # 32768 bitten uzun metin akışı
        d.insert(inner, (X, Y, 0.0), atts=[lambda own: d.text("çok satırlı", (X, Y), kind=2, tag="ÇOK", lines=True, flags=1, mode=OWNED, owner=own)])
        d.hatch([(1, [(4, (0.0, 1.0), [(X, Y), (X + 3, Y + 5)], 0), (1, X, Y, X + 9, Y)])], pattern=pat, fit=2)
        # içinde sıfır sayfa olan büyük nesne
        blob = cfb([("Package", b"dolu" + bytes(59_400) + b"son"), ("\2OlePres000", presentation(wmf(False)))])
        blob = ole((X, Y + 40, 0.0, X + 80, Y + 40, 0.0, X + 80, Y, 0.0, X, Y, 0.0), blob)
        d.ent(74, lambda o, _: (o.bs(2, 0), o.bl(len(blob)), o.raw(blob)))
    d.hatch([(1, [(9,)])])  # tanınmayan kenar: nesne atlanır
    # --- yerleşimler
    for s in ((1.0, 1.0, 1.0), (2.5, 2.5, 2.5), (1.0, -1.0, 1.0), (2.0, 2.0, 1.0), (-1.5, 3.0, 1.0)):
        d.insert(inner, (X, Y, 0.0), s, 0.4)
    for n in ((0.0, 0.0, -1.0), TILT, SLIGHT):
        d.insert(outer, (X, Y, 8.0), rot=1.0, n=n)
    d.insert(outer, (X, Y, 0.0), grid=(3, 2, 12.5, 7.0), color=1), d.insert(0x7777, (X, Y, 0.0)), d.insert(xref, (X, Y, 0.0))
    d.insert(anon, (X, Y, 0.0)), d.insert(anon2, (X, Y, 0.0)), d.insert(star, (X, Y, 0.0), kind=d.cls("ACAD_TABLE")), d.insert(unnamed, (X, Y, 0.0)), d.insert(nameless, (X, Y, 0.0))
    att = lambda s, **k: lambda own: d.text(s, (X + 1, Y + 1), kind=2, tag="NO", mode=OWNED, owner=own, **k)
    d.insert(inner, (X, Y, 0.0), atts=[att("P.101", color=1, layer=road), att("gizli", flags=1), att("örnek", rot=0.2)])
    for b in (anon, 0x7777):
        d.ent(21, lambda o, hs: (hs.h(0x15), hs.h(b)), color=2, lt=dash)
    # --- XCLIP
    inv = (0.0, 1.0, 0.0, -Y, -1.0, 0.0, 0.0, X, 0.0, 0.0, 1.0, 0.0)
    shift = (1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.25, 0.0, 0.0, 1.0, 0.0)
    f1 = d.spatial_filter([(0.5, 0.5), (4.0, 3.0)], IDENT, IDENT)
    f2 = d.spatial_filter([(X, Y), (X + 3.0, Y), (X + 3.0, Y + 4.0), (X - 1.0, Y + 2.0)], inv, shift, front=2.0, back=-3.0)
    for f, kind, key in ((f1, 42, "ACAD_FILTER"), (f2, d.cls("ACDBDICTIONARYWDFLT"), "acad_filter")):
        sub = d.dictionary([("BAŞKA", 0x55), ("Spatial", f)])
        dic = d.dictionary([("ACAD_LAYERSTATES", 0x56), (key, sub)], kind)
        for _ in range(2):
            d.insert(outer, (X, Y, 0.0), rot=0.3, xdic=dic)
    d.insert(inner, (X, Y, 0.0), xdic=dic, mode=OWNED, owner=star)
    d.insert(outer, (X, Y, 0.0), xdic=d.dictionary([("ACAD_FILTER", 0x7777)])), d.insert(outer, (X, Y, 0.0), xdic=d.dictionary([]))
    # --- OLE: küçük ve büyük akış, adlı biçim, görüntüsüz, bozuk
    frame = (X, Y + 40, 0.0, X + 80, Y + 40, 0.0, X + 80, Y, 0.0, X, Y, 0.0)
    turned = (X, Y, 0.0, X + 30, Y + 40, 0.0, X + 50, Y + 25, 0.0, X + 20, Y - 15, 0.0)
    small, meta = wmf(False), wmf(True)
    padded = meta + bytes(5000)
    for corners, data in (
        (frame, cfb([("\1Ole", bytes(20)), ("\2OlePres000", presentation(small))])),
        (turned, cfb([("Package", b"x" * 5000), ("\2OlePres000", presentation(padded, fmt=14))])),
        (frame, cfb([("\2OlePres000", presentation(small, b"MetaFilePict\0"))])),
        (frame, cfb([("\2OlePres000", presentation(small, fmt=8))])),
        (frame, cfb([("Workbook", bytes(100))])),
        (turned, b""),
        ((X, Y, 0.0) * 4, b""),
        ((math.nan,) * 12, b""),
    ):
        raw = ole(corners, data)
        d.ent(74, lambda o, _: (o.bs(2), None if d.old else o.bs(0), o.bl(len(raw)), o.raw(raw)), layer=road)
    d.ent(74, lambda o, _: (o.bs(2), None if d.old else o.bs(0), o.bl(0)))
    # --- bozuk ve bilinmeyen nesneler: yalnız kendileri atlanır
    d.ent(45, lambda o, _: (o.bit(0), o.bs(0, 0), o.bb(3), o.raw(bytes(40))))
    d.ent(18, lambda o, _: (o.bb(3), o.raw(bytes(40)))), d.ent(d.cls("BILINMEYEN"), lambda o, _: o.raw(bytes(9))), d.ent(33, lambda o, _: None)
    d.ent(45, lambda o, _: (o.bit(0), o.bs(0, 0), o.bl(200000), o.raw(bytes(40))))
    # --- sahibi kendinden sonra gelen nesneler
    early, near = d.nh(), d.nh()
    late = d.block("SONRAKİ")
    for h in (early, near):
        d.arc((0.0, 0.0, 0.0), float(h), h=h, mode=OWNED, owner=late)
    d.insert(late, (X, Y, 0.0))
    # --- aynı tutamaçlı iki nesne: yeri ilkininki, içeriği sonuncununki
    twin = d.line((X, Y, 0.0), (X + 11, Y, 0.0))
    d.arc((X, Y, 0.0), 11.0, h=twin)
    d.line((X, Y, 0.0), (X + 12, Y, 0.0))
    # tutamaç sırası harita sırasından farklı
    d.line((X, Y, 0.0), (X + 13, Y, 0.0), h=0x0F, map_handle=d.nh())
    return d


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent.parent / "testdata")
    for name, version, lts, gen, maintenance, compress in (
        ("r13", 1012, 2.5, 0, 0, None),
        ("r14", 1014, 0.0, 1, 0, None),
        ("r2000", 1015, 0.75, 1, 0, None),
        ("r2004", 1018, 1.25, 1, 0, True),
        ("r2007", 1021, 1.75, 1, 50, True),
        ("r2007-ham", 1021, 2.25, 0, 0, False),
        ("r2010", 1024, 3.5, 1, 6, False),
        ("r2013", 1027, 0.4, 0, 0, True),
        ("r2018", 1032, 5.0, 1, 0, True),
    ):
        drawing(version, maintenance).save(out / f"sentetik-{name}.dwg", lts, gen, [(0x0FFF_FFFF, 0x7FFF_FFFF), (0x0FFF_FFFF + 1, -5)], compress)


main()
