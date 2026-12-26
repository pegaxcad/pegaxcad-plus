#!/usr/bin/env python3
"""PROJ'dan bağımsız referans değerler (pyproj, tifffile, imagecodecs, numpy gerekir; CI'da çalışmaz, çıktısı depodadır).

  proj_ornek.py koordinat > crates/pegax-crs/tests/proj.txt      epsg enlem boylam doğu kuzey
  proj_ornek.py uzunluk > crates/pegax-crs/tests/uzunluk.txt      epsg doğu kuzey doğu kuzey h arazi uzunluğu
  proj_ornek.py parametre > crates/pegax-crs/src/donusum.txt      EPSG'deki datum dönüşümleri (`datum.rs`)
  proj_ornek.py datum > crates/pegax-crs/tests/datum.txt      kod epsg doğu kuzey (kendi datumunda) enlem boylam (WGS84)
  proj_ornek.py alan > crates/pegax-crs/tests/alan.txt      epsg elipsoit_alanı doğu kuzey …
  proj_ornek.py olcek > crates/pegax-crs/tests/olcek.txt      epsg doğu kuzey ölçek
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


def islemler():
    import sqlite3
    from pyproj import datadir

    c = sqlite3.connect(os.path.join(datadir.get_data_dir(), "proj.db"))
    return c.execute("""select g.name, t.code, t.name, t.method_name, t.tx, t.ty, t.tz, t.rx, t.ry, t.rz, t.scale_difference, t.accuracy,
        min(e.south_lat), max(e.north_lat), e.west_lon, e.east_lon, e.description
      from helmert_transformation t
      join geodetic_crs g on g.auth_name = t.source_crs_auth_name and g.code = t.source_crs_code
      join usage u on u.object_table_name = 'helmert_transformation' and u.object_auth_name = t.auth_name and u.object_code = t.code
      join extent e on e.auth_name = u.extent_auth_name and e.code = u.extent_code
      where t.auth_name = 'EPSG' and t.target_crs_auth_name = 'EPSG' and t.target_crs_code = '4326' and t.deprecated = 0
        and t.translation_uom_code = '9001' and coalesce(t.rotation_uom_code, 9104) = 9104
        and coalesce(t.scale_difference_uom_code, 9202) = 9202
        and (t.method_name like 'Geocentric%' or t.method_name like 'Position%' or t.method_name like 'Coordinate Frame rotation (%')
      group by t.code order by g.name, t.code""").fetchall()


def parametre():
    # yalnız kütüphanedeki datumlar
    ham = zlib.decompress(open(os.path.join(KOK, "crslib.bin"), "rb").read()[4:]).decode().split("\n")
    datum = {l.split("|")[9] for l in ham if l.count("|") >= 9}
    for d, kod, ad, yontem, *v, dogruluk, s, n, w, e, alan in islemler():
        if d in datum:
            tur = {"G": "T", "P": "PV", "C": "CF"}[yontem[0]]
            print(d, kod, ad, tur, ",".join(f"{x or 0:g}" if round(x or 0, 6) == float(f"{x or 0:g}") else repr(x) for x in v), dogruluk or -1,
                  f"{s},{n},{w},{e}", alan.replace("|", "/"), sep="|")


def datum():
    """Aynı ızgara noktası, seçilen parametreyle WGS84'e: datumun coğrafi koordinatı, sonra PROJ'un helmert işlemi."""
    from pyproj import CRS, Transformer

    tablo = {str(r[1]): r for r in islemler()}
    for epsg, kodlar, e, n in [(2320, "1784 1810 1133 1087 1998", 5.4e5, 4.42e6), (2321, "1784 1612", 4.6e5, 4.51e6), (2319, "1784 1145", 5.2e5, 4.2e6),
                               (27700, "1314 1195", 4e5, 3e5), (31467, "1777 1673", 3.5e6, 5.5e6)]:
        c = CRS.from_epsg(epsg)
        ell = c.ellipsoid
        x, y = Transformer.from_crs(c, c.geodetic_crs, always_xy=True).transform(e, n)
        for kod in kodlar.split():
            r = tablo[kod]
            v = " ".join(f"+{k}={q or 0}" for k, q in zip("x y z rx ry rz s".split(), r[4:11]))
            conv = "coordinate_frame" if r[3][0] == "C" else "position_vector"
            lon, lat, _ = Transformer.from_pipeline(
                f"+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=cart +a={ell.semi_major_metre} "
                f"+rf={ell.inverse_flattening} +step +proj=helmert {v} +convention={conv} +step +inv +proj=cart +ellps=WGS84 "
                "+step +proj=unitconvert +xy_in=rad +xy_out=deg").transform(x, y, 0)
            print(kod, epsg, e, n, f"{lat:.12f} {lon:.12f}")


def alan():
    """Kenarları ızgarada düz olan çokgen: kenarlar 50 m'lik parçalara bölünüp Karney'nin jeodezik çokgen alanı alınır."""
    import math
    from pyproj import CRS, Transformer

    kare = lambda e, n, a: [(e, n), (e + a, n), (e + a, n + a), (e, n + a)]
    for epsg, p in [(5254, kare(499500, 4399500, 1000)), (5254, kare(6.2e5, 4.4e6, 1000)), (5257, kare(4.3e5, 4.55e6, 1000)),
                    (32635, kare(7.6e5, 4.1e6, 1000)), (2320, kare(5.4e5, 4.42e6, 1000)), (2154, kare(7e5, 6.6e6, 1000)), (32733, kare(2.6e5, 6.3e6, 1000)),
                    (5254, [(5.1e5, 4.41e6), (5.103e5, 4.4101e6), (5.1025e5, 4.4104e6), (5.0995e5, 4.41035e6), (5.1008e5, 4.4102e6)]),
                    (5254, kare(4.6e5, 4.3e6, 20000))]:
        c = CRS.from_epsg(epsg)
        back = Transformer.from_crs(c, c.geodetic_crs, always_xy=True)
        pm = c.prime_meridian.longitude
        q = []
        for a, b in zip(p, p[1:] + p[:1]):
            m = math.ceil(math.dist(a, b) / 50)
            q += [(a[0] + (b[0] - a[0]) * k / m, a[1] + (b[1] - a[1]) * k / m) for k in range(m)]
        lon, lat = back.transform([x for x, _ in q], [y for _, y in q])
        s, _ = c.get_geod().polygon_area_perimeter([v + pm for v in lon], lat)
        print(epsg, f"{abs(s):.6f}", " ".join(f"{x!r} {y!r}" for x, y in p))


def olcek():
    """Noktanın meridyen doğrultusundaki ölçeği (PROJ'un kendi türevi)."""
    from pyproj import CRS, Proj

    for epsg in (5254, 5253, 5255, 32635, 32636, 2320):
        p = Proj(CRS.from_epsg(epsg))
        cm = {5253: 27, 5255: 33, 32635: 27, 32636: 33}.get(epsg, 30)
        for d in (0, 0.5, 1, 1.5) + ((3,) if epsg > 32000 else ()):
            for lat in (36.5, 39, 41.5):
                e, n = p(cm + d, lat)
                print(epsg, f"{e:.6f} {n:.6f} {p.get_factors(cm + d, lat).meridional_scale:.13f}")


if __name__ == "__main__":
    {"koordinat": koordinat, "uzunluk": uzunluk, "parametre": parametre, "datum": datum, "alan": alan, "olcek": olcek}.get(sys.argv[1], lambda: geoit(sys.argv[2]))()
