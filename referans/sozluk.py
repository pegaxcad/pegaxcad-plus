#!/usr/bin/env python3
"""crates/pegax-spell/data/*.bin: zlib(aff boyu u32 + aff + dic). Girdi: npm paketleri dictionary-tr 2.0.0 (MIT), dictionary-en 4.0.0
(MIT ve BSD); açılmış `package` klasörleri.

  sozluk.py <dictionary-tr klasörü> <dictionary-en klasörü>

Türkçe sözlükteki 0 numaralı ek 60000 olur: `spellbook` sıfır bayrağı kabul etmez.
"""
import os, re, struct, sys, zlib

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "pegax-spell", "data")


def read(folder, name):
    return open(os.path.join(folder, name), encoding="utf8").read()


for name, folder in zip(("tr", "en"), sys.argv[1:]):
    aff, dic = read(folder, "index.aff"), read(folder, "index.dic")
    if name == "tr":
        flags = lambda s: ",".join("60000" if f == "0" else f for f in s.split(","))
        aff = re.sub(r"^((?:SFX|PFX) )0 ", r"\g<1>60000 ", aff, flags=re.M)
        aff = re.sub(r"(?<=/)[0-9,]+", lambda m: flags(m[0]), aff)
        dic = re.sub(r"(?<=/)[0-9,]+$", lambda m: flags(m[0]), dic, flags=re.M)
    a = aff.encode()
    open(os.path.join(OUT, f"{name}.bin"), "wb").write(zlib.compress(struct.pack("<I", len(a)) + a + dic.encode(), 9))
