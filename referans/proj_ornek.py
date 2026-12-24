#!/usr/bin/env python3
"""PROJ'dan bağımsız referans değerler (pyproj, tifffile, imagecodecs, numpy gerekir; CI'da çalışmaz, çıktısı depodadır).

  proj_ornek.py koordinat > crates/pegax-crs/tests/proj.txt      epsg enlem boylam doğu kuzey
  proj_ornek.py geoit us_nga_egm08_25.tif > crates/pegax-geoid/tests/egm2008.txt      enlem boylam N

Girdi WGS84'tür; datum kayması kütüphanedeki Helmert ile, ama PROJ'un kendi işlemiyle uygulanır. Izgara tanımı (yöntem,
parametre, elipsoit) PROJ'un EPSG veri tabanından gelir, `crslib.bin`'den değil. Geoit dosyası: cdn.proj.org.
"""
import os, sys, zlib

KOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "kaynak", "data")


def koordinat():
    from pyproj import CRS, Transformer

    lines = zlib.decompress(open(f"{KOK}/crslib.bin", "rb").read()[4:]).decode().split("\n")
    for f in (l.split("|") for l in lines if l.count("|") >= 9):
        epsg = int(f[0])
        s, n, w, e = map(float, f[7].split(","))
        e += 360 if e < w else 0
        # TM çoktur: onda biri merkezde; ötekilerin hepsi iki köşede
        if f[2] == "TM":
            at = [(0.3, 0.7)] if epsg % 10 == 3 or "ED50 / TM" in f[1] or "TUREF" in f[1] else []
        else:
            at = [(0.1, 0.05), (0.9, 0.8)]
        for a, b in at:
            lat, lon = round(s + (n - s) * a, 6), round((w + (e - w) * b + 180) % 360 - 180, 6)
            c = CRS.from_epsg(epsg)
            x, y = lon, lat
            h = f[6].split(",")
            if h[0] and any(float(v) for v in h[1:8]):
                ell, conv = c.ellipsoid, "coordinate_frame" if h[0] == "CF" else "position_vector"
                shift = " ".join(f"+{k}={v}" for k, v in zip("x y z rx ry rz s".split(), h[1:8]))
                x, y, _ = Transformer.from_pipeline(
                    "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84 "
                    f"+step +inv +proj=helmert {shift} +convention={conv} "
                    f"+step +inv +proj=cart +a={ell.semi_major_metre} +rf={ell.inverse_flattening} "
                    "+step +proj=unitconvert +xy_in=rad +xy_out=deg").transform(lon, lat, 0)
            pm = c.prime_meridian
            x -= pm.longitude * (1 if pm.unit_name == "degree" else 0.9)
            east, north = Transformer.from_crs(c.geodetic_crs, c, always_xy=True).transform(x, y)
            # güneye yönelik sistemde PROJ batı / güney değerini artı verir, çizimde eksi
            sign = -1 if f[2] == "TMSO" else 1
            print(epsg, lat, lon, f"{sign * east:.5f}", f"{sign * north:.5f}")


    for epsg in [32600 + z for z in range(1, 61, 7)] + [32700 + z for z in range(1, 61, 7)]:
        cm, south = (epsg % 100) * 6 - 183, epsg > 32700
        for lat, lon in [(12.5, cm - 2.75), (71.25, cm + 1.5)]:
            lat = -lat if south else lat
            east, north = Transformer.from_crs(4326, epsg, always_xy=True).transform(lon, lat)
            print(epsg, lat, lon, f"{east:.5f}", f"{north:.5f}")


def geoit(path):
    import random, tifffile

    grid = tifffile.TiffFile(path).pages[0].asarray()  # 2,5'; satırlar 90°'dan güneye, sütunlar −180°'den doğuya
    r = random.Random(8)
    print(0, 0, f"{grid[2160, 4320]:.4f}")
    for _ in range(400):
        i, j = r.randrange(1, 2160), r.randrange(0, 4320)
        print(repr(90 - i / 12), repr(-180 + j / 12), f"{grid[2 * i, 2 * j]:.4f}")


if __name__ == "__main__":
    koordinat() if sys.argv[1] == "koordinat" else geoit(sys.argv[2])
