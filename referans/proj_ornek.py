#!/usr/bin/env python3
"""PROJ'dan bağımsız referans değerler (pyproj, tifffile, imagecodecs, numpy gerekir; CI'da çalışmaz, çıktısı depodadır).

  proj_ornek.py koordinat > crates/pegax-crs/tests/proj.txt      epsg enlem boylam doğu kuzey
  proj_ornek.py uzunluk > crates/pegax-crs/tests/uzunluk.txt      epsg doğu kuzey doğu kuzey h arazi uzunluğu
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


def uzunluk():
    """İki ızgara noktası arasının arazideki boyu: elipsoitte jeodezik (Karney), sonra h kadar yukarıda Euler eğrilik yarıçapıyla."""
    import math
    from pyproj import CRS, Transformer

    for epsg, e0, n0 in [(5254, 5e5, 4.4e6), (5254, 6.2e5, 4.4e6), (5257, 4.3e5, 4.55e6), (32635, 5e5, 4.4e6), (32635, 7.6e5, 4.1e6),
                         (2320, 5.4e5, 4.42e6), (27700, 4e5, 3e5), (2154, 7e5, 6.6e6), (32733, 2.6e5, 6.3e6)]:
        c = CRS.from_epsg(epsg)
        back = Transformer.from_crs(c, c.geodetic_crs, always_xy=True)
        g = c.get_geod()
        for d, az, h in [(50, 10, 0), (1200, 75, 850.25), (1200, 165, 2400), (20000, 300, 1100)]:
            e1, n1 = e0 + d * math.sin(math.radians(az)), n0 + d * math.cos(math.radians(az))
            (x0, y0), (x1, y1) = back.transform(e0, n0), back.transform(e1, n1)
            pm = c.prime_meridian.longitude
            a, _, s = g.inv(x0 + pm, y0, x1 + pm, y1)
            la, a = math.radians((y0 + y1) / 2), math.radians(a)
            w = 1 - g.es * math.sin(la) ** 2
            m, n = g.a * (1 - g.es) / w ** 1.5, g.a / w ** 0.5
            r = 1 / (math.cos(a) ** 2 / m + math.sin(a) ** 2 / n)
            print(epsg, f"{e0:.4f} {n0:.4f} {e1:.4f} {n1:.4f} {h} {s * (1 + h / r):.6f}")


def geoit(path):
    import random, tifffile

    grid = tifffile.TiffFile(path).pages[0].asarray()  # 2,5'; satırlar 90°'dan güneye, sütunlar −180°'den doğuya
    r = random.Random(8)
    print(0, 0, f"{grid[2160, 4320]:.4f}")
    for _ in range(400):
        i, j = r.randrange(1, 2160), r.randrange(0, 4320)
        print(repr(90 - i / 12), repr(-180 + j / 12), f"{grid[2 * i, 2 * j]:.4f}")


if __name__ == "__main__":
    {"koordinat": koordinat, "uzunluk": uzunluk}.get(sys.argv[1], lambda: geoit(sys.argv[2]))()
