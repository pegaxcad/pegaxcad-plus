#!/usr/bin/env python3
"""Sentetik LandXML: iki yüzey (arazi ve proje), sırasız ve adlı nokta numaraları, gizli ve bozuk üçgenler, kırıklık hattı, nokta
listesi, güzergâhlar, parsel ve çizgi. Güzergâh, eğriliğin sayısal integraliyle kurulur; Rust'taki klotoid formülünden
bağımsızdır. Kullanım: sentetik_landxml.py <klasör>"""
import math, random, sys

INF = float("inf")
E0, N0 = 465000.0, 4204000.0


def ne(p):
    return " ".join(repr(round(v, 9)) for v in (p[1], p[0], *p[2:]))


class Axis:
    """Elemanlar art arda eklenir; `turn` sola artı."""

    def __init__(self, p, th, sta=0.0):
        self.p, self.th, self.s, self.start, self.out = p, th, sta, sta, []

    def run(self, length, k0, k1):
        """Eğriliği k0'dan k1'e doğrusal değişen parça; Simpson."""
        n = 4000
        h = length / n
        x, y = self.p
        f = lambda s: self.th + k0 * s + (k1 - k0) * s * s / (2 * length)
        sx = sy = 0.0
        for i in range(n + 1):
            w = 1 if i in (0, n) else 4 if i % 2 else 2
            t = f(i * h)
            sx += w * math.cos(t)
            sy += w * math.sin(t)
        q = (x + sx * h / 3, y + sy * h / 3)
        a, t0 = self.p, self.th
        self.p, self.th, self.s = q, f(length), self.s + length
        return a, t0, q, self.th

    def line(self, length):
        a, _, b, _ = self.run(length, 0, 0)
        self.out.append(f'<Line length="{length}"><Start>{ne(a)}</Start><End>{ne(b)}</End></Line>')
        return self

    def arc(self, r, angle, rot=True, radius=True):
        """`angle` derece, sola artı."""
        d = 1 if angle > 0 else -1
        a, t, b, _ = self.run(r * math.radians(abs(angle)), d / r, d / r)
        c = (a[0] - math.sin(t) * d * r, a[1] + math.cos(t) * d * r)
        at = (f' rot="{"ccw" if d > 0 else "cw"}"' if rot else "") + (f' radius="{r}"' if radius else "")
        self.out.append(f'<Curve{at} crvType="arc"><Start>{ne(a)}</Start><Center>{ne(c)}</Center><End>{ne(b)}</End></Curve>')
        return self

    def spiral(self, length, r0, r1, d, kind="clothoid", inf="INF"):
        a, t0, b, t1 = self.run(length, d / r0, d / r1)
        # teğetlerin kesişimi
        k = ((b[0] - a[0]) * math.sin(t1) - (b[1] - a[1]) * math.cos(t1)) / math.sin(t1 - t0)
        pi = (a[0] + k * math.cos(t0), a[1] + k * math.sin(t0))
        r = [inf if v == INF else v for v in (r0, r1)]
        self.out.append(
            f'<Spiral length="{length}" radiusStart="{r[0]}" radiusEnd="{r[1]}" rot="{"ccw" if d > 0 else "cw"}" spiType="{kind}">'
            f"<Start>{ne(a)}</Start><PI>{ne(pi)}</PI><End>{ne(b)}</End></Spiral>")
        return self

    def xml(self, name, *profiles):
        return (f'<Alignment name="{name}" length="{self.s - self.start}" staStart="{self.start}"><CoordGeom>\n' + "\n".join(self.out)
                + "\n</CoordGeom>\n" + "\n".join(profiles) + "\n</Alignment>\n")


def profile(name, *v):
    return f'<Profile><ProfAlign name="{name}">' + "".join(v) + "</ProfAlign></Profile>"


def ground(x, y):
    return 812 + 0.02 * x - 0.01 * y + 3 * math.sin(x / 70) * math.cos(y / 55)


def surfaces():
    rnd = random.Random(10)
    nx, ny, d = 36, 26, 20.0
    pts = [(E0 + i * d + rnd.uniform(-5, 5), N0 + j * d + rnd.uniform(-5, 5)) for j in range(ny) for i in range(nx)]
    pts = [(x, y, ground(x - E0, y - N0)) for x, y in pts]
    out = ['<Surface name="Arazi &amp; &quot;halihazır&quot;" desc="mevcut">\n<SourceData><Breaklines>']
    for j in (3, 9):
        line = " ".join(ne(tuple(round(v, 4) for v in pts[j * nx + i])) for i in range(nx))
        out.append(f'<Breakline brkType="standard" desc="dere"><PntList3D>{line}</PntList3D></Breakline>')
    out.append('</Breaklines></SourceData>\n<Definition surfType="TIN"><Pnts>')
    out += [f'<P id="{i + 1}">{y:.4f} {x:.4f} {z:.4f}</P>' for i, (x, y, z) in enumerate(pts)]
    out.append("</Pnts><Faces>")
    for j in range(ny - 1):
        for i in range(nx - 1):
            a = j * nx + i + 1
            b, c, e = a + 1, a + nx + 1, a + nx
            # yönler karışık
            t = [(a, c, b), (a, e, c)] if rnd.random() < 0.8 else [(a, b, c), (a, c, e)]
            for v in t:
                hidden = ' i="1"' if rnd.random() < 0.01 else ' n="0 1 2"' if rnd.random() < 0.1 else ""
                out.append(f"<F{hidden}>{v[0]} {v[1]} {v[2]}</F>")
    out.append("<F>1 2 9999</F><F>1 2</F></Faces></Definition></Surface>")
    # proje yüzeyi: numaralar sırasız, kimi adla
    ids = [str(v) for v in rnd.sample(range(1, 500), 12)]
    ids[3], ids[7] = "K-7", "007"
    out.append('<Surface name="Proje"><Definition surfType="TIN">\n<Pnts>')
    pad = [(E0 + 100 + 50 * (i % 4), N0 + 100 + 50 * (i // 4), 815 + i % 3) for i in range(12)]
    out += [f'<P id="{n}">\n  {p[1]}\n  {p[0]}\t{p[2]}\n</P>' for n, p in zip(ids, pad)]
    out.append("</Pnts>\n<Faces>")
    for j in range(2):
        for i in range(3):
            a = j * 4 + i
            out.append(f"<F>{ids[a]} {ids[a + 5]} {ids[a + 1]}</F><F> {ids[a]}  {ids[a + 4]}\n{ids[a + 5]} </F>")
    out.append("</Faces></Definition></Surface>")
    out.append('<Surface><Definition surfType="TIN"><Pnts><P>1 2 3</P><P>5 2 4</P><P>5 9 4.5</P></Pnts><Faces><F>1 2 3</F></Faces></Definition></Surface>')
    out.append(f'<Surface name="Üçgensiz"><Definition surfType="TIN"><Pnts><P id="1">{N0} {E0} 5</P></Pnts><Faces/></Definition></Surface>')
    return "\n".join(out)


def points():
    p = [("N1", 'code="POLİGON"', (E0 + 20, N0 + 30, 812.345)), ("N2", 'desc="ağaç &lt;çam&gt;"', (E0 + 60, N0 + 30, 813.0)),
         ("N3", 'code="A" desc="B"', (E0 + 60, N0 + 70)), ("N4", "", (E0 + 20, N0 + 70, 0.0))]
    out = [f'<CgPoint name="{n}" {a}>{ne(v)}</CgPoint>' for n, a, v in p]
    return "\n".join(out + [f"<CgPoint>{N0 + 5} {E0 + 5} 811.5</CgPoint>", '<CgPoint name="G1" pntRef="N2"/>'])


def alignments():
    # eşit ve eşit olmayan klotoid, klotoidsiz, tek yanlı klotoid, bileşik kurp, aralıksız ters kurp
    a = Axis((E0 + 40, N0 + 60), math.radians(8))
    a.line(60).spiral(40, INF, 150, 1).arc(150, 20).spiral(25, 150, INF, 1).line(35)
    a.spiral(50, INF, 200, -1, inf="0").arc(200, -18.5, rot=False).spiral(50, 200, INF, -1)
    a.spiral(30, INF, 120, 1).arc(120, 15, radius=False).arc(80, 22).line(42.5).arc(90, -40).line(70)
    grade = ['<PVI>0 812.5</PVI>', '<ParaCurve length="60">140 816</ParaCurve>', '<UnsymParaCurve lengthIn="30" lengthOut="70">300 811</UnsymParaCurve>',
             f'<PVI>{a.s} 822</PVI>']
    out = [a.xml("Ana yol", profile("Kırmızı çizgi", *grade), profile("Seçenek 2", "<PVI>0 812</PVI>", f"<PVI>{a.s} 820</PVI>"))]
    b = Axis((E0 + 60, N0 + 300), math.radians(-5), 1000.0)
    b.line(150).arc(60, 205).line(80)
    out.append(b.xml("Dönüş rampası", profile("Rampa", "<PVI>1000 815</PVI>", '<CircCurve length="40" radius="1000">1200 819</CircCurve>', f"<PVI>{b.s} 818</PVI>")))
    c = Axis((E0 + 100, N0 + 400), 0.0)
    c.line(50).spiral(30, INF, 200, 1).arc(200, 10).spiral(30, 200, 90, 1).arc(90, 20).spiral(40, 90, INF, 1).line(20)
    out.append(c.xml("Yumurta"))
    # üç daireli kavşak kolu: toplam dönüş 300°'den çok; km 12+345,678'de başlar
    f = Axis((E0 + 420, N0 + 260), math.radians(20), 12345.678)
    f.line(40).spiral(30, INF, 70, 1).arc(70, 130).spiral(25, 70, 40, 1).arc(40, 100).spiral(20, 40, 90, 1).arc(90, 40).spiral(40, 90, INF, 1).line(30)
    out.append(f.xml("Kavşak kolu", profile("Kol", "<PVI>12345.678 815</PVI>", '<ParaCurve length="80">12500 819</ParaCurve>', f"<PVI>{f.s} 817</PVI>")))
    # yaysız birleşen klotoidler; sağa yumurta, bir ucunda klotoid yok
    g = Axis((E0 + 420, N0 + 100), 0.0)
    g.line(40).spiral(50, INF, 100, 1).spiral(35, 100, INF, 1).line(30).arc(60, -35).spiral(20, 60, 140, -1).arc(140, -15).line(25)
    out.append(g.xml("Yaysız"))
    h = Axis((E0 + 420, N0 + 60), 0.0)
    out.append(h.line(40).spiral(50, INF, 100, 1).line(30).xml("Yarım klotoid"))
    d = Axis((E0 + 100, N0 + 450), 0.0)
    d.line(50).spiral(30, INF, 200, 1, "bloss").arc(200, 10).line(20)
    out.append(d.xml("Bloss", '<StaEquation staAhead="500" staBack="40" staInternal="40"/>'))
    # istasyon eşitliği: baştan önceki yalnız başlangıcı kaydırır (4+998); 5+100 = 5+150 ileri, 5+250 = 5+220 geri atlar
    k = Axis((E0 + 60, N0 + 480), math.radians(-3), 5000.0)
    k.line(120).arc(150, 25).line(90)
    jumps = "".join(f'<StaEquation staAhead="{h}" staBack="{b}" staInternal="{i}"/>' for i, b, h in ((4000, 4000, 3998), (5102, 5100, 5150), (5202, 5250, 5220), (9000, 9018, 0)))
    out.append(k.xml("Km atlamalı", jumps + profile("Kırmızı", "<PVI>5000 814</PVI>", '<ParaCurve length="50">5150 817</ParaCurve>', f"<PVI>{k.s} 815</PVI>")))
    m = Axis((E0 + 60, N0 + 500), 0.0, 100.0)
    out.append(m.line(60).xml("Tutarsız eşitlik", '<StaEquation staAhead="500" staBack="140" staInternal="130"/>'))
    return "".join(out)


def shapes():
    line = lambda a, b: f'<Line><Start pntRef="{a}"/><End pntRef="{b}"/></Line>'
    parcel = "".join(line(a, b) for a, b in (("N1", "G1"), ("G1", "N3"), ("N3", "N4"), ("N4", "N1")))
    c = Axis((E0 + 300, N0 + 40), 0.0).line(30).arc(10, 180).line(30).arc(10, 180)
    return (f'<Parcels><Parcel name="101/7"><Center>{N0 + 50} {E0 + 40}</Center><CoordGeom>{parcel}</CoordGeom><Parcels>'
            f'<Parcel name="101/8"><CoordGeom>{"".join(c.out)}</CoordGeom></Parcel></Parcels></Parcel></Parcels>\n'
            f'<PlanFeatures><PlanFeature name="şev üstü"><CoordGeom><Line><Start>{N0 + 10} {E0 + 400} 814</Start><End>{N0 + 10} {E0 + 440} 815</End></Line>'
            f'<Curve rot="ccw"><Start>{N0 + 10} {E0 + 440} 815</Start><Center>{N0 + 30} {E0 + 440} 816</Center><End>{N0 + 30} {E0 + 460} 817</End></Curve><Line><Start pntRef="YOK"/><End pntRef="N1"/></Line></CoordGeom>'
            '<Feature code="FeatureLine"><Property label="layer" value="SEV_USTU"/></Feature></PlanFeature></PlanFeatures>\n'
            f'<Survey><CgPoints><CgPoint pntRef="N1">{N0 + 31} {E0 + 21} 812.5</CgPoint></CgPoints></Survey>\n'
            '<PipeNetworks><PipeNetwork name="yağmur suyu"><Pipes/></PipeNetwork></PipeNetworks>')


if __name__ == "__main__":
    text = ('<?xml version="1.0" encoding="UTF-8"?>\n<LandXML xmlns="http://www.landxml.org/schema/LandXML-1.2" version="1.2" date="2026-01-01" time="00:00:00">\n'
            '<Units><Metric areaUnit="squareMeter" linearUnit="meter" volumeUnit="cubicMeter" temperatureUnit="celsius" pressureUnit="milliBars"/></Units>\n'
            f"<CgPoints>\n{points()}\n</CgPoints>\n<Alignments>\n{alignments()}</Alignments>\n{shapes()}\n<Surfaces>\n{surfaces()}\n</Surfaces>\n</LandXML>\n")
    with open(f"{sys.argv[1]}/sentetik.xml", "w", encoding="utf-8") as f:
        f.write(text)
