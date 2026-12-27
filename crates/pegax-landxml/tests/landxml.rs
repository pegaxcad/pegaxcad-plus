//! `testdata/sentetik.xml` (üreteci güzergâhı eğriliğin sayısal integraliyle kurar) ve saha dosyalarında görülen yazılışlar.

use pegax_calc::alignment::Alignment;
use pegax_calc::profile::{Profile, Pvi};
use pegax_calc::station::Equation;
use pegax_landxml::write::{self, write};
use pegax_landxml::{read, Element, Error, LandXml, Obstacle, Remark, Route};
use pegax_model::{tessellate, Document};
use pegax_tin::TinModel;

fn sample() -> LandXml {
    read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik.xml")).unwrap()).unwrap()
}
fn xml(body: &str) -> LandXml {
    read(format!("<LandXML version=\"1.2\">{body}</LandXML>").as_bytes()).unwrap()
}
fn surface(body: &str) -> String {
    format!("<Surfaces><Surface name=\"Y\"><Definition surfType=\"TIN\">{body}</Definition></Surface></Surfaces>")
}
fn axis(r: &Route) -> Alignment {
    Alignment::new(&r.pis, || panic!("yarıçap yazılı"), |_| panic!("klotoid yazılı")).unwrap()
}
fn grade(r: &Route) -> Profile {
    let pvis: Vec<_> = r.pvis.iter().map(|p| Pvi { s: p.s - r.start, ..*p }).collect();
    Profile::new(&pvis, |_, _| panic!("kurp boyu yazılı")).unwrap()
}
fn ends(e: &Element) -> [[f64; 3]; 2] {
    match e {
        Element::Line(p) => *p,
        Element::Curve { a, b, .. } | Element::Spiral { a, b, .. } => [*a, *b],
        Element::Path(p) => [p[0], p[p.len() - 1]],
    }
}
fn route<'a>(all: &'a [Route], name: &str) -> &'a Route {
    all.iter().find(|r| r.name == name).unwrap()
}

/// Kurulan yol, dosyadaki her elemanın iki ucundan geçer ve son noktada biter.
#[test]
fn routes_follow_the_file() {
    let x = sample();
    let all = x.routes();
    for (name, curves) in [("Ana yol", 5), ("Dönüş rampası", 2), ("Yumurta", 1), ("Kavşak kolu", 3), ("Yaysız", 2), ("Km atlamalı", 1)]
    {
        let a = axis(route(&all, name));
        assert_eq!(a.curves.len(), curves, "{name}");
        let from = x.alignments.iter().find(|q| q.name == name).unwrap();
        let mut worst = 0f64;
        for p in from.elements.iter().flat_map(ends) {
            // eleman sınırları yolun ana noktalarıdır
            let near = a.main_points().into_iter().chain([0.0, a.length]).map(|s| a.at(s));
            // büyük yay ikiye bölünür, ortasındaki some noktası dosyada yoktur; ters yönde eksik olmaz
            worst = worst.max(near.map(|q| (q.p[0] - p[0]).hypot(q.p[1] - p[1])).fold(f64::MAX, f64::min));
        }
        assert!(worst < 1e-6, "{name}: {worst}");
        let end = ends(from.elements.last().unwrap())[1];
        let q = a.at(a.length);
        assert!((q.p[0] - end[0]).hypot(q.p[1] - end[1]) < 1e-6, "{name} sonu");
    }
}

#[test]
fn what_cannot_be_a_road_is_named() {
    let all = sample().routes();
    assert_eq!(
        all.iter().map(|r| (&r.name[..], &r.profile[..])).collect::<Vec<_>>(),
        [
            ("Ana yol", "Kırmızı çizgi"),
            ("Ana yol", "Seçenek 2"),
            ("Dönüş rampası", "Rampa"),
            ("Yumurta", ""),
            ("Kavşak kolu", "Kol"),
            ("Yaysız", ""),
            ("Yarım klotoid", ""),
            ("Bloss", ""),
            ("Km atlamalı", "Kırmızı"),
            ("Tutarsız eşitlik", "")
        ]
    );
    assert!(matches!(route(&all, "Yarım klotoid").obstacle, Some(Obstacle::SpiralBetween { s }) if s == 90.0));
    assert!(matches!(&route(&all, "Bloss").obstacle, Some(Obstacle::SpiralKind { s, name }) if *s == 50.0 && name == "bloss"));
    assert_eq!(route(&all, "Km atlamalı").remarks, []);
    assert_eq!(route(&all, "Dönüş rampası").remarks, [Remark::Circular]);
    assert_eq!((route(&all, "Dönüş rampası").start, route(&all, "Ana yol").start), (1000.0, 0.0));
    let gap = xml("<Alignments><Alignment name=\"a\"><CoordGeom><Line><Start>0 0</Start><End>0 10</End></Line><Line><Start>0 12</Start><End>0 20</End></Line></CoordGeom></Alignment></Alignments>");
    assert_eq!(gap.routes()[0].obstacle, Some(Obstacle::Gap { s: 10.0, distance: 2.0 }));
    let turned = xml("<Alignments><Alignment name=\"a\"><CoordGeom><Line><Start>0 0</Start><End>0 10</End></Line>\
        <Curve rot=\"ccw\" radius=\"100\"><Start>0 10</Start><Center>100 10</Center><End>4.466351 39.552021</End></Curve>\
        <Spiral length=\"10\" radiusStart=\"100\" radiusEnd=\"50\" rot=\"cw\" spiType=\"clothoid\">\
        <Start>4.466351 39.552021</Start><PI>6 44</PI><End>7 49</End></Spiral>\
        <Curve rot=\"cw\" radius=\"50\"><Start>7 49</Start><Center>-43 50</Center><End>5 60</End></Curve></CoordGeom></Alignment></Alignments>");
    assert!(
        matches!(turned.routes()[0].obstacle, Some(Obstacle::SpiralBetween { s }) if (s - 40.0).abs() < 1e-4),
        "{:?}",
        turned.routes()[0]
    );
    let nowhere =
        xml("<Alignments><Alignment name=\"a\"><CoordGeom><Line length=\"5\"><Start/><End/></Line></CoordGeom></Alignment></Alignments>");
    assert_eq!(nowhere.routes()[0].obstacle, Some(Obstacle::NoPlace));
}

/// Yumurta eğrisi tek some noktasıdır ve ölçüleri dosyadakilerdir; üç daireli kolun iki ara klotoidi iki some noktası olur.
#[test]
fn egg_curves_keep_their_measures() {
    let all = sample().routes();
    let r = route(&all, "Yumurta");
    assert_eq!((r.pis.len(), &r.obstacle), (3, &None));
    let c = axis(r).curves[0];
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} ≠ {b}");
    near(c.r, 200.0);
    near(c.r2, 90.0);
    let rad = f64::to_radians;
    for (got, want) in
        [(c.sc - c.ts, 30.0), (c.m1 - c.sc, 200.0 * rad(10.0)), (c.m2 - c.m1, 30.0), (c.cs - c.m2, 90.0 * rad(20.0)), (c.st - c.cs, 40.0)]
    {
        near(got, want);
    }
    let r = route(&all, "Kavşak kolu");
    assert_eq!((r.start, r.pvis[1].s), (12_345.678, 12_500.0));
    let c = axis(r).curves;
    assert_eq!(c.iter().map(|c| c.compound()).collect::<Vec<_>>(), [false, true, true]);
    assert!(c.iter().all(|c| c.delta < 2.6), "{:?}", c.iter().map(|c| c.delta).collect::<Vec<_>>());
    near(c.iter().map(|c| c.delta).sum(), rad(270.0) + 15.0 / 70.0 + 12.5 / 70.0 + 12.5 / 40.0 + 10.0 / 40.0 + 10.0 / 90.0 + 20.0 / 90.0);
}

/// Dosyadaki istasyonlar eşitliksizdir; yolun başından önceki eşitlik başlangıcı ve içeridekilerin yerini kaydırır.
#[test]
fn station_equations_only_rename_places() {
    let all = sample().routes();
    let r = route(&all, "Km atlamalı");
    let e = |at, ahead| Equation { at, ahead, decreasing: false };
    assert_eq!((r.start, &r.equations[..]), (4998.0, &[e(5100.0, 5150.0), e(5200.0, 5220.0)][..]));
    assert_eq!((r.pvis[0].s, r.pvis[1].s), (4998.0, 5148.0));
    let r = route(&all, "Tutarsız eşitlik");
    assert_eq!((r.start, &r.equations[..], &r.remarks[0]), (100.0, &[][..], &Remark::Equations));
    let line = "<CoordGeom><Line length=\"50\"><Start>0 0</Start><End>0 50</End></Line></CoordGeom>";
    let with =
        |q: &str| xml(&format!("<Alignments><Alignment name=\"a\" staStart=\"0\">{line}{q}</Alignment></Alignments>")).routes().remove(0);
    assert_eq!(with("<StaEquation staAhead=\"9\" staInternal=\"20\"/>").equations, [e(20.0, 9.0)]);
    let back = with("<StaEquation staAhead=\"90\" staInternal=\"20\" staIncrement=\"decreasing\"/><StaEquation staBack=\"80\" staAhead=\"9\" staInternal=\"30\"/>");
    assert_eq!(back.equations, [Equation { decreasing: true, ..e(20.0, 90.0) }, e(30.0, 9.0)]);
    for bad in ["staAhead=\"9\" staInternal=\"0\" staIncrement=\"decreasing\"", "staAhead=\"9\"", "staInternal=\"20\""] {
        let r = with(&format!("<StaEquation {bad}/>"));
        assert!(r.equations.is_empty() && r.remarks.contains(&Remark::Equations), "{bad}");
    }
}

/// Bakışımsız düşey kurp: aynı teğetlerde, kısa ve uzun yanda ayrı parabol (kapalı formül).
#[test]
fn unequal_vertical_curve() {
    let all = sample().routes();
    let p = grade(route(&all, "Ana yol"));
    // teğetler 140/816 ile 300/811 ve sonu; kurp 270'te başlar, 370'te biter
    let end = axis(route(&all, "Ana yol")).length;
    let (g1, g2) = ((811.0 - 816.0) / 160.0, (822.0 - 811.0) / (end - 300.0));
    let (l1, l2) = (30.0, 70.0);
    let e = l1 * l2 / (2.0 * (l1 + l2)) * (g2 - g1);
    for (s, z) in [
        (270.0, 811.0 - 30.0 * g1),
        (285.0, 811.0 - 15.0 * g1 + e * 0.25),
        (300.0, 811.0 + e),
        (335.0, 811.0 + 35.0 * g2 + e * 0.25),
        (370.0, 811.0 + 70.0 * g2),
    ] {
        assert!((p.z(s) - z).abs() < 1e-9, "{s}: {} ≠ {z}", p.z(s));
    }
    // dairesel kurp aynı boyda parabol
    let r = route(&all, "Dönüş rampası");
    assert_eq!(r.pvis[1], Pvi { s: 1200.0, z: 819.0, l: Some(40.0), ..Default::default() });
}

/// Yazılıp yeniden okunan yol ve yüzey aynıdır.
#[test]
fn write_and_read_back() {
    let x = sample();
    let mut all = x.routes();
    // kırmızı çizgisi olmayan güzergâha düz bir çizgi: yatayı da yazılıp okunsun
    for r in all.iter_mut().filter(|r| r.obstacle.is_none() && r.pvis.is_empty()) {
        let l = axis(r).length;
        r.pvis = [0.0, l].map(|s| Pvi { s: r.start + s, z: 800.0, l: Some(0.0), ..Default::default() }).into();
    }
    let good: Vec<_> = all.iter().filter(|r| r.obstacle.is_none()).map(|r| (r, axis(r), grade(r))).collect();
    let tins: Vec<(&str, TinModel)> = x.surfaces[..2].iter().map(|s| (&s.name[..], tin(&surface_document(s)))).collect();
    let text = |good: &[(&Route, Alignment, Profile)], tins: &[(&str, TinModel)]| {
        let mut out = vec![];
        let jumps: Vec<Vec<_>> =
            good.iter().map(|g| g.0.equations.iter().map(|e| Equation { at: e.at - g.0.start, ..*e }).collect()).collect();
        let mut none: Vec<_> = good.iter().map(|_| std::iter::empty()).collect();
        let mut routes: Vec<_> = good
            .iter()
            .zip(&jumps)
            .zip(&mut none)
            .map(|(((r, axis, profile), equations), sections)| write::Route {
                name: &r.name,
                start: r.start,
                equations,
                axis,
                profile,
                banking: &[],
                sections,
            })
            .collect();
        let n = write(&mut out, ["2026-01-01", "00:00:00"], &tins.iter().map(|t| (t.0, &t.1)).collect::<Vec<_>>(), &mut routes).unwrap();
        (n, String::from_utf8(out).unwrap())
    };
    let (n, first) = text(&good, &tins);
    let y = read(first.as_bytes()).unwrap();
    assert_eq!(y.alignments.len(), 8);
    assert_eq!(n, tins.iter().map(|t| t.1.triangle_count()).sum::<usize>() + y.alignments.iter().map(|a| a.elements.len()).sum::<usize>());
    let back = y.routes();
    // aynı güzergâhın iki kırmızı çizgisi iki güzergâh olarak yazılır
    assert_eq!(back.len(), 8);
    for ((r, a, p), b) in good.iter().zip(&back) {
        assert_eq!((&r.name, r.start, &r.equations, &b.obstacle, &b.remarks[..]), (&b.name, b.start, &b.equations, &None, &[][..]));
        let (a2, p2) = (axis(b), grade(b));
        assert!((a.length - a2.length).abs() < 1e-6);
        for k in 0..=500 {
            let s = a.length * k as f64 / 500.0;
            let (u, v) = (a.at(s), a2.at(s.min(a2.length)));
            assert!((u.p[0] - v.p[0]).hypot(u.p[1] - v.p[1]) < 1e-6, "{} {s}", r.name);
            assert!((p.z(s) - p2.z(s)).abs() < 1e-6, "{} {s}", r.name);
        }
    }
    let tins2: Vec<(&str, TinModel)> = y.surfaces.iter().map(|s| (&s.name[..], tin(&surface_document(s)))).collect();
    for ((_, a), (_, b)) in tins.iter().zip(&tins2) {
        assert_eq!(a.triangle_count(), b.triangle_count());
        for k in 0..a.triangle_count() {
            let at = |t: &TinModel| {
                let mut p = t.corners(k).map(|v| t.world(v));
                p.sort_by(|a, b| a.partial_cmp(b).unwrap());
                p
            };
            assert!(at(a).iter().flatten().zip(at(b).iter().flatten()).all(|(p, q)| (p - q).abs() < 1e-4));
        }
    }
}
fn surface_document(s: &pegax_landxml::Surface) -> Document {
    LandXml { surfaces: vec![s.clone()], unit: ("meter".into(), 1.0), ..Default::default() }.document()
}
fn tin(d: &Document) -> TinModel {
    tessellate(d, Default::default()).tin.unwrap()
}

#[test]
fn document_layers_and_notes() {
    let d = sample().document();
    let notes: Vec<_> = d.notes.iter().map(|n| (n.code, n.args.join("|"))).collect();
    assert_eq!(
        notes,
        [
            ("landxmlFaces", "Arazi & \"halihazır\"|1".to_owned()),
            ("landxmlPlace", "2".to_owned()),
            ("landxmlSkipped", "CrossSect angleSkew, CrossSectPnt Slope Distance, Survey".to_owned())
        ]
    );
    let drawing = tessellate(&d, Default::default());
    let count = |name: &str| drawing.layers.iter().find(|l| l.name == name).map(|l| l.count);
    assert_eq!(count("Proje"), Some(12));
    assert_eq!(count("PARSEL"), Some(2));
    assert_eq!(count("SEV_USTU"), Some(1));
    assert_eq!(count("NOKTA"), Some(6));
    assert_eq!(drawing.tin.unwrap().triangle_count(), 1734 + 12 + 1);
}

/// Bütün uzunluklar metreye çevrilir.
#[test]
fn units() {
    for (unit, k) in [("USSurveyFoot", 1200.0 / 3937.0), ("foot", 0.3048), ("millimeter", 0.001), ("kilometer", 1000.0), ("meter", 1.0)] {
        let kind = if unit.contains("oot") { "Imperial" } else { "Metric" };
        // birim dosyanın sonunda da olabilir
        let x = xml(&format!("<CgPoints><CgPoint name=\"1\">100 200 30</CgPoint></CgPoints>{}<Alignments><Alignment name=\"a\" staStart=\"1000\"><CoordGeom><Curve radius=\"50\" rot=\"cw\"><Start>0 0</Start><Center>0 50</Center><End>50 50</End></Curve></CoordGeom><StaEquation staInternal=\"1020\" staBack=\"1020\" staAhead=\"3000\"/></Alignment></Alignments><Units><{kind} linearUnit=\"{unit}\"/></Units>",
            surface("<Pnts><P id=\"1\">0 0 10</P><P id=\"2\">0 10 10</P><P id=\"3\">10 0 10</P></Pnts><Faces><F>1 2 3</F></Faces>")));
        let q = x.alignments[0].equations[0];
        assert_eq!((q.at, q.back, q.ahead), (1020.0 * k, Some(1020.0 * k), 3000.0 * k), "{unit}");
        assert_eq!(x.points[0].p, [200.0 * k, 100.0 * k, 30.0 * k], "{unit}");
        assert_eq!(x.surfaces[0].points[1], [10.0 * k, 0.0, 10.0 * k]);
        assert_eq!(x.alignments[0].start, 1000.0 * k);
        assert!(matches!(x.alignments[0].elements[0], Element::Curve { r: Some(r), .. } if r == 50.0 * k));
        assert_eq!(x.document().notes.iter().any(|n| n.code == "landxmlUnit"), k != 1.0);
    }
}

/// Yönü yazılmayan yay kısa olanıdır; boyu sıfır yay daire olmaz; dörtgen yüz iki üçgendir; `pntRef` sonra tanımlanabilir.
#[test]
fn field_spellings() {
    let x = xml(&(surface("<Pnts><P id=\"a\">0 0 1</P><P id=\"b\">0 10 1</P><P id=\"c\">10 10 1</P><P id=\"d\">10 0 2</P></Pnts><Faces><F>a b c d</F><F i=\"1\">a b c</F></Faces>")
        + "<PlanFeatures><PlanFeature name=\"p\"><CoordGeom><Line><Start pntRef=\"2\"/><End pntRef=\"3\"/></Line></CoordGeom></PlanFeature></PlanFeatures>\
           <!-- <CgPoint>9 9</CgPoint> --><CgPoints><CgPoint name=\"2\">1 2 3</CgPoint><CgPoint name=\"3\"><![CDATA[4 5 6]]></CgPoint></CgPoints>"));
    assert_eq!(x.surfaces[0].faces, [[0, 1, 2, 3]]);
    assert_eq!(tessellate(&x.document(), Default::default()).tin.unwrap().triangle_count(), 2);
    assert_eq!(x.points.len(), 2);
    assert_eq!(x.shapes[0].elements, [Element::Line([[2.0, 1.0, 3.0], [5.0, 4.0, 6.0]])]);

    let arc = |rot: &str| {
        let x = xml(&format!("<Alignments><Alignment name=\"a\"><CoordGeom><Line><Start>0 0</Start><End>0 100</End></Line><Curve{rot} radius=\"0\"><Start>0 100</Start><Center>0 100</Center><End>0 100</End></Curve><Curve{rot} radius=\"50\"><Start>0 100</Start><Center>50 100</Center><End>50 150</End></Curve></CoordGeom></Alignment></Alignments>"));
        x.routes().remove(0)
    };
    let r = arc("");
    assert_eq!(r.obstacle, None);
    let a = axis(&r);
    assert!((a.length - (100.0 + 25.0 * std::f64::consts::PI)).abs() < 1e-6, "{}", a.length);
    assert_eq!((a.curves.len(), a.curves[0].dir), (1, 1.0));
}

/// Windows-1252 ve BOM'lu UTF-8/UTF-16 dosyada adlar doğru okunur.
#[test]
fn encodings() {
    let text = |e: &str| {
        format!("<?xml version=\"1.0\" encoding=\"{e}\"?><LandXML><CgPoints><CgPoint name=\"Şev\">1 2 3</CgPoint></CgPoints></LandXML>")
    };
    let mut wide = vec![0xFF, 0xFE];
    wide.extend(text("UTF-16").encode_utf16().flat_map(u16::to_le_bytes));
    let turkish = encoding_rs::WINDOWS_1254.encode(&text("windows-1254")).0.into_owned();
    for b in [text("UTF-8").into_bytes(), [b"\xEF\xBB\xBF", text("UTF-8").as_bytes()].concat(), turkish, wide] {
        let x = read(&b).unwrap();
        assert_eq!((&x.points[0].name[..], x.points[0].p), ("Şev", [2.0, 1.0, 3.0]));
    }
}

/// Kesik, bozuk ve yabancı dosya adlandırılmış hata verir; örneğin hiçbir kesiği çökmez.
#[test]
fn damaged_files() {
    assert!(matches!(read(b"<html></html>"), Err(Error::NotLandXml)));
    assert!(matches!(read(b"<LandXML><!bozuk></LandXML>"), Err(Error::Corrupt(..))));
    let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik.xml")).unwrap();
    for k in (0..b.len() - 20).step_by(997) {
        assert!(read(&b[..k]).is_err(), "{k}");
    }
    // yüzey dışı sayı ve olmayan nokta atlanır
    let x = xml(&surface("<Pnts><P id=\"1\">0 0 x</P><P id=\"2\">0 1 1</P></Pnts><Faces><F>1 2 4294967295</F><F>-1 2 3</F></Faces>"));
    assert_eq!(x.surfaces[0].faces.len(), 0);
}
