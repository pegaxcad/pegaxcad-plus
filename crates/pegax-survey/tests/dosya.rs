//! Nokta listeleri ve alet dosyaları. Leica örnekleri "GSI Online", Nikon örneği "Nivo Series Instruction Manual"
//! kılavuzlarındandır.

use pegax_survey::points::{average, degrees, outliers, read, sniff, write, Column::*, Format, Separator};
use pegax_survey::solve::{solve, Settings};
use pegax_survey::{gsi, transform, Angle};

fn sample(name: &str) -> String {
    let path = format!("{}/../../testdata/olcu/{name}", env!("CARGO_MANIFEST_DIR"));
    pegax_survey::decode(&std::fs::read(path).unwrap())
}

#[test]
fn layouts_are_guessed() {
    use Separator::*;
    for (text, separator, columns, skip) in [
        ("P1 465000.12 4204000.5 101.2 yol\nP2 465001 4204001 102 ağaç dibi\n", Space, vec![Name, East, North, Z, Code], 0),
        ("1,4204000.5,465000.12,101.2,yol\n2,4204001,465001,,\n", Comma, vec![Name, North, East, Z, Code], 0),
        ("1;465000,12;4204000,5;101,2\n", Semicolon, vec![Name, East, North, Z], 0),
        ("Nokta No;Yukarı (X);Sağa (Y);Kot;Açıklama\n1;4204000,5;465000,12;101,2;yol\n", Semicolon, vec![Name, North, East, Z, Code], 1),
        ("No;Y;X;Kot;Kod;Açıklama\n1;465000,12;4204000,5;101,2;AG;ince\n", Semicolon, vec![Name, East, North, Z, Code, Note], 1),
        ("465000.12\t4204000.5\t101.2\n", Tab, vec![East, North, Z], 0),
        ("Ad,Enlem,Boylam,Ellipsoidal Height\nG1,39.5,32.25,1000.1\n", Comma, vec![Name, Lat, Lon, Height], 1),
        ("G1;39°30'0.5\";32°15'0\";1000.1\n", Semicolon, vec![Name, Lat, Lon, Height], 0),
    ] {
        let f = sniff(text);
        assert_eq!((f.separator, &f.columns, f.skip), (separator, &columns, skip), "{text}");
        let l = read(text, &f);
        assert!(l.bad.is_empty() && !l.points.is_empty(), "{l:?}");
        if !l.points[0].geographic {
            assert_eq!(l.points[0].at, [465000.12, 4204000.5]);
        } else {
            assert!((l.points[0].at[0] - 39.5).abs() < 2e-4 && l.points[0].at[1] == 32.25 && l.points[0].ellipsoidal);
        }
        // yazılan geri okunur
        let back = read(&write(&l.points, &Format { skip: 0, ..f.clone() }, |p| (p.at, p.z)), &Format { skip: 0, ..f });
        assert_eq!(back.points.len(), l.points.len());
        assert!(back.points.iter().zip(&l.points).all(|(a, b)| a.name == b.name && (a.at[0] - b.at[0]).abs() < 1e-3 && a.z == b.z));
    }
    // yazının ne olduğu bilinmese de çökmez
    for text in ["", "a", "a b", "1 2", ";;;\n;;", "\"", "x\n\n1 2 3\n"] {
        read(text, &sniff(text));
    }
}

#[test]
fn bad_rows_and_repeats_are_reported() {
    let text = "# açıklama\nA 1 2 3 kod iki\nB 1 x 3\nA 1.03 2.04 3.05\nC 5 6 -\n 7 8\nD nan 5 6\n";
    let l = read(text, &Format::default());
    assert_eq!((l.bad, l.points.len(), &l.points[0].code[..], l.points[2].z), (vec![3, 6, 7], 3, "kod iki", None));
    let (p, r) = average(&l.points);
    assert_eq!((p.len(), r.len(), r[0].count, &r[0].name[..]), (2, 1, 2, "A"));
    assert!(
        (p[0].at[0] - 1.015).abs() < 1e-12
            && (p[0].z.unwrap() - 3.025).abs() < 1e-12
            && (r[0].spread - 0.05).abs() < 1e-12
            && (r[0].dz - 0.05).abs() < 1e-12
    );
    assert_eq!(
        (degrees("40-30-36"), degrees("-0.5"), degrees("32°15'E"), degrees("32.5 S"), degrees("10-70"), degrees("abc")),
        (Some(40.51), Some(-0.5), Some(32.25), Some(-32.5), None, None)
    );
}

#[test]
fn gsi_of_the_manual() {
    // GSI-8 koordinat, mm
    let r = gsi::read("110001+0000A110 81..00+00005387 82..00-00000992\n110002+0000A111 81..00+00007586 82..00-00003031\n").unwrap();
    assert_eq!((r.points.len(), &r.points[0].name[..], r.points[0].at), (2, "A110", [5.387, -0.992]));
    // GSI-16 açılar, gon
    let r = gsi::read("*110001+000000000PNC0055 21.002+0000000013384650 22.002+0000000005371500\n").unwrap();
    let s = &r.book.stations[0].shots[0];
    assert_eq!(&s.to[..], "PNC0055");
    assert!((s.hz.unwrap() / pegax_survey::GON - 133.84650).abs() < 1e-10 && (s.v.unwrap() / pegax_survey::GON - 53.715).abs() < 1e-10);
    // birimler: derece (ondalık, altmışlık), ayak, 0,1 mm
    let r = gsi::read("110001+0000000A 88....+00000000 84..10+00000000 85..10+00000000\n110002+00000001 21.104+12130305 22.103+09000000 31...6+00123456 87..11+00001000\n").unwrap();
    let s = &r.book.stations[0].shots[0];
    assert_eq!((r.angle, r.book.known.len(), s.dist), (Angle::Degree, 0, Some(12.3456)));
    assert!(
        (s.hz.unwrap().to_degrees() - (121.0 + 30.0 / 60.0 + 30.5 / 3600.0)).abs() < 1e-10 && (s.target.unwrap() - 0.3048).abs() < 1e-12
    );
    assert!(gsi::read("P1 1 2 3\n").is_none() && gsi::read("").is_none());
}

/// `testdata/olcu/poligon.gsi`: durulan noktalar, iki yarım silsile, detay ve kod.
#[test]
fn gsi_file_is_solved() {
    let r = gsi::read(&sample("poligon.gsi")).unwrap();
    assert!(r.book.bad.is_empty() && r.angle == Angle::Gon);
    assert_eq!(
        r.book.stations.iter().map(|s| (&s.name[..], s.shots.len())).collect::<Vec<_>>(),
        [("A", 4), ("P1", 6), ("P2", 5), ("P3", 4), ("C", 4)]
    );
    let text = "K B 465310.5 4204120.25 112.5\nK E 465905 4204220 130\n".to_owned() + &pegax_survey::book::write(&r.book, r.angle);
    let s = solve(&pegax_survey::book::parse(&text, r.angle), &Settings::default()).unwrap();
    // dosya 0,0001 gon ve 1 mm'ye yuvarlıdır
    for (n, e, k, z) in [
        ("P1", 465140.0, 4203810.0, 95.0),
        ("P2", 465330.0, 4203700.0, 90.25),
        ("P3", 465520.0, 4203850.0, 105.0),
        ("d1", 465200.0, 4203750.0, 91.5),
    ] {
        let p = s.points.iter().find(|p| p.name == n).unwrap();
        assert!((p.at[0] - e).abs() < 3e-3 && (p.at[1] - k).abs() < 3e-3 && (p.z.unwrap() - z).abs() < 5e-3, "{p:?}");
    }
    assert_eq!(s.points.iter().find(|p| p.name == "d1").unwrap().code, "AGAC");
    assert!(s.plan.unwrap().dof >= 3 && s.residuals.iter().all(|r| !r.out));
}

/// Kılavuzdaki SDR2x örneğinin ölçülerinden, aletin yazdığı koordinatlar çıkar; SDR33 aynı kayıtların geniş biçimidir.
#[test]
fn sdr_of_the_manual() {
    for (wide, version) in [(false, "SDR20V03-05"), (true, "SDR33V04-01")] {
        let row = |head: &str, fields: &[(&str, char)]| {
            fields.iter().fold(head.to_owned(), |s, (f, k)| {
                let w = if wide || *k == 'd' {
                    16
                } else if *k == 'p' {
                    4
                } else {
                    10
                };
                s + &if *k == 'p' { format!("{f:>w$}") } else { format!("{f:<w$}") }
            }) + "\n"
        };
        let mut t = format!("00NM{version:<16}0000{:<16}111211\n", "23-Jul-2008 18:3");
        t += "13NMZero VA: Horizon\n";
        t += &row("08KI", &[("0002", 'p'), ("200.000", 'n'), ("300.000", 'n'), ("20.000", 'n')]);
        t += &row("02KI", &[("0001", 'p'), ("100.000", 'n'), ("200.000", 'n'), ("10.000", 'n'), ("0.100", 'n')]);
        t += &row("13F1", &[("0000", 'p'), ("0002", 'p'), ("<null>", 'n'), ("<null>", 'n'), ("0.0000", 'n')]);
        t += &row("13F2", &[("0000", 'p'), ("0002", 'p'), ("<null>", 'n'), ("<null>", 'n'), ("179.9639", 'n')]);
        t += &row("03NM", &[("0.000", 'n')]);
        for (h, p, d, v, a, c) in
            [("13F1", "0003", "23.990", "4.1653", "359.9833", "MAIN PLATFORM"), ("13F1", "0004", "27.445", "2.4097", "328.1958", "RAMP")]
        {
            t += &row(h, &[("0001", 'p'), (p, 'p'), (d, 'n'), (v, 'n'), (a, 'n'), (c, 'd')]);
        }
        let mut r = gsi::read(&t).unwrap();
        assert_eq!((r.angle, r.points[0].at, r.points[0].z), (Angle::Degree, [300.0, 200.0], Some(20.0)));
        // geriye bakış kılavuzda duruş adı yazılmadan (0000) kaydedilmiştir
        let last = r.book.stations.pop().unwrap();
        assert_eq!((&last.name[..], last.shots.len()), ("1", 2));
        let sight = r.book.stations.pop().unwrap();
        assert_eq!((&sight.name[..], sight.shots.len()), ("0", 2));
        let s = r.book.stations.last_mut().unwrap();
        assert_eq!((&s.name[..], s.instrument), ("1", Some(0.1)));
        // aletin yönlendirmesi: birinci bakış 0°
        s.shots = sight.shots[..1].iter().chain(&last.shots).cloned().collect();
        r.book.known.push(pegax_survey::book::Known { name: "2".into(), at: Some([300.0, 200.0]), z: Some(20.0) });
        let s = solve(&r.book, &Settings { angle: r.angle, ..Settings::default() }).unwrap();
        for (n, north, east, z) in [("3", 116.924, 216.914, 11.843), ("4", 126.697, 206.260, 11.254)] {
            let p = s.points.iter().find(|p| p.name == n).unwrap();
            // 3 numara kılavuzda ayrıca düzeltilmiş doğrultuyla ölçülmüştür: 1′ ≈ 7 mm
            assert!((p.at[1] - north).abs() < 8e-3 && (p.at[0] - east).abs() < 8e-3 && (p.z.unwrap() - z).abs() < 3e-3, "{p:?}");
        }
    }
}

#[test]
fn nikon_raw() {
    let t = "CO,Nikon RAW data format V2.00\nCO,Dist Units: Metres\nCO,Angle Units: DDDMMSS\nCO,Zero VA: Zenith\nCO,Coord Order: NEZ\nMP,1,,100.000,200.000,10.000,\nMP,2,,200.000,300.000,20.000,\nST,1,,2,,1.400,45.0000,0.0000\nF1,2,1.500,141.7760,0.0000,85.5729,8:27:58\nSS,3,1.200,50.000,90.3030,90.0000,07:13:46,TREE\nSS,4,1.2,50,10.7500,90.0000,07:13:46,X\n";
    let r = gsi::read(t).unwrap();
    assert_eq!((&r.book.bad[..], r.points.len(), r.book.known[0].at), (&[11][..], 2, Some([200.0, 100.0])));
    let s = &r.book.stations[0];
    assert_eq!((s.instrument, s.shots.len(), &s.shots[1].code[..]), (Some(1.4), 2, "TREE"));
    assert!((s.shots[1].hz.unwrap().to_degrees() - (90.0 + 30.0 / 60.0 + 30.0 / 3600.0)).abs() < 1e-10);
}

#[test]
fn transforms_find_their_parameters() {
    // 10 gon dönüklük, 1,0002 ölçek
    let (c, d) = ((0.1f64 * std::f64::consts::FRAC_PI_2).cos() * 1.0002, (0.1f64 * std::f64::consts::FRAC_PI_2).sin() * 1.0002);
    let at = |x: f64, y: f64| [465000.0 + c * x + d * y, 4204000.0 - d * x + c * y];
    let points = [(1000.0, 2000.0), (1500.0, 2100.0), (1400.0, 2700.0), (900.0, 2500.0)];
    let text = |off: f64| {
        points.iter().enumerate().fold(String::new(), |s, (k, (x, y))| {
            let p = at(*x, *y);
            s + &format!("n{k} {x} {y} {:.9} {:.9}\n", p[0] + if k == 0 { off } else { 0.0 }, p[1])
        })
    };
    for affine in [false, true] {
        let (pairs, bad) = transform::parse(&(text(0.0) + "eksik 1 2\n"));
        assert_eq!((pairs.len(), bad), (4, vec![5]));
        let f = transform::fit(&pairs, affine).unwrap();
        let p = f.apply([1234.5, 2345.25]);
        assert!((p[0] - at(1234.5, 2345.25)[0]).abs() < 1e-6 && (p[1] - at(1234.5, 2345.25)[1]).abs() < 1e-6);
        assert!(
            (f.scale[0] - 1.0002).abs() < 1e-9
                && (f.scale[1] - 1.0002).abs() < 1e-9
                && (f.turn / pegax_survey::GON - 10.0).abs() < 1e-6
                && f.s0.unwrap() < 1e-6,
            "{f:?}"
        );
        // düzeltmelerin toplamı sıfırdır; en büyüğü bozuk noktadadır
        let f = transform::fit(&transform::parse(&text(0.10)).0, affine).unwrap();
        assert!(f.residuals.iter().map(|r| r[0]).sum::<f64>().abs() < 1e-9 && f.s0.unwrap() > 0.01);
    }
    let (pairs, _) = transform::parse("a 0 0 5 5\nb 1 1 6 6\nc 2 2 7 7\n");
    assert!(transform::fit(&pairs, true).is_none() && transform::fit(&pairs[..1], false).is_none());
    assert!((transform::fit(&pairs[..2], false).unwrap().s0).is_none());
}

/// Eğimli yüzeyde düşük kotlu tek nokta bulunur; eğim, alanın kenarı ve yinelenen nokta sapma değildir.
#[test]
fn a_wrong_level_stands_out() {
    for slope in [0.0, 0.05, 1.0] {
        let point = |k: usize| {
            let (x, y) = ((k % 20) as f64 * 5.0, (k / 20) as f64 * 5.0);
            let wave = 0.05 * (k as f64 * 12.9898).sin();
            pegax_survey::Listed { at: [420_000.0 + x, 4_183_000.0 + y], z: Some(950.0 + slope * x + wave), ..Default::default() }
        };
        let mut p: Vec<_> = (0..400).map(point).collect();
        assert_eq!(outliers(&p, 1.0), []);
        p.push(p[57].clone());
        let drop = 14.0 + 200.0 * slope;
        *p[210].z.as_mut().unwrap() -= drop;
        let found = outliers(&p, 1.0);
        assert_eq!(found.iter().map(|o| o.0).collect::<Vec<_>>(), [210], "{slope}");
        assert!((found[0].1 + drop).abs() < 0.2 + 3.0 * slope);
    }
    assert_eq!(outliers(&[], 1.0), []);
}

/// Başlıksız ondalık derece: altı ve daha çok basamak. Az basamaklı küçük sayılar yerel koordinattır.
#[test]
fn decimal_degrees_without_a_header() {
    let of = |s: &str| sniff(s).columns;
    assert_eq!(of("P1,37.7781423,29.0915871,958.214,ZEMIN\nP2,37.7782187,29.0917322,958.507,ZEMIN\n"), [Name, Lat, Lon, Height, Code]);
    assert_eq!(of("P1,37.778,29.092,958.214,ZEMIN\nP2,37.779,29.093,958.507,ZEMIN\n"), [Name, East, North, Z, Code]);
}
