#!/usr/bin/env python3
"""Referans dosya örnekleri (pyproj, tifffile, numpy, Pillow gerekir; CI'da çalışmaz, çıktısı depodadır).

  komsu_ed50.dxf   ED50 / TM30 (EPSG 2320) nokta ve parseller; TUREF / TM30'daki yerleri beklenen.json'da, PROJ'dan
  orto.tif         EPSG 5254'te 0,5 m'lik pikselle 200 × 100 m; dört renkli çeyrek (GeoTIFF, piksel alanı)
  orto_nokta.tif   aynısı, piksel ortasına bağlı (GTRasterType 2)
  harita.jpg/.jgw  yer dosyalı, 10° dönük
  kroki.png        koordinatsız

Datum parametreleri kütüphanenin varsayılanıdır (crslib.bin), işlem PROJ'undur.
Kullanım: referans/sentetik_referans.py testdata/referans
"""
import json, math, os, sys, zlib

import numpy as np
import tifffile
from PIL import Image
from pyproj import CRS, Transformer

out = sys.argv[1]
KOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "kaynak", "data")
rows = [l.split("|") for l in zlib.decompress(open(f"{KOK}/crslib.bin", "rb").read()[4:]).decode().split("\n") if l.count("|") >= 9]
row = next(f for f in rows if f[0] == "2320")
h = row[6].split(",")
ed50 = CRS.from_epsg(2320)
ell = ed50.ellipsoid
shift = " ".join(f"+{k}={v}" for k, v in zip("x y z rx ry rz s".split(), h[1:8]))
conv = "coordinate_frame" if h[0] == "CF" else "position_vector"
geo = Transformer.from_crs(ed50, ed50.geodetic_crs, always_xy=True)
wgs = Transformer.from_pipeline(
    "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad "
    f"+step +proj=cart +a={ell.semi_major_metre} +rf={ell.inverse_flattening} "
    f"+step +proj=helmert {shift} +convention={conv} "
    "+step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg")
grid = Transformer.from_pipeline("+proj=tmerc +lat_0=0 +lon_0=30 +k=1 +x_0=500000 +y_0=0 +ellps=WGS84")


def turef(x, y):
    lon, lat = geo.transform(x, y)
    lon, lat, _ = wgs.transform(lon, lat, 0)
    return grid.transform(lon, lat)


d, want = ["0", "SECTION", "2", "ENTITIES"], []
for i, (x, y) in enumerate([(486000.0, 4205000.0), (540000.0, 4420000.0), (486100.25, 4205050.125), (420000.5, 4100000.0)]):
    d += ["0", "POINT", "8", "NOKTA", "10", repr(x), "20", repr(y), "30", "0"]
    want.append([x, y, *turef(x, y)])
parcel = [(486000.0, 4205000.0), (486100.0, 4205000.0), (486100.0, 4205080.0), (486000.0, 4205080.0)]
d += ["0", "LWPOLYLINE", "8", "PARSEL", "90", "4", "70", "1"]
for x, y in parcel:
    d += ["10", repr(x), "20", repr(y)]
d += ["0", "TEXT", "8", "ADA", "10", "486050.0", "20", "4205040.0", "40", "5", "1", "128/4", "0", "ENDSEC", "0", "EOF"]
open(f"{out}/komsu_ed50.dxf", "w", newline="\n").write("\n".join(d) + "\n")
json.dump({"noktalar": want, "parsel": [turef(*p) for p in parcel]}, open(f"{out}/beklenen.json", "w"), indent=1)

img = np.zeros((200, 400, 3), np.uint8)
img[:100, :200], img[:100, 200:], img[100:, :200], img[100:, 200:] = (200, 40, 40), (40, 160, 40), (40, 40, 200), (230, 200, 40)
for name, kind, x, y in [("orto", 1, 486000.0, 4205100.0), ("orto_nokta", 2, 486000.25, 4205099.75)]:
    keys = (1, 1, 0, 3, 1024, 0, 1, 1, 1025, 0, 1, kind, 3072, 0, 1, 5254)
    tifffile.imwrite(f"{out}/{name}.tif", img, photometric="rgb", compression="zlib", metadata=None, extratags=[
        (33550, "d", 3, (0.5, 0.5, 0.0), False), (33922, "d", 6, (0.0, 0.0, 0.0, x, y, 0.0), False), (34735, "H", len(keys), keys, False)])
Image.fromarray(img).save(f"{out}/harita.jpg", quality=90)
c, s = 0.5 * math.cos(math.radians(10)), 0.5 * math.sin(math.radians(10))
open(f"{out}/harita.jgw", "w").write("\n".join(repr(v) for v in (c, s, s, -c, 486000.0, 4205100.0)) + "\n")
Image.fromarray(img).save(f"{out}/kroki.png")
