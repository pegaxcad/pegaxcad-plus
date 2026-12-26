#!/usr/bin/env python3
"""testdata/alisveris: alışveriş biçimlerinin örnekleri. Aynı üç nokta, bir yol ve ortası delik bir parsel bütün biçimlerde
vardır; doğru değerler (TUREF / TM30) beklenen.json'dadır. Dosyaları programın kendisi değil bağımsız kütüphaneler yazar:
pyproj, pyshp, openpyxl, ezdxf (CI'da çalışmaz, çıktısı depodadır)."""
import json
import math
import pathlib
import zipfile

import openpyxl
import shapefile
from pyproj import CRS, Transformer

KOK = pathlib.Path(__file__).parent.parent / "testdata/alisveris"
TM = CRS.from_epsg(5254)
GERI = Transformer.from_crs(TM, 4326, always_xy=True)

noktalar = [("P1", 482310.125, 4421820.250, 1012.345, "AĞAÇ"), ("P2", 482355.500, 4421871.750, 1013.500, "DİREK"), ("P3", 482402.875, 4421790.125, 1009.875, "ZEMİN")]
yol = [(482300, 4421800, 1010.0), (482350, 4421815, 1011.5), (482420, 4421805, 1010.25)]
parsel = [(482320, 4421830), (482390, 4421835), (482395, 4421890), (482325, 4421885)]
delik = [(482340, 4421850), (482360, 4421850), (482360, 4421865), (482340, 4421865)]


def g(p):
    lon, lat = GERI.transform(p[0], p[1])
    return (lon, lat, *p[2:3])


# okuyucunun ince yerleri: önekli adlar, iç içe klasör, satır içi stil, MultiGeometry, geçersiz koordinat, dolgusuz alan
HAKEM = """<?xml version="1.0" encoding="UTF-8"?>
<kml:kml xmlns:kml="http://www.opengis.net/kml/2.2"><kml:Document>
<kml:Style id="a"><kml:LineStyle><kml:color>#80112233</kml:color></kml:LineStyle><kml:PolyStyle><kml:color>05445566</kml:color></kml:PolyStyle></kml:Style>
<kml:Style id="b"><kml:LineStyle><kml:color>bozuk</kml:color></kml:LineStyle><kml:PolyStyle><kml:fill>0</kml:fill></kml:PolyStyle></kml:Style>
<kml:StyleMap id="m"><kml:Pair><kml:key>highlight</kml:key><kml:styleUrl>#b</kml:styleUrl></kml:Pair><kml:Pair><kml:key>normal</kml:key><kml:styleUrl>#a</kml:styleUrl></kml:Pair></kml:StyleMap>
<kml:Folder><kml:name>Dış</kml:name><kml:Folder><kml:name>İç</kml:name>
<kml:Placemark><kml:name>Çoklu</kml:name><kml:styleUrl>#m</kml:styleUrl><kml:MultiGeometry>
<kml:Point><kml:coordinates>30.1,40.1</kml:coordinates></kml:Point>
<kml:LineString><kml:coordinates>30.1,40.1,5 200,10 30.2,95 30.11,40.11 x,y 30.12,40.105,7</kml:coordinates></kml:LineString>
<kml:MultiGeometry><kml:Point><kml:coordinates>30.15,40.1</kml:coordinates></kml:Point></kml:MultiGeometry>
</kml:MultiGeometry></kml:Placemark>
<kml:Placemark><kml:LinearRing><kml:coordinates>30.1,40.1 30.11,40.1 30.11,40.11 30.1,40.1</kml:coordinates></kml:LinearRing></kml:Placemark></kml:Folder>
<kml:Folder><kml:Placemark><kml:name>Adsız klasörde</kml:name><kml:styleUrl>#b</kml:styleUrl><kml:Polygon><kml:outerBoundaryIs><kml:LinearRing><kml:coordinates>30.2,40.1 30.21,40.1 30.21,40.11 30.2,40.1</kml:coordinates></kml:LinearRing></kml:outerBoundaryIs></kml:Polygon></kml:Placemark></kml:Folder></kml:Folder>
<kml:Placemark><kml:name>Satır &lt;içi&gt;</kml:name><kml:Style><kml:IconStyle><kml:color>ff00ff80</kml:color></kml:IconStyle><kml:PolyStyle><kml:color>c0010203</kml:color></kml:PolyStyle></kml:Style><kml:Polygon><kml:outerBoundaryIs><kml:LinearRing><kml:coordinates>30.3,40.1 30.31,40.1 30.31,40.11 30.3,40.11 30.3,40.1</kml:coordinates></kml:LinearRing></kml:outerBoundaryIs><kml:innerBoundaryIs><kml:LinearRing><kml:coordinates>30.303,40.103 30.306,40.103 30.306,40.106 30.303,40.103</kml:coordinates></kml:LinearRing></kml:innerBoundaryIs></kml:Polygon></kml:Placemark>
<kml:Placemark><kml:styleUrl>#yok</kml:styleUrl><kml:Point><kml:coordinates> 29.5,39.5,12.5 </kml:coordinates></kml:Point></kml:Placemark>
<kml:Placemark><kml:name>Boş</kml:name></kml:Placemark>
</kml:Document></kml:kml>
"""


def kml():
    c = lambda l: " ".join(",".join(f"{v:.11f}" if k < 2 else f"{v}" for k, v in enumerate(g(p))) for p in l)
    halka = lambda l: f"<LinearRing><coordinates>{c([*l, l[0]])}</coordinates></LinearRing>"
    nokta = "".join(
        f'<Placemark><name>{n}</name><styleUrl>#n</styleUrl><ExtendedData><Data name="KOD"><value>{k}</value></Data></ExtendedData>'
        f"<Point><coordinates>{c([(x, y, z)])}</coordinates></Point></Placemark>"
        for n, x, y, z, k in noktalar)
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<kml xmlns="http://www.opengis.net/kml/2.2"><Document><name>Örnek</name>'
            '<Style id="n"><IconStyle><color>ff00a5ff</color></IconStyle></Style>'
            '<Style id="y"><LineStyle><color>ff0000ff</color><width>3</width></LineStyle></Style>'
            '<StyleMap id="ym"><Pair><key>normal</key><styleUrl>#y</styleUrl></Pair></StyleMap>'
            '<Style id="p"><LineStyle><color>ff00ff00</color></LineStyle><PolyStyle><color>7f00ffff</color></PolyStyle></Style>'
            f"<Folder><name>Noktalar</name>{nokta}</Folder>"
            f"<Folder><name>Yollar &amp; Parseller</name><Placemark><name>Yol 1</name><styleUrl>#ym</styleUrl><LineString><coordinates>{c(yol)}</coordinates></LineString></Placemark>"
            f"<Placemark><name>101/5</name><styleUrl>#p</styleUrl><Polygon><outerBoundaryIs>{halka(parsel)}</outerBoundaryIs><innerBoundaryIs>{halka(delik)}</innerBoundaryIs></Polygon></Placemark>"
            "</Folder></Document></kml>\n")


def nmea():
    def cumle(s):
        k = 0
        for b in s.encode():
            k ^= b
        return f"${s}*{k:02X}\r\n"

    def derece(v, n):
        d = int(abs(v))
        return f"{d:0{n}d}{(abs(v) - d) * 60:011.8f}"
    out = ""
    for i, (_, x, y, z, _) in enumerate(noktalar):
        lon, lat = GERI.transform(x, y)
        saat = f"08{i:02d}00.00"
        out += cumle(f"GNGGA,{saat},{derece(lat, 2)},N,{derece(lon, 3)},E,4,18,0.7,{z:.3f},M,36.500,M,1.0,0001")
        out += cumle(f"GNGST,{saat},0.02,0.01,0.01,0.0,0.008,0.007,0.015")
    # sağlaması bozuk satır
    return out + "$GNGGA,090000.00,3954.0,N,03000.0,E,4,10,1.0,100.0,M,36.0,M,,*00\r\n"


def main():
    KOK.mkdir(exist_ok=True)
    # shapefile yazıcısı var olan dosyanın üstüne yazamaz
    for f in KOK.glob("ornek_*.[ds]*"):
        f.unlink()
    (KOK / "ornek.kml").write_text(kml())
    (KOK / "hakem.kml").write_text(HAKEM)
    with zipfile.ZipFile(KOK / "ornek.kmz", "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr(zipfile.ZipInfo("doc.kml", (2026, 1, 1, 0, 0, 0)), kml())
    f = lambda t, c, **k: {"type": "Feature", "properties": k, "geometry": {"type": t, "coordinates": c}}
    halka = lambda l, h: [[*h(p)] for p in [*l, l[0]]]
    ic = lambda h: [*(f("Point", [*h((x, y, z))], name=n, KOD=k) for n, x, y, z, k in noktalar), f("LineString", [[*h(p)] for p in yol], name="Yol 1", katman="YOL"),
                    f("Polygon", [halka(parsel, h), halka(delik, h)], name="101/5", katman="PARSEL", ada=101)]
    (KOK / "ornek.geojson").write_text(json.dumps({"type": "FeatureCollection", "features": ic(g)}, ensure_ascii=False) + "\n")
    duz = {"type": "FeatureCollection", "crs": {"type": "name", "properties": {"name": "urn:ogc:def:crs:EPSG::5254"}}, "features": ic(lambda p: p)}
    (KOK / "ornek_tm30.geojson").write_text(json.dumps(duz, ensure_ascii=False) + "\n")
    prj = TM.to_wkt("WKT1_ESRI")
    alan = lambda l: sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(l, l[1:] + l[:1]))
    saat = lambda l, dis: l if (alan(l) < 0) == dis else l[::-1]
    for ad, tur in [("nokta", shapefile.POINTZ), ("cizgi", shapefile.POLYLINEZ), ("alan", shapefile.POLYGON)]:
        with shapefile.Writer(str(KOK / f"ornek_{ad}"), shapeType=tur, encoding="cp1254") as w:
            w.field("AD", "C", 20)
            w.field("KOD", "C", 20)
            w.field("SIRA", "N", 6)
            if ad == "nokta":
                for i, (n, x, y, z, k) in enumerate(noktalar):
                    w.pointz(x, y, z)
                    w.record(n, k, i + 1)
            elif ad == "cizgi":
                w.linez([[[*p] for p in yol]])
                w.record("Yol 1", "YOL", 1)
            else:
                kapa = lambda l: [*l, l[0]]
                w.poly([kapa(saat(parsel, True)), kapa(saat(delik, False))])
                w.record("101/5", "PARSEL", 1)
        (KOK / f"ornek_{ad}.prj").write_text(prj)
        (KOK / f"ornek_{ad}.cpg").write_text("1254")
    w = openpyxl.Workbook()
    s = w.active
    s.title = "Noktalar"
    s.append(["Nokta No", "Sağa (Y)", "Yukarı (X)", "Kot", "Kod", "Açıklama"])
    for n, x, y, z, k in noktalar:
        s.append([n, x, y, z, k, f"{k.lower()} başı"])
    w.save(KOK / "ornek.xlsx")
    (KOK / "ornek.nmea").write_text(nmea(), newline="")
    # Windows-1254, noktalı virgül, ondalık virgül
    v = lambda x: f"{x:.3f}".replace(".", ",")
    (KOK / "turkce1254.csv").write_bytes("".join(f"{n};{v(x)};{v(y)};{v(z)};{k};ĞÜŞİÖÇ ğüşıöç\r\n" for n, x, y, z, k in noktalar).encode("cp1254"))
    # sütunları ters başlıklı dosya: sağa yazan sütunda yukarı değer
    (KOK / "takas.csv").write_text("Ad,Sağa,Yukarı,Kot\n" + "".join(f"{n},{y:.3f},{x:.3f},{z:.3f}\n" for n, x, y, z, _ in noktalar))
    (KOK / "beklenen.json").write_text(json.dumps({"noktalar": noktalar, "yol": yol, "parsel": parsel, "delik": delik, "alan": abs(alan(parsel)) / 2 - abs(alan(delik)) / 2,
                                                   "cografi": [g(p[1:4]) for p in noktalar]}, ensure_ascii=False, indent=1) + "\n")


if __name__ == "__main__":
    main()
