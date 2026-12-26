//! Defterin hesabı: bilinen koordinatlardan üretilen ölçüler geri bulunur. Üretim burada bağımsız yapılır: yatayda
//! semt ve uzaklık, düşeyde küre üzerinde kapalı formül; aletin kolimasyon ve sıfır hatası da eklenir.

use pegax_survey::solve::{solve, Kind, Measure, Settings};
use pegax_survey::{azimuth, book, distance, traverse, wrap, Angle, EARTH, GON, P2};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

type P3 = (&'static str, f64, f64, f64);
const REAL: [P3; 8] = [
    ("A", 465000.0, 4204000.0, 100.0),
    ("B", 465310.5, 4204120.25, 112.5),
    ("P1", 465140.0, 4203810.0, 95.0),
    ("P2", 465330.0, 4203700.0, 90.25),
    ("P3", 465520.0, 4203850.0, 105.0),
    ("C", 465700.0, 4204010.0, 110.0),
    ("E", 465905.0, 4204220.0, 130.0),
    ("d1", 465200.0, 4203750.0, 91.5),
];
fn real(n: &str) -> P3 {
    *REAL.iter().find(|p| p.0 == n).unwrap()
}
fn flat(n: &str) -> P2 {
    let p = real(n);
    [p.1, p.2]
}
fn known(n: &str) -> String {
    let p = real(n);
    format!("K {} {} {} {}\n", p.0, p.1, p.2, p.3)
}
/// Eğik uzaklık ve başucu açısı: gözlem noktası ve hedef, yarıçapı R olan küre üzerinde; kırılma yok.
fn slant(h: f64, z1: f64, z2: f64) -> (f64, f64) {
    // düzlemdeki yatay uzaklık h; hedefin düşeyi eğrilik kadar alçalmış görünür
    let up = z2 - z1 - h * h / (2.0 * EARTH);
    let s = (h * h + up * up).sqrt();
    (s, (up / s).acos())
}
/// İki yarım silsile; `turn`: dairenin sıfırının semti.
fn station(out: &mut String, at: &str, i: f64, turn: f64, targets: &[&str]) {
    writeln!(out, "D {at} {i}").unwrap();
    let (collimation, index) = (0.0021 * GON, -0.0034 * GON);
    for to in targets {
        let t = 1.3 + to.len() as f64 / 10.0;
        let (a, b) = (real(at), real(to));
        let (s, v) = slant(distance(flat(at), flat(to)), a.3 + i, b.3 + t);
        let hz = azimuth(flat(at), flat(to)) - turn;
        for (hz, v) in [(hz - collimation, v + index), (hz + PI + collimation, TAU - v + index)] {
            writeln!(out, "{to} {:.9} {:.9} {s:.9} {t} kod", hz.rem_euclid(TAU) / GON, v / GON).unwrap();
        }
    }
}
fn settings() -> Settings {
    Settings { refraction: 0.0, ..Settings::default() }
}
fn check(text: &str, s: &Settings, missing: &[&str]) -> pegax_survey::Solution {
    let b = book::parse(text, s.angle);
    assert!(b.bad.is_empty(), "{:?}", b.bad);
    let r = solve(&b, s).unwrap();
    assert_eq!(r.missing, missing);
    for p in &r.points {
        let q = real(&p.name);
        assert!((p.at[0] - q.1).abs() < 1e-5 && (p.at[1] - q.2).abs() < 1e-5, "{p:?}");
        assert!((p.z.unwrap() - q.3).abs() < 1e-5, "{p:?}");
    }
    r
}

#[test]
fn network_with_details_is_exact() {
    let mut t = known("A") + &known("B");
    station(&mut t, "A", 1.55, 0.7, &["B", "P1"]);
    station(&mut t, "P1", 1.6, 2.0, &["A", "B", "P2", "d1"]);
    station(&mut t, "P2", 1.4, 5.0, &["P1", "P3"]);
    let r = check(&t, &settings(), &[]);
    let kind = |n: &str| r.points.iter().find(|p| p.name == n).unwrap().kind;
    assert_eq!((kind("A"), kind("P2"), kind("P3"), kind("d1")), (Kind::Known, Kind::Adjusted, Kind::Detail, Kind::Detail));
    // aletin hataları iki yarım silsileden bulunur, cc
    for c in &r.checks {
        assert!((c.collimation.unwrap() - 21.0).abs() < 1e-2 && (c.index.unwrap() + 34.0).abs() < 1e-2, "{c:?}");
    }
    assert!(r.residuals.iter().all(|r| !r.out));
}

/// Yönlendirilmemiş geçki: yalnız iki ucunun koordinatı bilinir.
#[test]
fn route_between_two_points_without_sights() {
    let mut t = known("A") + &known("C");
    station(&mut t, "P1", 1.6, 2.0, &["A", "P2"]);
    station(&mut t, "P2", 1.5, 1.0, &["P1", "P3"]);
    station(&mut t, "P3", 1.4, 3.0, &["P2", "C"]);
    check(&t, &settings(), &[]);
}

/// Serbest istasyon, geriden ve önden kestirme.
#[test]
fn free_station_and_intersections() {
    let mut t = known("A") + &known("B");
    station(&mut t, "P2", 1.6, 2.0, &["A", "B", "d1"]);
    check(&t, &settings(), &[]);
    // yalnız doğrultu
    let only = |at: &str, turn: f64, to: &[&str]| {
        to.iter().fold(format!("D {at}\n"), |s, n| s + &format!("{n} {:.9}\n", (azimuth(flat(at), flat(n)) - turn).rem_euclid(TAU) / GON))
    };
    let text = known("A") + &known("B") + &known("C") + &only("P2", 1.0, &["A", "B", "C", "d1"]) + &only("A", 4.0, &["B", "d1"]);
    let r = solve(&book::parse(&text, Angle::Gon), &settings()).unwrap();
    assert_eq!(r.missing, [""; 0]);
    for p in &r.points {
        assert!(distance(p.at, flat(&p.name)) < 1e-4, "{p:?}");
    }
    // bilinen noktaya bağlanmayan ölçü
    let far = known("A") + &only("P2", 1.0, &["d1"]);
    assert_eq!(solve(&book::parse(&far, Angle::Gon), &settings()).unwrap().missing, ["P2", "d1"]);
}

/// Bir uzaklıktaki 25 cm'lik hata: τ sınaması o ölçüyü gösterir.
#[test]
fn blunder_is_found() {
    let mut t = known("A") + &known("B") + &known("C") + &known("E");
    station(&mut t, "A", 1.55, 0.7, &["B", "P1", "P2"]);
    station(&mut t, "P1", 1.6, 2.0, &["A", "B", "P2", "P3"]);
    station(&mut t, "P2", 1.4, 5.0, &["A", "P1", "P3", "B"]);
    station(&mut t, "P3", 1.4, 4.0, &["P1", "P2", "C", "E", "B"]);
    station(&mut t, "C", 1.4, 4.4, &["P3", "E"]);
    let s = settings();
    let mut b = book::parse(&t, s.angle);
    b.stations[2].shots.iter_mut().filter(|x| x.to == "P3").for_each(|x| x.dist = x.dist.map(|d| d + 0.25));
    let r = solve(&b, &s).unwrap();
    let worst = r
        .residuals
        .iter()
        .filter(|r| r.kind != Measure::Height)
        .max_by(|a, b| a.tau.unwrap_or(0.0).total_cmp(&b.tau.unwrap_or(0.0)))
        .unwrap();
    assert!(worst.out && worst.kind == Measure::Distance && (&worst.from[..], &worst.to[..]) == ("P2", "P3"), "{worst:?}");
}

#[test]
fn classic_traverse_and_its_limits() {
    let mut t = ["A", "B", "C", "E"].map(known).concat();
    // B'ye bakarak A'dan C'ye; C'de E'ye bakılır
    station(&mut t, "A", 1.55, 0.7, &["B", "P1"]);
    station(&mut t, "P1", 1.6, 2.0, &["A", "P2"]);
    station(&mut t, "P2", 1.4, 5.0, &["P1", "P3"]);
    station(&mut t, "P3", 1.4, 4.0, &["P2", "C"]);
    station(&mut t, "C", 1.4, 4.4, &["P3", "E"]);
    let s = Settings { route: "A P1 P2 P3 C".into(), back: "B".into(), ahead: "E".into(), ..settings() };
    let mut b = book::parse(&t, s.angle);
    let run = |b: &pegax_survey::Book| traverse::solve(&pegax_survey::solve::reduce(b, &s), &s);
    let r = run(&b).unwrap();
    for l in &r.legs {
        let q = real(&l.name);
        assert!((l.at[0] - q.1).abs() < 1e-5 && (l.at[1] - q.2).abs() < 1e-5 && (l.z.unwrap() - q.3).abs() < 1e-5, "{l:?}");
    }
    // sınırlar: 1,5ᶜ·√5 = 335,41 cc; 0,05 + 0,04·√4; S = |AC| = 0,70007 km
    let (a, q, l, h) = (r.angle.unwrap(), r.across.unwrap(), r.along.unwrap(), r.height.unwrap());
    assert!((a.limit - 335.410).abs() < 1e-3 && a.value.abs() < 1e-2 && a.ok);
    assert!((q.limit - (0.05 + 0.15 * 0.700_071_f64.sqrt())).abs() < 1e-6 && (l.limit - 0.13).abs() < 1e-12);
    assert!((h.limit - 0.05 * r.length / 1000.0).abs() < 1e-12);

    // P2'deki kırılma açısına 400 cc: kapanma −400 cc, sınır aşılır
    let off = |b: &mut pegax_survey::Book, d: f64| {
        b.stations[2].shots.iter_mut().filter(|x| x.to == "P3").for_each(|x| x.hz = x.hz.map(|h| h + d))
    };
    off(&mut b, 0.04 * GON);
    let r = run(&b).unwrap();
    assert!((r.angle.unwrap().value + 400.0).abs() < 1e-2 && !r.angle.unwrap().ok);
    off(&mut b, -0.04 * GON);
    // geçki yönünde uzatılan kenarlar: hata neredeyse tümüyle boyuna; kapanma vektörü Σ(−δᵢ·birim) olmalı
    for x in b.stations.iter_mut().flat_map(|s| &mut s.shots) {
        x.dist = x.dist.map(|d| d * 1.0005);
    }
    let r = run(&b).unwrap();
    let [fy, fx] = r.closing.unwrap();
    let (a, c) = (flat("A"), flat("C"));
    assert!((fy + 0.0005 * (c[0] - a[0])).abs() < 1e-5 && (fx + 0.0005 * (c[1] - a[1])).abs() < 1e-5, "{fy} {fx}");
    assert!((r.along.unwrap().value + 0.0005 * distance(a, c)).abs() < 1e-5 && r.across.unwrap().value.abs() < 1e-5);
    assert_eq!(r.legs[4].at, c);
    // kapanma, kenar uzunluğuyla orantılı dağılır: P2'ye kadar uzayan yol − kapanmanın payı
    let route = ["A", "P1", "P2", "P3", "C"].map(flat);
    let sides: Vec<f64> = route.windows(2).map(|w| distance(w[0], w[1])).collect();
    let part = (sides[0] + sides[1]) / sides.iter().sum::<f64>();
    for k in 0..2 {
        let want = route[2][k] + 0.0005 * (route[2][k] - a[k]) - 0.0005 * (c[k] - a[k]) * part;
        assert!((r.legs[2].at[k] - want).abs() < 1e-5);
    }

    // eksikler
    let fault = |route: &str, back: &str| {
        let s = Settings { route: route.into(), back: back.into(), ..s.clone() };
        traverse::solve(&pegax_survey::solve::reduce(&b, &s), &s).unwrap_err()
    };
    use traverse::Fault::*;
    assert_eq!(fault("A", "B"), Short);
    assert_eq!(fault("A P1", "yok"), Start("yok".into()));
    assert_eq!(fault("A P2 P3", "B"), Angle("A".into()));
}

/// Defterin yazılıp okunması ve bozuk satırlar.
#[test]
fn book_round_trips() {
    for angle in [Angle::Gon, Angle::Degree] {
        let text = "K A 1.5 2.5 -\nK H - - 101.25\nD A 1.55\nP1 10.5 90.25 100.125 1.5 yol kenarı\nP2 20 - 50\nN A P1 -1.25 0.4\n";
        let b = book::parse(text, angle);
        assert_eq!((b.bad.len(), b.known.len(), b.stations[0].shots.len(), b.levels.len()), (0, 2, 2, 1));
        let again = book::parse(&book::write(&b, angle), angle);
        assert!((again.stations[0].shots[0].hz.unwrap() - b.stations[0].shots[0].hz.unwrap()).abs() < 1e-9);
        assert_eq!((again.known, again.levels, &again.stations[0].shots[0].code), (b.known, b.levels, &b.stations[0].shots[0].code));
    }
    let b = book::parse("P1 1 2 3\nD A 1,5\n# not\nP1 x 2 3\nK A 1\nP1 45-30-36 90 10 1,4\nA 1 2 3\n", Angle::Degree);
    assert_eq!((b.bad, b.stations[0].instrument), (vec![1, 4, 5, 7], Some(1.5)));
    assert!((b.stations[0].shots[0].hz.unwrap().to_degrees() - 45.51).abs() < 1e-12);
    assert!(wrap(3.0 * PI) > 3.0);
}
