//! En kesit, dever ve boru ağı. Örnekteki kesitlerin noktaları, güzergâhın Python'da eğrilikten integralle bulunan yerindeki
//! arazi kotunu taşır: Rust kesiti yanlış yere, açıya ya da yöne koyarsa kot tutmaz.

use pegax_landxml::{read, Banking, LandXml, Remark, Size};
use pegax_model::document::Kind;
use pegax_model::Document;

const E0: f64 = 465_000.0;
const N0: f64 = 4_204_000.0;

fn sample() -> LandXml {
    read(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik.xml")).unwrap()).unwrap()
}
/// `sentetik_landxml.py`'deki `ground`.
fn ground(x: f64, y: f64) -> f64 {
    let (x, y) = (x - E0, y - N0);
    812.0 + 0.02 * x - 0.01 * y + 3.0 * (x / 70.0).sin() * (y / 55.0).cos()
}
/// Katmandaki 3B çizgilerin köşeleri (kabarıklıksız).
fn lines(d: &Document, layer: &str) -> Vec<Vec<[f64; 3]>> {
    let on = d.entities.iter().filter(|e| d.name(e.layer()) == Some(layer) && e.kind() != Kind::Point && e.kind() != Kind::Text);
    on.map(|e| e.f().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()).collect()
}
fn texts(d: &Document, layer: &str) -> Vec<String> {
    let on = d.entities.iter().filter(|e| d.name(e.layer()) == Some(layer) && e.kind() == Kind::Text);
    on.map(|e| e.str(0).unwrap_or_default().to_owned()).collect()
}

#[test]
fn sections_stand_on_the_ground() {
    let d = sample().document();
    // boşluklu arazi iki çizgidir; çarpık ve "eğim uzaklık" yazılan kesit çizilmez; tek tek yazılan noktalar birleşir
    for (layer, count, points) in [("Ana yol_KESIT", 10, 30), ("Ana yol_KESIT_TASARIM", 5, 10), ("Dönüş rampası_KESIT", 2, 6)] {
        let l = lines(&d, layer);
        assert_eq!((l.len(), l.iter().flatten().count()), (count, points), "{layer}");
        for p in l.iter().flatten() {
            assert!((p[2] - ground(p[0], p[1])).abs() < 1e-6, "{layer} {p:?} {}", ground(p[0], p[1]));
        }
    }
    // şerit yolun sağında: ilk kesit 8° doğrultulu aliymanın başında
    let lane = &lines(&d, "Ana yol_KESIT_TASARIM")[0];
    let u = (8f64.to_radians().cos(), 8f64.to_radians().sin());
    assert!((lane[0][0] - (E0 + 40.0)).abs() < 1e-9 && (lane[1][0] - lane[0][0] - 3.5 * u.1).abs() < 1e-9);
    assert!((lane[1][1] - lane[0][1] + 3.5 * u.0).abs() < 1e-9);
}

/// Dosyadaki tam dever, olduğu yerdeki daireye geçer; ötekiler önerilir.
#[test]
fn banking_reaches_the_curves() {
    let x = sample();
    let all = x.routes();
    let e = |name: &str| -> Vec<_> { all.iter().find(|r| r.name == name).unwrap().pis.iter().map(|p| (p.e, p.e2)).collect() };
    // −4,25: işareti anlam taşımaz; 0,07: ondalık yazım
    assert_eq!(e("Ana yol"), [None, Some(5.5), Some(4.25), None, None, Some(7.0), None].map(|e| (e, None)));
    let unplaced = Remark::SuperelevationUnplaced { count: 1 };
    assert_eq!(all[0].remarks, [Remark::Superelevation, unplaced]);
    // üç daireli zincir üç some noktasına bölünür: 6 | 6 → 8 | 8 → 4
    assert_eq!(e("Kavşak kolu"), [(None, None), (Some(6.0), None), (Some(6.0), Some(8.0)), (Some(8.0), Some(4.0)), (None, None)]);
    assert!(e("Yumurta").iter().all(|e| *e == (None, None)));
}

/// Borular bacaların arasında, uçları akar kotunda; yazısında ölçüsü, boyu ve eğimi.
#[test]
fn pipes_run_between_manholes() {
    let x = sample();
    assert_eq!(x.networks[0].pipes[1].size, Size::Box(1.2, 0.8));
    assert_eq!(x.networks[1].pipes[0].size, Size::Circle(0.11));
    let d = x.document();
    let (px, py) = (E0 + 500.0, N0 + 300.0);
    let l = lines(&d, "yağmur suyu_BORU");
    assert_eq!(l.len(), 3);
    assert_eq!(l[0], [[px, py, 810.0], [px + 40.0, py + 30.0, 809.75]]);
    assert_eq!(l[1], [[px + 40.0, py + 30.0, 809.7], [px + 40.0, py + 80.0, 809.2]]);
    // P3: B3'ten B1'e, B1'deki akar kotu yazılmamış: kotsuz yay
    let t = texts(&d, "yağmur suyu_BORU_YAZI");
    // 40-30-50 üçgeni; 0,25 / 50 ve 0,5 / 50
    assert_eq!(t[..2], ["Ø300 L=50.00 %0.50", "1200×800 L=50.00 %1.00"]);
    assert!(t[2].starts_with("Ø400 L=") && !t[2].contains('%'), "{}", t[2]);
    assert_eq!(texts(&d, "içme_BORU_YAZI"), ["Ø110 L=10.00"]);
    assert_eq!(texts(&d, "yağmur suyu_BACA_ADI"), ["B1", "B2", "B3", "B4"]);
    // kapak kotu; yeri adla gösterilen baca
    let p: Vec<_> = d.entities.iter().filter(|e| e.kind() == Kind::Point && d.name(e.layer()) == Some("yağmur suyu_BACA")).collect();
    assert_eq!([p[0].f()[2], p[3].f()[0], p[3].f()[2]], [812.5, E0 + 60.0, 811.0]);
}

/// Yarım daire boru: ara nokta kirişe göre hangi yandaysa yay oradan geçer.
#[test]
fn curved_pipe_passes_its_middle_point() {
    for side in [1.0, -1.0] {
        let text = format!(
            "<LandXML version=\"1.2\"><Units><Imperial linearUnit=\"foot\"/></Units><PipeNetworks><PipeNetwork name=\"n\"><Structs>\
             <Struct name=\"a\"><Center>0 0</Center><Invert elev=\"30\" refPipe=\"1\"/></Struct><Struct name=\"b\"><Center>0 100</Center>\
             <Invert elev=\"20\" refPipe=\"1\"/></Struct></Structs><Pipes><Pipe name=\"1\" refStart=\"a\" refEnd=\"b\">\
             <CircPipe diameter=\"12\"/><Center>{} 50</Center></Pipe></Pipes></PipeNetwork></PipeNetworks></LandXML>",
            50.0 * side
        );
        let x = read(text.as_bytes()).unwrap();
        let d = x.document();
        let l = &lines(&d, "n_BORU")[0];
        let r = 50.0 * 0.3048;
        assert!(l.len() > 8);
        for p in l {
            assert!(((p[0] - r).hypot(p[1]) - r).abs() < 1e-9 && p[1] * side >= -1e-9, "{side} {p:?}");
        }
        // çapın birimi yazılmamış: çevrilmez. Yay boyu π·r, düşüm 10 ft
        let want = format!("Ø12? L={:.2} %{:.2}", std::f64::consts::PI * r, 10.0 / (std::f64::consts::PI * 50.0) * 100.0);
        assert_eq!(texts(&d, "n_BORU_YAZI"), [want]);
    }
}

/// Kesit, dever ve boru uzunlukları da metreye çevrilir.
#[test]
fn units_of_the_new_sections() {
    let x = read(
        b"<LandXML version='1.2'><Alignments><Alignment name='a' staStart='100'><CoordGeom><Line><Start>0 0</Start><End>0 1000</End></Line></CoordGeom>\
        <CrossSects><CrossSect sta='200'><CrossSectSurf name='z'><PntList2D>-10 5 10 6</PntList2D></CrossSectSurf></CrossSect></CrossSects>\
        <Superelevation><FullSuperSta>300</FullSuperSta><FullSuperelev>6</FullSuperelev><RunoffSta>400</RunoffSta></Superelevation></Alignment></Alignments>\
        <PipeNetworks><PipeNetwork name='n'><Structs><Struct name='s' elevRim='50' elevSump='40'><Center>10 20</Center><Invert elev='41' refPipe='p'/></Struct>\
        </Structs></PipeNetwork></PipeNetworks><Units><Imperial linearUnit='foot' diameterUnit='inch'/></Units></LandXML>",
    )
    .unwrap();
    let k = 0.3048;
    let a = &x.alignments[0];
    assert_eq!((a.sections[0].s, &a.sections[0].lines[0][..]), (200.0 * k, &[[-10.0 * k, 5.0 * k], [10.0 * k, 6.0 * k]][..]));
    assert_eq!(a.banking, [Banking { from: 300.0 * k, to: Some(400.0 * k), e: 6.0 }]);
    let s = &x.networks[0].structures[0];
    assert_eq!((s.p, s.sump, s.inverts[0].1), (Some([20.0 * k, 10.0 * k, 50.0 * k]), Some(40.0 * k), 41.0 * k));
    // doğuya giden yolun sağı güneydir
    let d = x.document();
    assert_eq!(lines(&d, "a_KESIT"), [[[100.0 * k, 10.0 * k, 5.0 * k], [100.0 * k, -10.0 * k, 6.0 * k]]]);
}
